import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { facts, faults, imports, mentions } from '../pe.mjs';
import { AT, EXECUTE, READ, WRITE, program, signed, symbols, usual } from './program.mjs';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

test('libraries asked for at start and when first used, by name and by number', () => {
  const p = usual({ asks: { 'KERNEL32.dll': ['WriteFile', 'CreateFileW'], 'WS2_32.dll': [23] }, later: { 'ole32.dll': ['CoInitializeEx'] } });
  assert.deepEqual(imports(p), { machine: 'x64', dlls: ['KERNEL32.dll', 'WS2_32.dll', 'ole32.dll'], foreign: [] });
  const f = facts(p);
  assert.deepEqual(f.imports, [{ dll: 'KERNEL32.dll', functions: ['CreateFileW', 'WriteFile'] }, { dll: 'WS2_32.dll', functions: ['#23'] }]);
  assert.deepEqual(f.delayImports, [{ dll: 'ole32.dll', functions: ['CoInitializeEx'] }]);
  assert.deepEqual(faults(f), []);
});

test('a library Windows does not bring is foreign, however it is asked for', () => {
  assert.deepEqual(imports(usual({ asks: { 'KERNEL32.dll': ['ExitProcess'], 'VCRUNTIME140.dll': ['memcpy'] } })).foreign, ['VCRUNTIME140.dll']);
  assert.deepEqual(imports(usual({ later: { 'other.dll': ['go'] } })).foreign, ['other.dll']);
  assert.deepEqual(imports(program({ sections: [{ name: '.text', flags: READ + EXECUTE, bytes: Buffer.from([0xc3]) }] })).dlls, []);
});

test('sections: sizes, rights, and how near to noise', () => {
  const each = Buffer.from(Array.from({ length: 512 }, (_, k) => k % 256));
  const halves = Buffer.concat([Buffer.alloc(256, 1), Buffer.alloc(256, 2)]);
  const f = facts(program({ sections: [
    { name: '.text', flags: READ + EXECUTE, bytes: each },
    { name: '.data', flags: READ + WRITE, bytes: halves },
    { name: '.rdata', flags: READ, bytes: Buffer.alloc(513, 5) },
  ] }));
  // 256 values as often as each other are 8 bits, two are 1; 513 of one byte and 511 noughts beside
  // them are the entropy of a coin that falls so.
  const [p, q] = [513 / 1024, 511 / 1024];
  assert.deepEqual(f.sections.map((s) => s.entropy), [8, 1, Math.round(-100 * (p * Math.log2(p) + q * Math.log2(q))) / 100]);
  assert.deepEqual(f.sections.map((s) => [s.name, s.bytes, s.loaded, s.flags.join(' ')]), [
    ['.text', 512, 512, 'execute read'], ['.data', 512, 512, 'read write'], ['.rdata', 1024, 513, 'read'],
  ]);
  assert.equal(f.entry, '.text');
});

test('a section that may be written to and run is a fault, and is named', () => {
  const f = facts(program({ sections: [{ name: 'UPX1', flags: READ + WRITE + EXECUTE, bytes: Buffer.alloc(8, 1) }] }));
  assert.equal(faults(f).length, 1);
  assert.match(faults(f)[0], /UPX1/);
});

test('what stands after the last section is counted, and noughts that fill it up are not', () => {
  const plain = usual();
  assert.deepEqual(facts(plain).overlay, { at: plain.length, bytes: 0 });
  assert.equal(facts(usual({ after: Buffer.alloc(511) })).overlay.bytes, 0);
  // As many as fill up nothing any more, or one that is no nought.
  assert.equal(facts(usual({ after: Buffer.alloc(512) })).overlay.bytes, 512);
  const more = facts(usual({ after: Buffer.from('PK\x03\x04') }));
  assert.deepEqual(more.overlay, { at: plain.length, bytes: 4 });
  assert.match(faults(more)[0], /^4 bytes/);
});

test('a signature is seen, is no overlay, and hides none', () => {
  const plain = usual();
  const s = facts(signed(plain));
  assert.deepEqual([facts(plain).signature, s.signature], [{ present: false, bytes: 0 }, { present: true, bytes: 24 }]);
  assert.deepEqual([s.overlay.bytes, faults(s)], [0, []]);
  assert.equal(facts(signed(usual({ after: Buffer.from('sixteen bytes ok') }))).overlay.bytes, 16);
  assert.equal(facts(Buffer.concat([signed(plain), Buffer.from('behind')])).overlay.bytes, 6);
});

test('signing changes the file and not the image, and one byte of the program changes both', () => {
  const plain = usual();
  const after = signed(plain);
  assert.notEqual(sha256(plain), sha256(after));
  assert.equal(facts(after).imageSha256, facts(plain).imageSha256);
  // The same with the three left out by hand: four bytes of checksum, eight of the signature's place.
  const cut = Buffer.concat([plain.subarray(0, AT.checksum), plain.subarray(AT.checksum + 4, AT.signature), plain.subarray(AT.signature + 8)]);
  assert.equal(facts(plain).imageSha256, sha256(cut));
  const other = Buffer.from(plain);
  other[AT.body] ^= 1;
  assert.notEqual(facts(other).imageSha256, facts(plain).imageSha256);
  assert.notEqual(facts(signed(other)).imageSha256, facts(plain).imageSha256);
});

test('when it was linked, or that the number is no time', () => {
  // 2^30 seconds after the beginning of 1970.
  assert.deepEqual(facts(usual({ stamp: 2 ** 30 })).stamp, { value: '0x40000000', time: '2004-01-10T13:37:04.000Z', hash: false });
  assert.deepEqual(facts(usual({ stamp: 2 ** 30, notes: [[16, Buffer.alloc(36, 3)]] })).stamp, { value: '0x40000000', time: null, hash: true });
  assert.equal(facts(usual()).stamp.time, null);
});

test('the file of symbols is named without the folder it is in, and that it had one is said', () => {
  assert.deepEqual(facts(usual({ notes: [[2, symbols('plate_studio.pdb')]] })).debug, { types: ['codeview'], symbols: { file: 'plate_studio.pdb', withFolder: false } });
  const f = facts(usual({ notes: [[2, symbols('C:\\Users\\ai do\\x\\plate_studio.pdb')], [13, Buffer.alloc(4)], [99, Buffer.alloc(4)]] }));
  assert.deepEqual(f.debug, { types: ['codeview', 'profile', 99], symbols: { file: 'plate_studio.pdb', withFolder: true } });
  assert.ok(!JSON.stringify(f).includes('ai do'));
});

test('protections, subsystem and linker as the header says them', () => {
  const f = facts(usual({ how: 0x4160 }));
  assert.deepEqual(f.protections, { aslr: true, highEntropyAslr: true, dep: true, controlFlowGuard: true });
  assert.deepEqual(facts(usual({ how: 0x40, subsystem: 2 })).protections, { aslr: true, highEntropyAslr: false, dep: false, controlFlowGuard: false });
  assert.deepEqual([f.subsystem, facts(usual({ subsystem: 2 })).subsystem, f.linker], ['console', 'windows', '14.44']);
});

test('whether it says its version, and what else it carries', () => {
  assert.deepEqual(facts(usual()).resources, { bytes: 0, types: [], versionInfo: false });
  assert.deepEqual(facts(usual({ resources: [16, 24] })).resources, { bytes: 32, types: ['version', 'manifest'], versionInfo: true });
  assert.equal(facts(usual({ resources: [24, 10] })).resources.versionInfo, false);
});

test('a folder is found in both ways of writing it, whatever the size of its letters, and only whole', () => {
  const says = (...all) => usual({ code: Buffer.concat(all) });
  const home = 'C:\\Users\\Người dựng';
  const p = says(Buffer.from('c:/users/Người dựng/.cargo/registry\0C:\\Users\\Người dựng\\x\0'), Buffer.from('C:\\Users\\Người dựng\\y', 'utf16le'));
  assert.equal(mentions(p, home), 3);
  assert.equal(mentions(p, `${home}\\`), 3);
  assert.equal(mentions(says(Buffer.from('C:\\Users\\Người dựng khác\\x')), home), 0);
  assert.equal(mentions(says(Buffer.from('/root/.cargo\0/roots/x')), '/root'), 1);
});

test('what is no such program is refused', () => {
  assert.throws(() => facts(Buffer.from('\x7fELF'.padEnd(64))), /no MZ/);
  const old = usual();
  old.writeUInt16LE(0x10b, 0x58);
  assert.throws(() => facts(old), /not a 64-bit/);
  assert.equal(imports(usual({ machine: 0xaa64 })).machine, '0xaa64');
});

test('from the command line it says it of a file, by the checksum of the file', () => {
  const dir = mkdtempSync(join(tmpdir(), 'cad3d-pe-'));
  try {
    const at = join(dir, 'một tệp.exe');
    writeFileSync(at, signed(usual()));
    const tool = join(import.meta.dirname, '..', 'pe.mjs');
    const r = spawnSync(process.execPath, [tool, at], { encoding: 'utf8' });
    assert.equal(r.status, 0, r.stderr);
    const said = JSON.parse(r.stdout);
    assert.deepEqual([said.sha256, said.imageSha256, said.faults, said.foreign], [sha256(signed(usual())), facts(usual()).imageSha256, [], []]);
    assert.equal(spawnSync(process.execPath, [tool]).status, 2);
  } finally {
    rmSync(dir, { recursive: true });
  }
});
