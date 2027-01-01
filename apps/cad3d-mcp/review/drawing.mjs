// The page in a browser that takes its drawing away, and a frame that is older than the design.
//
//   node drawing.mjs --programs PLACE --temp FOLDER --playwright FOLDER [--browser CHANNEL|PROGRAM] --out FOLDER
//
// The drawing is taken away by the same extension of WebGL that the browsers have for it. That is what
// a browser does when its graphics driver starts anew, and it is no broken graphics card. The trace is
// written by hand from the rule of the exercise, and says so: no firmware runs here.

import assert from 'node:assert/strict';
import { mkdirSync, readFileSync } from 'node:fs';
import { parseArgs } from 'node:util';

import { browserOf, drawingNow, drawsWith, watchDrawing } from '../connect/browser.mjs';
import { Checks } from '../connect/checks.mjs';
import { finish } from '../connect/finish.mjs';
import { agrees } from '../connect/light.mjs';
import { programs, trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { sha256 } from '../connect/store.mjs';
import { Wire, stillRunning } from '../connect/wire.mjs';
import { settled } from '../scenario/stage.mjs';
import { shownAgain } from './recovery.mjs';
import { swept } from './tidy.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { programs: text, temp: text, playwright: text, browser: text, out: text } });
if (!given.programs || !given.temp || !given.playwright || !given.out) {
  console.error('node drawing.mjs --programs PLACE --temp FOLDER --playwright FOLDER [--browser CHANNEL|PROGRAM] --out FOLDER');
  process.exit(2);
}

const trial = trialFolder(given.temp);
const c = new Checks('drawing', redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, '<playwright>': given.playwright }));
const p = programs(given.programs);
const store = trial.at('Kho dự án', 'cad');
mkdirSync(store, { recursive: true });
mkdirSync(given.out, { recursive: true });
const facts = { trace: 'viết tay theo luật 40/60, không phải của firmware' };
let browser;
// Opened by the first check that needs it: a machine without one has these checks left out, not failed.
const opened = async () => {
  browser ??= await browserOf(given.playwright, given.browser);
  facts.browser ??= `${browser.browserType().name()} ${browser.version()}`;
  return browser;
};
try {
  const [cad, other] = await Promise.all(['C1', 'C2'].map((name) => Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(store)]), { name })));
  const dock = await cad.call('cad_create_lightdock', { name: 'Đèn mất hình' });
  const { project } = dock;
  const { spec } = dock.draft;
  const trace = await cad.call('cad_import_light_trace', { json: readFileSync(new URL('../connect/fixtures/light-51-twice.json', import.meta.url), 'utf8') });
  agrees(trace.content);
  const { page: address } = await cad.call('cad_light_frame', { project, trace: trace.trace, sample: 2, stateOnly: true });
  const [dark, lit] = [{ sample: 2, on: false }, { sample: 4, on: true }];

  const paged = async (work) => {
    const context = await (await opened()).newContext({ viewport: { width: 1440, height: 900 } });
    try {
      const page = await context.newPage();
      page.setDefaultTimeout(20_000);
      await watchDrawing(page);
      await page.goto(address);
      await settled(page);
      facts.drawsWith ??= await drawsWith(page);
      return await work(page);
    } finally {
      await context.close();
    }
  };
  const take = (page) =>
    page.evaluate(() => {
      window.drawing = document.querySelector('#model canvas').getContext('webgl2').getExtension('WEBGL_lose_context');
      window.drawing.loseContext();
      return Math.round(performance.now());
    });
  const turnTo = (page, sample) => page.locator('#trace-sample').fill(String(sample));
  const refused = async (what, ...args) => {
    const e = await shownAgain(...args).then(() => null, (x) => x);
    assert.ok(e, `${what}: went through`);
    return e;
  };

  await c.check('W01', 'Mất hình khi đang xem mẫu 2 rồi được trả lại: trong hạn, trang vẽ đúng mẫu 4 vừa chọn; ghi giờ mất và giờ có lại', () =>
    paged(async (page) => {
      const rounds = [];
      for (const [now, next] of [[dark, lit], [lit, dark]]) {
        await turnTo(page, now.sample);
        const first = await shownAgain(page, spec, now);
        const lostAt = await take(page);
        await page.waitForFunction(() => !document.getElementById('stage-note').hidden);
        const { note } = await drawingNow(page);
        assert.ok(note.startsWith('Không xem được 3D'), note);
        await turnTo(page, next.sample);
        await page.evaluate(() => setTimeout(() => window.drawing.restoreContext(), 1000));
        const again = await shownAgain(page, spec, next);
        assert.notEqual(sha256(again.png), sha256(first.png));
        rounds.push({ from: now.sample, to: next.sample, lostAtMs: lostAt, page: again.page.slice(-2), seenAfterMs: again.afterMs, says: again.says, pageSaidMeanwhile: note });
      }
      return { rounds, how: 'WEBGL_lose_context, không phải card đồ họa hỏng thật' };
    }),
  );

  await c.check('W02', 'Mất hình mà không bao giờ được trả lại: hết hạn là hỏng, dù trên trang vẫn chụp được một ảnh', () =>
    paged(async (page) => {
      await turnTo(page, lit.sample);
      await shownAgain(page, spec, lit);
      await take(page);
      await turnTo(page, dark.sample);
      // There is always some picture to be had, and it is none of the solid.
      const any = await page.locator('#model').screenshot();
      assert.ok(any.length > 0);
      const e = await refused('a page without a drawing', page, spec, dark, 3000);
      assert.equal(e.trouble, 'DRAWING_NOT_BACK', e.message);
      return { limitMs: 3000, code: e.trouble };
    }),
  );

  await c.check('W03', 'Trang còn đứng ở mẫu cũ, hoặc màu đèn không phải của mẫu đang ghi: không được nhận là hình của mẫu mới', () =>
    paged(async (page) => {
      await turnTo(page, dark.sample);
      await shownAgain(page, spec, dark);
      const stays = await refused('a page that stands at another sample', page, spec, lit, 1500);
      const colour = await refused('a lamp of another state', page, spec, { ...dark, on: true }, 1500);
      assert.deepEqual([stays.trouble, colour.trouble], ['FRAME_OLD', 'FRAME_OLD']);
      return { otherSample: stays.trouble, otherColour: colour.trouble };
    }),
  );

  await c.check('W04', 'Khung hình giữ lại từ trước một lần sửa: contentHash nói rõ là bản cũ; trang tự sang bản mới, đèn không đổi theo vỏ', () =>
    paged(async (page) => {
      const frame = (sample, more = {}) => cad.call('cad_light_frame', { project, trace: trace.trace, sample, ...more });
      const old = await frame(lit.sample);
      await turnTo(page, lit.sample);
      const before = await shownAgain(page, spec, lit);
      const { version } = await other.call('cad_open', { project });
      const q = await other.call('cad_propose', { project, version, set: { 'shell.width': 90 } });
      const now = await other.call('cad_apply', { project, proposal: q.proposal, version });
      const is = await frame(lit.sample);
      assert.notEqual(old.contentHash, now.contentHash);
      assert.deepEqual([is.contentHash, is.led.on, old.led.on], [now.contentHash, true, true]);
      const [was, sees] = [old, is].map((f) => sha256(f.images[0]));
      assert.notEqual(was, sees, 'the frame of the new version shows the old one');
      const wide = { ...spec, shell: { ...spec.shell, width: 90 } };
      const shown = await shownAgain(page, wide, lit);
      assert.notEqual(sha256(shown.png), sha256(before.png), 'the page still shows the old shell');
      return { kept: { version, contentHash: old.contentHash }, now: { version: now.version, contentHash: now.contentHash }, lamp: [old.led.on, is.led.on], pageFollowedAfterMs: shown.afterMs };
    }),
  );
} finally {
  await browser?.close();
  for (const w of stillRunning()) await w.close();
}
await swept(c, trial);
finish('drawing', c.report({ facts }), given.out, [given.temp, given.programs, given.playwright]);
