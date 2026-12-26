// A folder with an approved way of a tool in the hands of a program that knows who gave a target only
// as a whole, and of one that knows it of each place, in turn:
//
//   node apps/cad3d-mcp/scenario/old-places.mjs OLD_MCP NEW_MCP OUT_DIR
//
// OLD_MCP is a `cad3d-mcp` of round 10, NEW_MCP one of round 10.1. The old one makes a mechanism for
// the two strokes, whose whole target it is told the user gave, has a person approve it, keeps R1 and
// hands over its motion. The new one opens that without writing a byte: the yes to the draft and the
// one to R1 count, R1 is handed over as the same file to the byte, and the target is told as a whole
// and none of its segments as the user's. The first word on one segment takes the project to a form
// that the old one cannot read: the file before it lies in the folder `backup`. The old one is then
// asked for all it can do and may not write over the file, nor drop that word. Last, the kept file
// goes back to its place and the old one has its project again, with R1 and the same package.
//
// A second project asks for a least height of travel that is the very height it travels at, which
// neither program proves. The old one told people to lower that level in the report they said yes to;
// the new one says otherwise, and yet that yes counts, its package holds and is made again to the byte.
//
// The report is printed and written to OUT_DIR/report.json. Anything else than that ends it with
// another code than 0.

import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';

import { Client } from './client.mjs';
import { person } from './person.mjs';
import { sha256 } from './record.mjs';

const [oldMcp, newMcp, out] = process.argv.slice(2);
if (!out || !existsSync(oldMcp) || !existsSync(newMcp)) {
  console.error('say where both programs are: old-places.mjs OLD_MCP NEW_MCP OUT_DIR');
  process.exit(2);
}
mkdirSync(out, { recursive: true });
const root = mkdtempSync(join(tmpdir(), 'nguồn cả đường '));
const TARGET = JSON.parse(readFileSync(new URL('../../parametric/tests/fixtures/round10/two-strokes.target.json', import.meta.url), 'utf8'));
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
const file = (dir, id) => join(dir, 'models', `${id}.json`);
const code = (dir, id) => sha256(readFileSync(file(dir, id)));
const copy = (from, name) => {
  const dir = join(root, name);
  cpSync(from, dir, { recursive: true });
  return dir;
};
const says = async (c, tool, args) => {
  try {
    await c.call(tool, args);
    return 'answered';
  } catch (e) {
    if (!e.recovery) throw e;
    return e.code;
  }
};
const range = { from: 0, to: 360, step: 5 };
/** The motion of R1, as the file it is. */
async function handedOver(c, project, contentHash) {
  const r = await c.call('cad_motion_export', { project, revision: 'R1', contentHash, range, steps: [45] });
  return { ...r, bytes: readFileSync(r.artifact.file) };
}
/** The scan of the whole turn, waited for: a yes to a way is given with it. */
async function scanned(c, project, status = 'PASS') {
  let v = await c.call('cad_motion_scan', { project, waitSeconds: 25 });
  while (v.scan.state !== 'done') v = await c.call('cad_motion_scan', { project, scan: v.scan.id, waitSeconds: 25 });
  assert.equal(v.conclusion.status, status);
}
/** What it says of the way against its target. */
const nominal = async (c, project) => (await c.call('cad_path_check', { project })).proof.layers.nominal.why;
/** What becomes of a yes in a folder that is not the one it was given in: the same person gives it
 * again there. */
async function again(c, project, revision) {
  const now = await c.call('cad_open', { project });
  const r = revision ? now.revisions.find((r) => r.id === revision) : now;
  if (r.approval.state !== 'approved') await who.approveModel(r.approval.page, { hash: r.contentHash });
}

/** The places of the target that `by` is told to have given. */
const theirs = (v, by) => (v.targetSources ?? []).filter((r) => r.by === by).flatMap((r) => r.places);

const report = { status: 'failed' };
try {
  // One path for all of it: a yes counts in the folder it was given in.
  const home = join(root, 'kho');
  const [id, was, first, level] = await alone('old', home, async (c) => {
    report.old = c.about.serverInfo;
    // The one that travels at its very level.
    const at = { ...TARGET, levels: { ...TARGET.levels, clear: 2.5 } };
    const low = await c.call('cad_path_synthesize', { name: 'Đúng mức', target: at });
    await scanned(c, low.project, 'INCONCLUSIVE');
    assert.match(await nominal(c, low.project), /đặt thấp hơn/);
    await again(c, low.project);
    const its = await c.call('cad_open', { project: low.project });
    await c.call('cad_save_revision', { project: low.project, version: its.version, name: 'Mốc đầu', contentHash: its.contentHash });
    const level = { project: low.project, contentHash: its.contentHash, handed: await handedOver(c, low.project, its.contentHash) };

    const { project } = await c.call('cad_path_synthesize', { name: 'Hai nét', target: TARGET, sources: { target: { by: 'user', evidence: 'bảng của đề' } } });
    const { version, contentHash } = await c.call('cad_open', { project });
    await scanned(c, project);
    await again(c, project);
    const now = await c.call('cad_open', { project });
    await c.call('cad_save_revision', { project, version: now.version ?? version, name: 'Mốc đầu', contentHash });
    const first = await handedOver(c, project, contentHash);
    return [project, await c.call('cad_open', { project }), first, level];
  });
  const sum = code(home, id);
  // What the old one kept aside itself, when its first yes took the file to the form before this one.
  const lying = () => readdirSync(join(home, 'backup', 'models'));
  const earlier = lying();
  // It ends with another code than 0 where the package holds and its way is not proved.
  const held = async (file) => {
    const ended = run(join(program.new, '..', `plate-studio${process.platform === 'win32' ? '.exe' : ''}`), ['verify', file, '--json'], { maxBuffer: 1 << 26 });
    return JSON.parse((await ended.catch((e) => e)).stdout);
  };
  const kept = copy(home, 'bản chép trước khi lên bản');

  // The new one: nothing is written by reading, both yeses count, and R1 is the file it was.
  const now = await alone('new', home, async (c) => {
    report.new = c.about.serverInfo;
    const open = await c.call('cad_open', { project: id });
    assert.deepEqual([open.version, open.contentHash], [was.version, was.contentHash]);
    assert.equal(open.approval.state, 'approved', JSON.stringify(open.approval));
    assert.equal(open.revisions[0].approval.state, 'approved', 'the yes to R1 is gone');
    assert.equal(open.valueOrigins.target.source.by, 'user');
    assert.equal(open.targetSources, undefined, 'something was made up of the places');
    assert.equal(code(home, id), sum, 'the project was written over by being read');
    const second = await handedOver(c, id, was.contentHash);
    assert.ok(second.bytes.equals(first.bytes), 'R1 is another file now');
    report.sameFile = sha256(second.bytes);
    assert.deepEqual(lying(), earlier, 'something was kept aside before it had to be');
    // The program of today reads the package of before: it holds, and says of what it is.
    const read = await held(first.artifact.file);
    assert.deepEqual([read.exitCode, read.holds.sources.schema, read.holds.sources.target], [0, 'hsa.sources/v1', 'whole']);

    // And of the way that is not proved: the same finding in other words now.
    const its = await c.call('cad_open', { project: level.project });
    assert.deepEqual([its.approval.state, its.revisions[0].approval.state], ['approved', 'approved']);
    const why = await nominal(c, level.project);
    assert.match(why, /Giữ nguyên mức đó/);
    assert.doesNotMatch(why, /đặt thấp hơn/);
    const its1 = await handedOver(c, level.project, level.contentHash);
    assert.ok(its1.bytes.equals(level.handed.bytes), 'R1 in other words than a person said yes to');
    const same = await held(level.handed.artifact.file);
    assert.deepEqual([same.exitCode, same.holds?.motion.conclusion.status, same.holds?.motion.path.status], [3, 'INCONCLUSIVE', 'INCONCLUSIVE'], JSON.stringify(same).slice(0, 2000));
    report.otherWords = sha256(its1.bytes);

    const said = { 'target.segments.net_AB.to': { by: 'agent', evidence: 'tự chia góc' } };
    const q = await c.call('cad_propose', { project: id, version: (await c.call('cad_open', { project: id })).version, sources: said });
    assert.equal(q.contentHash, was.contentHash);
    await c.call('cad_apply', { project: id, proposal: q.proposal, version: q.baseVersion });
    const then = await c.call('cad_open', { project: id });
    assert.deepEqual([theirs(then, 'user'), theirs(then, 'agent')], [[], ['segments.net_AB.to']]);
    assert.deepEqual([then.approval.state, then.approval.reason], ['stale', 'sourcesChanged']);
    assert.equal(then.revisions[0].approval.state, 'approved');
    const third = await handedOver(c, id, was.contentHash);
    assert.ok(third.bytes.equals(first.bytes), 'R1 took the sources of the draft');
    return then;
  });
  const aside = lying().filter((f) => !earlier.includes(f));
  assert.equal(aside.length, 1);
  report.keptAside = aside[0].replace(id, 'ID');
  const before = readFileSync(join(home, 'backup', 'models', aside[0]));
  const inside = JSON.parse(before);
  assert.deepEqual([inside.id, inside.revisions.length], [id, 1]);

  // The old one cannot read that, says so, and leaves it.
  const taken = code(home, id);
  await alone('old', home, async (c) => {
    const { projects } = await c.call('cad_list_projects');
    report.listedByTheOldOne = projects.find((p) => p.project === id)?.problem;
    assert.ok(report.listedByTheOldOne, 'the old program took what it cannot read whole');
    const { version, contentHash } = now;
    report.asked = {};
    for (const [tool, args] of Object.entries({
      cad_open: { project: id },
      cad_propose: { project: id, version, set: { 'parameters.phase_x.value': 10 } },
      cad_undo: { project: id, version },
      cad_save_revision: { project: id, version, name: 'Của bản cũ', contentHash },
      cad_motion_export: { project: id, revision: 'R1', contentHash },
    })) {
      report.asked[tool] = await says(c, tool, args);
      assert.notEqual(report.asked[tool], 'answered', tool);
      assert.equal(code(home, id), taken, `${tool}: the old program wrote over the project`);
    }
  });

  // Tried on a copy first: the kept file in the place of the new one.
  const tried = copy(home, 'thử phục hồi');
  writeFileSync(file(tried, id), before);
  await alone('old', tried, async (c) => {
    const back = await c.call('cad_open', { project: id });
    assert.deepEqual([back.contentHash, back.revisions.map((r) => r.id)], [was.contentHash, ['R1']]);
  });
  // And then where it was: the yes to R1 counts there, and R1 is the file it was.
  writeFileSync(file(home, id), before);
  await alone('old', home, async (c) => {
    const back = await c.call('cad_open', { project: id });
    assert.equal(back.revisions[0].approval.state, 'approved');
    const third = await handedOver(c, id, was.contentHash);
    assert.ok(third.bytes.equals(first.bytes), 'R1 is another file after going back');
  });
  report.putBack = true;
  assert.equal(code(kept, id), sum);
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
