import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { broken } from '../witness.mjs';

const here = join(import.meta.dirname, '..');
const folder = (t) => {
  const at = mkdtempSync(join(tmpdir(), 'proof6 witness '));
  t.after(() => rmSync(at, { recursive: true, force: true }));
  return at;
};

test('a program that broke down is told from one that ended, was refused or was stopped', () => {
  for (const x of [{ code: 0x80000003, signal: null }, { code: 0xc0000005, signal: null }, { code: 134, signal: null }, { code: null, signal: 'SIGABRT' }, { code: null, signal: 'SIGTRAP' }]) assert.equal(broken(x), true, JSON.stringify(x));
  for (const x of [{ code: 0, signal: null }, { code: 1, signal: null }, { code: 3, signal: null }, { code: null, signal: 'SIGTERM' }, { code: null, signal: 'SIGKILL' }]) assert.equal(broken(x), false, JSON.stringify(x));
});

test('beside a runner, the whole of stderr is kept of the one that broke down, and the runner sees what it saw', (t) => {
  const at = folder(t);
  const words = "console.error('# Fatal error in , line 0'); console.error('# The reason stands first'); console.error(' 6: 000001AA40540526');";
  writeFileSync(join(at, 'runner.mjs'), `
import { spawn } from 'node:child_process';
const run = (code) => new Promise((done) => { const c = spawn(process.execPath, ['-e', code]); let said = ''; c.stderr.on('data', (d) => (said += d)); c.once('close', (code, signal) => done({ code, signal, said })); });
console.log(JSON.stringify([await run(${JSON.stringify(`${words} process.exitCode = 0;`)}), await run(${JSON.stringify(`${words} process.exit(134);`)}), process.env.CAD3D_WITNESS ?? null]));
`);
  const to = join(at, 'kept');
  const run = (extra) => {
    const r = spawnSync(process.execPath, [...extra, join(at, 'runner.mjs')], { encoding: 'utf8', env: { ...process.env, CAD3D_WITNESS: to } });
    assert.equal(r.status, 0, r.stderr);
    return JSON.parse(r.stdout);
  };
  const alone = run([]);
  assert.equal(existsSync(to), false);
  const beside = run(['--import', pathToFileURL(join(here, 'witness.mjs')).href]);
  assert.deepEqual(beside.slice(0, 2), alone.slice(0, 2));
  assert.equal(beside[2], null, 'what a runner starts is not watched twice');
  const kept = readdirSync(to);
  assert.equal(kept.length, 1);
  const one = JSON.parse(readFileSync(join(to, kept[0]), 'utf8'));
  assert.equal(one.code, 134);
  assert.match(one.stderr, /^# Fatal error in , line 0\n# The reason stands first\n 6: 000001AA40540526\n$/);
});

/** A package whose Node is this Node, and whose server breaks down at its third firmware run when it is told to. */
const pack = (at, breaks) => {
  const app = join(at, 'ung-dung', 'app');
  const [node, mcp] = [join(app, 'node'), join(app, 'lab', 'apps', 'machlab', 'mcp')];
  for (const f of [node, mcp]) mkdirSync(f, { recursive: true });
  const program = join(node, process.platform === 'win32' ? 'node.exe' : 'node');
  cpSync(process.execPath, program, { dereference: true });
  chmodSync(program, 0o755);
  writeFileSync(join(dirname(mcp), 'package.json'), '{"type":"module"}');
  writeFileSync(join(mcp, 'server.mjs'), `
import { createInterface } from 'node:readline';
let runs = 0;
createInterface({ input: process.stdin }).on('line', (l) => {
  const { id, method, params } = JSON.parse(l);
  if (id === undefined) return;
  const say = (result) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, result }) + '\\n');
  if (method === 'initialize') return say({});
  if (params.name === 'lab_run_axis' && ++runs === 3 && ${breaks === true}) { process.stderr.write('# Fatal error\\n# first\\n 6: 01\\n', () => process.exit(134)); return; }
  const outputs = ${breaks === 'dark' ? '[0,0,0,0,0]' : '[0,0,1,1,0]'};
  setTimeout(() => say({ structuredContent: { outputs, run: 'r', presets: [{ id: 'a', onBelow: 40, offAtOrAbove: 60 }, { id: 'b', onBelow: 30, offAtOrAbove: 50 }] } }), 2);
});
`);
  return at;
};
const again = (at, ...more) => {
  // The first thing that a job runs finds no folder for its report yet.
  const out = join(at, 'ket qua', 'again.json');
  const r = spawnSync(process.execPath, [join(here, 'again.mjs'), '--package', at, '--out', out, '--servers', '2', '--minutes', '0.02', ...more], { encoding: 'utf8' });
  return { status: r.status, said: r.stdout + r.stderr, report: existsSync(out) ? JSON.parse(readFileSync(out, 'utf8')) : null };
};

test('over and over: servers that hold are counted, one that breaks down is told with all it said, and another takes its place', (t) => {
  const whole = again(pack(folder(t), false));
  assert.equal(whole.status, 0, whole.said);
  assert.equal(whole.report.status, 'PASS');
  assert.ok(whole.report.rounds >= 2 && whole.report.broken === 0);

  const bad = again(pack(folder(t), true));
  assert.equal(bad.status, 1, bad.said);
  assert.equal(bad.report.status, 'FAIL');
  assert.ok(bad.report.broken >= 2 && bad.report.servers > 2, JSON.stringify(bad.report.places));
  const [f] = bad.report.faults;
  assert.deepEqual([f.during, f.roundsBefore, f.code, f.stderr], ['lab_run_axis', 2, 134, '# Fatal error\n# first\n 6: 01\n']);
});

test('over and over: a light that is wrong is a fault as well, and a package that is none is no result', (t) => {
  const dark = again(pack(folder(t), 'dark'));
  assert.equal(dark.status, 1);
  assert.equal(dark.report.broken, 0);
  assert.match(dark.report.faults[0].why, /the light was \[0,0,0,0,0\]/);
  const none = again(folder(t));
  assert.equal(none.status, 2);
  assert.equal(none.report, null);
});

/** The same package, whose server gives the axis `free`, or does `pressed` when V8 is told to throw code away. */
const axis = (at, free, pressed) => {
  pack(at, false);
  writeFileSync(join(at, 'ung-dung', 'app', 'lab', 'apps', 'machlab', 'mcp', 'server.mjs'), `
import { createInterface } from 'node:readline';
const does = process.execArgv.some((a) => a.startsWith('--deopt-every-n-times=')) ? ${JSON.stringify(pressed)} : ${JSON.stringify(free)};
createInterface({ input: process.stdin }).on('line', (l) => {
  const { id, method } = JSON.parse(l);
  if (id === undefined) return;
  const say = (result) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, result }) + '\\n');
  if (method === 'initialize') return say({});
  if (does.said) return void process.stderr.write(does.said, () => process.exit(134));
  say({ structuredContent: { run: does.run } });
});
`);
  return at;
};
const FAULT = { said: '\n#\n# Fatal error in , line 0\n# unreachable code\n#\n----- Native stack trace -----\n\n 6: 01\n' };

test('pressed: the server has to hold and give the run of one that is not pressed', (t) => {
  const press = (free, pressed, ...more) => again(axis(folder(t), free, pressed), '--pressed', '--levels', '100000,200000,300000', ...more);
  const holds = press({ run: 'r' }, { run: 'r' });
  assert.equal(holds.status, 0, holds.said);
  assert.deepEqual([holds.report.status, holds.report.tried.length, holds.report.tried.every((x) => x.rounds === 4)], ['PASS', 3, true]);
  for (const [free, pressed] of [[{ run: 'r' }, FAULT], [{ run: 'r' }, { run: 'other' }], [FAULT, { run: 'r' }], [{ run: '' }, { run: '' }]]) {
    const bad = press(free, pressed);
    assert.equal(bad.status, 1, bad.said);
    assert.equal(bad.report.status, 'FAIL');
  }
});

test('pressed, of a package that is known to have the fault: only a break-down of that very kind counts', (t) => {
  const press = (free, pressed) => again(axis(folder(t), free, pressed), '--pressed', '--breaks', '--levels', '100000,200000').status;
  assert.equal(press({ run: 'r' }, FAULT), 0);
  assert.equal(press({ run: 'r' }, { run: 'r' }), 1, 'none broke down');
  assert.equal(press({ run: 'r' }, { said: '# Fatal error in , line 0\n# another reason\n' }), 1);
  assert.equal(press(FAULT, FAULT), 1, 'the one that is not pressed has to hold');
});
