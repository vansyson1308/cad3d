// The data folder, looked at from outside: before anything opens it, and before and after something
// that only reads. Nothing here writes to it, and no file of it is ever removed.

import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, statSync } from 'node:fs';
import { isAbsolute, join, relative, sep } from 'node:path';

import { trouble } from './trouble.mjs';

export const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** The files that belong to a run of a program and not to a project. They come and go with it. */
export const LIFECYCLE = /^app\.(lock|port|key|run-[0-9a-f]+)$/;

/** Every file of the store but those of a run, by its path with `/`, its size and its SHA-256. */
export function contents(folder) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile() && !(f.parentPath === folder && LIFECYCLE.test(f.name)))
    .map((f) => {
      const path = join(f.parentPath, f.name);
      const bytes = readFileSync(path);
      return { path: relative(folder, path).split(sep).join('/'), bytes: bytes.length, sha256: sha256(bytes) };
    })
    .sort((a, b) => (a.path < b.path ? -1 : 1));
}

/** One code for all of `contents`. Unlike a code over whole paths it is the same for a copy. */
export const storeCode = (folder) => sha256(contents(folder).map((f) => `${f.path}\0${f.sha256}\n`).join(''));

/** What changed from the one list of `contents` to the other. */
export function changes(before, after) {
  const [a, b] = [before, after].map((l) => new Map(l.map((f) => [f.path, f.sha256])));
  return {
    added: [...b.keys()].filter((p) => !a.has(p)),
    removed: [...a.keys()].filter((p) => !b.has(p)),
    changed: [...b.keys()].filter((p) => a.has(p) && a.get(p) !== b.get(p)),
  };
}
export const same = (c) => c.added.length + c.removed.length + c.changed.length === 0;

const KINDS = { plate: 'projects', lightdock: 'docks', digit: 'digits', parametric: 'models' };

/**
 * The folder of a configuration before any server is started on it: a server makes a folder that is
 * not there, and a new and empty store looks like one in which everything was lost. `trouble` is
 * null where the store is there and holds something.
 */
export function beforeOpening(folder) {
  if (!isAbsolute(folder)) return { folder, state: 'relative', trouble: trouble('PATH_NOT_ABSOLUTE', folder) };
  if (!existsSync(folder)) return { folder, state: 'missing', trouble: trouble('STORE_MISSING', folder) };
  if (!statSync(folder).isDirectory()) return { folder, state: 'file', trouble: trouble('STORE_NOT_A_FOLDER', folder) };
  const count = Object.fromEntries(Object.entries(KINDS).map(([kind, name]) => {
    const at = join(folder, name);
    return [kind, existsSync(at) ? readdirSync(at, { withFileTypes: true }).filter((f) => f.name.endsWith('.json') || f.isDirectory()).length : 0];
  }));
  const projects = Object.values(count).reduce((a, b) => a + b, 0);
  const real = realpathSync(folder);
  return { folder, real, state: projects ? 'used' : 'empty', count, trouble: projects ? null : trouble('STORE_EMPTY', folder) };
}

/**
 * A copy of a folder with all in it, file by file. `cpSync` of Node 22 does it in one call, and ends
 * the whole program without a word on Windows where the path holds a letter such as "ử".
 */
export function copyTree(from, to) {
  mkdirSync(to, { recursive: true });
  for (const f of readdirSync(from, { withFileTypes: true }))
    if (f.isDirectory()) copyTree(join(from, f.name), join(to, f.name));
    else copyFileSync(join(from, f.name), join(to, f.name));
}
