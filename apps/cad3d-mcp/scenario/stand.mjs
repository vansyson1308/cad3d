// The still stand of the public acceptance of round 8, from an empty store to packages that another
// kernel has read, through the real programs: MCP for what an agent does, a browser for what only a
// person may.
//
//   node cad3d-mcp/scenario/stand.mjs [FOLDER] [--python VENV/bin/python] [--seed N] [--variants N]
//        [--without-browser]
//
// Every figure expected here is worked out in this file from the text of the task: volumes in closed
// form, the middle of every hole and sleeve, the box and the gaps. Nothing expected is read off an
// answer. With --python, one that has Open CASCADE (see step_check.py), assembly_check.py holds the
// STEP files of each package to those figures; without it that is told of as not run, and this ends
// with 3. So does --without-browser, since nothing is saved or packed unless a person approves it.
//
// The variants are drawn by the seed, which is printed and kept in report.json: the same seed draws
// the same ones. No model takes part.

import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { platform, release, tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { Client, server, studio } from './client.mjs';
import { sha256, transcript } from './record.mjs';

const { values: how, positionals } = parseArgs({
  allowPositionals: true,
  options: { python: { type: 'string' }, seed: { type: 'string' }, variants: { type: 'string', default: '2' }, 'without-browser': { type: 'boolean' } },
});
const out = positionals[0] ?? 'stand-out';
const seed = Number(how.seed ?? Math.floor(Math.random() * 2 ** 32));
const fixture = async (name) => JSON.parse(await readFile(new URL(`../../parametric/tests/fixtures/${name}.json`, import.meta.url), 'utf8'));
const checker = fileURLToPath(new URL('./assembly_check.py', import.meta.url));

// By hand, from the text of the task. Lengths in mm, angles in degrees.

const RING = 29; // The radius of the ring of holes.
const BOLT = 8.4 / 2;
const [BASE, FLANGE] = [8, 6]; // How thick the bracket and the flange are.
const rad = (d) => (d * Math.PI) / 180;
const STILL = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
const about = (d) => [[Math.cos(rad(d)), -Math.sin(rad(d)), 0], [Math.sin(rad(d)), Math.cos(rad(d)), 0], [0, 0, 1]];

function stand({ N, x, D, first = 13 }) {
  const angles = Array.from({ length: N }, (_, k) => first + (360 / N) * k);
  const round = (cx, cy) => angles.map((a) => [cx + RING * Math.cos(rad(a)), cy + RING * Math.sin(rad(a))]);
  const S = Math.PI * ((D / 2) ** 2 + N * BOLT ** 2);
  const holes = (cx, cy, to) => [{ x: cx, y: cy, r: D / 2, from: 0, to }, ...round(cx, cy).map(([hx, hy]) => ({ x: hx, y: hy, r: BOLT, from: 0, to }))];
  const placed = { bracket: { part: 'bracket', origin: [0, 0, 0], rotation: STILL }, flange: { part: 'flange', origin: [x, 3, BASE], rotation: STILL } };
  const gaps = [{ a: 'bracket', b: 'flange', gap: 0 }];
  round(x, 3).forEach(([hx, hy], k) => {
    placed[`sleeve.${k + 1}`] = { part: 'sleeve', origin: [hx, hy, 0], rotation: about(angles[k] - first + first) };
    gaps.push({ a: 'bracket', b: `sleeve.${k + 1}`, gap: BOLT - 4 }, { a: 'flange', b: `sleeve.${k + 1}`, gap: BOLT - 4 });
  });
  return {
    parts: {
      bracket: { volume: (14800 - 72 - S) * BASE, box: [[-74, -50, 0], [74, 50, BASE]], bores: holes(x, 3, BASE) },
      flange: { volume: (Math.PI * 38 ** 2 - S) * FLANGE, box: [[-38, -38, 0], [38, 38, FLANGE]], bores: holes(0, 0, FLANGE) },
      sleeve: { volume: Math.PI * (4 ** 2 - 2 ** 2) * 14, box: [[-4, -4, 0], [4, 4, 14]], bores: [{ x: 0, y: 0, r: 2, from: 0, to: 14 }] },
    },
    placed,
    box: [[-74, -50, 0], [74, 50, BASE + FLANGE]],
    gaps,
  };
}
const quantities = (due) => Object.values(due.placed).reduce((n, p) => ({ ...n, [p.part]: (n[p.part] ?? 0) + 1 }), {});

/** The arm of the other model, drilled at both ends, turned by `tilt` about Z and then moved to
 *  (100, 10, 3), with its pin in the round hole at the far end. */
function lever({ reach = 60, tilt = 30 } = {}) {
  const at = ([x, y, z]) => [100 + x * Math.cos(rad(tilt)) - y * Math.sin(rad(tilt)), 10 + x * Math.sin(rad(tilt)) + y * Math.cos(rad(tilt)), 3 + z];
  // A slot of two half circles, less a round hole cut off by a flat 4 from its middle.
  const cap = 6 ** 2 * Math.acos(4 / 6) - 4 * Math.sqrt(6 ** 2 - 4 ** 2);
  const arm = (2 * 12 * reach + Math.PI * 12 ** 2 - (Math.PI * 6 ** 2 - cap)) * 10 + Math.PI * 7 ** 2 * 5 - Math.PI * 3 ** 2 * 15;
  // A round pin: a cone, a shank, and a head whose edge is a quarter of a circle about the ring of
  // radius 5, by the theorem of Pappus.
  const pin = Math.PI * ((0.8 / 3) * (2 ** 2 + 2 * 2.8 + 2.8 ** 2) + 2.8 ** 2 * 17.2 + 5 ** 2) + 2 * Math.PI * ((5 * Math.PI) / 4 + 1 / 3);
  return {
    parts: { arm: { volume: arm, box: [[-12, -12, 0], [reach + 12, 12, 15]] }, pin: { volume: pin, box: [[-6, -6, 0], [6, 6, 19]] } },
    placed: { arm: { part: 'arm', origin: at([0, 0, 0]), rotation: about(tilt) }, pin: { part: 'pin', origin: at([reach, 0, -3]), rotation: about(tilt) } },
  };
}

const near = (what, got, want, within = 1e-9) => {
  const [g, w] = [[got].flat(3), [want].flat(3)];
  assert.equal(g.length, w.length, what);
  g.forEach((v, k) => assert.ok(Math.abs(v - w[k]) <= within * Math.max(1, Math.abs(w[k])), `${what}: ${v} against ${w[k]}`));
};

/** Holds an answer of the program to what is due. */
function holds(evaluation, due) {
  const { parts, occurrences, assembly, pairs } = evaluation;
  for (const [id, d] of Object.entries(due.parts)) {
    const p = parts.find((q) => q.id === id);
    near(`${id}: volume`, p.measures.volumeMm3, d.volume);
    near(`${id}: box`, [p.measures.bboxMin, p.measures.bboxMax], d.box);
    if (d.bores) assert.equal(p.measures.throughHoles, d.bores.length, `${id}: holes`);
  }
  assert.deepEqual(new Set(occurrences.map((o) => o.id)), new Set(Object.keys(due.placed)));
  for (const o of occurrences) {
    const d = due.placed[o.id];
    assert.equal(o.part, d.part);
    near(`${o.id}: origin`, o.origin, d.origin);
    near(`${o.id}: rotation`, o.rotation ?? STILL, d.rotation);
  }
  assert.equal(assembly.solids, Object.keys(due.placed).length);
  if (due.box) near('the box', [assembly.bboxMin, assembly.bboxMax], due.box);
  assert.equal(pairs.interfering, 0);
  for (const g of due.gaps ?? []) {
    const p = pairs.near.find((q) => [q.a, q.b].sort().join() === [g.a, g.b].sort().join());
    near(`${g.a} to ${g.b}`, p.gapMm, g.gap);
  }
}

/** Runs a program to its end: its exit code and what it said. */
const run = (program, args) =>
  new Promise((done, fail) => {
    execFile(program, args, { encoding: 'utf8', maxBuffer: 1 << 26, windowsHide: true, env: { ...process.env, PYTHONUTF8: '1' } }, (e, stdout, stderr) => {
      if (e && typeof e.code !== 'number') fail(e);
      else done({ code: e ? e.code : 0, stdout, stderr });
    });
  });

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

await mkdir(out, { recursive: true });
const root = await mkdtemp(join(tmpdir(), 'cad3d-stand-'));
const data = join(root, 'Kho cụm giá đỡ');
const steps = [];
const missing = [];
const packages = [];
const sizes = {};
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
  const model = await fixture('stand-r1');
  const R1 = { N: 5, x: -6, D: 20 };
  const R2 = { N: 7, x: 4, D: 24 };
  const to = ({ N, x, D, first }) => ({ 'parameters.N.value': N, 'parameters.x.value': x, 'parameters.D.value': D, ...(first !== undefined && { 'parameters.first.value': first }) });
  const open = (project) => agent.call('cad_open', { project });
  const propose = async (project, set, more = {}) => agent.call('cad_propose', { project, version: (await open(project)).version, set, ...more });
  const apply = (p) => agent.call('cad_apply', { project: p.project, proposal: p.proposal, version: p.baseVersion });
  const keep = async (project, name) => {
    const { version, contentHash } = await open(project);
    return { project, version, contentHash, name };
  };
  const pictures = async (args, name) => {
    const { images } = await agent.call('cad_preview', { width: 1200, ...args });
    await Promise.all(images.map((png, k) => writeFile(join(out, `${name}${images.length > 1 ? `-${k + 1}` : ''}.png`), png)));
  };

  await step('An empty store, and a program that says it takes declared parts', async () => {
    assert.deepEqual((await agent.call('cad_list_projects')).projects, []);
    const can = await agent.call('cad_capabilities');
    const kind = can.projectKinds.find((k) => k.kind === 'parametric');
    assert.equal(kind.schema, model.schema);
    sizes.capabilities = JSON.stringify(kind).length;
  });

  let id;
  await step('The stand at N = 5, x = -6, D = 20, by one call, is what the text of the task comes to', async () => {
    const made = await agent.call('cad_create_model', { name: 'Cụm giá đỡ tĩnh', model });
    id = made.project;
    assert.equal(made.status, 'ready');
    holds(made.evaluation, stand(R1));
    assert.equal(made.evaluation.parts.length, 3);
    sizes.model = JSON.stringify(model).length;
    sizes.create = JSON.stringify(made).length;
    await pictures({ project: id, views: ['iso', 'top'] }, 'R1');
    return { definitions: 3, solids: made.evaluation.assembly.solids, milliseconds: made.evaluation.milliseconds };
  });

  await step('One figure at a time, each put forward by itself, moves what hangs on it and nothing else', async () => {
    for (const change of [{ N: 6 }, { N: 12 }, { x: 0 }, { x: 8 }, { D: 26 }, { first: -20 }]) {
      const q = await propose(id, Object.fromEntries(Object.entries(change).map(([k, v]) => [`parameters.${k}.value`, v])));
      assert.equal(q.status, 'ready');
      holds(q.evaluation, stand({ ...R1, ...change }));
      const sleeve = q.difference.parts.find((p) => p.id === 'sleeve');
      if (change.N) near('a sleeve', sleeve.after.volumeMm3, sleeve.before.volumeMm3, 0);
      // Where only x moves, the bracket keeps every figure and is another solid all the same.
      else assert.deepEqual(q.difference.unchangedParts, 'x' in change ? ['flange', 'sleeve'] : ['sleeve']);
      for (const p of q.difference.parts) assert.equal(p.sameShape, p.id === 'sleeve', p.id);
      sizes.propose = JSON.stringify(q).length;
    }
    assert.equal((await open(id)).version, 1, 'something was stored');
  });

  await step('An open profile, a circle of references and a missing one are refused, and nothing is stored', async () => {
    const before = await open(id);
    const [px, py] = [{ param: 'x' }, { param: 'y' }];
    for (const [set, code, object] of [
      [{ 'parts.bracket.profiles.outline.loops.edge': { path: { start: [-74, -50], segments: [{ line: [74, -50] }, { line: [74, 38] }, { line: [62, 50] }, { line: [-74, 50] }] } } }, 'profile_open', 'outline'],
      [{ 'parameters.x.value': py, 'parameters.y.value': px }, 'reference_cycle', 'x'],
      [{ 'parts.flange.features.holed.tools': ['nothing'] }, 'reference_missing', 'holed'],
      [{ 'parameters.D.value': { deg: 20 } }, 'unit_mismatch', 'D'],
      [{ 'parameters.N.value': 4.5 }, 'count_not_whole', 'N'],
      [{ 'parameters.N.value': 13 }, 'out_of_range', 'N'],
    ]) {
      const e = await agent.refused('cad_propose', { project: id, version: before.version, set });
      assert.equal(e.code, 'invalid_model');
      const p = e.problems.find((q) => q.code === code);
      assert.ok(p, `${code}: ${JSON.stringify(e.problems)}`);
      assert.equal(p.object.id, object);
      assert.ok(p.reason && p.remedy);
    }
    assert.deepEqual(await open(id), before);
  });

  const moved = { 'occurrences.sleeve.place.0.translate.0': { add: [{ param: 'x' }, { param: 'ring' }, { mm: 1 }] } };
  await step('Sleeves 1 mm off their holes are found to share room, and the lot goes nowhere', async () => {
    const wrong = await agent.call('cad_create_model', { name: 'Ống lệch 1 mm', model });
    const q = await propose(wrong.project, moved);
    assert.equal(q.status, 'interference');
    const met = q.evaluation.problems.filter((p) => p.code === 'interference');
    // Pushed out from the middle by 1 mm, each sleeve runs into the hole of the bracket and of the flange.
    assert.equal(met.length, 2 * R1.N);
    assert.ok(met.every((p) => p.details.sharedMm3 > 0 && p.details.a !== p.details.b));
    await apply(q);
    const e = await agent.refused('cad_save_revision', await keep(wrong.project, 'Lỗi'));
    assert.deepEqual([e.code, e.problems[0].code], ['blocked', 'interference']);
    const { contentHash } = await open(wrong.project);
    const x = await agent.refused('cad_export_verified', { project: wrong.project, revision: 'draft', contentHash });
    assert.equal(x.code, 'blocked');
    await pictures({ project: wrong.project, views: ['iso'] }, 'ong-lech');
  });

  await step('One sleeve alone 1 mm off along X is found, with who it runs into and how much', async () => {
    const wrong = await agent.call('cad_create_model', { name: 'Một ống lệch 1 mm', model });
    const stray = {
      part: 'sleeve',
      place: [
        { translate: [{ add: [{ param: 'x' }, { param: 'ring' }] }, { param: 'y' }, 0] },
        { rotate: { axis: [0, 0, 1], angle: { add: [{ param: 'first' }, { mul: [2, { param: 'pitch' }] }] }, through: [{ param: 'x' }, { param: 'y' }, 0] } },
        { translate: [1, 0, 0] },
      ],
    };
    const q = await propose(wrong.project, { 'occurrences.sleeve.pattern.skip': [3], 'occurrences.stray': stray });
    assert.equal(q.status, 'interference');
    // What of a disc of radius 4 lies outside a hole of radius 4.2 whose middle is 1 away.
    const [r, R, d] = [4, 4.2, 1];
    const lens =
      r ** 2 * Math.acos((d ** 2 + r ** 2 - R ** 2) / (2 * d * r)) +
      R ** 2 * Math.acos((d ** 2 + R ** 2 - r ** 2) / (2 * d * R)) -
      Math.sqrt((-d + r + R) * (d + r - R) * (d - r + R) * (d + r + R)) / 2;
    const met = q.evaluation.problems.filter((p) => p.code === 'interference').map((p) => p.details);
    assert.deepEqual(new Set(met.map((m) => [m.a, m.b].sort().join())), new Set(['bracket,stray', 'flange,stray']));
    for (const m of met) near(`${m.a} and ${m.b}`, m.sharedMm3, (Math.PI * r ** 2 - lens) * ([m.a, m.b].includes('flange') ? FLANGE : BASE), 1e-8);
    await apply(q);
    const { contentHash } = await open(wrong.project);
    const x = await agent.refused('cad_export_verified', { project: wrong.project, revision: 'draft', contentHash });
    assert.equal(x.code, 'blocked');
    await pictures({ project: wrong.project, views: ['iso'] }, 'mot-ong-lech');
  });

  await step('Of two proposals made on one version the later one to come is refused', async () => {
    const other = await agent.call('cad_create_model', { name: 'Hai đề xuất', model });
    const [a, b] = [await propose(other.project, { 'parameters.N.value': 6 }), await propose(other.project, { 'parameters.N.value': 8 })];
    await apply(b);
    const e = await agent.refused('cad_apply', { project: other.project, proposal: a.proposal, version: a.baseVersion });
    assert.equal(e.code, 'conflict');
    near('eight holes', (await open(other.project)).figures.N, 8);
  });

  let bent;
  await step('A part that is no turn of itself stands where it was turned and then moved', async () => {
    const made = await agent.call('cad_create_model', { name: 'Tay đòn', model: await fixture('lever') });
    bent = made.project;
    holds(made.evaluation, lever());
    // The other way round, and the other sign, are other places: an answer that mixed them up is seen.
    assert.throws(() => holds(made.evaluation, { ...lever({ tilt: -30 }), box: undefined }));
    const q = await propose(bent, { 'parameters.tilt.value': 200, 'parameters.reach.value': 75 });
    holds(q.evaluation, lever({ reach: 75, tilt: 200 }));
    await pictures({ project: bent, views: ['iso', 'top'] }, 'tay-don');
  });

  // What a person has to approve before it is saved, and what is read back from outside.

  /** Saves the draft as a revision and packs it: the package, held to `due` by whoever can. */
  async function handed(project, name, due) {
    const { revision, revisions } = await agent.call('cad_save_revision', await keep(project, name));
    return packed(project, revision, revisions.find((r) => r.id === revision).contentHash, due);
  }
  async function packed(project, revision, contentHash, due) {
    const from = performance.now();
    const x = await agent.call('cad_export_verified', { project, revision, contentHash });
    const milliseconds = Math.round(performance.now() - from);
    assert.deepEqual(Object.fromEntries(x.bom.map((b) => [b.part, b.quantity])), quantities(due));
    const file = join(out, basename(x.artifact.file));
    await copyFile(x.artifact.file, file);
    assert.equal(sha256(await readFile(file)), x.artifact.sha256);
    const v = await run(studio, ['verify', file, '--json']);
    const said = JSON.parse(v.stdout);
    assert.deepEqual([v.code, said.verdict, said.kind, said.geometryVerified, said.traceVerified], [0, 'PASS', 'parametric', true, null]);
    assert.equal(said.holds.contentHash, contentHash);
    const one = { file: basename(file), revision, sha256: x.artifact.sha256, bytes: x.artifact.bytes, milliseconds, contentHash, due };
    packages.push(one);
    if (how.python) {
      const [given, report] = [`${file}.due.json`, `${file}.open-cascade.json`];
      await writeFile(given, JSON.stringify(due));
      const r = await run(how.python, ['-I', checker, file, given, report]);
      assert.equal(r.code, 0, `${r.stdout}${r.stderr}`);
      const { passed, reader } = JSON.parse(await readFile(report, 'utf8'));
      one.openCascade = { reader, passed, failed: 0 };
    }
    return x;
  }

  const variants = [];
  const draw = drawn(seed);
  const tenth = (from, upTo) => Math.round((from + draw() * (upTo - from)) * 10) / 10;
  while (variants.length < Number(how.variants)) {
    const v = { N: [4, 6, 8][Math.floor(draw() * 3)], x: tenth(-8, 8), D: tenth(16, 26), first: tenth(-60, 60) };
    if (v.first !== 13) variants.push(v);
  }

  if (how['without-browser']) left('Approvals, revisions, packages and what is read back from them', '--without-browser');
  else {
    const { person } = await import('./person.mjs');
    someone = await person();
    const approve = async (project, name) => {
      const { approval, contentHash, evaluation } = await open(project);
      await someone.approveModel(approval.page, { hash: contentHash, solids: evaluation.assembly.solids, picture: name && join(out, `${name}.png`) });
      assert.equal((await open(project)).approval.state, 'approved');
    };
    let first;
    await step('R1 is not kept before a person approves it, and is kept and packed after', async () => {
      const e = await agent.refused('cad_save_revision', await keep(id, 'Năm lỗ'));
      assert.equal(e.code, 'approval_required');
      await approve(id, 'trang-duyet-R1');
      first = await handed(id, 'Năm lỗ', stand(R1));
    });
    await step('R2 is one proposal of three figures, seen beside R1, approved anew, kept and packed', async () => {
      const q = await propose(id, to(R2), { label: 'Bảy lỗ' });
      assert.equal(q.difference.changesInAll, 3);
      holds(q.evaluation, stand(R2));
      const now = await apply(q);
      assert.deepEqual([now.approval.state, now.approval.reason], ['stale', 'edited']);
      const e = await agent.refused('cad_save_revision', await keep(id, 'Bảy lỗ'));
      assert.equal(e.code, 'stale_approval');
      await pictures({ project: id, views: ['iso', 'top'] }, 'R2');
      await pictures({ project: id, section: { axis: 'y', at: 3 } }, 'R2-cat');
      await approve(id, 'trang-duyet-R2');
      await handed(id, 'Bảy lỗ', stand(R2));
      const d = await agent.call('cad_compare', { project: id, from: 'R1', to: 'R2' });
      assert.deepEqual([d.from.occurrences, d.to.occurrences], [7, 9]);
      assert.deepEqual(d.changes.values.map((v) => v.id).sort(), ['D', 'N', 'pitch', 'x']);
    });
    await step('Closed and opened again, R1 and its package are what they were, to the byte', async () => {
      heard.push(agent.said);
      await agent.end();
      agent = await Client.start(data, 'phiên khác');
      const { revisions } = await open(id);
      assert.deepEqual(revisions.map((r) => [r.id, r.approval.state]), [['R1', 'approved'], ['R2', 'approved']]);
      const again = await agent.call('cad_export_verified', { project: id, revision: 'R1', contentHash: revisions[0].contentHash });
      assert.equal(again.artifact.sha256, first.artifact.sha256);
      assert.equal(sha256(await readFile(again.artifact.file)), first.artifact.sha256);
      holds((await agent.call('cad_evaluate', { project: id, revision: 'R1' })).evaluation, stand(R1));
    });
    await step('The turned part is packed too', async () => {
      await approve(bent);
      await handed(bent, 'Nghiêng 30°', lever());
    });
    for (const [k, v] of variants.entries())
      await step(`Variant ${k + 1} of seed ${seed}: N = ${v.N}, x = ${v.x}, D = ${v.D}, first hole at ${v.first}°`, async () => {
        const made = await agent.call('cad_create_model', { name: `Biến thể ${k + 1}`, model });
        const now = await apply(await propose(made.project, to(v)));
        holds(now.evaluation, stand(v));
        await approve(made.project);
        await handed(made.project, `Biến thể ${k + 1}`, stand(v));
        return v;
      });
    if (!how.python) left('The STEP files read by another kernel', 'no --python');
    else
      await step('The other kernel tells apart what is a hundredth of a millimetre or a sign off', async () => {
        // The same package against figures that are wrong in one place each: the check has to see it.
        const file = join(out, packages[0].file);
        const turned = join(out, packages.find((p) => p.due.placed.arm).file);
        const off = (due, change) => (change(due), due);
        const wrong = [
          [file, off(stand(R1), (d) => (d.placed['sleeve.3'].origin[0] += 0.01))],
          [file, off(stand(R1), (d) => (d.parts.bracket.bores[2].y += 0.01))],
          [file, off(stand(R1), (d) => (d.parts.flange.volume += 0.01))],
          [file, stand({ ...R1, first: 13 + 360 / 5 / 2 })],
          [turned, lever({ tilt: -30 })],
        ];
        const seen = await Promise.all(
          wrong.map(async ([zip, due], k) => {
            const given = join(root, `wrong-${k}.json`);
            await writeFile(given, JSON.stringify(due));
            return (await run(how.python, ['-I', checker, zip, given])).code;
          }),
        );
        assert.deepEqual(seen, wrong.map(() => 1));
      });
  }

  const status = missing.length ? 'incomplete' : 'passed';
  heard.push(agent.said);
  await writeFile(join(out, 'lenh-mcp.jsonl'), transcript(heard.flat(), data, dirname(studio)));
  const programs = Object.fromEntries(await Promise.all([server, studio].map(async (p) => [basename(p), sha256(await readFile(p))])));
  const report = { status, on: `${platform()} ${release()}`, programs, model: 'none took part', seed, variants, messageBytes: sizes, packages: packages.map(({ due, ...p }) => p), steps };
  await writeFile(join(out, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(status === 'passed' ? 'Everything held. No model took part.' : 'What was run held. The rest was not run.');
  process.exitCode = status === 'passed' ? 0 : 3;
} finally {
  await someone?.close();
  agent.child.kill('SIGKILL');
  await agent.gone;
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
