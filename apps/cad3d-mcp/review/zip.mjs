// A ZIP file taken apart into a new folder, with nothing but Node: for a `.mcpb`, which is one. The list
// at the end of the file is what counts (APPNOTE 6.3, 4.3.12 and 4.3.16). It is read whole before a
// byte is written, and one name in it that would lie elsewhere than below the folder refuses all of it.

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { crc32, inflateRawSync } from 'node:zlib';

import { fault } from './trouble.mjs';

const no = (why) => {
  throw fault('PLUGIN_NOT_READ', `tệp ZIP: ${why}`);
};
/** What a plugin may weigh at most: far more than any that is only text. */
const [MOST_FILES, MOST_BYTES] = [10_000, 256 * 2 ** 20];

/** A name that is safe on Windows as well as here, wherever this runs. */
function safe(name) {
  if (!name || name.startsWith('/') || /[\\:\0<>"|?*]/.test(name)) return false;
  return name.split('/').every((p, k, all) => (p === '' ? k === all.length - 1 && k > 0 : p !== '.' && p !== '..' && !/[. ]$/.test(p) && !/^(con|prn|aux|nul|com\d|lpt\d)(\.|$)/i.test(p)));
}

/** Every file in `bytes`: its name and its bytes, in the order of the list. */
export function filesIn(bytes) {
  const end = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 5, 6]));
  if (end < 0 || end + 22 > bytes.length) no('không phải tệp ZIP');
  const [count, start] = [bytes.readUInt16LE(end + 10), bytes.readUInt32LE(end + 16)];
  if (count === 0xffff || start === 0xffffffff) no('ZIP64, không đọc ở đây');
  if (count > MOST_FILES) no(`có ${count} mục`);
  const [found, names] = [[], new Set()];
  let [at, whole] = [start, 0];
  for (let k = 0; k < count; k += 1) {
    if (at + 46 > end || bytes.readUInt32LE(at) !== 0x02014b50) no('danh mục không trọn');
    const [flags, how, sum, packed, size, long, extra, note, from] = [bytes.readUInt16LE(at + 8), bytes.readUInt16LE(at + 10), bytes.readUInt32LE(at + 16), bytes.readUInt32LE(at + 20), bytes.readUInt32LE(at + 24), bytes.readUInt16LE(at + 28), bytes.readUInt16LE(at + 30), bytes.readUInt16LE(at + 32), bytes.readUInt32LE(at + 42)];
    const [made, mode] = [bytes[at + 5], bytes.readUInt32LE(at + 38) >>> 16];
    const name = bytes.toString('utf8', at + 46, at + 46 + long);
    at += 46 + long + extra + note;
    if (!safe(name)) no(`tên không an toàn: ${JSON.stringify(name)}`);
    // On a file system that does not tell the case of letters two of these would be one.
    if (names.has(name.toLowerCase())) no(`hai mục cùng tên: ${name}`);
    names.add(name.toLowerCase());
    if (made === 3 && (mode & 0o170000) === 0o120000) no(`liên kết: ${name}`);
    if (flags & 1) no(`có mật khẩu: ${name}`);
    if (name.endsWith('/')) continue;
    if (![0, 8].includes(how)) no(`cách nén lạ: ${name}`);
    whole += size;
    if (whole > MOST_BYTES) no('giải ra quá lớn');
    if (from + 30 > bytes.length || bytes.readUInt32LE(from) !== 0x04034b50) no(`mất phần đầu của ${name}`);
    const data = from + 30 + bytes.readUInt16LE(from + 26) + bytes.readUInt16LE(from + 28);
    const raw = bytes.subarray(data, data + packed);
    let out;
    try {
      out = how ? inflateRawSync(raw, { maxOutputLength: size + 1 }) : Buffer.from(raw);
    } catch {
      no(`không giải được ${name}`);
    }
    if (out.length !== size || crc32(out) !== sum) no(`nội dung của ${name} không đúng như danh mục`);
    found.push({ name, bytes: out });
  }
  return found;
}

/** Writes all of `bytes` below `folder`, which is new: how many files it was. */
export function unpack(bytes, folder) {
  const all = filesIn(bytes);
  mkdirSync(folder, { recursive: true });
  for (const f of all) {
    const to = join(folder, ...f.name.split('/'));
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, f.bytes, { flag: 'wx' });
  }
  return all.length;
}
