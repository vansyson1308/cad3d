// Two MCP servers at once: Mạch Lab's runs the firmware, this one shows what its LED did.
//
//   node apps/cad3d-mcp/scenario/labwired.mjs <labwired-core>/apps/machlab/mcp/server.mjs [FOLDER]
//     [--references FOLDER]
//
// Both are the real programs, each a process of its own that speaks over its standard streams. Two
// firmwares meet the same eleven readings; what each made is brought in as Mạch Lab wrote it and
// played on a dock, in the server's pictures and on the page. Every state is held against figures
// written out here, and every picture against its own pixels (see `led.mjs`). Then what must fail is
// tried: files that were changed, the wrong dock, samples there are not, and pictures that do not
// say what the figures beside them say.
//
// It passes only whole. Without either program, without a browser, or with a stand-in for Mạch Lab,
// it ends with another code than 0: nothing is ever skipped. It is no part of this project's CI,
// as it needs a checkout of the other one. The report, the pictures and what was said go into
// FOLDER, `labwired-out` without one. With --references the four pictures of reference are written
// there anew, to be looked at by a person before they are kept, and nothing is reported.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, realpathSync, statSync } from 'node:fs';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { Client, server, studio } from './client.mjs';
import { Reference } from './led.mjs';
import { sha256, tag, transcript } from './record.mjs';
import { bare, dragged, photographed, settled } from './stage.mjs';

const SAMPLES = [80, 49, 51, 48, 52, 20, 51, 49, 52, 48, 80];
// By hand. One threshold at 50: lit below it, so every change of side is a change of the LED. Two,
// lit below 40 and dark from 60: only 20 lights it and only the last 80 puts it out.
const PRESETS = [
  { on: 50, off: 50, want: [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0], changes: [2, 3, 4, 5, 6, 7, 8, 9, 10, 11] },
  { on: 40, off: 60, want: [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0], changes: [6, 11] },
];
const DIFFER = SAMPLES.map((_, i) => i + 1).filter((n) => PRESETS[0].want[n - 1] !== PRESETS[1].want[n - 1]);
const HASH = /^[a-f0-9]{64}$/;
const ROOM = { width: 1440, height: 900 };

const { values: given, positionals } = parseArgs({ allowPositionals: true, options: { references: { type: 'string' } } });
const [labPath, out = 'labwired-out'] = positionals;
if (!labPath) {
  console.error('say where Mạch Lab’s server is: <labwired-core>/apps/machlab/mcp/server.mjs');
  process.exit(2);
}
const here = fileURLToPath(new URL('../../../', import.meta.url));

const begun = performance.now();
const step = (text) => console.log(`${((performance.now() - begun) / 1000).toFixed(1).padStart(5)} s  ${text}`);
const put = (name, bytes) => writeFile(join(out, name), bytes);
/** What a checkout stands at, and whether anything in it was changed. */
function standing(folder) {
  const git = (...args) => execFileSync('git', args, { cwd: folder, encoding: 'utf8' }).trim();
  return { sha: git('rev-parse', 'HEAD'), unchanged: git('status', '--porcelain') === '' };
}
/** That `run` is refused, and with which code. */
async function refused(run, code) {
  const e = await run().then(() => null, (x) => x);
  assert.ok(e, `nothing refused what should be: ${code}`);
  assert.equal(e.code, code, e.message);
  return { refused: e.code, says: e.message };
}

const report = { status: 'failed', scope: 'A simulated ATmega328P and nominal solids. Nothing here is a real board, a real LED, a time, or a proof of fit' };
let [lab, cad, browser, dir] = [];
const faults = [];
await mkdir(out, { recursive: true });
try {
  step('1. Both programs are there, and the one is Mạch Lab’s own');
  assert.ok(server && existsSync(server) && existsSync(studio), 'cad3d-mcp and plate-studio are not built beside each other');
  assert.ok(existsSync(labPath), `there is no server at ${labPath}`);
  const chromium = playwright();
  const labServer = realpathSync(labPath);
  const machlab = resolve(dirname(labServer), '..');
  dir = await mkdtemp(join(tmpdir(), 'labwired-scenario-'));
  lab = await Client.open(process.execPath, [labServer], 'cad3d-labwired', { cwd: dirname(labServer) });
  cad = await Client.start(join(dir, 'data'), 'cad3d-labwired', ['--exports-dir', join(dir, 'exports')]);
  const say = (tool, args) => talk(lab, tool, args);
  const [mine, theirs] = [await cad.call('cad_capabilities'), await say('lab_capabilities')];
  assert.deepEqual([mine.lightTrace.schema, mine.lightTrace.version], ['hsa.light-trace', 1]);
  assert.deepEqual(theirs.contracts.find((c) => c.schema === 'hsa.light-trace')?.version, 1);
  // A stand-in could say anything: the engine and the firmware it names are held against its files.
  const engine = sha256(readFileSync(join(machlab, 'engine', 'labwired_wasm_bg.wasm')));
  assert.equal(theirs.engine.sha256, engine, 'the engine told of is not the one on disk');
  const firmware = new Map(readdirSync(join(machlab, 'firmware', 'prebuilt')).filter((f) => f.endsWith('.elf')).map((f) => [sha256(readFileSync(join(machlab, 'firmware', 'prebuilt', f))), f]));

  report.pair = {
    cad3d: { ...standing(here), server: cad.about.serverInfo, protocol: cad.about.protocolVersion, kernel: mine.kernel, 'cad3d-mcp': fileOf(server), 'plate-studio': fileOf(studio) },
    labwired: { ...standing(machlab), server: lab.about.serverInfo, protocol: lab.about.protocolVersion, engine: { commit: theirs.engine.commit, sha256: engine } },
  };
  report.on = { node: process.version, platform: `${process.platform} ${process.arch}`, browser: null, date: new Date().toISOString() };

  step('2. A dock, kept as R1 and packed');
  const first = await cad.call('cad_create_lightdock', { name: 'LightDock và Mạch Lab' });
  const { project } = first;
  assert.equal(first.status, 'meetsRules');
  const { spec } = first.draft;
  const r1 = await cad.call('cad_save_revision', { project, version: first.version, name: 'Trước khi phát trace', contentHash: first.contentHash });
  const pack = { project, revision: r1.revision, contentHash: r1.contentHash };
  const packed = await cad.call('cad_export_verified', pack);
  const stands = async () => {
    const d = await cad.call('cad_open', { project });
    return { version: d.version, contentHash: d.contentHash, revisions: d.revisions.length, packageSha256: (await cad.call('cad_export_verified', pack)).artifact.sha256 };
  };
  report.project = { id: project, before: await stands() };
  assert.equal(report.project.before.packageSha256, packed.artifact.sha256);
  // Another dock, to be taken for the first by mistake.
  const other = await cad.call('cad_create_lightdock', { name: 'Vỏ khác' });

  step('3. Two firmwares meet the same eleven readings, and the files are Mạch Lab’s word for word');
  const { presets } = await say('lab_list_presets');
  const runs = [];
  for (const p of PRESETS) {
    const preset = presets.find((x) => x.onBelow === p.on && x.offAtOrAbove === p.off);
    assert.ok(preset, `no firmware lights below ${p.on} and goes dark from ${p.off}`);
    assert.ok(firmware.has(preset.elfSha256), 'the firmware told of is not among the files');
    const run = await say('lab_run_light', { preset: preset.id, samples: SAMPLES });
    assert.deepEqual([run.samples, run.outputs, run.changesAt], [SAMPLES, p.want, p.changes]);
    const x = await say('lab_export_trace', { preset: preset.id, samples: SAMPLES });
    assert.equal(sha256(Buffer.from(x.text)), x.sha256);
    const t = JSON.parse(x.text);
    assert.deepEqual([t.schema, t.version, t.source, t.outputs, t.samples], ['hsa.light-trace', 1, 'labwired-wasm', p.want, SAMPLES]);
    for (const k of ['engineSha256', 'elfSha256', 'boardSha256']) assert.match(t[k], HASH);
    assert.deepEqual([t.engineSha256, t.elfSha256, t.boardSha256], [engine, preset.elfSha256, theirs.boardSha256]);
    assert.deepEqual([t.engineSha256, t.elfSha256], [run.engineSha256, run.preset.elfSha256]);
    assert.equal((await say('lab_verify_trace', { trace: t })).status, 'match');
    const kept = await cad.call('cad_import_light_trace', { json: x.text, sha256: x.sha256 });
    assert.deepEqual([kept.sha256, kept.content.outputs, kept.label], [x.sha256, p.want, 'Phát lại mô phỏng firmware']);
    await put(`light-${p.on}-${p.off}.json`, x.text);
    runs.push({ ...p, preset: preset.id, elf: firmware.get(preset.elfSha256), text: x.text, sha256: x.sha256, file: t, trace: kept.trace });
  }
  const [fifty, wide] = runs;
  report.traces = runs.map((r) => ({ preset: r.preset, elf: r.elf, elfSha256: r.file.elfSha256, engineSha256: r.file.engineSha256, boardSha256: r.file.boardSha256, traceSha256: r.sha256, trace: r.trace, outputs: r.want, changesAt: r.changes }));
  report.differAt = DIFFER;

  const ask = (r, sample, more = {}) => cad.call('cad_light_frame', { project, trace: r.trace, sample, ...more });
  if (given.references) {
    step('   The pictures of reference are written anew');
    await mkdir(given.references, { recursive: true });
    const p = await openPage(chromium, (await ask(wide, 6)).page);
    for (const [name, sample] of [['dark', 1], ['lit', 6]]) {
      await writeFile(join(given.references, `mcp-${name}.png`), (await ask(wide, sample)).images[0]);
      await writeFile(join(given.references, `page-${name}.png`), await photographed(p, sample));
    }
    report.status = 'references written';
  } else {
    const looks = { mcp: await Reference.kept('mcp', spec), page: await Reference.kept('page', spec) };

    step('4. Twenty-two states and twenty-two pictures from the server');
    report.reads = [];
    for (const r of runs) {
      for (const sample of SAMPLES.keys().map((i) => i + 1)) {
        const f = await ask(r, sample, { stateOnly: true });
        held(f, r, sample);
        assert.equal(f.images.length, 0);
        const drawn = await ask(r, sample);
        held(drawn, r, sample);
        const [png] = drawn.images;
        assert.equal(tag(png, 'contentHash'), r1.contentHash);
        const seen = shown(looks.mcp, png, r, sample);
        const picture = `mcp-${r.on}-${r.off}-mau-${String(sample).padStart(2, '0')}.png`;
        await put(picture, png);
        report.reads.push({ preset: r.preset, sample, light: f.sensor.reading, expected: r.want[sample - 1], stateOnly: Number(f.led.on), picture: { file: picture, sha256: sha256(png), ...seen } });
      }
    }
    assert.equal(report.reads.length, 22);

    step('5. The same on the page, sample by sample');
    const p = await openPage(chromium, (await ask(wide, 1)).page);
    report.on.browser = `Chromium ${browser.version()}`;
    report.pageReads = [];
    for (const r of runs) {
      await p.locator('#trace-after').selectOption(r.trace);
      for (const sample of SAMPLES.keys().map((i) => i + 1)) {
        const png = await photographed(p, sample);
        const state = r.want[sample - 1] ? 'BẬT' : 'TẮT';
        assert.match(await p.locator('#trace-now').textContent(), new RegExp(`^Mẫu ${sample}/11 • ánh sáng ${SAMPLES[sample - 1]} • .*${state}$`));
        const seen = shown(looks.page, png, r, sample);
        const picture = `trang-${r.on}-${r.off}-mau-${String(sample).padStart(2, '0')}.png`;
        await put(picture, png);
        report.pageReads.push({ preset: r.preset, sample, expected: r.want[sample - 1], picture: { file: picture, sha256: sha256(png), ...seen } });
      }
    }
    await p.locator('#trace-before').selectOption(fifty.trace);
    await p.locator('#trace-sample').fill('7');
    await put('trang-mau-07-so-sanh.png', await p.screenshot());

    step('6. Played, sought, and dragged fast from 1 to 11 to 7 while old answers come late');
    await p.locator('#trace-after').selectOption(wide.trace);
    report.dragged = await dragged(p, async () => {
      // Three asked for at once: each answer is of its own sample.
      const three = await Promise.all([1, 11, 7].map((n) => ask(wide, n)));
      three.forEach((f, i) => shown(looks.mcp, held(f, wide, [1, 11, 7][i]).images[0], wide, [1, 11, 7][i]));
      // A third firmware's trace comes in, so the page asks for the list of traces anew.
      const third = presets.find((x) => x.onBelow === 30 && x.offAtOrAbove === 70);
      const x = await say('lab_export_trace', { preset: third.id, samples: SAMPLES });
      await cad.call('cad_import_light_trace', { json: x.text, sha256: x.sha256 });
    });
    assert.equal(await p.locator('#trace-after option').count(), 4, 'the late answer never came to the page');
    assert.match(report.dragged.shows.says, /^Mẫu 7\/11 • ánh sáng 51 • .*BẬT$/);
    assert.match(report.dragged.shows.label, /PB5 BẬT/);
    report.dragged.seen = shown(looks.page, await bare(p), wide, 7);
    await p.locator('#trace-play').click();
    await p.waitForFunction(() => document.getElementById('trace-now').textContent.startsWith('Mẫu 11/11'), null, { timeout: 20_000 });

    step('7. What must be refused is, and what only the firmware can tell is left to it');
    const turned = structuredClone(wide.file);
    turned.outputs[6] ^= 1;
    const forged = JSON.stringify(turned);
    const bring = (json, code) => () => cad.call('cad_import_light_trace', { json, sha256: code });
    const has = async () => (await fetch(new URL('api/traces', (await ask(wide, 1)).page))).json().then((l) => l.traces.length);
    const before = await has();
    report.refusals = {
      'checksum of another file': await refused(bring(wide.text, fifty.sha256), 'traceAltered'),
      'sample 7 turned over, the checksum as it was': await refused(bring(forged, wide.sha256), 'traceAltered'),
      'a project there is not': await refused(() => cad.call('cad_light_frame', { project: 'd-000000000000', trace: wide.trace, sample: 7 }), 'notFound'),
      'a trace there is not': await refused(() => cad.call('cad_light_frame', { project, trace: 't-0000000000000000', sample: 7 }), 'traceNotFound'),
      'sample 0': await refused(() => ask(wide, 0), 'noSample'),
      'sample 12 of 11': await refused(() => ask(wide, 12), 'noSample'),
    };
    assert.equal(await has(), before, 'a file that was refused was kept');
    // The file is whole and keeps the contract, so it is taken, and shown as it is. That no firmware
    // did this only running the firmware again can tell.
    const lie = await cad.call('cad_import_light_trace', { json: forged, sha256: sha256(Buffer.from(forged)) });
    const lied = await ask(lie, 7);
    assert.equal(lied.led.on, false);
    const verdict = await say('lab_verify_trace', { trace: turned });
    assert.deepEqual([verdict.ok, verdict.status], [false, 'mismatch']);
    report.forged = {
      what: 'outputs[6] of the 40/60 trace turned over and the checksum worked out anew',
      cad3d: 'taken: the checksum says that the file came whole, not who made it',
      shownAtSample7: lied.led.on,
      labwired: verdict,
    };
    assert.throws(() => held(lied, wide, 7), 'the check did not see a forged trace');

    step('8. The check itself: each stand-in below must be caught');
    const [f3, f7] = [await ask(wide, 3), await ask(wide, 7)];
    const doubles = {
      'the LED painted lit whatever the sample, all else true': () => shown(looks.mcp, looks.mcp.repainted(f3.images[0], 'lit'), wide, 3),
      'the LED painted dark whatever the sample, all else true': () => shown(looks.mcp, looks.mcp.repainted(f7.images[0], 'dark'), wide, 7),
      'the picture of sample 3 with the state of sample 7': () => shown(looks.mcp, f3.images[0], held(f7, wide, 7) && wide, 7),
      'the answer to the sample before': () => held(f3, wide, 4),
      'the answer of the other firmware': () => held(f7, { ...fifty }, 7),
    };
    const wrongDock = await cad.call('cad_light_frame', { project: other.project, trace: wide.trace, sample: 7, stateOnly: true });
    doubles['the same sample on another dock'] = () => held(wrongDock, wide, 7);
    report.doubles = {};
    for (const [what, run] of Object.entries(doubles)) {
      let caught = null;
      try {
        run();
      } catch (e) {
        caught = e.message.split('\n')[0];
      }
      assert.ok(caught, `not caught: ${what}`);
      report.doubles[what] = `caught: ${caught}`;
    }
    // The same on the page: a card that paints the LED one colour, under words that are right.
    await p.locator('#trace-after').selectOption(wide.trace);
    const stuck = looks.page.repainted(await photographed(p, 7), 'dark');
    assert.throws(() => shown(looks.page, stuck, wide, 7));
    report.doubles['the page’s LED painted dark under a right “BẬT”'] = 'caught';

    step('9. None of it changed the dock, its revisions or its package');
    report.project.after = await stands();
    assert.deepEqual(report.project.after, report.project.before);
    assert.deepEqual(faults, []);
    report.status = 'passed';
  }

  /** That an answer is of this dock, this trace and this sample, with the LED as the file has it. */
  function held(f, r, sample) {
    assert.equal(f.project, project, 'of another project');
    assert.equal(f.contentHash, r1.contentHash, 'of another shape');
    assert.equal(f.trace.trace, r.trace, 'of another trace');
    assert.equal(f.frame.sample, sample, 'of another sample');
    assert.deepEqual([f.sensor.element, f.sensor.reading], ['light_sensor', SAMPLES[sample - 1]]);
    assert.deepEqual([f.led.element, f.led.on], ['status_led', r.want[sample - 1] === 1], `the LED at sample ${sample}`);
    return f;
  }
} catch (e) {
  report.error = e.stack.replaceAll(here, '<cad3d>/');
  console.error(e.stack);
  process.exitCode = 1;
} finally {
  await browser?.close();
  await lab?.end().catch(() => {});
  await cad?.end().catch(() => {});
  if (!given.references) {
    report.again = ['git -C <labwired-core> checkout <sha> && see apps/machlab/README.md and mcp/README.md there', 'cargo build --release --locked -p cad3d-mcp -p plate-studio   # in apps/', 'node apps/cad3d-mcp/scenario/labwired.mjs <labwired-core>/apps/machlab/mcp/server.mjs <folder>'];
    await put('report.json', `${JSON.stringify(report, null, 2)}\n`);
    if (cad) await put('cad3d.jsonl', transcript(cad.said, dir));
    if (lab) await put('labwired.jsonl', transcript(lab.said, resolve(dirname(realpathSync(labPath)), '..')));
  }
  if (dir) await rm(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}
console.log(report.status === 'passed' ? `\nEverything held, with both real servers. The report and the pictures are in ${out}` : `\n${report.status}`);

/** What Mạch Lab's server says: its errors are words alone. */
async function talk(client, name, args = {}) {
  const r = await client.ask('tools/call', { name, arguments: args });
  const text = r.content?.[0]?.text ?? '';
  if (r.isError) throw new Error(`${name}: ${text}`);
  return r.structuredContent ?? JSON.parse(text);
}

function fileOf(path) {
  const { size, mtime } = statSync(path);
  return { sha256: sha256(readFileSync(path)), size, built: mtime.toISOString() };
}

/** Whether the picture shows what the firmware did at `sample`: what was seen in it. */
function shown(look, png, r, sample) {
  const seen = look.read(png);
  assert.equal(seen.lit, r.want[sample - 1] === 1, `the LED is drawn ${seen.lit ? 'lit' : 'dark'} at sample ${sample}: ${seen.colour}`);
  return seen;
}

function playwright() {
  for (const from of [import.meta.url, new URL('../../plate-studio/', import.meta.url).href]) {
    try {
      return createRequire(from)('playwright').chromium;
    } catch {
      // Looked for in the next place.
    }
  }
  throw new Error('Playwright is not at hand: the page would go unseen');
}

async function openPage(chromium, url) {
  browser ??= await chromium.launch();
  const p = await browser.newPage({ viewport: ROOM, deviceScaleFactor: 1 });
  p.on('pageerror', (e) => faults.push(e.message));
  p.setDefaultTimeout(15_000);
  await p.goto(url);
  await settled(p);
  return p;
}
