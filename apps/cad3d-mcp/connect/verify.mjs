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
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { BLOCKED, FAIL, NOT_RUN, PASS, exitCode, machine } from './checks.mjs';
import { installed, labIn } from './package.mjs';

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
const package_ = installed(given.programs, given.contract);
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
