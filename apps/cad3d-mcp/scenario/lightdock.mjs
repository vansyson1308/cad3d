// The LightDock scenario through MCP, with nothing but the built programs:
//
//   node apps/cad3d-mcp/scenario/lightdock.mjs [FOLDER]
//     [--trace FILE.json --sha256 HEX] [--before FILE.json --before-sha256 HEX]
//
// A lamp enclosure is made; its shell is cut from 80 to 70 mm and runs into the board, which the
// kernel measures; the board is moved and it is measured again; an opening that covers the plug is
// tried and left. The package is made and read back. Then a light trace is played on it: samples 1,
// 6 and 11, or those there are, from the server and, where Playwright is at hand, from the page.
// --trace is a file that Mạch Lab exported, and --sha256 what its report says of that file; --before
// is one made from the same samples by other firmware, laid beside it. Without them two fixtures are
// played, and every picture and the report say "Dữ liệu thử". Every figure expected is worked out here. What was said, the pictures, the package and the report of what
// stands for what go into FOLDER, `lightdock-out` without one.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { parseArgs } from 'node:util';

import { Client, studio } from './client.mjs';
import { ISO, SERVER, look as lit } from './led.mjs';
import { sha256, tag, transcript } from './record.mjs';

const one = { type: 'string' };
const { values: given, positionals } = parseArgs({
  allowPositionals: true,
  options: { trace: one, sha256: one, before: one, 'before-sha256': one },
});
const [out = 'lightdock-out'] = positionals;
if (given.before && !given.trace) throw new Error('--before needs --trace');
const golden = (name) => new URL(`../../lightdock/tests/contracts/light-trace-v1/${name}.json`, import.meta.url);
await mkdir(out, { recursive: true });
const dir = await mkdtemp(join(tmpdir(), 'lightdock-scenario-'));
const step = (text) => console.log(text);
const near = (a, b, within = 1e-6) => assert.ok(Math.abs(a - b) <= within, `${a} against ${b}`);
const put = (name, bytes) => writeFile(join(out, name), bytes);

/** How far two spans lie on each other. */
const overlap = ([a, b], [c, d]) => Math.max(0, Math.min(b, d) - Math.max(a, c));
const around = (mid, size) => [mid - size / 2, mid + size / 2];
/**
 * The room that the right wall takes of a block `wide` by `high` about (`y`, `z`) that spans `x`:
 * the wall is solid but for the opening, which is less than the block or passes it whole.
 */
function inWall({ shell, opening }, x, y, z, wide, high) {
  const deep = overlap(x, [shell.width / 2 - shell.wall, shell.width / 2]);
  const clear = overlap(around(y, wide), around(opening.y, opening.width)) * overlap(around(z, high), around(opening.z, opening.height));
  return deep * (wide * high - clear);
}
const failing = (e) => e.findings.filter((f) => f.severity !== 'caution');
const between = (e, a, b) => failing(e).find((f) => f.code === 'interference' && f.elements.includes(a) && f.elements.includes(b));

const client = await Client.start(dir, 'scenario', ['--exports-dir', join(dir, 'exports')]);
let browser = null;
try {
  step('1. The tools for docks and traces are told of');
  const can = await client.call('cad_capabilities');
  assert.deepEqual(can.lightTrace.tools, ['cad_import_light_trace', 'cad_light_frame']);

  step('2. A lamp of 80 × 50 mm: base, lid, board room, LED window, sensor hole, plug opening');
  const first = await client.call('cad_create_lightdock', { name: 'Đèn báo LightDock' });
  const { project } = first;
  assert.equal(first.status, 'meetsRules');
  const s1 = first.draft.spec;
  assert.deepEqual([s1.shell.width, s1.mount.x], [80, 14]);
  const save = (at, name) => client.call('cad_save_revision', { project, version: at.version, name, contentHash: at.contentHash });
  const r1 = await save(first, 'Vỏ 80 mm');
  const change = (at, set, label) => client.call('cad_propose', { project, version: at.version, set, label });
  const apply = (q) => client.call('cad_apply', { project, proposal: q.proposal, version: q.baseVersion });
  const look = async (name, more) => {
    const seen = await client.call('cad_preview', { project, ...more });
    for (const [i, p] of seen.pictures.entries()) {
      assert.equal(sha256(seen.images[i]), p.sha256);
      assert.equal(tag(seen.images[i], 'contentHash'), seen.contentHash);
      await put(`${name}-${p.view}.png`, seen.images[i]);
    }
    return seen;
  };

  step('3. The shell is cut to 70 mm, and its wall runs into the board');
  const small = await change(r1, { 'shell.width': 70 }, 'Thu vỏ còn 70 mm');
  assert.equal(small.status, 'breaksRules');
  const narrow = { ...s1, shell: { ...s1.shell, width: 70 } };
  const boardZ = s1.shell.floor + s1.mount.standoff + s1.board.height / 2;
  const boardIn = inWall(narrow, around(s1.mount.x, s1.board.length), s1.mount.y, boardZ, s1.board.width, s1.board.height);
  const clash = between(small.evaluation, 'base', 'board');
  assert.ok(boardIn > 1);
  near(clash.value, boardIn);
  const cut = { axis: 'z', at: s1.opening.z };
  await look('1-vuong', { proposal: small.proposal, views: ['top'], section: cut });
  const bad = await apply(small);
  const no = await client.refused('cad_export_verified', { project, revision: 'draft', contentHash: bad.contentHash });
  assert.equal(no.code, 'blocked');

  step('4. The board is moved 5 mm back: nothing shares room, by the same measuring');
  const moved = await change(bad, { 'mount.x': s1.mount.x - 5 }, 'Dời bo mạch vào 5 mm');
  assert.equal(moved.status, 'meetsRules');
  assert.deepEqual(failing(moved.evaluation), []);
  assert.ok(moved.evaluation.ways.every((w) => w.clear));
  const wall = moved.evaluation.gaps.find((g) => g.elements.includes('board'));
  near(wall.gapMm, 70 / 2 - s1.shell.wall - (s1.mount.x - 5 + s1.board.length / 2));
  await look('2-sua', { proposal: moved.proposal, views: ['top'], section: cut });
  const good = await apply(moved);

  step('5. An opening of 9 mm would cover the plug: tried, measured, not taken');
  const shut = await change(good, { 'opening.width': 9 }, 'Thử lỗ đầu cắm 9 mm');
  const s2 = good.draft.spec;
  const plugX = [s2.mount.x + s2.board.length / 2, s2.mount.x + s2.board.length / 2 + s2.plug.reach];
  const plugIn = inWall({ ...s2, opening: { ...s2.opening, width: 9 } }, plugX, s2.mount.y + s2.plug.y, s2.opening.z, s2.plug.width, s2.plug.height);
  assert.ok(plugIn > 1);
  near(between(shut.evaluation, 'base', 'plug').value, plugIn);
  assert.equal(shut.evaluation.ways.find((w) => w.id === 'plug_out').clear, false);
  await look('3-che-dau-cam', { proposal: shut.proposal, views: ['right'] });
  const still = await client.call('cad_open', { project });
  assert.deepEqual([still.version, still.contentHash], [good.version, good.contentHash]);

  step('6. R2 saved, packed, checked by the other program, and its STEP files read back');
  const r2 = await save(good, 'Vỏ 70 mm, bo mạch lùi 5 mm');
  assert.equal(r2.revision, 'R2');
  await look('4-R2', { revision: 'R2', views: ['iso', 'top'] });
  const args = { project, revision: 'R2', contentHash: r2.contentHash };
  const packed = await client.call('cad_export_verified', args);
  const zip = await readFile(packed.artifact.file);
  assert.equal(sha256(zip), packed.artifact.sha256);
  const checked = execFileSync(studio, ['verify', packed.artifact.file], { encoding: 'utf8' });
  assert.match(checked, /Gói LightDock nguyên vẹn/);

  step('7. The light traces are brought in');
  const bring = async (file, told) => {
    const text = await readFile(file, 'utf8');
    const code = sha256(Buffer.from(text));
    const t = await client.call('cad_import_light_trace', { json: text, sha256: told ?? code });
    assert.equal(t.sha256, code);
    return { ...t, about: { file: basename(String(file)), sha256: code, sha256Told: told ?? null, source: t.source, label: t.label } };
  };
  const trace = await bring(given.trace ?? golden('golden-40-60'), given.sha256);
  const test = trace.source === 'fixture';
  // A file of Mạch Lab's is never laid beside a fixture without being asked for.
  const other = !given.trace ? await bring(golden('golden-50-50')) : given.before ? await bring(given.before, given['before-sha256']) : null;
  if (other) assert.deepEqual(other.content.samples, trace.content.samples);

  step(`8. Samples 1, 6 and 11 are played${test ? ', labelled "Dữ liệu thử"' : ''}`);
  const before = await client.call('cad_open', { project });
  const count = trace.content.samples.length;
  const frames = [];
  for (const sample of [1, 6, 11].filter((n) => n <= count)) {
    const ask = { project, trace: trace.trace, sample, ...(other ? { compareWith: other.trace } : {}) };
    const f = await client.call('cad_light_frame', ask);
    const picture = `mau-${String(sample).padStart(2, '0')}.png`;
    await put(picture, f.images[0]);
    // The LED is as the file has it, whatever its thresholds would give.
    assert.equal(f.led.on, trace.content.outputs[sample - 1] === 1);
    assert.equal(f.contentHash, r2.contentHash);
    assert.equal(f.label, trace.label);
    if (other) assert.equal(f.comparedWith.frame.on, other.content.outputs[sample - 1] === 1);
    frames.push({
      sample,
      input: { signal: 'ADC0', element: f.sensor.element, reading: f.sensor.reading },
      output: { signal: 'PB5', element: f.led.element, value: trace.content.outputs[sample - 1], on: f.led.on },
      ...(other ? { before: { file: other.about.file, on: f.comparedWith.frame.on } } : {}),
      picture: { file: picture, sha256: sha256(f.images[0]) },
      page: f.page,
    });
  }
  // The LED seen in each picture is lit where the file says so, by its own pixels: 3 and 7 are the
  // same light, 51, and two thresholds tell them apart.
  for (const sample of [1, 3, 6, 7, 11].filter((n) => n <= count)) {
    const f = await client.call('cad_light_frame', { project, trace: trace.trace, sample });
    assert.equal(lit(f.images[0], good.draft.spec, ISO, SERVER), trace.content.outputs[sample - 1] === 1, `the LED drawn at sample ${sample}`);
  }

  step('9. The same samples on the page');
  const seen = await onThePage(frames, trace);

  step('10. Playing it changed no project, no revision and no STEP file');
  const after = await client.call('cad_open', { project });
  assert.deepEqual([after.version, after.contentHash, after.revisions], [before.version, before.contentHash, before.revisions]);
  assert.equal((await client.call('cad_export_verified', args)).artifact.sha256, packed.artifact.sha256);

  const report = {
    format: 'lightdock.mapping@1',
    dock: { project: after.name, revision: 'R2', contentHash: r2.contentHash, packageSha256: packed.artifact.sha256 },
    trace: {
      ...trace.about,
      firmware: test ? 'none: a hand-written fixture' : 'as the file says; the hashes name it and prove nothing',
      ...Object.fromEntries(['engineSha256', 'elfSha256', 'boardSha256', 'onBelow', 'offAtOrAbove'].map((k) => [k, trace.content[k]])),
      samples: count,
      changes: trace.changes,
    },
    ...(other ? { before: { ...other.about, elfSha256: other.content.elfSha256, onBelow: other.content.onBelow, offAtOrAbove: other.content.offAtOrAbove, changes: other.changes } } : {}),
    mapping: [
      { signal: 'PB5', element: 'status_led', shows: 'outputs[sample − 1], as the file has it' },
      { signal: 'ADC0', element: 'light_sensor', shows: 'samples[sample − 1], on the scale 0–100, not the ADC’s own' },
    ],
    clashes: [
      { change: 'shell.width 80 → 70', elements: clash.elements, measuredMm3: clash.value, expectedMm3: boardIn },
      { change: 'opening.width 14 → 9', elements: ['base', 'plug'], measuredMm3: between(shut.evaluation, 'base', 'plug').value, expectedMm3: plugIn },
    ],
    frames: frames.map(({ page, ...f }) => ({ ...f, page: page.replace(/^.*#/, 'dock.html#') })),
    page: seen,
    notes: trace.notes,
  };
  await put('report.json', `${JSON.stringify(report, null, 2)}\n`);
  await put('goi-R2.zip', zip);
  await put('verify.txt', checked.replaceAll(dir, '<data>'));
  await put('transcript.jsonl', transcript(client.said, dir));
  console.log(`\nEverything held. ${test ? 'The trace is a fixture: no firmware made it. ' : ''}What was said, the pictures, the package and report.json are in ${out}`);
} finally {
  await browser?.close();
  await client.end().catch(() => {});
  await rm(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}

/** Opens the page at each sample and keeps a picture of it, or says why it was not done. */
async function onThePage(frames, trace) {
  let chromium = null;
  for (const from of [import.meta.url, new URL('../../plate-studio/', import.meta.url).href]) {
    try {
      ({ chromium } = createRequire(from)('playwright'));
      break;
    } catch {
      // Looked for in the next place.
    }
  }
  if (!chromium) {
    console.log('   left out: Playwright is not installed here');
    return { opened: false, why: 'Playwright is not installed' };
  }
  browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const faults = [];
  page.on('pageerror', (e) => faults.push(e.message));
  page.setDefaultTimeout(10_000);
  const pictures = [];
  for (const f of frames) {
    await page.goto(f.page);
    await page.locator('.headline[aria-busy="false"]').waitFor();
    const state = f.output.on ? 'BẬT' : 'TẮT';
    await page.waitForFunction(([n, s]) => {
      const now = document.getElementById('trace-now').textContent;
      return now.startsWith(`Mẫu ${n}/`) && now.endsWith(s);
    }, [f.sample, state]);
    await page.locator('.solid-labels', { hasText: `PB5 ${state}` }).waitFor();
    assert.equal(await page.locator('#trace-label').textContent(), trace.label);
    const file = `trang-mau-${String(f.sample).padStart(2, '0')}.png`;
    await put(file, await page.screenshot());
    pictures.push(file);
  }
  assert.deepEqual(faults, []);
  return { opened: true, pictures };
}
