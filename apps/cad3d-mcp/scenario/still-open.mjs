// A client session of round 7 stays open while a newer workbench takes over its folder:
//
//   node still-open.mjs OLD_FOLDER NEW_FOLDER
//
// Each folder holds the two programs of a version, plate-studio and cad3d-mcp, OLD those of
// bb2e5b8c or later. The old session has to go on, without being opened again, with all it knew:
// read, propose, apply, save after a person's yes on the page, take back and export, for a plate, a
// LightDock and a digit. The other way round, a new program refuses an old workbench and says so.
// The folder is a new one in the system's folder for such things.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { Client } from './client.mjs';
import { person } from './person.mjs';

const [old, now] = process.argv.slice(2).map((d) => (name) => join(resolve(d), `${name}${process.platform === 'win32' ? '.exe' : ''}`));
if (!now) {
  console.error('still-open.mjs OLD_FOLDER NEW_FOLDER');
  process.exit(2);
}
const root = await mkdtemp(join(tmpdir(), 'phiên cũ '));
const dir = join(root, 'kho');
const open = [];

/** The workbench of a version, on the folder: what it says when it starts, and its end. */
async function workbench(of) {
  const p = spawn(of('plate-studio'), ['--data-dir', dir, '--no-open', '--port', '0'], { stdio: ['ignore', 'pipe', 'pipe'] });
  const over = new Promise((yes) => { p.on('exit', yes); });
  let said = '';
  const started = new Promise((yes) => { for (const s of [p.stdout, p.stderr]) s.on('data', (x) => { said += x; if (said.includes('Ctrl+C')) yes(); }); });
  await Promise.race([started, over]);
  const w = { said, async stop() { p.kill(); await over; } };
  open.push(w);
  return w;
}
const client = async (of, name) => {
  const c = await Client.open(of('cad3d-mcp'), ['--data-dir', dir], name);
  open.push({ stop: () => c.end() });
  return c;
};
const refusal = (c, tool, args) => c.call(tool, args).then(() => assert.fail(`${tool} was taken`), (e) => e);
const who = await person();
async function save(c, project, name) {
  const go = async () => {
    const o = await c.call('cad_open', { project });
    return c.call('cad_save_revision', { project, version: o.version, name, contentHash: o.contentHash });
  };
  try {
    return await go();
  } catch (e) {
    if (!e.page) throw e;
    await who.approve(e.page);
    return go();
  }
}

try {
  const before = await workbench(old);
  const c = await client(old, 'phien-cu');
  const plate = (await c.call('cad_create_plate', { name: 'Tấm' })).project;
  const dock = (await c.call('cad_create_lightdock', { name: 'Đèn' })).project;
  const digit = (await c.call('cad_create_digit', { name: 'Số' })).project;
  const all = [plate, dock, digit];
  for (const id of all) await save(c, id, 'Bản đầu');
  await before.stop();

  const after = await workbench(now);
  const n = await client(now, 'phien-moi');
  const model = JSON.parse(await readFile(new URL('../../parametric/tests/fixtures/stand-r1.json', import.meta.url), 'utf8'));
  const stand = (await n.call('cad_create_model', { name: 'Cụm', model })).project;

  const { projects } = await c.call('cad_list_projects');
  assert.deepEqual(projects.map((p) => p.project ?? p.id).toSorted(), all.toSorted());
  for (const [project, path, to, more] of [[plate, 'plate.width', 150, { unlock: ['plate_size'] }], [dock, 'opening.width', 12, {}], [digit, 'bar.gap', 4.1, {}]]) {
    const { version } = await c.call('cad_open', { project });
    const q = await c.call('cad_propose', { project, version, set: { [path]: to }, label: 'Từ phiên cũ', ...more });
    await c.call('cad_apply', { project, proposal: q.proposal, version });
    await save(c, project, 'Bản sau');
    const o = await c.call('cad_open', { project });
    assert.deepEqual(o.revisions.map((r) => r.id), ['R1', 'R2']);
    await c.call('cad_undo', { project, version: o.version });
    // The digit stands as its bars do.
    const x = await c.call('cad_export_verified', { project, revision: 'R1', contentHash: o.revisions[0].contentHash, ...(project === digit && { stand: { mask: 127 } }) });
    console.log(`the old session went on with ${project}: ${x.artifact.sha256.slice(0, 12)}`);
  }
  // What it never knew it does not find, and leaves whole.
  assert.equal((await refusal(c, 'cad_open', { project: stand })).code, 'notFound');
  assert.equal((await n.call('cad_open', { project: stand })).status, 'ready');
  await n.end();
  await after.stop();

  await workbench(old);
  const e = await refusal(await client(now, 'phien-moi-2'), 'cad_list_projects');
  assert.equal(e.code, 'shut');
  assert.match((await workbench(now)).said, /khác phiên bản mở/);
  console.log('a new program refuses an old workbench, and says to close it');
} finally {
  for (const w of open.reverse()) await w.stop();
  await who.close();
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}
