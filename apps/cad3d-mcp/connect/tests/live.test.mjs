// The checks themselves, on the two programs: that they pass where all is well, that each finds what
// was spoilt on purpose, and that what they leave behind holds nothing private.
//
// The programs are those of CAD3D_MCP, or of a release build of this folder.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { sha256 } from '../store.mjs';
import { task } from '../task.mjs';
import { Wire, stillRunning } from '../wire.mjs';

const here = (name) => fileURLToPath(new URL(name, import.meta.url));
const EXE = process.platform === 'win32' ? '.exe' : '';
const mcp = process.env.CAD3D_MCP ?? here(`../../../target/release/cad3d-mcp${EXE}`);
const place = dirname(mcp);

const temp = (t) => {
  const at = mkdtempSync(join(tmpdir(), 'connect-live-'));
  t.after(() => rmSync(at, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
  return at;
};
const run = (name, ...args) =>
  new Promise((done) => {
    const child = spawn(process.execPath, [here(`../${name}.mjs`), ...args], { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    let [out, err] = ['', ''];
    child.stdout.setEncoding('utf8').on('data', (d) => (out += d));
    child.stderr.setEncoding('utf8').on('data', (d) => (err += d));
    child.once('close', (code) => done({ code, out, err }));
  });
const read = (at, name) => JSON.parse(readFileSync(join(at, `${name}.json`), 'utf8'));
const of = (report, id) => report.checks.find((c) => c.id === id);

test('all checks in one call: nothing fails, what was left out is named, nothing stays behind', { timeout: 300_000 }, async (t) => {
  const at = temp(t);
  const [work, out] = [join(at, 'việc'), join(at, 'kết quả')];
  const r = await run('verify', '--programs', place, '--temp', work, '--out', out);
  assert.equal(r.code, 3, r.err);
  assert.equal(r.out.trim(), 'PARTIAL');
  assert.deepEqual(readdirSync(work), [], 'the trial folder is still there');
  const result = read(out, 'result');
  assert.deepEqual(result.parts.map((p) => p.counts.FAIL), [0, 0, 0], r.err);
  assert.deepEqual(Object.entries(result.levels).map(([k, v]) => [k, v.status]), [['INSTALLED', 'NOT_RUN'], ['CONFIGURED', 'NOT_RUN'], ['MCP_SMOKE', 'NOT_RUN'], ['CLIENT_VERIFIED', 'NOT_RUN']], 'a level is claimed that nothing here can prove');
  assert.equal(read(out, 'trace').evidence, 'FIXTURE_ONLY');
  for (const f of readdirSync(out)) {
    const text = readFileSync(join(out, f)).toString('utf8');
    for (const bad of [at, homedir()]) if (bad.length > 3) assert.ok(!text.includes(bad) && !text.includes(JSON.stringify(bad).slice(1, -1)), `${f} holds ${bad}`);
  }
  assert.throws(() => read(out, 'none'));
  const again = await run('verify', '--programs', place, '--temp', work, '--out', out);
  assert.equal(again.code, 1, 'an older result is written over');
});

test('a trace that is not the one its digest was taken of stops the exercise', { timeout: 60_000 }, async (t) => {
  const at = temp(t);
  const lie = JSON.parse(readFileSync(here('../fixtures/light-51-twice.json'), 'utf8'));
  const told = sha256(readFileSync(here('../fixtures/light-51-twice.json')));
  lie.outputs[1] = 1;
  const file = join(at, 'trace.json');
  writeFileSync(file, `${JSON.stringify(lie)}\n`);
  const r = await run('trace', '--programs', place, '--temp', at, '--out', join(at, 'ra'), '--trace', file, '--sha256', told);
  assert.equal(r.code, 1);
  assert.equal(of(read(join(at, 'ra'), 'trace'), 'T02').status, 'FAIL');
  assert.equal((await run('trace', '--programs', place, '--temp', at, '--trace', file)).code, 2, 'a trace without its digest is taken');
});

test('a call taken back before its answer leaves nothing, and a killed server is told at once', { timeout: 60_000 }, async (t) => {
  const at = temp(t);
  const w = await Wire.open(mcp, ['--data-dir', at], { name: 'test' });
  await w.call('cad_list_projects');
  const { answer } = w.send('tools/call', { name: 'cad_path_synthesize', arguments: { name: 'x', target: task(0.41) } });
  const from = performance.now();
  const [e] = await Promise.all([answer.then(() => null, (x) => x), w.kill()]);
  assert.equal(e?.code, 'SERVER_GONE');
  assert.ok(performance.now() - from < 5000);
  assert.deepEqual(stillRunning(), []);
});
