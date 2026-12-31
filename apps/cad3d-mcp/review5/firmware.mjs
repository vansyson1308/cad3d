// The light exercise from the firmware in A's own package to the picture: which file runs, what it gives,
// that the CAD side has it byte for byte, and what the model shows of it. The page checks W01 to W04 of
// versions 3 and 4 use a trace that was written by hand and says so; nothing here does.
//
//   node firmware.mjs --setup FILE.json --out FOLDER
//
// What is right is worked out in `connect/light.mjs`, from the rule and by a table, on this side alone. The
// result is `firmware.json`, exit code as for the other parts.

import assert from 'node:assert/strict';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { parseArgs } from 'node:util';

import { browserOf, drawsWith, watchDrawing } from '../connect/browser.mjs';
import { Checks, exitCode } from '../connect/checks.mjs';
import { SERIES, agrees, byRule } from '../connect/light.mjs';
import { trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { changes, contents, copyTree, same, sha256 } from '../connect/store.mjs';
import { Wire, stillRunning } from '../connect/wire.mjs';
import { shownAgain } from '../review/recovery.mjs';
import { Front, storeIn } from '../review4/front.mjs';
import { ISO, SERVER, look } from '../scenario/led.mjs';
import { settled } from '../scenario/stage.mjs';
import { CASES, NEEDS } from './cases.mjs';
import { fault } from './trouble.mjs';

const { values: given } = parseArgs({ options: { setup: { type: 'string' }, out: { type: 'string' } } });
if (!given.setup || !given.out) {
  console.error('node firmware.mjs --setup FILE.json --out FOLDER');
  process.exit(2);
}
const setup = JSON.parse(readFileSync(given.setup, 'utf8'));
const trial = trialFolder(setup.temp);
const c = new Checks('firmware', redactor({ '<thử>': trial.root, '<tạm>': setup.temp, '<ứng dụng>': setup.app, ...setup.named }));
const what = (id) => CASES.find((x) => x.id === id).what;
const check = (id, run) => c.check(id, what(id), run);
const facts = {};
const LAB = ['app', 'lab', 'apps', 'machlab'];
const labIn = (app) => join(app, ...LAB);
const [LEVELS, BORDER] = SERIES;

/** The ELF of the exercise as it lies in the installed app, held against every list that names it. */
function elfOf() {
  const list = JSON.parse(readFileSync(join(labIn(setup.app), 'firmware', 'prebuilt', 'manifest.json'), 'utf8'));
  const one = list.presets.find((p) => p.onPct === 40 && p.offPct === 60 && p.sense === 0);
  if (!one) throw fault('NOT_THE_PACKAGE', 'the package has no firmware 40/60');
  const path = join(labIn(setup.app), 'firmware', 'prebuilt', one.file);
  const bytes = readFileSync(path);
  return { preset: one.id, listed: one.sha256, name: [...LAB, 'firmware', 'prebuilt', one.file].join('/'), path, bytes, sha256: sha256(bytes) };
}
const sums = () => new Map(readFileSync(join(setup.app, 'SHA256SUMS'), 'utf8').split(/\r?\n/).filter(Boolean).map((l) => [l.slice(66), l.slice(0, 64)]));

const run = async (f, samples) => {
  const e = await f.call('lab_export_trace', { preset: elf.preset, samples });
  assert.equal(sha256(Buffer.from(e.text)), e.sha256, 'the digest is not of the text');
  return { ...e, trace: JSON.parse(e.text) };
};
const verify = (f, trace) => f.call('lab_verify_trace', { trace });
const flip = (hex, bit = 0) => (Number.parseInt(hex[0], 16) ^ (1 << bit)).toString(16) + hex.slice(1);

const elf = elfOf();
const data = trial.at('Kho A');
const store = storeIn(data);
let [f, other, browser] = [];
let made = null;
try {
  f = await Front.open(setup, 'firmware', { data });
  await f.tools();

  await check('E01', () => {
    const all = sums();
    assert.equal(all.get(elf.name), elf.sha256, 'SHA256SUMS of the installed app');
    assert.equal(setup.kit.sums[`ung-dung/${elf.name}`], elf.sha256, 'SHA256SUMS of the package');
    assert.equal(elf.listed, elf.sha256, 'the list of the firmware');
    // The head of an ELF file: its mark, 32 bits, low byte first, and the number that was given to AVR.
    assert.deepEqual([...elf.bytes.subarray(0, 6)], [0x7f, 0x45, 0x4c, 0x46, 1, 1]);
    assert.equal(elf.bytes.readUInt16LE(18), 83, 'e_machine');
    const wasm = 'app/lab/apps/machlab/engine/labwired_wasm_bg.wasm';
    const engine = sha256(readFileSync(join(setup.app, ...wasm.split('/'))));
    assert.equal(all.get(wasm), engine);
    facts.elf = { file: elf.name, bytes: elf.bytes.length, sha256: elf.sha256, preset: elf.preset };
    facts.engine = { file: wasm, sha256: engine };
    return facts.elf;
  });

  await check('E02', async () => {
    const rows = [];
    made = {};
    other = await Front.open(setup, 'máy chủ thứ hai', { data: trial.at('Kho B') });
    for (const [name, { samples, outputs }] of [['levels', LEVELS], ['border', BORDER]]) {
      const e = await run(f, samples);
      const t = e.trace;
      assert.deepEqual([t.elfSha256, t.engineSha256, t.source], [elf.sha256, facts.engine?.sha256, 'labwired-wasm']);
      assert.deepEqual([t.onBelow, t.offAtOrAbove, t.samples], [40, 60, samples]);
      assert.deepEqual(outputs, byRule(samples), 'the table of these checks is not the rule');
      if (JSON.stringify(t.outputs) !== JSON.stringify(outputs)) throw fault('TRACE_DIFFERS', JSON.stringify({ samples, right: outputs, got: t.outputs }));
      const again = await run(other, samples);
      assert.equal(again.text, e.text, 'another server gives other bytes');
      made[name] = e;
      rows.push({ samples, outputs: t.outputs, sha256: e.sha256, bytes: Buffer.byteLength(e.text) });
    }
    facts.traces = rows;
    return rows;
  });
  if (!made?.levels || !made?.border) throw new Error('without a trace of the firmware there is nothing more to be tried');

  await check('E03', async () => {
    const rows = [];
    for (const e of Object.values(made)) {
      const v = await verify(f, e.trace);
      assert.deepEqual([v.ok, v.status, v.outputs], [true, 'match', e.trace.outputs]);
      rows.push({ status: v.status, samples: v.outputs.length });
    }
    return rows;
  });

  const dock = await f.call('cad_create_lightdock', { name: 'Đèn của firmware' });
  const taken = {};
  await check('E04', async () => {
    const before = contents(store);
    for (const [name, e] of Object.entries(made)) {
      const t = await f.call('cad_import_light_trace', { json: e.text, sha256: e.sha256 });
      assert.deepEqual([t.sha256, t.source], [e.sha256, 'labwired-wasm']);
      agrees(t.content);
      taken[name] = t;
    }
    const added = changes(before, contents(store)).added;
    assert.equal(added.length, 2, added.join(', '));
    const kept = added.map((p) => readFileSync(join(store, p)));
    for (const e of Object.values(made)) assert.ok(kept.some((b) => b.equals(Buffer.from(e.text))), 'the file in the store is not the text of the firmware');
    return added.map((p, k) => ({ bytes: kept[k].length, sha256: sha256(kept[k]) }));
  });

  const frame = (name, sample, more = {}) => f.call('cad_light_frame', { project: dock.project, trace: taken[name].trace, sample, ...more });
  const lit = (x, spec) => look(x.images[0], spec, ISO, SERVER);
  await check('E05', async () => {
    assert.deepEqual([made.levels.trace.samples[1], made.levels.trace.samples[3]], [51, 51]);
    const [two, four] = [await frame('levels', 2), await frame('levels', 4)];
    assert.deepEqual([two.led.on, four.led.on], [false, true]);
    // The level is the same and so is the design. That the two pictures differ would tell nothing, for the
    // number of the sample is written on them: the lamp itself is read, from the pixels in which it is seen.
    assert.equal(two.contentHash, four.contentHash);
    assert.deepEqual([two, four].map((x) => lit(x, dock.draft.spec)), [false, true], 'the pixels of the lamp');
    const [a, b] = [two, four].map((x) => sha256(x.images[0]));
    writeFileSync(join(given.out, 'mau-2-muc-51-tat.png'), two.images[0]);
    writeFileSync(join(given.out, 'mau-4-muc-51-sang.png'), four.images[0]);
    return { level: 51, sample2: { on: false, png: a }, sample4: { on: true, png: b }, contentHash: two.contentHash };
  });
  await check('E06', async () => {
    const lamp = [];
    const seen = [];
    for (const k of BORDER.samples.keys()) {
      const x = await frame('border', k + 1);
      lamp.push(Number(x.led.on));
      seen.push(Number(lit(x, dock.draft.spec)));
    }
    assert.equal(lamp.length, 7);
    if (JSON.stringify(lamp) !== '[0,0,1,1,1,0,0]') throw fault('TRACE_DIFFERS', JSON.stringify(lamp));
    assert.deepEqual(seen, lamp, 'the pixels of the lamp');
    return { samples: BORDER.samples, outputs: made.border.trace.outputs, lamp, seen };
  });

  await check('E07', async () => {
    const rows = [];
    const e = made.levels;
    const spoiled = (change) => {
      const t = structuredClone(e.trace);
      change(t);
      return t;
    };
    const say = async (name, t, want) => {
      const v = await verify(f, t);
      rows.push({ spoiled: name, ok: v.ok, status: v.status, firstMismatch: v.firstMismatch ?? null });
      assert.equal(v.status, want, name);
      return v;
    };
    // One bit each: in what the lamp does, in the light, in the name of the firmware and of the engine.
    const one = await say('đầu ra của mẫu 4', spoiled((t) => (t.outputs[3] ^= 1)), 'mismatch');
    assert.equal(one.firstMismatch, 4);
    await say('mẫu 3, 20 thành 52', spoiled((t) => (t.samples[2] ^= 32)), 'mismatch');
    await say('mã băm của ELF', spoiled((t) => (t.elfSha256 = flip(t.elfSha256))), 'unknown-firmware');
    // For this one `ok` is true: the same light comes out, and Mạch Lab says that another engine is named. So
    // whoever wants the bytes has to ask for `match`, and `ok` by itself is not enough.
    await say('mã băm của bộ máy', spoiled((t) => (t.engineSha256 = flip(t.engineSha256))), 'other-engine');
    // One bit of the firmware itself, in a copy of Mạch Lab: it must not run, nor pass for the one listed.
    const copy = trial.at('Mạch Lab bị sửa');
    copyTree(join(setup.app, 'app', 'lab'), copy);
    const at = join(copy, ...LAB.slice(2), 'firmware', 'prebuilt', elf.path.split(/[\\/]/).at(-1));
    const bytes = Buffer.from(elf.bytes);
    bytes[bytes.length >> 1] ^= 1;
    writeFileSync(at, bytes);
    const node = join(setup.app, 'app', 'node', process.platform === 'win32' ? 'node.exe' : 'node');
    const server = join(copy, ...LAB.slice(2), 'mcp', 'server.mjs');
    assert.ok(existsSync(server), 'the server of Mạch Lab is not where it is taken to be');
    let ran = null;
    try {
      const w = await Wire.open(node, [server], { name: 'ELF bị lật một bit', cwd: dirname(server) });
      try {
        ran = await w.call('lab_export_trace', { preset: elf.preset, samples: LEVELS.samples });
      } finally {
        await w.close();
      }
    } catch (x) {
      rows.push({ spoiled: 'một bit của chính tệp ELF', status: x.code === 'SERVER_GONE' ? 'máy chủ không mở' : `từ chối: ${x.code}` });
    }
    if (ran) throw fault('NOT_THE_PACKAGE', `a firmware with one bit turned ran and gave ${ran.sha256}`);
    return rows;
  });

  await check('E08', async () => {
    const before = contents(store);
    const e = made.border;
    const wrong = await f.refused('cad_import_light_trace', { json: e.text, sha256: flip(e.sha256) });
    // The digest of the one with the text of the other, and a text with one bit turned under its old digest.
    const crossed = await f.refused('cad_import_light_trace', { json: e.text, sha256: made.levels.sha256 });
    const t = structuredClone(e.trace);
    t.outputs[1] ^= 1;
    const turned = await f.refused('cad_import_light_trace', { json: e.text.replace(JSON.stringify(e.trace.outputs), JSON.stringify(t.outputs)), sha256: e.sha256 });
    assert.ok(same(changes(before, contents(store))), 'a refused trace has left something');
    return [wrong, crossed, turned].map((x) => x.code);
  });
  await check('E09', async () => {
    const a = await other.refused('cad_light_frame', { project: dock.project, trace: taken.levels.trace, sample: 2 });
    const own = await other.call('cad_create_lightdock', { name: 'Hộp của kho khác' });
    const b = await other.refused('cad_light_frame', { project: own.project, trace: taken.levels.trace, sample: 2 });
    const d = await f.refused('cad_open', { project: own.project });
    return { projectOfTheOther: a.code, traceOfTheOther: b.code, andBack: d.code };
  });
  let shell = null;
  await check('E10', async () => {
    const old = await frame('levels', 4);
    const { version, draft } = await f.call('cad_open', { project: dock.project });
    const width = draft.spec.shell.width;
    const q = await f.call('cad_propose', { project: dock.project, version, set: { 'shell.width': width - 10 } });
    // What is proposed and not taken yet leaves the frame as it was.
    assert.equal((await frame('levels', 4, { stateOnly: true })).contentHash, old.contentHash);
    const now = await f.call('cad_apply', { project: dock.project, proposal: q.proposal, version });
    const is = await frame('levels', 4);
    assert.notEqual(old.contentHash, is.contentHash, 'the old frame passes for the new one');
    assert.equal(is.contentHash, now.contentHash);
    shell = now.draft?.spec ?? (await f.call('cad_open', { project: dock.project })).draft.spec;
    assert.equal(shell.shell.width, width - 10);
    // The lamp follows the firmware and not the shell; and the old picture is not that of the new shell,
    // which the reading of its pixels finds by itself.
    assert.deepEqual([lit(old, draft.spec), lit(is, shell)], [true, true]);
    assert.throws(() => lit(old, shell), 'the picture of the old shell is read as one of the new');
    facts.old = { version, contentHash: old.contentHash };
    facts.now = { version: now.version, contentHash: now.contentHash };
    return { width: [width, width - 10], old: facts.old, now: facts.now };
  });
  await check('E11', async () => {
    const text = readFileSync(new URL('../connect/fixtures/light-51-twice.json', import.meta.url), 'utf8');
    const t = JSON.parse(text);
    // The same figures as the firmware gives: what tells the two apart is where they come from.
    assert.deepEqual([t.samples, t.outputs], [LEVELS.samples, LEVELS.outputs]);
    assert.equal(t.source, 'fixture');
    const v = await verify(f, t);
    assert.deepEqual([v.ok, v.status], [false, 'fixture']);
    const got = await f.call('cad_import_light_trace', { json: text });
    assert.equal(got.source, 'fixture');
    assert.notEqual(got.trace, taken.levels.trace);
    // To call it the firmware's does not make it so.
    const lies = await verify(f, { ...t, source: 'labwired-wasm' });
    assert.equal(lies.ok, false);
    return { said: v.status, renamed: lies.status };
  });

  if (!setup.playwright) c.leave('E12', what('E12'), 'NOT_RUN', `cần ${NEEDS.page}`);
  else
    await check('E12', async () => {
      browser = await browserOf(setup.playwright, setup.browser);
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const p = await context.newPage();
      p.setDefaultTimeout(20_000);
      await watchDrawing(p);
      const { url } = (await f.call('cad_capabilities')).workbench;
      assert.ok(shell, 'the design as it is now is not known');
      const seen = {};
      for (const [name, { samples, outputs }] of [['levels', LEVELS], ['border', BORDER]]) {
        const { page: address } = await frame(name, 1, { stateOnly: true });
        assert.ok(address.startsWith(url));
        await p.goto(address);
        await settled(p);
        facts.drawsWith ??= await drawsWith(p);
        seen[name] = [];
        for (const k of samples.keys()) {
          await p.locator('#trace-sample').fill(String(k + 1));
          const got = await shownAgain(p, shell, { sample: k + 1, on: Boolean(outputs[k]) });
          seen[name].push(Number(Boolean(outputs[k])));
          if (name === 'levels' && [1, 3].includes(k)) writeFileSync(join(given.out, `trang-mau-${k + 1}-muc-51.png`), got.png);
        }
      }
      // The check sees what is wrong: the lamp the other way round is not taken, nor another sample, nor the
      // shell as it was. That last is asked with the lamp lit: where the old shell would have the lamp, amber
      // and lid are mixed then. An unlit lamp is grey in a grey lid, and tells nothing of the shell.
      const refused = [];
      for (const [name, sample, on, of, want] of [
        ['đèn ngược', 6, false, shell, { sample: 6, on: true }],
        ['mẫu khác', 6, false, shell, { sample: 5, on: true }],
        ['vỏ cũ', 5, true, dock.draft.spec, { sample: 5, on: true }],
      ]) {
        await p.locator('#trace-sample').fill(String(sample));
        await shownAgain(p, shell, { sample, on });
        const e = await shownAgain(p, of, want, 1500).then(() => null, (x) => x);
        assert.equal(e?.trouble, 'FRAME_OLD', name);
        refused.push(name);
      }
      await context.close();
      return { browser: `${browser.browserType().name()} ${browser.version()}`, seen, refused };
    });
} catch (e) {
  await c.check('E00', 'Bài chạy được tới cuối', () => {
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
  await c.check('E13', 'Không tiến trình nào còn lại', () => {
    throw fault('ORPHAN', e.message);
  });
}
trial.remove();
const report = c.report({ way: setup.name ?? null, runtime: setup.runtime ?? null, facts, left, note: 'Firmware chạy trong bộ máy mô phỏng của Mạch Lab, không phải trên bo thật.' });
writeFileSync(join(given.out, 'firmware.json'), `${JSON.stringify(report, null, 2)}\n`);
console.log(report.status);
process.exitCode = exitCode(report.status);
