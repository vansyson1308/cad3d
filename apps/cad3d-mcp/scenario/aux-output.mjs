// A second thing driven by the shaft that already takes the tool along its way: an eccentric disc under
// the base pushes a slide in a guide of its own. It is drawn and declared by hand, for no program works
// one out. Held here, all through the real programs and from an empty store: the slide goes where the
// formula of an eccentric says; the word on the way of the tool stays a word on that alone; the second
// output, the joints nothing shows to be held and what is taken for granted are told as data and to the
// user; and a synthesis that would drop what was added is refused and never gets its way by itself.
//
//   node cad3d-mcp/scenario/aux-output.mjs [FOLDER] [--python VENV/bin/python] [--seed N]
//                                          [--without-browser]
//
// The approval is pressed on the real page by a program that stands in for a person: that is a rehearsal
// and no approval by anyone. The angles between the even ones are drawn by the seed. What is found at
// angles is found at those angles and proves nothing between them; that is what the scan is for. Without
// --python, one that has Open CASCADE, or without a browser, what is left out is told of as not run, and
// this ends with 3. No model takes part, and nothing here was measured on a real thing.

import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { platform, release, tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { ADDED, ALTERED, DISC, ROLLER, THROW, due, withAux } from './second-output.mjs';
import { Client, server, studio } from './client.mjs';
import { sha256, transcript } from './record.mjs';

const { values: how, positionals } = parseArgs({
  allowPositionals: true,
  options: { python: { type: 'string' }, seed: { type: 'string' }, 'without-browser': { type: 'boolean' } },
});
const out = positionals[0] ?? 'aux-out';
const seed = Number(how.seed ?? Math.floor(Math.random() * 2 ** 32));
const checker = fileURLToPath(new URL('./path_check.py', import.meta.url));
const target = JSON.parse(await readFile(new URL('../../parametric/tests/fixtures/round10/two-strokes.target.json', import.meta.url), 'utf8'));
/** What the task allows of the way of the tool, mm. */
const MAY = { xyMax: 0.1, xyRms: 0.05, zMax: 0.1, zDrawing: 0.05, xyLifting: 0.05, closing: 0.01, clear: 2 };
const BESIDE = ['aux_cam', 'aux_roller', 'aux_slide'];
/** The joints of the mechanism and of the second output that let two parts move on each other. */
const LOOSE = ['guide_aux', 'push_aux'];

/** Numbers that the same seed draws again (mulberry32, by Tommy Ettinger, in the public domain). */
let state = seed >>> 0;
const draw = () => {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
};
const EVEN = Array.from({ length: 360 }, (_, k) => k);
const ODD = Array.from({ length: 128 }, () => Number((draw() * 1080 - 360).toFixed(6)));

await mkdir(out, { recursive: true });
const root = await mkdtemp(join(tmpdir(), 'cad3d-aux-'));
const data = join(root, 'kho');
const begun = performance.now();
const [steps, missing, heard, figures] = [[], [], [], {}];
const left = (what, why) => {
  missing.push({ what, why });
  console.log(`NOT RUN: ${what}: ${why}`);
};
async function step(what, act) {
  const from = performance.now();
  await act();
  const seconds = Math.round((performance.now() - from) / 100) / 10;
  steps.push({ what, seconds });
  console.log(`${String(steps.length).padStart(2)}. ${what} (${seconds} s)`);
}
/** Runs a program to its end: its exit code and what it said. */
const run = (program, args) =>
  new Promise((done, fail) => {
    execFile(program, args, { encoding: 'utf8', maxBuffer: 1 << 26, windowsHide: true, env: { ...process.env, PYTHONUTF8: '1' } }, (e, stdout, stderr) => {
      if (e && typeof e.code !== 'number') fail(e);
      else done({ code: e ? e.code : 0, stdout, stderr });
    });
  });

let agent = await Client.start(data, 'đầu phụ');
let someone = null;
try {
  console.log(`Seed ${seed}`);
  const open = (project) => agent.call('cad_open', { project });
  /** Where the probes are at `angles`, in the order they are given. */
  async function reached(args, angles) {
    const all = [];
    for (let k = 0; k < angles.length; k += 100) {
      const { poses } = await agent.call('cad_motion_solve', { ...args, angles: angles.slice(k, k + 100), limit: 100, brief: true });
      for (const p of poses) {
        assert.ok(p.solved && p.limits === 'within', JSON.stringify(p));
        all.push(Object.fromEntries(p.probes.map((q) => [q.id, q.at])));
      }
    }
    assert.equal(all.length, angles.length);
    return all;
  }
  /** How far the slide is at most from where the eccentric has it, and at which angle. */
  async function worst(args) {
    const all = await reached(args, [...EVEN, ...ODD]);
    const off = all.map(({ phu }, k) => [Math.hypot(phu[0] - middle[0] - due([...EVEN, ...ODD][k]), phu[1] - middle[1], phu[2] - LAYER), [...EVEN, ...ODD][k]]);
    return off.reduce((a, b) => (b[0] > a[0] ? b : a));
  }
  const scan = async (args) => {
    for (let v = await agent.call('cad_motion_scan', { ...args, brief: true }); ; v = await agent.call('cad_motion_scan', { project: args.project, scan: v.scan.id, brief: true })) {
      if (v.scan.state === 'done') return v;
      assert.ok(['waiting', 'running'].includes(v.scan.state), `${v.scan.state}: ${v.scan.why}`);
    }
  };
  /** A word on the way of the tool: what it is of, and what it is not. */
  const apart = (scope, { beside = BESIDE } = {}) => {
    assert.equal(scope.schema, 'hsa.scope/v1');
    assert.deepEqual([scope.judged.tool, scope.judged.frame, scope.machine], [target.tool, target.frame, 'NOT_JUDGED']);
    assert.deepEqual(scope.notJudged.map((n) => n.part).sort(), beside);
    assert.ok(scope.support.every((s) => s.status === 'UNVERIFIED'));
    assert.ok(!JSON.stringify(scope).includes('PASS'));
    const told = scope.says.join('\n');
    for (const id of [...beside, ...scope.support.map((s) => s.joint)]) assert.ok(told.includes(id), `the user is not told of ${id}`);
    return Object.fromEntries(scope.support.map((s) => [s.joint, s.apartMm]));
  };
  /** The bytes of the project as they lie on the disk. */
  const stored = async (project) => {
    for (const name of (await readdir(data, { recursive: true })).filter((n) => n.endsWith('.json') && n.includes(project))) return sha256(await readFile(join(data, name)));
    throw new Error(`no file of ${project}`);
  };
  const again = async () => {
    heard.push(...agent.said);
    agent.child.kill('SIGKILL');
    await agent.gone;
    agent = await Client.start(data, 'đầu phụ');
  };

  let id;
  let made;
  let middle;
  const LAYER = -20;
  await step('The two strokes come back as a mechanism, and a second output is put into it by hand on the same shaft', async () => {
    const first = await agent.call('cad_path_synthesize', { name: 'Hai đầu ra', target });
    id = first.project;
    assert.deepEqual(first.scope.notJudged, []);
    const { model } = await agent.call('cad_evaluate', { project: id, measure: true });
    middle = model.occurrences.shaft.place[0].translate;
    const before = await reached({ project: id }, [...EVEN, ...ODD]);
    made = withAux(model);
    const put = await agent.call('cad_propose', { project: id, version: first.version, model: made, brief: true });
    assert.equal(put.status, 'ready', JSON.stringify(put.evaluation));
    await agent.call('cad_apply', { project: id, version: put.baseVersion, proposal: put.proposal, brief: true });
    // The tool goes where it went.
    const after = await reached({ project: id }, [...EVEN, ...ODD]);
    after.forEach((p, k) => p[target.tool].forEach((v, i) => assert.ok(Math.abs(v - before[k][target.tool][i]) < 1e-9)));
  });

  await step(`The slide is where e cos a + sqrt((R + r)² - e² sin² a) has it, at 360 even angles and 128 of seed ${seed}`, async () => {
    const [mm, at] = await worst({ project: id });
    assert.ok(mm < 1e-6, `${mm} mm at ${at}`);
    figures.second = { eccentric: { throwMm: THROW, discMm: DISC, rollerMm: ROLLER }, sampled: { even: EVEN.length, odd: ODD.length, worstMm: mm, at, provesBetween: false }, judged: false };
  });

  const support = {};
  await step('The way of the tool passes with the second output beside it, which is told as held to nothing', async () => {
    const v = await scan({ project: id });
    assert.deepEqual([v.conclusion.status, v.result.coverage, v.result.proved], ['PASS', 'continuous', true], JSON.stringify(v.conclusion));
    assert.deepEqual([v.scopeShort.notJudged.sort(), v.scopeShort.machine], [BESIDE, 'NOT_JUDGED']);
    const way = await agent.call('cad_path_check', { project: id, brief: true });
    assert.deepEqual([way.summary.status, way.layers.nominal, way.layers.clearance], ['PASS', 'PASS', 'PASS']);
    support.whole = apart(way.scope);
    for (const j of LOOSE) assert.ok(j in support.whole, `${j} is not told`);
    assert.ok(Math.abs(support.whole.guide_aux - 0.1) < 1e-6);
    figures.judged = { tool: way.scope.judged, status: way.summary.status, seconds: v.scan.seconds, leastProvedGap: v.result.leastProvedGap };
    figures.unverified = support.whole;
  });

  // A joint is a word. Take away what would hold the slide, and then what would hold the shaft, and each
  // of them moves on as before: nothing here may be read as a sign that they are held.
  for (const [name, gone, joint] of [['rail', ['aux_block', 'way_aux'], 'guide_aux'], ['bearing', ['bearing'], 'turn']])
    await step(`Without the ${name} all still moves and passes, and ${joint} is told as unverified as it was before`, async () => {
      const { version } = await open(id);
      const bare = structuredClone(made);
      const { features, profiles } = bare.parts.frame;
      for (const k of gone) {
        assert.ok(features[k] && profiles[k], k);
        delete features[k];
        delete profiles[k];
      }
      features.all.of = features.all.of.filter((k) => !gone.includes(k));
      features.made.tools = features.made.tools.filter((k) => !gone.includes(k));
      const p = await agent.call('cad_propose', { project: id, version, model: bare, brief: true });
      assert.equal(p.status, 'ready', JSON.stringify(p.evaluation));
      const v = await scan({ project: id, proposal: p.proposal });
      const way = await agent.call('cad_path_check', { project: id, proposal: p.proposal, brief: true });
      assert.deepEqual([v.conclusion.status, way.summary.status], ['PASS', 'PASS']);
      support[name] = apart(way.scope);
      assert.ok(joint in support[name] && v.scopeShort.unverifiedJoints.includes(joint));
      // How near the parts are tells it of the rail, 4.5 mm off, and not of the bearing: the shaft still
      // goes through the bore of the base.
      assert.ok(Math.abs(support[name][joint] - (name === 'rail' ? 4.5 : support.whole[joint])) < 1e-6, `${support[name][joint]}`);
      figures[`without_${name}`] = { joint, status: 'UNVERIFIED', apartMm: support[name][joint], wayOfTheTool: way.summary.status };
    });

  await step('A model takes one target: a list of them is refused, and so is a synthesis for two', async () => {
    const two = [target, { ...target, tool: 'phu' }];
    const { version } = await open(id);
    figures.oneTarget = [(await agent.refused('cad_propose', { project: id, version, model: { ...made, target: two } })).code, (await agent.refused('cad_path_synthesize', { name: 'Hai mục tiêu', target: two })).code];
  });

  let first;
  let was;
  if (how['without-browser']) left('Approval, revision, package, and what a synthesis leaves of them', '--without-browser');
  else {
    const { person } = await import('./person.mjs');
    someone = await person();
    const hand = (project, revision, contentHash) => agent.call('cad_motion_export', { project, revision, contentHash });
    await step('The page tells what is not judged before the yes; then it is kept, handed over and read again from outside', async () => {
      const { approval, contentHash } = await open(id);
      await someone.approveModel(approval.page, { hash: contentHash, picture: join(out, 'duyet.png'), beside: BESIDE });
      const { version } = await open(id);
      await agent.call('cad_save_revision', { project: id, version, contentHash, name: 'Có đầu ra phụ' });
      first = await hand(id, 'R1', contentHash);
      assert.equal(first.path.status, 'PASS');
      apart(first.scope);
      const file = join(out, basename(first.artifact.file));
      await copyFile(first.artifact.file, file);
      const v = await run(studio, ['verify', file, '--json']);
      const said = JSON.parse(v.stdout);
      assert.deepEqual([v.code, said.verdict, said.kind], [0, 'PASS', 'motion'], v.stdout);
      assert.deepEqual(said.holds.motion.scope, first.scope, 'the package is told otherwise than the project');
      figures.package = { file: basename(file), sha256: first.artifact.sha256, bytes: first.artifact.bytes, path: first.path };
    });
    if (how.python)
      await step('Another kernel solves the package again: both outputs are where they have to be at more than 3600 angles', async () => {
        const file = join(out, basename(first.artifact.file));
        const rows = [[target.start.angle, target.start.at], ...target.segments.map((s) => [s.to, s.at, s.kind])];
        const others = [{ probe: 'phu', eccentric: { throw: THROW, reach: DISC + ROLLER }, from: [middle[0], middle[1], LAYER], along: [1, 0, 0] }];
        await writeFile(`${file}.due.json`, JSON.stringify({ rows, may: MAY, others }));
        const r = await run(how.python, ['-I', checker, file, `${file}.due.json`, `${file}.checked.json`]);
        assert.equal(r.code, 0, `${r.stdout}${r.stderr}`);
        figures.package.checked = JSON.parse(await readFile(`${file}.checked.json`, 'utf8')).figures;
        assert.ok(figures.package.checked.others.phu.angles > 3600);
      });
    await step('After a cold start it is the same: content, approval, revision, and where the slide goes', async () => {
      was = await open(id);
      await again();
      const now = await open(id);
      assert.deepEqual([now.version, now.contentHash, now.approval, now.revisions], [was.version, was.contentHash, { ...was.approval, page: now.approval.page }, was.revisions]);
      assert.ok((await worst({ project: id }))[0] < 1e-6);
    });

    // Point C goes 0.25 mm higher, and all else stays.
    const moved = structuredClone(target);
    const C = target.segments[1].kind === 'draw' ? target.segments[2].at : null;
    for (const s of moved.segments) if (s.at[0] === C[0] && s.at[1] === C[1]) s.at[1] += 0.25;
    let refusal;
    await step('One point of the way is moved: the synthesis is refused with every place that would be lost, and nothing is touched', async () => {
      const bytes = await stored(id);
      const ask = { project: id, version: was.version, target: moved };
      refusal = await agent.refused('cad_path_synthesize', ask);
      const of = (change) => refusal.lost.filter((l) => l.change === change).map((l) => l.path).sort();
      assert.deepEqual([refusal.code, of('added'), of('changed'), of('removed'), refusal.lostInAll], ['would_lose_work', [...ADDED].sort(), [...ALTERED].sort(), [], ADDED.length + ALTERED.length]);
      assert.equal((await agent.refused('cad_path_synthesize', { ...ask, unlockPaths: ['parts', 'motion', 'occurrences'] })).code, 'would_lose_work');
      const now = await open(id);
      assert.deepEqual([now.version, now.contentHash, now.approval.state, now.revisions.length, await stored(id)], [was.version, was.contentHash, 'approved', 1, bytes]);
      figures.refused = { code: refusal.code, lost: refusal.lost, limits: refusal.limits };
    });
    await step('Once somebody chooses it, the new mechanism is a draft of its own that nobody approved, beside the old project', async () => {
      const bytes = await stored(id);
      const beside = await agent.call('cad_path_synthesize', { project: id, version: was.version, target: moved, branchName: 'Hai đầu ra, dời C' });
      assert.ok(beside.project !== id && !beside.proposal);
      assert.deepEqual([beside.branchedFrom.project, beside.branchedFrom.version, beside.branchedFrom.contentHash, beside.branchedFrom.leftBehind.lost], [id, was.version, was.contentHash, refusal.lost]);
      await again();
      const [old, now] = [await open(id), await open(beside.project)];
      assert.deepEqual([now.approval.state, now.revisions, now.scope.notJudged], ['pending', [], []]);
      assert.equal((await agent.refused('cad_save_revision', { project: beside.project, version: now.version, contentHash: now.contentHash, name: 'Chưa duyệt' })).code, 'approval_required');
      assert.deepEqual([old.version, old.contentHash, old.approval.state, old.revisions, await stored(id)], [was.version, was.contentHash, 'approved', was.revisions, bytes]);
      figures.branch = { approval: now.approval.state, revisions: 0, oldFileSha256: bytes };
    });
    await step('The old project goes on and comes back: a step is undone, R1 is brought back, and its package is the same to the last byte', async () => {
      const put = async (version, change) => {
        const p = await agent.call('cad_propose', { project: id, version, ...change, brief: true });
        return agent.call('cad_apply', { project: id, version, proposal: p.proposal, brief: true });
      };
      const other = { set: { 'motion.probes.phu.title': 'Đầu ra phụ, tên khác' } };
      const on = await put(was.version, other);
      assert.notEqual(on.contentHash, was.contentHash);
      const back = await agent.call('cad_undo', { project: id, version: on.version, brief: true });
      assert.equal(back.contentHash, was.contentHash);
      const gone = await put(back.version, other);
      const r = await put(gone.version, { fromRevision: 'R1' });
      assert.deepEqual([r.contentHash, r.revisions.length], [was.contentHash, 1]);
      const r1 = await hand(id, 'R1', was.contentHash);
      assert.equal(r1.artifact.sha256, first.artifact.sha256, 'R1 is another');
      assert.ok((await worst({ project: id, revision: 'R1' }))[0] < 1e-6);
    });
  }
  if (!how.python) left('The package solved again by another kernel', 'no --python');

  const status = missing.length ? 'incomplete' : 'passed';
  heard.push(...agent.said);
  await writeFile(join(out, 'lenh-mcp.jsonl'), transcript(heard, data, dirname(studio)));
  const programs = Object.fromEntries(await Promise.all([server, studio].map(async (p) => [basename(p), sha256(await readFile(p))])));
  const report = { status, on: `${platform()} ${release()}`, programs, model: 'none took part', approvedBy: how['without-browser'] ? null : 'a program that stands in for a person, as a rehearsal', physicallyMeasured: false, machine: 'NOT_JUDGED', seed, seconds: Math.round((performance.now() - begun) / 100) / 10, figures, notRun: missing, steps };
  await writeFile(join(out, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(status === 'passed' ? 'Everything held. The second output was held to its formula here and to no target by the program.' : 'What was run held. The rest was not run.');
  process.exitCode = status === 'passed' ? 0 : 3;
} finally {
  await someone?.close();
  agent.child.kill('SIGKILL');
  await agent.gone;
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
