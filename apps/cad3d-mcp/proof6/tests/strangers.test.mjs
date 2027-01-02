import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

const here = join(import.meta.dirname, '..');

test('one that connects and says nothing is written down with the name of its program, and nobody else is', { timeout: 120_000 }, async (t) => {
  const at = mkdtempSync(join(tmpdir(), 'proof6 strangers '));
  const out = join(at, 'came.json');
  const watch = spawn(process.execPath, [join(here, 'strangers.mjs'), '--out', out, '--minutes', '2', '--every', '60', '--ports', '1', '--tell-port'], { stdio: ['ignore', 'pipe', 'inherit'] });
  t.after(async () => {
    watch.kill();
    await once(watch, 'close');
    rmSync(at, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  });
  let said = '';
  const heard = async (what) => {
    for (;;) {
      const found = said.match(what);
      if (found) return found;
      await once(watch.stdout, 'data');
    }
  };
  watch.stdout.setEncoding('utf8').on('data', (d) => (said += d));
  const port = (await heard(/^PORT (\d+)$/m))[1];
  assert.deepEqual(JSON.parse(readFileSync(out, 'utf8')).came, []);
  const guest = spawn(process.execPath, ['-e', `require('node:net').connect(${port}, '127.0.0.1')`], { stdio: 'ignore' });
  await heard(/^CAME /m);
  guest.kill();
  await heard(/^LEFT /m);
  const { came, portsOpened } = JSON.parse(readFileSync(out, 'utf8'));
  assert.equal(portsOpened, 1);
  assert.equal(came.length, 1);
  assert.equal(came[0].saidBytes, 0);
  assert.ok(came[0].stayedMs > 0);
  assert.match(came[0].who, process.platform === 'win32' ? /^node\.exe < node\.exe/ : /^(node|MainThread)/);
});

test('where nobody came the report says for how long that was looked at', { timeout: 60_000 }, (t) => {
  const at = mkdtempSync(join(tmpdir(), 'proof6 strangers '));
  t.after(() => rmSync(at, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }));
  const out = join(at, 'came.json');
  const r = spawnSync(process.execPath, [join(here, 'strangers.mjs'), '--out', out, '--minutes', '0.05', '--every', '0.25', '--ports', '2'], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  const { came, portsOpened, watchedMs } = JSON.parse(readFileSync(out, 'utf8'));
  assert.deepEqual(came, []);
  // Three seconds, a port each quarter of one. The last is opened before the end, and a slow machine opens fewer.
  assert.ok(portsOpened >= 2 && portsOpened <= 12, String(portsOpened));
  assert.ok(watchedMs >= 250 * (portsOpened - 1) * 0.9 && watchedMs < 3500, String(watchedMs));
});

test('beside a program it watches for as long as that runs, and ends as it ends', { timeout: 60_000 }, (t) => {
  const at = mkdtempSync(join(tmpdir(), 'proof6 strangers '));
  t.after(() => rmSync(at, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }));
  const out = join(at, 'came.json');
  const beside = (...work) => spawnSync(process.execPath, [join(here, 'strangers.mjs'), '--out', out, '--every', '0.2', '--', ...work], { encoding: 'utf8' });
  const r = beside(process.execPath, '-e', "setTimeout(() => { console.log('done', process.argv[1]); process.exit(7); }, 2000)", '--', '--every');
  assert.equal(r.status, 7, r.stderr);
  // What comes after the two dashes is the program's own.
  assert.match(r.stdout, /^done --every$/m);
  const { portsOpened, watchedMs } = JSON.parse(readFileSync(out, 'utf8'));
  assert.ok(portsOpened >= 2, String(portsOpened));
  assert.ok(watchedMs >= 2000, String(watchedMs));
  assert.equal(beside(join(at, 'none')).status, 1);
});
