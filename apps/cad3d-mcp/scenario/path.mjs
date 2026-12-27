// The public acceptance of round 10, from an empty store to packages that another kernel has solved
// again: a way of a tool is handed over, a mechanism of one shaft comes back, and where that really
// goes is held to the way that was asked for. Through the real programs: MCP for what an agent does, a
// browser for what only a person may.
//
//   node cad3d-mcp/scenario/path.mjs [FOLDER] [--python VENV/bin/python] [--seed N] [--variants N]
//                                    [--without-browser]
//
// Where the tool is to be is worked out in this file from the rows of the task and its blend, and never
// read off an answer. path_check.py goes further: it has the STEP files and assembly.json of a package,
// finds with Open CASCADE where the rollers touch, and works the way out by itself. The angles that no
// step meets and the variants are drawn by the seed, which is printed and kept in report.json. Without
// --python, one that has Open CASCADE, or without a browser, what is left out is told of as not run, and
// this ends with 3. No model takes part, and nothing here was measured on a real thing.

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
  options: { python: { type: 'string' }, seed: { type: 'string' }, variants: { type: 'string', default: '2' }, 'without-browser': { type: 'boolean' } },
});
const out = positionals[0] ?? 'path-out';
const seed = Number(how.seed ?? Math.floor(Math.random() * 2 ** 32));
const checker = fileURLToPath(new URL('./path_check.py', import.meta.url));

// The task, by hand. Each row: the angle it ends at, the place there, and what kind of segment leads to it.

const [A, B, C, D, E] = [[-4, -2], [-2, 2], [0, 1], [1, -1], [4, 1]];
const UP = 2.5;
const TASK = [
  [0, [...A, UP]],
  [30, [...A, 0], 'lower'],
  [60, [...B, 0], 'draw'],
  [90, [...C, 0], 'draw'],
  [120, [...C, UP], 'lift'],
  [150, [...D, UP], 'travel'],
  [180, [...D, 0], 'lower'],
  [210, [...E, 0], 'draw'],
  [240, [...E, UP], 'lift'],
  [330, [...A, UP], 'travel'],
  [360, [...A, UP], 'dwell'],
];
/** What the text of the task allows, mm. */
const MAY = { xyMax: 0.1, xyRms: 0.05, zMax: 0.1, zDrawing: 0.05, xyLifting: 0.05, closing: 0.01, clear: 2 };

const wrap = (a, by = 360) => ((a % by) + by) % by;
/** Where the tool is to be at `angle`, and in which segment that is: an end is the next one's. */
function wanted(rows, angle) {
  const a = rows[0][0] + wrap(angle - rows[0][0]);
  const k = rows.findIndex((r, i) => i > 0 && a < r[0]);
  const [[from, p], [to, q, kind]] = [rows[k - 1], rows[k]];
  const u = (a - from) / (to - from);
  const s = 10 * u ** 3 - 15 * u ** 4 + 6 * u ** 5;
  return { kind, at: p.map((v, i) => v + s * (q[i] - v)) };
}
const target = (rows, more = {}) => ({
  schema: 'hsa.path-target/v1',
  title: 'Hai nét, một trục',
  frame: 'khung',
  tool: 'dau',
  units: { length: 'mm', angle: 'deg' },
  turn: 'ccw_seen_from_plus_z',
  law: 'poly345',
  start: { angle: rows[0][0], at: rows[0][1] },
  segments: rows.slice(1).map(([to, at, kind], k) => ({ id: `doan_${k + 1}`, kind, to, at })),
  levels: { drawing: 0, clear: MAY.clear },
  ...more,
});

/** Who gave what of the task: the user the strokes, whoever writes this the angles, the lifts and the
 *  way back. Nothing is said of the places of the travels, and so nothing is known of them. */
const DREW = { by: 'user', evidence: 'hai nét của đề kiểm tra' };
const SPLIT = { by: 'agent', evidence: 'tự chia góc, tự thêm nhấc, hạ và hồi' };
const GAVE = {
  'target.start.xy': DREW,
  ...Object.fromEntries(['doan_2', 'doan_3', 'doan_7'].flatMap((id) => [[`target.segments.${id}.xy`, DREW], [`target.segments.${id}.kind`, DREW]])),
  'target.levels.clear': DREW,
  'target.segments.*.to': SPLIT,
  'target.segments.*.kind': SPLIT,
};
/** The places that `by` gave, as an answer tells them. */
const given = (rows, by) => rows.filter((r) => r.by === by).flatMap((r) => r.places).sort();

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
const between = (from, to, digits = 2) => Number((from + draw() * (to - from)).toFixed(digits));

/** Another way: some strokes of some places, of another size, begun at another angle, each segment as
 *  long as it is far. */
function another() {
  const size = between(3, 8);
  const middle = [between(-15, 15), between(-15, 15)];
  const up = between(2.2, 3.5);
  const far = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1]);
  const place = (last) => {
    for (;;) {
      const p = middle.map((m) => Number((m + between(-size, size)).toFixed(2)));
      if (!last || far(p, last) > 0.3 * size) return p;
    }
  };
  const strokes = Array.from({ length: 1 + Math.floor(draw() * 3) }, () => 2 + Math.floor(draw() * 3));
  const ways = [];
  let last = null;
  let first = null;
  for (const count of strokes)
    for (let i = 0; i < count; i += 1) {
      const p = place(last);
      if (i > 0) ways.push([far(p, last), [...p, 0], 'draw']);
      else {
        if (last) ways.push([up, [...last, up], 'lift'], [far(p, last), [...p, up], 'travel']);
        first ??= p;
        ways.push([up, [...p, 0], 'lower']);
      }
      last = p;
    }
  ways.push([up, [...last, up], 'lift'], [far(first, last), [...first, up], 'travel'], [1, [...first, up], 'dwell']);
  const begin = between(-90, 200);
  const whole = ways.reduce((s, w) => s + w[0], 0);
  let gone = 0;
  const rows = [[begin, [...first, up]]];
  ways.forEach(([long, at, kind], k) => {
    gone += long;
    const to = k + 1 === ways.length ? begin + 360 : Number((begin + (360 * gone) / whole).toFixed(2));
    rows.push([to, at, kind]);
  });
  return rows;
}

/** Runs a program to its end: its exit code and what it said. */
const run = (program, args) =>
  new Promise((done, fail) => {
    execFile(program, args, { encoding: 'utf8', maxBuffer: 1 << 26, windowsHide: true, env: { ...process.env, PYTHONUTF8: '1' } }, (e, stdout, stderr) => {
      if (e && typeof e.code !== 'number') fail(e);
      else done({ code: e ? e.code : 0, stdout, stderr });
    });
  });

await mkdir(out, { recursive: true });
const root = await mkdtemp(join(tmpdir(), 'cad3d-path-'));
const data = join(root, 'Kho đường đi');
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
let agent = await Client.start(data, 'thử');
const heard = [];
try {
  console.log(`Seed ${seed}`);
  const open = (project) => agent.call('cad_open', { project });
  const layers = (p) => Object.fromEntries(['freedom', 'nominal', 'contact', 'clearance'].map((k) => [k, p.layers[k].status]));
  const apply = (p) => agent.call('cad_apply', { project: p.project, proposal: p.proposal, version: p.baseVersion ?? p.version });

  /** Where the tool really is at `angles`, in the order they are given. */
  async function reached(args, angles) {
    const all = [];
    for (let k = 0; k < angles.length; k += 100) {
      const { poses } = await agent.call('cad_motion_solve', { ...args, angles: angles.slice(k, k + 100), limit: 100 });
      for (const p of poses) {
        assert.equal(p.solved, true, `${p.angle}`);
        all.push([p.angle, p.probes.find((q) => q.id === 'dau').at]);
      }
    }
    assert.deepEqual(all.map((p) => p[0]), angles);
    return all;
  }
  /** Holds the way of a content to `rows` at every 0.1 degree of the turn, at both sides of every end,
   *  at odd angles and over three turns. The figures are worked out here. */
  async function held(args, rows) {
    const from = rows[0][0];
    // From where the task begins its turn, which need not be 0.
    const grid = Array.from({ length: 3600 }, (_, k) => (Math.round(from * 1e6) + k * 1e5) / 1e6);
    const ends = rows.slice(1).flatMap((r) => [r[0] - 1e-6, r[0], r[0] + 1e-6]);
    const odd = Array.from({ length: 120 }, () => between(0, 360, 6));
    const turns = [0, 45.3, 187.5, 300.01].flatMap((a) => [a, a + 360, a + 720]);
    const tries = await reached(args, [...grid, ...ends, ...odd]);
    const most = { xyMax: [0], zMax: [0], zDrawing: [0], xyLifting: [0], clear: [Infinity] };
    /** The same without the odd angles: those the program tried too, and names its worst of. */
    let alike;
    const worse = (k, mm, a) => mm > most[k][0] && (most[k] = [mm, a]);
    let sum = 0;
    tries.forEach(([a, at], k) => {
      if (k === grid.length + ends.length) alike = { ...most };
      const { kind, at: due } = wanted(rows, a);
      const xy = Math.hypot(at[0] - due[0], at[1] - due[1]);
      if (k < grid.length) sum += xy * xy;
      worse('xyMax', xy, a);
      worse('zMax', Math.abs(at[2] - due[2]), a);
      // Beside an end the kind is that of the other side: those are held to the schedule alone.
      if (k >= grid.length && k < grid.length + ends.length) return;
      if (kind === 'draw') worse('zDrawing', Math.abs(at[2]), a);
      if (kind === 'lift' || kind === 'lower') worse('xyLifting', xy, a);
      if (kind === 'travel' && at[2] < most.clear[0]) most.clear = [at[2], a];
    });
    const round = await reached(args, turns);
    const apart = (p, q) => Math.hypot(...p.map((v, i) => v - q[i]));
    const again = Math.max(...round.map(([, at], k) => apart(at, round[k - (k % 3)][1])));
    const [[, p], [, q]] = await reached(args, [from, from + 360]);
    const told = { ...most, alike, xyRms: [Math.sqrt(sum / grid.length)], closing: [Math.max(apart(p, q), again)] };
    for (const [k, limit] of Object.entries(MAY)) assert.ok(k === 'clear' ? told[k][0] >= limit : told[k][0] <= limit, `${k}: ${told[k]} against ${limit}`);
    return told;
  }
  /** Scans the whole turn to its end. */
  async function scan(args) {
    for (let v = await agent.call('cad_motion_scan', { limit: 100, ...args }); ; v = await agent.call('cad_motion_scan', { project: args.project, scan: v.scan.id, limit: 100 })) {
      if (v.scan.state === 'done') return v;
      assert.ok(['waiting', 'running'].includes(v.scan.state), `${v.scan.state}: ${v.scan.why}`);
    }
  }
  /** What the proof says, held to what was found here: its worst is that of the angles it tried, and what
   *  it says of every angle holds at those it did not try. */
  const agrees = (proof, found) => {
    for (const [k, c] of Object.entries({ xyMax: 'xyMax', zMax: 'zMax', zDrawing: 'zDrawing', xyLifting: 'xyLifting', xyRms: 'xyRms' })) {
      const { worstMm, atMostMm } = proof.checks[c];
      if (k !== 'xyRms') assert.ok(worstMm >= found.alike[k][0] - 1e-9, `${k}: told ${worstMm}, found ${found.alike[k][0]}`);
      if (k === 'xyRms') assert.ok(Math.abs(worstMm - found[k][0]) <= 1e-7, `rms: ${worstMm}, ${found[k][0]}`);
      if (k !== 'xyRms') assert.ok(typeof atMostMm === 'number' && found[k][0] <= atMostMm + 1e-9, `${k}: more than what is proved`);
    }
  };

  await step('The program tells what it takes and answers for a way before anything is there', async () => {
    const { projectKinds } = await agent.call('cad_capabilities');
    const { path } = projectKinds.find((k) => k.kind === 'parametric');
    assert.deepEqual([path.target, path.proof, path.tools], ['hsa.path-target/v1', 'hsa.path-proof/v1', ['cad_path_synthesize', 'cad_path_check']]);
  });

  let id;
  let made;
  await step('The two strokes are handed over, and a mechanism of one shaft comes back with what was chosen and why', async () => {
    made = await agent.call('cad_path_synthesize', { name: 'Hai nét, một trục', target: target(TASK), sources: GAVE });
    id = made.project;
    assert.deepEqual([made.status, made.proposal, made.cams.length], ['synthesized', null, 3]);
    assert.ok(made.chosen.length > 0 && made.chosen.every((c) => c.why && ['caller', 'program'].includes(c.limitBy)));
    figures.search = made.search;
    // What was not said is unknown, and what follows from another place, such as where the turn ends,
    // is told as that: neither is made the user's.
    assert.deepEqual(given(made.targetSources, 'user'), Object.keys(GAVE).filter((k) => GAVE[k] === DREW).map((k) => k.slice(7)).sort());
    const ids = TASK.slice(1).map((_, k) => `segments.doan_${k + 1}`);
    assert.deepEqual(given(made.targetSources, 'agent'), [...ids.slice(0, -1).map((s) => `${s}.to`), ...ids.filter((s) => !GAVE[`target.${s}.kind`]).map((s) => `${s}.kind`)].sort());
    assert.ok(given(made.targetSources, 'unknown').includes('segments.doan_5.xy'));
    assert.equal(made.valueOrigins.target.source.by, 'unknown');
  });

  let cams;
  await step('Its tool goes where the task says at 3600 even angles, both sides of every end, 120 odd ones and three turns', async () => {
    const { mechanism: m } = await agent.call('cad_motion_solve', { project: id });
    assert.deepEqual([m.freedom.withoutDriver, m.freedom.withDriver, m.freedom.redundant], [1, 0, 0]);
    cams = m.joints.filter((j) => j.type === 'cam_roller');
    figures.R1 = await held({ project: id }, TASK);
    const { proof, summary } = await agent.call('cad_path_check', { project: id });
    agrees(proof, figures.R1);
    // The same in short, with each segment by itself, and the height of its own.
    assert.deepEqual([summary.status, summary.broken, summary.unproved], ['BLOCKED', [], []]);
    assert.deepEqual(summary.segments.rows.map((r) => r[summary.segments.columns.indexOf('id')]), TASK.slice(1).map((_, k) => `doan_${k + 1}`));
    const height = summary.checks.find((c) => c.check === 'zClear');
    assert.ok(Math.abs(height.foundMm - figures.R1.alike.clear[0]) <= 1e-9 && height.roomMm === height.foundMm - MAY.clear, JSON.stringify(height));
    // A turn of 3200 steps in one answer, past the end of the turn, where the solver puts the tool.
    const { atGrid, ...rest } = await agent.call('cad_path_check', { project: id, brief: true, grid: { from: 350, num: 9, den: 80, count: 3200 } });
    assert.ok(!('proof' in rest) && atGrid.rows.length === 3200);
    const some = [0, 7, 88, 89, 1600, 3199];
    for (const [k, [, at]] of (await reached({ project: id }, some.map((k) => 350 + (k * 9) / 80))).entries()) at.forEach((v, i) => assert.ok(Math.abs(v - atGrid.rows[some[k]][i]) <= 1e-9, `step ${some[k]}: ${at}, ${atGrid.rows[some[k]]}`));
    // Nothing is known yet of what runs into what, and that is told and not taken for free.
    assert.deepEqual([proof.status, layers(proof)], ['BLOCKED', { freedom: 'PASS', nominal: 'PASS', contact: 'PASS', clearance: 'BLOCKED' }]);
  });

  await step('Backward, shuffled, still and past the end of the turn it is the same way', async () => {
    const some = Array.from({ length: 60 }, () => between(0, 360, 5));
    const known = new Map(await reached({ project: id }, some));
    for (const order of [some.toReversed(), some.map((a) => [draw(), a]).sort((p, q) => p[0] - q[0]).map(([, a]) => a), [some[0], some[0], some[1], some[0]]])
      for (const [a, at] of await reached({ project: id }, order)) assert.deepEqual(at, known.get(a), `${a}`);
    for (const [a, at] of await reached({ project: id }, some.map((a) => a - 720))) known.get(some.find((s) => s - 720 === a)).forEach((v, k) => assert.ok(Math.abs(at[k] - v) <= 1e-9));
  });

  await step('The whole turn is scanned: every pair is proved clear but the rollers on their cams, what is held together and what was declared', async () => {
    const v = await scan({ project: id });
    assert.deepEqual([v.result.coverage, v.conclusion.status], ['continuous', 'PASS'], JSON.stringify(v.conclusion));
    const meets = v.result.pairs.filter((p) => p.status !== 'clear');
    const { mechanism: m } = await agent.call('cad_motion_solve', { project: id });
    const held = m.joints.filter((j) => j.type === 'fixed');
    assert.equal(held.length, 6);
    const joined = [...cams.map((c) => [c.anchors.cam.on, c.anchors.roller.on]), ...held.map((j) => j.between)];
    for (const c of joined.map((two) => two.sort().join())) assert.ok(meets.some((p) => [p.a, p.b].sort().join() === c), `${c} does not touch`);
    const { proof } = await agent.call('cad_path_check', { project: id });
    assert.equal(proof.status, 'PASS', JSON.stringify(proof.layers));
    // What it was done with: the triangles that were made, and no figure where nothing was made yet.
    assert.ok(v.scan.mesh.triangles > 1000 && v.scan.mesh.solids > 1 && v.scan.mesh.largestSkin < v.scan.mesh.triangles, JSON.stringify(v.scan.mesh));
    figures.R1.scan = { seconds: v.scan.seconds, mesh: v.scan.mesh, counts: v.result.counts, work: v.result.work };
    figures.R1.proved = Object.fromEntries(Object.entries(proof.checks).map(([k, c]) => [k, c.atMostMm]));
    figures.R1.cams = proof.cams.filter((c) => c.cam).map((c) => ({ cam: c.cam, pressure: c.pressureAngle, wall: c.wall }));
  });

  for (const axis of ['x', 'y', 'z'])
    await step(`Cam ${axis} alone turned by 10° goes another way, is told as off its target by name, and passes nowhere`, async () => {
      const { phase } = made.cams.find((c) => c.moves === axis || c.part === `cam_${axis}`);
      const p = await agent.call('cad_propose', { project: id, version: (await open(id)).version, set: { [`${phase}.value`.replace('.value.value', '.value')]: 10 } });
      const { proof } = await agent.call('cad_path_check', { project: id, proposal: p.proposal });
      assert.deepEqual([proof.status, proof.layers.nominal.status, proof.layers.nominal.codes], ['FAIL', 'FAIL', ['path_off_target']]);
      const off = proof.problems.find((q) => q.code === 'path_off_target');
      assert.equal(off.details.cams[0].cam, `cam_${axis}`);
      // As far off as is found here at the angle that is named.
      const at = proof.worst.at.angle;
      const [[, is]] = await reached({ project: id, proposal: p.proposal }, [at]);
      const { at: due } = wanted(TASK, at);
      const by = axis === 'z' ? Math.abs(is[2] - due[2]) : Math.hypot(is[0] - due[0], is[1] - due[1]);
      assert.ok(by > 0.5 && Math.abs(proof.worst.mm - by) <= 1e-6, `${by} and ${proof.worst.mm}`);
      figures[`turned_${axis}`] = { mm: by, at };
    });

  await step('What cannot be made is refused with where and why, and nothing is left behind', async () => {
    const before = (await agent.call('cad_list_projects')).projects.length;
    // The strokes of the task in 2 degrees: the cam would have to push nearly sideways.
    const hurried = TASK.map(([a, ...r]) => [a === 60 ? 32 : a, ...r]);
    const e = await agent.refused('cad_path_synthesize', { name: 'Quá gấp', target: target(hurried), limits: { camDiameterMm: 60 } });
    assert.equal(e.code, 'path_infeasible', JSON.stringify(e));
    const [p] = e.problems;
    assert.deepEqual([p.details.segment.id, p.details.segment.kind], ['doan_2', 'draw']);
    assert.ok(p.details.angle >= 30 && p.details.angle <= 32 && p.reason && p.remedy);
    const gone = TASK.map((r, k) => (k === 10 ? [360, [...B, UP], 'dwell'] : r));
    const g = await agent.refused('cad_path_synthesize', { name: 'Không khép', target: target(gone) });
    assert.equal(g.code, 'invalid_target');
    assert.ok(g.problems.every((q) => q.path.startsWith('target.')));
    const s = await agent.refused('cad_path_synthesize', { name: 'Hết lượt', target: target(TASK), limits: { camDiameterMm: 75 }, budget: { candidates: 1 } });
    assert.ok(['search_exhausted', 'path_infeasible'].includes(s.code), s.code);
    assert.equal((await agent.call('cad_list_projects')).projects.length, before);
    figures.refused = { infeasible: p.details, notClosed: g.problems.map((q) => [q.code, q.path]), exhausted: { code: s.code, search: s.search ?? null } };
  });

  /** Holds a package to plate-studio verify and to the solver that knows only its STEP files. */
  async function outside(x, rows, verdict = 'PASS') {
    const file = join(out, basename(x.artifact.file));
    await copyFile(x.artifact.file, file);
    assert.equal(sha256(await readFile(file)), x.artifact.sha256);
    const v = await run(studio, ['verify', file, '--json']);
    const said = JSON.parse(v.stdout);
    assert.deepEqual([said.verdict, said.kind], [verdict, 'motion'], v.stdout);
    assert.deepEqual(said.holds?.motion?.path ?? null, verdict === 'PASS' ? x.path : (said.holds?.motion?.path ?? null));
    if (verdict === 'PASS') assert.deepEqual([said.holds.sources.schema, said.holds.sources.target, said.holds.sources.identityVerified], ['hsa.sources/v2', 'places', false]);
    const one = { file: basename(file), sha256: x.artifact.sha256, bytes: x.artifact.bytes, verdict, path: x.path };
    packages.push(one);
    if (how.python) {
      const [given, report] = [`${file}.due.json`, `${file}.checked.json`];
      await writeFile(given, JSON.stringify({ rows, may: MAY }));
      const r = await run(how.python, ['-I', checker, file, given, report]);
      assert.equal(r.code, 0, `${r.stdout}${r.stderr}`);
      one.checked = JSON.parse(await readFile(report, 'utf8')).figures;
    }
    return one;
  }

  await step('What is off its target goes out for finding the fault only, with the figures and without a solid', async () => {
    const { project } = await agent.call('cad_path_synthesize', { name: 'Lệch pha', target: target(TASK) });
    const p = await agent.call('cad_propose', { project, version: (await open(project)).version, set: { 'parameters.phase_x.value': 10 } });
    await apply(p);
    const { version, contentHash } = await open(project);
    assert.equal((await agent.refused('cad_save_revision', { project, version, contentHash, name: 'Lệch' })).code, 'approval_required');
    const x = await agent.call('cad_motion_export', { project, contentHash, diagnostic: true });
    assert.match(x.artifact.file, /CHUA-DAT/);
    assert.equal(x.path.status, 'FAIL');
    assert.ok(!x.files.some((f) => /\.(step|dxf)$/.test(f.path)));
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
    const hand = (project, revision, contentHash, more = {}) => agent.call('cad_motion_export', { project, revision, contentHash, ...more });
    const ENDS = TASK.map((r) => r[0]);
    let first;
    let hash;
    await step('R1 is kept only once a person approved it, and is handed over with every end of a segment as a STEP file', async () => {
      const { version, contentHash } = await open(id);
      hash = contentHash;
      assert.equal((await agent.refused('cad_save_revision', { project: id, version, contentHash, name: 'Chưa duyệt' })).code, 'approval_required');
      await approve(id, 'trang-duyet-R1');
      await save(id, 'Hai nét');
      first = await hand(id, 'R1', hash, { steps: ENDS });
      assert.deepEqual([first.path.status, first.poses.length], ['PASS', ENDS.length]);
      figures.R1.outside = (await outside(first, TASK)).checked;
    });
    if (how.python)
      await step('The check from outside finds a cam that was turned after it was handed over, whichever it is', async () => {
        const file = join(out, basename(first.artifact.file));
        const seen = await Promise.all(['cam_x', 'cam_y', 'cam_z'].map(async (cam) => {
          const r = await run(how.python, ['-I', checker, file, `${file}.due.json`, '--turn', cam, '10']);
          return [r.code, /NOT SO: (xyMax|zMax) within/.test(r.stdout), /NOT SO: samples.csv is where/.test(r.stdout)];
        }));
        assert.deepEqual(seen, seen.map(() => [1, true, true]));
      });

    // B goes elsewhere, and all else stays.
    const moved = TASK.map(([a, at, kind]) => [a, at[0] === B[0] && at[1] === B[1] ? [-2.5, 2.4, at[2]] : at, kind]);
    await step('R2 moves one point: it is put together anew as a proposal, takes a new approval, and R1 stays', async () => {
      const p = await agent.call('cad_path_synthesize', { project: id, version: (await open(id)).version, target: target(moved) });
      assert.ok(p.proposal);
      assert.equal((await open(id)).contentHash, hash, 'a proposal changed the draft');
      await agent.call('cad_apply', { project: id, proposal: p.proposal, version: p.version });
      const now = await open(id);
      assert.deepEqual([now.approval.state, now.revisions.length], ['stale', 1]);
      // Nobody said who moved it, so it is not the user's point any more; the others are what they were.
      assert.ok(given(now.targetSources, 'unknown').includes('segments.doan_2.xy') && given(now.targetSources, 'user').includes('segments.doan_3.xy'));
      figures.R2 = await held({ project: id }, moved);
      // R1 is held to its own target still, and goes its own way.
      const { proof } = await agent.call('cad_path_check', { project: id, revision: 'R1' });
      assert.equal(proof.contentHash, hash);
      agrees(proof, figures.R1);
      assert.equal((await agent.refused('cad_save_revision', { project: id, version: now.version, contentHash: now.contentHash, name: 'Chưa duyệt lại' })).code, 'stale_approval');
      await approve(id, 'trang-duyet-R2');
      const saved = await save(id, 'Dời điểm B');
      assert.deepEqual(saved.revisions.map((r) => r.id), ['R1', 'R2']);
      const second = await hand(id, 'R2', now.contentHash);
      assert.notEqual(second.path.targetSha256, first.path.targetSha256);
      figures.R2.outside = (await outside(second, moved)).checked;
    });
    await step('After a cold start R1 is the same to the last byte', async () => {
      heard.push(...agent.said);
      agent.child.kill('SIGKILL');
      await agent.gone;
      agent = await Client.start(data, 'thử');
      const { revisions, contentHash } = await open(id);
      assert.deepEqual([revisions.length, revisions[0].contentHash, contentHash === hash], [2, hash, false]);
      const again = await hand(id, 'R1', hash, { steps: ENDS });
      assert.equal(again.artifact.sha256, first.artifact.sha256, 'R1 is another');
    });
  }

  // Others of its kind, drawn by the seed.
  figures.variants = [];
  for (let k = 0, tries = 0; k < Number(how.variants) && tries < 20; tries += 1) {
    const rows = another();
    const told = `${rows.length - 1} segments from ${rows[0][0]}°`;
    let v = null;
    let e = null;
    const name = `Biến thể ${tries + 1}`;
    await step(`Another way of seed ${seed}: ${told}`, async () => {
      try {
        v = await agent.call('cad_path_synthesize', { name, target: target(rows) });
      } catch {
        // Not every way that is drawn can be made. Then it has to be told where and why.
        e = await agent.refused('cad_path_synthesize', { name, target: target(rows) });
        assert.ok(['path_infeasible', 'search_exhausted'].includes(e.code), JSON.stringify(e));
        assert.ok(e.problems.length > 0 && e.problems.every((p) => p.reason));
        figures.variants.push({ rows, refused: e.code, why: e.problems[0].reason });
        return;
      }
      const found = await held({ project: v.project }, rows);
      const s = await scan({ project: v.project });
      const { proof } = await agent.call('cad_path_check', { project: v.project });
      agrees(proof, found);
      assert.equal(proof.status, 'PASS', JSON.stringify([proof.layers, s.conclusion]));
      figures.variants.push({ rows, found, seconds: s.scan.seconds });
    });
    if (v) k += 1;
  }
  assert.equal(figures.variants.filter((v) => v.found).length, Number(how.variants), 'too few ways of this seed could be made');
  if (!how.python) left('The packages solved again by another kernel', 'no --python');

  const status = missing.length ? 'incomplete' : 'passed';
  heard.push(...agent.said);
  await writeFile(join(out, 'lenh-mcp.jsonl'), transcript(heard, data, dirname(studio)));
  const programs = Object.fromEntries(await Promise.all([server, studio].map(async (p) => [basename(p), sha256(await readFile(p))])));
  const machine = { processors: availableParallelism(), model: cpus()[0]?.model.trim() ?? null };
  const report = { status, on: `${platform()} ${release()}`, machine, programs, model: 'none took part', approvedBy: how['without-browser'] ? null : 'a program that stands in for a person, as a rehearsal', physicallyMeasured: false, seed, seconds: Math.round((performance.now() - begun) / 100) / 10, figures, packages, steps };
  await writeFile(join(out, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(status === 'passed' ? 'Everything held. No model took part, and nothing was measured on a real thing.' : 'What was run held. The rest was not run.');
  process.exitCode = status === 'passed' ? 0 : 3;
} finally {
  await someone?.close();
  agent.child.kill('SIGKILL');
  await agent.gone;
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
