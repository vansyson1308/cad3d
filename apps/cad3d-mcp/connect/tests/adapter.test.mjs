// What is found in something that stands between a client and the server: a double that spoils one
// thing on purpose. It proves that a fault is seen, and nothing about Mạch Lab's own adapter.

import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';

import { here, of, place, read, run, temp } from './run.mjs';

/** The checks of the adapter, with a double of `how` in its place. */
async function through(t, how, more = [], says = {}) {
  const at = temp(t);
  const file = join(at, 'lop-giua.json');
  mkdirSync(join(at, 'việc'));
  writeFileSync(file, JSON.stringify({ command: process.execPath, args: [here('relay.mjs'), how, '{cad}', '--data-dir', '{data}'], ...says }));
  const r = await run('adapter', '--programs', place, '--temp', join(at, 'việc'), '--out', join(at, 'ra'), '--adapter', file, ...more);
  return { code: r.code, report: read(join(at, 'ra'), 'adapter'), err: r.err };
}

test('something in between that passes everything on is found to differ in nothing', { timeout: 180_000 }, async (t) => {
  const { code, report, err } = await through(t, 'faithful');
  assert.equal(code, 3, err);
  assert.deepEqual(report.checks.filter((c) => c.status !== 'PASS').map((c) => c.id), ['A07'], err);
  assert.deepEqual(report.facts.tools.differences, []);
  assert.match(report.facts.adapter.sha256, /^[0-9a-f]{64}$/);
});
test('with --mode read-only it makes no project', { timeout: 180_000 }, async (t) => {
  const { code, report, err } = await through(t, 'faithful', ['--mode', 'read-only']);
  assert.equal(code, 3, err);
  assert.deepEqual(report.checks.filter((c) => c.status === 'PASS').map((c) => c.id), ['A01', 'A02', 'A08', 'A10'], err);
});
for (const [how, id, says, ...too] of [['widens', 'A02', 'ADAPTER_DIFFERS'], ['drops', 'A02', 'ADAPTER_DIFFERS'], ['chatty', 'A10', 'STDOUT_NOT_PROTOCOL'], ['reworded', 'A03', 'UNKNOWN', 'A04']])
  test(`something in between that is ${how} is found by ${id}`, { timeout: 180_000 }, async (t) => {
    const { code, report, err } = await through(t, how);
    assert.equal(code, 1, err);
    assert.deepEqual([of(report, id).status, of(report, id).trouble?.code], ['FAIL', says], err);
    // Only what the fault touches fails (a refusal names the project too): what comes after has its servers again.
    assert.deepEqual(report.checks.filter((c) => c.status === 'FAIL').map((c) => c.id), [id, ...too], err);
    if (how === 'widens') assert.deepEqual(report.facts.tools.differences.map((d) => `${d.tool}.${d.field}`).sort(), ['cad_export_verified.inputSchema', 'cad_open.annotations']);
  });
test('a tool of its own is a difference until its file says so, and one with CAD alone behind it leaves only A07 out', { timeout: 180_000 }, async (t) => {
  const quiet = await through(t, 'adds', ['--lab', here('no-such-server.mjs')], { lab: false });
  assert.deepEqual([quiet.code, quiet.report.facts.tools.differences.map((d) => `${d.tool}.${d.field}`)], [1, ['studio_connection_status.tool']], quiet.err);
  const said = await through(t, 'adds', ['--lab', here('no-such-server.mjs')], { lab: false, own: ['studio_connection_status'] });
  assert.equal(said.code, 3, said.err);
  assert.deepEqual(said.report.checks.filter((c) => c.status !== 'PASS').map((c) => [c.id, c.status]), [['A07', 'NOT_RUN']], said.err);
});
