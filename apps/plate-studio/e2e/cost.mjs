// What a cam costs, alone and as three of them that move one tool: time, memory, and whether the
// program still answers meanwhile. The real program on a folder of its own, asked over HTTP as the page
// asks it. `node e2e/cost.mjs [ROUNDS]`; the peak of memory is told on Linux only.

import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { cpus, tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const rounds = Number(process.argv[2] ?? 3);
const exe = process.platform === 'win32' ? '.exe' : '';
const program = process.env.PLATE_STUDIO ?? fileURLToPath(new URL(`../../target/release/plate-studio${exe}`, import.meta.url));
const given = (name) => JSON.parse(readFileSync(new URL(`../../parametric/tests/fixtures/round10/${name}`, import.meta.url), 'utf8'));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const median = (all) => [...all].sort((a, b) => a - b)[Math.floor((all.length - 1) / 2)];

/** Each round is a program of its own, so that nothing is remembered from the one before. */
async function round(name) {
  const dir = mkdtempSync(join(tmpdir(), 'cad3d-cost-'));
  const child = spawn(program, ['--no-open', '--port', '0', '--data-dir', join(dir, 'data')], { stdio: ['ignore', 'pipe', 'pipe'] });
  try {
    const url = await new Promise((done, fail) => {
      let said = '';
      const hear = (b) => {
        said += b;
        const at = /http:\/\/127\.0\.0\.1:\d+\//.exec(said);
        if (at) done(at[0]);
      };
      child.stdout.on('data', hear);
      child.stderr.on('data', hear);
      child.on('exit', () => fail(new Error(`the program ended: ${said}`)));
    });
    const ask = async (path, body) => {
      const t0 = performance.now();
      const r = await fetch(`${url}api/${path}`, body && { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
      const v = await r.json();
      if (!r.ok) throw new Error(`${path}: ${r.status} ${JSON.stringify(v).slice(0, 400)}`);
      return { v, ms: performance.now() - t0 };
    };
    const out = {};
    const time = async (what, path, body) => {
      const { v, ms } = await ask(path, body);
      out[what] = ms;
      return v;
    };
    const { id, contentHash } = name === 'one'
      ? await time('make', 'models', { name: 'Một cam', model: given('one-cam.json') })
      : await time('make', 'models/synthesize', { name: 'Ba cam', target: given('two-strokes.target.json') });
    await time('examine', `models/${id}/evaluate`, {});
    await time('pose', `models/${id}/motion/solve`, { angles: [45.6] });
    if (name === 'whole') await time('check', `models/${id}/path`, {});

    // A scan that is given up: how long until it has really stopped.
    const begin = () => ask(`models/${id}/motion/scan`, { contentHash });
    const look = (scan) => ask(`models/${id}/motion/scan/${scan}`);
    const first = (await begin()).v.scan;
    if (first.state !== 'done') {
      await ask(`models/${id}/motion/scan/${first.id}/cancel`, {});
      const t0 = performance.now();
      let s = first;
      while (['waiting', 'running'].includes(s.state)) s = (await look(first.id)).v.scan;
      out.cancel = performance.now() - t0;
      out.cancelled = s.state;
    }
    // One that runs to its end, while somebody goes on asking for poses.
    let v = (await begin()).v;
    const [t0, waits] = [performance.now(), []];
    for (let k = 0; v.scan.state !== 'done'; k += 1) {
      if (!['waiting', 'running'].includes(v.scan.state)) throw new Error(`the scan: ${v.scan.state} ${v.scan.why}`);
      waits.push((await ask(`models/${id}/motion/solve`, { angles: [(k * 7.3) % 360] })).ms);
      await sleep(20);
      v = (await look(v.scan.id)).v;
    }
    out.scan = v.scan.seconds * 1000;
    out.seen = performance.now() - t0;
    out.poseMeanwhile = Math.max(0, ...waits);
    out.asked = waits.length;
    out.pairs = v.result.pairs.length;
    out.work = v.result.work;
    out.mesh = v.scan.mesh;
    if (process.platform === 'linux') out.peakMiB = Number(/VmHWM:\s+(\d+)/.exec(readFileSync(`/proc/${child.pid}/status`, 'utf8'))[1]) / 1024;
    return out;
  } finally {
    child.kill();
    await new Promise((r) => (child.exitCode ?? child.signalCode) !== null ? r() : child.once('exit', r));
    rmSync(dir, { recursive: true, force: true });
  }
}

const all = {};
for (const name of ['one', 'whole']) {
  const got = [];
  for (let k = 0; k < rounds; k += 1) got.push(await round(name));
  all[name] = Object.fromEntries(Object.keys(got[0]).map((k) => [k, typeof got[0][k] === 'number' ? median(got.map((g) => g[k])) : got[0][k]]));
}
console.log(JSON.stringify({ machine: { cpu: cpus()[0].model, threads: cpus().length, os: `${process.platform} ${process.arch}` }, rounds, median: all }, (_, v) => (typeof v === 'number' ? Math.round(v * 100) / 100 : v), 1));
