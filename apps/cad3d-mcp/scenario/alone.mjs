// The whole exercise by one way alone, as if there were no other:
//
//   node apps/cad3d-mcp/scenario/alone.mjs WAY [FOLDER] [--codex PROGRAM] [--lab SERVER] [--drawing DRAWING.json] [--picture FILE]
//
// WAY is `client`, one MCP client of no maker; `codex`, the MCP client inside Codex CLI, which is
// given with --codex and set up with its own `codex mcp add`, in a home of its own; or `hand`, the
// page and nothing else. Each way goes from an empty folder to R1, closes everything, comes back in
// a new session, finds the project, makes R2 of it and tries a pattern run into the other. A person
// approves in between, in a browser. Then the digits 808619 go over from Mạch Lab, whose server is
// given with --lab; without it that part is told of as not run, and nothing stands in for it.
//
// No model takes part in any of them: the figures of the drawing are written here, as somebody who
// read it would give them. So this says that a way needs no other. It does not say that Claude Code
// or Codex reads a drawing rightly; for that a real one has to be logged in and tried.
//
// `R1.zip`, `R2.zip` and `report.json` go into FOLDER, `alone-out` without one.

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { platform, release, tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { parseArgs } from 'node:util';
import { inflateRawSync } from 'node:zlib';

import { Client, server, studio } from './client.mjs';
import { loads, playwright, talk } from './pair.mjs';
import { press } from './person.mjs';
import { sha256 } from './record.mjs';

const text = { type: 'string' };
const { values: given, positionals } = parseArgs({ allowPositionals: true, options: { codex: text, lab: text, drawing: text, picture: text } });
const [way, out = 'alone-out'] = positionals;
if (!['client', 'codex', 'hand'].includes(way) || (way === 'codex') !== Boolean(given.codex)) {
  console.error('say which way: client, codex with --codex PROGRAM, or hand');
  process.exit(2);
}

/** “HS-06 REV A”, a trial plate, by the figures written on it. A file holds the same members. */
const HS06 = {
  name: 'HS-06 REV A',
  set: {
    ...{ 'plate.width': 140, 'plate.height': 90, 'plate.thickness': 6 },
    ...{ 'a.pitchX': 100, 'a.pitchY': 60, 'a.diameter': 6, 'a.centerX': 0, 'a.centerY': 0 },
    ...{ 'b.pitchX': 64, 'b.pitchY': 36, 'b.diameter': 4, 'b.centerX': 5, 'b.centerY': 3 },
  },
  thicker: 8,
  clash: { set: { 'b.centerX': 16, 'b.centerY': 10 }, holes: ['A.NE', 'B.NE'] },
};
const drawing = given.drawing ? JSON.parse(await readFile(given.drawing, 'utf8')) : HS06;
const DIGITS = [8, 0, 8, 6, 1, 9];
// By hand: bit 0 is the bar at the top, then clockwise, and bit 6 the middle.
const MASKS = [127, 63, 127, 125, 6, 111];

await mkdir(out, { recursive: true });
const root = await mkdtemp(join(tmpdir(), 'cad3d-alone-'));
const data = join(root, 'Kho của riêng lượt này', 'cad');
const begun = performance.now();
const step = (what) => console.log(`${((performance.now() - begun) / 1000).toFixed(1).padStart(5)} s  ${what}`);

/** The eight holes the drawing asks for, by name. */
function holes(set) {
  return ['a', 'b'].flatMap((g) =>
    [['NE', 1, 1], ['NW', -1, 1], ['SW', -1, -1], ['SE', 1, -1]].map(([corner, sx, sy]) => {
      const at = (k) => set[`${g}.${k}`];
      return { id: `${g.toUpperCase()}.${corner}`, x: at('centerX') + (sx * at('pitchX')) / 2, y: at('centerY') + (sy * at('pitchY')) / 2, d: at('diameter') };
    }),
  );
}
const volume = (set) => set['plate.thickness'] * holes(set).reduce((v, h) => v - (Math.PI * h.d * h.d) / 4, set['plate.width'] * set['plate.height']);

/** Holds a package to the drawing by what its files mean, and to the program's own check. */
async function matches(file, set) {
  const bytes = await readFile(file);
  const said = execFileSync(studio, ['verify', file], { encoding: 'utf8' });
  const rows = (inside(bytes, 'holes.csv')).trim().split(/\r?\n/).slice(1).map((l) => JSON.parse(`[${l.replace(/,([a-z]+)/g, ',"$1"')}]`));
  assert.deepEqual(rows.map(([id, , x, y, d]) => ({ id, x, y, d })), holes(set));
  const manifest = JSON.parse(inside(bytes, 'manifest.json'));
  assert.ok(Math.abs(manifest.step.volumeMm3 - volume(set)) < 1e-6 * volume(set), `${manifest.step.volumeMm3} against ${volume(set)}`);
  assert.equal(manifest.approval.source.kind, given.picture ? 'drawing' : 'manual');
  if (given.picture) assert.equal(manifest.approval.source.sha256, sha256(await readFile(given.picture)));
  return { sha256: sha256(bytes), contentHash: manifest.revision.contentHash, volumeMm3: manifest.step.volumeMm3, verify: said.split('\n')[0] };
}

/** A file inside a package. */
function inside(zip, name) {
  for (let at = 0; zip.readUInt32LE(at) === 0x04034b50; ) {
    const [method, size, n, x] = [zip.readUInt16LE(at + 8), zip.readUInt32LE(at + 18), zip.readUInt16LE(at + 26), zip.readUInt16LE(at + 28)];
    const from = at + 30 + n + x;
    if (zip.toString('utf8', at + 30, at + 30 + n) === name) {
      const body = zip.subarray(from, from + size);
      return (method === 0 ? body : inflateRawSync(body)).toString('utf8');
    }
    at = from + size;
  }
  throw new Error(`there is no ${name} in the package`);
}

/** The app, as a user opens it. */
async function app() {
  const child = spawn(studio, ['--no-open', '--port', '0', '--data-dir', data], { stdio: ['ignore', 'pipe', 'inherit'] });
  const gone = new Promise((r) => child.once('close', r));
  const url = await new Promise((done, fail) => {
    let said = '';
    gone.then(() => fail(new Error(`the app ended: ${said}`)));
    child.stdout.on('data', (d) => {
      const at = /http:\/\/127\.0\.0\.1:\d+\//.exec((said += d));
      if (at) done(at[0]);
    });
  });
  return { url, end: () => (child.kill(), gone) };
}

/** The MCP client inside Codex CLI: its servers are its own to start, and it is asked over its app server. No model is. */
class Codex {
  static home = join(root, 'codex');
  static run(args, how) {
    const [program, first] = /\.[cm]?js$/.test(given.codex) ? [process.execPath, [given.codex]] : [given.codex, []];
    return how([program, [...first, ...args], { env: { ...process.env, CODEX_HOME: Codex.home } }]);
  }

  /** Tells Codex of the servers as the guide has the user do it. */
  static async setUp(servers) {
    await mkdir(Codex.home, { recursive: true });
    const tell = (...args) => Codex.run(args, ([p, a, o]) => execFileSync(p, a, { ...o, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }));
    for (const [name, [command, ...args]] of Object.entries(servers)) tell('mcp', 'add', name, '--', command, ...args);
    return tell('--version').trim();
  }

  static async open() {
    const c = new Codex();
    [c.waiting, c.last] = [new Map(), 0];
    c.child = Codex.run(['app-server'], ([p, a, o]) => spawn(p, a, { ...o, cwd: root, stdio: ['pipe', 'pipe', 'ignore'] }));
    c.gone = new Promise((r) => c.child.once('close', r));
    c.gone.then(() => c.waiting.forEach((w) => w({ error: { message: 'Codex ended' } })));
    createInterface({ input: c.child.stdout }).on('line', (line) => {
      const m = JSON.parse(line);
      c.waiting.get(m.id)?.(m);
      c.waiting.delete(m.id);
    });
    await c.send('initialize', { clientInfo: { name: 'cad3d-scenario', title: 'cad3d-scenario', version: '1' } });
    c.child.stdin.write(`${JSON.stringify({ method: 'initialized' })}\n`);
    c.thread = (await c.send('thread/start', { cwd: root, ephemeral: true })).thread.id;
    return c;
  }

  async send(method, params) {
    const id = ++this.last;
    const m = await new Promise((done) => {
      this.waiting.set(id, done);
      this.child.stdin.write(`${JSON.stringify({ id, method, params })}\n`);
    });
    if (m.error) throw new Error(`${method}: ${m.error.message}`);
    return m.result;
  }

  /** One of its servers, with what a [`Client`] offers. */
  of(name) {
    const ask = (method, { name: tool, arguments: args }) => {
      assert.equal(method, 'tools/call');
      return this.send('mcpServer/tool/call', { threadId: this.thread, server: name, tool, arguments: args });
    };
    const c = Object.assign(Object.create(Client.prototype), { ask });
    // Its own `ask` hides the one that keeps what was said.
    return c;
  }

  async end() {
    this.child.stdin.end();
    const late = setTimeout(() => this.child.kill(), 5000);
    await this.gone;
    clearTimeout(late);
  }
}

const SERVERS = { cad3d: [server, '--data-dir', data], ...(given.lab && { machlab: [process.execPath, resolve(given.lab)] }) };
/** Whoever does the work in one session: what is made, changed, kept and packed goes through it. */
const sessions = {
  async client() {
    const cad = await Client.start(data, 'only-client');
    const lab = given.lab && (await Client.open(process.execPath, [resolve(given.lab)], 'only-client'));
    return agent(cad, lab, async () => {
      await cad.end();
      await lab?.end();
    });
  },
  async codex() {
    const c = await Codex.open();
    return agent(c.of('cad3d'), given.lab && c.of('machlab'), () => c.end());
  },
  hand,
};

/** The work through tools. */
function agent(cad, lab, end) {
  const look = (project) => cad.call('cad_open', { project });
  const packed = async (project, revision, contentHash) => (await cad.call('cad_export_verified', { project, revision, contentHash })).artifact.file;
  return {
    end,
    async make({ name, set }) {
      const made = await cad.call('cad_create_plate', { name, set });
      const origins = Object.values(made.fieldOrigins);
      assert.ok(origins.length === 13 && origins.every((o) => o === 'provided'), 'every figure was given');
      assert.equal((await cad.call('cad_preview', { project: made.project })).images.length, 2);
      return made.project;
    },
    /** That nothing is kept or packed before a person said yes; then the address for that person. */
    async held(project, code) {
      const { version, contentHash, revisions } = await look(project);
      const no = await cad.refused('cad_save_revision', { project, version, contentHash, name: 'Chưa ai duyệt' });
      assert.equal(no.code, code);
      assert.equal((await look(project)).revisions.length, revisions.length);
      return no.page;
    },
    async keep(project, name) {
      const { version, contentHash } = await look(project);
      const { revision } = await cad.call('cad_save_revision', { project, version, contentHash, name });
      return { revision, file: await packed(project, revision, contentHash) };
    },
    async find(name) {
      const { projects } = await cad.call('cad_list_projects');
      const { project } = projects.find((p) => p.name === name);
      assert.deepEqual((await look(project)).revisions.map((r) => [r.id, r.approval.state]), [['R1', 'approved']]);
      return project;
    },
    async thicken(project, to) {
      const { version } = await look(project);
      const p = await cad.call('cad_propose', { project, version, set: { 'plate.thickness': to }, unlock: ['thickness'], label: 'Đổi chiều dày' });
      const { changes } = await cad.call('cad_compare', { project, from: 'R1', proposal: p.proposal });
      assert.deepEqual([changes.changedFigures.map((f) => f.path), changes.movedHoles], [['plate.thickness'], []]);
      await cad.call('cad_apply', { project, proposal: p.proposal, version: p.baseVersion });
    },
    async wrong(project, set) {
      const before = await look(project);
      const p = await cad.call('cad_propose', { project, version: before.version, set, unlock: ['b_pattern'] });
      assert.equal((await look(project)).contentHash, before.contentHash, 'a proposal changed the project');
      return p.evaluation.findings.filter((f) => f.severity === 'geometry').flatMap((f) => f.holes);
    },
    async digits() {
      if (!lab) return null;
      const x = await talk(lab, 'lab_export_segment_trace', { digits: DIGITS });
      const { project } = await cad.call('cad_create_digit', { name: '808619' });
      const { trace } = await cad.call('cad_import_segment_trace', { json: x.text, sha256: x.sha256 });
      const masks = [];
      for (const i of DIGITS.keys()) masks.push((await cad.call('cad_digit_frame', { project, trace, sample: i + 1, stateOnly: true })).mask);
      const t = JSON.parse(x.text);
      t.masks[3] ^= 1;
      const bad = await talk(lab, 'lab_verify_segment_trace', { trace: t });
      return { masks, told: bad.ok, says: bad };
    },
  };
}

/** The work on the page, with nothing but a hand and an eye. */
async function hand(url) {
  const p = await browser.newPage({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  p.setDefaultTimeout(15_000);
  const still = () =>
    p.waitForFunction(() => {
      const says = (id) => document.getElementById(id)?.textContent ?? '';
      return document.querySelector('.headline')?.getAttribute('aria-busy') === 'false' && !/Đang|…/.test(says('export-state')) && !/Đang lưu|chưa lưu/.test(says('save'));
    });
  const type = async (path, v) => {
    const f = p.locator(`#inputs [data-path="${path}"]`);
    await f.fill(String(v).replace('.', ','));
    await f.press('Tab');
  };
  const id = () => new URL(p.url()).hash.slice(1);
  return {
    end: () => p.close(),
    async make({ name, set }) {
      await loads(() => p.goto(url));
      await p.locator('#begin-blank').click();
      await still();
      // One figure at a time, and each change is worked out before the next.
      for (const [path, v] of Object.entries(set)) await type(path, v);
      await still();
      await p.locator('#open-projects').click();
      await p.locator('#dialog').getByRole('button', { name: 'Đổi tên…' }).click();
      await p.locator('#ask-name').fill(name);
      await p.keyboard.press('Enter');
      await p.locator('#project-name', { hasText: name }).waitFor();
      await still();
      return id();
    },
    async held() {
      await p.locator('#keep').click();
      const to = p.locator('#to-approval');
      await to.waitFor();
      assert.equal(await p.locator('#ask-name').count(), 0, 'the page asks for a name before anybody approved');
      const at = await to.evaluate((e) => (e.href ? e.href : e.closest('a')?.href));
      await p.keyboard.press('Escape');
      return at ?? `${url}approve.html#project=${id()}`;
    },
    async keep(project, name) {
      await p.locator('.status.is-ok', { hasText: 'Duyệt số liệu' }).waitFor({ state: 'attached' });
      await still();
      await p.locator('#keep').click();
      await p.locator('#ask-name').fill(name);
      await p.keyboard.press('Enter');
      await p.locator('#dialog').waitFor({ state: 'hidden' });
      await still();
      await p.locator('#export').click();
      const [d] = await Promise.all([p.waitForEvent('download'), p.locator('#pack').click()]);
      const file = join(root, d.suggestedFilename());
      await d.saveAs(file);
      await p.keyboard.press('Escape');
      return { revision: /_(R\d+)/.exec(basename(file))[1], file };
    },
    async find(name) {
      await loads(() => p.goto(url));
      await still();
      await p.locator('#open-projects').click();
      await p.locator('.project-row', { hasText: name }).click();
      await p.locator('#project-name', { hasText: name }).waitFor();
      await p.keyboard.press('Escape');
      await still();
      return id();
    },
    async thicken(project, to) {
      await type('plate.thickness', to);
      await still();
    },
    async wrong(project, set) {
      for (const [path, v] of Object.entries(set)) await type(path, v);
      await still();
      const says = await p.locator('#results .finding.is-geometry').allInnerTexts();
      for (const _ of Object.keys(set)) {
        await p.locator('#undo').click();
        await still();
      }
      return says.flatMap((t) => t.match(/[AB]\.[NS][EW]/g) ?? []);
    },
    async digits() {
      if (!given.lab) return null;
      // Mạch Lab's own page hands the file over; its server writes the same one.
      const lab = await Client.open(process.execPath, [resolve(given.lab)], 'the-page-of-mach-lab');
      const x = await talk(lab, 'lab_export_segment_trace', { digits: DIGITS });
      await lab.end();
      await loads(() => p.goto(`${url}digit.html`));
      await p.locator('#begin-new').click();
      await p.locator('.headline[aria-busy="false"]').waitFor({ state: 'attached' });
      await p.locator('#trace-file').setInputFiles({ name: '808619.json', mimeType: 'application/json', buffer: Buffer.from(x.text) });
      const { traces } = await until(async () => {
        const all = await (await fetch(`${url}api/segment-traces`)).json();
        return all.traces.length > 0 && all;
      });
      const one = await (await fetch(`${url}api/segment-traces/${traces[0].id}`)).json();
      return { masks: one.content?.masks ?? one.masks, told: null };
    },
  };
}
async function until(what) {
  for (const end = Date.now() + 15_000; Date.now() < end; await new Promise((r) => setTimeout(r, 50))) {
    const got = await what();
    if (got) return got;
  }
  throw new Error('it did not come');
}

const report = { status: 'failed', way, model: 'none: the figures of the drawing are written in the scenario', drawing: drawing.name, system: `${platform()} ${release()}`, programs: {}, packages: {} };
for (const f of [server, studio]) report.programs[basename(f)] = sha256(await readFile(f));
const browser = await playwright().launch();
/** The person at the page of approval. Where the figures there are not the drawing's, they do not press. */
async function approve(address, set) {
  const page = await browser.newPage();
  page.setDefaultTimeout(15_000);
  try {
    await loads(() => page.goto(address));
    return await press(page, { expect: set, picture: given.picture ?? null });
  } finally {
    await page.close();
  }
}
let [open, on] = [null, null];
const begin = async () => {
  open = await app();
  on = await sessions[way](open.url);
};
const close = async () => {
  await on.end();
  await open.end();
  [open, on] = [null, null];
};
try {
  if (way === 'codex') report.codex = await Codex.setUp(SERVERS);
  step(`1. An empty folder and one way alone: ${way}${report.codex ? `, ${report.codex}` : ''}`);
  await begin();
  const project = await on.make(drawing);
  const first = await on.held(project, 'approval_required');

  step('2. A person approves the thirteen figures; R1 is kept and packed');
  await approve(first, drawing.set);
  const r1 = await on.keep(project, 'Theo bản vẽ');
  assert.equal(r1.revision, 'R1');
  const one = await readFile(r1.file);
  report.packages.R1 = await matches(r1.file, drawing.set);
  await writeFile(join(out, 'R1.zip'), one);

  step('3. Everything is closed. A new session finds the project, and only the thickness changes');
  await close();
  await begin();
  assert.equal(await on.find(drawing.name), project);
  await on.thicken(project, drawing.thicker);
  const second = await on.held(project, 'stale_approval');

  step('4. Approved anew; R2 is kept and packed, and R1 is what it was, to the byte');
  const thick = { ...drawing.set, 'plate.thickness': drawing.thicker };
  await approve(second, thick);
  const r2 = await on.keep(project, 'Đổi chiều dày');
  assert.equal(r2.revision, 'R2');
  report.packages.R2 = await matches(r2.file, thick);
  await writeFile(join(out, 'R2.zip'), await readFile(r2.file));
  assert.ok(one.equals(await readFile(r1.file)));

  if (drawing.clash) {
    step(`5. ${JSON.stringify(drawing.clash.set)}: ${drawing.clash.holes.join(' and ')} run into each other, and R2 stays`);
    assert.deepEqual((await on.wrong(project, drawing.clash.set)).toSorted(), drawing.clash.holes);
    report.clash = drawing.clash;
  }
  const stored = async () => JSON.parse(await readFile(join(data, 'projects', `${project}.json`), 'utf8'));
  const now = await stored();
  assert.deepEqual(now.project.revisions.map((r) => [r.id, r.contentHash]), Object.entries(report.packages).map(([id, p]) => [id, p.contentHash]));

  const digits = await on.digits();
  if (digits) {
    step(`6. 808619 from Mạch Lab${digits.told === null ? '' : ', and one bit of a copy turned over'}`);
    assert.deepEqual(digits.masks, MASKS);
    if (digits.told !== null) {
      assert.equal(digits.told, false, 'a bit was turned over and nobody noticed');
      assert.match(JSON.stringify(digits.says), /4/);
    }
    report.digits = { masks: digits.masks, oneBitTurned: digits.says ?? 'the page has no check of it: that is Mạch Lab’s' };
  } else {
    report.digits = 'not run: no --lab was given';
  }

  // Whoever changed the project says so in it: this way and the person's browser, and nobody else.
  report.by = [...new Set((await stored()).log.map((e) => e.by))].toSorted();
  assert.ok(report.by.length === (way === 'hand' ? 1 : 2) && report.by.includes('browser'), report.by.join());
  report.left = (await readdir(join(data, 'projects'))).length;
  await close();
  report.status = 'passed';
  step(`Everything held. By ${report.by.join(' and ')}; no model took part.${given.lab ? '' : ' The digits were not run: give --lab.'}`);
} catch (e) {
  report.fault = e.message;
  throw e;
} finally {
  await writeFile(join(out, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  await on?.end().catch(() => {});
  await open?.end();
  await browser.close();
  await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}
