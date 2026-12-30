// What a PNG says beside its pixels. The programs write the number of the sample, the draft and its hash
// there, which is right; a folder or the name of an account would be there just as unseen, so the words are
// read and held to the same rule as every other file.

import { inflateSync } from 'node:zlib';

// Colours, sizes and the pixels themselves. `eXIf` and whatever is not known here is not let through unread.
const NO_WORDS = new Set(['IHDR', 'PLTE', 'IDAT', 'IEND', 'tRNS', 'gAMA', 'cHRM', 'sRGB', 'pHYs', 'bKGD', 'sBIT', 'tIME']);
const MOST = 1 << 20;

/** `{ words, unread }`: every text of the picture, and what could not be read as one. */
export function wordsIn(bytes) {
  const [words, unread] = [[], []];
  if (bytes.subarray(0, 8).toString('latin1') !== '\x89PNG\r\n\x1a\n') return { words, unread: ['không phải PNG'] };
  let at = 8;
  let last = '';
  while (last !== 'IEND') {
    const size = at + 12 <= bytes.length ? bytes.readUInt32BE(at) : Infinity;
    if (at + 12 + size > bytes.length) return { words, unread: [...unread, 'bị cắt ngang'] };
    last = bytes.toString('latin1', at + 4, at + 8);
    const data = bytes.subarray(at + 8, at + 8 + size);
    at += 12 + size;
    if (NO_WORDS.has(last)) continue;
    const end = data.indexOf(0);
    try {
      if (end < 0) throw new Error('no name');
      const name = data.toString('latin1', 0, end);
      if (last === 'tEXt') words.push(name, data.toString('latin1', end + 1), data.toString('utf8', end + 1));
      else if (last === 'zTXt') words.push(name, inflateSync(data.subarray(end + 2), { maxOutputLength: MOST }).toString('utf8'));
      else if (last === 'iTXt') {
        const language = data.indexOf(0, end + 3);
        const again = data.indexOf(0, language + 1);
        if (language < 0 || again < 0) throw new Error('no text');
        const text = data.subarray(again + 1);
        words.push(name, data.toString('utf8', language + 1, again), (data[end + 1] ? inflateSync(text, { maxOutputLength: MOST }) : text).toString('utf8'));
      } else throw new Error('not known');
    } catch {
      unread.push(`mục ${last.replace(/[^\w]/g, '?')}`);
    }
  }
  if (at !== bytes.length) unread.push('còn byte sau ảnh');
  return { words, unread };
}
