import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { commands, script } from '../guide.mjs';

const guide = fileURLToPath(new URL('../../../docs/build-ca-nhan.md', import.meta.url));
const text = readFileSync(guide, 'utf8');
const sha = '0123456789abcdef0123456789abcdef01234567';

test('the guide for one machine gives its commands in the order they are run', () => {
  const all = commands(text).map((c) => c.run);
  const at = (what) => all.findIndex((run) => run.includes(what));
  const order = ['$sha = (Invoke-RestMethod', 'git clone --no-checkout', 'cargo build --release --locked -p cad3d-mcp -p plate-studio', 'Get-FileHash', 'claude mcp add', 'codex mcp add', '& "$cai\\plate-studio.exe" --data-dir', 'plate-studio.exe" verify', '$ban = ', 'Rename-Item', 'claude mcp remove'];
  const places = order.map(at);
  assert.ok(places.every((p, k) => p >= 0 && (k === 0 || p > places[k - 1])), `${places}`);
});

test('the build with the GNU toolchain stands in the place of the other', () => {
  const [plain, gnu] = [script(text, sha), script(text, sha, true)];
  assert.ok(!plain.includes('rustup toolchain install') && gnu.includes('rustup toolchain install'));
  assert.ok(!/^cargo build/m.test(gnu) && /^cargo "\+\$bo" build/m.test(gnu));
  assert.ok(gnu.indexOf('checkout --detach') < gnu.indexOf('rustup toolchain') && gnu.indexOf('rustup toolchain') < gnu.indexOf('Copy-Item target'));
});

test('a word that is not understood is not passed over', () => {
  const run = (...words) => spawnSync(process.execPath, [fileURLToPath(new URL('../guide.mjs', import.meta.url)), guide, sha, ...words], { encoding: 'utf8' });
  assert.match(run('--gnu').stdout, /rustup toolchain install/);
  // What PowerShell makes of @x where $x is the word itself and no list.
  const letters = run(...'--gnu');
  assert.equal(letters.status, 2);
  assert.equal(letters.stdout, '');
});

test('a command that a window may take otherwise is not taken', () => {
  assert.throws(() => script(text.replace('nguon\\cad3d', 'nguồn\\cad3d'), sha), /plain letters/);
});

test('the commit to build is the one that is given, after the command that asks was tried on a commit that never changes', () => {
  const lines = script(text, sha).split('\n');
  const at = (what) => lines.findIndex((line) => line.startsWith(what));
  const places = ["$lab = 'https://", '$sha = (Invoke-RestMethod', 'if ($sha -cne ', `$sha = '${sha}'`, '$nguon = ', 'git clone', 'git -C "$nguon" checkout --detach $sha'].map(at);
  assert.ok(places.every((p, k) => p >= 0 && (k === 0 || p > places[k - 1])), `${places}`);
  // No name of a branch is left in what runs: it would be another commit tomorrow.
  assert.ok(!lines.some((line) => !line.startsWith('> ') && line.includes('claude/')));
  assert.throws(() => script(text, 'claude/round11-personal'), /40 characters/);
  assert.throws(() => script(text.replace('Invoke-RestMethod', 'Get-Content'), sha), /which commit/);
});

test('a package is there to be verified, and it is the sample of the source', () => {
  const lines = script(text, sha).split('\n');
  const put = lines.findIndex((line) => line.includes('goi-mau'));
  assert.ok(put > 0 && put < lines.findIndex((line) => line.startsWith('& ') && line.includes(' verify ')));
});
