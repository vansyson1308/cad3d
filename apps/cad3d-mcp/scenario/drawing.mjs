// From a drawing to two packages, by two agents who take turns on one folder with the app open:
//
//   node apps/cad3d-mcp/scenario/drawing.mjs [FOLDER] [DRAWING.json] [PICTURE]
//
// The first agent types the figures, a person approves them on the page of the app, R1 is saved and
// packed, and then everything is closed. The second finds the project by its id, changes the
// thickness alone, compares before anything is applied, and saves and packs R2 once the person has
// approved that too. The app is killed on the way, a change comes from the older version, and a
// pattern is moved into the other. Each expected figure is worked out here from the drawing. Give
// PICTURE, a PNG or JPEG file, and the person links it to the figures: a revision then names it.
// `R1.zip`, `R2.zip`, the pictures, what was said and `report.json` go into FOLDER.
//
// Without a file the drawing is “HS-06 REV A”, a trial plate, by the figures written on it. A file
// holds the same members. CAD3D_MCP names the program to try; plate-studio is taken from beside it.

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { platform, release, tmpdir } from 'node:os';
import { join } from 'node:path';

import { Client, server, studio } from './client.mjs';
import { person } from './person.mjs';
import { sha256, transcript } from './record.mjs';

const HS06 = {
  name: 'HS-06 REV A',
  plate: { width: 140, height: 90, thickness: 6 },
  a: { centerX: 0, centerY: 0, pitchX: 100, pitchY: 60, diameter: 6, rotation: 0 },
  b: { centerX: 5, centerY: 3, pitchX: 64, pitchY: 36, diameter: 4, rotation: 0 },
  // Not on the drawing: what the user said when asked.
  rules: { minHoleGap: 3, minEdgeGap: 3, source: 'Số minh họa do người dùng chọn', sample: true },
  then: { thickness: 8 },
  clash: { centerX: 16, centerY: 10, holes: ['A.NE', 'B.NE'] },
};

const out = process.argv[2] ?? 'drawing-out';
const drawing = process.argv[3] ? JSON.parse(await readFile(process.argv[3], 'utf8')) : HS06;
const picture = process.argv[4] ?? null;
await mkdir(out, { recursive: true });
const root = await mkdtemp(join(tmpdir(), 'cad3d-drawing-'));
const data = join(root, 'Kho dự án của xưởng', 'cad');
const near = (a, b, within = 1e-6) => assert.ok(Math.abs(a - b) <= within, `${a} against ${b}`);
const step = (text) => console.log(text);

/** The eight holes by name: half a pitch each way, turned by quarters, from the plate's middle. */
function holes({ a, b }) {
  return [['A', a], ['B', b]].flatMap(([name, p]) =>
    [['NE', 1, 1], ['NW', -1, 1], ['SW', -1, -1], ['SE', 1, -1]].map(([corner, sx, sy]) => {
      let [x, y] = [(sx * p.pitchX) / 2, (sy * p.pitchY) / 2];
      for (let q = 0; q < p.rotation; q += 90) [x, y] = [-y, x];
      return { id: `${name}.${corner}`, x: p.centerX + x, y: p.centerY + y, d: p.diameter };
    }),
  );
}

/** Holds what was measured to the drawing: each axis and diameter, the box and the volume. */
function matches(measured, thickness) {
  const want = holes(drawing);
  assert.equal(measured.holes.length, want.length);
  for (const h of want) {
    const m = measured.holes.find((m) => Math.hypot(m.x - h.x, m.y - h.y) < 1e-6);
    assert.ok(m, `no hole at ${h.id} (${h.x}, ${h.y})`);
    near(m.d, h.d);
  }
  const { width, height } = drawing.plate;
  near(measured.volumeMm3, thickness * want.reduce((v, h) => v - (Math.PI * h.d * h.d) / 4, width * height), 1e-6);
}

/** The app, as a user opens it, on the folder both agents were given. */
async function app() {
  const child = spawn(studio, ['--no-open', '--port', '0', '--data-dir', data], { stdio: ['ignore', 'pipe', 'inherit'] });
  const gone = new Promise((r) => child.once('close', r));
  const url = await new Promise((done, fail) => {
    let said = '';
    gone.then(() => fail(new Error(`the app ended: ${said}`)));
    child.stdout.on('data', (d) => {
      const at = /http:\/\/127\.0\.0\.1:\d+\//.exec((said += d));
      if (at) done(at[0]);
    });
  });
  return { url, kill: () => (child.kill('SIGKILL'), gone) };
}

const said = [];
const open = new Set();
const agent = async (name) => {
  const c = await Client.start(data, name);
  open.add(c);
  return c;
};
const leave = async (c) => {
  said.push(...c.said);
  open.delete(c);
  await c.end();
};
/** Checks a package with the program of its own and keeps a copy. */
const packed = async (artifact, name) => {
  const bytes = await readFile(artifact.file);
  assert.equal(sha256(bytes), artifact.sha256);
  await writeFile(join(out, `${name}.zip`), bytes);
  return { file: `${name}.zip`, sha256: artifact.sha256, verify: execFileSync(studio, ['verify', artifact.file], { encoding: 'utf8' }).split('\n')[0] };
};

const who = await person();
/** The figures as the person reads them off the drawing, by the names the page gives them. */
const figures = (thickness) => {
  const g = { plate: { ...drawing.plate, thickness }, a: drawing.a, b: drawing.b };
  const names = { plate: ['width', 'height', 'thickness'], a: ['pitchX', 'pitchY', 'diameter', 'centerX', 'centerY'] };
  return Object.fromEntries(Object.keys(g).flatMap((k) => (names[k] ?? names.a).map((n) => [`${k}.${n}`, g[k][n]])));
};
/** The draft is refused as nobody approved it, a person does, and the agent reads what is there. */
async function approved(c, project, at, code, thickness, how = {}) {
  const save = { project, version: at.version, contentHash: at.contentHash, name: 'Chưa ai duyệt' };
  const no = await c.refused('cad_save_revision', save);
  const pack = await c.refused('cad_export_verified', { project, revision: 'draft', contentHash: at.contentHash });
  assert.deepEqual([no.code, pack.code], [code, 'notSaved']);
  await who.approve(no.page, { expect: figures(thickness), ...how });
  const now = await c.call('cad_open', { project });
  assert.deepEqual([now.approval.state, now.contentHash], ['approved', at.contentHash]);
  return now;
}

const report = { drawing, system: `${platform()} ${release()}`, programs: {}, revisions: {} };
for (const f of [server, studio]) report.programs[f.split(/[\\/]/).pop()] = sha256(await readFile(f));
let page = null;
try {
  step('1. The app is open. The first agent makes the plate from the figures of the drawing');
  page = await app();
  const first = await agent('first-agent');
  const can = await first.call('cad_capabilities');
  assert.equal(can.workbench.url, page.url);
  assert.equal(can.workbench.servedByThisProcess, false);
  const set = { 'plate.width': drawing.plate.width, 'plate.height': drawing.plate.height, 'plate.thickness': drawing.plate.thickness };
  for (const g of ['a', 'b', 'rules']) for (const [k, v] of Object.entries(drawing[g])) set[`${g}.${k}`] = v;
  const { 'rules.minHoleGap': gap, 'rules.minEdgeGap': edge, 'rules.source': source, 'rules.sample': sample, ...written } = set;
  const made = await first.call('cad_create_plate', { name: drawing.name, set: written });
  // What the drawing does not say is named, not taken for read.
  assert.deepEqual(Object.keys(made.startingValues).sort(), ['rules.minEdgeGap', 'rules.minHoleGap', 'rules.sample', 'rules.source']);
  assert.equal(made.page, `${page.url}#${made.project}`);
  const { project } = made;
  const rules = await first.call('cad_propose', {
    ...{ project, version: made.version, label: 'Ngưỡng do người dùng chọn', unlock: ['rules'] },
    set: { 'rules.minHoleGap': gap, 'rules.minEdgeGap': edge, 'rules.source': source, 'rules.sample': sample },
  });
  const ready = await first.call('cad_apply', { project, proposal: rules.proposal, version: rules.baseVersion });
  const seen = await first.call('cad_preview', { project, views: ['top', 'iso'] });

  step('2. R1 is measured, saved and packed');
  const r1 = await first.call('cad_evaluate', { project, measure: true });
  matches(r1.measured, drawing.plate.thickness);
  matches(r1.measured.stepReadBack, drawing.plate.thickness);
  assert.ok(Object.values(ready.fieldOrigins).every((o) => o === 'provided'), 'every figure was given');
  const seenByOne = await approved(first, project, ready, 'approval_required', drawing.plate.thickness, { picture });
  const one = await first.call('cad_save_revision', { project, version: seenByOne.version, contentHash: ready.contentHash, name: 'Theo bản vẽ' });
  const kept = await first.call('cad_export_verified', { project, revision: 'R1', contentHash: one.contentHash });
  report.revisions.R1 = { contentHash: one.contentHash, ...(await packed(kept.artifact, 'R1')) };
  const before = await readFile(kept.artifact.file);

  step('3. Everything is closed, the project is renamed later, and the second agent still finds it by its id');
  await leave(first);
  await page.kill();
  page = await app();
  const second = await agent('second-agent');
  const list = await second.call('cad_list_projects');
  assert.ok(list.projects.some((p) => p.project === project && p.page === `${page.url}#${project}`));
  const there = await second.call('cad_open', { project });
  assert.deepEqual([there.contentHash, there.revisions.map((r) => [r.id, r.approval.state])], [one.contentHash, [['R1', 'approved']]]);
  report.source = there.source;
  const put = await fetch(`${page.url}api/projects/${project}/name`, {
    ...{ method: 'PUT', headers: { 'Content-Type': 'application/json', Origin: page.url.slice(0, -1) } },
    body: JSON.stringify({ version: there.version, name: 'Khách đổi tên tấm' }),
  });
  assert.ok(put.ok, `renaming: ${put.status} ${await put.text()}`);
  const now = await second.call('cad_open', { project });
  assert.deepEqual([now.name, now.contentHash], ['Khách đổi tên tấm', one.contentHash]);

  step('4. Only the thickness changes: compared before it is applied, and nothing is written yet');
  const thicker = await second.call('cad_propose', { project, version: now.version, set: { 'plate.thickness': drawing.then.thickness }, unlock: ['thickness'], label: 'Đổi chiều dày' });
  const against = await second.call('cad_compare', { project, from: 'R1', proposal: thicker.proposal });
  assert.deepEqual(against.changes.changedFigures.map((f) => f.path), ['plate.thickness']);
  assert.deepEqual([against.changes.movedHoles, [...against.changes.unchangedHoles].sort()], [[], holes(drawing).map((h) => h.id).sort()]);
  assert.equal((await second.call('cad_open', { project })).version, now.version);

  step('5. The app is killed with the agent at work: the next call finds the folder again, with nothing lost');
  await page.kill();
  page = null;
  const alone = await second.call('cad_open', { project });
  assert.deepEqual([alone.version, alone.contentHash], [now.version, one.contentHash]);
  assert.equal((await second.call('cad_capabilities')).workbench.servedByThisProcess, true);
  const waits = await second.call('cad_evaluate', { project, proposal: thicker.proposal });
  assert.deepEqual([waits.contentHash, waits.outdated], [thicker.contentHash, false]);

  step('6. Two agents from one version: the later is refused and must look again');
  const third = await agent('third-agent');
  const mine = await second.call('cad_propose', { project, version: alone.version, set: { 'plate.thickness': drawing.then.thickness }, unlock: ['thickness'], label: 'Đổi chiều dày' });
  const theirs = await third.call('cad_propose', { project, version: alone.version, set: { 'plate.thickness': drawing.then.thickness + 1 }, unlock: ['thickness'] });
  const applied = await second.call('cad_apply', { project, proposal: mine.proposal, version: mine.baseVersion });
  const late = await third.refused('cad_apply', { project, proposal: theirs.proposal, version: theirs.baseVersion });
  assert.equal(late.code, 'conflict');
  assert.equal((await third.call('cad_open', { project })).contentHash, applied.contentHash);
  await leave(third);

  step('7. R2 is measured, saved and packed; R1 is what it was, to the byte');
  const r2 = await second.call('cad_evaluate', { project, measure: true });
  matches(r2.measured, drawing.then.thickness);
  matches(r2.measured.stepReadBack, drawing.then.thickness);
  const seenByTwo = await approved(second, project, applied, 'stale_approval', drawing.then.thickness);
  const two = await second.call('cad_save_revision', { project, version: seenByTwo.version, contentHash: applied.contentHash, name: 'Đổi chiều dày' });
  assert.equal(two.revision, 'R2');
  const last = await second.call('cad_export_verified', { project, revision: 'R2', contentHash: two.contentHash });
  report.revisions.R2 = { contentHash: two.contentHash, ...(await packed(last.artifact, 'R2')) };
  assert.notEqual(last.artifact.file, kept.artifact.file);
  assert.ok(before.equals(await readFile(kept.artifact.file)));
  const both = await second.call('cad_open', { project });
  assert.deepEqual(both.revisions.map((r) => [r.id, r.passes, r.approval.state, r.contentHash]), [['R1', true, 'approved', one.contentHash], ['R2', true, 'approved', two.contentHash]]);

  step(`8. B's middle at ${drawing.clash.centerX}, ${drawing.clash.centerY}: ${drawing.clash.holes.join(' and ')} run into each other, and there is no export`);
  const { centerX, centerY } = drawing.clash;
  const into = await second.call('cad_propose', { project, version: both.version, set: { 'b.centerX': centerX, 'b.centerY': centerY }, unlock: ['b_pattern'], label: 'Dời cụm B' });
  const bad = into.evaluation.findings.filter((f) => f.severity === 'geometry');
  assert.deepEqual([into.status, bad.map((f) => [...f.holes].sort())], ['noShape', [[...drawing.clash.holes].sort()]]);
  const moved = await second.call('cad_apply', { project, proposal: into.proposal, version: into.baseVersion });
  const no = await second.refused('cad_export_verified', { project, revision: 'draft', contentHash: moved.contentHash });
  assert.ok(['blocked', 'noShape'].includes(no.code), no.code);
  const back = await second.call('cad_undo', { project, version: moved.version });
  assert.equal(back.contentHash, two.contentHash);
  const same = await second.call('cad_export_verified', { project, revision: 'R2', contentHash: two.contentHash });
  assert.deepEqual(same.artifact, last.artifact);

  for (const [i, view] of ['top', 'iso'].entries()) await writeFile(join(out, `R1-${view}.png`), seen.images[i]);
  const thick = await second.call('cad_preview', { project, revision: 'R2', views: ['iso'] });
  await writeFile(join(out, 'R2-iso.png'), thick.images[0]);
  await leave(second);
  await writeFile(join(out, 'transcript.jsonl'), transcript(said, root));
  await writeFile(join(out, 'report.json'), `${JSON.stringify({ status: 'passed', project, ...report }, null, 2)}\n`);
  console.log(`\nEverything held. Both packages, the pictures and what was said are in ${out}`);
} finally {
  await who.close();
  await page?.kill();
  for (const c of open) await c.end().catch(() => {});
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}
