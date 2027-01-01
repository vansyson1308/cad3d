import assert from 'node:assert/strict';
import { test } from 'node:test';
import { crc32, deflateSync } from 'node:zlib';

import { wordsIn } from '../pictures.mjs';

const piece = (kind, data) => {
  const [size, sum, body] = [Buffer.alloc(4), Buffer.alloc(4), Buffer.concat([Buffer.from(kind, 'latin1'), data])];
  size.writeUInt32BE(data.length);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([size, body, sum]);
};
const HEAD = Buffer.from('\x89PNG\r\n\x1a\n', 'latin1');
const png = (...pieces) => Buffer.concat([HEAD, piece('IHDR', Buffer.from([0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0])), ...pieces, piece('IDAT', deflateSync(Buffer.from([0, 0]))), piece('IEND', Buffer.alloc(0))]);
const b = (...x) => Buffer.concat(x.map((v) => (typeof v === 'string' ? Buffer.from(v, 'utf8') : v)));
const FOLDER = '/home/ân-bình/Kho thử';

test('a picture without words has none', () => assert.deepEqual(wordsIn(png()), { words: [], unread: [] }));

for (const [what, one] of [
  ['tEXt', piece('tEXt', b('Title\0', FOLDER))],
  ['zTXt', piece('zTXt', b('Title\0\0', deflateSync(Buffer.from(FOLDER))))],
  ['iTXt', piece('iTXt', b('Title\0\0\0vi\0Tên\0', FOLDER))],
  ['iTXt that is packed', piece('iTXt', b('Title\0\x01\0vi\0Tên\0', deflateSync(Buffer.from(FOLDER))))],
]) test(`${what}: a folder in it is read`, () => {
  const { words, unread } = wordsIn(png(one));
  assert.ok(words.includes(FOLDER), JSON.stringify(words));
  assert.deepEqual(unread, []);
});

test('what cannot be read is told of, and is never taken for empty', () => {
  assert.deepEqual(wordsIn(png(piece('eXIf', b(FOLDER)))).unread, ['mục eXIf']);
  assert.deepEqual(wordsIn(png(piece('zTXt', b('Title\0\0', FOLDER)))).unread, ['mục zTXt']);
  assert.deepEqual(wordsIn(b(png(), FOLDER)).unread, ['còn byte sau ảnh']);
  assert.deepEqual(wordsIn(png().subarray(0, 60)).unread, ['bị cắt ngang']);
  assert.deepEqual(wordsIn(b(FOLDER)).unread, ['không phải PNG']);
});
