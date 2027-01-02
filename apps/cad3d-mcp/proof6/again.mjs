// Mạch Lab's server under the Node of the package, over and over, to see whether Node breaks down.
//
//   node proof6/again.mjs --package FOLDER --out FILE.json [--servers 4] [--minutes 40]
//   node proof6/again.mjs --package FOLDER --out FILE.json --pressed [--levels 150000,200000,…] [--breaks]
//
// On 31 December 2026 one of the Node programs of a package ended by itself on Windows Server with
// 0x80000003, in the part of A03 that runs firmware, once in one whole job. This makes the same calls to
// the same server without anything else around it, several servers at a time as in A03, and keeps every
// word of stderr. Time only says when to stop. It ends with 1 when a server broke down, however rarely,
// with 2 when it could not run, and with 0 when none did, which is no proof that none ever will.
//
// The cause is a fault of V8 in Node 22.24.0. A function that waits for a call into WebAssembly, and whose
// optimised code is thrown away meanwhile, cannot be taken up again if that call gives back an object of
// JavaScript: "unreachable code", and the process is gone. In use it is the garbage collector that throws
// code away, so it is rare and cannot be told beforehand. `--pressed` makes V8 throw it away every so many
// turns (`--deopt-every-n-times`), which is a means of V8 itself, and runs the axis, whose engine makes such
// a call. Every level must hold, and the run must be, byte for byte, the one of a server that nobody presses.
// `--breaks` turns the verdict round, for a package that is known to have the fault: 0 only when it broke
// down at that very place. A check that cannot fail is none.

import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { redactor } from '../connect/redact.mjs';
import { broken } from './witness.mjs';

const SAMPLES = [80, 51, 20, 51, 80];
const OUTPUTS = [0, 0, 1, 1, 0];
const TURN = { stepsPerTurn: 200, speedDegPerS: 360 };

/** One server, spoken to line by line. It fails every open call when the program ends. */
export function server(program, args) {
  const child = spawn(program, args, { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
  const [waiting, s] = [new Map(), { child, said: '', ended: null, last: 0 }];
  child.stderr.setEncoding('utf8').on('data', (d) => (s.said += d));
  child.stdin.on('error', () => {});
  let rest = '';
  child.stdout.setEncoding('utf8').on('data', (d) => {
    const lines = (rest + d).split('\n');
    rest = lines.pop();
    for (const line of lines.filter((l) => l.trim())) {
      const m = JSON.parse(line);
      waiting.get(m.id)?.done(m);
      waiting.delete(m.id);
    }
  });
  s.gone = new Promise((done) => {
    const end = (e) => {
      s.ended ??= e;
      for (const { fail } of waiting.values()) fail(new Error('GONE'));
      waiting.clear();
      done(s.ended);
    };
    child.once('close', (code, signal) => end({ code, signal }));
    child.once('error', (e) => end({ code: null, signal: null, error: e.code ?? e.message }));
  });
  s.ask = (method, params) =>
    new Promise((done, fail) => {
      if (s.ended) return void fail(new Error('GONE'));
      s.last += 1;
      waiting.set(s.last, { done, fail });
      child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id: s.last, method, params })}\n`);
    });
  s.call = async (name, given) => {
    const m = await s.ask('tools/call', { name, arguments: given });
    if (m.error || m.result.isError) throw new Error(`${name} refused: ${JSON.stringify(m.error ?? m.result.content).slice(0, 200)}`);
    return m.result.structuredContent ?? JSON.parse(m.result.content[0].text);
  };
  s.begin = async () => {
    await s.ask('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'cad3d-again', version: '1' } });
    child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`);
  };
  return s;
}

/** The calls of A03 that run firmware, in their order, and that the light is what it has to be. */
async function round(s, own, other, at) {
  const step = (name, given) => {
    at(name);
    return s.call(name, given);
  };
  const { outputs } = await step('lab_run_light', { preset: own, samples: SAMPLES });
  if (JSON.stringify(outputs) !== JSON.stringify(OUTPUTS)) throw new Error(`the light was ${JSON.stringify(outputs)}`);
  await step('lab_compare_light', { presetA: own, presetB: other, samples: SAMPLES });
  await step('lab_export_trace', { preset: own, samples: SAMPLES });
  await step('lab_run_digit', { digits: [8, 0] });
  await step('lab_export_segment_trace', { digits: [8, 0] });
  const { run } = await step('lab_run_axis', TURN);
  await step('lab_verify_axis_run', { ...TURN, run });
}

/** One place that has a server in it until the time is up, a new one whenever the last is gone. */
async function place(n, program, args, goesOn, told) {
  const sum = { place: n, servers: 0, rounds: 0, broken: 0 };
  while (goesOn()) {
    const s = server(program, args);
    sum.servers += 1;
    let [during, rounds] = ['initialize', 0];
    try {
      await s.begin();
      const { presets } = await s.call('lab_list_presets', {});
      const own = presets.find((x) => x.onBelow === 40 && x.offAtOrAbove === 60).id;
      const other = presets.find((x) => x.onBelow !== 40 || x.offAtOrAbove !== 60).id;
      do {
        await round(s, own, other, (name) => (during = name));
        rounds += 1;
        sum.rounds += 1;
      } while (goesOn());
      during = 'the end';
      s.child.stdin.end();
      const end = await s.gone;
      if (end.code !== 0) throw new Error('GONE');
    } catch (e) {
      const end = e.message === 'GONE' ? await s.gone : null;
      if (!end) s.child.kill();
      if (end && broken(end)) sum.broken += 1;
      told({ place: n, server: sum.servers, during, roundsBefore: rounds, why: end ? 'GONE' : e.message, ...end, hex: end?.code ? `0x${end.code.toString(16).padStart(8, '0')}` : null, stderr: s.said.slice(0, 64 * 1024) });
      // A server that will not even begin is no matter of how often.
      if (!rounds && during === 'initialize') break;
    }
  }
  return sum;
}

/** The axis at one level of pressure, on a server of its own. */
async function pressed(program, script, level, given, rounds) {
  const s = server(program, level ? [`--deopt-every-n-times=${level}`, script] : [script]);
  const one = { level, rounds: 0, runs: [], why: null };
  try {
    await s.begin();
    while (one.rounds < rounds) {
      const { run } = await s.call('lab_run_axis', given);
      if (typeof run !== 'string' || !run) throw new Error('there is no run in the answer');
      one.runs.push(createHash('sha256').update(run).digest('hex'));
      one.rounds += 1;
    }
    s.child.stdin.end();
    const end = await s.gone;
    if (end.code !== 0) throw new Error('GONE');
  } catch (e) {
    const end = e.message === 'GONE' ? await s.gone : null;
    if (!end) s.child.kill();
    Object.assign(one, { why: end ? 'GONE' : e.message, ...end, broken: Boolean(end && broken(end)), known: /Fatal error[\s\S]*unreachable code/.test(s.said), stderr: s.said.slice(0, 64 * 1024) });
  }
  return one;
}

if (process.argv[1] && resolve(process.argv[1]) === import.meta.filename) {
  const text = { type: 'string' };
  const { values: v } = parseArgs({ options: { package: text, out: text, servers: { ...text, default: '4' }, minutes: { ...text, default: '40' }, pressed: { type: 'boolean' }, breaks: { type: 'boolean' }, levels: { ...text, default: '150000,200000,250000,300000,400000,600000' } } });
  const app = v.package && join(resolve(v.package), 'ung-dung', 'app');
  const program = app && join(app, 'node', process.platform === 'win32' ? 'node.exe' : 'node');
  const script = app && join(app, 'lab', 'apps', 'machlab', 'mcp', 'server.mjs');
  if (!v.out || !program || !existsSync(program) || !existsSync(script) || !(Number(v.servers) > 0) || !(Number(v.minutes) > 0)) {
    console.error('node again.mjs --package FOLDER --out FILE.json [--servers 4] [--minutes 40 | --pressed [--levels 150000,…] [--breaks]]');
    process.exit(2);
  }
  const clean = redactor({ '<gói>': resolve(v.package) });
  // The folder of the report is made before anything is run, not missed when all is over.
  mkdirSync(dirname(resolve(v.out)), { recursive: true });
  if (v.pressed) {
    const levels = v.levels.split(',').map(Number);
    if (levels.some((n) => !Number.isInteger(n) || n < 1)) {
      console.error('--levels takes whole numbers');
      process.exit(2);
    }
    const given = { stepsPerTurn: 800, speedDegPerS: 360 };
    const free = clean(await pressed(program, script, 0, given, 1));
    const tried = [];
    for (let at = 0; at < levels.length; at += Number(v.servers)) tried.push(...(await Promise.all(levels.slice(at, at + Number(v.servers)).map((n) => pressed(program, script, n, given, 4)))).map(clean));
    const same = (one) => !one.why && one.runs.every((h) => h === free.runs[0]);
    const fell = tried.filter((one) => one.broken && one.known).length;
    // Without the fault every level holds; with it, whatever ends must have ended in that very way.
    const ok = !free.why && (v.breaks ? fell > 0 && tried.every((one) => same(one) || (one.broken && one.known)) : tried.every(same));
    const status = ok ? 'PASS' : 'FAIL';
    writeFileSync(v.out, `${JSON.stringify({ schema: 'hsa.cad-pressed/v1', status, wanted: v.breaks ? 'BREAKS_DOWN' : 'HOLDS', on: { platform: process.platform, arch: process.arch }, at: new Date().toISOString(), call: { name: 'lab_run_axis', arguments: given }, free, tried }, null, 2)}\n`);
    for (const one of [free, ...tried]) console.log(`${one.why ? (one.broken ? 'BROKEN' : 'STOPPED') : same(one) ? 'HELD' : 'OTHER'}   ${one.level ? `every ${one.level}` : 'not pressed'}: ${one.rounds} rounds${one.why ? `, ${one.why}, ${one.hex ?? one.signal ?? one.code ?? ''}\n${one.stderr}` : ''}`);
    console.log(`${status}     ${tried.length} levels, ${fell} broke down with "unreachable code", wanted: ${v.breaks ? 'that it does' : 'that none does'}`);
    process.exit(ok ? 0 : 1);
  }
  const until = performance.now() + Number(v.minutes) * 60_000;
  const faults = [];
  const told = (f) => {
    const one = clean(f);
    faults.push(one);
    console.log(`BROKEN   place ${one.place}, server ${one.server}, ${one.during}, after ${one.roundsBefore} rounds: ${one.why} ${one.hex ?? one.signal ?? ''}\n${one.stderr}`);
  };
  const places = await Promise.all(Array.from({ length: Number(v.servers) }, (_, n) => place(n, program, [script], () => performance.now() < until, told)));
  const sum = (k) => places.reduce((a, p) => a + p[k], 0);
  const status = faults.length ? 'FAIL' : 'PASS';
  writeFileSync(v.out, `${JSON.stringify({ schema: 'hsa.cad-again/v1', note: 'Bao nhiêu lượt không sập không chứng minh là sẽ không bao giờ sập.', status, on: { platform: process.platform, arch: process.arch, node: process.version }, at: new Date().toISOString(), minutes: Number(v.minutes), rounds: sum('rounds'), servers: sum('servers'), broken: sum('broken'), places, faults }, null, 2)}\n`);
  console.log(`${status}     ${sum('rounds')} rounds on ${sum('servers')} servers, ${sum('broken')} broken down, ${faults.length} faults`);
  process.exitCode = faults.length ? 1 : 0;
}
