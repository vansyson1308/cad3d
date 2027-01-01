import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../..', import.meta.url));

/** Why Windows cannot have a file of this path, or null. A name is a device's with any ending too, in
    any case: git refuses the whole checkout for one of them (learn.microsoft.com, "Naming Files, Paths,
    and Namespaces"). */
export function unfit(path) {
  for (const name of path.split('/')) {
    if (/^(con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³])\s*(\..*)?$/iu.test(name)) return `${name} is the name of a device`;
    if (/[<>:"|?*\\\x00-\x1f]/.test(name)) return `${name} has a sign that no name may have`;
    if (/[. ]$/.test(name)) return `${name} ends in a full stop or a blank`;
  }
  return null;
}

test('every file of the repository can be checked out on Windows', () => {
  const said = spawnSync('git', ['-C', root, 'ls-files', '-z'], { encoding: 'utf8', maxBuffer: 1 << 26 });
  assert.equal(said.status, 0, said.stderr);
  const all = said.stdout.split('\0').filter(Boolean);
  assert.ok(all.length > 100, `${all.length}`);
  assert.deepEqual(all.map(unfit).filter(Boolean), []);
  const seen = new Map();
  for (const path of all) {
    const low = path.toLowerCase();
    assert.ok(!seen.has(low), `${path} and ${seen.get(low)} are one file there`);
    seen.set(low, path);
  }
  // Room for the folder it is cloned to, of the 260 signs a path may have.
  assert.deepEqual(all.filter((path) => path.length > 120), []);
});

test('a name that Windows keeps for itself is told', () => {
  for (const bad of ['apps/aux.mjs', 'Aux', 'docs/com1.tar.gz', 'NUL /x', 'a/con', 'a:b', 'x./y', 'a /b']) assert.ok(unfit(bad), bad);
  for (const good of ['apps/old-aux.mjs', 'aux-output.mjs', 'console.js', 'com10.txt', '.github/x', 'a.b/c']) assert.equal(unfit(good), null, good);
});
