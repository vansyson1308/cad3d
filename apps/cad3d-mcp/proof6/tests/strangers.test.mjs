import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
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
