// Three agents and a page on one folder, each a program of its own. Whoever comes first serves it and
// the others join. One goes, or is killed as it writes, and another takes its place. Nothing that was
// said to be written is lost, nothing is written twice, and nobody ends up in another's folder.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import { join } from 'node:path';
import test from 'node:test';
import { Client } from '../../cad3d-mcp/scenario/client.mjs';
import { approveAt, eventually, field, followed, program, settled, start, type } from './app.mjs';

const NAMES = ['claude-code', 'codex', 'app'];
const ALL = ['a_pattern', 'b_pattern', 'b_rotation', 'plate_size', 'thickness', 'rules'];

test('three agents and a page on one folder', async (t) => {
  // It serves a folder of its own beside those of the test, and has the browser.
  const app = await start();
  /** What was said to anyone, page or program, to be searched for a key at the end. */
  const heard = [];
  const keys = new Set();
  const faults = [];
  const agents = new Set();
  const studios = new Set();
  // What a step that fails leaves running would keep the test from ending.
  const clear = () => [...agents, ...studios].map((c) => (c.child.kill('SIGKILL'), c.gone));
  process.once('exit', clear);
  t.after(async () => {
    process.off('exit', clear);
    await Promise.all(clear());
    await app.stop();
  });

  /** A folder no other round has had, its name as a user here may well give it. */
  const folder = (name) => join(app.dir, 'Xưởng Đà Nẵng, tấm gá', name);
  const projectFile = (dir, id) => join(dir, 'projects', `${id}.json`);
  const read = (file) => readFileSync(file, 'utf8');
  const stored = (dir, id) => JSON.parse(read(projectFile(dir, id)));
  const sha = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');
  const all = (dir) => Object.fromEntries(readdirSync(join(dir, 'projects')).map((f) => [f, sha(join(dir, 'projects', f))]));

  async function agent(dir, name, options = []) {
    const c = await Client.start(dir, name, options);
    c.dir = dir;
    agents.add(c);
    return c;
  }
  function left(c) {
    agents.delete(c);
    heard.push(JSON.stringify(c.said), c.errors);
  }
  const close = async (c) => {
    await c.end();
    left(c);
  };
  const kill = async (c) => {
    c.child.kill('SIGKILL');
    await c.gone;
    left(c);
  };

  /** Where an agent says the workbench is, and whether it serves it itself. */
  async function where(c) {
    const { workbench } = await c.call('cad_capabilities');
    keys.add(read(join(c.dir, 'app.key')).trim());
    return { url: workbench.url, own: workbench.servedByThisProcess };
  }

  /** Starts Plate Studio on `dir` as a user does: it serves the folder, or says who does and ends. */
  async function studio(dir, ...options) {
    const s = { child: spawn(program, ['--no-open', '--data-dir', dir, ...options], { stdio: ['ignore', 'pipe', 'pipe'] }), said: '' };
    studios.add(s);
    s.gone = new Promise((r) => s.child.once('close', r));
    s.url = await new Promise((done, fail) => {
      const hear = (b) => {
        s.said += b;
        const at = /đang chạy tại (\S+)|đã chạy sẵn tại (\S+)/.exec(s.said);
        if (at) done(at[1] ?? at[2]);
        s.own = Boolean(at?.[1]);
      };
      s.child.stdout.setEncoding('utf8').on('data', hear);
      s.child.stderr.setEncoding('utf8').on('data', hear);
      s.gone.then(() => fail(new Error(`Plate Studio ended: ${s.said}`)));
    });
    if (!s.own) assert.equal(await s.gone, 0);
    return s;
  }
  async function shut(s) {
    s.child.kill('SIGKILL');
    await s.gone;
    studios.delete(s);
    heard.push(s.said);
  }

  /** A page at `address`, and what it was given of the project it shows. */
  async function view(address, ready = settled) {
    const c = await app.browser.newContext({ viewport: { width: 1440, height: 900 } });
    const p = await c.newPage();
    p.setDefaultTimeout(20_000);
    const v = { p, project: null, contentHash: null };
    p.on('pageerror', (e) => faults.push(e.stack));
    p.on('request', (r) => heard.push(r.url()));
    let last = 0;
    let number = 0;
    p.on('response', async (r) => {
      const { pathname } = new URL(r.url());
      const what = /^\/api\/(evaluate|projects\/p-\w+(?:\/(?:name|draft|revisions))?)$/.exec(pathname)?.[1];
      if (!what || !r.ok()) return;
      const mine = ++number;
      const said = await r.json().catch(() => null);
      if (!said) return;
      if (what === 'evaluate') v.contentHash = said.evaluation.contentHash;
      else if (mine > last) {
        last = mine;
        v.project = { ...v.project, ...said };
      }
    });
    await p.goto(address);
    await ready(p);
    await p.evaluate(() => (window.neverLoadedAgain = true));
    return v;
  }
  /** Waits for the page of a folder with nothing in it. */
  const waiting = (p) => p.locator('#begin-sample').waitFor();
  const shownBy = (v) => ({
    project: v.project.id,
    name: v.project.project.name,
    version: v.project.version,
    contentHash: v.contentHash,
    revisions: v.project.project.revisions.map(({ id, name, contentHash }) => ({ id, name, contentHash })),
  });
  const toldTo = (o) => ({
    project: o.project,
    name: o.name,
    version: o.version,
    contentHash: o.contentHash,
    revisions: o.revisions.map(({ id, name, contentHash }) => ({ id, name, contentHash })),
  });

  /** Holds every agent, the page and the disk to one and the same project: what they say of it. */
  async function agreed(who, v, project) {
    const told = await Promise.all(who.map((c) => c.call('cad_open', { project })));
    const [first] = told;
    for (const o of told) assert.deepEqual(toldTo(o), toldTo(first));
    await eventually(() => assert.deepEqual(shownBy(v), toldTo(first)), 20_000);
    assert.equal(await field(v.p, 'plate.width').inputValue(), String(first.draft.spec.plate.width));
    assert.equal(await v.p.locator('#project-name').textContent(), first.name);
    assert.equal(stored(who[0].dir, project).version, first.version);
    return first;
  }

  const propose = (c, project, version, set, label) => c.call('cad_propose', { project, version, set, unlock: ALL, label });
  /** Changes a project as an agent does: reads it, proposes, applies. */
  async function change(c, project, set, label = `Đổi ${Object.keys(set)}`) {
    const { version } = await c.call('cad_open', { project });
    const q = await propose(c, project, version, set, label);
    return c.call('cad_apply', { project, proposal: q.proposal, version });
  }
  /** The person at the browser approves the draft; what an agent then reads of it. */
  async function approved(c, project) {
    const { approval } = await c.call('cad_open', { project });
    await approveAt(v.p.context(), approval.page);
    const now = await c.call('cad_open', { project });
    assert.equal(now.approval.state, 'approved');
    return now;
  }
  async function keep(c, project, name) {
    const { version, contentHash } = await approved(c, project);
    return c.call('cad_save_revision', { project, version, name, contentHash });
  }

  await t.test('whoever comes first serves, and all are told one address', async () => {
    for (let round = 0; round < 8; round += 1) {
      const dir = folder(`vòng ${round}`);
      // Every other round the user opens Plate Studio too, before the agents or as they first ask.
      const early = round % 4 === 1 ? studio(dir) : null;
      const three = await Promise.all(NAMES.map((n) => agent(dir, n)));
      const asked = three.map(where);
      const s = await (round % 4 === 3 ? studio(dir) : early);
      const told = await Promise.all(asked);
      if (s) told.push(s);
      const [{ url }] = told;
      assert.deepEqual(told.map((w) => w.url), told.map(() => url), `round ${round}`);
      assert.equal(told.filter((w) => w.own).length, 1, `round ${round}`);

      // One more finds the folder held by whoever answers there.
      const late = await studio(dir);
      assert.deepEqual([late.url, late.own], [url, false]);
      await shut(late);
      if (process.platform === 'linux') {
        const { ino } = statSync(join(dir, 'app.lock'));
        const held = read('/proc/locks').split('\n').filter((l) => new RegExp(`:${ino} `).test(l));
        const server = [...three, s].find((_, i) => told[i]?.own);
        assert.deepEqual(held.map((l) => Number(l.trim().split(/\s+/)[4])), [server.child.pid]);
      }

      // Nothing is in a new folder, whoever opens it. What an agent makes there is what the page,
      // which waited with nothing to show, opens by itself.
      const list = async (c) => (await c.call('cad_list_projects')).projects;
      for (const l of await Promise.all(three.map(list))) assert.deepEqual(l, []);
      const v = await view(url, waiting);
      for (const l of await Promise.all(three.map(list))) assert.deepEqual(l, []);
      const { project } = await three[round % 3].call('cad_create_plate', { name: `Vòng ${round}` });
      await v.p.waitForFunction((id) => location.hash === `#${id}`, project);
      await settled(v.p);
      for (const l of await Promise.all(three.map(list))) assert.deepEqual(l.map((o) => o.project), [project]);
      await v.p.context().close();
      await Promise.all(three.map(close));
      if (s) await shut(s);
    }
  });

  const dir = folder('làm chung');
  let [a, b, c] = [await agent(dir, 'claude-code', ['--port', '0']), null, null];
  const home = (await where(a)).url;
  [b, c] = await Promise.all(['codex', 'app'].map((n) => agent(dir, n)));
  const v = await view(home, waiting);
  let project = null;
  let first = null;
  /** The saved revisions of a project as they lie on the disk, byte for byte. */
  const revisions = (id) => /^ {4}"revisions": \[\n.*?^ {4}\]/ms.exec(read(projectFile(dir, id)))[0];

  await t.test('each changes the project in turn, and all see the same after every change', async () => {
    ({ project } = await a.call('cad_create_plate', { name: 'Tấm chuyển gá số 3', set: { 'plate.width': 160 } }));
    // The page waited in an empty folder, and opens the first that is made there.
    await v.p.waitForFunction((id) => location.hash === `#${id}`, project);
    await settled(v.p);
    await agreed([a, b, c], v, project);
    const turns = [
      () => change(b, project, { 'plate.width': 162 }),
      () => change(c, project, { 'plate.height': 104 }),
      () => keep(a, project, 'Đã xem'),
      () => change(a, project, { 'b.pitchX': 62 }),
      () => keep(c, project, 'B rộng hơn'),
      () => change(b, project, { 'plate.width': 164 }),
    ];
    let version = 1;
    for (const [i, turn] of turns.entries()) {
      const done = await turn();
      const now = await agreed([a, b, c], v, project);
      // A milestone takes two writes: the approval of a person, then the milestone.
      version += [2, 4].includes(i) ? 2 : 1;
      assert.deepEqual([now.version, done.version], [version, version]);
      assert.equal(now.contentHash, done.contentHash);
    }
    first = await a.call('cad_open', { project });
    assert.deepEqual(first.revisions.map((r) => [r.id, r.name]), [['R1', 'Đã xem'], ['R2', 'B rộng hơn']]);
  });

  await t.test('of two that go on from one version the second is stopped, and goes on afresh', async () => {
    const { version } = first;
    const [one, two] = await Promise.all([
      propose(a, project, version, { 'plate.width': 166 }),
      propose(b, project, version, { 'plate.height': 108 }),
    ]);
    await a.call('cad_apply', { project, proposal: one.proposal, version });
    const before = sha(projectFile(dir, project));
    const late = await b.refused('cad_apply', { project, proposal: two.proposal, version });
    assert.deepEqual([late.code, late.current, late.last.by], ['conflict', version + 1, 'mcp:claude-code']);
    assert.equal(sha(projectFile(dir, project)), before);
    await change(b, project, { 'plate.height': 108 });
    const { draft, version: now } = await agreed([a, b, c], v, project);
    assert.deepEqual([draft.spec.plate.width, draft.spec.plate.height, now], [166, 108, version + 2]);
  });

  await t.test('one that is closed and started again finds the project, by another name too', async () => {
    const saved = revisions(project);
    await close(c);
    await v.p.locator('#open-projects').click();
    await v.p.locator('#dialog').getByRole('button', { name: 'Đổi tên…' }).click();
    await v.p.locator('#ask-name').fill('Tấm của khách Hòa');
    await v.p.keyboard.press('Enter');
    await v.p.locator('#dialog').waitFor({ state: 'hidden' });
    c = await agent(dir, 'app');
    const again = await agreed([a, b, c], v, project);
    assert.equal(again.name, 'Tấm của khách Hòa');
    assert.deepEqual(again.revisions, first.revisions);
    assert.equal(revisions(project), saved);
    const { figures } = await c.call('cad_evaluate', { project, revision: 'R1' });
    assert.deepEqual([figures.plate.width, figures.plate.height, figures.b.pitchX], [162, 104, 60]);
    assert.equal((await c.refused('cad_open', { project: 'Tấm chuyển gá số 3' })).code, 'notFound');
    const other = await view(`${home}#${project}`);
    assert.equal(await other.p.locator('#project-name').textContent(), 'Tấm của khách Hòa');
    await other.p.context().close();
  });

  await t.test('the one that serves is closed, and the others and the page go on where they were', async () => {
    assert.equal((await where(a)).own, true);
    await close(a);
    await change(b, project, { 'plate.width': 168 });
    const now = await Promise.all([b, c].map(where));
    assert.deepEqual(now, [{ url: home, own: true }, { url: home, own: false }]);
    await agreed([b, c], v, project);
    await type(v.p, 'plate.width', '170');
    await v.p.locator('.save.is-saved').waitFor();
    await settled(v.p);
    assert.equal((await c.call('cad_open', { project })).draft.spec.plate.width, 170);
    await agreed([b, c], v, project);
    a = await agent(dir, 'claude-code');
    assert.deepEqual(await where(a), { url: home, own: false });
  });

  let unsure = 0;
  /** Calls a tool as one does who is told that an answer was lost: the very same call once more. */
  async function sure(who, tool, args) {
    for (let left = 3; ; left -= 1) {
      try {
        return await who.call(tool, args);
      } catch (e) {
        if (e.code !== 'unsure' || left === 0) throw e;
        unsure += 1;
      }
    }
  }

  await t.test('the one that serves is killed as another writes, and each change is there once', async () => {
    let three = [a, b, c];
    const made = await b.call('cad_create_plate', { name: 'Viết liền tay' });
    const run = made.project;
    const written = [];
    /** One change, with what it takes where the workbench goes in the middle of it. */
    const write = async (who, width) => {
      const label = `Rộng ${width}`;
      for (;;) {
        const { version } = await who.call('cad_open', { project: run });
        const q = await sure(who, 'cad_propose', { project: run, version, set: { 'plate.width': width }, unlock: ALL, label });
        try {
          const done = await sure(who, 'cad_apply', { project: run, proposal: q.proposal, version });
          return written.push({ version: done.applied.version, by: `mcp:${who.name}`, label });
        } catch (e) {
          // It went with the workbench that held it, and nothing was written: put it forward again.
          if (e.code !== 'proposalGone') throw e;
        }
      }
    };
    const save = async (who, name) => {
      const { version, contentHash } = await approved(who, run);
      written.push({ version, by: 'browser', label: 'Duyệt' });
      const done = await sure(who, 'cad_save_revision', { project: run, version, name, contentHash });
      written.push({ version: done.version, by: `mcp:${who.name}`, label: `Lưu mốc “${name}”` });
    };
    await followed(v.p, run);
    let halves = 0;
    let width = 160;
    for (let round = 1; round <= 4; round += 1) {
      const own = await Promise.all(three.map(where));
      assert.equal(own.filter((w) => w.own).length, 1);
      const server = three[own.findIndex((w) => w.own)];
      const writer = three.find((x) => x !== server);
      await write(writer, (width += 2));
      await save(writer, `Mốc ${round}`);
      const saved = revisions(run);
      let ended = false;
      const rest = (async () => {
        for (let i = 0; i < 8; i += 1) await write(writer, (width += 2));
      })().finally(() => (ended = true));
      // As soon as a file lies half written beside the project, its writer is killed.
      const half = () => readdirSync(join(dir, 'projects')).some((f) => f.includes('.tmp-'));
      while (!ended && !half()) await new Promise(setImmediate);
      halves += Number(!ended);
      await kill(server);
      await rest;
      assert.ok(revisions(run).startsWith(saved.slice(0, -'\n    ]'.length)), 'a saved revision was changed');
      const back = await agent(dir, server.name);
      three = three.map((x) => (x === server ? back : x));
    }
    [a, b, c] = three;
    assert.ok(halves > 0, 'nobody was killed while writing');
    for (const f of readdirSync(join(dir, 'projects')).filter((n) => n.endsWith('.json'))) JSON.parse(read(join(dir, 'projects', f)));
    const { log, version, project: p } = stored(dir, run);
    assert.deepEqual(log.map((e) => e.version), Array.from({ length: version }, (_, i) => i + 1));
    assert.equal(version, 1 + written.length);
    for (const w of written) {
      const of = log.filter((e) => e.what.startsWith(w.label) && (w.by !== 'browser' || e.version === w.version));
      assert.deepEqual(of.map((e) => [e.version, e.by]), [[w.version, w.by]], w.label);
    }
    assert.equal(p.draft.spec.plate.width, width);
    assert.deepEqual(p.revisions.map((r) => r.name), [1, 2, 3, 4].map((n) => `Mốc ${n}`));
    await agreed([a, b, c], v, run);
    assert.deepEqual((await where(a)).url, home);
    assert.equal(await v.p.evaluate(() => window.neverLoadedAgain), true);
    t.diagnostic(`killed with a file half written: ${halves} of 4; told unsure: ${unsure}`);
  });

  await t.test('a change whose answer is lost is told as unsure, and asked again it is made once', async () => {
    const away = folder('đứt giữa chừng');
    const server = await agent(away, 'claude-code', ['--port', '0']);
    const { url } = await where(server);
    // It stands between the next agent and the workbench, and breaks the line of one request.
    let cut = null;
    const between = http.createServer(async (req, res) => {
      const parts = [];
      for await (const part of req) parts.push(part);
      const lost = cut && req.method === 'POST' && req.url.endsWith(`/${cut.what}`) ? cut : null;
      if (lost) cut = null;
      if (lost?.when === 'before') return req.socket.destroy();
      const { host } = new URL(url);
      const on = http.request(new URL(req.url, url), { method: req.method, headers: { ...req.headers, host } }, async (from) => {
        const said = [];
        for await (const part of from) said.push(part);
        if (lost) return req.socket.destroy();
        return res.writeHead(from.statusCode, from.headers).end(Buffer.concat(said));
      });
      return on.end(Buffer.concat(parts));
    });
    await new Promise((r) => between.listen(0, '127.0.0.1', r));
    writeFileSync(join(away, 'app.port'), `http://127.0.0.1:${between.address().port}/`);
    const x = await agent(away, 'codex');
    assert.equal((await where(x)).url, `http://127.0.0.1:${between.address().port}/`);
    /** Loses the answer to a call, then calls once more. */
    const lose = async (when, what, tool, args) => {
      cut = { when, what };
      assert.equal((await x.refused(tool, args)).code, 'unsure', `${tool} ${when}`);
      assert.equal(cut, null);
      return x.call(tool, args);
    };
    for (const when of ['before', 'after']) {
      const already = when === 'after';
      const name = `Mất trả lời ${when}`;
      const made = await lose(when, 'projects', 'cad_create_plate', { name });
      const id = made.project;
      assert.deepEqual([made.version, made.already], [1, already]);
      const q = await propose(x, id, 1, { 'plate.width': 170 }, 'Rộng 170');
      const done = await lose(when, 'apply', 'cad_apply', { project: id, proposal: q.proposal, version: 1 });
      assert.deepEqual([done.version, done.applied.version, done.applied.already], [2, 2, already]);
      // By the address of the workbench itself: the page takes no words that came through another.
      await approveAt(v.p.context(), `${url}approve.html#project=${id}`);
      const kept = await lose(when, 'revisions', 'cad_save_revision', { project: id, version: 3, name: 'Mốc', contentHash: done.contentHash });
      assert.deepEqual([kept.version, kept.revision, kept.already], [4, 'R1', already]);
      const packed = await lose(when, 'export', 'cad_export_verified', { project: id, revision: 'R1', contentHash: done.contentHash });
      assert.deepEqual([packed.version, packed.recordedInProject], [5, true]);
      assert.deepEqual(stored(away, id).project.exports.map((e) => e.packageSha256), [packed.artifact.sha256]);
      assert.deepEqual(stored(away, id).log.map((e) => e.version), [1, 2, 3, 4, 5]);
    }
    // To take a step back is not the same twice, so the second is stopped by its version.
    const [{ project: id }] = (await x.call('cad_list_projects')).projects.filter((o) => o.name === 'Mất trả lời after');
    cut = { when: 'after', what: 'step' };
    const back = { project: id, version: 5 };
    assert.equal((await x.refused('cad_undo', back)).code, 'unsure');
    assert.equal((await x.refused('cad_undo', back)).code, 'conflict');
    assert.equal(stored(away, id).version, 6);
    await close(x);
    await close(server);
    await new Promise((r) => between.close(r));
  });

  await t.test('a file changed from outside is read afresh, or named as damaged and left alone', async () => {
    const away = folder('sửa từ ngoài');
    let x = await agent(away, 'claude-code', ['--port', '0']);
    const [one, two] = [await x.call('cad_create_plate', { name: 'Sửa tay' }), await x.call('cad_create_plate', { name: 'Hỏng nửa chừng' })];
    await close(x);
    /** Writes the next version as another program would, or changes the file and leaves its number. */
    const outside = (width, on = 1) => {
      const s = stored(away, one.project);
      s.version += on;
      s.project.draft.spec.plate.width = width;
      writeFileSync(projectFile(away, one.project), `${JSON.stringify(s, null, 2)}`);
      return s.version;
    };
    outside(180);
    const file = projectFile(away, two.project);
    writeFileSync(file, readFileSync(file).subarray(0, 700));
    const damaged = sha(file);

    x = await agent(away, 'claude-code', ['--port', '0']);
    const { url } = await where(x);
    const open = await x.call('cad_open', { project: one.project });
    assert.deepEqual([open.version, open.draft.spec.plate.width], [2, 180]);
    assert.equal((await change(x, one.project, { 'plate.height': 110 })).draft.spec.plate.width, 180);
    const bad = (await x.call('cad_list_projects')).projects.find((o) => o.project === two.project);
    assert.match(bad.problem, /bị hỏng/);
    assert.equal((await x.refused('cad_open', { project: two.project })).code, 'damaged');
    assert.notEqual((await x.call('cad_create_plate', { name: 'Hỏng nửa chừng' })).project, two.project);
    assert.equal(sha(file), damaged);

    // And with the folder open: neither an agent nor the page writes over what it has not seen.
    const w = await view(`${url}#${one.project}`);
    const q = await propose(x, one.project, 3, { 'plate.height': 112 }, 'Cao 112');
    assert.equal(outside(190), 4);
    const now = sha(projectFile(away, one.project));
    assert.deepEqual(await x.refused('cad_apply', { project: one.project, proposal: q.proposal, version: 3 }).then((e) => [e.code, e.current]), ['conflict', 4]);
    await type(w.p, 'plate.thickness', '12');
    await w.p.locator('.save.is-conflict').waitFor();
    assert.equal(sha(projectFile(away, one.project)), now);
    assert.equal((await change(x, one.project, { 'plate.height': 112 })).draft.spec.plate.width, 190);
    await w.p.context().close();

    // A file changed under the number it had counts as the next version, and all are told.
    const idle = await view(`${url}#${one.project}`);
    const late = await propose(x, one.project, 5, { 'plate.height': 114 }, 'Cao 114');
    assert.equal(outside(200, 0), 5);
    assert.deepEqual(await x.refused('cad_apply', { project: one.project, proposal: late.proposal, version: 5 }).then((e) => [e.code, e.current]), ['conflict', 6]);
    await idle.p.locator('#notice', { hasText: 'Chương trình khác' }).waitFor();
    await eventually(async () => assert.equal(await field(idle.p, 'plate.width').inputValue(), '200'), 20_000);
    const after = await x.call('cad_open', { project: one.project });
    assert.deepEqual([after.version, after.draft.spec.plate.width, after.recentChanges.at(-1).by], [6, 200, 'outside']);
    await idle.p.context().close();
    await close(x);
  });

  await t.test('two folders have two addresses, and one never answers for the other', async () => {
    assert.notEqual(app.url, home);
    const other = await agent(join(app.dir, 'data'), 'codex');
    assert.deepEqual(await where(other), { url: app.url, own: false });
    const names = async (x) => (await x.call('cad_list_projects')).projects.map((p) => p.name).sort();
    assert.deepEqual(await names(other), []);
    await other.call('cad_create_plate', { name: 'Của thư mục khác' });
    assert.ok(!(await names(a)).includes('Của thư mục khác'));
    assert.ok((await names(a)).includes('Tấm của khách Hòa'));
    await close(other);

    for (const [i, end] of [close, kill].entries()) {
      const [here, there] = [folder(`thư mục này ${i}`), folder(`thư mục kia ${i}`)];
      const server = await agent(here, 'claude-code', ['--port', '0']);
      const { url } = await where(server);
      const joined = await agent(here, 'codex');
      const { project: id } = await joined.call('cad_create_plate', { name: 'Của thư mục này' });
      const w = await view(`${url}#${id}`);
      await end(server);
      // Another folder is opened at the very address this one had.
      const s = await studio(there, '--port', new URL(url).port);
      assert.deepEqual([s.url, s.own], [url, true]);
      const sample = { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ kind: 'sample' }) };
      assert.equal((await fetch(`${url}api/projects`, sample)).status, 201);
      const before = all(there);
      const at = await where(joined);
      assert.notEqual(at.url, url, 'it was sent to the other folder');
      assert.equal(at.own, true);
      assert.ok((await names(joined)).includes('Của thư mục này'));
      await change(joined, id, { 'plate.width': 172 });
      assert.equal(stored(here, id).project.draft.spec.plate.width, 172);
      const late = await agent(here, 'app');
      assert.deepEqual(await where(late), { url: at.url, own: false });
      // The page left open there finds no such project, and what is typed on it goes nowhere.
      await type(w.p, 'plate.width', '174');
      await w.p.locator('.save.is-failed').waitFor();
      assert.deepEqual(all(there), before);
      assert.equal(stored(here, id).project.draft.spec.plate.width, 172);
      await w.p.context().close();
      await close(late);
      await close(joined);
      await shut(s);
    }
  });

  await t.test('no key is told to anyone', async () => {
    heard.push(await (await fetch(`${home}api/meta`)).text(), await v.p.content(), v.p.url());
    if (process.platform !== 'win32') assert.equal(statSync(join(dir, 'app.key')).mode & 0o077, 0);
    await Promise.all([a, b, c].map(close));
    assert.ok(keys.size > 15 && [...keys].every((k) => /^[0-9a-f]{64}$/.test(k)), `${keys.size} keys`);
    assert.ok(heard.length > 100);
    for (const k of keys) assert.ok(!heard.some((text) => text.includes(k)), 'a key was told');
  });

  assert.deepEqual(faults, []);
});
