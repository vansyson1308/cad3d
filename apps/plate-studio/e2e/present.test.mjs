// MORPH ONE presented on a whole screen: every bar read from the picture's pixels in both views and
// on both grounds, the board beside it held against the file, its keys, the eye that stays where it
// was put, and the gaps side by side.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { NAMES, VIEWS, repainted, seen as read } from '../../cad3d-mcp/scenario/bars.mjs';
import { bare } from '../../cad3d-mcp/scenario/stage.mjs';
import { eventually, field, loads, seen, shot, start, type, unreachable } from './app.mjs';

const contract = (name) => fileURLToPath(new URL(`../../morph-one/tests/contracts/segment-trace-v1/${name}.json`, import.meta.url));
const asked = (p) => p.evaluate(() => Object.fromEntries(new URLSearchParams(location.hash.slice(1))));
const json = async (app, path) => (await fetch(`${app.url}api/${path}`)).json();
const open = (app, o = {}) => app.page({ path: 'digit.html', width: 1366, height: 768, ready: seen, ...o });
const on = (p) => p.evaluate(() => document.body.classList.contains('presenting'));
const text = (p, id) => p.locator(id).textContent();
/** What the kernel says of the bars as they stand, once it has said it. */
const met = async (p) => {
  await p.waitForFunction(() => !/đang/.test(document.getElementById('board-met').textContent));
  return (await text(p, '#board-met')).replaceAll('\u00a0', ' ');
};
/** A trace put into the program, and its file. */
async function kept(app, name) {
  const file = await readFile(contract(name), 'utf8');
  const r = await fetch(`${app.url}api/segment-traces`, { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: app.url.slice(0, -1) }, body: JSON.stringify({ text: file }) });
  assert.ok(r.ok, `${name}: ${r.status}`);
  return { id: `s-${createHash('sha256').update(file).digest('hex').slice(0, 16)}`, ...JSON.parse(file) };
}

test('a digit presented', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const up = await kept(app, 'fixture-0-9-0');
  const eights = await kept(app, 'fixture-two-eights');
  const p = await open(app);
  const { project: id } = await asked(p);
  const { draft: { spec } } = await json(app, `digits/${id}`);
  const link = (trace, more = '') => `digit.html#project=${id}&trace=${trace.id}&sample=1${more}`;
  await loads(() => p.goto(app.url + link(up)));
  await loads(() => p.reload());
  await seen(p);

  await t.test('from above and from the side, on light and on dark, each bar shows its bit', async () => {
    await p.locator('#present').click();
    assert.ok(await on(p));
    await eventually(async () => assert.equal((await asked(p)).show, '1'));
    for (const [ground, view] of [['dark', 'show'], ['dark', 'top'], ['light', 'show'], ['light', 'top']]) {
      if ((await p.evaluate(() => document.body.classList.contains('on-dark'))) !== (ground === 'dark')) await p.keyboard.press('n');
      await p.keyboard.press(view === 'top' ? '1' : '2');
      await p.keyboard.press('Home');
      const got = [];
      for (let n = 1; n <= up.masks.length; n += 1) {
        assert.match(await text(p, '#board-at'), new RegExp(`^Mẫu ${n}/11 `));
        const png = await bare(p);
        got.push(read(png, spec, { ground: [2, 240], view: VIEWS[view] }).mask);
        // The reading itself: the same picture with other sides up is told apart.
        if (n === 4) for (const other of [127, 0, 112]) assert.equal(read(repainted(png, spec, other, { ground: [2, 240], view: VIEWS[view] }), spec, { ground: [2, 240], view: VIEWS[view] }).mask, other);
        await p.keyboard.press('ArrowRight');
      }
      assert.deepEqual(got, up.masks, `${view} on ${ground}`);
      await p.keyboard.press('Home');
      await p.keyboard.press('ArrowRight');
      await shot(p, `trinh-chieu-${ground}-${view}`);
    }
    // A picture from the side is not taken for one from above.
    await p.keyboard.press('2');
    const aside = await bare(p);
    assert.throws(() => read(aside, spec, { ground: [2, 240], view: VIEWS.top }), /not the digit of these figures seen that way/);
  });

  await t.test('the board says what the file says, pin by pin', async () => {
    await p.keyboard.press('Home');
    for (let n = 1; n <= up.masks.length; n += 1) {
      const mask = up.masks[n - 1];
      assert.equal(await text(p, '#board-digit'), String(up.digits[n - 1]));
      assert.equal(await text(p, '#board-mask b'), String(mask));
      assert.equal(await text(p, '#board-mask small'), `gfedcba ${mask.toString(2).padStart(7, '0')}`);
      assert.deepEqual(await p.locator('#board-pins tbody tr').evaluateAll((rows) => rows.map((r) => [...r.children].map((c) => c.textContent))),
        NAMES.map((name, k) => ((mask >> k) & 1 ? [name, up.pins[k], 'cao (1)', 'sáng', '0°'] : [name, up.pins[k], 'thấp (0)', 'tối', '180°'])));
      await p.keyboard.press('ArrowRight');
    }
    assert.match(await text(p, '#board-about'), /Dữ liệu thử viết tay.*Không phải bo thật, không theo thời gian thực/);
    assert.equal(await text(p, '#trace-label'), 'Dữ liệu thử');
    assert.equal((await json(app, `digits/${id}`)).version, 1, 'presenting changed the digit');
  });

  await t.test('keys turn the bars, play and stop, and leave alone what has the keyboard', async () => {
    await p.keyboard.press('Home');
    await p.keyboard.press('ArrowRight');
    // From 0 to 1 four bars go dark: a, d, e and f.
    await p.keyboard.press('ArrowDown');
    await p.keyboard.press('ArrowDown');
    assert.match(await text(p, '#board-at'), /^Mẫu 2\/11 • lật 170°: a, d, e, f$/);
    assert.equal(await text(p, '[data-angle="a"]'), '170°');
    assert.equal(await text(p, '[data-angle="b"]'), '0°');
    await p.keyboard.press('ArrowUp');
    await p.keyboard.press('ArrowUp');
    await p.keyboard.press('ArrowUp');
    assert.equal(await text(p, '#turn-now'), '180°');
    // On a button the space bar presses it, once.
    await p.locator('#ground').focus();
    const was = await p.evaluate(() => document.body.classList.contains('on-dark'));
    await p.keyboard.press(' ');
    assert.equal(await p.evaluate(() => document.body.classList.contains('on-dark')), !was);
    assert.equal(await text(p, '#trace-play'), 'Phát lại');
    // On a slider the arrows along it are the slider's, and no other key.
    await p.locator('#turn').focus();
    await p.keyboard.press('ArrowLeft');
    assert.equal(await text(p, '#turn-now'), '179°');
    await p.keyboard.press('ArrowDown');
    assert.equal(await text(p, '#turn-now'), '174°');
    const ground = () => p.evaluate(() => document.body.classList.contains('on-dark'));
    const lit = await ground();
    await p.keyboard.press('n');
    assert.equal(await ground(), !lit);
    // On a box to tick, the space bar is its own, and the rest goes on.
    const box = p.locator('#letters');
    await box.focus();
    const ticked = await box.isChecked();
    await p.keyboard.press(' ');
    assert.deepEqual([await box.isChecked(), await text(p, '#trace-play')], [!ticked, 'Phát lại']);
    await p.keyboard.press(' ');
    await p.keyboard.press('n');
    assert.equal(await ground(), lit);
    await p.keyboard.press('ArrowRight');
    assert.match(await text(p, '#board-at'), /^Mẫu 3\/11 /);
    await p.keyboard.press('ArrowLeft');
    // Tilted while they turn, the bars stand at whole degrees again.
    await p.keyboard.press('Home');
    await p.locator('#model canvas').focus();
    await p.keyboard.press(' ');
    await p.waitForFunction(() => /lật \d/.test(document.getElementById('board-at').textContent));
    await p.keyboard.press('ArrowDown');
    assert.equal(await text(p, '#trace-play'), 'Phát lại');
    assert.match(await text(p, '#turn-now'), /^\d+°$/);
    // On the picture they are the presentation's, and the eye stays.
    await p.locator('#model canvas').focus();
    await p.keyboard.press('End');
    assert.match(await text(p, '#board-at'), /^Mẫu 11\/11 /);
    await p.keyboard.press('Home');
    await p.keyboard.press(' ');
    assert.equal(await text(p, '#trace-play'), 'Dừng');
    await p.waitForFunction(() => /^Mẫu 2\//.test(document.getElementById('board-at').textContent));
    await p.keyboard.press(' ');
    assert.equal(await text(p, '#trace-play'), 'Phát lại');
    assert.match(await met(p), /^Ở góc này: không thanh nào/);
    await p.keyboard.press('Escape');
    assert.equal(await on(p), false);
    await eventually(async () => assert.equal((await asked(p)).show, undefined));
    // Out of it the same keys do nothing.
    const at = await text(p, '#trace-now');
    await p.keyboard.press('Home');
    await p.keyboard.press('n');
    await p.keyboard.press('Escape');
    assert.deepEqual([await text(p, '#trace-now'), await on(p)], [at, false]);
  });

  await t.test('the eye stays where it was put, whatever sample or trace is shown', async () => {
    await p.locator('[data-sample="3"]').click();
    await p.locator('#look-show').click();
    const { x, y, width, height } = await p.locator('#model canvas').boundingBox();
    await p.mouse.move(x + width / 2, y + height / 2);
    await p.mouse.down();
    await p.mouse.move(x + width / 2 + 60, y + height / 2 + 30, { steps: 4 });
    await p.mouse.up();
    await p.mouse.wheel(0, -300);
    await p.mouse.move(1, 1);
    const put = await bare(p);
    for (const n of [4, 11, 1, 3]) await p.locator(`[data-sample="${n}"]`).click();
    assert.deepEqual(await bare(p), put, 'another sample moved the eye');
    // Another trace and back, and there and back through the presentation.
    await p.locator('#trace-after').selectOption(eights.id);
    await p.locator('#trace-after').selectOption(up.id);
    await p.locator('[data-sample="3"]').click();
    await p.locator('#present').click();
    await p.keyboard.press('Escape');
    assert.deepEqual(await bare(p), put, 'another trace or the presentation moved the eye');
    // Figures that make no shape for a while take the picture away, not the way it is looked at.
    await type(p, 'tray.depth', '3');
    await seen(p);
    await p.locator('#stage-note.is-blank').waitFor();
    await p.locator('#drop').click();
    await seen(p);
    await p.locator('#stage-note').waitFor({ state: 'hidden' });
    await p.mouse.move(1, 1);
    assert.deepEqual(await bare(p), put, 'a shape that came back is looked at anew');
  });

  await t.test('two eights in a row: nothing turns while they are presented', async () => {
    const q = await open(app, { path: link(eights, '&show=1') });
    assert.ok(await on(q), 'the address asks for it');
    const same = eights.masks.findIndex((m, i) => i > 0 && m === eights.masks[i - 1]) + 1;
    assert.deepEqual([eights.digits[same - 2], eights.digits[same - 1]], [8, 8]);
    for (let n = 1; n < same - 1; n += 1) await q.keyboard.press('ArrowRight');
    const first = await bare(q);
    // It is played from the one eight to the other: at no moment has any bar another angle.
    await q.evaluate(() => {
      window.angles = new Set();
      const look = () => {
        window.angles.add([...document.querySelectorAll('[data-angle]')].map((c) => c.textContent).join());
        requestAnimationFrame(look);
      };
      look();
    });
    await q.keyboard.press(' ');
    await q.waitForFunction((n) => document.getElementById('board-at').textContent.startsWith(`Mẫu ${n}/`), same);
    await q.keyboard.press(' ');
    assert.deepEqual(await q.evaluate(() => [...window.angles]), [Array(7).fill('0°').join()]);
    assert.match(await text(q, '#board-at'), /như mẫu trước, không thanh nào lật$/);
    assert.ok(await q.locator('#turn').isDisabled());
    assert.deepEqual(await bare(q), first);
    await q.close();
  });

  await t.test('for who asks for less motion the bars go over at once', async () => {
    const q = await open(app, { path: link(up, '&show=1'), context: { reducedMotion: 'reduce' } });
    await q.evaluate(() => {
      window.turns = new Set();
      new MutationObserver(() => window.turns.add(document.getElementById('turn-now').textContent)).observe(document.getElementById('turn-now'), { childList: true, characterData: true, subtree: true });
    });
    await q.keyboard.press(' ');
    await q.waitForFunction(() => /^Mẫu 3\//.test(document.getElementById('board-at').textContent));
    await q.keyboard.press(' ');
    assert.deepEqual(await q.evaluate(() => [...window.turns]), ['180°']);
    await q.close();
  });

  await t.test('bars that run into each other are told of in the presentation too', async () => {
    await type(p, 'bar.gap', '2');
    await seen(p);
    await p.locator('[data-sample="9"]').click();
    await p.locator('#present').click();
    for (let i = 0; i < 18; i += 1) await p.keyboard.press('ArrowDown');
    assert.equal(await met(p), 'Ở góc này: thanh d và thanh e chiếm chung 0,67 mm³; thanh e và thanh g chiếm chung 0,67 mm³; thanh f và thanh g chiếm chung 0,67 mm³.');
    assert.equal(await p.locator('#board-met').getAttribute('class'), 'is-bad');
    // What is typed and not stored is told of there as well.
    assert.ok(await p.locator('#pending').isVisible());
    await shot(p, 'trinh-chieu-va-cham');
    await p.keyboard.press('Escape');
    await p.locator('#drop').click();
    await seen(p);
  });

  await t.test('2, 3.5 and 3.6 mm side by side: one stand, the turn in steps, and the whole of it', async () => {
    await p.locator('#weigh').click();
    await p.locator('#gaps-table:not([aria-busy])').waitFor();
    const rows = await p.locator('#gaps-table tbody tr').evaluateAll((all) => all.map((r) => [...r.children].map((c) => c.textContent.replaceAll('\u00a0', ' '))));
    // At rest two sloped ends face each other √2 times the gap apart. Edge on, half the thickness of
    // a bar stands out on both sides of its axis, and what is left between two points turned alike is
    // √2 times the gap less that half.
    const said = (v) => v.toFixed(2).replace('.', ',');
    const half = spec.bar.thickness / 2;
    const expected = [2, 3.5, 3.6].map((gap) => {
      const least = Math.SQRT2 * (gap - half);
      return [`hở ${said(Math.SQRT2 * gap)} mm`, least > 0 ? `hở ${said(least)} mma – b ở 90°` : null, least > 0 ? 'tách rời' : 'chạm nhau', least >= spec.rules.minGap ? 'đạt' : 'chưa đạt'];
    });
    assert.deepEqual(rows.map((r) => r[0]), ['2 mm', '3,5 mm', '3,6 mmđang xem']);
    rows.forEach((r, i) => {
      const [rest, steps, whole, rule] = expected[i];
      assert.deepEqual([r[1], r[3], r[5]], [rest, whole, rule]);
      if (steps) assert.equal(r[2], steps);
      else assert.match(r[2], /^giao 0,67 mm³a – b ở 90°$/);
    });
    assert.match(await text(p, '#gaps-word'), /không đổi dự án và không chọn khe/);
    await shot(p, 'so-khe');
    await p.keyboard.press('Escape');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    assert.deepEqual([(await json(app, `digits/${id}`)).version, await field(p, 'bar.gap').inputValue()], [1, '3,6']);
    assert.ok(await p.locator('#pending').isHidden(), 'the comparison typed something');
  });

  await t.test('a gap that cannot be examined says so in its own row, and the others go on', async () => {
    let n = 0;
    const all = `**/api/digits/${id}/*`;
    await p.route(all, (r) => {
      if (r.request().postDataJSON()?.set?.['bar.gap'] !== 3.5) return r.continue();
      n += 1;
      return r.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ error: { code: 'failed', message: 'Kernel dừng.' } }) });
    });
    await p.locator('#weigh').click();
    await p.locator('#gaps-table:not([aria-busy])').waitFor();
    assert.ok(n > 0);
    const rows = await p.locator('#gaps-table tbody tr').evaluateAll((a) => a.map((r) => r.textContent.replaceAll('\u00a0', ' ')));
    assert.match(rows[1], /^3,5 mmChưa soát được\. Kernel dừng\./);
    assert.match(rows[0], /chạm nhau/);
    assert.match(rows[2], /tách rời/);
    await p.unroute(all);
    await p.keyboard.press('Escape');
  });

  await t.test('16:9 on a wide screen, one column on one held upright, and nothing out of reach', async () => {
    for (const [width, height] of [[1366, 768], [1920, 1080], [1440, 900], [1024, 768], [844, 390], [390, 844], [360, 640]]) {
      const q = await open(app, { width, height, path: link(up, '&show=1') });
      const m = await q.evaluate(() => {
        const of = (e) => {
          const { x, y, width, height } = document.querySelector(e).getBoundingClientRect();
          return { x, y, width, height };
        };
        return { frame: of('.middle'), stage: of('.stage'), board: of('#board'), player: of('#player'), over: document.documentElement.scrollWidth > innerWidth };
      });
      const at = `${width} × ${height}`;
      assert.ok(!m.over, at);
      if (width > height) {
        assert.ok(Math.abs(m.frame.width / m.frame.height - 16 / 9) < 0.01, `${at}: ${m.frame.width} × ${m.frame.height}`);
        assert.ok(Math.abs(m.frame.width - width) < 1 || Math.abs(m.frame.height - height) < 1, `${at}: the frame does not fill the screen`);
        assert.ok(m.stage.width > 0.6 * m.frame.width, at);
        // That it is a playback and no board is read without scrolling.
        const said = await q.locator('#board-about').boundingBox();
        assert.ok(said.height > 0 && said.y + said.height <= m.frame.y + m.frame.height + 0.5, `${at}: ${JSON.stringify(said)}`);
      } else {
        assert.ok(m.frame.width === width && m.stage.width === width && m.stage.height >= 0.4 * height, at);
      }
      assert.deepEqual(await unreachable(q), [], at);
      await shot(q, `trinh-chieu-man-${width}x${height}`);
      await q.close();
    }
  });
});
