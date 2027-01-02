import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { pathToFileURL } from 'node:url';

const here = join(import.meta.dirname, '..');
const windows = process.platform === 'win32';
const CDB = 'C:\\Program Files (x86)\\Windows Kits\\10\\Debuggers\\x64\\cdb.exe';

/** A server that starts another program, answers, and stays for `stays` ms after its input is closed. */
const SERVER = `
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
const other = spawn(process.execPath, ['-e', 'setTimeout(() => {}, 600000)'], { stdio: 'ignore' });
process.on('exit', () => other.kill());
const lines = createInterface({ input: process.stdin });
lines.on('line', (l) => {
  const { id } = JSON.parse(l);
  if (id !== undefined) process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, result: { given: Object.keys(process.env).filter((k) => k.startsWith('CAD3D_WITNESS')) } }) + '\\n');
});
lines.on('close', () => setTimeout(() => process.exit(0), Number(process.argv[2])));
`;

/** A runner that has a part run as a program of its own, as the runners of all three versions do. */
const RUNNER = `
import { spawn } from 'node:child_process';
const part = spawn(process.execPath, process.argv.slice(2), { stdio: ['ignore', 'inherit', 'inherit'] });
part.once('exit', (code) => (process.exitCode = code));
`;

test('a server that is late is looked at while it stands there, one that is not is left alone, and the runner sees what it saw', { timeout: 300_000 }, (t) => {
  const at = mkdtempSync(join(tmpdir(), 'proof6 looks '));
  t.after(() => rmSync(at, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }));
  // Long enough for both looks to come to their end on a slow machine that looks for the first time.
  const slow = 45_000;
  for (const [name, text] of [['server.mjs', SERVER], ['runner.mjs', RUNNER]]) writeFileSync(join(at, name), text);
  const to = join(at, 'kept');
  const debug = windows && existsSync(CDB) ? { CAD3D_WITNESS_DEBUGGER: CDB } : {};
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => k.toLowerCase() !== 'path'));
  // The runners cut PATH short, and what is looked with has to be found all the same.
  const r = spawnSync(process.execPath, ['--import', pathToFileURL(join(here, 'witness.mjs')).href, join(at, 'runner.mjs'), join(here, 'tests', 'late.mjs'), join(at, 'server.mjs'), String(slow)], { encoding: 'utf8', env: { ...env, PATH: windows ? join(process.env.SystemRoot, 'System32') : '/usr/bin:/bin', CAD3D_WITNESS: to, ...debug } });
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(JSON.parse(r.stdout), { told: [{ code: 0 }, { code: 0 }, { fault: 'ORPHAN' }], given: [], argv: 2 });
  const kept = readdirSync(to).sort().map((f) => [f, JSON.parse(readFileSync(join(to, f), 'utf8'))]);
  assert.equal(kept.length, 2, JSON.stringify(kept.map(([f]) => f)));
  const [late, killed] = kept.map(([, k]) => k).sort((a, b) => Number(a.end.killed ?? false) - Number(b.end.killed ?? false));
  assert.equal(late.client, `stays ${slow}`);
  assert.equal(late.end.code, 0);
  assert.match(killed.end.why, /did not end within/);
  for (const k of [late, killed]) {
    t.diagnostic(`${k.client}: ${k.programs.length} programs looked at in ${k.tookMs} ms: ${JSON.stringify(k.partsMs)}`);
    assert.equal(k.schema, 'hsa.cad-late-end/v1');
    // The server and what it has started, each with its name. Windows may have given it a console of its own.
    const [server, ...others] = k.programs;
    assert.equal(server.pid, k.pid);
    assert.ok(others.some((p) => p.by === server.pid && /node/i.test(p.name)), JSON.stringify(k.programs));
    if (windows) {
      assert.match(k.waits, new RegExp(`^${k.pid} \\d+ \\w+`, 'm'), k.waits);
      assert.match(k.states, /Listen \d+/);
      if (debug.CAD3D_WITNESS_DEBUGGER) for (const p of [server, others.find((o) => /node/i.test(o.name))]) assert.match(p.threads, /ntdll!/, p.threads.slice(0, 600));
    } else {
      assert.match(server.threads, /\S+ \S+ \d+/);
    }
  }
});
