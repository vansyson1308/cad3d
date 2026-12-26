// Can a second thing be driven by the shaft that already draws a way? A probe and no gate: what is
// told here is what the tools really take, and where they stop. Everything is asked for through MCP,
// and the approval is pressed on the page by a program that stands in for a person.
//
//   node cad3d-mcp/scenario/aux-output.mjs [FOLDER]
//
// The two strokes of the shared exercise are put together first. Then one proposal adds, under the base,
// an eccentric disc on the same shaft, a roller and a slide in a guide of its own. Where the slide is to
// be is worked out here: an eccentric of throw e and radius R under a roller of radius r stands at
// s = e cos(a) + sqrt((R + r)^2 - e^2 sin(a)^2) from the shaft.

import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Client } from './client.mjs';
import { person } from './person.mjs';

const out = process.argv[2] ?? 'aux-out';
await mkdir(out, { recursive: true });
const data = await mkdtemp(join(tmpdir(), 'cad3d-aux-'));
const target = JSON.parse(await readFile(new URL('../../parametric/tests/fixtures/round10/two-strokes.target.json', import.meta.url), 'utf8'));
const [THROW, DISC, ROLLER] = [5, 15, 4];
const due = (deg) => {
  const a = (deg * Math.PI) / 180;
  return THROW * Math.cos(a) + Math.sqrt((DISC + ROLLER) ** 2 - (THROW * Math.sin(a)) ** 2);
};
const seen = { able: [], stops: [] };

let agent = await Client.start(data, 'thăm dò');
const someone = await person();
const sweep = async (args) => {
  for (let v = await agent.call('cad_motion_scan', args); ; v = await agent.call('cad_motion_scan', { project: args.project, scan: v.scan.id })) {
    if (!['waiting', 'running'].includes(v.scan.state)) return v;
  }
};
try {
  const { project } = await agent.call('cad_path_synthesize', { name: 'Thêm đầu ra phụ', target });
  const { model, version } = await agent.call('cad_evaluate', { project, measure: true });
  const at = model.occurrences.shaft.place[0].translate;
  const [x, y] = at;
  const LOW = -20;

  const made = structuredClone(model);
  const { parts, occurrences: placed, motion } = made;
  parts.shaft.features.bar.from = -35;
  const box = (a, b, c, d) => ({ loops: { edge: { polygon: [[a, b], [c, b], [c, d], [a, d]] } } });
  const round = (cx, diameter) => ({ circle: { center: [cx, 0], diameter } });
  parts.aux_cam = { title: 'Đĩa lệch tâm phụ', body: 'disc', profiles: { disc: { loops: { wall: round(THROW, 2 * DISC), bore: round(0, 10) } } }, features: { disc: { op: 'extrude', profile: 'disc', to: 6 } } };
  const s0 = due(0);
  parts.aux_slide = {
    title: 'Con trượt phụ',
    body: 'made',
    profiles: { bar: box(s0 - 5, -5, 75, 5), pin: { loops: { edge: round(s0, 4) } } },
    features: { bar: { op: 'extrude', profile: 'bar', from: 7.5, to: 15.5 }, pin: { op: 'extrude', profile: 'pin', from: 0.5, to: 8.5 }, made: { op: 'union', of: ['bar', 'pin'] } },
  };
  const { frame } = parts;
  Object.assign(frame.profiles, { aux_block: box(x + 40, -12, x + 53, 12), way_aux: box(x + 39, -5.1, x + 54, 5.1) });
  Object.assign(frame.features, { aux_block: { op: 'extrude', profile: 'aux_block', from: -15, to: 1 }, way_aux: { op: 'extrude', profile: 'way_aux', from: LOW + 7.4, to: LOW + 15.6 } });
  frame.features.all.of.push('aux_block');
  frame.features.made.tools.push('way_aux');
  const stands = (part, dx, title) => ({ part, title, place: [{ translate: [x + dx, y, LOW] }] });
  Object.assign(placed, { aux_cam: stands('aux_cam', 0, 'Đĩa lệch tâm phụ'), aux_roller: stands('roller', s0, 'Con lăn phụ'), aux_slide: stands('aux_slide', 0, 'Con trượt phụ') });
  const along = { axis: [1, 0, 0], x: [0, 1, 0] };
  Object.assign(motion.joints, {
    key_aux: { type: 'fixed', title: 'Đĩa phụ gắn cứng trên trục', base: { on: 'shaft' }, moving: { on: 'aux_cam' } },
    axle_aux: { type: 'fixed', title: 'Con lăn phụ gắn cứng trên chốt', base: { on: 'aux_slide' }, moving: { on: 'aux_roller' } },
    guide_aux: { type: 'prismatic', title: 'Con trượt phụ chạy trong khối dẫn', base: { on: 'khung', origin: [x, y, LOW], ...along }, moving: { on: 'aux_slide', ...along } },
    push_aux: { type: 'cam_roller', title: 'Đĩa phụ đẩy con lăn; có gì đó luôn ép chúng vào nhau', kept: 'ideal_return', cam: { on: 'aux_cam', origin: [0, 0, 3] }, roller: { on: 'aux_roller', origin: [0, 0, 3] }, radius: { param: 'roller_r' }, maxPressureAngle: { param: 'pressure_max' } },
  });
  const hold = (between, on, radius, title) => ({ between, depth: 0.001, region: { on, radius, from: -0.5, to: 6.5 }, title });
  Object.assign(motion.contacts, { key_aux: hold(['aux_cam', 'shaft'], 'aux_cam', 5.5, 'Lỗ đĩa phụ ôm trục'), axle_aux: hold(['aux_roller', 'aux_slide'], 'aux_roller', 2.5, 'Lỗ con lăn phụ ôm chốt') });
  motion.probes.phu = { title: 'Đầu ra phụ', on: 'aux_slide', in: 'khung', point: [s0, 0, 0] };

  const p = await agent.call('cad_propose', { project, version, model: made, note: 'Thêm đĩa lệch tâm, con lăn và con trượt trên cùng trục' });
  assert.deepEqual(p.evaluation?.blocking ?? 0, 0, JSON.stringify(p.evaluation));
  await agent.call('cad_apply', { project, proposal: p.proposal, version });
  seen.able.push('one proposal adds the disc, the roller, the slide, its guide in the frame and the longer shaft');

  const some = [0, 30, 77.7, 90, 143.21, 180, 270, 333.3, 360, 725];
  const worst = async () => {
    const { mechanism, poses } = await agent.call('cad_motion_solve', { project, angles: some });
    assert.deepEqual([mechanism.freedom.withoutDriver, mechanism.freedom.withDriver, mechanism.freedom.redundant], [1, 0, 0]);
    return Math.max(...poses.map((q, k) => Math.abs(q.probes.find((o) => o.id === 'phu').at[0] - x - due(some[k]))));
  };
  const off = await worst();
  assert.ok(off < 1e-6, `${off} mm off what an eccentric does`);
  seen.able.push(`one freedom without the driver and none with it; the slide is where an eccentric puts it at ${some.length} angles, to ${off.toExponential(1)} mm`);
  const first = await sweep({ project });
  assert.equal(first.conclusion.status, 'PASS', JSON.stringify(first.conclusion));
  const way = await agent.call('cad_path_check', { project, brief: true });
  assert.equal(way.status ?? way.summary.status, 'PASS');
  seen.able.push('the whole turn is swept with all solids, and the way of the tool still holds');

  const { approval, contentHash } = await agent.call('cad_open', { project });
  await someone.approveModel(approval.page, { hash: contentHash, picture: join(out, 'duyet.png') });
  const now = await agent.call('cad_open', { project });
  await agent.call('cad_save_revision', { project, version: now.version, contentHash, name: 'Có đầu ra phụ' });
  const handed = await agent.call('cad_motion_export', { project, revision: 'R1', contentHash });
  agent.child.kill('SIGKILL');
  await agent.gone;
  agent = await Client.start(data, 'thăm dò');
  const back = await agent.call('cad_open', { project });
  assert.deepEqual([back.contentHash, back.revisions.length, back.approval.state], [contentHash, 1, 'approved']);
  assert.ok((await worst()) < 1e-6);
  const again = await sweep({ project });
  assert.equal(again.conclusion.status, 'PASS');
  seen.able.push(`it is approved, saved, handed over as ${handed.artifact.fileName ?? 'a package'}, and the same after a cold start: opened, solved and swept again`);

  // Where it stops. A way is asked of one point, and nothing judges the other.
  const two = structuredClone(made);
  two.target = [made.target, { ...made.target, tool: 'phu' }];
  const no = await agent.refused('cad_propose', { project, version: back.version, model: two });
  seen.stops.push(`a model takes one target: a list of them is refused (${no.code}). So no verdict names the second output, and PASS is of the first alone`);
  const other = await agent.call('cad_propose', { project, version: back.version, set: { 'target.tool': 'phu' } });
  const judged = await agent.call('cad_path_check', { project, proposal: other.proposal, brief: true });
  seen.stops.push(`the same target may be asked of the second output instead, and is then held to it: ${judged.layers.nominal} in the nominal layer, as a slide goes no way of two strokes. The first output is no longer judged then`);
  const anew = await agent.call('cad_path_synthesize', { project, version: back.version, target });
  const kept = await agent.call('cad_evaluate', { project, proposal: anew.proposal, measure: true }).catch((e) => ({ error: e.message }));
  seen.stops.push(`cad_path_synthesize on this project proposes a mechanism ${kept.model?.parts?.aux_cam ? 'with' : 'without'} the second output: it writes the whole model anew`);
  seen.stops.push('the disc, its roller, slide and guide are drawn and declared by hand: no tool works out a cam for a second output');
} finally {
  agent.child.kill('SIGKILL');
  await someone.close?.();
  await rm(data, { recursive: true, force: true });
  await writeFile(join(out, 'report.json'), `${JSON.stringify(seen, null, 1)}\n`);
  console.log(JSON.stringify(seen, null, 1));
}
