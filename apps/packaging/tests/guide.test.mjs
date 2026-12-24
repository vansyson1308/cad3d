import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { commands, script } from '../guide.mjs';

const text = readFileSync(new URL('../../../docs/build-ca-nhan.md', import.meta.url), 'utf8');

test('the guide for one machine gives its commands in the order they are run', () => {
  const all = commands(text).map((c) => c.run);
  const at = (what) => all.findIndex((run) => run.includes(what));
  const order = ["$sha = '", 'git clone --no-checkout', 'cargo build --release --locked -p cad3d-mcp -p plate-studio', 'Get-FileHash', 'claude mcp add', 'codex mcp add', '& "$cai\\plate-studio.exe" --data-dir', '$ban = ', 'Rename-Item', 'claude mcp remove'];
  const places = order.map(at);
  assert.ok(places.every((p, k) => p >= 0 && (k === 0 || p > places[k - 1])), `${places}`);
});

test('the build with the GNU toolchain stands in the place of the other', () => {
  const [plain, gnu] = [script(text), script(text, true)];
  assert.ok(!plain.includes('rustup toolchain install') && gnu.includes('rustup toolchain install'));
  assert.ok(!/^cargo build/m.test(gnu) && /^cargo "\+\$bo" build/m.test(gnu));
  assert.ok(gnu.indexOf('checkout --detach') < gnu.indexOf('rustup toolchain') && gnu.indexOf('rustup toolchain') < gnu.indexOf('Copy-Item target'));
});

test('a command that a window may take otherwise is not taken', () => {
  assert.throws(() => script(text.replace('nguon\\cad3d', 'nguồn\\cad3d')), /plain letters/);
});
