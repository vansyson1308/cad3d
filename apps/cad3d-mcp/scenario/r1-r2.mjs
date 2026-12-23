// The acceptance scenario through MCP, with nothing but the built programs:
//
//   node apps/cad3d-mcp/scenario/r1-r2.mjs [FOLDER]
//
// R1 is made, B's pitch goes from 60 to 66 and breaks four distances, turning B is refused while it
// is held, tried once the user allows it, looked at, applied, saved as R2, packed and read back;
// and a change made in the browser between proposing and applying is not written over. Every figure
// expected is worked out here from the plate's own dimensions. What was said, the pictures and the
// package go into FOLDER, `scenario-out` without one.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Client, studio } from './client.mjs';

const out = process.argv[2] ?? 'scenario-out';
await mkdir(out, { recursive: true });
const dir = await mkdtemp(join(tmpdir(), 'cad3d-scenario-'));
const exportsDir = join(dir, 'exports');
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const near = (a, b, within = 1e-6) => assert.ok(Math.abs(a - b) <= within, `${a} against ${b}`);
const step = (text) => console.log(text);

/** The PNG file's own keyword `key` (PNG 11.3.4.3). */
function tag(png, key) {
  for (let at = 8; at < png.length; ) {
    const size = png.readUInt32BE(at);
    const data = png.subarray(at + 8, at + 8 + size);
    if (png.toString('latin1', at + 4, at + 8) === 'tEXt') {
      const [k, v] = data.toString('latin1').split('\0');
      if (k === key) return v;
    }
    at += 12 + size;
  }
  return null;
}

/** The centres of a pattern: half a pitch each way, x and y changed over by a quarter turn. */
function centres(p) {
  const [x, y] = p.rotation === 90 ? [p.pitchY / 2, p.pitchX / 2] : [p.pitchX / 2, p.pitchY / 2];
  return [-1, 1].flatMap((i) => [-1, 1].map((j) => [p.centerX + i * x, p.centerY + j * y]));
}

/** The least material between any two holes and to an edge, from the figures alone. */
function least({ plate, a, b }) {
  const holes = [a, b].flatMap((p) => centres(p).map(([x, y]) => ({ x, y, r: p.diameter / 2 })));
  const gaps = holes.flatMap((p, i) => holes.slice(i + 1).map((q) => Math.hypot(p.x - q.x, p.y - q.y) - p.r - q.r));
  const edges = holes.map((h) => Math.min(plate.width / 2 - Math.abs(h.x), plate.height / 2 - Math.abs(h.y)) - h.r);
  return { holes, gaps, gap: Math.min(...gaps), edge: Math.min(...edges) };
}

/** Holds measured holes to the figures: each axis and diameter where it should be. */
function matches(measured, spec) {
  const { holes } = least(spec);
  assert.equal(measured.length, holes.length);
  for (const h of holes) {
    const m = measured.find((m) => Math.hypot(m.x - h.x, m.y - h.y) < 1e-6);
    assert.ok(m, `no hole at ${h.x}, ${h.y}`);
    near(m.d, 2 * h.r);
  }
}

const all = [];
let client = await Client.start(dir, 'scenario', ['--exports-dir', exportsDir]);
const other = await Client.start(dir, 'another-agent', ['--exports-dir', exportsDir]);
try {
  step('1. initialize, tools/list, cad_capabilities');
  const { tools } = await client.ask('tools/list');
  for (const t of [
    'cad_capabilities',
    'cad_list_projects',
    'cad_open',
    'cad_create_plate',
    'cad_evaluate',
    'cad_propose',
    'cad_preview',
    'cad_apply',
    'cad_save_revision',
    'cad_export_verified',
  ])
    assert.ok(
      tools.some((x) => x.name === t),
      `${t} is missing`,
    );
  const can = await client.call('cad_capabilities');
  assert.ok(can.workbench.open);

  step('2. R1: 120 × 80 × 8, A 80 × 50 ⌀8, B 60 × 40 ⌀6, same centre, both rules 3 mm');
  const begin = {
    name: 'Tấm chuyển gá qua MCP',
    set: {
      'plate.width': 120,
      'plate.height': 80,
      'plate.thickness': 8,
      'a.pitchX': 80,
      'a.pitchY': 50,
      'a.diameter': 8,
      'b.pitchX': 60,
      'b.pitchY': 40,
      'b.diameter': 6,
      'rules.minHoleGap': 3,
      'rules.minEdgeGap': 3,
      'rules.source': 'Số minh họa, chưa có quy tắc của xưởng',
      'rules.sample': true,
    },
  };
  const made = await client.call('cad_create_plate', begin);
  const project = made.project;
  assert.equal(made.status, 'meetsRules');
  assert.equal((await client.call('cad_create_plate', begin)).project, project, 'a retry made another');
  const r1 = await client.call('cad_save_revision', {
    project,
    version: made.version,
    name: 'Bản đầu',
    contentHash: made.contentHash,
  });
  assert.equal(r1.revision, 'R1');
  const before = await client.call('cad_preview', { project, revision: 'R1' });

  step('3. B pitch X 60 → 66: four distances of 1.60233 mm, and no export');
  const wide = await client.call('cad_propose', {
    project,
    version: r1.version,
    set: { 'b.pitchX': 66 },
    unlock: ['b_pattern'],
    label: 'Khách đổi bước X của B thành 66',
  });
  assert.equal(wide.status, 'breaksRules');
  const failing = wide.evaluation.findings.filter((f) => f.severity === 'rule');
  const want = least(least66()).gap;
  near(want, 1.60233, 5e-6);
  assert.equal(failing.length, 4);
  for (const f of failing) near(f.value, want, 1e-12);
  const wideSeen = await client.call('cad_preview', { project, proposal: wide.proposal });
  const draft = await client.call('cad_apply', { project, proposal: wide.proposal, version: wide.baseVersion });
  const no = await client.refused('cad_export_verified', {
    project,
    revision: 'draft',
    contentHash: draft.contentHash,
  });
  assert.deepEqual([no.code, no.findings.length], ['blocked', 4]);

  step('4. Turning B is refused while it is held');
  const turn = { project, version: draft.version, set: { 'b.rotation': 90 }, label: 'Xoay B 90°' };
  const held = await client.refused('cad_propose', turn);
  assert.equal(held.code, 'locked');
  assert.deepEqual(held.locked, ['b_rotation']);

  step('5. The user allows it: proposed and looked at, and the project is as it was');
  const turned = await client.call('cad_propose', { ...turn, unlock: ['b_rotation'] });
  assert.equal(turned.status, 'meetsRules');
  assert.equal(turned.holes.length, 4);
  assert.equal(turned.unchangedHoles.length, 4);
  const seen = await client.call('cad_preview', { project, proposal: turned.proposal });
  assert.equal(seen.contentHash, turned.contentHash);
  for (const [i, p] of seen.pictures.entries()) {
    assert.equal(sha256(seen.images[i]), p.sha256);
    assert.equal(tag(seen.images[i], 'contentHash'), turned.contentHash);
  }
  const still = await client.call('cad_open', { project });
  assert.deepEqual([still.version, still.contentHash], [draft.version, draft.contentHash]);

  step('6. Applied, and R2 saved: 4 mm to the nearest edge');
  const now = await client.call('cad_apply', { project, proposal: turned.proposal, version: turned.baseVersion });
  const twice = await client.call('cad_apply', { project, proposal: turned.proposal, version: turned.baseVersion });
  assert.deepEqual([twice.version, twice.applied.already], [now.version, true]);
  const good = await client.call('cad_save_revision', {
    project,
    version: now.version,
    name: 'Xoay B 90°, bước X 66',
    contentHash: now.contentHash,
  });
  assert.equal(good.revision, 'R2');
  const spec = now.draft.spec;
  assert.equal(least(spec).edge, 4);
  assert.equal(now.evaluation.tightestToEdge.value, 4);
  near(now.evaluation.tightestBetweenHoles.value, least(spec).gap, 1e-9);

  step('7. Packed, checked by the other program, and the STEP read back');
  const args = { project, revision: good.revision, contentHash: now.contentHash };
  const packed = await client.call('cad_export_verified', args);
  const zip = await readFile(packed.artifact.file);
  assert.equal(sha256(zip), packed.artifact.sha256);
  assert.deepEqual((await client.call('cad_export_verified', args)).artifact, packed.artifact);
  const checked = execFileSync(studio, ['verify', packed.artifact.file], { encoding: 'utf8' });
  const measured = await client.call('cad_evaluate', { project, revision: good.revision, measure: true });
  matches(measured.measured.holes, spec);
  matches(measured.measured.stepReadBack.holes, spec);
  const { width, height, thickness } = spec.plate;
  const volume = thickness * (width * height - least(spec).holes.reduce((v, h) => v + Math.PI * h.r * h.r, 0));
  near(measured.measured.stepReadBack.volumeMm3, volume, 1e-9 * volume);

  step('8. A change in the browser between proposing and applying is kept');
  const q = await client.call('cad_propose', {
    project,
    version: packed.version,
    set: { 'plate.width': 130 },
    unlock: ['plate_size'],
  });
  const at = `${can.workbench.url}api/projects/${project}`;
  const page = await (await fetch(at)).json();
  page.project.draft.note = 'Đang hỏi khách về cổng nối của B';
  const put = await fetch(`${at}/draft`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ version: page.version, draft: page.project.draft, history: page.history }),
  });
  assert.equal(put.status, 200);
  const conflict = await client.refused('cad_apply', { project, proposal: q.proposal, version: q.baseVersion });
  assert.deepEqual([conflict.code, conflict.last.by], ['conflict', 'browser']);
  const kept = await other.call('cad_open', { project });
  assert.equal(kept.draft.note, page.project.draft.note);
  assert.equal(kept.draft.spec.plate.width, 120);

  step('9. Closed and started again, it is all still there');
  all.push(...client.said);
  await client.end();
  client = await Client.start(dir, 'scenario', ['--exports-dir', exportsDir]);
  const again = await client.call('cad_open', { project });
  assert.deepEqual(
    again.revisions.map((r) => [r.id, r.passes]),
    [
      ['R1', true],
      ['R2', true],
    ],
  );
  all.push(...client.said);

  await writeFile(join(out, 'r1-top.png'), before.images[0]);
  await writeFile(join(out, 'b66-top.png'), wideSeen.images[0]);
  await writeFile(join(out, 'turned-top.png'), seen.images[0]);
  await writeFile(join(out, 'turned-iso.png'), seen.images[1]);
  await writeFile(join(out, 'package.zip'), zip);
  await writeFile(join(out, 'verify.txt'), checked.replaceAll(dir, '<data>'));
  await writeFile(join(out, 'transcript.jsonl'), transcript(all));
  console.log(`\nEverything held. What was said, the pictures and the package are in ${out}`);
} finally {
  await client.end().catch(() => {});
  await other.end().catch(() => {});
  await rm(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}

function least66() {
  const p = { centerX: 0, centerY: 0, rotation: 0 };
  return {
    plate: { width: 120, height: 80 },
    a: { ...p, pitchX: 80, pitchY: 50, diameter: 8 },
    b: { ...p, pitchX: 66, pitchY: 40, diameter: 6 },
  };
}

/** What was said, one message a line: no folder of this machine, and pictures by their checksum. */
function transcript(said) {
  const plain = (v) => {
    if (typeof v === 'string') {
      // The answer of a tool is JSON in a text: its paths are escaped once more on Windows.
      const inner = JSON.stringify(dir).slice(1, -1);
      let t = v.replaceAll(inner, '<data>').replaceAll(dir, '<data>');
      t = t.replace(/\\"startCommand\\":\\"(?:[^\\]|\\\\.)*?\\"(?=[,}])/g, '');
      return t;
    }
    if (Array.isArray(v)) return v.map(plain);
    if (v && typeof v === 'object') {
      if (v.type === 'image')
        return { ...v, data: `<PNG, SHA-256 ${sha256(Buffer.from(v.data, 'base64'))}, in the pictures beside>` };
      const kept = Object.entries(v).filter(([k]) => k !== 'startCommand');
      return Object.fromEntries(kept.map(([k, x]) => [k, plain(x)]));
    }
    return v;
  };
  return said
    .map((m) => {
      const r = m.result;
      // Said twice, once as text and once as JSON: once is enough to read.
      if (r?.structuredContent) r.content = ['the same as text'];
      return `${JSON.stringify(plain(m))}\n`;
    })
    .join('');
}
