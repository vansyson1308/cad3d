// A 64-bit Windows program of a few bytes, made from nothing: whole enough to be read, never to be
// run. What a test holds the reader to is what it put in here.

export const [EXECUTE, READ, WRITE] = [0x20000000, 0x40000000, 0x80000000];
/** Where the header has things: the optional header begins at 0x58, the second part of the file at 0x400. */
export const AT = { stamp: 0x48, checksum: 0x98, signature: 0xe8, body: 0x400 };
const ROUND = 0x200;

const u32 = (...values) => {
  const b = Buffer.alloc(4 * values.length);
  values.forEach((v, k) => b.writeUInt32LE(v >>> 0, 4 * k));
  return b;
};
const u64 = (values) => {
  const b = Buffer.alloc(8 * values.length);
  values.forEach((v, k) => b.writeBigUInt64LE(v, 8 * k));
  return b;
};
const word = (text) => Buffer.from(`${text}\0`, 'latin1');

/** The tables of a program, to stand at address `rva` and at `raw` in the file. `asks` and `later`
 *  are `{ 'some.dll': ['A name', 7] }`, `notes` are `[type, bytes]`, `resources` are type numbers. */
export function tables(rva, raw, { asks = {}, later = {}, notes = [], resources = [] } = {}) {
  const parts = [];
  let size = 0;
  const put = (bytes) => {
    const at = size;
    const whole = Buffer.concat([bytes, Buffer.alloc((8 - (bytes.length % 8)) % 8)]);
    parts.push(whole);
    size += whole.length;
    return at;
  };
  const names = (functions) => rva + put(u64([...functions.map((f) => (typeof f === 'number' ? (1n << 63n) | BigInt(f) : BigInt(rva + put(Buffer.concat([Buffer.alloc(2), word(f)]))))), 0n]));
  const directories = {};
  const libraries = (of, line, end) => {
    const lines = Object.entries(of).map(([dll, functions]) => line(names(functions), rva + put(word(dll))));
    return lines.length ? { rva: rva + put(Buffer.concat([...lines, Buffer.alloc(end)])), size: lines.length * end } : undefined;
  };
  directories[1] = libraries(asks, (table, name) => u32(table, 0, 0, name, table), 20);
  directories[13] = libraries(later, (table, name) => u32(1, name, 0, table, table, 0, 0, 0), 32);
  if (notes.length) {
    const lines = notes.map(([type, bytes]) => {
      const at = put(bytes);
      return u32(0, 0, 0, type, bytes.length, rva + at, raw + at);
    });
    directories[6] = { rva: rva + put(Buffer.concat(lines)), size: 28 * lines.length };
  }
  if (resources.length) {
    const head = Buffer.alloc(16);
    head.writeUInt16LE(resources.length, 14);
    directories[2] = { rva: rva + put(Buffer.concat([head, ...resources.map((type) => u32(type, 0))])), size: 16 + 8 * resources.length };
  }
  return { bytes: Buffer.concat(parts), directories };
}

/** What a note of type 2 holds: the name of the file of symbols. */
export const symbols = (name) => Buffer.concat([Buffer.from('RSDS'), Buffer.alloc(20, 1), word(name)]);

/** A program of `sections`, `{ name, flags, bytes }`, the first loaded at 0x1000 and each next one
 *  0x1000 further, with `after` behind the last. */
export function program({ sections, directories = {}, stamp = 0, how = 0x160, subsystem = 3, machine = 0x8664, after = Buffer.alloc(0) }) {
  const head = Buffer.alloc(AT.body);
  head.write('MZ');
  head.writeUInt32LE(0x40, 0x3c);
  head.write('PE\0\0', 0x40);
  head.writeUInt16LE(machine, 0x44);
  head.writeUInt16LE(sections.length, 0x46);
  head.writeUInt32LE(stamp, AT.stamp);
  head.writeUInt16LE(240, 0x54);
  const o = 0x58;
  head.writeUInt16LE(0x20b, o);
  head.set([14, 44], o + 2);
  head.writeUInt32LE(0x1000, o + 16);
  head.writeUInt32LE(0x1000, o + 32);
  head.writeUInt32LE(ROUND, o + 36);
  head.writeUInt32LE(AT.body, o + 60);
  head.writeUInt16LE(subsystem, o + 68);
  head.writeUInt16LE(how, o + 70);
  head.writeUInt32LE(16, o + 108);
  for (const [k, d] of Object.entries(directories)) if (d) head.set(u32(d.rva, d.size), o + 112 + 8 * k);
  let raw = AT.body;
  const bodies = sections.map(({ name, flags, bytes }, k) => {
    const stored = Math.ceil(bytes.length / ROUND) * ROUND;
    const at = o + 240 + 40 * k;
    head.write(name, at);
    head.set(u32(bytes.length, 0x1000 * (k + 1), stored, raw), at + 8);
    head.writeUInt32LE(flags, at + 36);
    raw += stored;
    return Buffer.concat([bytes, Buffer.alloc(stored - bytes.length)]);
  });
  return Buffer.concat([head, ...bodies, after]);
}

/** A program as this project's are: code, and tables that ask Windows for `asks`. */
export function usual({ code = Buffer.from([0xc3]), asks = { 'KERNEL32.dll': ['ExitProcess'] }, ...rest } = {}) {
  const { later, notes, resources, ...more } = rest;
  // One round of code comes first in the file.
  const table = tables(0x2000, AT.body + Math.ceil(code.length / ROUND) * ROUND, { asks, later, notes, resources });
  return program({ sections: [{ name: '.text', flags: READ + EXECUTE, bytes: code }, { name: '.rdata', flags: READ, bytes: table.bytes }], directories: table.directories, ...more });
}

/** `bytes` as they are once signed: what a signer adds, without a signature that means anything. */
export function signed(bytes, signature = Buffer.alloc(24, 7)) {
  const whole = Buffer.concat([bytes, Buffer.alloc((8 - (bytes.length % 8)) % 8), signature]);
  whole.writeUInt32LE(0x1234, AT.checksum);
  whole.set(u32(whole.length - signature.length, signature.length), AT.signature);
  return whole;
}
