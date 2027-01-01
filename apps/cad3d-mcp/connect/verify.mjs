// All checks of the CAD side in one call, for whoever holds an unpacked Hardware Studio or the two CAD
// programs. It works in a new folder under --temp and takes it away again; it opens no store of the
// user unless it is pointed to one with --studio, writes no configuration of any client and asks
// nothing of the network.
//
//   node verify.mjs --programs PLACE [--contract cad-contract.json] [--temp FOLDER] [--out FOLDER]
//     [--mode temporary-draft|read-only] [--profile all|programs|package|pilot]
//     [--lab SERVER.mjs | --trace FILE.json --sha256 HEX] [--adapter FILE.json] [--old PLACE]
//     [--playwright FOLDER [--browser CHANNEL|PROGRAM]]
//     [--studio URL --data-dir FOLDER [--studio-mode read-only|temporary-draft] [--answer FILE.json]]
//     [--partner-zip FILE --partner-sha256 HEX]
//
// Where PLACE is an unpacked package, Mạch Lab's server in it is found, and used with the official SDK
// that lies beside it. With --contract, the programs are held against what is said there of them, and
// the checks end at once where they are of another commit. `cases.mjs` has what each profile asks for.
// `result.json` and the result of each part go into --out.
//
// Exit code: 0 everything that the profile asks for passed, 1 something failed, 3 something that it
// asks for was not run or is missing in a report, 2 for a call that made no sense.

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { CASES, PROFILES, table, verdict } from './cases.mjs';
import { BLOCKED, FAIL, NOT_RUN, PASS, exitCode, leftOf, machine } from './checks.mjs';
import { commitOf, installed, labIn, sumsInZip } from './package.mjs';
import { sha256 } from './store.mjs';
import { trouble } from './trouble.mjs';

const text = { type: 'string' };
const HELP = 'node verify.mjs --programs PLACE [--contract FILE] [--temp FOLDER] [--out FOLDER] [--mode temporary-draft|read-only] [--profile all|programs|package|pilot] [--lab SERVER.mjs | --trace FILE --sha256 HEX] [--adapter FILE] [--old PLACE] [--playwright FOLDER [--browser CHANNEL|PROGRAM]] [--studio URL --data-dir FOLDER [--studio-mode read-only|temporary-draft] [--answer FILE]] [--partner-zip FILE --partner-sha256 HEX]';
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, contract: text, mode: { ...text, default: 'temporary-draft' }, profile: { ...text, default: 'all' }, lab: text, trace: text, sha256: text, adapter: text, old: text, playwright: text, browser: text, studio: text, 'data-dir': text, 'studio-mode': text, answer: text, 'partner-zip': text, 'partner-sha256': text } }).values;
  if (!given.programs) throw new Error('--programs is needed');
  if (!['temporary-draft', 'read-only'].includes(given.mode)) throw new Error('--mode is temporary-draft or read-only');
  if (!PROFILES[given.profile]) throw new Error(`--profile is one of ${Object.keys(PROFILES).join(', ')}`);
  if (Boolean(given.studio) !== Boolean(given['data-dir'])) throw new Error('--studio and --data-dir go together');
  if (Boolean(given['partner-zip']) !== Boolean(given['partner-sha256'])) throw new Error('--partner-zip and --partner-sha256 go together');
  if (given['partner-sha256'] && !/^[0-9a-f]{64}$/.test(given['partner-sha256'])) throw new Error('--partner-sha256 is 64 digits of 0-9 and a-f');
  for (const k of ['contract', 'adapter', 'old', 'lab', 'trace', 'answer', 'playwright', 'partner-zip']) if (given[k] && !existsSync(given[k])) throw new Error(`--${k}: ${given[k]} is not there`);
  if (given.mode === 'read-only' && given['studio-mode'] === 'temporary-draft') throw new Error('--mode read-only makes no draft in an open Studio either');
} catch (e) {
  console.error(`${e.message}\n${HELP}`);
  process.exit(2);
}

const here = dirname(fileURLToPath(import.meta.url));
const temp = resolve(given.temp ?? tmpdir());
mkdirSync(temp, { recursive: true });
const out = given.out ? resolve(given.out) : mkdtempSync(join(temp, 'cad-connect-ket-qua-'));
mkdirSync(out, { recursive: true });
const PARTS = [...new Set(CASES.map((c) => c.part))];
for (const f of [...PARTS, 'result']) if (existsSync(join(out, `${f}.json`))) throw new Error(`${out} holds the result of another run: give a new folder`);

const begun = new Date();
const reports = {};
const parts = [];
/** One part, in a process of its own, with what it says shown as it comes. */
async function part(name, args) {
  console.error(`\n== ${name}`);
  const child = spawn(process.execPath, [join(here, `${name}.mjs`), '--programs', given.programs, '--temp', temp, '--out', out, ...args], { stdio: ['ignore', 'ignore', 'inherit'], windowsHide: true });
  const code = await new Promise((done) => child.once('close', done));
  const at = join(out, `${name}.json`);
  const r = existsSync(at) ? JSON.parse(readFileSync(at, 'utf8')) : null;
  reports[name] = r;
  parts.push(r ? { part: name, exit: code, status: r.status, counts: r.counts, seconds: r.seconds, ...(r.evidence && { evidence: r.evidence }), left: leftOf(r) } : { part: name, exit: code, status: FAIL, counts: null, left: [{ id: '-', what: 'phép kiểm không viết được kết quả', status: FAIL, why: `exit code ${code}` }] });
}

const package_ = installed(given.programs, given.contract);
const contract = given.contract && existsSync(given.contract) ? JSON.parse(readFileSync(given.contract, 'utf8')) : null;
const readOnly = given.mode === 'read-only';
const lab = given.lab ?? (given.trace ? null : labIn(given.programs));
let stopped = package_.status === FAIL ? (package_.trouble ?? 'PROGRAMS_DIFFER') : null;
if (stopped) console.error(`\n${stopped}: ${trouble(stopped).what}\nCách xử lý: ${trouble(stopped).todo}\n${package_.wrong.join('\n')}\nDừng ở đây: kiểm tiếp cũng không nói gì về bản được giao.`);
else {
  await part('probe', [...(lab ? ['--sdk', dirname(lab)] : []), '--mode', given.mode]);
  // A build that is of no package tells by its pages which commit it is of.
  const pages = reports.probe?.facts?.build?.sha256;
  if (contract?.pages?.sha256 && pages && pages !== contract.pages.sha256) {
    stopped = 'WRONG_VERSION';
    package_.status = FAIL;
    package_.trouble = stopped;
    package_.wrong.push(`the pages of these programs are ${pages}, and those of ${contract.sourceSha} are ${contract.pages.sha256}`);
    console.error(`\n${stopped}: ${trouble(stopped).what}\nCách xử lý: ${trouble(stopped).todo}`);
  }
}
if (!stopped && !readOnly) {
  const old = given.old ? ['--old', given.old] : [];
  await part('two-clients', old);
  await part('trace', [...(lab ? ['--lab', lab] : given.trace ? ['--trace', given.trace, '--sha256', given.sha256 ?? ''] : []), ...(given.playwright ? ['--playwright', resolve(given.playwright), ...(given.browser ? ['--browser', given.browser] : [])] : [])]);
  await part('session', old);
  await part('bench', old);
}
if (!stopped && given.adapter) await part('adapter', ['--adapter', given.adapter, ...(lab ? ['--lab', lab] : []), '--mode', given.mode]);
if (!stopped && given.studio) await part('live', ['--studio', given.studio, '--data-dir', given['data-dir'], '--mode', given['studio-mode'] ?? 'read-only', ...(given.answer ? ['--answer', given.answer] : [])]);

// Whoever brings a thing is owed what can be found out with it.
const has = Object.entries({ lab, adapter: given.adapter, old: given.old, browser: given.playwright, studio: given.studio, answer: given.answer }).flatMap(([n, x]) => (x ? [n] : []));
const cases = table(reports, { profile: given.profile, mode: given.mode, studioMode: given['studio-mode'], has, stopped });
const { counts, unmet, status } = verdict(cases, [package_.status, ...parts.map((x) => x.status)]);
const failed = status === FAIL;

const held = (id) => cases.find((c) => c.id === id)?.status === PASS;
const adapter = reports.adapter;
const adapterStatus = !given.adapter || !adapter ? 'ADAPTER_NOT_RUN' : adapter.status === FAIL ? FAIL : cases.filter((c) => c.part === 'adapter' && c.status !== PASS).length ? 'PARTIAL' : PASS;
/** What is known of the ZIP of the other side: its sum, and whether the programs that were run are those in it. */
function partnerOf(zip, expected) {
  const bytes = readFileSync(zip);
  const measured = sha256(bytes);
  if (measured !== expected) return { expected, measured, holdsThesePrograms: null, why: 'ZIP của bên kia không đúng SHA-256 đã báo' };
  const ran = Object.entries(package_.files ?? {});
  const names = (n) => [n, `${n}.exe`];
  let inside;
  try {
    inside = sumsInZip(bytes, ran.flatMap(([n]) => names(n)));
  } catch (e) {
    return { expected, measured, holdsThesePrograms: null, why: `không đọc được ZIP của bên kia: ${e.message}` };
  }
  const holds = ran.length > 0 && ran.every(([n, f]) => names(n).some((x) => inside[x].includes(f.sha256)));
  return { expected, measured, holdsThesePrograms: holds, why: holds ? null : 'hai chương trình vừa chạy không nằm trong ZIP của bên kia' };
}
const partner = given['partner-zip'] ? partnerOf(given['partner-zip'], given['partner-sha256']) : null;
const crossed = partner && !partner.why && adapterStatus === PASS && !failed;
// What puts a handover together checks nothing, and is not in one.
const files = readdirSync(here).filter((f) => /\.(mjs|json)$/.test(f) && f !== 'ban.json' && f !== 'handoff.mjs').sort();
const madeFrom = join(here, 'ban.json');
const p = reports.probe?.facts;
const identity = reports.live?.facts.identity ?? reports.session?.facts.identity ?? null;

const result = {
  schema: 'hsa.cad-connect-result/v2',
  status,
  exitCode: exitCode(status),
  mode: given.mode,
  profile: given.profile,
  begun: begun.toISOString(),
  seconds: Math.round((Date.now() - begun) / 100) / 10,
  on: machine(),
  runtimeHash: Object.fromEntries(Object.entries(package_.files ?? {}).map(([n, f]) => [n, f.sha256])),
  runtimeCommit: commitOf(package_),
  runtimeVersion: p?.programs ? { version: p.programs.version, for: p.programs.for, protocol: p.protocol?.agreed ?? null, tools: p.tools?.count ?? null, toolsSha256: p.tools?.schemaSha256 ?? null, pagesSha256: p.build?.sha256 ?? null } : null,
  // The commit of these checks, where a handover says it, and one sum over the files as they lie here.
  probeSha: existsSync(madeFrom) ? JSON.parse(readFileSync(madeFrom, 'utf8')).probeSha : null,
  probeFilesSha256: sha256(files.map((f) => `${f}\0${sha256(readFileSync(join(here, f)))}\n`).join('')),
  contract: contract && { version: contract.contractVersion, sha256: sha256(readFileSync(given.contract)), sourceSha: contract.sourceSha },
  adapter: adapterStatus,
  adapterHash: adapter?.facts.adapter?.sha256 ?? null,
  counts,
  required: { of: cases.filter((c) => c.required).length, passed: cases.filter((c) => c.required && c.status === PASS).length, unmet: unmet.map((c) => c.id) },
  // Of a Studio that was open already, where one was given; else of those of the checks.
  identity: identity && { ...identity, of: reports.live ? 'Studio đang mở sẵn' : 'Studio và client của phép kiểm' },
  crossCheck: {
    state: crossed ? 'CROSS_CHECKED' : 'SELF_TESTED',
    partnerZip: partner,
    why: crossed ? 'lớp đứng giữa chạy đủ ca, ZIP của bên kia đúng SHA-256 đã báo và chứa đúng hai chương trình vừa chạy' : !partner ? 'chưa có ZIP của bên kia kèm SHA-256 (--partner-zip, --partner-sha256)' : partner.why ? partner.why : adapterStatus !== PASS ? `lớp đứng giữa: ${adapterStatus}` : 'có ca hỏng',
  },
  // Each level for itself: a lower one never stands for a higher one.
  levels: {
    INSTALLED: { status: package_.status, meaning: 'hai chương trình đúng là tệp mà gói hoặc bàn giao đã nêu' },
    CONFIGURED: { status: NOT_RUN, meaning: 'phép này không đọc và không sửa cấu hình của Claude hay Codex' },
    MCP_SMOKE: { status: failed ? FAIL : held('P19') && held('T01') ? PASS : NOT_RUN, meaning: 'một phiên SDK gọi được cả hai máy chủ và kho khớp' },
    CLIENT_VERIFIED: { status: NOT_RUN, meaning: 'Chờ kiểm tra: chỉ có được từ chính ứng dụng trong một phiên mới' },
  },
  ...(stopped && { stopped: trouble(stopped) }),
  installed: package_,
  parts,
  cases,
};
writeFileSync(join(out, 'result.json'), `${JSON.stringify(result, null, 2)}\n`);
console.error(`\nKết quả: ${out}`);
// One line for each case that did not pass, and one for all of a part that was not run.
const left = Object.groupBy(cases.filter((c) => c.status !== PASS), (c) => (c.what || c.status !== NOT_RUN ? c.id : `${c.part} ${c.why}`));
for (const l of Object.values(left)) console.error(`  ${l[0].status.padEnd(8)} ${l.map((c) => c.id).join(' ')}${l.some((c) => c.required) ? ' (bắt buộc)' : ''}: ${l[0].what ? `${l[0].what}: ` : ''}${String(l[0].why).split('\n')[0]}`);
for (const [k, v] of Object.entries(result.levels)) console.error(`  ${k.padEnd(16)} ${v.status}`);
console.error(`  ${'Lớp đứng giữa'.padEnd(16)} ${adapterStatus}\n  ${'Kiểm chéo'.padEnd(16)} ${result.crossCheck.state}: ${result.crossCheck.why}\n  ${PASS} ${counts.PASS}, ${FAIL} ${counts.FAIL}, ${BLOCKED} ${counts.BLOCKED}, ${NOT_RUN} ${counts.NOT_RUN}, MISSING ${counts.MISSING}; bắt buộc ${result.required.passed}/${result.required.of}`);
console.log(status);
process.exitCode = exitCode(status);
