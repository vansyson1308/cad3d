// How a server ends once its input is closed, over and over: two sessions on one store, with calls that are
// taken back, and then both are closed, as `K14` of version 5 has it. Case K14 once found a server that did not
// end within its fifteen seconds. It says that and no more; here whatever takes longer than it should is looked
// at while it still stands there: which of the programs has not ended, what each of its threads waits for, which
// connections it has, and whether it ends by itself after all.
//
//   node ends.mjs --program CAD3D-MCP --out FILE.json [--relay RELAY.mjs [--lab [--at-work]]] [--minutes 1] [--at-once 3]
//       [--calls 3] [--slow 4000] [--patience 75000] [--debugger CDB.exe]
//
// With `--relay` the program is started by Mạch Lab's relay from their source, otherwise by itself. With `--lab`
// each session has Mạch Lab's own server too, by the same relay, and both are closed at once, as the settings of
// a desktop client have it. With `--at-work` that server is asked to run its firmware for a digit and is closed up
// to 0.7 seconds later, while it still compiles or runs it. `--calls` says after how many calls that are taken back
// the two sessions end. Nothing is tried again and nothing slow is called good. Exit code 0: every server ended by
// itself and none was slow; 1: one was; 3: nothing was tried.

import { execFile } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { Wire, stillRunning } from '../connect/wire.mjs';
import { takenBack } from '../review5/sweep.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { program: text, relay: text, lab: { type: 'boolean', default: false }, 'at-work': { type: 'boolean', default: false }, out: text, debugger: text, minutes: { ...text, default: '1' }, 'at-once': { ...text, default: '3' }, calls: { ...text, default: '3' }, slow: { ...text, default: '4000' }, patience: { ...text, default: '75000' } } });
if (!given.program || !given.out || (given.lab && !given.relay) || (given['at-work'] && !given.lab)) {
  console.error('node ends.mjs --program CAD3D-MCP --out FILE.json [--relay RELAY.mjs [--lab [--at-work]]] [--minutes N] [--at-once N] [--calls N] [--slow MS] [--patience MS] [--debugger CDB.exe]');
  process.exit(2);
}
const [minutes, atOnce, calls, slow, patience] = ['minutes', 'at-once', 'calls', 'slow', 'patience'].map((k) => Number(given[k]));
const program = resolve(given.program);
const windows = process.platform === 'win32';
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const root = mkdtempSync(join(tmpdir(), 'ends-'));
/** What a program of the system says, or why it says nothing: a look must not end the trial. */
const say = (command, args) => new Promise((done) => execFile(command, args, { encoding: 'utf8', timeout: 60_000, maxBuffer: 1 << 26, windowsHide: true }, (e, out, wrong) => done(out || `${e?.message ?? ''} ${wrong}`.trim())));
const shell = (script) => say('pwsh', ['-NoProfile', '-NonInteractive', '-Command', script]);
/** Without the folders of this machine. */
const clean = (s) => s.replaceAll(root, '<tạm>').replaceAll(dirname(program), '<chương trình>');

/** The process `pid` and all that it has started, with their names. */
async function family(pid) {
  let all;
  if (windows) {
    const said = JSON.parse(await shell('ConvertTo-Json -Compress @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name)'));
    all = said.map((p) => ({ pid: p.ProcessId, by: p.ParentProcessId, name: p.Name }));
  } else {
    all = readdirSync('/proc').filter((n) => /^\d+$/.test(n)).flatMap((n) => {
      try {
        const [, name, rest] = readFileSync(`/proc/${n}/stat`, 'utf8').match(/^\d+ \((.*)\) (.*)$/s);
        return [{ pid: Number(n), by: Number(rest.split(' ')[1]), name }];
      } catch {
        return [];
      }
    });
  }
  const mine = all.filter((p) => p.pid === pid);
  for (let n = 0; n < mine.length; n += 1) mine.push(...all.filter((p) => p.by === mine[n].pid && !mine.includes(p)));
  return mine;
}

/** What the program `pid` does at this moment: its connections, and where its threads stand. */
async function look({ pid, name }) {
  const one = { pid, name };
  if (windows) {
    one.connections = await shell(`Get-NetTCPConnection -OwningProcess ${pid} -ErrorAction SilentlyContinue | ForEach-Object { "$($_.LocalPort) $($_.RemotePort) $($_.State)" }`);
    one.waits = await shell(`(Get-Process -Id ${pid}).Threads | ForEach-Object { "$($_.Id) $($_.ThreadState) $($_.WaitReason)" }`);
    if (given.debugger) one.threads = await say(given.debugger, ['-pv', '-p', String(pid), '-c', '~*k 40; qd']);
  } else {
    one.threads = readdirSync(`/proc/${pid}/task`).map((t) => ['comm', 'wchan', 'syscall'].map((f) => { try { return readFileSync(`/proc/${pid}/task/${t}/${f}`, 'utf8').trim(); } catch { return '?'; } }).join(' ')).join('\n');
  }
  return one;
}
const states = async () => (windows ? shell('(Get-NetTCPConnection | Group-Object State | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ", "') : say('sh', ['-c', "awk 'NR>1{print $4}' /proc/net/tcp | sort | uniq -c"]));

const all = [];
const late = [];
/** Closes `w` and watches: what has not ended after `slow` is looked at, and then waited for. */
async function closed(w, name, round) {
  const from = performance.now();
  w.child.stdin.end();
  const gone = w.gone.then((end) => ({ ...end, ms: Math.round(performance.now() - from) }));
  const stands = Symbol('stands');
  let end = await Promise.race([gone, pause(slow).then(() => stands)]);
  if (end === stands) {
    const one = { round, name, at: new Date().toISOString(), states: await states(), programs: [] };
    for (const p of await family(w.pid)) one.programs.push(await look(p));
    end = await Promise.race([gone, pause(patience).then(() => stands)]);
    if (end === stands) {
      for (const p of (await family(w.pid)).reverse()) try { process.kill(p.pid, 'SIGKILL'); } catch { /* ended meanwhile */ }
      end = { ...(await gone), killed: true };
    }
    Object.assign(one, { end, errors: clean(w.errors) });
    late.push(one);
    console.log(`LATE ${clean(JSON.stringify(one, null, 1)).replaceAll('\\n', '\n')}`);
  }
  all.push({ name, ms: end.ms, code: end.code });
}

const start = (data, name) => (given.relay ? Wire.open(process.execPath, [resolve(given.relay), 'cad', '--data-dir', data, '--cad', program], { name }) : Wire.open(program, ['--data-dir', data], { name }));
/** Mạch Lab's server beside it, where it is asked for. A client asks for its tools and has then no use for it. */
const beside = async (name) => {
  if (!given.lab) return [];
  const w = await Wire.open(process.execPath, [resolve(given.relay), 'lab'], { name });
  await w.tools();
  return [w];
};
/** Both servers of one session, closed at once. */
const end = async ([w, ...labs], name, round, n) => {
  if (given['at-work']) {
    // No answer is waited for: what is asked is whether the server ends while it works.
    for (const l of labs) l.call('lab_run_digit', { digits: [1, 2] }).then(() => (worked.over += 1), () => (worked.cut += 1));
    await pause((n * 37) % 700);
  }
  await Promise.all([closed(w, name, round), ...labs.map((l) => closed(l, `${name}, Mạch Lab`, round))]);
};
/** How many of the firmware's runs were over before the server was closed, and how many it was closed in. */
const worked = { over: 0, cut: 0 };
const until = performance.now() + minutes * 60_000;
let rounds = 0;
/** Calls that found no workbench or no line to it. They are counted and not tried again: it is the end that is watched. */
const refused = {};
const ask = (w) => w.call('cad_list_projects').catch((e) => {
  if (!e.refused) throw e;
  refused[e.code] = (refused[e.code] ?? 0) + 1;
});
async function lane(k) {
  for (let n = 0; performance.now() < until; n += 1) {
    const data = join(root, `${k}-${n}`);
    mkdirSync(data);
    const [one, ...labOne] = await Promise.all([start(data, 'A'), beside('A')]).then((all) => all.flat());
    await ask(one);
    const [two, ...labTwo] = await Promise.all([start(data, 'B'), beside('B')]).then((all) => all.flat());
    await ask(two);
    // Some of the calls are over by the end, some are taken back in one of their stages, as they are in K14.
    const open = [];
    for (let i = 0; i < calls; i += 1) open.push((await takenBack(i % 2 ? two : one, `Hủy ${n} ${i}`, 1 + ((calls * n + i) % 900), [0, 2, 8, 24, 60][(n + i) % 5])).answer);
    // Half of the time what was taken back is over first, and half of the time it is not.
    if (n % 2) await ask(one);
    const round = `${k}-${n}`;
    await end([two, ...labTwo], 'B', round, 2 * n);
    await end([one, ...labOne], 'A', round, 2 * n + 1);
    await Promise.allSettled(open);
    rounds += 1;
    rmSync(data, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}
// A lane that came to grief leaves its servers open. What they do then is looked at as well, and then they are ended.
const faults = [];
await Promise.all([...Array(atOnce).keys()].map((k) => lane(k).catch(async (e) => {
  const one = { at: new Date().toISOString(), why: String(e?.stack ?? e), states: await states(), programs: [] };
  for (const w of stillRunning()) for (const p of await family(w.pid)) one.programs.push(await look(p));
  faults.push(one);
  console.log(`FAULT ${clean(JSON.stringify(one, null, 1)).replaceAll('\\n', '\n')}`);
})));
for (const w of stillRunning()) {
  for (const p of (await family(w.pid)).reverse()) try { process.kill(p.pid, 'SIGKILL'); } catch { /* ended meanwhile */ }
  await w.gone;
}
const ms = all.map((x) => x.ms).sort((a, b) => a - b);
const report = { schema: 'cad3d.ends/v1', platform: process.platform, way: given.relay ? (given.lab ? `relay, with Mạch Lab${given['at-work'] ? ' at work' : ''}` : 'relay') : 'direct', minutes, atOnce, calls, rounds, closed: all.length, slowMs: slow, ms: { middle: ms[ms.length >> 1], p99: ms[Math.floor(0.99 * (ms.length - 1))], most: ms.at(-1) }, badEnds: all.filter((x) => x.code !== 0).length, refused, ...(given['at-work'] && { worked }), states: await states(), faults, late };
mkdirSync(dirname(resolve(given.out)), { recursive: true });
writeFileSync(given.out, `${clean(JSON.stringify(report, null, 2))}\n`);
console.log(JSON.stringify({ ...report, late: late.length, faults: faults.length }, null, 1));
rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
process.exitCode = all.length === 0 ? 3 : late.length || faults.length || report.badEnds ? 1 : 0;
