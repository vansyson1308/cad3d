// The matrix of components, on a small package that is made up here: what is in it, what an EXE of it has
// put on a machine, and what becomes of one byte and of another package with the same label.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';

import { zip } from '../../review/tests/standins.mjs';
import { checked, made } from '../pin.mjs';

const root = mkdtempSync(join(tmpdir(), 'review5-pin-'));
after(() => rmSync(root, { recursive: true, force: true }));
const sum = (b) => createHash('sha256').update(b).digest('hex');
const NODE = process.platform === 'win32' ? 'node.exe' : 'node';
const put = (file, b) => (mkdirSync(dirname(file), { recursive: true }), writeFileSync(file, b));
const listOf = (files) => `${Object.entries(files).map(([f, b]) => `${sum(b)}  ${f}`).join('\n')}\n`;

/** A package in a folder: `word` is what its build has put into the programs. */
function pack(name, word) {
  const folder = join(root, name);
  const app = { 'app/cad3d/cad3d-mcp': `cad ${word}`, 'app/cad3d/plate-studio': `studio ${word}`, [`app/node/${NODE}`]: 'node' };
  const files = { ...Object.fromEntries(Object.entries(app).map(([f, b]) => [`ung-dung/${f}`, b])), 'ung-dung/SHA256SUMS': listOf(app), 'bo-cai/cai.mjs': 'bộ cài', 'Cai-dat.cmd': 'x', 'phat-hanh.json': JSON.stringify({ id: '0.1.0-a-b', platform: 'linux-x64', lab: { sha: 'l' }, cad: { sha: 'c' }, authenticode: 'chưa ký' }) };
  for (const [f, b] of Object.entries(files)) put(join(folder, f), b);
  put(join(folder, 'SHA256SUMS'), listOf(files));
  return { folder, files: { ...files, SHA256SUMS: listOf(files) } };
}

/** What the installer of a package leaves in a home: the app, the tools, and its own notes for the machine. */
function installed(name, { folder }) {
  const home = join(root, name);
  const app = join(home, 'ung-dung', '0.1.0-a-b');
  const tools = join(home, 'cong-cu', '0.1.0-a-b');
  cpSync(join(folder, 'ung-dung'), app, { recursive: true });
  cpSync(join(folder, 'bo-cai'), join(tools, 'bo-cai'), { recursive: true });
  cpSync(join(app, 'app', 'node', NODE), join(tools, NODE));
  put(join(home, 'ca-nhan.json'), JSON.stringify({ current: { id: '0.1.0-a-b', root: app } }));
  put(join(home, 'bin', 'bien-nhan.txt'), 'của máy này');
  return { home, app };
}

const zipped = (name, files) => {
  const file = join(root, name);
  writeFileSync(file, zip(Object.entries(files).map(([name, b]) => ({ name, bytes: Buffer.from(b) }))));
  return file;
};

const one = pack('one', 'lần 1');
const two = pack('two', 'lần 2');
const whole = zipped('one.zip', one.files);
const exe = join(root, 'one.exe');
writeFileSync(exe, 'vỏ ngoài');
const c = await made({ folder: one.folder, zip: whole });
const codes = (r) => r.rows.map((x) => (x.same ? null : x.code));

test('a package is known by its bytes, and so is the ZIP that holds it', async () => {
  assert.equal(c.payload.listSha256, sum(one.files.SHA256SUMS));
  assert.deepEqual(c.programs.map((p) => p.sha256).sort(), ['cad lần 1', 'studio lần 1', 'node'].map(sum).sort());
  assert.equal(c.shells[0].payload, c.payload.listSha256);
  assert.ok(c.toolchain.missing);
  assert.ok((await checked(c, { folder: one.folder, zip: whole })).same);
});

test('another build with the same label is told apart', async () => {
  assert.deepEqual(codes(await checked(c, { folder: two.folder, zip: zipped('two.zip', two.files) })), ['SAME_LABEL', 'NOT_THE_PACKAGE']);
  // Also where nobody has written down the ZIP.
  assert.deepEqual(codes(await checked({ ...c, shells: [] }, { zip: join(root, 'two.zip') })), ['NOT_THE_PACKAGE']);
});

test('one byte is enough, in the folder, in the ZIP and in the EXE', async () => {
  const folder = join(root, 'one byte');
  cpSync(one.folder, folder, { recursive: true });
  writeFileSync(join(folder, 'ung-dung', 'app', 'cad3d', 'cad3d-mcp'), 'cad lần 2');
  const bytes = readFileSync(whole);
  bytes[40] ^= 1;
  const other = join(root, 'one byte.zip');
  writeFileSync(other, bytes);
  const signed = { ...c, shells: [...c.shells, { file: 'one.exe', kind: 'exe', sha256: sum('vỏ ngoài'), payload: c.payload.listSha256 }] };
  assert.ok((await checked(signed, { exe })).same);
  const bad = join(root, 'one byte.exe');
  writeFileSync(bad, 'vỏ ngoàj');
  assert.deepEqual(codes(await checked(signed, { folder, zip: other, exe: bad })), ['NOT_THE_PACKAGE', 'NOT_THE_PACKAGE', 'NOT_THE_PACKAGE']);
});

test('an EXE is tied to a package by what it has installed, and by nothing else', async () => {
  const { home } = installed('home', one);
  const [there, shell] = (await checked(c, { exe, home })).rows;
  assert.ok(there.same && shell.same);
  assert.equal(shell.payload, c.payload.listSha256);
  // What is of this machine is named, and is no fault.
  assert.deepEqual(there.metadata, ['bin/bien-nhan.txt', 'ca-nhan.json']);
  assert.equal((await checked(c, { exe })).rows[0].payload, null);
});

test('an installation of another build is found out, although all its labels are right', async () => {
  const { home } = installed('home of two', two);
  const [there, shell] = (await checked(c, { exe, home })).rows;
  assert.deepEqual([there.same, there.code, shell.payload], [false, 'NOT_THE_PACKAGE', null]);
  // One program put in from the other build, with the list of the first.
  const mixed = installed('home that is mixed', one);
  cpSync(join(two.folder, 'ung-dung', 'app', 'cad3d', 'cad3d-mcp'), join(mixed.app, 'app', 'cad3d', 'cad3d-mcp'));
  assert.deepEqual(codes(await checked(c, { home: mixed.home })), ['NOT_THE_PACKAGE']);
});
