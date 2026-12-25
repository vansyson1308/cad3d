// What a scenario keeps of what was said and drawn, fit to be shown.

import { createHash } from 'node:crypto';

export const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** The PNG file's own keyword `key` (PNG 11.3.4.3). */
export function tag(png, key) {
  for (let at = 8; at < png.length; ) {
    const size = png.readUInt32BE(at);
    const data = png.subarray(at + 8, at + 8 + size);
    if (png.toString('latin1', at + 4, at + 8) === 'tEXt') {
      const [k, v] = data.toString('latin1').split('\0');
      if (k === key) return v;
    }
    at += 12 + size;
  }
  return null;
}

/** What was said, one message a line: `<data>` for the folder `dir`, `<programs>` for the one they were
 * started from, if it is told, and pictures by their checksum. */
export function transcript(said, dir, programs = null) {
  const plain = (v) => {
    if (typeof v === 'string') {
      // The answer of a tool is JSON in a text: its paths are escaped once more on Windows.
      const inner = (path) => JSON.stringify(path).slice(1, -1);
      let t = v.replaceAll(inner(dir), '<data>').replaceAll(dir, '<data>');
      if (programs) t = t.replaceAll(inner(programs), '<programs>').replaceAll(programs, '<programs>');
      t = t.replace(/\\"startCommand\\":\\"(?:[^\\]|\\\\.)*?\\"(?=[,}])/g, '');
      return t;
    }
    if (Array.isArray(v)) return v.map(plain);
    if (v && typeof v === 'object') {
      if (v.type === 'image')
        return { ...v, data: `<PNG, SHA-256 ${sha256(Buffer.from(v.data, 'base64'))}, in the pictures beside>` };
      const kept = Object.entries(v).filter(([k]) => k !== 'startCommand');
      return Object.fromEntries(kept.map(([k, x]) => [k, plain(x)]));
    }
    return v;
  };
  return said
    .map((m) => {
      const r = m.result;
      // Said twice, once as text and once as JSON: once is enough to read.
      if (r?.structuredContent) r.content = ['the same as text'];
      return `${JSON.stringify(plain(m))}\n`;
    })
    .join('');
}
