// Who has signed a file, as Windows tells it, and what is made of the answer.
//   node --test signer.test.mjs

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { signerOf, wrongWith } from '../resolve.mjs';

test('a good signature and none at all are told; one that is broken, unknown or not read is never passed over', () => {
  assert.equal(wrongWith(null), null);
  for (const state of ['Valid', 'NotSigned']) assert.equal(wrongWith({ state }), null, state);
  assert.equal(wrongWith({ state: 'Unknown' }), 'NOT_READ');
  for (const state of ['HashMismatch', 'NotTrusted', 'UnknownError', 'NotSupportedFileFormat', 'Incompatible', '']) assert.equal(wrongWith({ state }), 'SIGNATURE_NOT_GOOD', state);
});

test('on this machine: a signed program, the same with one byte changed, and the same without its signature', { skip: process.platform !== 'win32' && 'chỉ Windows đọc chữ ký kèm tệp' }, (t) => {
  // The Node of its makers is signed. PowerShell 7 hands on the folders of its modules: so does this.
  const was = process.env.PSModulePath;
  process.env.PSModulePath = `C:\\Program Files\\PowerShell\\7\\Modules;${was ?? ''}`;
  const folder = mkdtempSync(join(tmpdir(), 'Chữ ký '));
  t.after(() => {
    if (was === undefined) delete process.env.PSModulePath;
    else process.env.PSModulePath = was;
    rmSync(folder, { recursive: true, force: true });
  });
  const good = signerOf(process.execPath);
  assert.equal(good.state, 'Valid');
  assert.ok(good.subject && /^[0-9A-F]{40}$/.test(good.thumbprint), JSON.stringify(good));

  const bytes = readFileSync(process.execPath);
  const changed = Buffer.from(bytes);
  changed[changed.length >> 1] ^= 1;
  writeFileSync(join(folder, 'đổi một byte.exe'), changed);
  const bad = signerOf(join(folder, 'đổi một byte.exe'));
  assert.equal(bad.state, 'HashMismatch');
  assert.equal(wrongWith(bad), 'SIGNATURE_NOT_GOOD');

  // The fifth entry of the data directories says where the signature lies; without it there is none.
  const optional = bytes.readUInt32LE(0x3c) + 24;
  const entry = optional + (bytes.readUInt16LE(optional) === 0x20b ? 112 : 96) + 4 * 8;
  assert.ok(bytes.readUInt32LE(entry) > 0);
  bytes.fill(0, entry, entry + 8);
  writeFileSync(join(folder, 'không ký.exe'), bytes);
  assert.deepEqual(signerOf(join(folder, 'không ký.exe')), { state: 'NotSigned', subject: null, thumbprint: null });
  assert.equal(signerOf(join(folder, 'không có.exe')).state, 'Unknown');
});
