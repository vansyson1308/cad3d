// The one command of this folder: takes the unpacked installer of Hardware Studio and any number of
// plugins for it, installs the app into a profile made for the trial, and has every way in tried by
// itself. Each way fills a column of its own; none speaks for another, and where a column was not run
// there is no verdict over all.
//
//   node review.mjs --package FOLDER --temp FOLDER --out FOLDER
//     [--plugin [HOST=]FOLDER|FILE.mcpb]… [--approve SHA256]… [--approved FILE.json]
//     [--only stdio,codex,…] [--old-package FOLDER] [--contract cad-contract.json]
//     [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS] [--stand-in]
//
// It runs under the Node that lies in the package, and needs nothing else. A plugin is started only
// when its launcher is of a kind that `launcher.mjs` knows and somebody has approved exactly these
// bytes: without --approve it is told what would run, and nothing of it is. --stand-in marks the
// plugins of this call as made for a rehearsal; such a column is never counted as run.
//
// Exit code: 0 every column that was asked for passed, 1 something failed, 3 something was not run or
// not approved, 2 for a call that made no sense. `summary.json` says which columns that leaves open.

import { existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { FAIL, NOT_RUN, PASS, machine } from '../connect/checks.mjs';
import { trialFolder } from '../connect/place.mjs';
import { leaks, redactor } from '../connect/redact.mjs';
import { violations } from '../connect/schema.mjs';
import { copyTree, sha256, storeCode } from '../connect/store.mjs';
import { DRAWING, table, verdict } from './cases.mjs';
import { HOSTS, PLUGINS, configOf, hostsOf, pluginOf } from './hosts.mjs';
import { changed, kitOf, sumsOf } from './kit.mjs';
import { launchOf } from './launcher.mjs';
import { Profile } from './profile.mjs';
import { READ_ON, entries, rulesFor } from './rules.mjs';
import { supervise } from './supervise.mjs';
import { tidied } from './tidy.mjs';
import { fault, trouble } from './trouble.mjs';
import { unpack } from './zip.mjs';

const SCHEMA = 'hsa.cad-connect-review-result/v3';
const NOT_APPROVED = 'NOT_APPROVED';
const here = dirname(fileURLToPath(import.meta.url));
const text = { type: 'string' };
const many = { type: 'string', multiple: true, default: [] };
const DIGEST = /^[0-9a-f]{64}$/;
const OF_HOST = new RegExp(`^(${PLUGINS.join('|')})=`);

const held = (name, value) => violations(JSON.parse(readFileSync(join(here, `${name}.schema.json`), 'utf8')), value);

let given;
try {
  given = parseArgs({ options: { package: text, temp: text, out: text, plugin: many, approve: many, approved: text, only: text, 'old-package': text, contract: text, playwright: text, browser: text, limit: { ...text, default: '900' }, 'stand-in': { type: 'boolean', default: false } } }).values;
  if (!given.package || !given.temp || !given.out) throw new Error('--package, --temp and --out are needed');
  if (existsSync(given.out) && readdirSync(given.out).length) throw new Error(`--out: ${given.out} holds something already, and a result is never mixed with that of another run`);
  for (const a of given.approve) if (!DIGEST.test(a)) throw new Error('--approve is 64 digits of 0-9 and a-f');
  for (const k of ['approved', 'contract', 'old-package', 'playwright']) if (given[k] && !existsSync(given[k])) throw new Error(`--${k}: ${given[k]} is not there`);
  given.only = given.only?.split(',') ?? null;
  for (const h of given.only ?? []) if (!HOSTS[h]) throw new Error(`--only: ${h} is none of ${Object.keys(HOSTS).join(', ')}`);
  if (given.approved) {
    const file = JSON.parse(readFileSync(given.approved, 'utf8'));
    const wrong = held('approved-launchers', file);
    if (wrong.length) throw new Error(`--approved: ${wrong.slice(0, 5).join('; ')}`);
    given.listed = file.plugins;
  }
  given.limit = Number(given.limit) * 1000;
  if (!(given.limit > 0)) throw new Error('--limit is a number of seconds');
} catch (e) {
  console.error(`${e.message}\nnode review.mjs --package FOLDER --temp FOLDER --out FOLDER [--plugin [HOST=]FOLDER|FILE.mcpb]… [--approve SHA256]… [--approved FILE.json] [--only HOST,…] [--old-package FOLDER] [--contract FILE] [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS] [--stand-in]`);
  process.exit(2);
}

const say = (line) => console.error(line);
const out = resolve(given.out);
mkdirSync(out, { recursive: true });
const begun = new Date();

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

/** One plugin that was handed over, up to the point where it could be started. */
function taken(argument, k) {
  const m = OF_HOST.exec(argument);
  const path = resolve(argument.replace(OF_HOST, ''));
  const one = { host: m?.[1] ?? null, name: `plugin ${k + 1}`, path, folder: join(work, `plugin ${k + 1}`) };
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
    one.launches = one.plugin.servers.map((s) => launchOf(s, { host: one.host, root: one.folder, data: join(work, `data ${k + 1}`), node: kit.node }));
    one.rules = rulesFor(one.plugin, one.folder);
    const why = one.launches.flatMap((l) => l.why);
    if (why.length) throw fault('LAUNCHER_NOT_APPROVED', why.join('\n'));
    if (!approvals.has(one.sha256) && !approvals.has(one.filesSha256)) throw fault('NOT_APPROVED', `sha256 ${one.sha256}`);
  } catch (e) {
    if (!e.trouble) throw e;
    one.trouble = trouble(e.trouble, e.message);
  }
  return one;
}

const columns = {};
let [kit, old, profile, clean] = [];
let stopped = null;

/** The column of `host`, from what its parts came to. */
function column(host, { one = null, manifest, launches, parts, has }) {
  const main = parts.find((x) => x.part === 'host');
  const cases = table(main?.report ?? null, has);
  const v = verdict(cases);
  const layer = parts.find((x) => x.part === 'adapter');
  const other = parts.filter((x) => x !== main).map((x) => ({ part: x.part, status: x.status, exit: x.exit, seconds: x.seconds, ...(x.trouble && { trouble: x.trouble }), missing: x.missing, ...(x.report && { counts: x.report.counts, left: x.report.checks.filter((c) => c.status !== PASS).map(({ id, status, why, trouble: t }) => ({ id, status, why: why ?? `${t?.code}: ${t?.why}` })) }), ...(x.required && { required: x.required }) }));
  const states = [v.status, ...(main?.trouble ? [FAIL] : []), ...other.map((x) => x.status)];
  const status = states.includes(FAIL) ? FAIL : states.every((s) => s === PASS) ? PASS : 'PARTIAL';
  const result = {
    schema: SCHEMA,
    host,
    column: HOSTS[host].column,
    status,
    // Who has started the servers. A client with a person logged in is something else, and is not here.
    startedBy: 'runner',
    clientVerified: { status: NOT_RUN, why: 'cần một phiên thật trong chính ứng dụng, xem TEST-CARDS.md' },
    standIn: Boolean(one && given['stand-in']),
    profile: 'hồ sơ thử, ứng dụng do bộ cài trong gói cài vào',
    begun: begun.toISOString(),
    on: machine(),
    package: kit.told,
    plugin: one && { name: one.plugin.name, version: one.plugin.version, sha256: one.sha256, filesSha256: one.filesSha256, files: entries(one.folder).filter((f) => f.file).length, approvedBy: 'người chạy lệnh nêu mã băm này', alsoFor: one.alsoFor },
    manifest,
    launch: launches.map(({ key, launcher, says, hostLooksForNode }) => ({ server: key, launcher, declared: says, hostLooksForNode: Boolean(hostLooksForNode) })),
    facts: main?.report?.facts ?? null,
    counts: v.counts,
    required: { of: cases.filter((c) => c.required).length, passed: cases.filter((c) => c.required && c.status === PASS).length, unmet: v.unmet },
    ...(main?.trouble && { trouble: main.trouble }),
    ...(layer && { adapter: layer.status }),
    parts: other,
    cases,
    ...(one && { directoryRules: { readOn: READ_ON, note: 'đọc từ tệp, không phải duyệt của nhà cung cấp, không tính vào kết quả', rows: one.rules } }),
  };
  const kept = clean(result);
  const wrong = held('review-result', kept);
  if (wrong.length) throw new Error(`result.json of ${host} is not what its schema says: ${wrong.slice(0, 5).join('; ')}`);
  const file = `${JSON.stringify(kept, null, 2)}\n`;
  const found = leaks(file, { folders: [given.temp, kit.root, ...(one ? [one.path] : [])].map((f) => resolve(f)) });
  if (found.length) throw new Error(`result.json of ${host} would hold ${found.join(', ')}`);
  writeFileSync(join(out, host, 'result.json'), file);
  columns[host] = kept;
}

/** Runs `host.mjs`, and what else belongs to a column, and writes the column. */
async function tried(host, { manifest, launches, one = null, connected = null }) {
  say(`\n== ${HOSTS[host].column} (${host})${one && given['stand-in'] ? ', BẢN THẾ' : ''}`);
  mkdirSync(join(out, host), { recursive: true });
  const setup = {
    host, standIn: Boolean(one && given['stand-in']), manifest, launches, connected, mark,
    plugin: one && { folder: one.folder, name: one.plugin.name, version: one.plugin.version },
    kit: { root: kit.root, ...kit.told }, kitFull: { root: kit.root, node: kit.node },
    app: profile.current.root, current: profile.current, profile: profile.folder, env: profile.env, store: profile.store,
    temp: work, stands: process.platform === 'win32' ? `${process.env.SystemDrive ?? 'C:'}\\` : '/', hostEnv: {},
    old: old && one && { kit: { root: old.kit.root, node: old.kit.node, told: old.kit.told }, profile: { home: old.profile.home, env: old.profile.env, folder: old.profile.folder } },
  };
  const letter = join(letters, `${host}.json`);
  writeFileSync(letter, JSON.stringify(setup));
  const has = [...(one ? ['plugin'] : ['direct']), ...(setup.old ? ['old'] : [])];
  const node = process.execPath;
  const parts = [await supervise('host', node, [join(here, 'host.mjs'), '--setup', letter, '--out', join(out, host)], { file: join(out, host, 'host.json'), limit: given.limit })];
  if (one) {
    // The ten cases of version 2 for what stands between, started just as this plugin declares it.
    const l = launches[0];
    const file = join(letters, `${host}.adapter.json`);
    writeFileSync(file, JSON.stringify({ command: l.command, args: l.args, env: { ...profile.env, ...l.env, HARDWARE_STUDIO_HOME: profile.home, HARDWARE_STUDIO_DATA: '{root}' }, store: '{root}/workspaces/v1/cad', own: ['studio_connection_status'], files: one.folder }));
    parts.push(await supervise('adapter', node, [join(here, '..', 'connect', 'adapter.mjs'), '--programs', join(kit.root, 'ung-dung'), '--temp', work, '--adapter', file, '--lab', kit.lab, '--node', kit.node, '--out', join(out, host)], { file: join(out, host, 'adapter.json'), limit: given.limit, expects: ['A01', 'A02', 'A03', 'A04', 'A05', 'A06', 'A07', 'A08', 'A09', 'A10'] }));
  }
  column(host, { one, manifest, launches, parts, has });
}

try {
  say('== Bộ cài');
  kit = await kitOf(given.package);
  clean = redactor({ ...Object.fromEntries(given.plugin.map((x, k) => [`<plugin ${k + 1}>`, resolve(x.replace(OF_HOST, ''))])), '<thử>': trial.root, '<bộ cài>': kit.root, '<tạm>': given.temp, '<thư>': letters });
  say(`${kit.told.id}, ${kit.told.files} tệp đúng SHA256SUMS; CAD ${kit.told.cad}, Mạch Lab ${kit.told.lab}`);
  if (given.contract) {
    const c = JSON.parse(readFileSync(given.contract, 'utf8'));
    if (c.sourceSha !== kit.told.cad) throw fault('WRONG_VERSION', `cad-contract.json nói ${c.sourceSha}, bộ cài chứa ${kit.told.cad}`);
  }
  const plugins = given.plugin.map(taken);
  const twice = plugins.map((x) => x.host).filter((h, k, all) => h && all.indexOf(h) !== k);
  if (twice.length) throw new Error(`two plugins for ${twice.join(', ')}: one call fills each column once`);
  for (const x of plugins) {
    say(`\n${x.path}\n  host ${x.host ?? '?'}, sha256 ${x.sha256 ?? '?'}${x.sha256 === x.filesSha256 ? '' : `\n  thư mục đã giải nén: ${x.filesSha256}`}`);
    for (const l of x.launches ?? []) say(`  ${x.trouble ? 'sẽ chạy' : 'chạy'}: ${l.says.command} ${l.says.args.join(' ')}${l.launcher ? ` (${l.launcher})` : ''}`);
    if (x.trouble) say(`  ${x.trouble.code}: ${x.trouble.what}\n  ${x.trouble.why}\n  Cách xử lý: ${x.trouble.todo}`);
  }

  const wanted = (host) => !given.only || given.only.includes(host);
  const ready = plugins.filter((x) => !x.trouble && wanted(x.host));
  say('\n== Cài vào hồ sơ thử');
  // Both at once: each is a new profile, and most of the time goes into copying and checking files.
  const oldKit = given['old-package'] ? await kitOf(given['old-package']) : null;
  const [made, before] = await Promise.all([Profile.make(kit, join(work, 'moi')), oldKit && ready.length ? Profile.make(oldKit, join(work, 'cu')) : null]);
  profile = made;
  if (before) old = { kit: oldKit, profile: before };
  const wrong = await changed(profile.current.root, sumsOf(readFileSync(join(profile.current.root, 'SHA256SUMS'), 'utf8')));
  if (wrong.length) throw fault('PACKAGE_CHANGED', `đã cài nhưng khác: ${wrong.slice(0, 5).join(', ')}`);
  say(`${profile.current.id} đã cài${old ? `; hồ sơ thứ hai có ${old.kit.told.id}` : ''}`);

  // What the installer writes for a client that starts the servers itself, read back as that client would.
  const direct = [];
  const appSums = sumsOf(readFileSync(join(profile.current.root, 'SHA256SUMS'), 'utf8'));
  for (const [host, client] of [['codex', 'codex'], ['stdio', 'desktop']]) {
    try {
      const file = await profile.settings(client, join(work, 'cau-hinh', client, 'Claude', client === 'codex' ? 'config.toml' : 'claude_desktop_config.json'));
      const x = configOf(host, file);
      const launches = x.servers.map((s) => launchOf(s, { host, app: profile.current.root, sums: appSums, profile: profile.folder, node: kit.node }));
      const why = launches.flatMap((l) => l.why);
      if (why.length) throw fault('LAUNCHER_NOT_APPROVED', why.join('\n'));
      direct.push({ host, client, manifest: { file: x.config, writtenBy: 'bộ cài trong gói', servers: x.servers.map((s) => s.key), waits: x.waits }, launches });
    } catch (e) {
      direct.push({ host, trouble: trouble(e.trouble ?? 'PLUGIN_NOT_READ', e.message) });
    }
  }
  const connected = direct.some((d) => d.host === 'stdio' && !d.trouble) ? join(work, 'cau-hinh', 'desktop') : null;

  for (const x of ready) await tried(x.host, { one: x, connected, manifest: { file: x.plugin.manifest, servers: x.plugin.config, name: x.plugin.name, version: x.plugin.version, declaredTools: x.plugin.declared ?? null }, launches: x.launches });
  for (const d of direct.filter((d) => wanted(d.host))) {
    if (d.trouble) columns[d.host] = clean({ host: d.host, column: HOSTS[d.host].column, status: NOT_RUN, trouble: d.trouble });
    else await tried(d.host, d);
  }
  for (const x of plugins.filter((p) => p.trouble)) columns[x.host ?? x.name] = clean({ host: x.host, column: HOSTS[x.host]?.column ?? null, status: x.trouble.code === 'NOT_APPROVED' ? NOT_APPROVED : FAIL, plugin: { name: x.plugin?.name ?? null, sha256: x.sha256 ?? null }, launch: x.launches?.map(({ key, says, launcher, why }) => ({ server: key, declared: says, launcher, why })) ?? null, trouble: x.trouble, ...(x.rules && { directoryRules: { readOn: READ_ON, rows: x.rules } }) });

  if (given.playwright && (!given.only || given.only.includes('stdio'))) {
    say('\n== Trang trong trình duyệt');
    const at = join(out, 'trang');
    const r = await supervise('drawing', process.execPath, [join(here, 'drawing.mjs'), '--programs', join(kit.root, 'ung-dung'), '--temp', work, '--playwright', resolve(given.playwright), ...(given.browser ? ['--browser', given.browser] : []), '--out', at], { file: join(at, 'drawing.json'), limit: given.limit, expects: DRAWING });
    columns.page = clean({ column: 'Trang trong trình duyệt, chương trình của gói', status: r.status, ...(r.trouble && { trouble: r.trouble }), counts: r.report?.counts ?? null, required: { of: DRAWING.length, passed: r.report?.checks.filter((x) => DRAWING.includes(x.id) && x.status === PASS).length ?? 0 } });
  }

  if (!given.only || given.only.includes('stdio')) {
    // The whole of version 2 on the same package: what needs no host at all.
    say('\n== Bộ kiểm v2, trên cùng gói');
    const at = join(out, 'v2');
    const file = join(at, 'result.json');
    const r = await supervise('v2', process.execPath, [join(here, '..', 'connect', 'verify.mjs'), '--programs', join(kit.root, 'ung-dung'), '--profile', 'package', '--temp', work, '--out', at, ...(given['old-package'] ? ['--old', join(oldKit.root, 'ung-dung')] : []), ...(given.playwright ? ['--playwright', resolve(given.playwright), ...(given.browser ? ['--browser', given.browser] : [])] : [])], { file, limit: 2 * given.limit, read: 'cases' });
    columns.v2 = clean({ column: 'Bộ kiểm v2 (97 ca), chương trình của gói', status: r.status, seconds: r.seconds, ...(r.trouble && { trouble: r.trouble }), counts: r.report?.counts ?? null, required: r.report?.required ?? null, probeFilesSha256: r.report?.probeFilesSha256 ?? null });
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

for (const h of Object.keys(HOSTS)) columns[h] ??= { host: h, column: HOSTS[h].column, status: NOT_RUN, why: `cần ${HOSTS[h].takes}` };
const states = Object.values(columns).filter((x) => x.status !== NOT_RUN || x.trouble);
const real = (x) => x.status !== NOT_RUN && x.status !== NOT_APPROVED && !x.standIn;
const open = Object.keys(HOSTS).filter((h) => !real(columns[h]));
const failed = Boolean(stopped) || states.some((x) => x.status === FAIL);
const all = states.length > 0 && states.every((x) => x.status === PASS && !x.standIn);
const cleaned = clean ?? redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<bộ cài>': given.package });
const summary = cleaned({
  schema: 'hsa.cad-connect-review-summary/v3',
  begun: begun.toISOString(),
  seconds: Math.round((Date.now() - begun) / 100) / 10,
  on: machine(),
  status: failed ? FAIL : all ? PASS : 'PARTIAL',
  // One word over all hosts, which there is only when no column is open.
  overall: open.length || failed ? null : PASS,
  open: open.map((h) => ({ host: h, column: HOSTS[h].column, status: columns[h].status, why: columns[h].standIn ? 'chỉ chạy với bản thế, chưa có plugin thật' : (columns[h].why ?? columns[h].trouble?.what ?? null) })),
  package: kit?.told ?? null,
  state: 'SELF_TESTED',
  stateNote: 'Kiểm chéo do bên giữ ZIP của phía kia kết luận. Không dòng nào ở đây là CLIENT_VERIFIED.',
  columns: Object.fromEntries(Object.entries(columns).map(([k, x]) => [k, { column: x.column, status: x.status, standIn: x.standIn ?? false, counts: x.counts ?? null, required: x.required ?? null, adapter: x.adapter ?? null, plugin: x.plugin ?? null, startedBy: x.startedBy ?? null, ...(x.trouble && { trouble: x.trouble }), ...(x.why && { why: x.why }), ...(x.probeFilesSha256 && { probeFilesSha256: x.probeFilesSha256 }) }])),
  left,
  ...(stopped && { stopped }),
  runner: sha256(readdirSync(here).filter((f) => f.endsWith('.mjs')).sort().map((f) => `${f}\0${sha256(readFileSync(join(here, f)))}\n`).join('')),
});
const wrong = held('review-summary', summary);
if (wrong.length) throw new Error(`summary.json is not what its schema says: ${wrong.slice(0, 5).join('; ')}`);
writeFileSync(join(out, 'summary.json'), `${JSON.stringify(summary, null, 2)}\n`);
say(`\nKết quả: ${out}`);
for (const x of Object.values(summary.columns)) say(`  ${(x.standIn ? `${x.status} (bản thế)` : x.status).padEnd(18)} ${x.column ?? '?'}${x.required ? `: ${x.required.passed}/${x.required.of} ca bắt buộc${x.adapter ? `, lớp giữa ${x.adapter}` : ''}` : ''}${x.trouble ? `: ${x.trouble.code}` : ''}`);
say(summary.overall ? `  Kết luận chung: ${summary.overall}` : `  Không có kết luận chung: ${failed ? 'có phần hỏng' : `còn để mở ${open.map((h) => HOSTS[h].column).join('; ')}`}`);
console.log(summary.status);
process.exitCode ||= failed ? 1 : summary.status === PASS ? 0 : 3;
