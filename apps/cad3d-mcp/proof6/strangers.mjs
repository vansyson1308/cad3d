// Who on this machine connects to a port that somebody has just opened at 127.0.0.1, and says nothing?
//
//   node strangers.mjs --out FILE.json [--every 5] [--ports 4] [--minutes 80 | -- PROGRAM ARGS…]
//
// Until 7c0a0c7c a workbench that was to close waited for every connection to it, also for one on which nothing was
// asked, and for that one fifteen seconds, which is just as long as the runners wait for a server to end. None of
// our own programs opens such a connection. This tells whether another program of the machine does: it opens a port,
// every few seconds a new one, asks nobody for anything, and whoever comes is written down with the name of its
// program, how old the port was, how many bytes it said and how long it stayed. What it said is not kept.
// The report is written anew with every port, beside its place and then put there, so that it is whole whenever this is
// ended from outside or somebody reads it. It says how long this has watched: that nobody came means something only for
// as long as somebody looked. With a program after `--` it watches for just as long as that one runs, and ends as it
// ends: what is started in one step of a workflow on Windows does not outlive the step, whatever console it has.
// Without one the exit code is 0: it only looks.

import { spawn } from 'node:child_process';
import { mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { dirname, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { ownerOf } from './looks.mjs';

const text = { type: 'string' };
const { values: given, positionals: [program, ...args] } = parseArgs({ allowPositionals: true, options: { out: text, minutes: { ...text, default: '80' }, every: { ...text, default: '5' }, ports: { ...text, default: '4' }, 'tell-port': { type: 'boolean', default: false } } });
if (!given.out) {
  console.error('node strangers.mjs --out FILE.json [--every SECONDS] [--ports N] [--minutes N | -- PROGRAM ARGS…]');
  process.exit(2);
}
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const came = [];
const open = [];
let opened = 0;
const begun = performance.now();

const tell = () => {
  mkdirSync(dirname(resolve(given.out)), { recursive: true });
  writeFileSync(`${given.out}.new`, `${JSON.stringify({ schema: 'cad3d.strangers/v1', platform: process.platform, watchedMs: Math.round(performance.now() - begun), portsOpened: opened, came }, null, 1)}\n`);
  try {
    renameSync(`${given.out}.new`, given.out);
  } catch {
    // On Windows a file that somebody reads just now keeps its place. The next writing is not far.
  }
};

async function another() {
  const from = performance.now();
  const server = createServer((line) => {
    const at = performance.now();
    const one = { at: new Date().toISOString(), portWasOpenMs: Math.round(at - from), saidBytes: 0, stayedMs: null };
    came.push(one);
    line.on('data', (d) => (one.saidBytes += d.length)).on('error', () => {}).on('close', () => {
      one.stayedMs = Math.round(performance.now() - at);
      tell();
      console.log(`LEFT ${JSON.stringify(one)}`);
    });
    // As long as it stays the system can say whose it is.
    ownerOf(line.remotePort).then((who) => {
      one.who = who;
      tell();
      console.log(`CAME ${JSON.stringify(one)}`);
    });
  });
  await new Promise((done, fail) => server.once('error', fail).listen(0, '127.0.0.1', done));
  opened += 1;
  open.push(server);
  // One that is closed takes nobody in any more, and those who are there may stay.
  if (open.length > Number(given.ports)) open.shift().close();
  return server.address().port;
}

/** The exit code to end with, once there is one. */
let end = null;
const over = program
  ? new Promise((done) => {
      const work = spawn(program, args, { stdio: 'inherit' });
      work.once('error', (e) => (console.error(e.message), done(1))).once('close', (code) => done(code ?? 1));
    })
  : pause(Number(given.minutes) * 60_000).then(() => 0);
over.then((code) => (end = code));
while (end === null) {
  // Where the system has no port to give, there is none to come to.
  const port = await another().catch(() => null);
  tell();
  // For its own test alone: here somebody is asked to come.
  if (given['tell-port'] && port) console.log(`PORT ${port}`);
  await Promise.race([pause(Number(given.every) * 1000), over]);
}
tell();
console.log(`${opened} ports were opened, and ${came.length} connections came to them`);
process.exit(end);
