// Keeps what a program said before it broke down, beside a runner that stays as it is.
//
//   CAD3D_WITNESS=FOLDER node --import ./witness.mjs review4/review.mjs …
//
// The runners tell the last line of what a server wrote to stderr. When Node itself breaks down, that
// is the end of a list of addresses, and the reason stands at its head. This keeps the whole of it, for
// every program that a runner starts and that ends by itself with a code that no program here gives. A runner has its
// parts run as programs of their own, and it is those that start the servers: each part has this beside it as well.
//
// And it looks at a server that has not ended some seconds after its input was closed, before the runner puts an end
// to it: the runner says no more than that it did not end. CAD3D_WITNESS_DEBUGGER names a cdb.exe to look with.
// It decides nothing, and changes nothing that a runner sees but this: a server that is late already stands still for
// the moment in which a debugger reads it.

import cp from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import { basename, isAbsolute, join, relative, resolve } from 'node:path';
import { redactor } from '../connect/redact.mjs';
import { looked } from './looks.mjs';

const MOST = 64 * 1024;
const HERE = join(import.meta.dirname, '..');
/** A program of this folder, and nothing that a package brings. */
const ours = (file) => typeof file === 'string' && isAbsolute(file) && !/^\.\.|^[A-Za-z]:|^[\\/]/.test(relative(HERE, file));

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

/** `spawn`, which starts a part of a runner with this beside it: with `words` in its environment, and in no other's. */
export function handedOn(spawn, words) {
  return function spawnHandedOn(command, args, options, ...rest) {
    if (command !== process.execPath || !Array.isArray(args) || !ours(args[0])) return spawn.call(this, command, args, options, ...rest);
    return spawn.call(this, command, ['--import', import.meta.url, ...args], { ...options, env: { ...(options?.env ?? process.env), ...words } }, ...rest);
  };
}

/**
 * `close` of a line to a server, which is looked at once when it has not ended after `slow`. `told` gets one record
 * for each that was: what it did then, and how it ended after all or that it was killed.
 */
export function timed(close, told, { slow = 7000, ...more } = {}) {
  return function closeTimed(...how) {
    let seen = null;
    const clock = setTimeout(() => {
      // One that has ended and whose output is still open is waited for as well: somebody else holds that.
      const exited = this.child.exitCode ?? this.child.signalCode;
      seen = looked(this.pid, more).then((s) => ({ exited, ...s }));
    }, slow);
    const end = close.apply(this, how);
    const over = async (is) => {
      clearTimeout(clock);
      if (seen) told({ client: this.name, pid: this.pid, slowMs: slow, end: is, ...(await seen), stderr: this.errors?.slice(-MOST) });
    };
    // What cannot be kept is told and is no fault of the runner.
    end.then((is) => over(is), (e) => over({ killed: true, why: e.message })).catch((e) => console.error(`witness: ${e.message}`));
    return end;
  };
}

if (process.env.CAD3D_WITNESS) {
  const { CAD3D_WITNESS: to, CAD3D_WITNESS_DEBUGGER: cdb, CAD3D_WITNESS_PART: part } = process.env;
  // A server is not to be watched from inside, and is given the environment that the runner chose.
  for (const k of ['CAD3D_WITNESS', 'CAD3D_WITNESS_DEBUGGER', 'CAD3D_WITNESS_PART']) delete process.env[k];
  const clean = redactor();
  let n = 0;
  const keep = (schema, name) => (record) => {
    n += 1;
    mkdirSync(to, { recursive: true });
    writeFileSync(join(to, `${name}${process.pid}-${n}.json`), `${JSON.stringify(clean({ schema, ...record }), null, 2)}\n`);
  };
  const start = part ? cp.spawn : handedOn(cp.spawn, { CAD3D_WITNESS: resolve(to), ...(cdb && { CAD3D_WITNESS_DEBUGGER: cdb }), CAD3D_WITNESS_PART: '1' });
  cp.spawn = watched(start, keep('hsa.cad-broken-program/v1', ''));
  syncBuiltinESMExports();
  const { Wire } = await import('../connect/wire.mjs');
  Wire.prototype.close = timed(Wire.prototype.close, keep('hsa.cad-late-end/v1', 'late-'), { debugger: cdb });
}
