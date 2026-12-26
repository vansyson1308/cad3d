// A folder with an approved mechanism in the hands of a program whose approvals went without a word
// on who gave the figures, and of one whose approvals go with it, in turn:
//
//   node apps/cad3d-mcp/scenario/old-yes.mjs OLD_MCP NEW_MCP OUT_DIR
//
// OLD_MCP is a `cad3d-mcp` of round 9, NEW_MCP one of round 10. The old one makes a project of two
// slides, has a person approve it, keeps R1 and hands over its motion. The new one opens a copy
// without writing a byte, hands over R1 as the same file to the byte, and asks for a new yes to the
// draft. That yes takes the project to a form that the old one cannot read: the file before it lies
// in the folder `backup`. The old one is then asked for all it can do and may not write over the
// file. Last, the kept file goes back to its place in another copy, and the old one has its project
// again, with R1 and the same package.
//
// The report is printed and written to OUT_DIR/report.json. Anything else than that ends it with
// another code than 0.

import assert from 'node:assert/strict';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import { Client } from './client.mjs';
import { person } from './person.mjs';
import { sha256 } from './record.mjs';

const [oldMcp, newMcp, out] = process.argv.slice(2);
if (!out || !existsSync(oldMcp) || !existsSync(newMcp)) {
  console.error('say where both programs are: old-yes.mjs OLD_MCP NEW_MCP OUT_DIR');
  process.exit(2);
}
mkdirSync(out, { recursive: true });
const root = mkdtempSync(join(tmpdir(), 'lời duyệt cũ '));
const SLIDES = JSON.parse(readFileSync(new URL('../../parametric/tests/fixtures/two-slides.json', import.meta.url), 'utf8'));
const program = { old: resolve(oldMcp), new: resolve(newMcp) };
const running = new Set();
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
const range = { from: 0, to: 360, step: 90 };
/** The motion of R1, as the file it is. */
async function handedOver(c, project, contentHash) {
  const r = await c.call('cad_motion_export', { project, revision: 'R1', contentHash, range, steps: [90] });
  return { ...r, bytes: readFileSync(r.artifact.file) };
}
/** What becomes of a yes in a folder that is not the one it was given in: the same person gives it
 * again there. */
async function again(c, project, revision) {
  const now = await c.call('cad_open', { project });
  const r = revision ? now.revisions.find((r) => r.id === revision) : now;
  if (r.approval.state !== 'approved') await who.approveModel(r.approval.page, { hash: r.contentHash });
}

const report = { status: 'failed' };
try {
  // One path for all of it: a yes counts in the folder it was given in.
  const home = join(root, 'kho');
  const [id, was, first] = await alone('old', home, async (c) => {
    report.old = c.about.serverInfo;
    const { project } = await c.call('cad_create_model', { name: 'Hai con trượt', model: SLIDES, sources: { 'parameters.RA': { by: 'user', evidence: 'tin nhắn đầu' } } });
    await again(c, project);
    const { version, contentHash } = await c.call('cad_open', { project });
    await c.call('cad_save_revision', { project, version, name: 'Mốc đầu', contentHash });
    const first = await handedOver(c, project, contentHash);
    return [project, await c.call('cad_open', { project }), first];
  });
  const sum = code(home, id);
  const kept = copy(home, 'bản chép trước khi lên bản');

  // The new one: nothing is written by reading, and R1 is the file it was.
  const now = await alone('new', home, async (c) => {
    report.new = c.about.serverInfo;
    const open = await c.call('cad_open', { project: id });
    assert.deepEqual([open.version, open.contentHash], [was.version, was.contentHash]);
    assert.deepEqual([open.approval.state, open.approval.reason], ['stale', 'sourcesUnseen']);
    assert.equal(open.revisions[0].approval.state, 'approved', 'the yes to R1 is gone');
    assert.equal(code(home, id), sum, 'the project was written over by being read');
    const second = await handedOver(c, id, was.contentHash);
    assert.ok(second.bytes.equals(first.bytes), 'R1 is another file now');
    report.sameFile = sha256(second.bytes);
    assert.ok(!existsSync(join(home, 'backup')), 'something was kept aside before it had to be');
    await again(c, id);
    return c.call('cad_open', { project: id });
  });
  assert.equal(now.approval.state, 'approved');
  const aside = readdirSync(join(home, 'backup', 'models'));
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
      cad_propose: { project: id, version, set: { 'parameters.RB.value': 10 } },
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
