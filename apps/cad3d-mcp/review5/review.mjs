// The one command of this folder: takes the unpacked installer of Hardware Studio, and the plugins for it,
// installs the app into a profile made for the trial, and has the cases of version 5 tried through each way
// in. It stands beside version 4 and replaces nothing of it: which plugin may be started, and how, is
// decided by the files of version 4.
//
//   node review.mjs --package FOLDER --temp FOLDER --out FOLDER
//     [--package-sha256 SHA256] [--plugin [HOST=]FOLDER|FILE.mcpb]… [--approve SHA256]… [--approved FILE.json]
//     [--only direct,stdio,codex,…] [--part cancel,firmware] [--times N] [--runtime before|after]
//     [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS]
//
//   node review.mjs --programs FOLDER [--sha COMMIT] --temp FOLDER --out FOLDER [--times N] [--runtime before|after]
//
// The second form tries two programs by themselves, without a package: a build that is not in one yet.
//
// Exit code: 0 every column that was asked for passed, 1 something failed, 3 something was not run, 2 for
// a call that made no sense. A build that is known to have the fault is `before`: its column then ends as
// KNOWN_FAULT with code 3 where it fails just as is known of it, and never as PASS.

import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { delimiter, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { FAIL, NOT_RUN, PASS, machine } from '../connect/checks.mjs';
import { fileOf, programs, trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { copyTree, sha256, storeCode } from '../connect/store.mjs';
import { changed, kitOf, sumsOf } from '../review/kit.mjs';
import { Profile } from '../review/profile.mjs';
import { supervise } from '../review/supervise.mjs';
import { tidied } from '../review/tidy.mjs';
import { unpack } from '../review/zip.mjs';
import { HOSTS, PLUGINS, configOf, pluginOf } from '../review4/hosts.mjs';
import { launchFor } from '../review4/launcher.mjs';
import { CASES, NEEDS, required } from './cases.mjs';
import { fault, trouble } from './trouble.mjs';
import { direct, through } from './way.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const json = (name) => JSON.parse(readFileSync(join(here, name), 'utf8'));
const text = { type: 'string' };
const many = { type: 'string', multiple: true, default: [] };
const OF_HOST = new RegExp(`^(${PLUGINS.join('|')})=`);
const DIGEST = /^[0-9a-f]{64}$/;
const COLUMNS = ['direct', ...Object.keys(HOSTS)];
const PARTS = ['cancel', 'firmware'];

let given;
try {
  given = parseArgs({ options: { package: text, programs: text, sha: text, 'package-sha256': text, temp: text, out: text, plugin: many, approve: many, approved: text, only: text, part: { ...text, default: PARTS.join(',') }, times: { ...text, default: '6' }, runtime: text, playwright: text, browser: text, limit: { ...text, default: '900' } } }).values;
  if (Boolean(given.package) === Boolean(given.programs) || !given.temp || !given.out) throw new Error('--package or --programs, --temp and --out are needed');
  if (existsSync(given.out) && readdirSync(given.out).length) throw new Error(`--out: ${given.out} holds something already, and a result is never mixed with that of another run`);
  for (const x of [...given.approve, ...(given['package-sha256'] ? [given['package-sha256']] : [])]) if (!DIGEST.test(x)) throw new Error('--approve and --package-sha256 are 64 digits of 0-9 and a-f');
  if (given.runtime && !['before', 'after'].includes(given.runtime)) throw new Error('--runtime is before or after');
  given.only = given.only?.split(',') ?? null;
  for (const h of given.only ?? []) if (!COLUMNS.includes(h)) throw new Error(`--only: ${h} is none of ${COLUMNS.join(', ')}`);
  given.part = given.part.split(',');
  for (const p of given.part) if (!PARTS.includes(p)) throw new Error(`--part: ${p} is none of ${PARTS.join(', ')}`);
  [given.times, given.limit] = [Number(given.times), Number(given.limit) * 1000];
  if (!(Number.isInteger(given.times) && given.times >= 1) || !(given.limit > 0)) throw new Error('--times and --limit are numbers above 0');
} catch (e) {
  console.error(`${e.message}\nnode review.mjs --package FOLDER|--programs FOLDER --temp FOLDER --out FOLDER [--package-sha256 SHA256] [--plugin [HOST=]FOLDER|FILE.mcpb]… [--approve SHA256]… [--approved FILE.json] [--only HOST,…] [--part cancel,firmware] [--times N] [--runtime before|after] [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS]`);
  process.exit(2);
}

const say = (line) => console.error(line);
const wanted = (h) => !given.only || given.only.includes(h);
const out = resolve(given.out);
mkdirSync(out, { recursive: true });
const begun = new Date();
const trial = trialFolder(given.temp);
const work = trial.at('w');
mkdirSync(work, { recursive: true });
const letters = mkdtempSync(join(resolve(given.temp), 'review5-'));
const named = { '<bộ cài>': given.package ?? given.programs, '<thư>': letters };
const clean = redactor({ ...named, '<thử>': trial.root, '<tạm>': given.temp });
const approvals = new Set(given.approve);
if (given.approved) for (const x of JSON.parse(readFileSync(given.approved, 'utf8')).plugins) approvals.add(x.sha256);

const columns = {};
let [kit, profile, stopped, cad] = [null, null, null, null];

/** One plugin that was handed over: unpacked, read as its host reads it, and started only as version 4 allows. */
function taken(argument, k) {
  const path = resolve(argument.replace(OF_HOST, ''));
  const one = { host: OF_HOST.exec(argument)?.[1] ?? null, folder: join(work, `plugin ${k + 1}`), data: join(work, `data ${k + 1}`) };
  try {
    if (!existsSync(path)) throw fault('PLUGIN_NOT_READ', `${path}: không có`);
    if (statSync(path).isFile()) {
      const bytes = readFileSync(path);
      one.sha256 = sha256(bytes);
      unpack(bytes, one.folder);
    } else {
      copyTree(path, one.folder);
      one.sha256 = storeCode(path);
    }
    one.filesSha256 = storeCode(one.folder);
    one.plugin = pluginOf(one.folder, one.host);
    one.host = one.plugin.host;
    if (!approvals.has(one.sha256) && !approvals.has(one.filesSha256)) throw fault('NOT_APPROVED', `sha256 ${one.sha256}`);
    one.launches = one.plugin.servers.map((s) => launchFor(s, { host: one.host, root: one.folder, data: one.data, node: kit.node, home: profile.home, kit }));
    const bad = one.launches.flatMap((l) => l.findings);
    if (bad.length) throw fault('LAUNCHER_NOT_APPROVED', bad.map((f) => `${f.kind}: ${f.say}`).join('\n'));
  } catch (e) {
    if (!e.trouble) throw e;
    one.trouble = trouble(e.trouble, e.message);
  }
  return one;
}

/**
 * Which build of CAD is tried, and by which profile. The programs do not tell the commit that they were
 * built from: a package does, in the file that its own list holds, and for programs by themselves whoever
 * gives the command has to. What is not known is held to all of it, as the build after the repair is.
 */
function runtimeOf(app, sha, from) {
  const p = programs(app);
  const listed = json('runtimes.json').runtimes[sha];
  return {
    sha, from, profile: given.runtime ?? listed?.profile ?? 'after', saidBy: given.runtime ? 'người chạy lệnh' : listed ? 'runtimes.json' : 'không có tên trong runtimes.json, đo như after',
    files: { 'cad3d-mcp': fileOf(p.mcp), ...(p.studio && { 'plate-studio': fileOf(p.studio) }) },
  };
}

/** What a column comes to. A build with the known fault never passes: at best it fails as is known of it. */
function verdict(cases, needed) {
  const known = json('profiles.json').knownFaults[cad.profile] ?? [];
  const failed = cases.filter((c) => c.status === FAIL);
  const unmet = needed.filter((id) => cases.find((c) => c.id === id)?.status !== PASS);
  if (failed.some((c) => !known.some((x) => x.id === c.id && x.codes.includes(c.trouble?.code)))) return { status: FAIL, unmet };
  if (failed.length) return { status: 'KNOWN_FAULT', unmet };
  return { status: unmet.length ? NOT_RUN : PASS, unmet };
}

async function tried(id, title, { setups, has, launches = null, plugin = null }) {
  say(`\n== ${title} (${id})`);
  mkdirSync(join(out, id), { recursive: true });
  const parts = [];
  for (const part of given.part) {
    if (!setups[part]) continue;
    const letter = join(letters, `${id}-${part}.json`);
    writeFileSync(letter, JSON.stringify({ ...setups[part], temp: work, named, runtime: cad, has }));
    const ids = CASES.filter((c) => c.part === part).map((c) => c.id);
    parts.push(await supervise(part, process.execPath, [join(here, `${part}.mjs`), '--setup', letter, '--out', join(out, id)], { file: join(out, id, `${part}.json`), limit: given.limit, expects: ids }));
  }
  const all = parts.flatMap((p) => p.report?.checks ?? []);
  const list = CASES.map((c) => {
    const one = all.find((x) => x.id === c.id);
    const run = given.part.includes(c.part) && setups[c.part];
    const why = !run ? 'phần này không được chọn hoặc cột này không có' : required(c, has) ? 'phần kiểm không để lại kết quả' : `cần ${c.needs.filter((n) => !has.includes(n)).map((n) => NEEDS[n]).join('; ')}`;
    return { ...(one ?? { id: c.id, what: c.what, status: NOT_RUN, why, ...(run && required(c, has) && { missing: true }) }), required: required(c, has) };
  });
  const extra = all.filter((x) => !CASES.some((c) => c.id === x.id));
  const needed = CASES.filter((c) => required(c, has)).map((c) => c.id);
  const v = verdict([...list, ...extra], needed);
  const broken = parts.filter((p) => p.trouble && p.trouble.code !== null);
  const result = clean({
    schema: 'hsa.cad-connect-review-result/v5', column: id, title, status: broken.length ? FAIL : v.status, startedBy: 'runner',
    clientVerified: { status: NOT_RUN, why: 'cần một phiên thật trong chính ứng dụng' },
    begun: begun.toISOString(), on: machine(), runtime: cad, package: kit ? { ...kit.told, zipSha256: given['package-sha256'] ?? null } : null,
    plugin, launch: launches?.map((l) => ({ form: l.form, launcher: l.launcher, target: l.target ? { file: l.target.file, sha256: l.target.carried?.sha256 ?? null, signer: l.target.signer } : null })) ?? null,
    has, times: given.times, total: list.length, counts: Object.fromEntries(['PASS', 'FAIL', 'BLOCKED', 'NOT_RUN'].map((s) => [s, list.filter((c) => c.status === s).length])),
    required: { of: needed.length, passed: needed.length - v.unmet.length, unmet: v.unmet },
    parts: parts.map((p) => ({ part: p.part, status: p.status, exit: p.exit, seconds: p.seconds, ...(p.trouble && { trouble: p.trouble }) })),
    facts: Object.fromEntries(parts.map((p) => [p.part, p.report?.facts ?? null])), cases: [...list, ...extra],
  });
  writeFileSync(join(out, id, 'result.json'), `${JSON.stringify(result, null, 2)}\n`);
  columns[id] = result;
}

try {
  if (given.programs) {
    cad = runtimeOf(given.programs, given.sha ?? null, 'người chạy lệnh');
    say(`CAD ${cad.sha}, profile ${cad.profile} (${cad.saidBy})`);
    if (wanted('direct')) await tried('direct', 'Nối thẳng cad3d-mcp', { setups: { cancel: { way: direct(resolve(given.programs)), times: given.times } }, has: ['limit'] });
  } else {
    say('== Bộ cài');
    kit = await kitOf(given.package);
    if (given['package-sha256']) {
      const zip = `${kit.root}.zip`;
      if (existsSync(zip) && sha256(readFileSync(zip)) !== given['package-sha256']) throw fault('NOT_THE_PACKAGE', 'ZIP nằm cạnh thư mục không có mã băm đã nêu');
    }
    say(`${kit.told.id}, ${kit.told.files} tệp đúng SHA256SUMS`);
    profile = await Profile.make(kit, join(work, 'moi'));
    const { root } = profile.current;
    const wrong = await changed(root, sumsOf(readFileSync(join(root, 'SHA256SUMS'), 'utf8')));
    if (wrong.length) throw fault('NOT_THE_PACKAGE', `đã cài nhưng khác: ${wrong.slice(0, 5).join(', ')}`);
    if (sha256(readFileSync(join(root, 'SHA256SUMS'))) !== kit.sums.get('ung-dung/SHA256SUMS')) throw fault('NOT_THE_PACKAGE', 'danh sách tệp của bản đã cài khác danh sách trong gói');
    cad = runtimeOf(root, kit.told.cad, 'phat-hanh.json của gói');
    say(`đã cài; CAD ${cad.sha}, profile ${cad.profile} (${cad.saidBy})`);

    const page = given.playwright ? { playwright: resolve(given.playwright), browser: given.browser ?? null } : {};
    const base = { app: root, home: profile.home, env: profile.env, store: profile.store, stands: process.platform === 'win32' ? `${process.env.SystemDrive ?? 'C:'}\\` : '/', hostEnv: {}, kit: { sums: Object.fromEntries(kit.sums) } };
    const column = async (host, launches, plugin) => {
      const form = launches[0].form;
      const setup = { ...base, name: HOSTS[host].column, launches: launches.map(({ target, ...l }) => l), env: form === 'companion' ? { ...profile.env, PATH: [join(profile.home, 'bin'), profile.env.PATH].join(delimiter) } : profile.env };
      await tried(host, HOSTS[host].column, { launches, plugin, has: ['lab', ...(PLUGINS.includes(host) ? ['mask'] : []), ...(given.playwright ? ['page'] : [])], setups: { cancel: { way: through(setup, HOSTS[host].column), times: given.times }, firmware: { ...setup, ...page } } });
    };
    if (wanted('direct')) await tried('direct', 'Nối thẳng cad3d-mcp của bản đã cài', { setups: { cancel: { way: direct(root), times: given.times } }, has: ['limit'] });
    for (const [k, x] of given.plugin.entries()) {
      const one = taken(x, k);
      if (one.host && !wanted(one.host)) continue;
      if (one.trouble) {
        say(`\n${one.trouble.code}: ${one.trouble.what}\n${one.trouble.why}`);
        columns[one.host ?? `plugin ${k + 1}`] = clean({ column: one.host, status: one.trouble.code === 'NOT_APPROVED' ? NOT_RUN : FAIL, trouble: one.trouble, plugin: { sha256: one.sha256 ?? null } });
      } else await column(one.host, one.launches, { name: one.plugin.name, version: one.plugin.version, sha256: one.sha256, filesSha256: one.filesSha256 });
    }
    const sums = sumsOf(readFileSync(join(root, 'SHA256SUMS'), 'utf8'));
    for (const [host, client] of [['codex', 'codex'], ['stdio', 'desktop']]) {
      if (!wanted(host)) continue;
      const file = await profile.settings(client, join(work, 'cau-hinh', client, 'Claude', client === 'codex' ? 'config.toml' : 'claude_desktop_config.json'));
      const launches = configOf(host, file).servers.map((s) => launchFor(s, { host, app: root, sums, profile: profile.folder, node: kit.node, home: profile.home, kit }));
      const bad = launches.flatMap((l) => l.findings);
      if (bad.length) throw fault('LAUNCHER_NOT_APPROVED', bad.map((f) => `${f.kind}: ${f.say}`).join('\n'));
      await column(host, launches, null);
    }
  }
} catch (e) {
  if (!e.trouble) console.error(e);
  stopped = trouble(e.trouble ?? 'NO_RESULT', String(e.message));
  say(`\n${stopped.code}: ${stopped.what}\n${stopped.why}`);
}
const last = await tidied(trial, () => rmSync(letters, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
stopped ??= last.trouble;
for (const h of COLUMNS) columns[h] ??= { column: h, status: NOT_RUN, why: wanted(h) ? 'không có gói, plugin hoặc cấu hình cho cột này' : 'lượt chạy này không chọn' };
const run = Object.values(columns).filter((x) => x.schema || x.trouble);
const status = stopped || run.some((x) => x.status === FAIL) ? FAIL : run.length && run.every((x) => x.status === PASS) ? PASS : run.some((x) => x.status === 'KNOWN_FAULT') ? 'KNOWN_FAULT' : 'PARTIAL';
const deciding = readdirSync(here, { recursive: true }).map(String).filter((f) => /^[\w-]+\.(mjs|json)$/.test(f)).sort();
const summary = clean({
  schema: 'hsa.cad-connect-review-summary/v5', begun: begun.toISOString(), seconds: Math.round((Date.now() - begun) / 100) / 10, on: machine(), status, runtime: cad,
  package: kit ? { ...kit.told, zipSha256: given['package-sha256'] ?? null } : null, times: given.times, parts: given.part,
  note: 'Bộ v5 chỉ thêm ca K và E. Bảng 408 ca của v4 vẫn do review4 chạy và chấm riêng. Không dòng nào ở đây là CLIENT_VERIFIED.',
  columns: Object.fromEntries(Object.entries(columns).map(([k, x]) => [k, { title: x.title ?? null, status: x.status, required: x.required ?? null, counts: x.counts ?? null, ...(x.why && { why: x.why }), ...(x.trouble && { trouble: x.trouble }) }])),
  left: last.left, ...(stopped && { stopped }), runner: sha256(deciding.map((f) => `${f}\0${sha256(readFileSync(join(here, f)))}\n`).join('')),
});
writeFileSync(join(out, 'summary.json'), `${JSON.stringify(summary, null, 2)}\n`);
say(`\nKết quả: ${out}`);
for (const [k, x] of Object.entries(summary.columns)) say(`  ${x.status.padEnd(12)} ${k.padEnd(14)} ${x.title ?? ''}${x.required ? `: ${x.required.passed}/${x.required.of} ca bắt buộc${x.required.unmet?.length ? `, còn ${x.required.unmet.join(' ')}` : ''}` : ''}`);
console.log(status);
process.exitCode = { [PASS]: 0, [FAIL]: 1 }[status] ?? 3;
