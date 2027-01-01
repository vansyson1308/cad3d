// The guards of the workflows that build the programs from a pinned commit: each says that the branch it runs on
// changes no program, by asking git for what differs under a list of paths. A path that matches nothing would let
// everything through and look the same, so the list itself is held to the files here.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';

const ROOT = join(import.meta.dirname, '..', '..', '..');
const git = (...args) => execFileSync('git', ['-C', ROOT, 'ls-files', '-z', '--', ...args], { encoding: 'utf8', maxBuffer: 1 << 26 }).split('\0').filter(Boolean);
const all = git();
/** Everything that decides what the two programs are. The tests of the pages are not in them. */
const deciding = all.filter((f) => /^(src\/|Cargo\.(toml|lock)$|rust-toolchain\.toml$|apps\/Cargo\.(toml|lock)$|apps\/\.cargo\/|apps\/[^/]+\/(src\/|Cargo\.toml$|build\.rs$|web\/(?!tests\/)))/.test(f));

for (const name of ['connect.yml', 'connect-proof.yml']) {
  test(`${name} looks at every file that a program is made of`, () => {
    const lines = readFileSync(join(ROOT, '.github', 'workflows', name), 'utf8').split(/\r?\n/).filter((l) => /git .*\bdiff\b.*\$env:RUNTIME_SHA HEAD -- /.test(l));
    assert.equal(lines.length, 1);
    const paths = lines[0].split(' HEAD -- ')[1].trim().split(/\s+/).map((p) => p.replace(/^'(.*)'$/, '$1'));
    assert.deepEqual(git(...paths).sort(), [...deciding].sort());
    for (const one of ['src/overlap.rs', 'apps/cad3d-mcp/src/server.rs', 'apps/plate-studio/src/store.rs', 'apps/plate-studio/web/model.js', 'apps/kinematics/src/lib.rs']) assert.ok(deciding.includes(one), one);
  });
}

test('a folder behind a star alone matches nothing, which is why the lists say glob', () => {
  assert.deepEqual(git('apps/*/src', 'apps/*/web'), []);
});
