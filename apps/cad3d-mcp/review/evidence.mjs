// The material that a reviewer of the plugin can look at: the one exercise with the lamp, stage by
// stage, as JSON and pictures. Every figure and every picture comes out of the two servers of a verified
// package while this runs, on a store made for it. Nothing is drawn, joined or written over by this
// program, and no window of any AI client is shown or imitated.
//
//   node evidence.mjs --package FOLDER --temp FOLDER --out FOLDER [--place "CI run …"|session]
//     [--playwright FOLDER [--browser CHANNEL|PROGRAM]]
//
// `manifest.json` has for each picture what it shows, its digest, when it was taken, the sample, the
// state of the lamp and the content code of the design, and where all of it was made. The words are
// English, for that is what those who read it ask for; the program itself speaks Vietnamese.

import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { browserOf, drawsWith, watchDrawing } from '../connect/browser.mjs';
import { Checks, NOT_RUN, machine } from '../connect/checks.mjs';
import { finish } from '../connect/finish.mjs';
import { SERIES, agrees } from '../connect/light.mjs';
import { programs, trialFolder } from '../connect/place.mjs';
import { leaks, redactor } from '../connect/redact.mjs';
import { contents, sha256 } from '../connect/store.mjs';
import { Wire, stillRunning } from '../connect/wire.mjs';
import { ISO, SERVER, decode, look } from '../scenario/led.mjs';
import { settled } from '../scenario/stage.mjs';
import { kitOf } from './kit.mjs';
import { shownAgain } from './recovery.mjs';
import { swept } from './tidy.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { package: text, temp: text, out: text, place: { ...text, default: 'session' }, playwright: text, browser: text } });
if (!given.package || !given.temp || !given.out) {
  console.error('node evidence.mjs --package FOLDER --temp FOLDER --out FOLDER [--place "CI run …"|session] [--playwright FOLDER [--browser CHANNEL|PROGRAM]]');
  process.exit(2);
}

const kit = await kitOf(given.package);
const p = programs(join(kit.root, 'ung-dung'));
const trial = trialFolder(given.temp);
const store = trial.at('review store', 'cad');
const out = resolve(given.out);
for (const d of [store, join(out, 'pictures'), join(out, 'stages')]) mkdirSync(d, { recursive: true });
const c = new Checks('evidence', redactor({ '<trial>': trial.root, '<temp>': given.temp, '<package>': kit.root }));

const source = {
  place: given.place === 'session' ? 'a session of the test runner on one machine, not a CI run' : given.place,
  startedBy: 'the test runner over STDIO; no AI client and no person took part',
  on: machine(),
  package: { id: kit.told.id, lab: kit.told.lab, cad: kit.told.cad, signed: kit.told.signed === 'chưa ký' ? 'unsigned' : kit.told.signed, sha256: kit.told.programs },
};
const [pictures, traces] = [[], []];
/** Puts a picture beside the others, and says of it what is known. */
const show = (name, png, of) => {
  const { width, height } = decode(png);
  const file = `pictures/${name}.png`;
  writeFileSync(join(out, file), png);
  pictures.push({ file, sha256: sha256(png), bytes: png.length, size: [width, height], takenAt: new Date().toISOString(), ...of });
  return file;
};
const stages = [];
const stage = (n, name, said) => {
  const file = `stages/${n}-${name}.json`;
  const body = `${JSON.stringify({ stage: n, name, at: new Date().toISOString(), ...said }, null, 2)}\n`;
  writeFileSync(join(out, file), body);
  stages.push({ file, sha256: sha256(body) });
};
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-6, `${a} where ${b} is right`);
const reviewed = (e) => ({ status: e.blocking ? 'breaks its rules' : 'meets the rules that were entered', blocking: e.blocking, findings: e.findings.map(({ code, elements, value, limit, unit, severity }) => ({ code, elements, value, limit, unit, severity })) });

try {
  const cad = await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(store)]), { name: 'review-evidence' });
  const lab = await Wire.open(kit.node, [kit.lab], { name: 'review-evidence' });
  let [dock, light, narrow, moved] = [];
  const LEVEL = 51;

  await c.check('V01', 'Firmware thật của Mạch Lab chạy hai dãy; Mạch Lab chạy lại để kiểm, CAD nhận đúng từng byte', async () => {
    const { presets } = await lab.call('lab_list_presets');
    const preset = presets.find((x) => x.onBelow === 40 && x.offAtOrAbove === 60);
    for (const { samples } of SERIES.slice(0, 2)) {
      const t = await lab.call('lab_export_trace', { preset: preset.id, samples });
      assert.equal(sha256(Buffer.from(t.text)), t.sha256);
      agrees(t.trace);
      const again = await lab.call('lab_verify_trace', { trace: JSON.parse(t.text) });
      assert.equal(again.ok, true);
      const kept = await cad.call('cad_import_light_trace', { json: t.text, sha256: t.sha256 });
      assert.deepEqual(kept.content, t.trace);
      const file = `stages/trace-${traces.length + 1}.json`;
      writeFileSync(join(out, file), t.text);
      traces.push({ file, sha256: t.sha256, id: kept.trace, source: t.trace.source, samples, outputs: t.trace.outputs, engineSha256: t.trace.engineSha256, elfSha256: t.trace.elfSha256, ranAgain: { ok: again.ok } });
    }
    [light] = traces;
    stage(1, 'firmware-trace', { whatItShows: 'The firmware ran in a simulator for each series; its output is what the file holds.', rule: { onBelow: 40, offAtOrAbove: 60, between: 'keeps its state', startsOff: true }, traces, simulated: 'No board, no port and no real light sensor took part.' });
    return { traces: traces.map((t) => t.sha256) };
  });

  await c.check('V02', 'Hai mẫu cùng mức 51, cùng góc máy: mẫu 2 đèn tắt, mẫu 4 đèn sáng; chữ trên ảnh nói trạng thái, không chỉ màu', async () => {
    dock = await cad.call('cad_create_lightdock', { name: 'Thiết kế đèn thông minh (review trial)' });
    const frames = [];
    for (const k of light.samples.keys()) {
      const sample = k + 1;
      const f = await cad.call('cad_light_frame', { project: dock.project, trace: light.id, sample });
      assert.deepEqual([Number(f.led.on), f.contentHash], [light.outputs[k], dock.contentHash]);
      // Read from the pixels alone, not from what the answer says of itself.
      assert.equal(look(f.images[0], dock.draft.spec, ISO, SERVER), f.led.on, `sample ${sample}`);
      const row = { sample, light: light.samples[k], lampOn: f.led.on, contentHash: f.contentHash };
      if (light.samples[k] === LEVEL) row.picture = show(`lamp-sample-${sample}-level-51-${f.led.on ? 'on' : 'off'}`, f.images[0], { shows: `Sample ${sample} of ${light.samples.length}: light level 51, lamp ${f.led.on ? 'ON' : 'OFF'}`, stage: 2, view: 'iso', sample, light: LEVEL, lampOn: f.led.on, contentHash: f.contentHash, traceSha256: light.sha256, lampReadFromPixels: true, notByColourAlone: 'The state is also written on the picture in words.' });
      frames.push(row);
    }
    const two = frames.filter((f) => f.light === LEVEL);
    assert.deepEqual(two.map((f) => [f.sample, f.lampOn]), [[2, false], [4, true]]);
    stage(2, 'lamp-frames', { whatItShows: 'The same light level gives two states, for the lamp keeps its state between the thresholds.', project: dock.project, version: dock.version, contentHash: dock.contentHash, frames, sameCamera: true });
    return { frames: frames.length };
  });

  const SECTION = { axis: 'z', at: 9 };
  const cuts = async (name, more, of) => {
    const made = [];
    for (const [view, section] of [['top', SECTION], ['front', { axis: 'y', at: 0 }]]) {
      const r = await cad.call('cad_preview', { project: dock.project, views: [view], section, width: 1200, ...more });
      assert.equal(r.contentHash, of.contentHash);
      made.push(show(`${name}-section-${section.axis}${section.at}`, r.images[0], { ...of, view, section }));
    }
    return made;
  };
  await c.check('V03', 'Vỏ 80 mm đạt luật đã nhập; đề xuất 70 mm làm bo chạm thành 76,8 mm³, tính tay ra cùng số', async () => {
    const good = await cad.call('cad_evaluate', { project: dock.project });
    assert.equal(good.evaluation.blocking, 0);
    const before = await cuts('shell-80', {}, { shows: 'Shell 80 mm wide: the board stands clear of the wall', stage: 3, contentHash: dock.contentHash, version: 1 });
    const iso = await cad.call('cad_preview', { project: dock.project, views: ['iso'], width: 1200 });
    before.push(show('shell-80-iso', iso.images[0], { shows: 'The design as a whole, shell 80 mm wide', stage: 3, view: 'iso', contentHash: iso.contentHash, version: 1 }));
    narrow = await cad.call('cad_propose', { project: dock.project, version: 1, set: { 'shell.width': 70 } });
    const hit = narrow.evaluation.findings.find((f) => f.code === 'interference');
    assert.deepEqual([...hit.elements].sort(), ['base', 'board']);
    const { board, opening, shell } = dock.draft.spec;
    const byHand = (board.width - opening.width) * board.height * shell.wall;
    near(hit.value, byHand);
    const after = await cuts('shell-70', { proposal: narrow.proposal }, { shows: 'Proposal, not applied: shell 70 mm wide, the board runs into the wall (red)', stage: 3, contentHash: narrow.contentHash, proposal: narrow.proposal });
    stage(3, 'shell-80-to-70', { whatItShows: 'A proposal is worked out and shown; the project itself stays as it was.', before: { set: { 'shell.width': 80 }, contentHash: dock.contentHash, ...reviewed(good.evaluation), pictures: before }, after: { set: { 'shell.width': 70 }, proposal: narrow.proposal, contentHash: narrow.contentHash, ...reviewed(narrow.evaluation), pictures: after }, byHand: { mm3: byHand, how: '(board width 18 − opening width 14) × board height 8 × wall 2.4' }, camera: 'Same direction and same cutting plane. Each picture is fitted to its frame, so the scales differ by a few per cent; the dimensions are written on them.' });
    return { overlapMm3: hit.value, byHand };
  });

  await c.check('V04', 'Bo dời vào 5 mm (14 → 9) trên vỏ 70: hết vướng; đèn ở mẫu 2 và 4 không đổi theo vỏ', async () => {
    moved = await cad.call('cad_propose', { project: dock.project, version: 1, set: { 'shell.width': 70, 'mount.x': 9 } });
    assert.deepEqual([moved.evaluation.blocking, moved.status], [0, 'meetsRules']);
    const made = await cuts('shell-70-board-moved-5', { proposal: moved.proposal }, { shows: 'Proposal: shell 70 mm wide and the board moved in by 5 mm, no shared room left', stage: 4, contentHash: moved.contentHash, proposal: moved.proposal });
    const now = await cad.call('cad_apply', { project: dock.project, version: 1, proposal: moved.proposal });
    assert.equal(now.contentHash, moved.contentHash);
    const lamps = [];
    for (const sample of [2, 4]) {
      const f = await cad.call('cad_light_frame', { project: dock.project, trace: light.id, sample });
      assert.deepEqual([f.contentHash, Number(f.led.on)], [now.contentHash, light.outputs[sample - 1]]);
      assert.equal(look(f.images[0], now.draft.spec, ISO, SERVER), f.led.on);
      const old = pictures.find((x) => x.stage === 2 && x.sample === sample);
      assert.notEqual(old.sha256, sha256(f.images[0]), 'the frame of the changed design is the old one');
      lamps.push({ sample, lampOn: f.led.on, picture: show(`lamp-sample-${sample}-after-change`, f.images[0], { shows: `Sample ${sample} on the changed design: lamp ${f.led.on ? 'ON' : 'OFF'}, as before the change`, stage: 4, view: 'iso', sample, light: LEVEL, lampOn: f.led.on, contentHash: f.contentHash, traceSha256: light.sha256, lampReadFromPixels: true }), oldFrame: { file: old.file, contentHash: old.contentHash, isOfThisVersion: old.contentHash === now.contentHash } });
    }
    stage(4, 'board-moved', { whatItShows: 'The proposal is checked anew by the kernel, then applied. A frame kept from before names the old content code and is not taken for a new one.', set: { 'shell.width': 70, 'mount.x': 9 }, version: now.version, contentHash: now.contentHash, ...reviewed(moved.evaluation), pictures: made, lamps });
    return { version: now.version, contentHash: now.contentHash };
  });

  await c.check('V05', 'Ca lỗi: đầu cắm rộng 14 và 16 mm vào lỗ 14 mm bị báo; muốn đổi linh kiện phải có lời của người dùng', async () => {
    const { version } = await cad.call('cad_open', { project: dock.project });
    const held = await cad.refused('cad_propose', { project: dock.project, version, set: { 'plug.width': 14 } });
    const tries = [];
    for (const width of [14, 16]) {
      const q = await cad.call('cad_propose', { project: dock.project, version, set: { 'plug.width': width }, unlock: ['components'] });
      const f = q.evaluation.findings.find((x) => x.elements.includes('plug') && x.elements.includes('base'));
      const [code, by] = width === 14 ? ['clearance', 0] : ['interference', (16 - 14) * 8 * 2.4];
      assert.equal(f.code, code);
      near(f.value, by);
      const r = await cad.call('cad_preview', { project: dock.project, views: ['top'], section: { axis: 'z', at: 11.4 }, width: 1200, proposal: q.proposal });
      tries.push({ set: { 'plug.width': width }, proposal: q.proposal, contentHash: q.contentHash, ...reviewed(q.evaluation), byHand: width === 14 ? '14 − 14 = 0 mm between plug and opening' : '(16 − 14) × 8 × 2.4 = 38.4 mm³', picture: show(`plug-${width}-in-opening-14`, r.images[0], { shows: `Proposal, refused by the rules: a plug ${width} mm wide in an opening of 14 mm`, stage: 5, view: 'top', section: { axis: 'z', at: 11.4 }, contentHash: q.contentHash, proposal: q.proposal }) });
    }
    const after = await cad.call('cad_open', { project: dock.project });
    assert.equal(after.version, version);
    stage(5, 'plug-too-wide', { whatItShows: 'A design that cannot be put together is told so, with the place and the figure.', withoutTheUsersWord: { code: held.code }, tries, projectUnchanged: true });
    return { code: held.code };
  });

  const PAGE_TOO = 'Trang trong trình duyệt ở hai mẫu cùng mức 51: chữ và đèn khớp mẫu đang chọn';
  if (!given.playwright) c.leave('V06', PAGE_TOO, NOT_RUN, 'cần --playwright, một thư mục node_modules có Playwright');
  else
    await c.check('V06', PAGE_TOO, async () => {
      const { page: address } = await cad.call('cad_light_frame', { project: dock.project, trace: light.id, sample: 2, stateOnly: true });
      const { draft, contentHash } = await cad.call('cad_open', { project: dock.project });
      const browser = await browserOf(given.playwright, given.browser);
      try {
        const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
        page.setDefaultTimeout(20_000);
        await watchDrawing(page);
        const seen = [];
        for (const [sample, on] of [[2, false], [4, true]]) {
          await page.goto('about:blank');
          await page.goto(address);
          await settled(page);
          await drawsWith(page);
          await page.locator('#trace-sample').fill(String(sample));
          const { says } = await shownAgain(page, draft.spec, { sample, on });
          await page.evaluate(() => document.getElementById('model').removeAttribute('style'));
          await page.waitForTimeout(300);
          const png = await page.screenshot();
          seen.push({ sample, says, picture: show(`page-sample-${sample}`, png, { shows: `The program's own page at sample ${sample}: ${says}`, stage: 6, sample, light: LEVEL, lampOn: on, contentHash, browser: `${browser.browserType().name()} ${browser.version()}`, notByColourAlone: 'The page says “đèn BẬT” (lamp on) or “đèn TẮT” (lamp off) in words.' }) });
        }
        stage(6, 'page', { whatItShows: 'What the user sees in a browser on the same machine. The page is in Vietnamese.', seen });
        return { seen: seen.map((s) => s.says) };
      } finally {
        await browser.close();
      }
    });

  await c.check('V07', 'Quay về bản tốt: hoàn tác trả đúng contentHash đầu; không mốc nào được lưu, không gì được xuất', async () => {
    const { version } = await cad.call('cad_open', { project: dock.project });
    await cad.call('cad_undo', { project: dock.project, version });
    const end = await cad.call('cad_open', { project: dock.project });
    assert.deepEqual([end.contentHash, end.revisions.length, end.exports.length], [dock.contentHash, 0, 0]);
    stage(7, 'back-to-the-good-one', { whatItShows: 'The step is taken back. Nothing was approved, saved as a revision or exported.', version: end.version, contentHash: end.contentHash, revisions: 0, exports: 0 });
    return { contentHash: end.contentHash };
  });

  await c.check('V08', 'Xóa đúng dữ liệu thử như hướng dẫn: đóng hết, bỏ các tệp đã nêu; mở lại thì dự án khác còn nguyên, bài thử không còn', async () => {
    const other = await cad.call('cad_create_lightdock', { name: 'Another project of the user' });
    const { version } = await cad.call('cad_open', { project: dock.project });
    await cad.call('cad_propose', { project: dock.project, version, set: { 'shell.width': 90 } });
    const theirs = await cad.call('cad_propose', { project: other.project, version: 1, set: { 'shell.width': 90 } });
    for (const w of [cad, lab]) assert.equal((await w.close()).code, 0);
    // The steps of REVIEWER-GUIDE.md, no more and no less.
    const files = [`docks/${dock.project}.json`, ...traces.map((t) => `traces/${t.id}.json`)];
    for (const f of files) {
      assert.ok(existsSync(join(store, f)), f);
      rmSync(join(store, f));
    }
    const again = await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(store)]), { name: 'review-evidence' });
    const { projects } = await again.call('cad_list_projects');
    assert.deepEqual(projects.map((x) => x.project), [other.project]);
    assert.equal((await again.refused('cad_open', { project: dock.project })).code, 'notFound');
    // What the user had waiting in the other project is still there to be applied.
    assert.equal((await again.call('cad_apply', { project: other.project, version: 1, proposal: theirs.proposal })).version, 2);
    await again.close();
    const left = contents(store).filter((f) => readFileSync(join(store, ...f.path.split('/'))).includes(dock.project)).map((f) => f.path);
    // One place is known to remember: the list of waiting proposals, which holds the last of them for
    // all projects. It is told, with what stands there, and a second place would be a fault.
    assert.deepEqual(left, ['proposals/docks.json']);
    const waiting = JSON.parse(readFileSync(join(store, 'proposals', 'docks.json'), 'utf8')).proposals.filter((x) => JSON.stringify(x).includes(dock.project));
    assert.ok(waiting.length, 'the list names the project and yet has nothing of it');
    const nameStays = JSON.stringify(waiting).includes(dock.name);
    stage(8, 'trial-data-deleted', { whatItShows: 'With everything closed, the files of the exercise were deleted. Another project in the same store kept its data and its waiting proposal.', deleted: files.map((f) => f.replace(/[dt]-[0-9a-f]+/, (x) => `<${x[0] === 'd' ? 'project' : 'trace'} id>`)), stillNaming: left, waitingProposals: { of: 'the deleted project', count: waiting.length, hold: 'its id, the sizes that were proposed and the note that came with them', projectNameInThem: nameStays } });
    return { deleted: files.length, stillNaming: left, waiting: waiting.length, nameStays };
  });
} finally {
  for (const w of stillRunning()) await w.close();
}
await swept(c, trial);
writeFileSync(
  join(out, 'manifest.json'),
  `${JSON.stringify({ schema: 'hsa.review-evidence/v1', exercise: 'LightDock, thresholds 40/60', made: source, notShown: ['No AI client took part, and none is pictured.', 'The light, the sensor and the lamp are simulated. No board was wired or measured.', 'The sizes of the board, the plug, the LED and the sensor are illustrative, and so are the distances asked for.', 'A design that meets the rules entered is not thereby safe, strong enough or fit to be made.'], traces, stages, pictures }, null, 2)}\n`,
);
// This goes to people whom we do not know. What a tool said of this machine must not go with it.
for (const f of ['manifest.json', ...stages.map((x) => x.file), ...traces.map((x) => x.file)]) {
  const found = leaks(readFileSync(join(out, f), 'utf8'), { folders: [given.temp, kit.root].map((x) => resolve(x)) });
  if (found.length) throw new Error(`${f} holds ${found.join(', ')}`);
}
finish('evidence', c.report({ facts: { pictures: pictures.length, stages: stages.length } }), out, [given.temp, kit.root]);
