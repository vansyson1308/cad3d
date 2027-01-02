// The unpacked installer of Hardware Studio, as the thing that everything here is measured on: whether
// it still is, file by file, what its own list says, and what in it may be started.

import { createReadStream, existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join, relative, resolve, sep } from 'node:path';

import { labIn } from '../connect/package.mjs';
import { programs } from '../connect/place.mjs';
import { sha256 } from '../connect/store.mjs';
import { fault } from './trouble.mjs';

const EXE = process.platform === 'win32' ? '.exe' : '';

const sumOf = (path) =>
  new Promise((done, fail) => {
    const h = createHash('sha256');
    createReadStream(path).on('data', (d) => h.update(d)).on('error', fail).on('end', () => done(h.digest('hex')));
  });

/** Lines of `SHA256SUMS`, by path. */
export const sumsOf = (text) => new Map(text.split(/\r?\n/).filter(Boolean).map((l) => {
  const m = /^([0-9a-f]{64}) [ *](.+)$/.exec(l);
  if (!m) throw fault('PACKAGE_CHANGED', `SHA256SUMS: ${l}`);
  return [m[2], m[1]];
}));

/** What is not as `sums` says of the files below `root`: changed, missing, or not named there at all. */
export async function changed(root, sums, but = ['SHA256SUMS']) {
  const there = readdirSync(root, { recursive: true, withFileTypes: true }).filter((f) => !f.isDirectory()).map((f) => relative(root, join(f.parentPath, f.name)).split(sep).join('/'));
  const wrong = there.filter((f) => !sums.has(f) && !but.includes(f)).map((f) => `thừa: ${f}`);
  const all = [...sums];
  const work = async () => {
    for (let one = all.pop(); one; one = all.pop()) {
      const at = join(root, ...one[0].split('/'));
      if (!existsSync(at)) wrong.push(`thiếu: ${one[0]}`);
      else if ((await sumOf(at)) !== one[1]) wrong.push(`khác: ${one[0]}`);
    }
  };
  await Promise.all([work(), work(), work(), work()]);
  return wrong.sort();
}

/**
 * The installer that lies unpacked in `folder`. Whoever holds the ZIP has held its sum against the one
 * that was published; here the files are held against the list in it, so that nothing was put in since.
 */
export async function kitOf(folder) {
  const root = resolve(folder);
  const [list, about] = ['SHA256SUMS', 'phat-hanh.json'].map((f) => join(root, f));
  for (const f of [list, about]) if (!existsSync(f)) throw fault('PACKAGE_CHANGED', `${f} is not there: give the unpacked installer, with bo-cai and ung-dung in it`);
  const text = readFileSync(list);
  const sums = sumsOf(text.toString('utf8'));
  const wrong = await changed(root, sums);
  if (wrong.length) throw fault('PACKAGE_CHANGED', wrong.slice(0, 8).join('\n'));
  const said = JSON.parse(readFileSync(about, 'utf8'));
  const p = programs(join(root, 'ung-dung'));
  const node = join(root, 'ung-dung', 'app', 'node', `node${EXE}`);
  const lab = labIn(join(root, 'ung-dung'));
  if (!existsSync(node) || !lab || !p.studio) throw fault('PACKAGE_CHANGED', 'the installer lacks node, plate-studio or the server of Mạch Lab');
  const of = (path) => sums.get(relative(root, path).split(sep).join('/'));
  return {
    root, sums, node, lab, mcp: p.mcp, studio: p.studio,
    told: {
      id: said.id, channel: said.channel ?? null, platform: said.platform, files: sums.size, listSha256: sha256(text),
      lab: said.lab?.sha ?? null, cad: said.cad?.sha ?? null, signed: said.authenticode ?? null,
      programs: { 'cad3d-mcp': of(p.mcp), 'plate-studio': of(p.studio), node: of(node) },
      bytes: { 'cad3d-mcp': statSync(p.mcp).size, 'plate-studio': statSync(p.studio).size },
    },
  };
}
