// What a Windows program says of itself in its header: the machine it is for and the libraries it
// asks Windows to load. After the PE format as Microsoft publishes it, "PE Format", learn.microsoft.com.

/** What Windows 10 and later bring with them, of what these programs may ask for. */
const OF_WINDOWS = [
  /^(advapi32|bcrypt|bcryptprimitives|crypt32|kernel32|msvcrt|ntdll|ole32|oleaut32|psapi|secur32|shell32|user32|userenv|ws2_32)\.dll$/i,
  /^api-ms-win-core-[a-z0-9-]+\.dll$/i,
];

export function imports(bytes) {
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
    return { size: Math.max(u32(at + 8), u32(at + 16)), rva: u32(at + 12), raw: u32(at + 20) };
  });
  const place = (rva) => {
    const s = sections.find((x) => rva >= x.rva && rva < x.rva + x.size);
    if (!s) throw new Error(`nothing is loaded at ${rva}`);
    return rva - s.rva + s.raw;
  };
  const text = (rva) => {
    const at = place(rva);
    return bytes.toString('latin1', at, bytes.indexOf(0, at));
  };
  // The import table, and beside it the one of libraries that are loaded when first used.
  const list = (entry, size, name) => {
    const rva = u32(optional + 112 + 8 * entry);
    const out = [];
    for (let at = rva && place(rva); at && u32(at + name); at += size) out.push(text(u32(at + name)));
    return out;
  };
  const dlls = [...new Set([...list(1, 20, 12), ...list(13, 32, 4)])].sort();
  return { machine: machine === 0x8664 ? 'x64' : `0x${machine.toString(16)}`, dlls, foreign: dlls.filter((d) => !OF_WINDOWS.some((w) => w.test(d))) };
}
