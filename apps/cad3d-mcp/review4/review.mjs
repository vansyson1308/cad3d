// The one command of this folder: takes the unpacked installer of Hardware Studio and any number of
// plugins for it, installs the app into a profile made for the trial, and has every way in tried by
// itself. Each way fills a column of its own; none speaks for another, and where a column was not run
// there is no verdict over all.
//
//   node review.mjs --package FOLDER --temp FOLDER --out FOLDER
//     [--plugin [HOST=]FOLDER|FILE.mcpb]… [--approve SHA256]… [--approved FILE.json]
//     [--only stdio,codex,…] [--old-package FOLDER]… [--claude PROGRAM] [--contract cad-contract.json]
//     [--package-sha256 SHA256] [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS] [--stand-in]
//
// It runs under the Node that lies in the package, and needs nothing else. A plugin is started only
// when `launcher.mjs` finds nothing wrong with how it is to be started and somebody has approved exactly
// these bytes: without --approve it is told what would run, and nothing of it is. --stand-in marks the
// plugins of this call as made for a rehearsal; such a column is never counted as run.
//
// Exit code: 0 every column that was asked for passed, 1 something failed, 3 something was not run or
// not approved, 2 for a call that made no sense. `gate.mjs` reads what is left here by rules of its own.

import { existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { delimiter, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { FAIL, NOT_RUN, PASS, machine } from '../connect/checks.mjs';
import { trialFolder } from '../connect/place.mjs';
import { leaks } from '../connect/redact.mjs';
import { violations } from '../connect/schema.mjs';
import { copyTree, sha256, storeCode } from '../connect/store.mjs';
import { Wire } from '../connect/wire.mjs';
import { changed, kitOf, sumsOf } from '../review/kit.mjs';
import { Profile } from '../review/profile.mjs';
import { READ_ON, entries, rulesFor } from '../review/rules.mjs';
import { supervise } from '../review/supervise.mjs';
import { tidied } from '../review/tidy.mjs';
import { unpack } from '../review/zip.mjs';
import { CASES, DRAWING, table, verdict } from './cases.mjs';
import { cleaner } from './clean.mjs';
import { CLIENTS, HOSTS, PLUGINS, configOf, hostsOf, pluginOf } from './hosts.mjs';
import { carriedBy, launchFor } from './launcher.mjs';
import { wordsIn } from './pictures.mjs';
import { fault, trouble } from './trouble.mjs';

const SCHEMA = 'hsa.cad-connect-review-result/v4';
const NOT_APPROVED = 'NOT_APPROVED';
const PARTS = [...new Set(CASES.map((c) => c.part))];
const here = dirname(fileURLToPath(import.meta.url));
const text = { type: 'string' };
const many = { type: 'string', multiple: true, default: [] };
const DIGEST = /^[0-9a-f]{64}$/;
const OF_HOST = new RegExp(`^(${PLUGINS.join('|')})=`);

const held = (name, value) => violations(JSON.parse(readFileSync(join(here, `${name}.schema.json`), 'utf8')), value);

let given;
try {
  given = parseArgs({ options: { package: text, 'package-sha256': text, temp: text, out: text, plugin: many, approve: many, approved: text, only: text, 'old-package': many, claude: text, contract: text, playwright: text, browser: text, limit: { ...text, default: '900' }, 'stand-in': { type: 'boolean', default: false } } }).values;
  if (!given.package || !given.temp || !given.out) throw new Error('--package, --temp and --out are needed');
  if (existsSync(given.out) && readdirSync(given.out).length) throw new Error(`--out: ${given.out} holds something already, and a result is never mixed with that of another run`);
  for (const a of [...given.approve, ...(given['package-sha256'] === undefined ? [] : [given['package-sha256']])]) if (!DIGEST.test(a)) throw new Error('--approve and --package-sha256 are 64 digits of 0-9 and a-f');
  for (const k of ['approved', 'contract', 'playwright', 'claude']) if (given[k] && !existsSync(given[k])) throw new Error(`--${k}: ${given[k]} is not there`);
  for (const f of given['old-package']) if (!existsSync(f)) throw new Error(`--old-package: ${f} is not there`);
  given.only = given.only?.split(',') ?? null;
  for (const h of given.only ?? []) if (!HOSTS[h]) throw new Error(`--only: ${h} is none of ${Object.keys(HOSTS).join(', ')}`);
  if (given.approved) {
    const file = JSON.parse(readFileSync(given.approved, 'utf8'));
    const wrong = violations(JSON.parse(readFileSync(join(here, '..', 'review', 'approved-launchers.schema.json'), 'utf8')), file);
    if (wrong.length) throw new Error(`--approved: ${wrong.slice(0, 5).join('; ')}`);
    given.listed = file.plugins;
  }
  given.limit = Number(given.limit) * 1000;
  if (!(given.limit > 0)) throw new Error('--limit is a number of seconds');
} catch (e) {
  console.error(`${e.message}\nnode review.mjs --package FOLDER --temp FOLDER --out FOLDER [--package-sha256 SHA256] [--plugin [HOST=]FOLDER|FILE.mcpb]… [--approve SHA256]… [--approved FILE.json] [--only HOST,…] [--old-package FOLDER]… [--claude PROGRAM] [--contract FILE] [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS] [--stand-in]`);
  process.exit(2);
}

const say = (line) => console.error(line);
const out = resolve(given.out);
mkdirSync(out, { recursive: true });
const begun = new Date();
const wanted = (host) => !given.only || given.only.includes(host);

/** What was approved: digests, whether from the call itself or from the file. */
const approvals = new Set(given.approve);
for (const x of given.listed ?? []) {
  approvals.add(x.sha256);
  // A path in it is taken from where the file lies, so that both can be handed over together.
  if (x.path) given.plugin.push(`${x.host ? `${x.host}=` : ''}${resolve(dirname(given.approved), x.path)}`);
}

const trial = trialFolder(given.temp);
const work = trial.at('w');
mkdirSync(work, { recursive: true });
// What the parts are told lies elsewhere than what they start: a command line that names it must not
// be taken for that of a server which was left behind.
const letters = mkdtempSync(join(resolve(given.temp), 'review-'));
const mark = trial.root.slice(-8);

/** One plugin that was handed over, unpacked and read, and whether somebody has approved these bytes. */
function taken(argument, k) {
  const m = OF_HOST.exec(argument);
  const path = resolve(argument.replace(OF_HOST, ''));
  const one = { host: m?.[1] ?? null, name: `plugin ${k + 1}`, path, folder: join(work, `plugin ${k + 1}`), data: join(work, `data ${k + 1}`) };
  try {
    if (!existsSync(path)) throw fault('PLUGIN_NOT_READ', `${path}: không có`);
    if (statSync(path).isFile()) {
      const bytes = readFileSync(path);
      one.sha256 = sha256(bytes);
      unpack(bytes, one.folder);
    } else {
      const odd = entries(path).filter((f) => !f.file && !f.folder);
      if (odd.length || lstatSync(path).isSymbolicLink()) throw fault('PLUGIN_NOT_READ', `có liên kết hoặc tệp lạ: ${odd.map((f) => f.path).slice(0, 5).join(', ')}`);
      copyTree(path, one.folder);
      one.sha256 = storeCode(path);
    }
    // One and the same for a .mcpb and for the folder that it was unpacked into.
    one.filesSha256 = storeCode(one.folder);
    const found = hostsOf(one.folder);
    one.plugin = pluginOf(one.folder, one.host);
    one.host = one.plugin.host;
    one.alsoFor = found.filter((h) => h !== one.host);
    one.rules = rulesFor(one.plugin, one.folder);
    judged(one, null);
    if (!approvals.has(one.sha256) && !approvals.has(one.filesSha256)) throw fault('NOT_APPROVED', `sha256 ${one.sha256}`);
  } catch (e) {
    if (!e.trouble) throw e;
    one.trouble = trouble(e.trouble, e.message);
  }
  return one;
}
/** How each server of `one` is to be started, held against the rule, and once `home` is there against what is installed. */
function judged(one, home) {
  one.launches = one.plugin.servers.map((s) => launchFor(s, { host: one.host, root: one.folder, data: one.data, node: kit.node, home, kit }));
  const bad = one.launches.flatMap((l) => l.findings);
  if (!bad.length) return;
  // What only this machine lacks is another trouble than a manifest that asks for the wrong thing.
  throw fault(bad.some((f) => f.kind === 'CONTRACT') ? 'LAUNCHER_NOT_APPROVED' : one.launches[0].form === 'companion' ? 'COMPANION_NOT_RIGHT' : 'LAUNCHER_NOT_APPROVED', bad.map((f) => `${f.kind}: ${f.say}`).join('\n'));
}

const columns = {};
let [kit, profile, clean, desktop] = [];
/** The profiles with a build before this one: `{ kit, profile, runless }`. */
const olds = [];
let stopped = null;

const withBin = (p) => ({ ...p.env, PATH: [join(p.home, 'bin'), p.env.PATH].join(delimiter) });
const toldOf = (o, bin) => o && { kit: { root: o.kit.root, node: o.kit.node, told: o.kit.told, sums: [...o.kit.sums] }, profile: { home: o.profile.home, env: bin ? withBin(o.profile) : o.profile.env, folder: o.profile.folder } };

/** The files that a run has left in `folder`: what they are called and what they hold tells nothing of this machine. */
function swept(folder, places) {
  const found = [];
  const all = readdirSync(folder, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name));
  for (const f of all) {
    const at = relative(folder, f).split(sep).join('/');
    if (!/^[\w./-]+$/.test(at) || leaks(`/${at}`, { folders: places }).length) found.push(`tên tệp: ${clean(at)}`);
    if (/\.(json|md|txt|log|html|svg|csv)$/.test(f)) for (const x of leaks(readFileSync(f, 'utf8'), { folders: places })) found.push(`${at}: ${clean(x)}`);
    if (f.endsWith('.png')) {
      const { words, unread } = wordsIn(readFileSync(f));
      for (const x of leaks(words.join('\n'), { folders: places })) found.push(`${at}, chữ kèm ảnh: ${clean(x)}`);
      for (const x of unread) found.push(`${at}, chữ kèm ảnh không đọc được: ${x}`);
    }
  }
  return { files: all.length, pictures: all.filter((f) => /\.(png|jpe?g|webp)$/.test(f)).length, found };
}

/** The column of `host`, from what its parts came to. */
function column(host, { one = null, manifest, launches, parts, has }) {
  const cases = table(Object.fromEntries(parts.map((x) => [x.part, x.report])), has);
  const v = verdict(cases);
  const broken = parts.filter((x) => x.trouble);
  const status = v.status === FAIL || broken.length ? FAIL : v.status;
  const get = (part) => parts.find((x) => x.part === part)?.report?.facts ?? null;
  const [form] = launches.map((l) => l.form);
  const result = {
    schema: SCHEMA,
    host,
    column: HOSTS[host].column,
    status,
    // Who has started the servers. A client with a person logged in is something else, and is not here.
    startedBy: 'runner',
    clientVerified: { status: NOT_RUN, why: 'cần một phiên thật trong chính ứng dụng, xem CLIENT-CARDS.md' },
    standIn: Boolean(one && given['stand-in']),
    profile: 'hồ sơ thử, ứng dụng do bộ cài trong gói cài vào',
    begun: begun.toISOString(),
    on: machine(),
    package: { ...kit.told, zipSha256: given['package-sha256'] ?? null },
    plugin: one && { name: one.plugin.name, version: one.plugin.version, sha256: one.sha256, filesSha256: one.filesSha256, files: entries(one.folder).filter((f) => f.file).length, approvedBy: 'người chạy lệnh nêu mã băm này', alsoFor: one.alsoFor },
    manifest,
    launch: launches.map(({ key, form, launcher, says, hostLooksForNode, looksFor, target }) => ({ server: key, form, launcher, declared: says, hostLooksFor: looksFor ?? (hostLooksForNode ? 'node' : null), target: target ? { file: target.file, sha256: target.carried?.sha256 ?? null, build: target.build, receipt: target.receipt, signer: target.signer } : null })),
    layer: { profile: 'hsa.agent-view.v1', legacy: form === 'installed', ...(form === 'installed' && { warning: 'Mục này mở thẳng máy chủ gốc: đường dẫn thật của máy tới client AI. Cần người dùng đồng ý chuyển sang mục có lớp che.' }) },
    facts: Object.fromEntries(PARTS.map((p) => [p, get(p)])),
    has,
    total: v.total,
    counts: v.counts,
    required: { of: cases.filter((c) => c.required).length, passed: cases.filter((c) => c.required && c.status === PASS).length, unmet: v.unmet },
    missing: v.missing,
    parts: parts.map((x) => ({ part: x.part, status: x.status, exit: x.exit, seconds: x.seconds, ...(x.trouble && { trouble: x.trouble }) })),
    cases,
    ...(one && { directoryRules: { readOn: READ_ON, note: 'đọc từ tệp, không phải duyệt của nhà cung cấp, không tính vào kết quả', rows: one.rules } }),
  };
  const kept = clean(result);
  const wrong = held('review-result', kept);
  if (wrong.length) throw new Error(`result.json of ${host} is not what its schema says: ${wrong.slice(0, 5).join('; ')}`);
  writeFileSync(join(out, host, 'result.json'), `${JSON.stringify(kept, null, 2)}\n`);
  columns[host] = kept;
}

/** Runs the parts of a column one after the other, and writes the column. */
async function tried(host, { manifest, launches, one = null }) {
  say(`\n== ${HOSTS[host].column} (${host})${one && given['stand-in'] ? ', BẢN THẾ' : ''}`);
  mkdirSync(join(out, host), { recursive: true });
  const [{ form }] = launches;
  // The build before must have this very way in: a command that it does not carry is no update.
  const fits = olds.filter((o) => form !== 'companion' || carriedBy(o.kit));
  const old = one && (fits.find((o) => carriedBy(o.kit)) ?? fits[0]);
  const runless = one && fits.find((o) => o.runless);
  const twin = { mcpb: true, 'codex-plugin': true, 'claude-plugin': Boolean(given.claude) }[host];
  const has = [
    ...(one ? ['plugin'] : ['direct']),
    ...(form === 'companion' ? ['companion'] : []),
    ...(form === 'relay' ? ['relay'] : []),
    ...(old ? ['old'] : []),
    ...(runless ? ['runless'] : []),
    ...(one && twin ? ['twin'] : []),
    ...(one && host !== 'mcpb' && desktop ? ['neighbour'] : []),
    ...(host === 'claude-plugin' && given.claude ? ['cli'] : []),
  ];
  const setup = {
    host, has, standIn: Boolean(one && given['stand-in']), manifest, mark,
    launches: launches.map(({ target, ...l }) => l), desktop,
    plugin: one && { folder: one.folder, name: one.plugin.name, version: one.plugin.version, server: one.plugin.servers[0].key },
    kit: { root: kit.root, mcp: kit.mcp, ...kit.told }, kitFull: { root: kit.root, node: kit.node, told: kit.told, sums: [...kit.sums] },
    app: profile.current.root, home: profile.home, tools: join(profile.home, 'cong-cu', profile.current.id), current: profile.current,
    profile: profile.folder, env: form === 'companion' ? withBin(profile) : profile.env, store: profile.store,
    temp: work, stands: process.platform === 'win32' ? `${process.env.SystemDrive ?? 'C:'}\\` : '/', hostEnv: {},
    claude: given.claude ? resolve(given.claude) : null,
    old: toldOf(old, form === 'companion'), runless: toldOf(runless, form === 'companion'),
  };
  const letter = join(letters, `${host}.json`);
  writeFileSync(letter, JSON.stringify(setup));
  const parts = [];
  // One after the other: each spoils something of the one profile for a while, and mends it.
  for (const part of PARTS) parts.push(await supervise(part, process.execPath, [join(here, `${part}.mjs`), '--setup', letter, '--out', join(out, host)], { file: join(out, host, `${part}.json`), limit: given.limit, expects: CASES.filter((c) => c.part === part).map((c) => c.id) }));
  column(host, { one, manifest, launches, parts, has });
}

/** The build before this one in `folder`, whether its CAD tells of its run, and a profile with it where a plugin is tried. */
async function before(folder, k, installed) {
  const oldKit = await kitOf(folder);
  const p = installed ? await Profile.make(oldKit, join(work, `cu ${k + 1}`)) : null;
  const w = await Wire.open(oldKit.mcp, ['--data-dir', join(work, `cu ${k + 1}`, 'hỏi')], { name: 'bản trước' });
  const { workbench } = await w.call('cad_capabilities');
  await w.close();
  return { kit: oldKit, profile: p, runless: !workbench.run };
}

try {
  say('== Bộ cài');
  kit = await kitOf(given.package);
  clean = cleaner({ ...Object.fromEntries(given.plugin.map((x, k) => [`<plugin ${k + 1}>`, resolve(x.replace(OF_HOST, ''))])), ...Object.fromEntries(given['old-package'].map((x, k) => [`<bộ cài cũ ${k + 1}>`, resolve(x)])), '<thử>': trial.root, '<bộ cài>': kit.root, '<tạm>': given.temp, '<thư>': letters });
  say(`${kit.told.id}, ${kit.told.files} tệp đúng SHA256SUMS; CAD ${kit.told.cad}, Mạch Lab ${kit.told.lab}`);
  if (given.contract) {
    const c = JSON.parse(readFileSync(given.contract, 'utf8'));
    if (c.sourceSha !== kit.told.cad) throw fault('WRONG_VERSION', `cad-contract.json nói ${c.sourceSha}, bộ cài chứa ${kit.told.cad}`);
  }
  const plugins = given.plugin.map(taken);
  const twice = plugins.map((x) => x.host).filter((h, k, all) => h && all.indexOf(h) !== k);
  if (twice.length) throw new Error(`two plugins for ${twice.join(', ')}: one call fills each column once`);

  say('\n== Cài vào hồ sơ thử');
  // All at once: each is a new profile, and most of the time goes into copying and checking files.
  const [made, ...others] = await Promise.all([Profile.make(kit, join(work, 'moi')), ...given['old-package'].map((f, k) => before(f, k, plugins.some((x) => !x.trouble && wanted(x.host))))]);
  profile = made;
  olds.push(...others);
  const wrong = await changed(profile.current.root, sumsOf(readFileSync(join(profile.current.root, 'SHA256SUMS'), 'utf8')));
  if (wrong.length) throw fault('PACKAGE_CHANGED', `đã cài nhưng khác: ${wrong.slice(0, 5).join(', ')}`);
  say(`${profile.current.id} đã cài${olds.length ? `; bản trước để thử nâng cấp: ${olds.map((o) => o.kit.told.id).join(', ')}` : ''}`);

  for (const x of plugins) {
    if (x.launches?.length && !x.trouble) {
      try {
        judged(x, profile.home);
      } catch (e) {
        if (!e.trouble) throw e;
        x.trouble = trouble(e.trouble, e.message);
      }
    }
    say(`\n${x.path}\n  host ${x.host ?? '?'}, sha256 ${x.sha256 ?? '?'}${x.sha256 === x.filesSha256 ? '' : `\n  thư mục đã giải nén: ${x.filesSha256}`}`);
    for (const l of x.launches ?? []) say(`  ${x.trouble ? 'sẽ chạy' : 'chạy'}: ${l.says.command} ${l.says.args.join(' ')} (${l.form})${l.target ? `\n  đích đúng: ${l.target.file}, sha256 ${l.target.carried?.sha256}` : ''}`);
    if (x.trouble) say(`  ${x.trouble.code}: ${x.trouble.what}\n  ${x.trouble.why}\n  Cách xử lý: ${x.trouble.todo}`);
  }
  const ready = plugins.filter((x) => !x.trouble && wanted(x.host));

  // What the installer writes for a client that starts the servers itself, read back as that client would.
  const direct = [];
  const appSums = sumsOf(readFileSync(join(profile.current.root, 'SHA256SUMS'), 'utf8'));
  for (const [host, client] of [['codex', 'codex'], ['stdio', 'desktop']]) {
    try {
      const file = await profile.settings(client, join(work, 'cau-hinh', client, 'Claude', client === 'codex' ? 'config.toml' : 'claude_desktop_config.json'));
      const x = configOf(host, file);
      const launches = x.servers.map((s) => launchFor(s, { host, app: profile.current.root, sums: appSums, profile: profile.folder, node: kit.node, home: profile.home, kit }));
      const why = launches.flatMap((l) => l.findings);
      if (why.length) throw fault('LAUNCHER_NOT_APPROVED', why.map((f) => `${f.kind}: ${f.say}`).join('\n'));
      if (host === 'stdio') desktop = launches;
      direct.push({ host, client, manifest: { file: x.config, writtenBy: 'bộ cài trong gói', servers: x.servers.map((s) => s.key), waits: x.waits }, launches });
    } catch (e) {
      direct.push({ host, trouble: trouble(e.trouble ?? 'PLUGIN_NOT_READ', e.message) });
    }
  }

  for (const x of ready) await tried(x.host, { one: x, manifest: { file: x.plugin.manifest, servers: x.plugin.config, name: x.plugin.name, version: x.plugin.version, declaredTools: x.plugin.declared ?? null }, launches: x.launches });
  for (const d of direct.filter((d) => wanted(d.host))) {
    if (d.trouble) columns[d.host] = clean({ host: d.host, column: HOSTS[d.host].column, status: FAIL, trouble: d.trouble });
    else await tried(d.host, d);
  }
  for (const x of plugins.filter((p) => p.trouble)) columns[x.host ?? x.name] = clean({ host: x.host, column: HOSTS[x.host]?.column ?? null, status: x.trouble.code === 'NOT_APPROVED' ? NOT_APPROVED : FAIL, plugin: { name: x.plugin?.name ?? null, sha256: x.sha256 ?? null }, launch: x.launches?.map(({ key, says, form, findings }) => ({ server: key, declared: says, form, findings })) ?? null, trouble: x.trouble });

  if (given.playwright && wanted('stdio')) {
    say('\n== Trang trong trình duyệt');
    const at = join(out, 'trang');
    const r = await supervise('drawing', process.execPath, [join(here, '..', 'review', 'drawing.mjs'), '--programs', join(kit.root, 'ung-dung'), '--temp', work, '--playwright', resolve(given.playwright), ...(given.browser ? ['--browser', given.browser] : []), '--out', at], { file: join(at, 'drawing.json'), limit: given.limit, expects: DRAWING });
    columns.page = clean({ column: 'Trang trong trình duyệt, chương trình của gói', status: r.status, ...(r.trouble && { trouble: r.trouble }), counts: r.report?.counts ?? null, required: { of: DRAWING.length, passed: r.report?.checks.filter((x) => DRAWING.includes(x.id) && x.status === PASS).length ?? 0 } });
  }

  if (wanted('stdio')) {
    // The whole of version 2 on the same package, by its own files: what needs no host at all.
    say('\n== Bộ kiểm v2, trên cùng gói');
    const at = join(out, 'v2');
    const r = await supervise('v2', process.execPath, [join(here, '..', 'connect', 'verify.mjs'), '--programs', join(kit.root, 'ung-dung'), '--profile', 'package', '--temp', work, '--out', at, ...(olds.length ? ['--old', join((olds.find((o) => o.runless) ?? olds[0]).kit.root, 'ung-dung')] : []), ...(given.playwright ? ['--playwright', resolve(given.playwright), ...(given.browser ? ['--browser', given.browser] : [])] : [])], { file: join(at, 'result.json'), limit: 2 * given.limit, read: 'cases' });
    columns.v2 = clean({ column: 'Bộ kiểm v2 (97 ca), chương trình của gói', status: r.status, seconds: r.seconds, ...(r.trouble && { trouble: r.trouble }), total: r.report?.cases?.length ?? null, counts: r.report?.counts ?? null, required: r.report?.required ?? null, probeFilesSha256: r.report?.probeFilesSha256 ?? null });
  }
} catch (e) {
  if (!e.trouble) {
    console.error(e);
    process.exitCode = 1;
  }
  stopped = trouble(e.trouble ?? 'NO_RESULT', String(e.message));
  say(`\n${stopped.code}: ${stopped.what}\n${stopped.why}\nCách xử lý: ${stopped.todo}`);
}

// Whatever is found here, the summary is written: what stays behind is a fault to be told of.
const last = await tidied(trial, () => rmSync(letters, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
const { left } = last;
if (last.trouble) {
  say(`\n${last.trouble.code}: ${last.trouble.what}\n${last.trouble.why}\nCách xử lý: ${last.trouble.todo}`);
  stopped ??= last.trouble;
}

clean ??= cleaner({ '<thử>': trial.root, '<tạm>': given.temp, '<bộ cài>': given.package });
const outputs = swept(out, [given.temp, trial.root, given.package, ...given['old-package'], ...given.plugin.map((x) => x.replace(OF_HOST, ''))].map((f) => resolve(f)));
if (outputs.found.length) {
  stopped ??= trouble('STILL_TELLS', outputs.found.slice(0, 8).join('\n'));
  say(`\n${stopped.code}: ${stopped.what}\n${stopped.why}`);
}

for (const h of Object.keys(HOSTS)) columns[h] ??= { host: h, column: HOSTS[h].column, status: NOT_RUN, why: wanted(h) ? `cần ${HOSTS[h].takes}` : 'lượt chạy này không chọn' };
const states = Object.values(columns).filter((x) => x.status !== NOT_RUN || x.trouble);
const real = (x) => x.status !== NOT_RUN && x.status !== NOT_APPROVED && !x.standIn;
const open = Object.keys(HOSTS).filter((h) => !real(columns[h]));
const failed = Boolean(stopped) || states.some((x) => x.status === FAIL);
const all = states.length > 0 && states.every((x) => x.status === PASS && !x.standIn);
const nameOf = (path, files) => files.sort().map((f) => `${f}\0${sha256(readFileSync(join(path, f)))}\n`).join('');
const flat = (path) => nameOf(path, readdirSync(path).filter((f) => f.endsWith('.mjs')));
// Of this folder everything that has a say in a verdict: the programs, the lists, the schemas, the contract
// and its judge. Not what only tells of them, nor which plugins have been read.
const deciding = () => nameOf(here, readdirSync(here, { recursive: true }).map((f) => f.split(sep).join('/')).filter((f) => /\.(mjs|json)$/.test(f) && !/^tests\/|\/example\/|^approved\.json$/.test(f)));
const NEVER = { status: NOT_RUN, why: 'chỉ một phiên thật có người đăng nhập mới cho biết' };
const summary = clean({
  schema: 'hsa.cad-connect-review-summary/v4',
  begun: begun.toISOString(),
  seconds: Math.round((Date.now() - begun) / 100) / 10,
  on: machine(),
  status: failed ? FAIL : all ? PASS : 'PARTIAL',
  // One word over all hosts, which there is only when no column is open.
  overall: open.length || failed ? null : PASS,
  open: open.map((h) => ({ host: h, column: HOSTS[h].column, status: columns[h].status, why: columns[h].standIn ? 'chỉ chạy với bản thế, chưa có plugin thật' : (columns[h].why ?? columns[h].trouble?.what ?? null) })),
  package: kit ? { ...kit.told, zipSha256: given['package-sha256'] ?? null } : null,
  state: 'SELF_TESTED',
  stateNote: 'CROSS_CHECKED do clients.mjs kết luận từ kết quả hai bên trên cùng một gói. Không dòng nào ở đây là CLIENT_VERIFIED.',
  columns: Object.fromEntries(Object.entries(columns).map(([k, x]) => [k, { column: x.column, status: x.status, standIn: x.standIn ?? false, legacy: x.layer?.legacy ?? null, total: x.total ?? null, counts: x.counts ?? null, required: x.required ?? null, missing: x.missing ?? null, plugin: x.plugin ?? null, startedBy: x.startedBy ?? null, ...(x.launch && !x.schema && { launch: x.launch }), ...(x.trouble && { trouble: x.trouble }), ...(x.why && { why: x.why }), ...(x.probeFilesSha256 && { probeFilesSha256: x.probeFilesSha256 }) }])),
  // Two clients may read one plugin: what the runner has started speaks for how it is read, and for no client.
  clients: CLIENTS.map((x) => ({ id: x.id, title: x.title, readAs: x.host, harness: x.host && !x.elsewhere && !columns[x.host].standIn ? columns[x.host].status : NOT_RUN, ...(x.elsewhere && { sameFiles: columns[x.host].standIn ? NOT_RUN : columns[x.host].status }), realProgram: x.id === 'claude-code-plugin' && columns[x.host].cases ? columns[x.host].cases.find((c) => c.id === 'C01').status : NOT_RUN, clientVerified: NEVER, unseen: x.unseen })),
  outputs,
  left,
  ...(stopped && { stopped }),
  runner: sha256(deciding()),
  helpers: { 'connect/': sha256(flat(join(here, '..', 'connect'))), 'review/': sha256(flat(join(here, '..', 'review'))) },
  contract: sha256(readFileSync(join(here, 'agent-view', 'hsa.agent-view.v1.json'))),
});
const wrong = held('review-summary', summary);
if (wrong.length) throw new Error(`summary.json is not what its schema says: ${wrong.slice(0, 5).join('; ')}`);
writeFileSync(join(out, 'summary.json'), `${JSON.stringify(summary, null, 2)}\n`);
say(`\nKết quả: ${out}`);
for (const x of Object.values(summary.columns)) say(`  ${(x.standIn ? `${x.status} (bản thế)` : x.status).padEnd(18)} ${x.column ?? '?'}${x.required ? `: ${x.required.passed}/${x.required.of} ca bắt buộc` : ''}${x.trouble ? `: ${x.trouble.code}` : ''}`);
say(summary.overall ? `  Kết luận chung: ${summary.overall}` : `  Không có kết luận chung: ${failed ? 'có phần hỏng' : `còn để mở ${open.map((h) => HOSTS[h].column).join('; ')}`}`);
console.log(summary.status);
process.exitCode ||= failed ? 1 : summary.status === PASS ? 0 : 3;
