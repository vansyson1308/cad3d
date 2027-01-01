// What the check of the whole life of a package holds on to when it judges a removal. The life itself needs a
// package and is run on one in `connect-proof`.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { sha256 } from '../../connect/store.mjs';
import { SETTINGS, asBefore, entriesIn, filesOf } from '../life.mjs';

const CODEX = `${SETTINGS.codex}\n[mcp_servers.hardware-studio-lab]\ncommand = "a"\nargs = []\n\n[mcp_servers.hardware-studio-cad]\ncommand = "b"\nargs = []\n`;
const desktop = (change) => {
  const all = JSON.parse(SETTINGS.desktop);
  change(all);
  return JSON.stringify(all);
};
const both = (all) => Object.assign(all.mcpServers, { 'hardware-studio-lab': { command: 'a' }, 'hardware-studio-cad': { command: 'b' } });
const changed = (e) => e.trouble === 'CONFIG_CHANGED';

test('the two entries of the app are seen beside the one of somebody else', () => {
  assert.deepEqual(entriesIn('codex', CODEX), ['hardware-studio-cad', 'hardware-studio-lab']);
  assert.deepEqual(entriesIn('desktop', desktop(both)), ['hardware-studio-cad', 'hardware-studio-lab']);
  for (const client of ['codex', 'desktop']) assert.deepEqual(entriesIn(client, SETTINGS[client]), []);
});

test('whatever belongs to the person may not change while ours stand there', () => {
  assert.throws(() => entriesIn('codex', CODEX.replace('"--giu"', '"--bo"')), changed);
  assert.throws(() => entriesIn('codex', CODEX.replace('# Ghi chú của chủ máy\n', '')), changed);
  assert.throws(() => entriesIn('desktop', desktop((all) => { both(all); delete all.mcpServers['nguoi-khac']; })), changed);
  assert.throws(() => entriesIn('desktop', desktop((all) => { both(all); all.globalShortcut = ''; })), changed);
});

test('after a removal the settings are what they were, and an entry that stays is seen', () => {
  for (const client of ['codex', 'desktop']) assert.ok(asBefore(client, SETTINGS[client]));
  // Claude Desktop's are written anew: what they say counts, not how they are laid out.
  assert.ok(asBefore('desktop', desktop(() => {})));
  assert.ok(!asBefore('codex', CODEX));
  assert.ok(!asBefore('codex', SETTINGS.codex.trimEnd()));
  assert.ok(!asBefore('desktop', desktop((all) => { all.mcpServers['hardware-studio-cad'] = { command: 'b' }; })));
  assert.ok(!asBefore('desktop', desktop((all) => { all.mcpServers = {}; })));
});

test('a file of the package is found wherever it lies and whatever it is called, and nothing else is', () => {
  const folder = mkdtempSync(join(tmpdir(), 'vòng đời '));
  try {
    mkdirSync(join(folder, 'a', 'b'), { recursive: true });
    writeFileSync(join(folder, 'a', 'b', 'tên khác.bin'), 'a program');
    writeFileSync(join(folder, 'bản vẽ.json'), '{"của": "người dùng"}');
    writeFileSync(join(folder, 'a', 'trống'), '');
    const digests = new Set([sha256('a program'), sha256('')]);
    assert.deepEqual(filesOf(folder, digests), ['a/b/tên khác.bin']);
    assert.deepEqual(filesOf(join(folder, 'không có'), digests), []);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test('a call that makes no sense is code 2 and starts nothing', () => {
  const life = fileURLToPath(new URL('../life.mjs', import.meta.url));
  const on = (...args) => spawnSync(process.execPath, [life, ...args], { encoding: 'utf8' });
  assert.equal(on().status, 2);
  const r = on('--package', 'a', '--old-package', 'b', '--temp', 'c', '--out', 'không có.json', '--package-sha256', 'ABC');
  assert.equal(r.status, 2);
  assert.match(r.stderr, /64 digits/);
});
