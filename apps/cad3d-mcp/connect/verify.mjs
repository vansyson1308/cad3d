// All checks of the CAD side in one call, for whoever holds an unpacked Hardware Studio or the two CAD
// programs. It works in a new folder under --temp and takes it away again; it opens no store of the
// user, writes no configuration of any client and asks nothing of the network.
//
//   node verify.mjs --programs PLACE [--temp FOLDER] [--out FOLDER]
//     [--contract cad-contract.json] [--lab SERVER.mjs | --trace FILE.json --sha256 HEX]
//     [--adapter FILE.json] [--old PLACE]
//
// Where PLACE is an unpacked package, Mạch Lab's server in it is found, and used with the official SDK
// that lies beside it. With --contract, the programs are held against what is said there of them.
// `result.json` and the result of each part go into --out. Exit code: 0 all passed, 1 something
// failed, 3 something was left out, 2 for a call that made no sense.

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { BLOCKED, FAIL, NOT_RUN, PASS, exitCode, machine } from './checks.mjs';
import { fileOf, programs } from './place.mjs';
import { redactor } from './redact.mjs';
import { violations } from './schema.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, contract: text, lab: text, trace: text, sha256: text, adapter: text, old: text } }).values;
  if (!given.programs) throw new Error('--programs is needed');
} catch (e) {
  console.error(`${e.message}\nnode verify.mjs --programs PLACE [--temp FOLDER] [--out FOLDER] [--contract FILE] [--lab SERVER.mjs | --trace FILE --sha256 HEX] [--adapter FILE] [--old PLACE]`);
  process.exit(2);
}

const beside = (name) => fileURLToPath(new URL(name, import.meta.url));
const temp = resolve(given.temp ?? tmpdir());
mkdirSync(temp, { recursive: true });
const out = given.out ? resolve(given.out) : mkdtempSync(join(temp, 'cad-connect-ket-qua-'));
mkdirSync(out, { recursive: true });

/** Mạch Lab's own server in an unpacked package: its repository is copied into a folder of `app`. */
function labIn(root) {
  const app = join(root, 'app');
  if (!existsSync(app)) return null;
  const found = readdirSync(app).map((d) => join(app, d, 'apps', 'machlab', 'mcp', 'server.mjs')).filter((f) => existsSync(f));
  return found.length === 1 ? found[0] : null;
}

/** The two programs against the package they lie in and against what was handed over. */
function installed(place) {
  const clean = redactor({ '<gói>': given.programs });
  const wrong = [];
  let p;
  try {
    p = programs(place);
  } catch (e) {
    return { status: FAIL, wrong: [clean(e.message)] };
  }
  const files = { 'cad3d-mcp': fileOf(p.mcp), ...(p.studio && { 'plate-studio': fileOf(p.studio) }) };
  if (!p.studio) wrong.push('plate-studio is not beside cad3d-mcp');
  const known = [];
  const list = join(place, 'release-manifest.json');
  if (existsSync(list)) {
    const m = JSON.parse(readFileSync(list, 'utf8'));
    for (const [name, f] of Object.entries(files)) {
      const said = m.sha256?.[`app/cad3d/${name}.exe`];
      if (said !== f.sha256) wrong.push(`${name} is not the file that the package names`);
    }
    known.push({ from: 'release-manifest.json', cadCommit: m.cad3d?.sha ?? null, labCommit: m.labwired?.sha ?? null, clean: m.cad3d?.clean ?? null });
  }
  if (given.contract) {
    const c = JSON.parse(readFileSync(given.contract, 'utf8'));
    wrong.push(...violations(JSON.parse(readFileSync(beside('cad-contract.schema.json'), 'utf8')), c).map((w) => `cad-contract.json: ${w}`));
    const same = c.artifactHashes?.measured?.find((m) => Object.entries(files).every(([n, f]) => m.files?.[n]?.sha256 === f.sha256));
    // Another build of the same source has other bytes: it is told, and is no fault.
    known.push({ from: 'cad-contract.json', sourceSha: c.sourceSha, measuredBuild: same?.build ?? null });
    const other = known.find((k) => k.cadCommit && k.cadCommit !== c.sourceSha);
    if (other) wrong.push(`the package was built from ${other.cadCommit}, and ${c.sourceSha} was handed over`);
  }
  const status = wrong.length ? FAIL : known.some((k) => k.cadCommit || k.measuredBuild) ? PASS : NOT_RUN;
  return { status, ...(status === NOT_RUN && { why: 'không có release-manifest.json hay cad-contract.json nêu đúng hai tệp này: chưa biết chúng dựng từ đâu' }), files, known, wrong };
}

/** One part, in a process of its own, with what it says shown as it comes. */
const part = (name, args) =>
  new Promise((done) => {
    console.error(`\n== ${name}`);
    const child = spawn(process.execPath, [beside(`${name}.mjs`), '--programs', given.programs, '--temp', temp, '--out', out, ...args], { stdio: ['ignore', 'ignore', 'inherit'], windowsHide: true });
    child.once('close', (code) => {
      const at = join(out, `${name}.json`);
      const r = existsSync(at) ? JSON.parse(readFileSync(at, 'utf8')) : null;
      done(r ? { part: name, exit: code, status: r.status, counts: r.counts, seconds: r.seconds, evidence: r.evidence, left: r.checks.filter((c) => c.status !== PASS).map(({ id, what, status, why, trouble }) => ({ id, what, status, why: why ?? `${trouble?.code}: ${trouble?.why}` })) } : { part: name, exit: code, status: FAIL, counts: null, left: [{ id: '-', what: 'phép kiểm không viết được kết quả', status: FAIL, why: `exit code ${code}` }] });
    });
  });

for (const f of ['probe', 'two-clients', 'trace', 'result']) if (existsSync(join(out, `${f}.json`))) throw new Error(`${out} holds the result of another run: give a new folder`);

const begun = new Date();
const lab = given.lab ?? (given.trace ? null : labIn(given.programs));
const parts = [
  await part('probe', [...(lab ? ['--sdk', dirname(lab)] : []), ...(given.adapter ? ['--adapter', given.adapter] : [])]),
  await part('two-clients', given.old ? ['--old', given.old] : []),
  await part('trace', lab ? ['--lab', lab] : given.trace ? ['--trace', given.trace, '--sha256', given.sha256 ?? ''] : []),
];
const package_ = installed(given.programs);
const worst = [package_, ...parts].map((x) => x.status);
const status = worst.includes(FAIL) ? FAIL : worst.includes(BLOCKED) ? BLOCKED : worst.every((s) => s === PASS) ? PASS : 'PARTIAL';
const of = (name) => parts.find((x) => x.part === name);
const held = (name, id) => {
  const at = join(out, `${name}.json`);
  return existsSync(at) && JSON.parse(readFileSync(at, 'utf8')).checks.some((c) => c.id === id && c.status === PASS);
};
const result = {
  schema: 'hsa.cad-connect-result/v1',
  status,
  begun: begun.toISOString(),
  seconds: Math.round((Date.now() - begun) / 100) / 10,
  on: machine(),
  // Each level for itself: a lower one never stands for a higher one.
  levels: {
    INSTALLED: { status: package_.status, meaning: 'hai chương trình đúng là tệp mà gói hoặc bàn giao đã nêu' },
    CONFIGURED: { status: NOT_RUN, meaning: 'phép này không đọc và không sửa cấu hình của Claude hay Codex' },
    MCP_SMOKE: {
      status: [of('probe'), of('two-clients'), of('trace')].some((x) => x.status === FAIL) ? FAIL : held('probe', 'P19') && held('trace', 'T01') ? PASS : NOT_RUN,
      meaning: 'một phiên SDK gọi được cả hai máy chủ và kho khớp',
    },
    CLIENT_VERIFIED: { status: NOT_RUN, meaning: 'Chờ kiểm tra: chỉ có được từ chính ứng dụng trong một phiên mới' },
  },
  installed: package_,
  parts,
};
writeFileSync(join(out, 'result.json'), `${JSON.stringify(result, null, 2)}\n`);
console.error(`\nKết quả: ${out}`);
for (const x of parts) for (const l of x.left) console.error(`  ${l.status.padEnd(8)} ${x.part} ${l.id}: ${l.what}: ${String(l.why).split('\n')[0]}`);
for (const [k, v] of Object.entries(result.levels)) console.error(`  ${k.padEnd(16)} ${v.status}`);
console.log(status);
process.exitCode = exitCode(status);
