// What the probe finds in something that stands between a client and the server: a double that spoils
// one thing on purpose. The programs are those of CAD3D_MCP, or of a release build of this folder.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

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

/** The probe with a double of `how` in the place of an adapter. */
async function through(t, how) {
  const at = temp(t);
  const file = join(at, 'lop-giua.json');
  writeFileSync(file, JSON.stringify({ command: process.execPath, args: [here('relay.mjs'), how, '{cad}', '--data-dir', '{data}'] }));
  const r = await run('probe', '--programs', place, '--temp', join(at, 'việc'), '--out', join(at, 'ra'), '--adapter', file);
  return { code: r.code, report: read(join(at, 'ra'), 'probe'), err: r.err };
}
for (const [how, says] of [['faithful', null], ['widens', 'ADAPTER_DIFFERS'], ['drops', 'ADAPTER_DIFFERS'], ['chatty', 'STDOUT_NOT_PROTOCOL']])
  test(`something between the client and the server that is ${how}: ${says ?? 'nothing is found'}`, { timeout: 120_000 }, async (t) => {
    const { code, report, err } = await through(t, how);
    const [adapter, stdout] = ['P20', 'P21'].map((id) => of(report, id));
    if (!says) return assert.deepEqual([code, adapter.status, adapter.found?.differences], [3, 'PASS', 0], err);
    assert.equal(code, 1);
    const caught = how === 'chatty' ? stdout : adapter;
    assert.deepEqual([caught.status, caught.trouble?.code], ['FAIL', says], err);
    if (how === 'widens') assert.deepEqual(report.facts.adapter.differences.map((d) => `${d.tool}.${d.field}`).sort(), ['cad_export_verified.inputSchema', 'cad_open.annotations']);
  });
