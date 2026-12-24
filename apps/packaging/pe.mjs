// What a Windows program says of itself: the machine it is for, the libraries it asks Windows to
// load, how its parts are loaded, and what is left in the file that is not the program. After the PE
// format as Microsoft publishes it, "PE Format", learn.microsoft.com.
//
//   node apps/packaging/pe.mjs FILE.exe ...
//
// says it of any file, without running it: to hold a program that was received against the
// manifest.json of the folder it came from.

import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';

/** What Windows 10 and later bring with them, of what these programs may ask for. */
const OF_WINDOWS = [
  /^(advapi32|bcrypt|bcryptprimitives|crypt32|kernel32|msvcrt|ntdll|ole32|oleaut32|psapi|secur32|shell32|user32|userenv|ws2_32)\.dll$/i,
  /^api-ms-win-core-[a-z0-9-]+\.dll$/i,
];
const SUBSYSTEMS = { 2: 'windows', 3: 'console' };
/** Of the debug directory and of the resources, the types that say something here. */
const DEBUG = { 2: 'codeview', 12: 'features', 13: 'profile', 14: 'linkTimeCode', 16: 'reproducible', 20: 'extendedCharacteristics' };
const RESOURCES = { 3: 'icon', 14: 'iconGroup', 16: 'version', 24: 'manifest' };

/** The parts of the header that everything below needs, and how to read what is loaded at an address. */
function open(bytes) {
  const u16 = (at) => bytes.readUInt16LE(at);
  const u32 = (at) => bytes.readUInt32LE(at);
  if (u16(0) !== 0x5a4d) throw new Error('not a Windows program: no MZ');
  const pe = u32(0x3c);
  if (u32(pe) !== 0x4550) throw new Error('not a Windows program: no PE');
  const machine = u16(pe + 4);
  const optional = pe + 24;
  if (u16(optional) !== 0x20b) throw new Error('not a 64-bit program');
  const sections = Array.from({ length: u16(pe + 6) }, (_, k) => {
    const at = optional + u16(pe + 20) + 40 * k;
    return {
      name: bytes.toString('latin1', at, at + 8).replace(/\0+$/, ''),
      virtual: u32(at + 8), rva: u32(at + 12), stored: u32(at + 16), raw: u32(at + 20), flags: u32(at + 36),
      size: Math.max(u32(at + 8), u32(at + 16)),
    };
  });
  const holds = (rva) => sections.find((x) => rva >= x.rva && rva < x.rva + x.size);
  const place = (rva) => {
    const s = holds(rva);
    if (!s) throw new Error(`nothing is loaded at ${rva}`);
    return rva - s.rva + s.raw;
  };
  const word = (at) => bytes.toString('latin1', at, bytes.indexOf(0, at));
  const text = (rva) => word(place(rva));
  /** Entry `k` of the data directories: where, and how much. Of the signature, where is a place in the file. */
  const directory = (k) => (k < u32(optional + 108) ? { rva: u32(optional + 112 + 8 * k), size: u32(optional + 116 + 8 * k) } : { rva: 0, size: 0 });
  return { bytes, u16, u32, pe, machine: machine === 0x8664 ? 'x64' : `0x${machine.toString(16)}`, optional, sections, holds, place, word, text, directory };
}

/** What `f` asks of each library: at start, by the import table, or when first used, by the one beside it. */
function asked({ bytes, u32, place, text, directory }, entry, size, name, table) {
  const { rva } = directory(entry);
  const out = [];
  for (let at = rva && place(rva); at && u32(at + name); at += size) {
    const functions = [];
    // Older linkers leave the first table out and the names in the second alone.
    for (let of = place(u32(at + table) || u32(at + 16)); ; of += 8) {
      const one = bytes.readBigUInt64LE(of);
      if (!one) break;
      functions.push(one >> 63n ? `#${one & 0xffffn}` : text(Number(one) + 2));
    }
    out.push({ dll: text(u32(at + name)), functions: functions.sort() });
  }
  return out;
}
const atStart = (f) => asked(f, 1, 20, 12, 0);
const whenUsed = (f) => asked(f, 13, 32, 4, 16);

export function imports(bytes) {
  const f = open(bytes);
  const dlls = [...new Set([...atStart(f), ...whenUsed(f)].map((d) => d.dll))].sort();
  return { machine: f.machine, dlls, foreign: dlls.filter((d) => !OF_WINDOWS.some((w) => w.test(d))) };
}

/** Bits for each byte: near 8 is packed, encrypted or already compressed, code is about 6. */
function entropy(bytes) {
  const seen = new Array(256).fill(0);
  for (const b of bytes) seen[b] += 1;
  const bits = seen.reduce((sum, n) => (n ? sum - (n / bytes.length) * Math.log2(n / bytes.length) : sum), 0);
  return Math.round(bits * 100) / 100;
}

/** Where the part of the file ends that the header tells of, and what stands after it untold. */
function after({ bytes, u32, pe, optional, sections, directory }) {
  let end = Math.max(u32(optional + 60), ...sections.filter((s) => s.stored).map((s) => s.raw + s.stored));
  const [symbols, count] = [u32(pe + 12), u32(pe + 16)];
  // The names of an unstripped build of GNU tools: the table, and the long names with their length.
  if (symbols >= end) end = symbols + 18 * count + u32(symbols + 18 * count);
  const signature = directory(4);
  // A file is filled up with noughts to a round size, and a signature begins at one.
  const left = (from, to) => {
    const rest = bytes.subarray(from, to);
    return rest.length < u32(optional + 36) && rest.every((b) => !b) ? 0 : rest.length;
  };
  const behind = signature.size && signature.rva >= end;
  return { at: end, bytes: behind ? left(end, signature.rva) + left(signature.rva + signature.size) : left(end) };
}

/** SHA-256 of all that a signature is made over: the file without its checksum, without the place
 *  where the header tells of a signature and without the signature. Signing changes none of it. After
 *  "Windows Authenticode Portable Executable Signature Format", Microsoft, 2008. */
function image({ bytes, optional, directory }) {
  const signature = directory(4);
  const end = signature.size ? signature.rva : bytes.length;
  const h = createHash('sha256').update(bytes.subarray(0, optional + 64)).update(bytes.subarray(optional + 68, optional + 144));
  h.update(bytes.subarray(optional + 152, end)).update(Buffer.alloc((8 - (end % 8)) % 8));
  if (signature.size) h.update(bytes.subarray(end + signature.size));
  return h.digest('hex');
}

function debug({ bytes, u32, place, word, directory }) {
  const { rva, size } = directory(6);
  const out = { types: [], symbols: null };
  for (let k = 0; rva && k < Math.floor(size / 28); k += 1) {
    const at = place(rva) + 28 * k;
    const type = u32(at + 12);
    out.types.push(DEBUG[type] ?? type);
    const raw = u32(at + 24);
    if (type !== 2 || bytes.toString('latin1', raw, raw + 4) !== 'RSDS') continue;
    // The name of the file of symbols. A whole path would be the builder's: said, not repeated.
    const whole = word(raw + 24);
    if (whole) out.symbols = { file: whole.split(/[\\/]/).pop(), withFolder: /[\\/]/.test(whole) };
  }
  return out;
}

/** What a person or a scanner may ask of the file, each read from the file and from nothing else. */
export function facts(bytes) {
  const f = open(bytes);
  const { u16, u32, pe, optional, sections, holds, place, directory } = f;
  const stamp = u32(pe + 8);
  const about = debug(f);
  const hashed = about.types.includes('reproducible');
  const how = u16(optional + 70);
  const signature = directory(4);
  const resources = directory(2);
  const types = [];
  if (resources.size) {
    const at = place(resources.rva);
    for (let k = 0; k < u16(at + 12) + u16(at + 14); k += 1) types.push(RESOURCES[u32(at + 16 + 8 * k)] ?? u32(at + 16 + 8 * k));
  }
  return {
    machine: f.machine,
    subsystem: SUBSYSTEMS[u16(optional + 68)] ?? u16(optional + 68),
    linker: `${bytes[optional + 2]}.${bytes[optional + 3]}`,
    // With the mark of a reproducible build it is a part of a hash, not a time.
    stamp: { value: `0x${stamp.toString(16).padStart(8, '0')}`, time: hashed || !stamp ? null : new Date(stamp * 1000).toISOString(), hash: hashed },
    protections: { aslr: Boolean(how & 0x40), highEntropyAslr: Boolean(how & 0x20), dep: Boolean(how & 0x100), controlFlowGuard: Boolean(how & 0x4000) },
    entry: holds(u32(optional + 16))?.name ?? null,
    sections: sections.map((s) => ({
      name: s.name, bytes: s.stored, loaded: s.virtual, entropy: entropy(bytes.subarray(s.raw, s.raw + s.stored)),
      flags: [[0x20000000, 'execute'], [0x40000000, 'read'], [0x80000000, 'write']].filter(([bit]) => (s.flags & bit) !== 0).map(([, name]) => name),
    })),
    imports: atStart(f), delayImports: whenUsed(f),
    debug: about,
    overlay: after(f),
    resources: { bytes: resources.size, types, versionInfo: types.includes('version') },
    signature: { present: signature.size > 0, bytes: signature.size },
    imageSha256: image(f),
  };
}

/** Why a program with these `facts` is not handed over: nothing the build does makes it so. */
export function faults(of) {
  const out = of.sections.filter((s) => s.flags.includes('write') && s.flags.includes('execute')).map((s) => `its section ${s.name} may be written to and run`);
  if (of.overlay.bytes) out.push(`${of.overlay.bytes} bytes stand after its last section, at ${of.overlay.at}, that its header does not tell of`);
  return out;
}

/** How often the folder `path` is named in the file, in either way of writing it: a program built
 *  from absolute paths carries them in what it says when it fails. */
export function mentions(bytes, path) {
  // Letter for byte, so that small letters stand where the great ones did.
  const all = bytes.toString('latin1').toLowerCase();
  const plain = `${path.replace(/[\\/]+$/, '')}/`;
  const ways = new Set([plain.replaceAll('\\', '/'), plain.replaceAll('/', '\\')].flatMap((p) => ['utf8', 'utf16le'].map((code) => Buffer.from(p, code).toString('latin1').toLowerCase())));
  return [...ways].reduce((sum, way) => sum + all.split(way).length - 1, 0);
}

if (process.argv[1] && realpathSync(process.argv[1]) === import.meta.filename) {
  const files = process.argv.slice(2);
  if (!files.length) {
    console.error('node apps/packaging/pe.mjs FILE.exe ...');
    process.exit(2);
  }
  for (const file of files) {
    const bytes = readFileSync(file);
    const of = facts(bytes);
    const { foreign } = imports(bytes);
    console.log(JSON.stringify({ file, bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex'), ...of, foreign, faults: faults(of) }, null, 2));
  }
}
