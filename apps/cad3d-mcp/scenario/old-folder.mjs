// A folder of an older program in the hands of a newer one, and back again:
//
//   node apps/cad3d-mcp/scenario/old-folder.mjs OLD_MCP NEW_MCP OUT_DIR
//
// OLD_MCP is a `cad3d-mcp` from before a plate had an approval, or from before a digit had
// milestones, NEW_MCP one that keeps both, each a program file. The old one makes a plate, a LightDock and a digit, with
// revisions, a package and traces; all else is tried on copies of that folder. The new one opens the
// copy, says that nobody is known to have approved the plate, and goes on. It saves milestones, and
// the old one opens that copy and is asked for all it can do: whatever it answers, the file of a
// plate the new one wrote, and of a digit with milestones where the old one knows none, keep their
// SHA-256, and the new one finds every milestone again. Then each comes while the other has the folder open.
//
// Milestones are read from the files themselves too. The report is printed and written to
// OUT_DIR/report.json. A milestone lost, a file written over or a change written twice ends it with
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
  console.error('say where both programs are: old-folder.mjs OLD_MCP NEW_MCP OUT_DIR');
  process.exit(2);
}
mkdirSync(out, { recursive: true });
const root = mkdtempSync(join(tmpdir(), 'thư mục cũ '));
const trace = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
const LIGHT = trace('lightdock/tests/contracts/light-trace-v1/golden-50-50.json');
const SEGMENTS = trace('morph-one/tests/contracts/segment-trace-v1/fixture-0-9-0.json');
const CHANGE = { plate: ['plate.width', 170], dock: ['opening.width', 12], digit: ['bar.gap', 4.5] };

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

/** Where a project lies: each kind has a folder of its own, told by the first letter of the id. */
const file = (dir, id) => join(dir, { p: 'projects', d: 'docks', m: 'digits' }[id[0]], `${id}.json`);
const stored = (dir, id) => JSON.parse(readFileSync(file(dir, id), 'utf8'));
const code = (dir, id) => sha256(readFileSync(file(dir, id)));
/** The SHA-256 of every file of the folder that holds work. */
const codes = (dir) => {
  const all = readdirSync(dir, { recursive: true }).filter((f) => /[\\/].*\.(json|zip)$/.test(f));
  return Object.fromEntries(all.sort().map((f) => [f.replaceAll('\\', '/'), sha256(readFileSync(join(dir, f)))]));
};
/** The revisions as the file has them: a plate keeps its project one level down. */
const kept = (dir, id) => {
  const p = stored(dir, id);
  return (p.project ?? p).revisions ?? [];
};
/** What a tool answers, or the code it refuses with. */
const says = async (c, tool, args = {}) => {
  try {
    const { images: _, ...r } = await c.call(tool, args);
    return { answered: r };
  } catch (e) {
    if (!e.recovery) throw e;
    return { refused: e.code, message: e.message };
  }
};
const told = (o) => ({ version: o.version, contentHash: o.contentHash, revisions: (o.revisions ?? []).map(({ id, name, contentHash }) => ({ id, name, contentHash })) });

async function change(c, kind, project, to = CHANGE[kind][1], label = 'Đi tiếp') {
  const { version } = await c.call('cad_open', { project });
  const unlock = kind === 'plate' ? ['plate_size'] : undefined;
  const q = await c.call('cad_propose', { project, version, set: { [CHANGE[kind][0]]: to }, label, unlock });
  return c.call('cad_apply', { project, proposal: q.proposal, version });
}
async function keep(c, project, name) {
  const save = async () => {
    const { version, contentHash } = await c.call('cad_open', { project });
    return c.call('cad_save_revision', { project, version, name, contentHash });
  };
  try {
    return await save();
  } catch (e) {
    // The new program saves no plate that nobody approved: a person does.
    if (e.code !== 'approval_required' && e.code !== 'stale_approval') throw e;
    await who.approve(e.page);
    return save();
  }
}
const revisions = (list) => list.map((r) => `${r.id} ${r.name}`);
/** Every milestone in `before` is still in the file, figure for figure. */
function lost(dir, before) {
  return Object.entries(before).flatMap(([id, all]) => {
    const now = existsSync(file(dir, id)) ? kept(dir, id) : [];
    return all.filter((r) => !now.some((n) => JSON.stringify(n) === JSON.stringify(r))).map((r) => `${id} ${r.id} ${r.name}`);
  });
}
const milestones = (dir, ids) => Object.fromEntries(Object.values(ids).map((id) => [id, kept(dir, id)]));

const report = { status: 'failed', lost: [], programs: {}, made: {}, forward: {}, back: {}, together: {} };
const copy = (from, name) => {
  const dir = join(root, name);
  cpSync(from, dir, { recursive: true });
  return dir;
};
const loses = (dir, before, where) => report.lost.push(...lost(dir, before).map((l) => `${where}: ${l}`));

try {
  // The old program makes the folder.
  const first = join(root, 'cũ');
  const ids = {};
  /** The kinds the old program cannot read whole once the new one wrote them. */
  const guarded = ['plate'];
  const before = await alone('old', first, async (c) => {
    const can = await c.call('cad_capabilities');
    report.programs.old = c.about.serverInfo;
    assert.ok(can.segmentTrace && can.lightTrace, 'the old program knows no traces');
    ids.plate = (await c.call('cad_create_plate', { name: 'Tấm cũ' })).project;
    await keep(c, ids.plate, 'Bản đầu');
    await change(c, 'plate', ids.plate, 165, 'Rộng 165');
    const r2 = await keep(c, ids.plate, 'Rộng hơn');
    report.made.package = (await c.call('cad_export_verified', { project: ids.plate, revision: 'R2', contentHash: r2.contentHash })).artifact.sha256;
    ids.dock = (await c.call('cad_create_lightdock', { name: 'Đèn cũ' })).project;
    await keep(c, ids.dock, 'Vỏ đầu');
    ids.light = (await c.call('cad_import_light_trace', { json: LIGHT, sha256: sha256(LIGHT) })).trace;
    ids.digit = (await c.call('cad_create_digit', { name: 'Chữ số cũ' })).project;
    await change(c, 'digit', ids.digit, 3.5, 'Khe 3,5');
    ids.segments = (await c.call('cad_import_segment_trace', { json: SEGMENTS, sha256: sha256(SEGMENTS) })).trace;
    // One that keeps milestones of a digit refuses this for its hash alone.
    if ((await says(c, 'cad_save_revision', { project: ids.digit, version: 2, name: 'Mốc', contentHash: '0'.repeat(64) })).refused === 'notForDigits') guarded.push('digit');
    report.guarded = guarded;
    const all = {};
    for (const kind of ['plate', 'dock', 'digit']) all[kind] = told(await c.call('cad_open', { project: ids[kind] }));
    all.lit = (await c.call('cad_light_frame', { project: ids.dock, trace: ids.light, sample: 1 })).images.map(sha256);
    all.turned = (await c.call('cad_digit_frame', { project: ids.digit, trace: ids.segments, sample: 1 })).images.map(sha256);
    return all;
  });
  const { plate, dock, digit } = ids;
  const projects = { plate, dock, digit };
  Object.assign(report.made, before, { ids, files: codes(first) });

  // (i) The new program opens a copy as it was, and goes on.
  {
    const dir = copy(first, 'mới');
    const was = codes(dir);
    const had = milestones(dir, projects);
    await alone('new', dir, async (c) => {
      report.programs.new = c.about.serverInfo;
      const { projects: list } = await c.call('cad_list_projects');
      assert.deepEqual(list.filter((p) => p.problem), []);
      for (const kind of Object.keys(projects)) {
        const now = told(await c.call('cad_open', { project: projects[kind] }));
        assert.deepEqual(now, before[kind], kind);
        if (kind === 'plate') {
          const p = await c.call('cad_open', { project: plate });
          assert.deepEqual([...new Set(Object.values(p.fieldOrigins))], ['unknown']);
          assert.deepEqual([p.approval, ...p.revisions.map((r) => r.approval)].map((a) => a.state), ['pending', 'legacy', 'legacy']);
          const { contentHash } = p.revisions[1];
          assert.equal((await says(c, 'cad_export_verified', { project: plate, revision: 'R2', contentHash })).refused, 'approval_required');
        }
        report.forward[kind] = { opens: true, same: ['version', 'contentHash', 'revisions'], ...now };
      }
      const lit = (await c.call('cad_light_frame', { project: dock, trace: ids.light, sample: 1 })).images.map(sha256);
      const turned = (await c.call('cad_digit_frame', { project: digit, trace: ids.segments, sample: 1 })).images.map(sha256);
      report.forward.pictures = { light: lit.join() === before.lit.join(), digit: turned.join() === before.turned.join() };
      assert.deepEqual(codes(dir), was, 'a file was written although nothing was changed');
      for (const kind of Object.keys(projects)) {
        const { version } = before[kind];
        assert.equal((await change(c, kind, projects[kind])).version, version + 1);
        const saved = await keep(c, projects[kind], 'Từ bản mới');
        // The approval of a plate is a write as well.
        assert.equal(saved.version, version + (kind === 'plate' ? 3 : 2));
        report.forward[kind].goesOn = { version: saved.version, revision: saved.revision };
      }
    });
    loses(dir, had, 'the new program on an old folder');
  }

  // (ii) The new program saves milestones, the old one has the folder next, then the new one again.
  {
    const dir = copy(first, 'quay lại');
    let plain = null;
    const now = await alone('new', dir, async (c) => {
      await keep(c, digit, 'Khe 3,5');
      const two = await change(c, 'digit', digit);
      const r2 = await keep(c, digit, 'Khe 4,5');
      await c.call('cad_export_verified', { project: digit, revision: 'R2', contentHash: two.contentHash, stand: { mask: 63 } });
      await change(c, 'plate', plate);
      await keep(c, plate, 'Rộng 170');
      await change(c, 'dock', dock);
      await keep(c, dock, 'Lỗ 12');
      // One without milestones, to see that only those with them are kept from the old program.
      plain = (await c.call('cad_create_digit', { name: 'Chưa có mốc' })).project;
      assert.equal(r2.revision, 'R2');
      return { digit: told(await c.call('cad_open', { project: digit })), plate: told(await c.call('cad_open', { project: plate })) };
    });
    const had = milestones(dir, projects);
    assert.deepEqual(Object.fromEntries(Object.entries(projects).map(([k, id]) => [k, had[id].length])), { plate: 3, dock: 2, digit: 2 });
    // What the old program knows nothing of is in these, and it is not to write them back without it.
    const all = Object.fromEntries(guarded.map((kind) => [kind, projects[kind]]));
    const codesNow = () => Object.fromEntries(Object.entries(all).map(([kind, id]) => [kind, code(dir, id)]));
    const was = codesNow();
    const intact = (what) => {
      for (const [kind, sum] of Object.entries(was)) assert.equal(code(dir, projects[kind]), sum, `the old program wrote over the ${kind}: ${what}`);
    };
    const asked = { digit: {}, plate: {} };
    await alone('old', dir, async (c) => {
      const { projects: list } = await c.call('cad_list_projects');
      for (const [kind, id] of Object.entries({ ...projects, plain })) {
        const { problem } = list.find((p) => p.project === id) ?? {};
        const o = await says(c, 'cad_open', { project: id });
        report.back[kind] = { listed: list.some((p) => p.project === id), problem, open: o.refused ?? told(o.answered) };
      }
      // All that a tool can ask of them, and all that the old page can, sent as the page sends it.
      const { url } = (await c.call('cad_capabilities')).workbench;
      for (const kind of guarded) {
        const project = projects[kind];
        const { version, contentHash } = now[kind];
        const set = kind === 'digit' ? { 'bar.gap': 5 } : { 'plate.width': 171 };
        const ask = {
          ...(kind === 'digit'
            ? { cad_create_digit: { name: 'Chữ số cũ' }, cad_import_segment_trace: { json: SEGMENTS, sha256: sha256(SEGMENTS) }, cad_digit_frame: { project, trace: ids.segments, sample: 1 } }
            : { cad_create_plate: { name: 'Tấm cũ' } }),
          cad_evaluate: { project },
          cad_preview: { project },
          cad_propose: { project, version, set, label: 'Từ bản cũ' },
          cad_apply: { project, proposal: 'q-000000000000', version },
          cad_undo: { project, version },
          cad_save_revision: { project, version, name: 'Của bản cũ', contentHash },
          cad_compare: { project, from: 'R1', to: 'R2' },
          cad_export_verified: { project, revision: 'R1', contentHash },
        };
        for (const [tool, args] of Object.entries(ask)) {
          const r = await says(c, tool, args);
          asked[kind][tool] = r.refused ?? (r.answered.project ? `made ${r.answered.project}` : 'answered');
          assert.notEqual(r.answered?.project, project, tool);
          intact(tool);
        }
        const send = async (method, path, body) => {
          const r = await fetch(new URL(path, url), { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
          asked[kind][`${method} ${path.replace(project, 'ID')}`] = `${r.status} ${(await r.json()).error?.code ?? ''}`.trim();
          intact(path);
        };
        const at = `api/${kind}s/${project}`.replace('plates', 'projects');
        await send('PUT', `${at}/name`, { version, name: 'Tên khác' });
        await send('POST', `${at}/revisions`, { version, name: 'M', contentHash });
        await send('POST', 'api/projects/import', stored(dir, project));
        if (kind === 'plate') {
          const { project: p, history } = stored(dir, plate);
          await send('PUT', `${at}/draft`, { version, draft: p.draft, history: { undo: history.undo, redo: history.redo } });
          await send('POST', `${at}/duplicate`, {});
        } else {
          await send('POST', `${at}/propose`, { version, set });
          await send('POST', `${at}/step`, { version });
          await send('PUT', `api/projects/${project}/name`, { version, name: 'Tên khác' });
        }
      }
      // It goes on with the others.
      for (const kind of ['dock', 'digit'].filter((k) => !guarded.includes(k))) {
        await change(c, kind, projects[kind], kind === 'dock' ? 12.5 : 4.75, 'Từ bản cũ');
        const saved = await keep(c, projects[kind], 'Từ bản cũ');
        report.back[kind].goesOn = { version: saved.version, revision: saved.revision };
        now[kind] = told(await c.call('cad_open', { project: projects[kind] }));
      }
      await change(c, 'digit', plain);
    });
    report.back.asked = asked;
    report.back.files = { before: was, after: codesNow() };
    loses(dir, had, 'the old program on a new folder');
    assert.deepEqual(report.back.files.after, was);
    await alone('new', dir, async (c) => {
      for (const kind of ['digit', 'plate']) assert.deepEqual(told(await c.call('cad_open', { project: projects[kind] })), now[kind]);
      const { revisions: r } = await c.call('cad_open', { project: plate });
      assert.deepEqual(r.map((r) => r.approval.state), ['legacy', 'legacy', 'approved']);
      const { projects: list } = await c.call('cad_list_projects');
      assert.deepEqual(list.filter((p) => p.problem), []);
      report.back.after = {};
      for (const kind of Object.keys(projects)) report.back.after[kind] = revisions((await c.call('cad_open', { project: projects[kind] })).revisions);
      const { figures } = await c.call('cad_evaluate', { project: digit, revision: 'R1' });
      if (figures) assert.equal(figures.bar.gap, 3.5);
      assert.equal((await change(c, 'digit', digit, 5)).version, now.digit.version + 1);
    });
    assert.deepEqual(report.back.after, {
      plate: ['R1 Bản đầu', 'R2 Rộng hơn', 'R3 Rộng 170'],
      dock: ['R1 Vỏ đầu', 'R2 Lỗ 12', 'R3 Từ bản cũ'],
      digit: ['R1 Khe 3,5', 'R2 Khe 4,5', ...(guarded.includes('digit') ? [] : ['R3 Từ bản cũ'])],
    });
    loses(dir, had, 'the new program after the old one');
  }

  // (iii) Each comes while the other has the folder open.
  for (const [holds, comes] of [['old', 'new'], ['new', 'old']]) {
    const dir = copy(first, `${holds} giữ`);
    const here = await open(holds, dir, 'giữ');
    const url = (await here.call('cad_capabilities')).workbench.url;
    if (holds === 'new') await keep(here, digit, 'Khe 3,5');
    const had = milestones(dir, projects);
    const was = codes(dir);
    const there = await open(comes, dir, 'đến sau');
    const one = (report.together[`${holds} holds, ${comes} comes`] = { asked: {} });
    // A plate that the new program wrote is kept from the old one, and a dock is not.
    const kind = holds === 'new' ? 'dock' : 'plate';
    const both = projects[kind];
    const { version } = stored(dir, plate);
    const from = stored(dir, both).version;
    for (const [tool, args] of [
      ['cad_capabilities', {}],
      ['cad_list_projects', {}],
      ['cad_open', { project: plate }],
      ['cad_create_plate', { name: 'Của người đến sau' }],
      ['cad_propose', { project: plate, version, set: { 'plate.width': 180 }, unlock: ['plate_size'] }],
      ['cad_save_revision', { project: digit, version: stored(dir, digit).version, name: 'Đến sau', contentHash: before.digit.contentHash }],
    ]) {
      const r = await says(there, tool, args);
      one.asked[tool] = r.refused ?? (tool === 'cad_capabilities' ? `the workbench is ${r.answered.workbench.url ? 'told' : 'not told'}, open ${r.answered.workbench.open}` : 'answered');
      if (r.message) one.message = r.message.replaceAll(dir, '<data>');
    }
    assert.deepEqual(codes(dir), was, 'the one that came later wrote');
    // The one that holds it goes on, and only its changes are there.
    const done = await change(here, kind, both);
    assert.equal(done.version, from + 1);
    if (holds === 'new') await change(here, 'plate', plate);
    assert.equal((await here.call('cad_capabilities')).workbench.url, url);
    await close(here);
    // Now the other has it.
    const next = await change(there, kind, both, kind === 'plate' ? 176 : 12.5, 'Người đến sau');
    assert.equal(next.version, from + 2);
    const { log } = stored(dir, both);
    assert.deepEqual(log.map((e) => e.version), Array.from({ length: from + 2 }, (_, i) => i + 1), 'a change was written twice or left out');
    if (holds === 'new') {
      const sum = code(dir, plate);
      one.plate = (await says(there, 'cad_propose', { project: plate, version: version + 1, set: { 'plate.width': 176 }, unlock: ['plate_size'] })).refused;
      assert.ok(one.plate, 'the old program took a plate it cannot read whole');
      assert.equal(code(dir, plate), sum);
    }
    one.afterwards = { version: next.version, by: log.slice(-2).map((e) => e.by) };
    one.digit = await says(there, 'cad_open', { project: digit }).then((r) => r.refused ?? revisions(r.answered.revisions ?? []));
    await close(there);
    loses(dir, had, `${holds} holds, ${comes} comes`);
  }

  assert.deepEqual(codes(first), report.made.files, 'the first folder itself was changed');
  assert.deepEqual(report.lost, []);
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
