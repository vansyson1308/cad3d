// A folder with projects of declared parts in the hands of a program that knows no sources and of
// one that keeps them, in turn:
//
//   node apps/cad3d-mcp/scenario/old-models.mjs OLD_MCP NEW_MCP OUT_DIR
//
// OLD_MCP is a `cad3d-mcp` from before a model kept who gave its figures, NEW_MCP one that keeps it.
// The old one makes a project with a revision. The new one opens a copy without writing a byte, and
// what it writes without a source the old one still reads. Then it takes down a source: the old one
// is asked for all it can do with that project, by its tools and by the addresses of its page, and
// whatever it answers the file keeps its SHA-256; the new one finds every source again. Then each
// comes while the other has the folder open. Last, the same with a project that declares joints and
// what its holes are for: the old program is to take neither, nor to write a model back without them.
//
// The report is printed and written to OUT_DIR/report.json. A file written over, a revision lost or
// a change written twice ends it with another code than 0.

import assert from 'node:assert/strict';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import { Client } from './client.mjs';
import { person } from './person.mjs';
import { sha256 } from './record.mjs';

const [oldMcp, newMcp, out] = process.argv.slice(2);
if (!out || !existsSync(oldMcp) || !existsSync(newMcp)) {
  console.error('say where both programs are: old-models.mjs OLD_MCP NEW_MCP OUT_DIR');
  process.exit(2);
}
mkdirSync(out, { recursive: true });
const root = mkdtempSync(join(tmpdir(), 'mô hình cũ '));
const STAND = JSON.parse(readFileSync(new URL('../../parametric/tests/fixtures/stand-r1.json', import.meta.url), 'utf8'));
const MOVING = {
  ...JSON.parse(readFileSync(new URL('../../parametric/tests/fixtures/two-slides.json', import.meta.url), 'utf8')),
  requirements: { schema: 'hsa.requirements/v1', holes: { bore: { part: 'frame', kind: 'through_hole', feature: 'bore', count: 1, diameter: { mm: 10.2 } } } },
};
const SOURCES = { 'parameters.D': { by: 'user', evidence: 'tin nhắn đầu: lỗ giữa 22 mm' }, 'parameters.ring': { by: 'agent', evidence: 'chọn cho đủ chỗ' } };

const running = new Set();
const who = await person();
const program = { old: resolve(oldMcp), new: resolve(newMcp) };
/** Starts the old program or the new one on a folder, as an agent does. */
async function open(which, dir, name = which) {
  const c = await Client.open(program[which], ['--data-dir', dir], name);
  running.add(c);
  return c;
}
async function close(c) {
  await c.end();
  running.delete(c);
}
/** Runs `work` with one program that has the folder to itself. */
async function alone(which, dir, work) {
  const c = await open(which, dir);
  try {
    return await work(c);
  } finally {
    await close(c);
  }
}

const file = (dir, id) => join(dir, 'models', `${id}.json`);
const stored = (dir, id) => JSON.parse(readFileSync(file(dir, id), 'utf8'));
const code = (dir, id) => sha256(readFileSync(file(dir, id)));
/** The SHA-256 of every project in the folder. */
const codes = (dir) => Object.fromEntries(readdirSync(join(dir, 'models')).sort().map((f) => [f, sha256(readFileSync(join(dir, 'models', f)))]));
const says = async (c, tool, args = {}) => {
  try {
    const { images: _, ...r } = await c.call(tool, args);
    return { answered: r };
  } catch (e) {
    if (!e.recovery) throw e;
    return { refused: e.code, message: e.message };
  }
};
async function change(c, project, set, more = {}) {
  const { version } = await c.call('cad_open', { project });
  const q = await c.call('cad_propose', { project, version, set, ...more });
  return c.call('cad_apply', { project, proposal: q.proposal, version });
}
async function keep(c, project, name) {
  const { approval, contentHash } = await c.call('cad_open', { project });
  if (approval.state !== 'approved') await who.approveModel(approval.page, { hash: contentHash });
  const { version } = await c.call('cad_open', { project });
  return c.call('cad_save_revision', { project, version, name, contentHash });
}
/** Whom each figure is told to be of, without those of nobody. */
const known = (p) => Object.fromEntries(Object.entries(p.valueOrigins).filter(([, o]) => o.source.by !== 'unknown').map(([k, o]) => [k, o.source]));
const copy = (from, name) => {
  const dir = join(root, name);
  cpSync(from, dir, { recursive: true });
  return dir;
};

const report = { status: 'failed', programs: {}, forward: {}, back: {}, together: {} };
try {
  // The old program makes a project, with a revision and a step to undo.
  const first = join(root, 'cũ');
  const [id, was] = await alone('old', first, async (c) => {
    report.programs.old = c.about.serverInfo;
    const { project } = await c.call('cad_create_model', { name: 'Giá đỡ cũ', model: STAND });
    await keep(c, project, 'Bản đầu');
    await change(c, project, { 'parameters.N.value': 6 });
    return [project, await c.call('cad_open', { project })];
  });
  const files = codes(first);

  // (i) The new one opens it as it was, and goes on without a source: the old one still reads that.
  const plain = copy(first, 'mới');
  await alone('new', plain, async (c) => {
    report.programs.new = c.about.serverInfo;
    const now = await c.call('cad_open', { project: id });
    assert.deepEqual([now.version, now.contentHash, now.revisions.length], [was.version, was.contentHash, 1]);
    assert.deepEqual([known(now), Object.keys(now.valueOrigins).length], [{}, Object.keys(STAND.parameters).length]);
    await c.call('cad_evaluate', { project: id, revision: 'R1' });
    await c.call('cad_compare', { project: id, from: 'R1' });
    assert.deepEqual(codes(plain), files, 'a file was written although nothing was changed');
    await change(c, id, { 'parameters.N.value': 7 });
  });
  await alone('old', plain, async (c) => {
    const now = await c.call('cad_open', { project: id });
    assert.equal(now.version, was.version + 1);
    assert.equal((await change(c, id, { 'parameters.N.value': 8 })).version, was.version + 2);
  });
  report.forward = { opens: true, writtenByReading: false, withoutSourcesTheOldOneGoesOn: true };

  // (ii) The new one takes down sources, and the old one has the folder next.
  const dir = copy(first, 'quay lại');
  const [other, now] = await alone('new', dir, async (c) => {
    const { project } = await c.call('cad_create_model', { name: 'Không nguồn', model: STAND });
    await change(c, id, { 'parameters.D.value': 22 }, { sources: SOURCES });
    await keep(c, id, 'Có nguồn');
    return [project, await c.call('cad_open', { project: id })];
  });
  const sources = known(now);
  assert.deepEqual(Object.keys(sources).sort(), Object.keys(SOURCES).sort());
  const sum = code(dir, id);
  const asked = {};
  const intact = (what) => assert.equal(code(dir, id), sum, `the old program wrote over the project: ${what}`);
  await alone('old', dir, async (c) => {
    const { projects } = await c.call('cad_list_projects');
    report.back.listed = projects.find((p) => p.project === id)?.problem ?? 'without a problem';
    const { url } = (await c.call('cad_capabilities')).workbench;
    const { version, contentHash } = now;
    const set = { 'parameters.N.value': 9 };
    for (const [tool, args] of Object.entries({
      cad_open: { project: id },
      cad_create_model: { name: 'Giá đỡ cũ', model: STAND },
      cad_evaluate: { project: id },
      cad_preview: { project: id },
      cad_propose: { project: id, version, set },
      cad_apply: { project: id, version, proposal: 'q-0000000000000000' },
      cad_undo: { project: id, version },
      cad_save_revision: { project: id, version, name: 'Của bản cũ', contentHash },
      cad_compare: { project: id, from: 'R1', to: 'R2' },
      cad_export_verified: { project: id, revision: 'R2', contentHash },
    })) {
      const r = await says(c, tool, args);
      asked[tool] = r.refused ?? (r.answered.project ? 'made another project' : 'answered');
      if (r.message && tool === 'cad_open') report.back.message = r.message.replaceAll(id, 'ID');
      assert.notEqual(r.answered?.project, id, tool);
      intact(tool);
    }
    for (const [method, what, body] of [
      ['GET', '', undefined],
      ['PUT', '/name', { version, name: 'Tên khác' }],
      ['PUT', '/locks', { version, locks: ['parameters.D'] }],
      ['POST', '/propose', { version, set }],
      ['POST', '/step', { version }],
      ['POST', '/revisions', { version, name: 'M', contentHash }],
      ['GET', '/file', undefined],
    ]) {
      const r = await fetch(new URL(`api/models/${id}${what}`, url), { method, headers: { 'Content-Type': 'application/json' }, body: body && JSON.stringify(body) });
      asked[`${method} models/ID${what}`] = `${r.status} ${(await r.json()).error?.code ?? ''}`.trim();
      assert.ok(r.status >= 400, `${method} ${what}: ${r.status}`);
      intact(what);
    }
    const r = await fetch(new URL('api/models/import', url), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: readFileSync(file(dir, id)) });
    asked['POST models/import'] = `${r.status} ${(await r.json()).error?.code ?? ''}`.trim();
    intact('import');
    // With one that has no sources it goes on.
    await change(c, other, set);
  });
  Object.assign(report.back, { asked, sha256: { before: sum, after: code(dir, id) } });
  await alone('new', dir, async (c) => {
    const again = await c.call('cad_open', { project: id });
    assert.deepEqual([again.version, again.contentHash, known(again), again.approval.state], [now.version, now.contentHash, sources, 'approved']);
    assert.deepEqual(again.revisions.map((r) => [r.id, r.name, r.approval.state]), [['R1', 'Bản đầu', 'stale'], ['R2', 'Có nguồn', 'approved']]);
    // The yes to R1 was given in the folder this one is a copy of, and counts there only.
    assert.equal(again.revisions[0].approval.reason, 'movedStore');
    assert.equal((await change(c, id, { 'parameters.N.value': 9 })).version, now.version + 1);
    const { projects } = await c.call('cad_list_projects');
    assert.deepEqual(projects.filter((p) => p.problem), []);
  });
  report.back.foundAgain = true;

  // (iii) What the new one put forward and nobody applied is not taken for something else by the old.
  const held = copy(first, 'đang chờ');
  const q = await alone('new', held, async (c) => c.call('cad_propose', { project: id, version: was.version, set: { 'parameters.D.value': 22 }, sources: SOURCES }));
  await alone('old', held, async (c) => {
    const r = await says(c, 'cad_apply', { project: id, version: was.version, proposal: q.proposal });
    report.back.heldProposal = r.refused;
    assert.ok(r.refused, 'the old program applied what it cannot read whole');
    assert.equal(code(held, id), files[`${id}.json`]);
  });

  // (iv) Each comes while the other has the folder open. The one that came first alone writes: the
  // other asks it, and is not to lose in silence what that one cannot keep.
  {
    const dir = copy(first, 'cũ giữ');
    const here = await open('old', dir, 'giữ');
    await here.call('cad_open', { project: id });
    const there = await open('new', dir, 'đến sau');
    const one = (report.together['the old one holds the folder'] = {});
    const at = await there.call('cad_open', { project: id });
    assert.equal(at.valueOrigins, undefined, 'the old workbench tells nothing of that');
    const version = was.version;
    for (const [tool, args] of [
      ['cad_create_model', { name: 'Của người đến sau', model: STAND, sources: SOURCES }],
      ['cad_propose', { project: id, version, set: { 'parameters.D.value': 22 }, sources: SOURCES }],
    ]) {
      const r = await says(there, tool, args);
      one[tool] = `${r.refused}: ${r.message}`;
      assert.ok(r.refused, `${tool}: what was said of the sources is gone without a word`);
    }
    assert.deepEqual(codes(dir), files, 'something was written');
    assert.equal((await change(there, id, { 'parameters.N.value': 5 })).version, version + 1);
    await close(here);
    assert.equal((await change(there, id, { 'parameters.D.value': 22 }, { sources: SOURCES })).version, version + 2);
    assert.deepEqual(stored(dir, id).log.map((e) => e.version), Array.from({ length: version + 2 }, (_, i) => i + 1), 'a change was written twice or left out');
    one.thenAlone = 'its sources are taken';
    await close(there);
  }
  {
    const dir = copy(first, 'mới giữ');
    const here = await open('new', dir, 'giữ');
    await change(here, id, { 'parameters.D.value': 22 }, { sources: SOURCES });
    const there = await open('old', dir, 'đến sau');
    const one = (report.together['the new one holds the folder'] = {});
    // The old tools ask the new workbench, which keeps what they do not know of.
    const done = await change(there, id, { 'parameters.N.value': 5 });
    assert.equal(done.version, was.version + 2);
    assert.deepEqual(Object.keys(known(await here.call('cad_open', { project: id }))).sort(), Object.keys(SOURCES).sort());
    one.oldToolsGoOn = true;
    await close(here);
    const sum = code(dir, id);
    // Left alone with the folder, the old one is as in (ii).
    one.thenAlone = (await says(there, 'cad_propose', { project: id, version: done.version, set: { 'parameters.N.value': 4 } })).refused;
    assert.ok(one.thenAlone, 'the old program took a project it cannot read whole');
    assert.equal(code(dir, id), sum);
    await close(there);
  }
  // (v) A project with joints and with what its holes are for. The old program knows neither: it says
  // so and leaves the file, and its tools, on the workbench of the new one, cannot lose them.
  {
    const dir = copy(first, 'có khớp');
    const one = (report.motion = {});
    const [id, now] = await alone('new', dir, async (c) => {
      const { project } = await c.call('cad_create_model', { name: 'Hai con trượt', model: MOVING });
      await keep(c, project, 'Có khớp');
      return [project, await c.call('cad_open', { project })];
    });
    assert.deepEqual([now.approval.state, now.approval.path.coverage], ['approved', 'continuous']);
    const sum = code(dir, id);
    await alone('old', dir, async (c) => {
      const { projects } = await c.call('cad_list_projects');
      one.listed = projects.find((p) => p.project === id)?.problem;
      one.asked = {};
      const { version, contentHash } = now;
      for (const [tool, args] of Object.entries({
        cad_open: { project: id },
        cad_evaluate: { project: id },
        cad_propose: { project: id, version, set: { 'parameters.RB.value': 10 } },
        cad_undo: { project: id, version },
        cad_save_revision: { project: id, version, name: 'Của bản cũ', contentHash },
        cad_export_verified: { project: id, revision: 'R1', contentHash },
      })) {
        const r = await says(c, tool, args);
        one.asked[tool] = r.refused;
        assert.ok(r.refused, `${tool}: the old program answered for a project it cannot read whole`);
        assert.equal(code(dir, id), sum, `the old program wrote over the project: ${tool}`);
      }
      one.created = (await says(c, 'cad_create_model', { name: 'Của bản cũ', model: MOVING })).refused;
      assert.ok(one.created, 'the old program took a model with joints and said nothing of them');
    });
    const here = await open('new', dir, 'giữ');
    const again = await here.call('cad_open', { project: id });
    assert.deepEqual([again.contentHash, again.draft.motion, again.draft.requirements, again.approval.state], [now.contentHash, now.draft.motion, now.draft.requirements, 'approved']);
    const there = await open('old', dir, 'đến sau');
    assert.equal((await change(there, id, { 'parameters.RB.value': 10 })).version, now.version + 1);
    const { motion: _, requirements: __, ...bare } = again.draft;
    const r = await says(there, 'cad_propose', { project: id, version: now.version + 1, model: bare });
    one.wholeModelWithoutThem = r.refused;
    assert.equal(r.refused, 'block_dropped', r.message);
    const kept = await here.call('cad_open', { project: id });
    assert.deepEqual([kept.version, kept.draft.motion, kept.draft.requirements], [now.version + 1, now.draft.motion, now.draft.requirements]);
    await close(there);
    await close(here);
    const old = await open('old', copy(first, 'cũ giữ, có khớp'), 'giữ');
    await old.call('cad_list_projects'); // the first that asks for something opens the workbench
    const late = await open('new', join(root, 'cũ giữ, có khớp'), 'đến sau');
    one.onTheOldWorkbench = {};
    for (const [tool, args] of [
      ['cad_create_model', { name: 'Có khớp', model: MOVING }],
      ['cad_motion_solve', { project: Object.keys(files)[0].replace('.json', '') }],
    ]) {
      const r = await says(late, tool, args);
      one.onTheOldWorkbench[tool] = `${r.refused}: ${r.message}`;
      assert.ok(r.refused, `${tool}: answered by a workbench that knows no joints`);
    }
    await close(late);
    await close(old);
  }
  assert.deepEqual(codes(first), files, 'the first folder itself was changed');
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
