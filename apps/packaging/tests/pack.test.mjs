// The whole of pack.mjs on a small checkout of its own: two programs with the names of ours and no
// library, built here by cargo for the machine this runs on. What it refuses is laid in their place.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test, { after, before } from 'node:test';

import { EXECUTE, READ, WRITE, program, signed, usual } from './program.mjs';

const TOOL = join(import.meta.dirname, '..', 'pack.mjs');
const ROOT = join(import.meta.dirname, '..', '..', '..');
const windows = process.platform === 'win32';
const exe = windows ? '.exe' : '';
const FLAGS = windows ? ['-C', 'target-feature=+crt-static'] : ['--cfg', 'thu'];
const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

let dir;
let checkout;
const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.org', '-c', 'commit.gpgsign=false', '-c', 'core.autocrlf=false', ...args], { cwd: checkout, encoding: 'utf8' }).trim();
const built = (name) => join(checkout, 'apps', 'target', 'release', name + exe);
let packs = 0;
const pack = (env = {}) => {
  const folder = join(dir, `gói ${(packs += 1)}`);
  // As when the machine that packs is not the one of a run, whatever this test runs on.
  const bare = Object.fromEntries(Object.entries(process.env).filter(([name]) => !/^(GITHUB_|Image(OS|Version)$|RUSTFLAGS$)/i.test(name)));
  const mark = `${folder} đã chạy`;
  const r = spawnSync(process.execPath, [TOOL, checkout, folder], { encoding: 'utf8', env: { ...bare, ...env, MARK: mark } });
  return { ...r, folder, ran: existsSync(mark) };
};

before(() => {
  dir = mkdtempSync(join(tmpdir(), 'cad3d-pack-'));
  checkout = join(dir, 'mã nguồn');
  const put = (path, text) => {
    mkdirSync(dirname(join(checkout, path)), { recursive: true });
    writeFileSync(join(checkout, path), text);
  };
  for (const f of ['LICENSE-MIT', 'LICENSE-APACHE', 'rust-toolchain.toml']) {
    mkdirSync(checkout, { recursive: true });
    copyFileSync(join(ROOT, f), join(checkout, f));
  }
  put('.gitignore', 'target\n');
  put('apps/Cargo.toml', '[workspace]\nmembers = ["cad3d-mcp", "plate-studio"]\nresolver = "3"\n\n[profile.release]\ndebug = false\n');
  put('apps/Cargo.lock', `version = 4\n${['cad3d-mcp', 'plate-studio'].map((n) => `\n[[package]]\nname = "${n}"\nversion = "0.1.0"\n`).join('')}`);
  for (const n of ['cad3d-mcp', 'plate-studio']) {
    put(`apps/${n}/Cargo.toml`, `[package]\nname = "${n}"\nversion = "0.1.0"\nedition = "2024"\n`);
    put(`apps/${n}/src/main.rs`, `fn main() {\n    let _ = std::env::var_os("MARK").map(|m| std::fs::write(m, "ran"));\n    println!("${n} {}", std::env::args().nth(1).unwrap_or_default());\n}\n`);
  }
  git('init', '--quiet');
  git('add', '.');
  git('commit', '--quiet', '-m', 'thử');
  execFileSync('cargo', ['build', '--release', '--locked', '--offline'], { cwd: join(checkout, 'apps'), env: { ...process.env, RUSTFLAGS: FLAGS.join(' ') }, stdio: 'pipe' });
  for (const n of ['cad3d-mcp', 'plate-studio']) copyFileSync(built(n), join(dir, n));
});
after(() => rmSync(dir, { recursive: true, force: true }));

test('the manifest says from what and how the two programs were made, and what they are', () => {
  const r = pack({ GITHUB_RUN_ID: '7', GITHUB_REPOSITORY: 'a/b' });
  assert.deepEqual([r.status, r.ran], [0, true], r.stderr);
  const m = JSON.parse(readFileSync(join(r.folder, 'manifest.json'), 'utf8'));
  // What it said before it told of the origin, others read.
  assert.deepEqual([m.schema, m.version, m.commit, m.toolchain.profile, m.toolchain.locked, m.libraries], ['cad3d/win-x64', 1, git('rev-parse', 'HEAD'), 'release', true, []]);
  assert.equal(m.tree, git('rev-parse', 'HEAD:'));
  assert.deepEqual(m.origin, {
    lockfile: { path: 'apps/Cargo.lock', sha256: sha256(join(checkout, 'apps', 'Cargo.lock')) },
    toolchainFile: { path: 'rust-toolchain.toml', sha256: sha256(join(ROOT, 'rust-toolchain.toml')) },
    cargoConfig: null,
    rustflags: { 'cad3d-mcp': FLAGS, 'plate-studio': FLAGS },
    profile: { 'profile.release': ['debug = false'] },
    run: { repository: 'a/b', id: '7' },
    crates: [],
  });
  assert.deepEqual(m.programs.map((p) => p.name), [`cad3d-mcp${exe}`, `plate-studio${exe}`]);
  for (const p of m.programs) {
    const handed = join(r.folder, p.name);
    assert.deepEqual([p.version, p.bytes, p.beforeSigning], [`${p.name.replace(exe, '')} --version`, readFileSync(handed).length, sha256(handed)]);
    assert.equal(p.beforeSigning, m.files.find((f) => f.path === p.name).sha256);
    if (windows) assert.deepEqual([p.machine, p.foreign, p.signed, p.file.overlay.bytes], ['x64', [], false, 0]);
  }
  const sums = readFileSync(join(r.folder, 'SHA256SUMS'), 'utf8').trim().split('\n').map((l) => l.split('  '));
  for (const [sum, name] of sums) assert.equal(sha256(join(r.folder, ...name.split('/'))), sum, name);
});

test('outside a run it says that there was none', () => {
  const r = pack();
  assert.equal(JSON.parse(readFileSync(join(r.folder, 'manifest.json'), 'utf8')).origin.run, null);
});

const KERNEL = { 'KERNEL32.dll': ['ExitProcess'] };
for (const [what, bytes, why] of [
  ['bytes its header does not tell of', usual({ after: Buffer.from('PK\x03\x04') }), /4 bytes stand after its last section/],
  ['a section that may be written to and run', program({ sections: [{ name: '.text', flags: READ + WRITE + EXECUTE, bytes: Buffer.from([0xc3]) }] }), /section \.text may be written to and run/],
  ['a library Windows does not bring', usual({ asks: { ...KERNEL, 'VCRUNTIME140.dll': ['memcpy'] } }), /asks for VCRUNTIME140\.dll/],
  ['a signature', signed(usual()), /it is signed, which no build does/],
  ['another machine', usual({ machine: 0xaa64 }), /is for 0xaa64/],
]) {
  test(`a program with ${what} is not packed, and nothing is run or written`, () => {
    // The one that is as it was built leaves a mark if it is run before the other is looked at.
    writeFileSync(built('plate-studio'), bytes);
    try {
      const r = pack();
      assert.deepEqual([r.status, r.ran, existsSync(r.folder)], [1, false, false], r.stderr);
      assert.match(r.stderr, why);
    } finally {
      copyFileSync(join(dir, 'plate-studio'), built('plate-studio'));
    }
  });
}

test('a checkout that is not as committed is not packed', () => {
  writeFileSync(join(checkout, 'apps', 'thêm.txt'), '');
  try {
    const r = pack();
    assert.deepEqual([r.status, existsSync(r.folder)], [1, false]);
    assert.match(r.stderr, /not as committed/);
  } finally {
    rmSync(join(checkout, 'apps', 'thêm.txt'));
  }
});
