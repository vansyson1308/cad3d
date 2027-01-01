// A program that is run to its end and has no server's work to do: a refusal, a stand-in, a lookup.

import { spawn } from 'node:child_process';

/** Runs a program to its end with nothing on its input: its code and what it said. A server would wait for ever. */
export const ends = (command, args, { env, cwd, limit = 20_000 }) =>
  new Promise((done) => {
    const child = spawn(command, args, { env, cwd, stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    const said = { out: '', err: '' };
    child.stdout.setEncoding('utf8').on('data', (d) => (said.out += d));
    child.stderr.setEncoding('utf8').on('data', (d) => (said.err += d));
    child.stdin.on('error', () => {});
    child.stdin.end();
    const clock = setTimeout(() => child.kill(), limit);
    child.once('error', (e) => (clearTimeout(clock), done({ code: null, error: e.code, ...said })));
    child.once('close', (code, signal) => (clearTimeout(clock), done({ code, signal, ...said })));
  });
