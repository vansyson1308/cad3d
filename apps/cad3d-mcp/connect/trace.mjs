// The exercise that Mạch Lab and CAD share: a light trace is brought into CAD and played on a
// LightDock, and what CAD shows is held against the file, byte for byte and sample for sample.
//
//   node trace.mjs --programs PLACE --temp FOLDER [--out FOLDER]
//     [--trace FILE.json --sha256 HEX | --lab SERVER.mjs [--node NODE]]
//     [--playwright FOLDER [--browser CHANNEL|PROGRAM]]
//
// --trace is a file that Mạch Lab exported, --sha256 what Mạch Lab says of it. --lab is Mạch Lab's own
// MCP server: this then has it run its firmware for the series of the exercise, and check what CAD
// was given by running it again. With neither, a trace written by hand is played and the report says
// FIXTURE_ONLY. With --playwright, a node_modules that holds Playwright, every frame is held against the
// page in a browser as well. PLACE, FOLDER and the exit code are as for
// probe.mjs, the result is `trace.json`, with the pictures of the second and the fourth sample beside it.
//
// CAD does not run firmware. It holds a file to its contract and plays it; whether the firmware gives
// these outputs is for Mạch Lab to say.

import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { ISO, PAGE, SERVER, STAGE, look } from '../scenario/led.mjs';
import { bare, photographed, settled } from '../scenario/stage.mjs';
import { browserOf, drawingNow, drawsWith, watchDrawing, whileDrawn } from './browser.mjs';
import { CannotRun, Checks, NOT_RUN } from './checks.mjs';
import { finish } from './finish.mjs';
import { OFF_AT, ON_BELOW, SERIES, agrees, byRule } from './light.mjs';
import { programs, trialFolder } from './place.mjs';
import { redactor } from './redact.mjs';
import { changes, contents, same, sha256 } from './store.mjs';
import { Wire, stillRunning } from './wire.mjs';
import { get } from './workbench.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, trace: text, sha256: text, lab: text, node: text, playwright: text, browser: text } }).values;
  if (!given.programs || !given.temp) throw new Error('--programs and --temp are needed');
  if (given.trace && given.lab) throw new Error('--trace or --lab, not both');
  if (given.trace && !/^[0-9a-f]{64}$/.test(given.sha256 ?? '')) throw new Error('--trace needs --sha256, as Mạch Lab gave it');
} catch (e) {
  console.error(`${e.message}\nnode trace.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--trace FILE.json --sha256 HEX | --lab SERVER.mjs [--node NODE]] [--playwright FOLDER [--browser CHANNEL|PROGRAM]]`);
  process.exit(2);
}

async function exercise() {
  const trial = trialFolder(given.temp);
  const clean = redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, ...(given.lab && { '<mạch lab>': resolve(given.lab, '../../../..') }), ...(given.playwright && { '<playwright>': given.playwright }) });
  const facts = {};
  const c = new Checks('trace', clean);
  const store = trial.at('Kho dự án', 'cad');
  mkdirSync(store, { recursive: true });
  let lab;
  let cad;
  let client;
  try {
    const p = programs(given.programs);
    const open = (folder, name) => Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(folder)]), { name });
    if (given.out) mkdirSync(given.out, { recursive: true });
    cad = await open(store, 'C1');

    const files = [];
    if (given.lab)
      await c.check('T01', 'Mạch Lab chạy firmware cho ba chuỗi mẫu với ngưỡng 40/60', async () => {
        lab = await Wire.open(given.node ?? process.execPath, [resolve(given.lab)], { name: 'trace' });
        const { presets } = await lab.call('lab_list_presets');
        const preset = presets.find((x) => x.onBelow === ON_BELOW && x.offAtOrAbove === OFF_AT);
        assert.ok(preset, 'there is no preset 40/60');
        for (const { samples } of SERIES) {
          const e = await lab.call('lab_export_trace', { preset: preset.id, samples });
          assert.equal(sha256(Buffer.from(e.text)), e.sha256, 'what Mạch Lab says of its own file');
          assert.deepEqual(e.trace.samples, samples);
          agrees(e.trace);
          assert.deepEqual(JSON.parse(e.text), e.trace);
          files.push({ text: e.text, sha256: e.sha256, trace: e.trace });
        }
        return { server: lab.about.serverInfo, preset: preset.id, outputs: files.map((f) => f.trace.outputs) };
      });
    else c.leave('T01', 'Mạch Lab chạy firmware cho ba chuỗi mẫu với ngưỡng 40/60', NOT_RUN, given.trace ? 'tệp được giao sẵn; cần --lab để chạy firmware ngay trong phép này' : 'cần --lab; phép này phát một tệp soạn tay, không phải bằng chứng firmware');
    if (given.trace) {
      const bytes = readFileSync(given.trace);
      files.push({ text: bytes.toString('utf8'), sha256: given.sha256, bytes });
    } else if (!given.lab) {
      const bytes = readFileSync(new URL('./fixtures/light-51-twice.json', import.meta.url));
      files.push({ text: bytes.toString('utf8'), sha256: sha256(bytes), bytes });
    }
    if (!files.length) return c.report({ evidence: 'NONE', facts });

    let dock;
    const brought = [];
    await c.check('T02', 'Nhập nguyên văn: đúng từng byte, đúng hash bên giao đã báo, nhãn nói đúng nguồn', async () => {
      dock = await cad.call('cad_create_lightdock', { name: 'Bài chung Lab và CAD (thử)' });
      for (const f of files) {
        if (f.bytes) assert.equal(sha256(f.bytes), f.sha256, 'the file is not the one its digest was taken of');
        const t = await cad.call('cad_import_light_trace', { json: f.text, sha256: f.sha256 });
        assert.equal(t.sha256, f.sha256);
        assert.deepEqual(t.content, JSON.parse(f.text));
        assert.equal(t.content.outputs.length, t.content.samples.length);
        assert.equal(t.label === 'Dữ liệu thử', t.source === 'fixture', t.label);
        brought.push({ ...t, text: f.text });
      }
      if (given.lab) assert.ok(brought.every((t) => t.source === 'labwired-wasm'));
      facts.evidence = brought.every((t) => t.source !== 'fixture') ? 'FIRMWARE_TRACE' : 'FIXTURE_ONLY';
      facts.traces = brought.map((t) => ({ trace: t.trace, sha256: t.sha256, bytes: Buffer.byteLength(t.text), source: t.source, label: t.label, samples: t.content.samples, outputs: t.content.outputs, elfSha256: t.content.elfSha256, engineSha256: t.content.engineSha256, boardSha256: t.content.boardSha256 }));
      return { evidence: facts.evidence, traces: brought.map((t) => t.trace) };
    });
    if (!brought.length) return c.report({ evidence: 'NONE', facts });

    await c.check('T03', 'Từng mẫu: số đọc, trạng thái đèn và hình vẽ khớp tệp; xem không đổi hình học', async () => {
      const before = await cad.call('cad_open', { project: dock.project });
      const files = contents(store);
      const seen = [];
      for (const t of brought)
        for (const [k, on] of t.content.outputs.entries()) {
          const f = await cad.call('cad_light_frame', { project: dock.project, trace: t.trace, sample: k + 1 });
          assert.deepEqual([f.sensor.reading, f.led.on, f.label], [t.content.samples[k], on === 1, t.label]);
          // The lamp is told from the pixels of the picture, not from what the answer says of it.
          assert.equal(look(f.images[0], before.draft.spec, ISO, SERVER), on === 1, `the picture of sample ${k + 1}`);
          assert.ok(f.page.endsWith(`#project=${dock.project}&trace=${t.trace}&sample=${k + 1}`), f.page);
          seen.push({ trace: t.trace, sample: k + 1, light: f.sensor.reading, on: f.led.on, pictureSha256: f.pictures[0].sha256 });
          if (t === brought[0] && [2, 4].includes(k + 1) && given.out) writeFileSync(join(given.out, `mau-${k + 1}.png`), f.images[0]);
        }
      const after = await cad.call('cad_open', { project: dock.project });
      assert.deepEqual([after.version, after.contentHash, after.revisions], [before.version, before.contentHash, before.revisions]);
      assert.ok(same(changes(files, contents(store))), 'looking wrote something');
      facts.frames = seen;
      return { frames: seen.length };
    });
    await c.check('T04', 'Cùng số đọc 51 mà mẫu 2 tắt, mẫu 4 sáng: đèn theo tệp, không theo ngưỡng tính lại', async () => {
      const t = brought.find((x) => String(x.content.samples) === String(SERIES[0].samples));
      if (!t) throw new CannotRun('tệp được giao không phải chuỗi [80, 51, 20, 51, 80]');
      const [two, four] = [2, 4].map((s) => facts.frames.find((f) => f.trace === t.trace && f.sample === s));
      assert.deepEqual([two.light, two.on, four.light, four.on], [51, false, 51, true]);
      assert.notEqual(two.pictureSha256, four.pictureSha256);
      agrees(t.content);
      return { sample2: two, sample4: four };
    });
    for (const [id, k, what] of [['T05', 1, 'Chuỗi ở sát ngưỡng [80, 40, 39, 40, 59, 60, 59]'], ['T12', 2, 'Chuỗi bật và tắt hai lần [60, 39, 59, 60, 40, 39, 60]']])
      if (!given.lab) c.leave(id, what, NOT_RUN, 'cần --lab để firmware chạy chuỗi này');
      else
        await c.check(id, `${what}: bảy mẫu, bảy kết quả, CAD hiện đúng từng mẫu`, () => {
          const t = brought[k];
          agrees(t.content);
          const lamp = facts.frames.filter((f) => f.trace === t.trace).map((f) => Number(f.on));
          agrees({ samples: t.content.samples, outputs: lamp });
          return { samples: t.content.samples, firmware: t.content.outputs, cad: lamp };
        });

    const page = 'Trang trong trình duyệt: từng mẫu, chữ và đèn trên màn hình trùng cad_light_frame';
    const back = 'Trình duyệt ngắt phần vẽ 3D rồi trả lại: lúc không có hình trang nói rõ, sau đó tự vẽ lại đúng mẫu đang xem';
    if (!given.playwright) for (const [id, what] of [['T14', page], ['T15', back]]) c.leave(id, what, NOT_RUN, 'cần --playwright, một thư mục node_modules có Playwright');
    else {
      const { spec } = dock.draft;
      const glows = async (p, taken, of, png) => {
        try {
          return await whileDrawn(p, taken, async () => look(await png(), spec, PAGE, STAGE));
        } catch (e) {
          throw new Error(`${of}: ${e.message}`);
        }
      };
      /** How long it takes until the page `on` is seen with its lamp as `want`, in `most` ms. A picture may come a frame or two behind the page. */
      const becomes = async (on, want, most = 10_000) => {
        const from = performance.now();
        for (;;) {
          const saw = await bare(on).then((png) => look(png, spec, PAGE, STAGE)).catch((e) => e.message);
          const ms = Math.round(performance.now() - from);
          if (saw === want) return ms;
          if (ms > most) throw new Error(`the page shows ${JSON.stringify(saw)} and not ${want} after ${ms} ms; ${JSON.stringify(await drawingNow(on))}`);
        }
      };
      const paged = async (work) => {
        const browser = await browserOf(given.playwright, given.browser);
        try {
          const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
          p.setDefaultTimeout(20_000);
          await watchDrawing(p);
          const [wrong, taken] = [[], []];
          p.on('pageerror', (e) => wrong.push(e.message));
          const open = async (t) => {
            const { page: at } = await cad.call('cad_light_frame', { project: dock.project, trace: t.trace, sample: 1, stateOnly: true });
            // Another fragment alone would leave the page as it is: each trace is opened anew.
            await p.goto('about:blank');
            await p.goto(at);
            await settled(p);
          };
          const found = await work(p, open, taken);
          assert.deepEqual(wrong, []);
          return { browser: `${browser.browserType().name()} ${browser.version()}`, ...found, taken };
        } finally {
          await browser.close();
        }
      };
      await c.check('T14', page, () =>
        paged(async (p, open, taken) => {
          let [shown, drawn] = [0, null];
          const drawing = [];
          for (const t of brought) {
            await open(t);
            drawn ??= await drawsWith(p);
            assert.equal(await p.locator('#trace-label').textContent(), t.label);
            for (const f of facts.frames.filter((x) => x.trace === t.trace)) {
              const of = `the page at sample ${f.sample} of ${t.trace}`;
              const on = await glows(p, taken, of, () => photographed(p, f.sample));
              const says = await p.locator('#trace-now').textContent();
              assert.ok(says.startsWith(`Mẫu ${f.sample}/${t.content.samples.length} • ánh sáng ${f.light} • `) && says.endsWith(f.on ? 'BẬT' : 'TẮT'), says);
              assert.equal(on, f.on, `${of}: ${says}`);
              shown += 1;
            }
            drawing.push(...(await p.evaluate(() => window.drawingSaid)));
          }
          assert.equal(shown, facts.frames.length);
          return { drawn, frames: shown, drawing };
        }),
      );
      await c.check('T15', back, () =>
        paged(async (p, open, taken) => {
          const t = brought[0];
          await open(t);
          await drawsWith(p);
          // One sample with the lamp on and one with it off: the last picture before cannot pass for the one after.
          const frames = [true, false].map((on) => facts.frames.find((f) => f.trace === t.trace && f.on === on)).filter(Boolean);
          assert.equal(frames.length, 2, 'the trace has no sample of each kind');
          const [texts, again] = [[], []];
          for (const [shown, next] of [frames, frames.toReversed()]) {
            assert.equal(await glows(p, taken, 'before', () => photographed(p, shown.sample)), shown.on);
            // The page itself is not told: this is what the browser does when the graphics driver starts anew.
            await p.evaluate(() => {
              window.drawing = document.querySelector('#model canvas').getContext('webgl2').getExtension('WEBGL_lose_context');
              window.drawing.loseContext();
            });
            await p.waitForFunction(() => !document.getElementById('stage-note').hidden);
            const now = await drawingNow(p);
            assert.equal(now.lost, true, JSON.stringify(now));
            texts.push(now.note);
            await p.locator('#trace-sample').fill(String(next.sample));
            await p.evaluate(() => window.drawing.restoreContext());
            await p.waitForFunction(() => document.getElementById('stage-note').hidden);
            again.push(await becomes(p, next.on));
          }
          assert.ok(texts.every((x) => x.startsWith('Không xem được 3D')), texts.join(' | '));
          return { samples: frames.map((f) => f.sample), said: texts[0], seenAgainAfterMs: again, how: 'WEBGL_lose_context, không phải card đồ họa hỏng thật' };
        }),
      );
    }

    const first = brought[0];
    const last = first.content.samples.length;
    await c.check('T06', 'Mẫu ngoài khoảng và mã dữ liệu không có: từ chối, có mã', async () => {
      const codes = {};
      for (const s of [0, last + 1]) codes[`sample ${s}`] = (await cad.refused('cad_light_frame', { project: dock.project, trace: first.trace, sample: s })).code;
      codes['another trace'] = (await cad.refused('cad_light_frame', { project: dock.project, trace: 't-0000000000000000', sample: 1 })).code;
      assert.deepEqual(codes, { 'sample 0': 'noSample', [`sample ${last + 1}`]: 'noSample', 'another trace': 'traceNotFound' });
      return codes;
    });
    await c.check('T07', 'Tệp bị đổi: hash sai, dàn dòng lại, thiếu mẫu, thừa trường, số ngoài thang, sai schema đều bị từ chối', async () => {
      const said = first.sha256;
      const changed = (f) => {
        const t = JSON.parse(first.text);
        f(t);
        return JSON.stringify(t) + (first.text.endsWith('\n') ? '\n' : '');
      };
      const flipped = changed((t) => (t.outputs[last - 1] = 1 - t.outputs[last - 1]));
      const cases = {
        'digest of something else': [first.text, '0'.repeat(64)],
        'one output flipped, old digest': [flipped, said],
        'a blank put before it': [` ${first.text}`, said],
        'indented anew': [JSON.stringify(JSON.parse(first.text), null, 2), said],
        'one sample short': [changed((t) => t.outputs.pop())],
        'a field too many': [changed((t) => (t.voltage = 5))],
        'a sample off the scale': [changed((t) => (t.samples[0] = 101))],
        'another schema': [changed((t) => (t.schema = 'hsa.segment-trace'))],
        'a later version': [changed((t) => (t.version = 2))],
        'cut off': [first.text.slice(0, -20)],
        'no JSON': ['không phải JSON'],
      };
      const before = contents(store);
      const codes = {};
      for (const [name, [json, digest]] of Object.entries(cases)) codes[name] = (await cad.refused('cad_import_light_trace', { json, ...(digest && { sha256: digest }) })).code;
      assert.ok(same(changes(before, contents(store))), 'a file that was refused left something');
      for (const k of Object.keys(cases).slice(0, 4)) assert.equal(codes[k], 'traceAltered', k);
      return codes;
    });
    await c.check('T08', 'Dấu xuống dòng cuối bị lớp giữa đổi: hash dẫn về đúng byte gốc; không có hash thì là tệp khác', async () => {
      if (!/[^\r\n]\n$/.test(first.text)) throw new CannotRun('tệp được giao không kết thúc bằng một dấu xuống dòng');
      const bare = first.text.slice(0, -1);
      for (const json of [bare, `${bare}\r\n`]) {
        const t = await cad.call('cad_import_light_trace', { json, sha256: first.sha256 });
        assert.deepEqual([t.trace, t.sha256, t.already], [first.trace, first.sha256, true]);
      }
      // In a store of its own, so that the exercise keeps to its one file.
      const w = await open(trial.at('Kho thử xuống dòng', 'cad'), 'trace');
      const other = await w.call('cad_import_light_trace', { json: `${bare}\r\n` });
      await w.close();
      assert.equal(other.sha256, sha256(Buffer.from(`${bare}\r\n`)));
      const kept = contents(store).find((f) => f.path === `traces/${first.trace}.json`);
      assert.equal(kept.sha256, first.sha256, 'the file that is kept is not the one that was given');
      return { kept: kept.sha256, withoutDigest: other.sha256 };
    });

    if (!given.lab) c.leave('T09', 'Dữ liệu giả có hash tính lại: CAD nhận vì đúng hợp đồng, Mạch Lab chạy lại thì lộ', NOT_RUN, 'cần --lab');
    else
      await c.check('T09', 'Dữ liệu giả có hash tính lại: CAD nhận vì đúng hợp đồng, Mạch Lab chạy lại thì lộ', async () => {
        const lie = JSON.parse(first.text);
        lie.outputs[1] = 1;
        const forged = `${JSON.stringify(lie)}\n`;
        const own = trial.at('Kho thử dữ liệu giả', 'cad');
        const w = await open(own, 'trace');
        const t = await w.call('cad_import_light_trace', { json: forged, sha256: sha256(Buffer.from(forged)) });
        assert.notEqual(t.trace, first.trace);
        await w.close();
        const [bad, good] = [await lab.call('lab_verify_trace', { trace: lie }), await lab.call('lab_verify_trace', { trace: JSON.parse(first.text) })];
        assert.deepEqual([bad.ok, bad.firstMismatch, good.ok], [false, 2, true]);
        return { cadTakesIt: true, itSays: t.unlikeThresholds ?? null, machLab: { forged: bad.status, firstMismatch: bad.firstMismatch, original: good.status } };
      });

    await c.check('T13', 'Bảng đáp án bắt được dữ liệu sai: thiếu số 0 cuối, thừa một số, lật một số, đảo cả chuỗi; CAD từ chối tệp thiếu hoặc sai hash', async () => {
      const told = {};
      for (const { samples, outputs } of SERIES) {
        assert.deepEqual(byRule(samples), outputs, 'the table does not follow its own rule');
        agrees({ samples, outputs });
        const wrong = {
          'one short': { samples, outputs: outputs.slice(0, -1) },
          'one more': { samples, outputs: [...outputs, 0] },
          'one flipped': { samples, outputs: outputs.with(-1, 1 - outputs.at(-1)) },
          // Samples and outputs both: the outputs of the second series alone read the same from either end.
          'turned round': { samples: samples.toReversed(), outputs: outputs.toReversed() },
        };
        for (const [name, t] of Object.entries(wrong)) {
          assert.throws(() => agrees(t), undefined, `${name}: ${JSON.stringify(t)}`);
          told[name] = (told[name] ?? 0) + 1;
        }
        assert.notDeepEqual(byRule(samples.toReversed()), outputs.toReversed(), 'turned round, it would follow the rule as well');
      }
      // And CAD, which knows no table, refuses what its contract does not allow.
      const short = JSON.parse(first.text);
      short.outputs.pop();
      const codes = {
        'one output short': (await cad.refused('cad_import_light_trace', { json: `${JSON.stringify(short)}\n` })).code,
        'digest of the trace turned round': (await cad.refused('cad_import_light_trace', { json: first.text, sha256: first.sha256.split('').toReversed().join('') })).code,
      };
      const turned = JSON.parse(first.text);
      turned.outputs.reverse();
      codes['turned round, old digest'] = (await cad.refused('cad_import_light_trace', { json: `${JSON.stringify(turned)}\n`, sha256: first.sha256 })).code;
      assert.deepEqual(codes, { 'one output short': 'traceLength', 'digest of the trace turned round': 'traceAltered', 'turned round, old digest': 'traceAltered' });
      return { caughtByTheTable: told, refusedByCad: codes };
    });
    await c.check('T10', 'Đóng rồi mở lại, đổi sang client khác: cùng dự án, cùng dữ liệu, đường dẫn trang mới dùng được', async () => {
      const last = await cad.call('cad_open', { project: dock.project });
      await cad.close();
      client = await open(store, 'C2');
      const now = await client.call('cad_open', { project: dock.project });
      assert.deepEqual([now.version, now.contentHash], [last.version, last.contentHash]);
      const f = await client.call('cad_light_frame', { project: dock.project, trace: first.trace, sample: 2, stateOnly: true });
      assert.equal(f.led.on, first.content.outputs[1] === 1);
      const r = await get(f.page.split('#')[0]);
      assert.equal(r.status, 200, r.why);
      const again = await client.call('cad_import_light_trace', { json: first.text, sha256: first.sha256 });
      assert.equal(again.already, true);
      return { version: now.version, page: f.page };
    });
    await c.check('T11', 'Bài chung không lưu mốc, không xuất hồ sơ, không đụng dự án khác', async () => {
      const { projects } = await client.call('cad_list_projects');
      assert.deepEqual(projects.map((x) => x.project), [dock.project]);
      const now = await client.call('cad_open', { project: dock.project });
      assert.deepEqual(now.revisions, []);
      const made = contents(store).map((f) => f.path.split('/')[0]);
      assert.ok(!made.includes('exports'), made.join(' '));
      return { projects: 1, revisions: 0, folders: [...new Set(made)] };
    });
  } finally {
    for (const w of stillRunning()) await w.close().catch(() => w.kill());
    trial.remove();
  }
  return c.report({ evidence: facts.evidence, facts });
}

const report = await exercise();
finish('trace', report, given.out, [given.temp, given.programs, given.lab, given.trace, given.playwright], `${report.status} ${report.evidence ?? 'NONE'}`);
