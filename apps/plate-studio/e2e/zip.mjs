// Reads a ZIP with nothing but Node, so that a package is looked at by code that did not make it.

import { readFile } from 'node:fs/promises';
import { inflateRawSync } from 'node:zlib';

export async function unzip(file) {
  const b = await readFile(file);
  let end = b.length - 22;
  while (end >= 0 && b.readUInt32LE(end) !== 0x06054b50) end -= 1;
  if (end < 0) throw new Error('not a ZIP');
  let at = b.readUInt32LE(end + 16);
  const out = {};
  for (let n = b.readUInt16LE(end + 10); n > 0; n -= 1) {
    if (b.readUInt32LE(at) !== 0x02014b50) throw new Error('a broken directory');
    const method = b.readUInt16LE(at + 10);
    const packed = b.readUInt32LE(at + 20);
    const [name, extra, comment] = [28, 30, 32].map((o) => b.readUInt16LE(at + o));
    const local = b.readUInt32LE(at + 42);
    const from = local + 30 + b.readUInt16LE(local + 26) + b.readUInt16LE(local + 28);
    const data = b.subarray(from, from + packed);
    out[b.toString('utf8', at + 46, at + 46 + name)] = method === 0 ? data : inflateRawSync(data);
    at += 46 + name + extra + comment;
  }
  return out;
}
