// What the tests that start the two programs share. The programs are those of CAD3D_MCP, or of a
// release build of this folder.

import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const here = (name) => fileURLToPath(new URL(name, import.meta.url));
export const EXE = process.platform === 'win32' ? '.exe' : '';
export const mcp = process.env.CAD3D_MCP ?? here(`../../../target/release/cad3d-mcp${EXE}`);
export const place = dirname(mcp);

export function temp(t) {
  const at = mkdtempSync(join(tmpdir(), 'connect-live-'));
  t.after(() => rmSync(at, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
  return at;
}

/** One of the checks, as a person calls it. */
export const run = (name, ...args) =>
  new Promise((done) => {
    const child = spawn(process.execPath, [here(`../${name}.mjs`), ...args], { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    let [out, err] = ['', ''];
    child.stdout.setEncoding('utf8').on('data', (d) => (out += d));
    child.stderr.setEncoding('utf8').on('data', (d) => (err += d));
    child.once('close', (code) => done({ code, out, err }));
  });
export const read = (at, name) => JSON.parse(readFileSync(join(at, `${name}.json`), 'utf8'));
export const of = (report, id) => report.checks.find((c) => c.id === id);
