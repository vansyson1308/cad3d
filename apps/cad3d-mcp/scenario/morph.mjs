// Two MCP servers at once for the seven-segment digit: Mạch Lab's runs the firmware, this one turns
// the bars by the levels its seven pins were read at.
//
//   node apps/cad3d-mcp/scenario/morph.mjs <labwired-core>/apps/machlab/mcp/server.mjs [FOLDER] [DIGITS]
//
// Both are the real programs, each a process of its own that speaks over its standard streams. The
// digits go up, down, and stand twice at 8; what the firmware made of them is brought in as Mạch
// Lab wrote it and played on a digit, in the server's pictures and on the page. Every mask is held
// against figures written out here, and every picture is read bar by bar from its own pixels (see
// `bars.mjs`). DIGITS, as someone at the page would type them, go the same way and are told of apart:
// 8,0,8,6,1,9 without any. Then bars are run into each other on purpose, and what must fail is tried.
//
// It passes only whole. Without either program, without a browser, or with a stand-in for Mạch Lab,
// it ends with another code than 0: nothing is ever skipped. It is no part of this project's CI, as
// it needs a checkout of the other one. The report, the pictures and what was said go into FOLDER,
// `morph-out` without one.

import assert from 'node:assert/strict';
import { existsSync, realpathSync } from 'node:fs';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { NAMES, repainted, seen } from './bars.mjs';
import { Client, server, studio } from './client.mjs';
import { fileOf, loads, own, playwright, refused, standing, talk } from './pair.mjs';
import { sha256, tag, transcript } from './record.mjs';
import { bare, dragged, photographed, settled } from './stage.mjs';

// By hand, from the contract: bit 0 is the bar at the top, then clockwise, and bit 6 the middle.
const RUNS = [
  { name: 'len', digits: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0], masks: [63, 6, 91, 79, 102, 109, 125, 7, 127, 111, 63] },
  { name: 'xuong', digits: [0, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0], masks: [63, 111, 127, 7, 125, 109, 102, 79, 91, 6, 63] },
  { name: 'hai-so-8', digits: [1, 8, 8, 1], masks: [6, 127, 127, 6] },
];
const SHAPES = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111];
/** What comes in while the page is busy. */
const LATE = [2, 0, 2, 6];
const READS = RUNS.reduce((n, r) => n + r.digits.length, 0);
const HASH = /^[a-f0-9]{64}$/;
const bits = (mask) => NAMES.map((_, k) => Math.floor(mask / 2 ** k) % 2 === 1);
const letters = (mask) => NAMES.filter((_, k) => bits(mask)[k]).join('');

const [labPath, out = 'morph-out', wanted = '8,0,8,6,1,9'] = process.argv.slice(2);
if (!labPath) {
  console.error('say where Mạch Lab’s server is: <labwired-core>/apps/machlab/mcp/server.mjs');
  process.exit(2);
}
if (!/^\d(,\d)+$/.test(wanted) || [...RUNS.map((r) => r.digits), LATE].some((d) => d.join() === wanted)) {
  console.error('the digits are two or more of 0 to 9 with commas between, and none of the sequences tried anyway');
  process.exit(2);
}
const TYPED = { name: 'tu-nhap', digits: wanted.split(',').map(Number) };
TYPED.masks = TYPED.digits.map((d) => SHAPES[d]);
const here = fileURLToPath(new URL('../../../', import.meta.url));
const begun = performance.now();
const step = (text) => console.log(`${((performance.now() - begun) / 1000).toFixed(1).padStart(5)} s  ${text}`);
const put = (name, bytes) => writeFile(join(out, name), bytes);
const file = (r, sample, from) => `${from}-${r.name}-mau-${String(sample).padStart(2, '0')}.png`;

const report = { status: 'failed', scope: 'A simulated ATmega328P and nominal solids. No motor, no magnet, no real board: nothing here is a time, a force, or a proof that a digit can be made' };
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
  dir = await mkdtemp(join(tmpdir(), 'morph-scenario-'));
  lab = await Client.open(process.execPath, [labServer], 'cad3d-morph', { cwd: dirname(labServer) });
  cad = await Client.start(join(dir, 'data'), 'cad3d-morph');
  const say = (tool, args) => talk(lab, tool, args);
  const [mine, theirs] = [await cad.call('cad_capabilities'), await say('lab_capabilities')];
  assert.deepEqual([mine.segmentTrace.schema, mine.segmentTrace.version], ['hsa.segment-trace', 1]);
  const theirContract = theirs.contracts.find((c) => c.schema === 'hsa.segment-trace');
  assert.deepEqual([theirContract?.version, theirContract?.produces], [1, true]);
  const { engine, firmware } = own(machlab, theirs.engine.sha256, 'morph-one/firmware/prebuilt');
  assert.ok(firmware.has(theirs.digit.elfSha256), 'the firmware told of is not among the files');
  report.pair = {
    cad3d: { ...standing(here), server: cad.about.serverInfo, protocol: cad.about.protocolVersion, kernel: mine.kernel, 'cad3d-mcp': fileOf(server), 'plate-studio': fileOf(studio) },
    labwired: { ...standing(machlab), server: lab.about.serverInfo, protocol: lab.about.protocolVersion, engine: { commit: theirs.engine.commit, sha256: engine }, elf: firmware.get(theirs.digit.elfSha256) },
  };
  report.on = { node: process.version, platform: `${process.platform} ${process.arch}`, browser: null, date: new Date().toISOString() };

  step('2. A digit of seven bars and a tray');
  const first = await cad.call('cad_create_digit', { name: 'MORPH ONE và Mạch Lab' });
  const { project } = first;
  assert.equal(first.status, 'meetsRules');
  const { spec } = first.draft;
  const stands = async () => {
    const d = await cad.call('cad_open', { project });
    return { version: d.version, contentHash: d.contentHash };
  };
  report.project = { id: project, before: await stands() };
  const { contentHash } = report.project.before;
  assert.equal(contentHash, first.contentHash);

  step('3. The firmware runs the digits, and the files are Mạch Lab’s word for word');
  const brought = async (r) => {
    const ran = await say('lab_run_digit', { digits: r.digits });
    assert.deepEqual([ran.digits, ran.masks], [r.digits, r.masks], 'the pins were read otherwise');
    const x = await say('lab_export_segment_trace', { digits: r.digits });
    assert.equal(sha256(Buffer.from(x.text)), x.sha256);
    const t = JSON.parse(x.text);
    assert.deepEqual([t.schema, t.version, t.source, t.digits, t.masks], ['hsa.segment-trace', 1, 'labwired-wasm', r.digits, r.masks]);
    for (const k of ['engineSha256', 'elfSha256', 'boardSha256']) assert.match(t[k], HASH);
    assert.deepEqual([t.engineSha256, t.elfSha256, t.boardSha256], [engine, theirs.digit.elfSha256, theirs.boardSha256]);
    const verdict = await say('lab_verify_segment_trace', { trace: t });
    assert.deepEqual([verdict.ok, verdict.status], [true, 'match']);
    const kept = await cad.call('cad_import_segment_trace', { json: x.text, sha256: x.sha256 });
    assert.deepEqual([kept.sha256, kept.content.masks, kept.label], [x.sha256, r.masks, 'Phát lại mô phỏng firmware']);
    await put(`segment-${r.name}.json`, x.text);
    return { ...r, text: x.text, sha256: x.sha256, file: t, trace: kept.trace };
  };
  const runs = [];
  for (const r of RUNS) runs.push(await brought(r));
  const [up, , eights] = runs;
  const typed = await brought(TYPED);
  const about = (r) => ({ name: r.name, digits: r.digits, masks: r.masks, traceSha256: r.sha256, trace: r.trace, engineSha256: r.file.engineSha256, elfSha256: r.file.elfSha256, boardSha256: r.file.boardSha256 });
  report.traces = runs.map(about);
  const ask = (r, sample, more = {}) => cad.call('cad_digit_frame', { project, trace: r.trace, sample, ...more });

  step(`4. ${READS} states and ${READS} pictures from the server, each read bar by bar`);
  const asked = async (r) => {
    const reads = [];
    for (const sample of r.digits.keys().map((i) => i + 1)) {
      const f = held(await ask(r, sample, { stateOnly: true }), r, sample);
      assert.equal(f.images.length, 0);
      const drawn = held(await ask(r, sample), r, sample);
      const [png] = drawn.images;
      assert.equal(tag(png, 'contentHash'), contentHash);
      const look = shown(png, r, sample);
      await put(file(r, sample, 'mcp'), png);
      reads.push({ run: r.name, sample, digit: r.digits[sample - 1], expected: r.masks[sample - 1], stateOnly: f.mask, seen: look.mask, bars: letters(look.mask), picture: file(r, sample, 'mcp'), sha256: sha256(png) });
    }
    return reads;
  };
  report.reads = [];
  for (const r of runs) report.reads.push(...(await asked(r)));
  assert.equal(report.reads.length, READS);

  step('5. The same on the page, sample by sample');
  browser = await chromium.launch();
  report.on.browser = `Chromium ${browser.version()}`;
  const p = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  p.on('pageerror', (e) => faults.push(e.message));
  p.setDefaultTimeout(15_000);
  const { page } = await ask(up, 1);
  await loads(() => p.goto(page));
  await settled(p);
  assert.equal(await p.locator('#trace-label').textContent(), 'Phát lại mô phỏng firmware');
  const looked = async (r) => {
    const reads = [];
    await p.locator('#trace-after').selectOption(r.trace);
    for (const sample of r.digits.keys().map((i) => i + 1)) {
      const png = await photographed(p, sample);
      const mask = r.masks[sample - 1];
      assert.equal(await p.locator('#trace-now').textContent(), `Mẫu ${sample}/${r.digits.length} • gửi số ${r.digits[sample - 1]} • mặt nạ ${mask} • sáng ${letters(mask)}`);
      const look = shown(png, r, sample);
      await put(file(r, sample, 'trang'), png);
      reads.push({ run: r.name, sample, expected: mask, seen: look.mask, picture: file(r, sample, 'trang'), sha256: sha256(png) });
    }
    return reads;
  };
  report.pageReads = [];
  for (const r of runs) report.pageReads.push(...(await looked(r)));
  assert.equal(report.pageReads.length, READS);

  step(`   and ${wanted} as typed by hand, both ways`);
  report.typed = { ...about(typed), reads: await asked(typed), pageReads: await looked(typed) };

  step('6. Stopped on the way, played to the end, and dragged fast while old answers come late');
  await p.locator('#trace-after').selectOption(up.trace);
  await p.locator('#trace-sample').fill('9');
  await p.locator('#turn').fill('90');
  await p.locator('#pose-now', { hasText: 'Mẫu 9, lật 90°: không thanh nào chiếm chỗ' }).waitFor();
  await p.locator('#look-iso').click();
  await put('trang-lat-90.png', await p.screenshot());
  await p.locator('#look-top').click();
  report.dragged = await dragged(p, async () => {
    // Three asked for at once: each answer is of its own sample.
    const three = await Promise.all([1, 11, 7].map((n) => ask(up, n)));
    three.forEach((f, i) => shown(held(f, up, [1, 11, 7][i]).images[0], up, [1, 11, 7][i]));
    // Another trace comes in, so the page asks for the list of traces anew.
    const x = await say('lab_export_segment_trace', { digits: LATE });
    await cad.call('cad_import_segment_trace', { json: x.text, sha256: x.sha256 });
  }, '**/api/segment-traces');
  assert.equal(await p.locator('#trace-after option').count(), 6, 'the late answer never came to the page');
  shown(await bare(p), up, 7);
  await p.locator('#trace-after').selectOption(eights.trace);
  await p.locator('#trace-play').click();
  await p.waitForFunction(() => document.getElementById('trace-now').textContent.startsWith('Mẫu 4/4') && document.getElementById('turn').value === '180' && document.getElementById('trace-play').textContent === 'Phát lại', null, { timeout: 20_000 });
  shown(await bare(p), eights, 4);

  step('7. Bars run into each other on purpose, and are put right');
  const tried = async (gap) => {
    const q = await cad.call('cad_propose', { project, version: report.project.before.version, set: { 'bar.gap': gap } });
    const f = await ask(up, 9, { proposal: q.proposal, turn: 90 });
    await put(`va-cham-khe-${gap}.png`, f.images[0]);
    return { gap, status: q.status, met: f.met.map(({ a, b, sharedMm3 }) => ({ a, b, sharedMm3 })) };
  };
  const [struck, clear] = [await tried(2), await tried(3.5)];
  // The room two points turned on edge share has a closed form, worked out beside the tests of
  // `morph-one`: 2/3 mm³ at these figures.
  assert.deepEqual([struck.status, struck.met.map((m) => m.a + m.b)], ['breaksRules', ['de', 'eg', 'fg']]);
  for (const m of struck.met) assert.ok(Math.abs(m.sharedMm3 - 2 / 3) < 1e-6);
  assert.deepEqual([clear.status, clear.met], ['meetsRules', []]);
  report.collision = { sample: 9, turn: 90, struck, clear, notProven: 'The angles tried lie 5° apart. That none meets at them does not by itself prove the way between.' };

  step('8. What must be refused is, and what only the firmware can tell is left to it');
  const turned = structuredClone(up.file);
  turned.masks[6] ^= 64;
  const forged = JSON.stringify(turned);
  const bring = (json, code) => () => cad.call('cad_import_segment_trace', { json, sha256: code });
  const has = async () => (await fetch(new URL('api/segment-traces', p.url()))).json().then((l) => l.traces.length);
  const before = await has();
  report.refusals = {
    'checksum of another file': await refused(bring(up.text, eights.sha256), 'traceAltered'),
    'one bar turned over, the checksum as it was': await refused(bring(forged, up.sha256), 'traceAltered'),
    'a project there is not': await refused(() => cad.call('cad_digit_frame', { project: 'm-000000000000', trace: up.trace, sample: 7 }), 'notFound'),
    'a trace there is not': await refused(() => cad.call('cad_digit_frame', { project, trace: 's-0000000000000000', sample: 7 }), 'traceNotFound'),
    'sample 0': await refused(() => ask(up, 0), 'noSample'),
    'sample 12 of 11': await refused(() => ask(up, 12), 'noSample'),
  };
  assert.equal(await has(), before, 'a file that was refused was kept');
  // The file is whole and keeps the contract, so it is taken, and shown as it is: 6 was sent, and
  // the bar in the middle is dark. That no firmware did this only running it again can tell.
  const lie = await cad.call('cad_import_segment_trace', { json: forged, sha256: sha256(Buffer.from(forged)) });
  assert.deepEqual(lie.unlikeDigits, [7]);
  const lied = await ask(lie, 7);
  assert.deepEqual([lied.frame.digit, lied.mask, lied.segments], [6, 125 - 64, bits(125 - 64)]);
  const lying = seen(lied.images[0], spec);
  assert.equal(lying.mask, 125 - 64, 'the bars were drawn from the digit and not from the mask');
  await put('mat-na-khac-chu-so.png', lied.images[0]);
  await p.locator(`#trace-after option[value="${lie.trace}"]`).waitFor({ state: 'attached' });
  await p.locator('#trace-after').selectOption(lie.trace);
  assert.equal(seen(await photographed(p, 7), spec).mask, 125 - 64);
  assert.match(await p.locator('#odd').textContent(), /Mặt nạ 61 khác hình quen thuộc của số 6/);
  await put('trang-mat-na-khac-chu-so.png', await p.screenshot());
  const verdict = await say('lab_verify_segment_trace', { trace: turned });
  assert.deepEqual([verdict.ok, verdict.status, verdict.firstMismatch], [false, 'mismatch', 7]);
  report.forged = {
    what: 'the middle bar of sample 7 turned over and the checksum worked out anew',
    cad3d: 'taken, and shown with a warning: the checksum says that the file came whole, not who made it',
    seen: lying.mask,
    labwired: verdict,
  };

  step('9. The check itself: each stand-in below must be caught');
  const [f8, f9] = [await ask(up, 8), await ask(up, 9)];
  const all = {
    'every bar painted light whatever the mask, all else true': () => shown(repainted(f8.images[0], spec, 127), up, 8),
    'every bar painted dark whatever the mask, all else true': () => shown(repainted(f9.images[0], spec, 0), up, 9),
    'the picture of sample 8 with the state of sample 9': () => shown(f8.images[0], held(f9, up, 9) && up, 9),
    'the bars drawn in the order g to a': () => shown(repainted(f8.images[0], spec, 112), up, 8),
    'the answer to the sample before': () => held(f8, up, 9),
    'the answer of the other trace': () => held(f9, eights, 3),
    'a trace that says otherwise than the firmware': () => held(lied, up, 7),
    'the picture of that trace': () => shown(lied.images[0], up, 7),
  };
  report.doubles = {};
  for (const [what, run] of Object.entries(all)) {
    let caught = null;
    try {
      run();
    } catch (e) {
      caught = e.message.split('\n')[0];
    }
    assert.ok(caught, `not caught: ${what}`);
    report.doubles[what] = `caught: ${caught}`;
  }

  step('10. None of it changed the digit');
  report.project.after = await stands();
  assert.deepEqual(report.project.after, report.project.before);
  assert.deepEqual(faults, []);
  report.status = 'passed';

  /** That an answer is of this digit, this trace and this sample, with the bars as the file has them. */
  function held(f, r, sample) {
    assert.equal(f.project, project, 'of another project');
    assert.equal(f.contentHash, contentHash, 'of another shape');
    assert.equal(f.trace.trace, r.trace, 'of another trace');
    assert.deepEqual([f.frame.sample, f.frame.digit], [sample, r.digits[sample - 1]], 'of another sample');
    assert.deepEqual([f.mask, f.segments], [r.masks[sample - 1], bits(r.masks[sample - 1])], `the bars at sample ${sample}`);
    return f;
  }
  /** That the picture shows what the firmware did at `sample`: what was seen in it. */
  function shown(png, r, sample) {
    const look = seen(png, spec);
    assert.equal(look.mask, r.masks[sample - 1], `the bars drawn at sample ${sample} are ${letters(look.mask)}`);
    return look;
  }
} catch (e) {
  report.error = e.stack.replaceAll(here, '<cad3d>/');
  console.error(e.stack);
  process.exitCode = 1;
} finally {
  await browser?.close();
  await lab?.end().catch(() => {});
  await cad?.end().catch(() => {});
  report.again = ['git -C <labwired-core> checkout <sha> && see apps/machlab/README.md and mcp/README.md there', 'cargo build --release --locked -p cad3d-mcp -p plate-studio   # in apps/', 'node apps/cad3d-mcp/scenario/morph.mjs <labwired-core>/apps/machlab/mcp/server.mjs <folder> [digits]'];
  await put('report.json', `${JSON.stringify(report, null, 2)}\n`);
  if (cad) await put('cad3d.jsonl', transcript(cad.said, dir));
  if (lab) await put('labwired.jsonl', transcript(lab.said, resolve(dirname(realpathSync(labPath)), '..')));
  if (dir) await rm(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}
console.log(report.status === 'passed' ? `\nEverything held, with both real servers. The report and the pictures are in ${out}` : `\n${report.status}`);
