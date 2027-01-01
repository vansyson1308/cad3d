// The side of whoever calls `plate-studio verify`: a digit's package with the right trace, with none,
// with that of another run, and with one thing wrong at a time. The program is the real one, called as
// another application calls it, and so are the packages: they are the ones kept in the fixtures.

import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { crc32 } from 'node:zlib';

import { claims, evidence, linkOf } from '../../cad3d-mcp/scenario/evidence.mjs';
import { program } from './app.mjs';
import { unzip } from './zip.mjs';

const at = (path) => fileURLToPath(new URL(`../../${path}`, import.meta.url));
const DIGIT = at('cad3d-mcp/fixtures/morph-one/goi-R1_mask127-63_60deg.zip');
const TRACE = at('cad3d-mcp/fixtures/morph-one/segment-tu-nhap.json');
const LINK = at('cad3d-mcp/fixtures/morph-one/lien-ket-trace.json');
const SCRIPT = at('cad3d-mcp/scenario/evidence.mjs');
// Another run of the same firmware, of the same first digit.
const OTHER = at('cad3d-mcp/fixtures/morph-one/segment-hai-so-8.json');

let dir;
before(async () => {
  // As a path on a machine of its owner may be.
  dir = join(await mkdtemp(join(tmpdir(), 'evidence-')), 'hồ sơ của Ân');
  await mkdir(dir);
});
after(() => rm(join(dir, '..'), { recursive: true, force: true }));

async function put(name, bytes) {
  const file = join(dir, name);
  await writeFile(file, bytes);
  return file;
}

/** A ZIP of these files, each kept as it is. */
function zipped(files) {
  const [bodies, heads] = [[], []];
  let from = 0;
  for (const [path, data] of Object.entries(files)) {
    const name = Buffer.from(path);
    const same = Buffer.alloc(26);
    same.writeUInt16LE(20, 0);
    same.writeUInt16LE(0x0800, 2);
    same.writeUInt16LE(0x21, 8);
    same.writeUInt32LE(crc32(data), 10);
    same.writeUInt32LE(data.length, 14);
    same.writeUInt32LE(data.length, 18);
    same.writeUInt16LE(name.length, 22);
    const body = Buffer.concat([Buffer.from('PK\x03\x04', 'latin1'), same, name, data]);
    const more = Buffer.alloc(14);
    more.writeUInt32LE(from, 10);
    heads.push(Buffer.concat([Buffer.from('PK\x01\x02\x14\x00', 'latin1'), same, more, name]));
    bodies.push(body);
    from += body.length;
  }
  const list = Buffer.concat(heads);
  const end = Buffer.alloc(18);
  end.writeUInt16LE(heads.length, 4);
  end.writeUInt16LE(heads.length, 6);
  end.writeUInt32LE(list.length, 8);
  end.writeUInt32LE(from, 12);
  return Buffer.concat([...bodies, list, Buffer.from('PK\x05\x06', 'latin1'), end]);
}

/** The digit's package with another manifest. No checksum is left wrong: the manifest is in no list. */
async function manifested(name, change) {
  const files = await unzip(DIGIT);
  const manifest = JSON.parse(files['manifest.json'].toString('utf8'));
  change(manifest);
  files['manifest.json'] = Buffer.from(JSON.stringify(manifest, null, 2));
  return put(name, zipped(files));
}

/** Runs the script as a program: its exit code and what it wrote. */
const run = (...args) =>
  new Promise((done) => {
    execFile(process.execPath, [SCRIPT, ...args], { encoding: 'utf8' }, (error, stdout, stderr) => done({ code: error ? error.code : 0, stdout, stderr }));
  });

const short = (e) => [e.verdict, e.geometryVerified, e.traceVerified, e.traceState];

test('the trace the digit was taken from: the geometry and the trace both hold, the mechanism is open', async () => {
  const e = await evidence(program, DIGIT, { trace: TRACE, link: JSON.parse(await readFile(LINK, 'utf8')) });
  assert.deepEqual(short(e), ['PASS', true, true, 'verified']);
  assert.equal(e.linkVerified, true);
  assert.deepEqual(e.notChecked, ['mechanism', 'observed-faces', 'author']);
  assert.deepEqual(e.calls.map((c) => [c.argv.slice(1), c.exitCode]), [[['verify', DIGIT], 0], [['verify', DIGIT, TRACE], 0]]);
  // By the bytes of the file, not by what they mean.
  assert.equal(e.trace.sha256, e.package.claims.traceSha256);
});

test('no trace: the geometry holds, and that is no pass', async () => {
  const e = await evidence(program, DIGIT);
  assert.deepEqual(short(e), ['INCOMPLETE', true, null, 'missing']);
  assert.equal((await run(program, DIGIT)).code, 3);
});

test('a trace of another run, or the same figures written anew, is not the file it was taken from', async () => {
  assert.deepEqual(short(await evidence(program, DIGIT, { trace: OTHER })), ['FAIL', true, false, 'refused']);
  const anew = await put('viết lại.json', JSON.stringify(JSON.parse(await readFile(TRACE, 'utf8')), null, 2));
  assert.deepEqual(short(await evidence(program, DIGIT, { trace: anew })), ['FAIL', true, false, 'refused']);
  // What tells of a trace is none.
  const told = await put('tóm tắt.json', JSON.stringify({ digits: [8, 0], masks: [127, 63] }));
  assert.deepEqual(short(await evidence(program, DIGIT, { trace: told })), ['FAIL', true, false, 'refused']);
  assert.deepEqual(short(await evidence(program, DIGIT, { trace: await put('rỗng.json', '') })), ['FAIL', true, false, 'refused']);
});

test('one bit of the trace, also where the package was made to name the changed file', async () => {
  const text = await readFile(TRACE, 'utf8');
  const { masks } = JSON.parse(text);
  // The sample the digit stands at, with its bar g on, and the one before with its bar a off.
  for (const [name, k, bit] of [['mẫu 2', 1, 64], ['mẫu 1', 0, 1]]) {
    const changed = masks.with(k, masks[k] ^ bit);
    const bytes = Buffer.from(text.replace(`"masks":[${masks}]`, `"masks":[${changed}]`));
    const trace = await put(`${name}.json`, bytes);
    assert.notEqual(bytes.toString(), text);
    assert.deepEqual(short(await evidence(program, DIGIT, { trace })), ['FAIL', true, false, 'refused'], name);
    const { trace: { sha256 } } = linkOf(await readFile(DIGIT), bytes);
    const file = await manifested(`${name}.zip`, (m) => Object.assign(m.stand.of, { sha256, trace: `s-${sha256.slice(0, 16)}` }));
    assert.deepEqual(short(await evidence(program, file, { trace })), ['FAIL', true, false, 'refused'], `${name}, named`);
  }
  // One bit in the package itself.
  const bytes = await readFile(DIGIT);
  bytes[bytes.length >> 1] ^= 1;
  assert.deepEqual(short(await evidence(program, await put('một bit.zip', bytes), { trace: TRACE })), ['FAIL', false, null, 'not-checked']);
});

test('a wrong sample, or a wrong digit over a mask that looks right, is only found with the trace', async () => {
  const cases = [
    // 8-0-8-6-1-9: the fourth is a 6, the seventh is not there.
    ['mẫu 4', (m) => { m.stand.of.sample = 4; }],
    ['mẫu 7', (m) => { m.stand.of.sample = 7; }],
    // The mask is that of a 0 and says so; the package claims that an 8 was sent.
    ['số 8', (m) => { m.stand.of.digit = 8; }],
    ['nguồn khác', (m) => { m.stand.of.source = 'fixture'; }],
  ];
  for (const [name, change] of cases) {
    const file = await manifested(`${name}.zip`, change);
    assert.deepEqual(short(await evidence(program, file, { trace: TRACE })), ['FAIL', true, false, 'refused'], name);
    // Alone, the package cannot tell, so the caller must not say that it passed.
    assert.deepEqual(short(await evidence(program, file)), ['INCOMPLETE', true, null, 'missing'], name);
  }
  // The same way of packing with nothing changed is taken: it is the change that is refused.
  const same = await manifested('y nguyên.zip', () => {});
  assert.deepEqual(short(await evidence(program, same, { trace: TRACE })), ['PASS', true, true, 'verified']);
});

test('a link that names another package, project, revision, kind, sample or trace is refused', async () => {
  const link = JSON.parse(await readFile(LINK, 'utf8'));
  assert.deepEqual(link, linkOf(await readFile(DIGIT), await readFile(TRACE)), 'the one kept is the one that is made');
  const cases = {
    'link.schema': { ...link, schema: 'hsa.segment-trace' },
    'link.kind': { ...link, kind: 'plate' },
    'link.project': { ...link, project: 'MORPH TWO' },
    'link.revision': { ...link, revision: 'R2' },
    'link.sample': { ...link, sample: 1 },
    'link.package.sha256': { ...link, package: { ...link.package, sha256: '0'.repeat(64) } },
    'link.trace.sha256': { ...link, trace: { ...link.trace, sha256: '0'.repeat(64) } },
  };
  for (const [field, wrong] of Object.entries(cases)) {
    const e = await evidence(program, DIGIT, { trace: TRACE, link: wrong });
    assert.deepEqual([e.verdict, e.linkVerified, e.linkDiffers], ['FAIL', false, [field]]);
  }
});

test('packages of earlier versions still open, and a lamp or a plate is held to its geometry alone', async () => {
  const cases = {
    'cad3d-mcp/fixtures/hs-06/goi-R1.zip': 'plate',
    'cad3d-mcp/fixtures/hs-06/goi-R2.zip': 'plate',
    'cad3d-mcp/fixtures/r1-r2/goi-R2.zip': 'plate',
    'plate-studio/fixtures/goi-mau/Doi-cum-ga-01_R2.zip': 'plate',
    'cad3d-mcp/fixtures/lightdock/goi-R2.zip': 'lightdock',
  };
  for (const [path, kind] of Object.entries(cases)) {
    const e = await evidence(program, at(path));
    assert.deepEqual([...short(e), e.package.claims.kind], ['PASS', true, null, 'not-supported', kind], path);
  }
  // The light a lamp was shown with is in no package: a trace beside one proves nothing, and is not passed.
  const light = at('cad3d-mcp/fixtures/lightdock/mach-lab/light-40-60.json');
  const e = await evidence(program, at('cad3d-mcp/fixtures/lightdock/goi-R2.zip'), { trace: light });
  assert.deepEqual(short(e), ['INCOMPLETE', true, null, 'not-supported']);
  // The program itself says so, and does not go by the geometry alone.
  assert.notEqual((await new Promise((done) => execFile(program, ['verify', at('cad3d-mcp/fixtures/lightdock/goi-R2.zip'), light], (error) => done(error)))).code, 0);
});

test('a digit that names no trace says so, and one beside it is refused', async () => {
  const file = await manifested('không trace.zip', (m) => { m.stand.of = null; });
  assert.equal(claims(await readFile(file)).traceSha256, null);
  assert.deepEqual(short(await evidence(program, file)), ['PASS', true, null, 'none-named']);
  assert.deepEqual(short(await evidence(program, file, { trace: TRACE })), ['FAIL', true, false, 'refused']);
});

test('as a program: JSON and an exit code, also from a folder with blanks and accents', async () => {
  const [zip, trace] = [join(dir, 'gói R1.zip'), join(dir, 'tín hiệu gốc.json')];
  await cp(DIGIT, zip);
  await cp(TRACE, trace);
  const right = await run(program, zip, trace, '--link', LINK);
  assert.equal(right.code, 0, right.stderr);
  assert.equal(JSON.parse(right.stdout).verdict, 'PASS');
  const wrong = await run(program, zip, OTHER);
  assert.deepEqual([wrong.code, JSON.parse(wrong.stdout).traceVerified], [1, false]);
  const made = await run(program, zip, trace, '--make-link');
  assert.deepEqual([made.code, JSON.parse(made.stdout)], [0, JSON.parse(await readFile(LINK, 'utf8'))]);
  assert.equal((await run(program, zip, OTHER, '--make-link')).code, 2);
  // No verifier, no package, no trace file: nothing was checked, which is neither a pass nor a refusal.
  assert.equal((await run(join(dir, 'không có'), zip, trace)).code, 2);
  assert.equal((await run(program, join(dir, 'không có.zip'))).code, 2);
  assert.equal((await run(program, zip, join(dir, 'không có.json'))).code, 2);
});

// Mạch Lab goes by the exit code, and by one line besides: a program older than the second argument
// passed over it and ended with 0, so an application that may meet one looks for the line that says the
// trace was held to. That line is part of what other programs were given, and so is the form of a refusal.
test('the line another application goes by says that the trace was held to, and only then', async () => {
  const run = (...files) => new Promise((done) => {
    execFile(program, ['verify', ...files], { encoding: 'utf8' }, (e, out, err) => done([e?.code ?? 0, out, err]));
  });
  const [held, alone, other] = await Promise.all([run(DIGIT, TRACE), run(DIGIT), run(DIGIT, OTHER)]);
  const line = 'Khớp tệp trace đi kèm';
  assert.deepEqual([held[0], alone[0], other[0]], [0, 0, 1]);
  assert.deepEqual([held, alone, other].map(([, out]) => out.includes(line)), [true, false, false]);
  const [says] = other[2].split('\n\n');
  assert.match(says, /^Lỗi: \S/);
  assert(!says.includes('plate-studio verify'), says);
});
