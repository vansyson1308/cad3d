// A project with a second output that was put in by hand, in the hands of the program of round 10.1 and
// of this one, in turn:
//
//   node apps/cad3d-mcp/scenario/old-aux.mjs OLD_MCP NEW_MCP OUT_DIR
//
// OLD_MCP is a `cad3d-mcp` of round 10.1. It makes the mechanism, takes the second output, has it
// approved, keeps R1 and hands it over. The folder is then copied, as whoever changes the program is
// told to. The new one opens it without writing a byte: draft, R1 and both yeses are what they were, R1
// is handed over as the same file, and only now the second output is told as judged by nobody. A new
// synthesis is refused there and leaves every byte. The new one then keeps R2, one place of whose target
// has its size from the user and its place from the agent. Going back is tried twice: with the folder as
// it is now, which the old one reads whole and takes for nobody's word but the agent's, and with the
// copy, which is what it was to the byte. Last, the new one has the folder again.
//
// The yes is pressed on the real page by a program that stands in for a person, on folders of its own.
// The report is printed and written to OUT_DIR/report.json. Anything else than that ends it with
// another code than 0.

import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';

import { withAux } from './second-output.mjs';
import { Client } from './client.mjs';
import { person } from './person.mjs';
import { sha256 } from './record.mjs';

const [oldMcp, newMcp, out] = process.argv.slice(2);
if (!out || !existsSync(oldMcp) || !existsSync(newMcp)) {
  console.error('say where both programs are: old-aux.mjs OLD_MCP NEW_MCP OUT_DIR');
  process.exit(2);
}
mkdirSync(out, { recursive: true });
const root = mkdtempSync(join(tmpdir(), 'lên bản '));
const TARGET = JSON.parse(readFileSync(new URL('../../parametric/tests/fixtures/round10/two-strokes.target.json', import.meta.url), 'utf8'));
const BESIDE = ['aux_cam', 'aux_roller', 'aux_slide'];
const program = { old: resolve(oldMcp), new: resolve(newMcp) };
const running = new Set();
const run = promisify(execFile);
const who = await person();

/** Runs `work` with one program that has the folder to itself. */
async function alone(which, dir, work) {
  const c = await Client.open(program[which], ['--data-dir', dir], which);
  running.add(c);
  try {
    return await work(c);
  } finally {
    await c.end();
    running.delete(c);
  }
}
const home = join(root, 'kho');
/** All that the user has in a folder, each file by the code of its bytes: not the marks of a running
 * program, which every one of them leaves anew. */
const held = (dir) =>
  Object.fromEntries(
    readdirSync(dir, { recursive: true })
      .map(String)
      .filter((f) => statSync(join(dir, f)).isFile() && !/^app\./.test(f))
      .sort()
      .map((f) => [f, sha256(readFileSync(join(dir, f)))]),
  );
const open = (c, project) => c.call('cad_open', { project });
async function scanned(c, project) {
  let v = await c.call('cad_motion_scan', { project, waitSeconds: 25 });
  while (v.scan.state !== 'done') v = await c.call('cad_motion_scan', { project, scan: v.scan.id, waitSeconds: 25 });
  assert.equal(v.conclusion.status, 'PASS');
}
async function handedOver(c, project, revision, contentHash) {
  const r = await c.call('cad_motion_export', { project, revision, contentHash, range: { from: 0, to: 360, step: 5 }, steps: [45] });
  return { ...r, bytes: readFileSync(r.artifact.file) };
}
/** What `which` says of a package, from outside. It ends with another code than 0 where it is not a pass. */
async function read(which, file) {
  const studio = join(program[which], '..', `plate-studio${process.platform === 'win32' ? '.exe' : ''}`);
  const v = JSON.parse((await run(studio, ['verify', file, '--json'], { maxBuffer: 1 << 26 }).catch((e) => e)).stdout);
  return { exitCode: v.exitCode, verdict: v.verdict, codes: (v.problems ?? []).map((p) => p.code), holds: v.holds };
}

const report = { status: 'failed', approvedBy: 'a program that stands in for a person, as a rehearsal' };
try {
  // One path for all of it: a yes counts in the folder it was given in.
  const [id, was, first] = await alone('old', home, async (c) => {
    report.old = c.about.serverInfo;
    const { project, version } = await c.call('cad_path_synthesize', { name: 'Hai đầu ra', target: TARGET, sources: { target: { by: 'user', evidence: 'bảng của đề' } } });
    const { model } = await c.call('cad_evaluate', { project, measure: true });
    const p = await c.call('cad_propose', { project, version, model: withAux(model) });
    await c.call('cad_apply', { project, version: p.baseVersion, proposal: p.proposal });
    await scanned(c, project);
    const now = await open(c, project);
    await who.approveModel(now.approval.page, { hash: now.contentHash });
    await c.call('cad_save_revision', { project, version: (await open(c, project)).version, name: 'Của bản cũ', contentHash: now.contentHash });
    const first = await handedOver(c, project, 'R1', now.contentHash);
    return [project, await open(c, project), first];
  });
  const before = held(home);
  const kept = join(root, 'sao lưu');
  cpSync(home, kept, { recursive: true });
  assert.deepEqual(held(kept), before);

  const now = await alone('new', home, async (c) => {
    report.new = c.about.serverInfo;
    const at = await open(c, id);
    assert.deepEqual([at.version, at.contentHash, at.approval.state], [was.version, was.contentHash, 'approved']);
    assert.deepEqual([at.revisions.length, at.revisions[0].contentHash, at.revisions[0].approval.state], [1, was.contentHash, 'approved']);
    assert.deepEqual(at.scope.notJudged.map((n) => n.part).sort(), BESIDE, 'what nobody judged is not told of an old project');
    assert.deepEqual(held(home), before, 'something was written by reading');
    const same = await handedOver(c, id, 'R1', was.contentHash);
    assert.ok(same.bytes.equals(first.bytes), 'R1 is another file now');
    const its = await read('new', first.artifact.file);
    assert.deepEqual([its.exitCode, its.verdict, its.codes], [0, 'PASS', []]);
    assert.deepEqual(its.holds.motion.scope.notJudged.map((n) => n.part).sort(), BESIDE);
    report.r1 = { sha256: sha256(first.bytes), theSameFile: true, otherWords: its.holds.motion.otherWords ?? null };

    const no = await c.refused('cad_path_synthesize', { project: id, version: at.version, target: TARGET });
    assert.equal(no.code, 'would_lose_work');
    assert.deepEqual(held(home), before, 'a refusal left something');

    // R2: a longer slide, and a stroke whose length is the user's and whose place on the work is the agent's.
    const place = 'target.segments.net_AB.xy';
    const parts = { size: { by: 'user', evidence: 'nét dài như đề' }, origin: { by: 'agent', evidence: 'đặt giữa mặt làm việc' } };
    const { polygon } = at.draft.model.parts.aux_slide.profiles.bar.loops.edge;
    const longer = { 'parts.aux_slide.profiles.bar.loops.edge.polygon': polygon.map(([x, y]) => [x === 75 ? 80 : x, y]) };
    const p = await c.call('cad_propose', { project: id, version: at.version, set: longer, sources: { [place]: { by: 'mixed', parts } } });
    await c.call('cad_apply', { project: id, version: p.baseVersion, proposal: p.proposal });
    await scanned(c, id);
    const draft = await open(c, id);
    await who.approveModel(draft.approval.page, { hash: draft.contentHash, beside: BESIDE });
    await c.call('cad_save_revision', { project: id, version: (await open(c, id)).version, name: 'Của bản mới', contentHash: draft.contentHash });
    const r2 = await handedOver(c, id, 'R2', draft.contentHash);
    return { ...(await open(c, id)), r2 };
  });
  const after = held(home);
  // What there was is there still, its package, its picture and its backups: but for the project itself,
  // which went on, and the list of what was put forward and not yet taken.
  const goesOn = [join('models', `${id}.json`), join('proposals', 'models.json')];
  for (const [f, sum] of Object.entries(before)) if (!goesOn.includes(f)) assert.equal(after[f], sum, `${f} was written over`);

  // Back, with the folder as it is. The old one reads all of it, and what the user gave a part of is not
  // the user's to it.
  await alone('old', home, async (c) => {
    const at = await open(c, id);
    assert.deepEqual([at.version, at.contentHash, at.approval.state], [now.version, now.contentHash, 'approved']);
    assert.deepEqual(at.revisions.map((r) => [r.id, r.contentHash, r.approval.state]), now.revisions.map((r) => [r.id, r.contentHash, r.approval.state]));
    const by = at.targetSources.find((r) => r.places.includes('segments.net_AB.xy'));
    assert.equal(by.by, 'agent');
    const same = await handedOver(c, id, 'R1', was.contentHash);
    assert.ok(same.bytes.equals(first.bytes), 'R1 is another file to the old one');
    report.back = { reads: true, mixedPlaceIs: by.by, evidence: by.evidence, r2: await read('old', now.r2.artifact.file) };
    delete report.back.r2.holds;
  });
  assert.deepEqual(held(home)[join('models', `${id}.json`)], after[join('models', `${id}.json`)], 'the old one wrote over the project by reading');

  // Back, with the copy, in the same place, and the folder of today put aside.
  const aside = join(root, 'để sang bên');
  renameSync(home, aside);
  cpSync(kept, home, { recursive: true });
  await alone('old', home, async (c) => {
    const at = await open(c, id);
    assert.deepEqual([at.version, at.contentHash, at.approval.state, at.revisions.length], [was.version, was.contentHash, 'approved', 1]);
    assert.ok((await handedOver(c, id, 'R1', was.contentHash)).bytes.equals(first.bytes));
  });
  assert.deepEqual(held(home), before);
  report.putBack = true;

  // And forward again.
  rmSync(home, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
  renameSync(aside, home);
  await alone('new', home, async (c) => {
    const at = await open(c, id);
    assert.deepEqual([at.version, at.contentHash, at.approval.state, at.revisions.length], [now.version, now.contentHash, 'approved', 2]);
    assert.ok((await handedOver(c, id, 'R2', now.contentHash)).bytes.equals(now.r2.bytes));
  });
  report.forward = true;
  report.status = 'passed';
} catch (e) {
  report.error = e.stack;
  process.exitCode = 1;
} finally {
  await who.close();
  for (const c of running) {
    c.child.kill('SIGKILL');
    await c.gone;
  }
  rmSync(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}
const text = JSON.stringify(report, null, 2);
writeFileSync(join(out, 'report.json'), `${text}\n`);
console.log(text);
