// The one command of this folder that starts something. It installs the unpacked package into a profile made
// for the trial, as version 5 does, and has the cases L and G tried through each way in. The cases K and E of
// version 5 and the 408 of version 4 stay with `review5/` and `review4/`, which are used here as they are.
//
//   node prove.mjs --package FOLDER --package-sha256 SHA256 --temp FOLDER --out FOLDER
//     [--plugin FOLDER|FILE.mcpb]… [--approved FILE.json]… [--only direct,stdio,…] [--part lost,light]
//     [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS] [--at-once N]
//   node prove.mjs --programs FOLDER --sha COMMIT --temp FOLDER --out FOLDER
//
// Nothing of a plugin is started before its digest is found in a file of --approved. Exit code: 0 every
// column that was asked for passed, 1 something failed, 3 something was not run, 2 for a call that made no
// sense. `read.mjs` judges the folder anew and believes none of these words.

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
import { direct, through } from '../review5/way.mjs';
import { CASES, NEEDS, required } from './cases.mjs';
import { fault, trouble } from './trouble.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const text = { type: 'string' };
const many = { type: 'string', multiple: true, default: [] };
const DIGEST = /^[0-9a-f]{64}$/;
const COLUMNS = ['direct', ...Object.keys(HOSTS)];
const PARTS = [...new Set(CASES.map((c) => c.part))];
/** What came of a plugin that was not approved is told, and nothing of it runs. */
const digestsIn = (file) => {
  const found = [];
  const walk = (x) => (typeof x === 'string' ? DIGEST.test(x) && found.push(x) : x && typeof x === 'object' && Object.values(x).forEach(walk));
  walk(JSON.parse(readFileSync(file, 'utf8')).plugins);
  return found;
};

let given;
try {
  given = parseArgs({ options: { package: text, 'package-sha256': text, programs: text, sha: text, temp: text, out: text, plugin: many, approved: many, only: text, part: { ...text, default: PARTS.join(',') }, playwright: text, browser: text, limit: { ...text, default: '600' }, 'at-once': { ...text, default: '1' } } }).values;
  if (Boolean(given.package) === Boolean(given.programs) || !given.temp || !given.out) throw new Error('--package or --programs, --temp and --out are needed');
  if (given.package && !DIGEST.test(given['package-sha256'] ?? '')) throw new Error('--package-sha256 is the sum of the ZIP, 64 digits of 0-9 and a-f');
  if (given.programs && !/^[0-9a-f]{40}$/.test(given.sha ?? '')) throw new Error('--sha is the whole commit that the programs were built from');
  if (existsSync(given.out) && readdirSync(given.out).length) throw new Error(`--out: ${given.out} holds something already, and a result is never mixed with that of another run`);
  given.only = given.only?.split(',') ?? null;
  for (const h of given.only ?? []) if (!COLUMNS.includes(h)) throw new Error(`--only: ${h} is none of ${COLUMNS.join(', ')}`);
  given.part = given.part.split(',');
  for (const p of given.part) if (!PARTS.includes(p)) throw new Error(`--part: ${p} is none of ${PARTS.join(', ')}`);
  [given.limit, given.atOnce] = [Number(given.limit) * 1000, Number(given['at-once'])];
  if (!(given.limit > 0) || !(Number.isInteger(given.atOnce) && given.atOnce > 0)) throw new Error('--limit and --at-once are numbers above 0');
} catch (e) {
  console.error(`${e.message}\nnode prove.mjs --package FOLDER --package-sha256 SHA256 | --programs FOLDER --sha COMMIT, --temp FOLDER --out FOLDER [--plugin FOLDER|FILE.mcpb]… [--approved FILE.json]… [--only COLUMN,…] [--part lost,light] [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--limit SECONDS] [--at-once N]`);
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
const letters = mkdtempSync(join(resolve(given.temp), 'proof6-'));
const named = { '<bộ cài>': given.package ?? given.programs, '<thư>': letters };
const clean = redactor({ ...named, '<thử>': trial.root, '<tạm>': given.temp });
const approvals = new Set(given.approved.flatMap(digestsIn));
const columns = {};
const jobs = [];
let [kit, profile, stopped, cad] = [null, null, null, null];

/** One plugin that was handed over: unpacked, read as its host reads it, and started only if it was approved. */
function taken(path, k) {
  const one = { host: null, folder: join(work, `plugin ${k + 1}`), data: join(work, `data ${k + 1}`) };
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
    // What was approved of an extension is what it holds, however that was packed.
    one.filesSha256 = storeCode(one.folder);
    one.plugin = pluginOf(one.folder, null);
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

const runtimeOf = (app, sha, from) => {
  const p = programs(app);
  return { sha, from, files: { 'cad3d-mcp': fileOf(p.mcp), ...(p.studio && { 'plate-studio': fileOf(p.studio) }) } };
};

/** Has the cases tried through one way in, and writes down what came of each. */
async function tried(id, title, { setups, has, plugin = null }) {
  mkdirSync(join(out, id), { recursive: true });
  const parts = await Promise.all(given.part.filter((p) => setups[p]).map((part) => {
    const letter = join(letters, `${id}-${part}.json`);
    writeFileSync(letter, JSON.stringify({ ...setups[part], temp: work, named, runtime: cad, has }));
    return supervise(part, process.execPath, [join(here, `${part}.mjs`), '--setup', letter, '--out', join(out, id)], { file: join(out, id, `${part}.json`), limit: given.limit, expects: CASES.filter((c) => c.part === part).map((c) => c.id), log: (d) => process.stderr.write(d.replace(/^(?=.)/gm, `${id.padEnd(14)} `)) });
  }));
  const all = parts.flatMap((p) => p.report?.checks ?? []);
  const cases = CASES.map((c) => {
    const must = required(c, has);
    const ran = given.part.includes(c.part) && setups[c.part];
    const why = !must ? `cần ${c.needs.filter((n) => !has.includes(n)).map((n) => NEEDS[n]).join('; ')}` : ran ? 'phần kiểm không để lại kết quả' : 'phần này không được chọn';
    return { ...(all.find((x) => x.id === c.id) ?? { id: c.id, what: c.what, status: NOT_RUN, why, ...(must && ran && { missing: true }) }), required: must };
  });
  const extra = all.filter((x) => !CASES.some((c) => c.id === x.id));
  const list = [...cases, ...extra];
  const unmet = cases.filter((c) => c.required && c.status !== PASS).map((c) => c.id);
  const broken = parts.filter((p) => p.trouble && p.trouble.code !== null);
  const status = broken.length || list.some((c) => c.status === FAIL) ? FAIL : unmet.length ? NOT_RUN : PASS;
  columns[id] = clean({
    schema: 'hsa.cad-proof-result/v6', column: id, title, status, startedBy: 'runner', clientVerified: { status: NOT_RUN, why: 'cần một phiên thật trong chính ứng dụng' },
    begun: begun.toISOString(), on: machine(), runtime: cad, package: kit ? { ...kit.told, zipSha256: given['package-sha256'] } : null, plugin, has,
    counts: Object.fromEntries(['PASS', 'FAIL', 'BLOCKED', 'NOT_RUN'].map((s) => [s, list.filter((c) => c.status === s).length])),
    required: { of: cases.filter((c) => c.required).length, passed: cases.filter((c) => c.required && c.status === PASS).length, unmet },
    parts: parts.map((p) => ({ part: p.part, status: p.status, exit: p.exit, seconds: p.seconds, ...(p.trouble && { trouble: p.trouble }) })),
    facts: Object.fromEntries(parts.map((p) => [p.part, p.report?.facts ?? null])), cases: list,
  });
  writeFileSync(join(out, id, 'result.json'), `${JSON.stringify(columns[id], null, 2)}\n`);
}

try {
  if (given.programs) {
    cad = runtimeOf(given.programs, given.sha, 'người chạy lệnh');
    jobs.push({ run: () => tried('direct', 'Nối thẳng cad3d-mcp', { setups: { lost: { way: direct(resolve(given.programs)) } }, has: [] }) });
  } else {
    kit = await kitOf(given.package);
    const zip = `${kit.root}.zip`;
    if (existsSync(zip) && sha256(readFileSync(zip)) !== given['package-sha256']) throw fault('NOT_THE_PACKAGE', 'ZIP nằm cạnh thư mục không có mã băm đã nêu');
    say(`${kit.told.id}, ${kit.told.files} tệp đúng SHA256SUMS`);
    profile = await Profile.make(kit, join(work, 'moi'));
    const { root } = profile.current;
    const wrong = await changed(root, sumsOf(readFileSync(join(root, 'SHA256SUMS'), 'utf8')));
    if (wrong.length || sha256(readFileSync(join(root, 'SHA256SUMS'))) !== kit.sums.get('ung-dung/SHA256SUMS')) throw fault('NOT_THE_PACKAGE', `đã cài nhưng khác: ${wrong.slice(0, 5).join(', ') || 'SHA256SUMS'}`);
    cad = runtimeOf(root, kit.told.cad, 'phat-hanh.json của gói');
    const page = given.playwright ? { playwright: resolve(given.playwright), browser: given.browser ?? null } : {};
    const base = { app: root, payload: join(kit.root, 'ung-dung'), home: profile.home, store: profile.store, stands: process.platform === 'win32' ? `${process.env.SystemDrive ?? 'C:'}\\` : '/', hostEnv: {} };
    const column = (host, launches, plugin) => {
      const setup = { ...base, name: HOSTS[host].column, launches: launches.map(({ target, ...l }) => l), env: launches[0].form === 'companion' ? { ...profile.env, PATH: [join(profile.home, 'bin'), profile.env.PATH].join(delimiter) } : profile.env };
      jobs.push({ gateway: PLUGINS.includes(host), run: () => tried(host, HOSTS[host].column, { plugin, has: ['lab', ...(PLUGINS.includes(host) ? ['mask'] : []), ...(given.playwright ? ['page'] : [])], setups: { lost: { way: through(setup, HOSTS[host].column) }, light: { ...setup, ...page } } }) });
    };
    if (wanted('direct')) jobs.push({ run: () => tried('direct', 'Nối thẳng cad3d-mcp của bản đã cài', { setups: { lost: { way: direct(root) } }, has: [] }) });
    for (const [k, x] of given.plugin.entries()) {
      const one = taken(resolve(x), k);
      if (one.host && !wanted(one.host)) continue;
      if (one.trouble) {
        say(`${one.trouble.code}: ${one.trouble.what}\n${one.trouble.why}`);
        columns[one.host ?? `plugin ${k + 1}`] = clean({ column: one.host, status: one.trouble.code === 'NOT_APPROVED' ? NOT_RUN : FAIL, trouble: one.trouble, plugin: { sha256: one.sha256 ?? null } });
      } else column(one.host, one.launches, { name: one.plugin.name, version: one.plugin.version, sha256: one.sha256, filesSha256: one.filesSha256 });
    }
    const sums = sumsOf(readFileSync(join(root, 'SHA256SUMS'), 'utf8'));
    for (const [host, client] of [['codex', 'codex'], ['stdio', 'desktop']]) {
      if (!wanted(host)) continue;
      const file = await profile.settings(client, join(work, 'cau-hinh', client, 'Claude', client === 'codex' ? 'config.toml' : 'claude_desktop_config.json'));
      const launches = configOf(host, file).servers.map((s) => launchFor(s, { host, app: root, sums, profile: profile.folder, node: kit.node, home: profile.home, kit }));
      const bad = launches.flatMap((l) => l.findings);
      if (bad.length) throw fault('LAUNCHER_NOT_APPROVED', bad.map((f) => `${f.kind}: ${f.say}`).join('\n'));
      column(host, launches, null);
    }
  }
  // The columns have stores and processes of their own. The four that go through the gateway share its folder
  // though, and there it lets one assistant in by one kind of door at a time, as it should. They take turns.
  const lanes = [jobs.filter((j) => j.gateway), jobs.filter((j) => !j.gateway)].filter((l) => l.length);
  const queue = (given.atOnce > 1 ? lanes : [lanes.flat()]).values();
  await Promise.all(Array.from({ length: given.atOnce }, async () => {
    for (const lane of queue) for (const j of lane) await j.run();
  }));
} catch (e) {
  if (!e.trouble) console.error(e);
  stopped = trouble(e.trouble ?? 'NO_RESULT', String(e.message));
  say(`\n${stopped.code}: ${stopped.what}\n${stopped.why}`);
}
const last = await tidied(trial, () => rmSync(letters, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
stopped ??= last.trouble;
for (const h of COLUMNS) columns[h] ??= { column: h, status: NOT_RUN, why: wanted(h) ? 'không có gói, plugin hoặc cấu hình cho cột này' : 'lượt chạy này không chọn' };
const run = Object.values(columns).filter((x) => x.schema || x.trouble);
const status = stopped || run.some((x) => x.status === FAIL) ? FAIL : run.length && run.every((x) => x.status === PASS) ? PASS : 'PARTIAL';
const deciding = readdirSync(here).filter((f) => f.endsWith('.mjs')).sort();
writeFileSync(join(out, 'summary.json'), `${JSON.stringify(clean({
  schema: 'hsa.cad-proof-summary/v6', begun: begun.toISOString(), seconds: Math.round((Date.now() - begun) / 100) / 10, on: machine(), status, runtime: cad,
  package: kit ? { ...kit.told, zipSha256: given['package-sha256'] } : null, parts: given.part,
  note: 'Chỉ nói về ca L và G. Ca K, E do review5 chạy, 408 ca của v4 do review4 chạy; ba bộ báo riêng, không cộng. Firmware chạy trong bộ mô phỏng. Không dòng nào là CLIENT_VERIFIED.',
  columns: Object.fromEntries(Object.entries(columns).map(([k, x]) => [k, { title: x.title ?? null, status: x.status, required: x.required ?? null, counts: x.counts ?? null, ...(x.why && { why: x.why }), ...(x.trouble && { trouble: x.trouble }) }])),
  left: last.left, ...(stopped && { stopped }), runner: sha256(deciding.map((f) => `${f}\0${sha256(readFileSync(join(here, f)))}\n`).join('')),
}), null, 2)}\n`);
say(`\nKết quả: ${out}`);
for (const [k, x] of Object.entries(columns)) say(`  ${x.status.padEnd(9)} ${k.padEnd(14)} ${x.title ?? ''}${x.required ? `: ${x.required.passed}/${x.required.of} ca bắt buộc${x.required.unmet?.length ? `, còn ${x.required.unmet.join(' ')}` : ''}` : ''}`);
console.log(status);
process.exitCode = { [PASS]: 0, [FAIL]: 1 }[status] ?? 3;
