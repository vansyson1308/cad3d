// The light exercise once more, for what version 5 left open: that every series starts from dark, that bytes
// and lengths are the same at each step, that a trace without its last sample is found out, that a picture of
// another session is not taken, and samples 2 and 4 on the page itself.
//
//   node light.mjs --setup FILE.json --out FOLDER
//
// The setup is that of `review5/firmware.mjs`, with the folder of the unpacked package as `payload`. The result
// is `light.json`, exit code as for the other parts. The firmware runs in the simulator of Mạch Lab; nothing
// here measures a circuit.

import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

import { browserOf, drawsWith, watchDrawing } from '../connect/browser.mjs';
import { Checks, exitCode } from '../connect/checks.mjs';
import { SERIES, byRule } from '../connect/light.mjs';
import { trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { changes, contents, same, sha256 } from '../connect/store.mjs';
import { stillRunning } from '../connect/wire.mjs';
import { shownAgain } from '../review/recovery.mjs';
import { Front, storeIn } from '../review4/front.mjs';
import { settled, told } from '../scenario/stage.mjs';
import { CASES } from './cases.mjs';
import { stale } from './evidence.mjs';
import { fault } from './trouble.mjs';

const { values: given } = parseArgs({ options: { setup: { type: 'string' }, out: { type: 'string' } } });
if (!given.setup || !given.out) {
  console.error('node light.mjs --setup FILE.json --out FOLDER');
  process.exit(2);
}
const setup = JSON.parse(readFileSync(given.setup, 'utf8'));
const trial = trialFolder(setup.temp);
const c = new Checks('light', redactor({ '<thử>': trial.root, '<tạm>': setup.temp, '<ứng dụng>': setup.app, ...setup.named }));
const what = (id) => CASES.find((x) => x.id === id).what;
const check = (id, run) => c.check(id, what(id), run);
const facts = {};
const FIRMWARE = ['app', 'lab', 'apps', 'machlab', 'firmware', 'prebuilt'];
const [LEVELS, BORDER] = SERIES;

const listOf = (root) => JSON.parse(readFileSync(join(root, ...FIRMWARE, 'manifest.json'), 'utf8')).presets.find((p) => p.onPct === 40 && p.offPct === 60 && p.sense === 0);
const preset = listOf(setup.app);
const run = async (f, samples) => {
  const e = await f.call('lab_export_trace', { preset: preset.id, samples });
  assert.equal(sha256(Buffer.from(e.text)), e.sha256, 'the digest is not of the text');
  return { ...e, bytes: Buffer.byteLength(e.text), trace: JSON.parse(e.text) };
};
const session = async (f) => (await f.call('cad_capabilities')).workbench.run;

const data = trial.at('Kho A');
let [f, other, browser] = [];
try {
  f = await Front.open(setup, 'ánh sáng', { data });
  await f.tools();

  await check('G01', () => {
    const [here, there] = [setup.payload, setup.app].map((root) => readFileSync(join(root, ...FIRMWARE, preset.file)));
    assert.deepEqual([here.length, sha256(here)], [there.length, sha256(there)], 'the installed firmware is not the one of the payload');
    assert.equal(sha256(here), preset.sha256);
    facts.elf = { file: [...FIRMWARE, preset.file].join('/'), bytes: here.length, sha256: sha256(here) };
    return facts.elf;
  });

  let levels = null;
  let border = null;
  await check('G02', async () => {
    const rows = [];
    const series = async (samples, outputs) => {
      const e = await run(f, samples);
      assert.deepEqual(outputs, byRule(samples), 'the table of these checks is not the rule');
      rows.push({ samples, outputs: e.trace.outputs });
      if (JSON.stringify(e.trace.outputs) !== JSON.stringify(outputs)) throw fault('NOT_RESET', JSON.stringify(rows));
      return e;
    };
    // Each series between the two ends with the lamp lit. One that starts inside the gap then tells: from dark
    // it stays dark, and a lamp left on by the one before would stay on.
    levels = await series(LEVELS.samples, LEVELS.outputs);
    await series([80, 51, 20], [0, 0, 1]);
    await series([50, 59, 41], [0, 0, 0]);
    await series([10], [1]);
    border = await series(BORDER.samples, BORDER.outputs);
    await series([39, 40], [1, 1]);
    const again = await series(LEVELS.samples, LEVELS.outputs);
    assert.equal(again.text, levels.text, 'the same series after others gives other bytes');
    return rows;
  });
  if (!levels || !border) throw new Error('without the two traces of the firmware there is nothing more to be tried');

  const store = storeIn(data);
  const dock = await f.call('cad_create_lightdock', { name: 'Đèn đối chứng' });
  const kept = {};
  await check('G03', async () => {
    const rows = [];
    for (const [name, e, { samples, outputs }] of [['levels', levels, LEVELS], ['border', border, BORDER]]) {
      const v = await f.call('lab_verify_trace', { trace: e.trace });
      assert.deepEqual([v.ok, v.status, v.outputs], [true, 'match', outputs]);
      const before = contents(store);
      const t = await f.call('cad_import_light_trace', { json: e.text, sha256: e.sha256 });
      const added = changes(before, contents(store)).added;
      assert.equal(added.length, 1, added.join(', '));
      const file = readFileSync(join(store, added[0]));
      assert.ok(file.equals(Buffer.from(e.text)), 'the file in the store is not the text of the firmware');
      const lamp = [];
      for (const k of samples.keys()) lamp.push(Number((await f.call('cad_light_frame', { project: dock.project, trace: t.trace, sample: k + 1, stateOnly: true })).led.on));
      const lengths = [e.trace.samples, e.trace.outputs, v.outputs, t.content.samples, t.content.outputs, lamp].map((x) => x.length);
      assert.deepEqual(new Set(lengths), new Set([samples.length]), lengths.join(', '));
      assert.deepEqual([e.trace.samples, t.content.samples], [samples, samples]);
      assert.deepEqual([e.trace.outputs, t.content.outputs, lamp], [outputs, outputs, outputs]);
      kept[name] = t;
      rows.push({ samples, outputs, lamp, length: samples.length, exported: { bytes: e.bytes, sha256: e.sha256 }, stored: { bytes: file.length, sha256: sha256(file) } });
    }
    facts.rows = rows;
    return rows;
  });

  await check('G04', async () => {
    const before = contents(store);
    const rows = [];
    const { text } = levels;
    const cut = (keys) => {
      const t = structuredClone(levels.trace);
      for (const k of keys) t[k].pop();
      return t;
    };
    // One list shorter than the other is no trace at all.
    for (const keys of [['outputs'], ['samples']]) {
      const v = await f.call('lab_verify_trace', { trace: cut(keys) }).catch((e) => ({ ok: false, status: e.code }));
      assert.notEqual(v.ok, true, `${keys}: ${v.status}`);
      const r = await f.refused('cad_import_light_trace', { json: JSON.stringify(cut(keys)) });
      rows.push({ missing: `mẫu cuối của ${keys}`, lab: v.status, cad: r.code });
    }
    // Both shorter alike are a whole trace, of four samples: what it says is true. It is not the one that was
    // asked for, which the digest finds and the length does, and its rule alone never would.
    const four = cut(['samples', 'outputs']);
    const v = await f.call('lab_verify_trace', { trace: four });
    assert.deepEqual([v.ok, v.outputs.length], [true, 4], 'four right samples are not a wrong trace');
    const r = await f.refused('cad_import_light_trace', { json: text.replace(JSON.stringify(levels.trace.samples), JSON.stringify(four.samples)).replace(JSON.stringify(levels.trace.outputs), JSON.stringify(four.outputs)), sha256: levels.sha256 });
    rows.push({ missing: 'mẫu cuối của cả hai, giữ mã băm cũ', lab: `${v.status}, ${v.outputs.length} mẫu`, cad: r.code });
    // A file that was cut off in the middle of being copied.
    const end = await f.refused('cad_import_light_trace', { json: text.slice(0, text.trimEnd().length - 1), sha256: levels.sha256 });
    rows.push({ missing: 'chữ cuối của tệp', cad: end.code });
    assert.ok(same(changes(before, contents(store))), 'a refused trace has left something');
    const beyond = await f.refused('cad_light_frame', { project: dock.project, trace: kept.levels.trace, sample: LEVELS.samples.length + 1 });
    rows.push({ asked: 'mẫu 6 của dãy 5 mẫu', cad: beyond.code });
    return rows;
  });

  await check('G05', async () => {
    const reading = async (g, project, trace, sample) => {
      const x = await g.call('cad_light_frame', { project, trace: trace.trace, sample, stateOnly: true });
      return { session: await session(g), project, contentHash: x.contentHash, traceSha256: trace.sha256, sample };
    };
    const first = await reading(f, dock.project, kept.levels, 4);
    const rows = { same: stale(first, await reading(f, dock.project, kept.levels, 4)) };
    rows.otherSample = stale(first, await reading(f, dock.project, kept.levels, 2));
    rows.otherTrace = stale(first, await reading(f, dock.project, kept.border, 4));
    // Another store, with a lamp of the same shape and the same trace: only the session tells them apart.
    other = await Front.open(setup, 'phiên khác', { data: trial.at('Kho B') });
    const twin = await other.call('cad_create_lightdock', { name: 'Đèn đối chứng' });
    const taken = await other.call('cad_import_light_trace', { json: levels.text, sha256: levels.sha256 });
    const theirs = await reading(other, twin.project, taken, 4);
    assert.deepEqual([theirs.contentHash, theirs.traceSha256, theirs.sample], [first.contentHash, first.traceSha256, first.sample], 'the two are not alike, and so the trap is none');
    rows.otherSession = stale(first, theirs);
    // The same store, closed and opened again: the project is what it was, and the session is another.
    await f.close();
    f = await Front.open(setup, 'mở lại', { data });
    rows.openedAgain = stale(first, await reading(f, dock.project, kept.levels, 4));
    const { version, draft } = await f.call('cad_open', { project: dock.project });
    const now = await reading(f, dock.project, kept.levels, 4);
    const q = await f.call('cad_propose', { project: dock.project, version, set: { 'shell.width': draft.spec.shell.width - 2 } });
    await f.call('cad_apply', { project: dock.project, proposal: q.proposal, version });
    rows.changedSince = stale(now, await reading(f, dock.project, kept.levels, 4));
    rows.half = stale({ ...now, session: null }, now);
    assert.deepEqual(rows, { same: null, otherSample: 'OTHER_SAMPLE', otherTrace: 'OTHER_TRACE', otherSession: 'OTHER_SESSION', openedAgain: 'OTHER_SESSION', changedSince: 'OLD_CONTENT', half: 'NOT_WHOLE' });
    return rows;
  });

  if (!setup.playwright) c.leave('G06', what('G06'), 'NOT_RUN', 'cần --playwright');
  else
    await check('G06', async () => {
      browser = await browserOf(setup.playwright, setup.browser);
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const p = await context.newPage();
      p.setDefaultTimeout(20_000);
      await watchDrawing(p);
      const { draft } = await f.call('cad_open', { project: dock.project });
      const byHand = await f.call('cad_import_light_trace', { json: readFileSync(new URL('../connect/fixtures/light-51-twice.json', import.meta.url), 'utf8') });
      const rows = [];
      for (const [name, trace] of [['firmware', kept.levels], ['viết tay', byHand]]) {
        const { page: address, contentHash } = await f.call('cad_light_frame', { project: dock.project, trace: trace.trace, sample: 1, stateOnly: true });
        await p.goto(address);
        // The page says by itself when what it shows is what it was asked for.
        await settled(p);
        const readyMs = await p.evaluate(() => Math.round(performance.now()));
        facts.drawsWith ??= await drawsWith(p);
        for (const [sample, on] of [[2, false], [4, true]]) {
          await p.locator('#trace-sample').fill(String(sample));
          const got = await shownAgain(p, draft.spec, { sample, on });
          // The address of the page follows a moment after the picture, so that a hand on the slider does not
          // write it at every step. It has to come to say the same.
          await p.waitForFunction((k) => new URLSearchParams(location.hash.slice(1)).get('sample') === k, String(sample));
          const t = await told(p);
          assert.deepEqual([t.slider, t.address], [String(sample), String(sample)]);
          assert.ok(t.says.startsWith(`Mẫu ${sample}/5`) && /51/.test(t.says), t.says);
          if (name === 'firmware') writeFileSync(join(given.out, `khung-nhin-mau-${sample}.png`), got.png);
          rows.push({ trace: name, sample, level: 51, lamp: on, readyMs, pictureMs: await p.evaluate(() => Math.round(performance.now())), says: t.says, png: sha256(got.png), contentHash });
        }
        const label = (await p.locator('#trace-label').textContent()).trim();
        const words = await p.locator('body').innerText();
        // The figures and the pictures are the same: what tells them apart is only what the page says of them.
        const fixture = name !== 'firmware';
        if ((label === 'Dữ liệu thử') !== fixture || /không do firmware tạo ra/.test(words) !== fixture || /Phát lại một lần mô phỏng firmware/.test(words) === fixture) throw fault('SAID_TOO_MUCH', `${name}: ${label}`);
        rows.at(-1).label = label;
      }
      assert.ok(rows.every((r) => r.pictureMs > r.readyMs));
      await context.close();
      return { browser: `${browser.browserType().name()} ${browser.version()}`, rows };
    });
} catch (e) {
  await c.check('G00', 'Bài chạy được tới cuối', () => {
    throw e;
  });
} finally {
  await browser?.close();
  for (const x of [f, other]) if (x && !x.ended) await x.close().catch(() => {});
  for (const w of stillRunning()) await w.kill();
}
let left;
try {
  left = await trial.nothingLeft();
} catch (e) {
  left = e.message;
  await c.check('G09', 'Không tiến trình nào còn lại', () => {
    throw fault('ORPHAN', e.message);
  });
}
trial.remove();
const report = c.report({ way: setup.name ?? null, runtime: setup.runtime ?? null, facts, left, note: 'Firmware chạy trong bộ mô phỏng của Mạch Lab, không phải trên bo thật. Không có phép đo phần cứng nào ở đây.' });
writeFileSync(join(given.out, 'light.json'), `${JSON.stringify(report, null, 2)}\n`);
console.log(report.status);
process.exitCode = exitCode(report.status);
