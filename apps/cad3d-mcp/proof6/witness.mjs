// Keeps what a program said before it broke down, beside a runner that stays as it is.
//
//   CAD3D_WITNESS=FOLDER node --import ./witness.mjs review4/review.mjs …
//
// The runners tell the last line of what a server wrote to stderr. When Node itself breaks down, that
// is the end of a list of addresses, and the reason stands at its head. This keeps the whole of it, for
// every program that a runner starts and that ends by itself with a code that no program here gives.
// It changes nothing that a runner sees, and decides nothing.

import cp from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import { basename, join } from 'node:path';
import { redactor } from '../connect/redact.mjs';

const MOST = 64 * 1024;

/** A program that was broken off from inside: an exception of Windows, or a signal that is nobody's wish. */
export const broken = ({ code, signal }) => (code !== null && code >= 0x80000000) || code === 134 || ['SIGABRT', 'SIGSEGV', 'SIGTRAP', 'SIGILL', 'SIGBUS', 'SIGFPE'].includes(signal);

/** `spawn`, with a second listener on stderr. `told` gets one record for each program that broke down. */
export function watched(spawn, told) {
  return function spawnWatched(command, ...rest) {
    const child = spawn.call(this, command, ...rest);
    const begun = performance.now();
    let said = '';
    let cut = 0;
    child.stderr?.on('data', (d) => {
      const text = String(d);
      const room = MOST - said.length;
      said += text.slice(0, room);
      cut += Math.max(0, text.length - room);
    });
    child.once('close', (code, signal) => {
      if (!broken({ code, signal })) return;
      const args = Array.isArray(rest[0]) ? rest[0] : [];
      told({ program: basename(String(command)), args: args.map((a) => basename(String(a))), pid: child.pid, code, hex: code === null ? null : `0x${code.toString(16).padStart(8, '0')}`, signal, livedMs: Math.round(performance.now() - begun), at: new Date().toISOString(), stderr: said, cut });
    });
    return child;
  };
}

if (process.env.CAD3D_WITNESS) {
  const to = process.env.CAD3D_WITNESS;
  // What a runner starts is not to be watched twice, and is given the environment that the runner chose.
  delete process.env.CAD3D_WITNESS;
  const clean = redactor();
  let n = 0;
  cp.spawn = watched(cp.spawn, (record) => {
    n += 1;
    mkdirSync(to, { recursive: true });
    writeFileSync(join(to, `${process.pid}-${n}.json`), `${JSON.stringify(clean({ schema: 'hsa.cad-broken-program/v1', ...record }), null, 2)}\n`);
  });
  syncBuiltinESMExports();
}
