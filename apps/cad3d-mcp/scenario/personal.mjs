// One person's machine, with the two programs as they were just built, and nothing that is that
// person's: folders of its own, gone afterwards.
//
//   node cad3d-mcp/scenario/personal.mjs [FOLDER] [--sdk] [--without-browser]
//
// The two programs are laid in a folder where they are to stay, and started from another, without the
// variables that name a user's folders. An app that keeps `cad3d-mcp` running, as Hardware Studio
// does, and a client that starts its own are opened, closed and killed in every order: they have to
// speak of one store and one address. Then a plate goes from its figures to a package that
// `plate-studio verify` takes, past everything that has to be refused on the way.
//
// A person approves, in a browser, by `person.mjs`: that needs Playwright, and no tool can do it.
// --without-browser leaves that out, tells of it as not run, and ends with 3. No model takes part, so
// this says nothing of what Claude Code or Codex does when somebody asks it for something.
//
// --sdk speaks to the server through the official SDK, by `sdk.mjs`, which says how to have it.
//
// `report.json` goes into FOLDER, `personal-out` without one.

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { chmod, cp, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { platform, release, tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { parseArgs } from 'node:util';

import { Client, server as built, studio as builtStudio } from './client.mjs';
import { sha256 } from './record.mjs';

const { values: how, positionals } = parseArgs({ allowPositionals: true, options: { sdk: { type: 'boolean' }, 'without-browser': { type: 'boolean' } } });
const Speaks = how.sdk ? (await import('./sdk.mjs')).SdkClient : Client;
const out = positionals[0] ?? 'personal-out';
if (!built) throw new Error('nothing is built: cargo build --release --locked -p cad3d-mcp -p plate-studio');

const root = await mkdtemp(join(tmpdir(), 'cad3d-personal-'));
const home = join(root, 'Ứng dụng của tôi', 'CAD3D đã dựng');
const work = join(root, 'Mã nguồn đang làm dở');
const data = join(root, 'Kho dự án của tôi', 'cad');
await mkdir(work, { recursive: true });
await mkdir(home, { recursive: true });
const [server, studio] = [built, builtStudio].map((p) => join(home, basename(p)));
await cp(built, server);
await cp(builtStudio, studio);
for (const p of [server, studio]) await chmod(p, 0o755);

const user = ['LOCALAPPDATA', 'APPDATA', 'HOME', 'USERPROFILE', 'HOMEPATH', 'XDG_DATA_HOME'];
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !user.includes(k.toUpperCase())));

/** All that was said on standard error, to be searched for a key. */
const heard = [];
const running = new Set();
const keys = new Set();
/** Starts the server on the folder `dir` as an app or a client does. */
async function start(name, dir = data) {
  const c = await Speaks.open(server, ['--data-dir', dir], name, { cwd: work, env });
  running.add(c);
  return c;
}
async function stop(c, killed = false) {
  running.delete(c);
  if (killed) {
    c.child.kill('SIGKILL');
    await c.gone;
  } else await c.end();
  heard.push(c.errors);
}
const key = async () => keys.add((await readFile(join(data, 'app.key'), 'utf8')).trim());

const steps = [];
const begun = performance.now();
async function step(what, run) {
  const said = await run();
  steps.push({ step: what, result: 'passed', ...(said && { said }) });
  console.log(`${((performance.now() - begun) / 1000).toFixed(1).padStart(5)} s  ${what}`);
}

/** Where all of `clients` work: one run of the workbench, one address, one list of projects. */
async function together(...clients) {
  const seen = [];
  for (const c of clients) {
    const { workspace, workbench } = await c.call('cad_capabilities');
    const { projects } = await c.call('cad_list_projects');
    const meta = await (await fetch(`${workbench.url}api/meta`)).json();
    assert.equal(meta.run, workbench.run, 'the page is of another store');
    assert.equal(meta.place, workspace.id);
    seen.push({ workspace, url: workbench.url, run: workbench.run, projects: projects.map((p) => [p.project, p.name, p.version, p.page]) });
  }
  for (const s of seen) assert.deepEqual(s, seen[0]);
  assert.equal(seen[0].workspace.folder, data);
  await key();
  return seen[0];
}

const HS06 = {
  ...{ 'plate.width': 140, 'plate.height': 90, 'plate.thickness': 6 },
  ...{ 'a.pitchX': 100, 'a.pitchY': 60, 'a.diameter': 6, 'a.centerX': 0, 'a.centerY': 0 },
  ...{ 'b.pitchX': 64, 'b.pitchY': 36, 'b.diameter': 4, 'b.centerX': 5, 'b.centerY': 3 },
};
/** The solid of `HS06`, `t` thick: a rectangle less four holes of 6 and four of 4. */
const volume = (t) => (140 * 90 - 4 * Math.PI * 3 ** 2 - 4 * Math.PI * 2 ** 2) * t;

let someone = null;
let status = 'passed';
try {
  const names = [];
  let version;
  await step('The two programs, moved to where they stay, are of one build', () => {
    const says = [server, studio].map((p) => execFileSync(p, ['--version'], { cwd: work, env, encoding: 'utf8' }).trim());
    const [a, b] = says.map((s) => s.replace(/^\S+ /, ''));
    assert.equal(a, b);
    version = a;
    return says;
  });

  let [app, client] = [];
  await step('A new store: both are in it, and it is empty', async () => {
    app = await start('hardware-studio');
    assert.deepEqual((await together(app)).projects, []);
    client = await start('a-client');
    const { projects, workspace } = await together(app, client);
    assert.deepEqual(projects, []);
    const { workbench } = await client.call('cad_capabilities');
    assert.equal(workbench.app, studio, 'the other program is not found');
    return workspace.id;
  });

  let id;
  await step('What one makes the other sees, with a picture and an address', async () => {
    const made = await client.call('cad_create_plate', { name: 'Tấm thử', set: HS06 });
    id = made.project;
    names.push(id);
    assert.equal((await app.call('cad_preview', { project: id })).images.length, 2);
    const { projects } = await together(app, client);
    assert.deepEqual(projects.map((p) => p[0]), names);
    assert.equal((await fetch(projects[0][3].split('#')[0])).status, 200);
  });

  /** One order of things: after it both work in the store, and one more project is there. */
  const order = (what, run) =>
    step(what, async () => {
      await run();
      const by = running.size % 2 ? app : client;
      names.unshift((await by.call('cad_create_plate', { name: what })).project);
      const { projects } = await together(app, client);
      assert.deepEqual(new Set(projects.map((p) => p[0])), new Set(names));
    });
  await order('The app is closed and opened again beside the client', async () => {
    await stop(app);
    assert.equal((await together(client)).projects.length, names.length);
    app = await start('hardware-studio');
  });
  await order('The client is closed and opened again beside the app', async () => {
    await stop(client);
    client = await start('a-client');
  });
  await order('Both are closed, and the client comes first', async () => {
    await stop(app);
    await stop(client);
    client = await start('a-client');
    await together(client);
    app = await start('hardware-studio');
  });
  await order('The one that serves is killed, and then the other', async () => {
    await stop(client, true);
    await together(app);
    client = await start('a-client');
    await together(app, client);
    await stop(app, true);
    app = await start('hardware-studio');
  });
  await order('Both start at the same moment', async () => {
    await stop(app);
    await stop(client);
    [app, client] = await Promise.all([start('hardware-studio'), start('a-client')]);
    await Promise.all([app, client].map((c) => c.call('cad_capabilities')));
  });
  await order('Plate Studio is opened by hand while both are away', async () => {
    await stop(app);
    await stop(client);
    const child = spawn(studio, ['--no-open', '--data-dir', data], { cwd: work, env, stdio: ['ignore', 'pipe', 'pipe'] });
    const gone = new Promise((r) => child.once('close', r));
    child.stderr.on('data', (d) => heard.push(String(d)));
    await new Promise((r) => child.stdout.once('data', r));
    [app, client] = [await start('hardware-studio'), await start('a-client')];
    await together(app, client);
    child.kill();
    await gone;
  });

  await step('A client on another folder is told so, and so is one whose folder is none', async () => {
    const lost = await start('a-client', join(root, 'Kho khác'));
    const e = await lost.refused('cad_open', { project: id });
    assert.deepEqual([e.code, e.workspace.folder], ['notFound', join(root, 'Kho khác')]);
    assert.match(e.recovery, /--data-dir/);
    await stop(lost);
    const file = join(root, 'không phải thư mục');
    await writeFile(file, '');
    const none = await start('a-client', file);
    const shut = await none.refused('cad_list_projects');
    assert.deepEqual([shut.code, shut.workspace.folder], ['shut', file]);
    assert.match(shut.recovery, /--data-dir/);
    await stop(none);
  });

  const look = (c = client) => c.call('cad_open', { project: id });
  const thicker = async (c, to) => {
    const { version: v } = await look(c);
    return c.call('cad_propose', { project: id, version: v, set: { 'plate.thickness': to }, unlock: ['thickness'] });
  };
  const apply = (c, p) => c.call('cad_apply', { project: id, proposal: p.proposal, version: p.baseVersion });
  const keep = async (code) => {
    const { version: v, contentHash, revisions } = await look();
    const args = { project: id, version: v, contentHash, name: 'Bản thử' };
    if (!code) return client.call('cad_save_revision', args);
    const e = await client.refused('cad_save_revision', args);
    assert.equal(e.code, code);
    assert.equal((await look()).revisions.length, revisions.length, 'something was kept');
    return e.page;
  };
  const files = async () => (await readdir(join(data, 'exports')).catch(() => [])).filter((f) => f.endsWith('.zip'));

  await step('Of two changes from one version the second is refused', async () => {
    const [first, second] = [await thicker(app, 7), await thicker(client, 8)];
    await apply(app, first);
    const e = await client.refused('cad_apply', { project: id, proposal: second.proposal, version: second.baseVersion });
    assert.equal(e.code, 'conflict');
    assert.equal((await look()).draft.spec.plate.thickness, 7);
  });
  await step('What nobody approved is not kept, and no file is written', async () => {
    await keep('approval_required');
    assert.deepEqual(await files(), []);
  });

  if (how['without-browser']) {
    status = 'incomplete';
    for (const s of ['An approval', 'A change after it', 'A revision, its package and plate-studio verify']) {
      steps.push({ step: s, result: 'not run', why: '--without-browser' });
      console.log(`    not run  ${s}`);
    }
  } else {
    const { person } = await import('./person.mjs');
    someone = await person();
    const approve = async (t) => someone.approve((await look()).approval.page, { expect: { ...HS06, 'plate.thickness': t } });
    await step('A person approves, a change undoes that, and they approve anew', async () => {
      await approve(7);
      assert.equal((await look()).approval.state, 'approved');
      await apply(client, await thicker(client, 6));
      await keep('stale_approval');
      assert.deepEqual(await files(), []);
      await approve(6);
    });
    await step('R1 is kept, packed, and taken by plate-studio verify', async () => {
      const { revision } = await keep();
      const { contentHash } = (await look()).revisions.find((r) => r.id === revision);
      const { artifact } = await client.call('cad_export_verified', { project: id, revision, contentHash });
      assert.equal(dirname(artifact.file), join(data, 'exports'));
      const bytes = await readFile(artifact.file);
      assert.equal(sha256(bytes), artifact.sha256);
      const { measured } = await client.call('cad_evaluate', { project: id, revision, measure: true });
      assert.ok(Math.abs(measured.volumeMm3 - volume(6)) < 1e-6 * volume(6), `${measured.volumeMm3} against ${volume(6)}`);
      const said = execFileSync(studio, ['verify', artifact.file], { cwd: work, env, encoding: 'utf8' });
      // One digit of the plate's description changed, wherever it stands in the archive.
      const forged = join(root, 'đã sửa.zip');
      bytes[bytes.indexOf('project.json') + 60] ^= 1;
      await writeFile(forged, bytes);
      assert.throws(() => execFileSync(studio, ['verify', forged], { stdio: 'pipe' }));
      return { file: basename(artifact.file), sha256: artifact.sha256, verify: said.split('\n')[0] };
    });
  }

  await step('Nothing was written where the programs are or were started, and no key was told', async () => {
    await together(app, client);
    await stop(app);
    await stop(client);
    assert.deepEqual((await readdir(home)).sort(), [basename(server), basename(studio)].sort());
    assert.deepEqual(await readdir(work), []);
    const said = heard.join('\n');
    assert.ok(keys.size > 5 && [...keys].every((k) => /^[0-9a-f]{64}$/.test(k) && !said.includes(k)), 'a key');
    assert.match(said, /opened the workbench at/);
    assert.match(said, /joined the workbench another program has open/);
    return `${keys.size} keys`;
  });

  await mkdir(out, { recursive: true });
  const programs = Object.fromEntries(await Promise.all([server, studio].map(async (p) => [basename(p), sha256(await readFile(p))])));
  await writeFile(join(out, 'report.json'), `${JSON.stringify({ status, on: `${platform()} ${release()}`, version, programs, model: 'none took part', client: how.sdk ? 'the official SDK' : 'client.mjs', steps }, null, 2)}\n`);
  console.log(status === 'passed' ? `Everything held${how.sdk ? ', by the official SDK' : ''}. No model took part.` : 'What was run held. The rest was not run.');
  process.exitCode = status === 'passed' ? 0 : 3;
} finally {
  await someone?.close();
  for (const c of running) c.child.kill('SIGKILL');
  await Promise.all([...running].map((c) => c.gone));
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
