// Mạch Lab's server under the Node of the package, over and over, to see whether Node breaks down.
//
//   node proof6/again.mjs --package FOLDER --out FILE.json [--servers 4] [--minutes 40]
//
// On 31 December 2026 one of the Node programs of a package ended by itself on Windows Server with
// 0x80000003, in the part of A03 that runs firmware, once in one whole job. This makes the same calls to
// the same server without anything else around it, several servers at a time as in A03, and keeps every
// word of stderr. Time only says when to stop. It ends with 1 when a server broke down, however rarely,
// with 2 when it could not run, and with 0 when none did, which is no proof that none ever will.

import { spawn } from 'node:child_process';
import { existsSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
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

if (process.argv[1] && resolve(process.argv[1]) === import.meta.filename) {
  const text = { type: 'string' };
  const { values: v } = parseArgs({ options: { package: text, out: text, servers: { ...text, default: '4' }, minutes: { ...text, default: '40' } } });
  const app = v.package && join(resolve(v.package), 'ung-dung', 'app');
  const program = app && join(app, 'node', process.platform === 'win32' ? 'node.exe' : 'node');
  const script = app && join(app, 'lab', 'apps', 'machlab', 'mcp', 'server.mjs');
  if (!v.out || !program || !existsSync(program) || !existsSync(script) || !(Number(v.servers) > 0) || !(Number(v.minutes) > 0)) {
    console.error('node again.mjs --package FOLDER --out FILE.json [--servers 4] [--minutes 40]');
    process.exit(2);
  }
  const clean = redactor({ '<gói>': resolve(v.package) });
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
