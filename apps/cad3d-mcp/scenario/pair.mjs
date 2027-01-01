// What a scenario with both real servers needs, whichever contract it is about.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

import { sha256 } from './record.mjs';

/** What a checkout stands at, and whether anything in it was changed. */
export function standing(folder) {
  const git = (...args) => execFileSync('git', args, { cwd: folder, encoding: 'utf8' }).trim();
  return { sha: git('rev-parse', 'HEAD'), unchanged: git('status', '--porcelain') === '' };
}

/** That `run` is refused, and with which code. */
export async function refused(run, code) {
  const e = await run().then(() => null, (x) => x);
  assert.ok(e, `nothing refused what should be: ${code}`);
  assert.equal(e.code, code, e.message);
  return { refused: e.code, says: e.message };
}

/** What Mạch Lab's server says: its errors are words alone. */
export async function talk(client, name, args = {}) {
  const r = await client.ask('tools/call', { name, arguments: args });
  const text = r.content?.[0]?.text ?? '';
  if (r.isError) throw new Error(`${name}: ${text}`);
  return r.structuredContent ?? JSON.parse(text);
}

/** A program as it lies on the disk. */
export function fileOf(path) {
  const { size, mtime } = statSync(path);
  return { sha256: sha256(readFileSync(path)), size, built: mtime.toISOString() };
}

/**
 * The engine and the firmwares in `machlab`, by their checksums. A stand-in could say anything: the
 * engine `told` of is held against the file.
 */
export function own(machlab, told, prebuilt = 'firmware/prebuilt') {
  const engine = sha256(readFileSync(join(machlab, 'engine', 'labwired_wasm_bg.wasm')));
  assert.equal(told, engine, 'the engine told of is not the one on disk');
  const folder = join(machlab, prebuilt);
  const firmware = new Map(readdirSync(folder).filter((f) => f.endsWith('.elf')).map((f) => [sha256(readFileSync(join(folder, f))), f]));
  return { engine, firmware };
}

/** The browser, from wherever Playwright is at hand. */
export function playwright() {
  for (const from of [import.meta.url, new URL('../../plate-studio/', import.meta.url).href]) {
    try {
      return createRequire(from)('playwright').chromium;
    } catch {
      // Looked for in the next place.
    }
  }
  throw new Error('Playwright is not at hand: the page would go unseen');
}
