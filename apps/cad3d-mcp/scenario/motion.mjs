// The moving parts of the public acceptance of round 9, from an empty store to packages that another
// kernel has read, through the real programs: MCP for what an agent does, a browser for what only a
// person may.
//
//   node cad3d-mcp/scenario/motion.mjs [FOLDER] [--python VENV/bin/python] [--seed N] [--without-browser]
//
// Every figure expected here is worked out in this file from the text of the task, in closed form;
// none is read off an answer, and motion_check.py works them out once more on its own from the
// packages. The angles that are no whole degrees, the places of the obstacles, the variants and the
// way the whole assembly is moved are drawn by the seed, which is printed and kept in report.json: the
// same seed draws the same ones. Without --python, one that has Open CASCADE, or without a browser,
// what is left out is told of as not run, and this ends with 3. No model takes part, and nothing here
// was measured on a real thing.

import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { availableParallelism, cpus, platform, release, tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { Client, server, studio } from './client.mjs';
import { sha256, transcript } from './record.mjs';

const { values: how, positionals } = parseArgs({
  allowPositionals: true,
  options: { python: { type: 'string' }, seed: { type: 'string' }, 'without-browser': { type: 'boolean' } },
});
const out = positionals[0] ?? 'motion-out';
const seed = Number(how.seed ?? Math.floor(Math.random() * 2 ** 32));
const fixture = async (name) => JSON.parse(await readFile(new URL(`../../parametric/tests/fixtures/${name}.json`, import.meta.url), 'utf8'));
const checker = fileURLToPath(new URL('./motion_check.py', import.meta.url));

// By hand, from the text of the task. Lengths in mm, angles in degrees.

const rad = (d) => (d * Math.PI) / 180;
const deg = (r) => (r * 180) / Math.PI;
/** Two pins on one shaft, each in a slot of its own slide: where the middles stand, seen from O. */
const slides = ({ RA, PA, RB, PB }) => (a) => ({
  slot_a: [RA * Math.cos(rad(a + PA)), 0],
  slot_b: [0, RB * Math.sin(rad(a + PB))],
  pin_a: [RA * Math.cos(rad(a + PA)), RA * Math.sin(rad(a + PA))],
  pin_b: [RB * Math.cos(rad(a + PB)), RB * Math.sin(rad(a + PB))],
});
/** A crank of radius r, a rod of length l and a slide on a line e beside the middle of the crank. */
const rod = ({ r, l, e }) => (a) => ({ piston: [r * Math.cos(rad(a)) + Math.sqrt(l ** 2 - (e - r * Math.sin(rad(a))) ** 2), e] });
/** From where to where a pin on the radius R shares room with a post `off` outside it at `at`, both of
 *  radius 0.5: the middles are 1 apart at either end, by the law of cosines. */
function shared({ at, off, R = 100, near = 1 }) {
  const S = R + off;
  const half = deg(Math.acos((R ** 2 + S ** 2 - near ** 2) / (2 * R * S)));
  return [at - half, at + half];
}
const R1 = { RA: 12, PA: 0, RB: 8, PB: 30 };
const R2 = { ...R1, RB: 10, PB: -15 };
/** The five that the text of the task names. */
const NAMED = [[0, 12, 4], [90, 0, 6.92820323027551], [180, -12, -4], [270, 0, -6.92820323027551], [360, 12, 4]];
const LEAST = 1e-5; // What the task allows a place to be off, mm.

/** Numbers that the same seed draws again (mulberry32, by Tommy Ettinger, in the public domain). */
function drawn(from) {
  let a = from >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}
const draw = drawn(seed);
const between = (from, to, digits = 3) => Number((from + draw() * (to - from)).toFixed(digits));

/** Runs a program to its end: its exit code and what it said. */
const run = (program, args) =>
  new Promise((done, fail) => {
    execFile(program, args, { encoding: 'utf8', maxBuffer: 1 << 26, windowsHide: true, env: { ...process.env, PYTHONUTF8: '1' } }, (e, stdout, stderr) => {
      if (e && typeof e.code !== 'number') fail(e);
      else done({ code: e ? e.code : 0, stdout, stderr });
    });
  });

await mkdir(out, { recursive: true });
const root = await mkdtemp(join(tmpdir(), 'cad3d-motion-'));
const data = join(root, 'Kho cơ cấu');
const steps = [];
const missing = [];
const packages = [];
const figures = {};
const begun = performance.now();
async function step(what, act) {
  const from = performance.now();
  const said = await act();
  const milliseconds = Math.round(performance.now() - from);
  steps.push({ step: what, result: 'passed', milliseconds, ...(said && { said }) });
  console.log(`${((performance.now() - begun) / 1000).toFixed(1).padStart(5)} s  ${what}`);
}
function left(what, why) {
  missing.push(what);
  steps.push({ step: what, result: 'not run', why });
  console.log(`    not run  ${what}: ${why}`);
}

let someone = null;
const agent = await Client.start(data, 'thử');
try {
  console.log(`Seed ${seed}`);
  const model = await fixture('two-slides');
  const open = (project) => agent.call('cad_open', { project });
  const propose = async (project, set) => agent.call('cad_propose', { project, version: (await open(project)).version, set });
  const apply = (p) => agent.call('cad_apply', { project: p.project, proposal: p.proposal, version: p.baseVersion });
  const begin = (name, m) => agent.call('cad_create_model', { name, model: m });
  const to = (figure) => Object.fromEntries(Object.entries(figure).map(([k, v]) => [`parameters.${k}.value`, v]));
  const codes = (e) => e.problems.map((p) => p.code);

  /** Poses at `angles` in the order they are given, whatever number of calls that takes. */
  async function poses(args, angles) {
    const all = [];
    for (let k = 0; k < angles.length; k += 100) all.push(...(await agent.call('cad_motion_solve', { ...args, angles: angles.slice(k, k + 100), limit: 100 })).poses);
    assert.deepEqual(all.map((p) => p.angle), angles);
    return all;
  }
  /** How far the watched points stand from the closed form. */
  function off(all, due) {
    const every = all.flatMap((p) => {
      assert.equal(p.solved, true, `${p.angle}`);
      assert.equal(p.limits, 'within');
      const at = Object.fromEntries(p.probes.map((q) => [q.id, q.at]));
      return Object.entries(due(p.angle)).flatMap(([id, want]) => want.map((v, k) => Math.abs(at[id][k] - v)));
    });
    const max = Math.max(...every);
    assert.ok(max <= LEAST, `${max} mm off`);
    return { poses: all.length, maxMm: max, rmsMm: Math.sqrt(every.reduce((s, v) => s + v * v, 0) / every.length) };
  }
  /** Scans to the end, asking again as long as it goes on. */
  async function scan(args) {
    for (let v = await agent.call('cad_motion_scan', { limit: 100, ...args }); ; v = await agent.call('cad_motion_scan', { project: args.project, scan: v.scan.id, limit: 100 })) {
      if (v.scan.state === 'done') return v;
      assert.ok(['waiting', 'running'].includes(v.scan.state), `${v.scan.state}: ${v.scan.why}`);
    }
  }
  const whole = Array.from({ length: 361 }, (_, k) => k);
  const odd = Array.from({ length: 37 }, () => between(0, 360, 6));

  let id;
  await step('Two pins on one shaft: one way to move without the driver, none with it, and one driver', async () => {
    const made = await begin('Hai con trượt', model);
    id = made.project;
    assert.equal(made.status, 'ready', JSON.stringify(made.evaluation?.problems));
    const { mechanism: m, states } = await agent.call('cad_motion_solve', { project: id });
    assert.deepEqual([m.freedom.withoutDriver, m.freedom.withDriver, m.freedom.redundant], [1, 0, 0]);
    assert.deepEqual([m.driver.joint, m.driver.from, m.driver.to], ['bearing', 0, 360]);
    assert.deepEqual([states.kinematicSolved, states.geometryVerified, states.pathCoverage, states.physicallyMeasured], [true, false, 'none', false]);
  });

  await step('A: 361 whole degrees and 37 others are where the closed form has them, in any order, over and over', async () => {
    const asked = [...whole, ...odd];
    const forward = await poses({ project: id }, asked);
    figures.R1 = off(forward, slides(R1));
    for (const [a, x, y] of NAMED) {
      const at = Object.fromEntries(forward.find((p) => p.angle === a).probes.map((q) => [q.id, q.at]));
      assert.ok(Math.abs(at.slot_a[0] - x) <= LEAST && Math.abs(at.slot_b[1] - y) <= LEAST, `${a}°: ${at.slot_a}, ${at.slot_b}`);
    }
    const x = forward.map((p) => p.probes.find((q) => q.id === 'slot_a').at[0]);
    const y = forward.map((p) => p.probes.find((q) => q.id === 'slot_b').at[1]);
    figures.R1.strokes = { x: Math.max(...x) - Math.min(...x), y: Math.max(...y) - Math.min(...y) };
    assert.ok(Math.abs(figures.R1.strokes.x - 24) <= LEAST);
    // The ends of B are at 60° and 240°, which are whole degrees.
    assert.ok(Math.abs(figures.R1.strokes.y - 16) <= LEAST);
    // Backward, shuffled, and the same angle again and again: every pose is the same to the last digit.
    const known = new Map(forward.map((p) => [p.angle, JSON.stringify(p)]));
    const mixed = asked.map((a) => [draw(), a]).sort((p, q) => p[0] - q[0]).map(([, a]) => a);
    for (const order of [asked.toReversed(), mixed, [90, 90, 90, 0, 90, 360, 0, 90]])
      for (const p of await poses({ project: id }, order)) assert.equal(JSON.stringify(p), known.get(p.angle), `${p.angle}`);
  });

  await step('The range tells the same strokes at their very ends, and how well the joints are met', async () => {
    const r = await agent.call('cad_motion_solve', { project: id, range: { from: 0, to: 360, step: 0.1 }, limit: 0 });
    assert.equal(r.asked.count, 3601);
    assert.deepEqual([r.summary.solved, r.summary.unsolved], [3601, 0]);
    assert.ok(r.summary.largestResidualMm <= 1e-9 && r.summary.largestRotationError <= 1e-12);
    const guide = (g) => r.mechanism.joints.find((j) => j.id === g);
    for (const [g, reach] of [['guide_a', 12], ['guide_b', 8]])
      for (const [end, sign] of [['least', -1], ['most', 1]]) assert.ok(Math.abs(guide(g)[end].value - sign * reach) <= 1e-6, `${g} ${end}`);
    figures.R1.residualMm = r.summary.largestResidualMm;
  });

  await step('Asking changes nothing: no version, no revision, no approval', async () => {
    const before = await open(id);
    await agent.call('cad_motion_solve', { project: id, angles: [10, 200], geometry: true });
    await agent.call('cad_preview', { project: id, angle: 222.5 });
    assert.deepEqual(await open(id), before);
  });

  await step('Another speed is another time at the same place', async () => {
    const q = await propose(id, { 'motion.driver.speed': 6 });
    const [now, then] = await Promise.all([{ project: id, proposal: q.proposal }, { project: id }].map((a) => agent.call('cad_motion_solve', { ...a, angles: odd.slice(0, 20), limit: 20, transforms: true })));
    now.poses.forEach((p, k) => {
      assert.ok(Math.abs(p.seconds - 10 * then.poses[k].seconds) <= 1e-9 * p.seconds);
      const same = { seconds: 0, poseHash: null };
      assert.deepEqual({ ...p, ...same }, { ...then.poses[k], ...same });
    });
    // The code of a pose is of the model it was asked of, put together here as the contract says.
    for (const s of [now, then]) for (const p of s.poses) assert.equal(p.poseHash, sha256(`hsa.pose/v1\n${s.contentHash}\n${p.angle.toFixed(9)}`));
  });

  await step('The whole way is proved clear for every pair, not only at the angles that were asked for', async () => {
    const v = await scan({ project: id });
    assert.deepEqual([v.result.coverage, v.result.verdict, v.result.counts.pairs, v.result.counts.clear], ['continuous', 'clear', 6, 6]);
    // The least room there is, by hand: 0.1 from pin to slot and from slide to rail; 0.2 between layers.
    const gap = (a, b) => v.result.pairs.find((p) => [p.a, p.b].sort().join() === [a, b].sort().join()).gapAtLeastMm;
    for (const [a, b, most] of [['shaft', 'slide_a', 0.1], ['shaft', 'slide_b', 0.1], ['frame', 'slide_a', 0.1], ['frame', 'slide_b', 0.1], ['frame', 'shaft', 0.1]])
      assert.ok(gap(a, b) > 0 && gap(a, b) <= most + 1e-9, `${a} ${b}: ${gap(a, b)}`);
    // Asked again it is the same scan, not another one.
    assert.equal((await agent.call('cad_motion_scan', { project: id })).scan.id, v.scan.id);
    figures.R1.scan = { seconds: v.scan.seconds, gaps: v.result.pairs.map((p) => [p.a, p.b, p.gapAtLeastMm]), work: v.result.work };
  });

  // What is wrong, and never passes.
  const wrong = async (name, set, code) => {
    const q = await propose(id, set);
    assert.ok(codes(q.evaluation).includes(code), `${name}: ${codes(q.evaluation)} has no ${code}`);
    assert.ok(q.status !== 'ready', name);
    return q;
  };
  await step('A slide let go, a joint too many, a wrong axis, too short a way and too short a slot are each told, and none passes', async () => {
    const loose = await wrong('no slot joint', { 'motion.joints.pin_a': null }, 'underconstrained');
    const s = await agent.call('cad_motion_solve', { project: id, proposal: loose.proposal, angles: [0, 45] });
    assert.deepEqual([s.states.kinematicSolved, s.poses.map((p) => p.solved), s.mechanism.freedom.withDriver], [false, [false, false], 1]);
    await wrong('two that contradict', { 'motion.joints.stop': { type: 'fixed', base: { on: 'frame' }, moving: { on: 'slide_a' } } }, 'joints_contradict');
    await wrong('past its way', { 'motion.joints.guide_a.max': 11.5 }, 'travel_exceeded');
    await wrong('past the slot', { 'motion.joints.pin_b.max': 7.9 }, 'travel_exceeded');
    // Along Y, where the slide does not stand so; and upright, which is no loop in one plane any more.
    await wrong('along another way', { 'motion.joints.guide_a.base.axis': [0, 1, 0], 'motion.joints.guide_a.base.x': [-1, 0, 0] }, 'placement_off');
    await wrong('out of the plane', { 'motion.joints.guide_a.base.axis': [0, 0, 1], 'motion.joints.guide_a.base.x': [1, 0, 0] }, 'loop_unsupported');
    // There is one driver, and it is a turning joint.
    await wrong('driven by a slide', { 'motion.driver.joint': 'guide_a' }, 'driver_invalid');
    const out_ = await agent.refused('cad_motion_solve', { project: id, angles: [361] });
    assert.equal(out_.code, 'angle_out_of_range');
  });

  await step('What is asked of an older content is refused, and what was found is of the content it names', async () => {
    const other = await begin('Đổi giữa chừng', model);
    const then = await open(other.project);
    const found = await scan({ project: other.project, version: then.version, contentHash: then.contentHash });
    await apply(await propose(other.project, to({ RB: 9 })));
    assert.equal((await agent.refused('cad_motion_solve', { project: other.project, version: then.version, angles: [0] })).code, 'conflict');
    assert.equal((await agent.refused('cad_motion_solve', { project: other.project, contentHash: then.contentHash, angles: [0] })).code, 'stale_content');
    assert.equal((await agent.refused('cad_motion_scan', { project: other.project, contentHash: then.contentHash })).code, 'stale_content');
    const again = await agent.call('cad_motion_scan', { project: other.project, scan: found.scan.id });
    assert.deepEqual([again.contentHash, again.isDraft], [then.contentHash, false]);
  });

  // The same mechanism elsewhere, and others of its kind.
  const variant = { RA: between(4, 13.5), PA: between(-180, 180), RB: between(4, 13.5), PB: between(-180, 180) };
  await step(`Another one of seed ${seed}: ${JSON.stringify(variant)}`, async () => {
    const made = await begin('Biến thể', model);
    await apply(await propose(made.project, to(variant)));
    figures.variant = { of: variant, ...off(await poses({ project: made.project }, [...whole.filter((a) => a % 5 === 0), ...odd]), slides(variant)) };
    const { result } = await scan({ project: made.project });
    assert.deepEqual([result.coverage, result.verdict], ['continuous', 'clear']);
  });

  const lean = { turn: between(-180, 180), tip: between(-80, 80), by: [between(-200, 200), between(-200, 200), between(-200, 200)] };
  await step(`The whole assembly turned ${lean.turn}° about Z, tipped ${lean.tip}° about X and moved by ${lean.by}: the way in its own axes is the same`, async () => {
    const made = await begin('Cả cụm dời chỗ', model);
    const set = {};
    for (const [name, o] of Object.entries(model.occurrences)) set[`occurrences.${name}.place`] = [...(o.place ?? []), { rotate: { axis: [0, 0, 1], angle: lean.turn } }, { rotate: { axis: [1, 0, 0], angle: lean.tip } }, { translate: lean.by }];
    const now = await apply(await propose(made.project, set));
    assert.equal(now.status ?? now.evaluation?.status, 'ready');
    const all = await poses({ project: made.project }, [...whole.filter((a) => a % 10 === 0), ...odd]);
    figures.moved = { by: lean, ...off(all, slides(R1)) };
    // And in the axes of the world it is the same way, turned and moved with it.
    const [c, s, k, t] = [Math.cos(rad(lean.turn)), Math.sin(rad(lean.turn)), Math.cos(rad(lean.tip)), Math.sin(rad(lean.tip))];
    const world = ([x, y, z]) => [c * x - s * y, k * (s * x + c * y) - t * z, t * (s * x + c * y) + k * z].map((v, i) => v + lean.by[i]);
    for (const p of all) for (const q of p.probes) world(q.at).forEach((v, i) => assert.ok(Math.abs(q.world[i] - v) <= 1e-8, `${p.angle} ${q.id}`));
    const { result } = await scan({ project: made.project });
    assert.deepEqual([result.coverage, result.verdict], ['continuous', 'clear']);
  });

  const CRANK = { r: 20, l: 55, e: 6 };
  let crank;
  await step('Another kind of mechanism, a crank, a rod and a slide in one loop, by the same solver', async () => {
    crank = (await begin('Tay quay, thanh truyền, con trượt', await fixture('crank-rod-slide'))).project;
    figures.crank = off(await poses({ project: crank }, [...whole, ...odd]), rod(CRANK));
    const { mechanism: m } = await agent.call('cad_motion_solve', { project: crank });
    assert.deepEqual([m.freedom.withoutDriver, m.freedom.withDriver], [1, 0]);
    const reach = [55 + 20, 55 - 20].map((d) => Math.sqrt(d ** 2 - 6 ** 2));
    const guide = m.joints.find((j) => j.id === 'guide');
    assert.ok(Math.abs(guide.most.value - guide.least.value - (reach[0] - reach[1])) <= 1e-6, `${guide.most.value - guide.least.value}`);
    const { scan: s, result } = await scan({ project: crank });
    assert.deepEqual([result.coverage, result.verdict], ['continuous', 'clear']);
    figures.crank.scanSeconds = s.seconds;
  });

  // B: what lies between two poses that are both free.
  const post = await fixture('post-between');
  const met = async (name, place) => {
    const made = await begin(name, post);
    if (place) await apply(await propose(made.project, to(place)));
    const ends = await agent.call('cad_motion_solve', { project: made.project, angles: [0, 5], geometry: true });
    assert.deepEqual(ends.poses.map((p) => p.geometry.clear), [true, true], 'an end is not free');
    return { project: made.project, ...(await scan({ project: made.project })) };
  };
  const holds = (result, [begins, ends]) => {
    const pair = result.pairs[0];
    assert.deepEqual([result.verdict, [pair.a, pair.b].sort(), pair.status, pair.overlaps.length], ['overlap', ['arm', 'post'], 'overlap', 1]);
    const [o] = pair.overlaps;
    assert.ok(o.first[0] <= begins && begins <= o.first[1], `${o.first} has no ${begins}`);
    assert.ok(o.last[0] <= ends && ends <= o.last[1], `${o.last} has no ${ends}`);
    assert.ok(o.first[1] - o.first[0] <= 0.01 && o.last[1] - o.last[0] <= 0.01, 'an end is told too roughly');
    assert.ok(o.witness > begins && o.witness < ends && o.sharedMm3 > 0);
    return o;
  };
  let barred;
  await step('B: a pin and a post that meet only on the way from 0° to 5° are found, with where and how much', async () => {
    const v = await met('Trụ nằm giữa đường');
    barred = v;
    figures.post = { due: shared({ at: 2.5, off: 0 }), told: holds(v.result, shared({ at: 2.5, off: 0 })), seconds: v.scan.seconds };
  });
  const places = Array.from({ length: 3 }, () => ({ at: between(0.8, 4.2), off: between(-0.9, 0.9) })).filter((p) => shared(p)[0] > 0.05 && shared(p)[1] < 4.95);
  await step(`B: posts put elsewhere by the seed are found too: ${JSON.stringify(places)}`, async () => {
    figures.posts = [];
    for (const [k, place] of places.entries()) figures.posts.push({ place, due: shared(place), told: holds((await met(`Trụ lệch ${k + 1}`, place)).result, shared(place)) });
  });
  await step('B: a post just out of reach is proved free, and one that only touches is not said to be', async () => {
    const free = await met('Trụ vừa thoát', { at: 2.5, off: 1.001 });
    assert.deepEqual([free.result.coverage, free.result.verdict], ['continuous', 'clear']);
    assert.ok(free.result.pairs[0].gapAtLeastMm > 0 && free.result.pairs[0].gapAtLeastMm <= 0.001 + 1e-9);
    const touch = await met('Trụ vừa chạm', { at: 2.5, off: 1 });
    assert.ok(['touching', 'inconclusive'].includes(touch.result.verdict), touch.result.verdict);
    figures.reach = { free: free.result.pairs[0].gapAtLeastMm, touch: touch.result.verdict };
  });

  // What a person has to approve before it is saved, and what is read back from outside.

  /** Holds a package to plate-studio verify, and to the check that knows neither it nor the solver. */
  async function outside(x, due, verdict) {
    const file = join(out, basename(x.artifact.file));
    await copyFile(x.artifact.file, file);
    assert.equal(sha256(await readFile(file)), x.artifact.sha256);
    const v = await run(studio, ['verify', file, '--json']);
    const said = JSON.parse(v.stdout);
    assert.deepEqual([said.verdict, said.kind], [verdict, 'motion'], v.stdout);
    const one = { file: basename(file), sha256: x.artifact.sha256, bytes: x.artifact.bytes, verdict, due };
    packages.push(one);
    const [given, report] = [`${file}.due.json`, `${file}.checked.json`];
    await writeFile(given, JSON.stringify(due));
    if (how.python) {
      const r = await run(how.python, ['-I', checker, file, given, report]);
      assert.equal(r.code, 0, `${r.stdout}${r.stderr}`);
      const { passed, path, solids } = JSON.parse(await readFile(report, 'utf8'));
      one.checked = { passed, failed: 0, path, solids };
    }
    return said;
  }

  await step('A way on which two share room is handed over for looking into only, and is no pass', async () => {
    const { project, contentHash } = barred;
    const range = { from: 0, to: 5, step: 0.05 };
    assert.equal((await agent.refused('cad_motion_export', { project, contentHash, range })).code, 'notSaved');
    const x = await agent.call('cad_motion_export', { project, contentHash, range, diagnostic: true });
    assert.match(x.artifact.file, /CHUA-DAT/);
    const said = await outside(x, { kind: 'post', R: 100, at: 2.5, off: 0, pin: 1, post: 1, height: 5 }, 'INCOMPLETE');
    assert.equal(said.geometryVerified, false);
  });

  if (how['without-browser']) left('Approvals, revisions, and the packages of what is approved', '--without-browser');
  else {
    const { person } = await import('./person.mjs');
    someone = await person();
    const approve = async (project, name) => {
      const { approval, contentHash } = await open(project);
      await someone.approveModel(approval.page, { hash: contentHash, picture: name && join(out, `${name}.png`) });
      assert.equal((await open(project)).approval.state, 'approved');
    };
    const save = async (project, name) => {
      const { version, contentHash } = await open(project);
      return agent.call('cad_save_revision', { project, version, contentHash, name });
    };
    const STEPS = [0, 45, 90, 137.5, 180, 270];
    const hand = (project, revision, contentHash, more = {}) => agent.call('cad_motion_export', { project, revision, contentHash, steps: STEPS, ...more });
    let first;
    let hash;
    await step('R1 is kept only once a person has seen the whole way proved and approves it, and is handed over', async () => {
      const { version, contentHash } = await open(id);
      hash = contentHash;
      assert.equal((await agent.refused('cad_save_revision', { project: id, version, contentHash, name: 'Chưa duyệt' })).code, 'approval_required');
      await approve(id, 'trang-duyet-R1');
      const saved = await save(id, 'Hai con trượt');
      assert.deepEqual([saved.revision, saved.revisions[0].contentHash], ['R1', hash]);
      first = await hand(id, 'R1', hash);
      const said = await outside(first, { kind: 'two-slides', ...R1 }, 'PASS');
      assert.equal(said.geometryVerified, true);
    });
    await step('R2 changes only the pin B: X keeps its way, Y goes 20, and it takes a new approval', async () => {
      const now = await apply(await propose(id, to({ RB: R2.RB, PB: R2.PB })));
      assert.deepEqual([now.approval.state, now.approval.reason], ['stale', 'edited']);
      const all = await poses({ project: id }, [...whole, ...odd]);
      figures.R2 = off(all, slides(R2));
      const before = await poses({ project: id, revision: 'R1' }, [...whole, ...odd]);
      const x = (list) => list.map((p) => p.probes.find((q) => q.id === 'slot_a').at);
      assert.deepEqual(x(all), x(before), 'the way of X is another');
      const { mechanism } = await agent.call('cad_motion_solve', { project: id });
      const b = mechanism.joints.find((j) => j.id === 'guide_b');
      assert.ok(Math.abs(b.most.value - b.least.value - 20) <= 1e-6);
      figures.R2.strokeY = b.most.value - b.least.value;
      const { version, contentHash } = await open(id);
      assert.equal((await agent.refused('cad_save_revision', { project: id, version, contentHash, name: 'Chưa duyệt lại' })).code, 'stale_approval');
      await approve(id, 'trang-duyet-R2');
      const saved = await save(id, 'Chốt B xa hơn');
      assert.deepEqual(saved.revisions.map((r) => [r.id, r.approval.state]), [['R1', 'approved'], ['R2', 'approved']]);
      await outside(await hand(id, 'R2', contentHash), { kind: 'two-slides', ...R2 }, 'PASS');
      const again = await hand(id, 'R1', hash);
      assert.equal(again.artifact.sha256, first.artifact.sha256, 'R1 is another');
    });
    await step('The loop is handed over too', async () => {
      await approve(crank);
      const { revision, revisions } = await save(crank, 'Tay quay');
      await outside(await hand(crank, revision, revisions[0].contentHash), { kind: 'crank-rod-slide', ...CRANK }, 'PASS');
    });
    if (how.python)
      await step('The check from outside tells apart what is 0.00002 mm or a sign off', async () => {
        const at = (k) => join(out, packages.find((p) => p.due.kind === k).file);
        const wrongs = [
          [at('two-slides'), { kind: 'two-slides', ...R1, RA: 12.00002 }],
          [at('two-slides'), { kind: 'two-slides', ...R1, PB: -30 }],
          [at('crank-rod-slide'), { kind: 'crank-rod-slide', ...CRANK, e: -6 }],
        ];
        const seen = await Promise.all(
          wrongs.map(async ([zip, due], k) => {
            const given = join(root, `wrong-${k}.json`);
            await writeFile(given, JSON.stringify(due));
            return (await run(how.python, ['-I', checker, zip, given, '--tables-only'])).code;
          }),
        );
        assert.deepEqual(seen, wrongs.map(() => 1));
      });
  }
  if (!how.python) left('The packages read by another kernel', 'no --python');

  const status = missing.length ? 'incomplete' : 'passed';
  await writeFile(join(out, 'lenh-mcp.jsonl'), transcript(agent.said, data, dirname(studio)));
  const programs = Object.fromEntries(await Promise.all([server, studio].map(async (p) => [basename(p), sha256(await readFile(p))])));
  const machine = { processors: availableParallelism(), model: cpus()[0]?.model.trim() ?? null };
  const report = { status, on: `${platform()} ${release()}`, machine, programs, model: 'none took part', physicallyMeasured: false, seed, seconds: Math.round((performance.now() - begun) / 100) / 10, figures, packages, steps };
  await writeFile(join(out, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(status === 'passed' ? 'Everything held. No model took part, and nothing was measured on a real thing.' : 'What was run held. The rest was not run.');
  process.exitCode = status === 'passed' ? 0 : 3;
} finally {
  await someone?.close();
  agent.child.kill('SIGKILL');
  await agent.gone;
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
