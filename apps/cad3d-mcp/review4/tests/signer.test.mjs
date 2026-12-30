// Who has signed a file, as Windows tells it, and what is made of the answer.
//   node --test signer.test.mjs

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { signerOf, wrongWith } from '../resolve.mjs';
import { trouble } from '../trouble.mjs';

const [who, other] = ['CN=Nhà phát hành thử, O=Thử', 'CN=Người khác, O=Thử'];
const none = { signed: 'không có', publisher: null };
const some = { signed: 'có chữ ký nhúng', publisher: who };

test('one that is broken, unknown or not read is never passed over, whatever the package says', () => {
  for (const told of [none, some]) {
    assert.equal(wrongWith(null, told), null); // No such thing on this system.
    assert.equal(wrongWith({ state: 'Unknown', subject: null }, told), 'NOT_READ');
    for (const state of ['HashMismatch', 'NotTrusted', 'UnknownError', 'NotSupportedFileFormat', 'Incompatible', '']) assert.equal(wrongWith({ state, subject: who }, told), 'SIGNATURE_NOT_GOOD', state);
  }
});

test('a good signature and none at all are held to what the package says of the file', () => {
  assert.equal(wrongWith({ state: 'Valid', subject: who }, some), null);
  assert.equal(wrongWith({ state: 'NotSigned', subject: null }, none), null);
  assert.equal(wrongWith({ state: 'NotSigned', subject: null }, { signed: null, publisher: null }), null); // It says nothing, and there is nothing.
  for (const [signer, told] of [
    [{ state: 'NotSigned', subject: null }, some], // The signature was taken out, or never made.
    [{ state: 'NotSigned', subject: null }, { ...none, publisher: who }],
    [{ state: 'Valid', subject: other }, some],
    [{ state: 'Valid', subject: who }, none],
    [{ state: 'Valid', subject: who }, { ...some, publisher: null }],
    [{ state: 'Valid', subject: who }, { signed: null, publisher: null }],
  ]) assert.equal(wrongWith(signer, told), 'SIGNATURE_NOT_AS_TOLD', JSON.stringify([signer, told]));
  for (const code of ['SIGNATURE_NOT_GOOD', 'SIGNATURE_NOT_AS_TOLD']) assert.equal(trouble(code, '').code, code);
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
  assert.match(good.subject, /OpenJS Foundation/);
  assert.match(good.thumbprint, /^[0-9A-F]{40}$/);

  const bytes = readFileSync(process.execPath);
  const changed = Buffer.from(bytes);
  changed[changed.length >> 1] ^= 1;
  writeFileSync(join(folder, 'đổi một byte.exe'), changed);
  const bad = signerOf(join(folder, 'đổi một byte.exe'));
  assert.equal(bad.state, 'HashMismatch');
  assert.equal(wrongWith(bad, { signed: 'có chữ ký nhúng', publisher: good.subject }), 'SIGNATURE_NOT_GOOD');

  // The fifth entry of the data directories says where the signature lies; without it there is none.
  const optional = bytes.readUInt32LE(0x3c) + 24;
  const entry = optional + (bytes.readUInt16LE(optional) === 0x20b ? 112 : 96) + 4 * 8;
  assert.ok(bytes.readUInt32LE(entry) > 0);
  bytes.fill(0, entry, entry + 8);
  writeFileSync(join(folder, 'không ký.exe'), bytes);
  assert.deepEqual(signerOf(join(folder, 'không ký.exe')), { state: 'NotSigned', subject: null, thumbprint: null });
  assert.equal(signerOf(join(folder, 'không có.exe')).state, 'Unknown');
});
