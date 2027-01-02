// The MORPH ONE page: seven bars turned by the masks of a segment trace, stopped on their way, run
// into each other on purpose and put right, with an agent at work on the same digit.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { repainted, seen as read } from '../../cad3d-mcp/scenario/bars.mjs';
import { Client } from '../../cad3d-mcp/scenario/client.mjs';
import { bare, dragged, photographed, settled } from '../../cad3d-mcp/scenario/stage.mjs';
import { SCREENS, download, eventually, field, findings, followed, loads, outAndIn, seen, shot, start, type, unreachable, verify } from './app.mjs';
import { unzip } from './zip.mjs';

const contract = (name) => fileURLToPath(new URL(`../../morph-one/tests/contracts/segment-trace-v1/${name}.json`, import.meta.url));
const UP = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111, 63];
const DOWN = [63, 111, 127, 7, 125, 109, 102, 79, 91, 6, 63];

const lead = (p) => p.locator('.headline .lead').textContent();
const json = async (app, path) => (await fetch(`${app.url}api/${path}`)).json();
const asked = (p) => p.evaluate(() => Object.fromEntries(new URLSearchParams(location.hash.slice(1))));
const notice = (p) => p.locator('#notice');
const now = (p) => p.locator('#trace-now').textContent();
/** What the page says the bars run into as they stand, once the kernel has said it. */
async function stand(p, start) {
  await p.waitForFunction((s) => {
    const text = document.getElementById('pose-now')?.textContent ?? '';
    return text.startsWith(s) && !text.includes('đang');
  }, start);
  return (await p.locator('#pose-now').textContent()).replaceAll('\u00a0', ' ');
}
const open = (app, o = {}) => app.page({ path: 'digit.html', ready: seen, ...o });
/** Brings a file in, and waits until the page shows it: until then the trace before is played. */
async function bring(p, name) {
  const id = `s-${createHash('sha256').update(await readFile(contract(name))).digest('hex').slice(0, 16)}`;
  await p.locator('#trace-file').setInputFiles(contract(name));
  await p.waitForFunction((want) => document.getElementById('trace-after').value === want, id);
  assert.match(await now(p), /^Mẫu 1\//);
}

test('a digit on its page', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await open(app);
  const id = (await asked(p)).project;
  const stored = () => json(app, `digits/${id}`);
  const { draft: { spec } } = await stored();

  await t.test('it opens with a digit that turns freely, and says how it was tried', async () => {
    assert.equal(await lead(p), 'Không thấy va chạm ở các góc đã thử');
    const said = await p.locator('#results').textContent();
    assert.match(said, /Đã thử cách nhau 5°, 37 góc mỗi lượt lật, 1739 tư thế/);
    assert.match(said, /Thử từng góc chưa chứng minh toàn hành trình/);
    assert.match(said, /không phải cam kết chế tạo/);
    assert.match(await now(p), /Nạp tệp hsa\.segment-trace/);
    assert.ok(await p.locator('#trace-play').isDisabled());
    assert.doesNotMatch(await p.locator('body').innerText(), /false|undefined|NaN|\[object/);
    // No trace, no mask: every bar shows the side it was made with.
    await settled(p);
    assert.equal(read(await bare(p), spec).mask, 127);
  });

  await t.test('each sample shows exactly the bars of its mask, forward and back', async () => {
    for (const [name, masks] of [['fixture-0-9-0', UP], ['fixture-0-9-0-reversed', DOWN]]) {
      await bring(p, name);
      await notice(p).filter({ hasText: 'Đã nạp trace (Dữ liệu thử)' }).waitFor();
      await eventually(async () => assert.match(await now(p), /^Mẫu 1\/11 • gửi số 0 • mặt nạ 63 • sáng abcdef$/));
      const got = [];
      for (const sample of masks.keys().map((i) => i + 1)) got.push(read(await photographed(p, sample), spec).mask);
      assert.deepEqual(got, masks);
    }
    assert.equal(await p.locator('#trace-label').textContent(), 'Dữ liệu thử');
    assert.equal((await stored()).version, 1, 'playing changed the digit');
  });

  await t.test('a picture that does not show the mask is told apart', async () => {
    await p.locator('#trace-sample').fill('4');
    const png = await bare(p);
    assert.equal(read(png, spec).mask, 7);
    for (const other of [127, 0, 112]) assert.equal(read(repainted(png, spec, other), spec).mask, other);
  });

  await t.test('two eights in a row turn nothing', async () => {
    await bring(p, 'fixture-two-eights');
    const { digits, masks } = JSON.parse(await readFile(contract('fixture-two-eights'), 'utf8'));
    const second = digits.findIndex((d, i) => d === 8 && digits[i - 1] === 8) + 1;
    assert.ok(second > 1 && masks[second - 1] === 127);
    const first = await photographed(p, second - 1);
    assert.deepEqual(await photographed(p, second), first);
    assert.match(await p.locator('#turn-who').textContent(), /không lật/);
    assert.ok(await p.locator('#turn').isDisabled());
  });

  await t.test('a mask unlike its digit is shown as it is, with a warning', async () => {
    await bring(p, 'fixture-odd-mask');
    assert.ok(await p.locator('#odd').isHidden());
    assert.equal(read(await photographed(p, 2), spec).mask, 39);
    assert.equal(await p.locator('#odd').textContent(), 'Mặt nạ 39 khác hình quen thuộc của số 7. Đang hiện đúng mặt nạ quan sát được.');
    assert.match(await p.locator('.strip .is-odd').getAttribute('aria-label'), /Mẫu 2: gửi số 7, mặt nạ 39, sáng abcf, khác hình quen thuộc/);
    await shot(p, 'digit-1-mat-na-la');
    assert.equal(read(await photographed(p, 3), spec).mask, 7);
    assert.ok(await p.locator('#odd').isHidden());
  });

  await t.test('the turn is stopped at any angle, and the kernel says what the bars meet there', async () => {
    const { traces } = await json(app, 'segment-traces');
    const up = traces.find((x) => String(x.masks) === String(UP));
    await p.locator('#trace-after').selectOption(up.id);
    await p.locator('[data-sample="9"]').click();
    assert.equal(await p.locator('#turn-who').textContent(), 'đang lật: d, e, f, g');
    await p.locator('#turn').fill('90');
    assert.equal(await stand(p, 'Mẫu 9, lật 90°'), 'Mẫu 9, lật 90°: không thanh nào chiếm chỗ của thanh khác hay của khung.');
    await eventually(async () => {
      const { sample, turn } = await asked(p);
      assert.deepEqual([sample, turn], ['9', '90']);
    });
    await type(p, 'bar.gap', '2');
    await seen(p);
    assert.equal(await lead(p), 'Có chỗ chưa đạt: 8 lỗi');
    assert.match(await findings(p).first().textContent(), /Thanh a đụng thanh b\s*0,67\smm³/);
    assert.equal(await stand(p, 'Mẫu 9, lật 90°'), 'Mẫu 9, lật 90°: thanh d và thanh e chiếm chung 0,67 mm³; thanh e và thanh g chiếm chung 0,67 mm³; thanh f và thanh g chiếm chung 0,67 mm³.');
    // One way of turning both brings them together only from 70° to 110°, the other from 45°.
    assert.match(await findings(p).first().locator('button').evaluate((b) => (b.click(), document.querySelector('.finding-more').textContent)), /từ 45\u00a0?° tới 135/);
    await findings(p).first().locator('[aria-expanded]').click();
    assert.match(await p.locator('#motion li').first().textContent(), /đụng từ 45\s?° tới 135\s?°/);
    // A list the reader has opened stays open while the angle is changed.
    const others = p.locator('#motion details');
    await others.locator('summary').click();
    assert.equal(await others.locator('li').count(), 9);
    await p.locator('#turn').fill('95');
    await stand(p, 'Mẫu 9, lật 95°');
    assert.ok(await others.evaluate((d) => d.open));
    await p.locator('#turn').fill('90');
    await stand(p, 'Mẫu 9, lật 90°');
    await p.locator('#look-iso').click();
    await shot(p, 'digit-2-va-cham');
    // Two points turned alike come nearer by half the thickness times the sine of the angle: more
    // than the 2 mm between them at 60°, less at 30°.
    await p.locator('#turn').fill('60');
    assert.match(await stand(p, 'Mẫu 9, lật 60°'), /thanh e và thanh g chiếm chung/);
    await p.locator('#turn').fill('30');
    assert.match(await stand(p, 'Mẫu 9, lật 30°'), /không thanh nào/);
    await type(p, 'bar.gap', '3,5');
    await seen(p);
    assert.equal(await lead(p), 'Không thấy va chạm ở các góc đã thử');
    await p.locator('#turn').fill('90');
    assert.match(await stand(p, 'Mẫu 9, lật 90°'), /không thanh nào/);
    await p.locator('#apply').click();
    await p.locator('#pending').waitFor({ state: 'hidden' });
    assert.equal((await stored()).draft.spec.bar.gap, 3.5);
    await p.locator('#undo').click();
    await eventually(async () => assert.equal(await field(p, 'bar.gap').inputValue(), '3,6'));
    await seen(p);
    await p.locator('#look-top').click();
  });

  await t.test('the rooms the bars sweep are drawn round them', async () => {
    await p.locator('[data-sample="9"]').click();
    const without = await bare(p);
    await p.locator('#swept').check();
    const swept = await bare(p);
    assert.notDeepEqual(swept, without);
    await shot(p, 'digit-3-vung-quet');
    await p.locator('#swept').uncheck();
    assert.deepEqual(await bare(p), without);
  });

  await t.test('it plays to the end by itself, and can be stopped on the way', async () => {
    await p.locator('[data-sample="1"]').click();
    await p.locator('#trace-play').click();
    await p.waitForFunction(() => document.getElementById('trace-now').textContent.startsWith('Mẫu 2/') && Number(document.getElementById('turn').value) > 20);
    await p.locator('#trace-play').click();
    const angle = Number(await p.locator('#turn').inputValue());
    assert.ok(angle > 20 && angle <= 180);
    // It stands at the whole degree that is said, tried, and put into the address.
    assert.equal(await p.locator('#turn-now').textContent(), `${angle}°`);
    await stand(p, `Mẫu 2, lật ${angle}°`);
    await eventually(async () => assert.equal((await asked(p)).turn ?? '180', String(angle)));
    await p.waitForTimeout(300);
    assert.equal(Number(await p.locator('#turn').inputValue()), angle, 'it went on after it was stopped');
    await p.locator('[data-sample="10"]').click();
    await p.locator('#trace-play').click();
    await p.waitForFunction(() => document.getElementById('trace-now').textContent.startsWith('Mẫu 11/11') && document.getElementById('trace-play').textContent === 'Phát lại');
    assert.equal(read(await bare(p), spec).mask, 63);
  });

  await t.test('what the address says is shown again', async () => {
    const { traces } = await json(app, 'segment-traces');
    const up = traces.find((x) => String(x.masks) === String(UP));
    const q = await open(app, { path: `digit.html#project=${id}&trace=${up.id}&sample=2&turn=45` });
    assert.match(await now(q), /^Mẫu 2\/11 • gửi số 1 • mặt nạ 6 • sáng bc$/);
    assert.equal(await q.locator('#turn').inputValue(), '45');
    for (const [hash, says] of [[`project=${id}&trace=${up.id}&sample=99&turn=999`, /^Mẫu 11\/11/], [`project=${id}&trace=${up.id}&sample=x&turn=x`, /^Mẫu 1\/11/]]) {
      await q.evaluate((to) => (location.hash = to), hash);
      await eventually(async () => assert.match(await now(q), says));
      assert.equal(await q.locator('#turn').inputValue(), '180');
    }
    // The page writes what it shows into the address a little late. Written over a link followed
    // just now, before the page has heard of it, that must not lose the link.
    await followed(q, `project=${id}&trace=${up.id}&sample=5&turn=30`);
    await eventually(async () => assert.match(await now(q), /^Mẫu 5\/11/));
    assert.equal(await q.locator('#turn').inputValue(), '30');
    await eventually(async () => assert.deepEqual([(await asked(q)).sample, (await asked(q)).turn], ['5', '30']));
    await q.close();
  });

  await t.test('an angle between two degrees is said, tried and kept as it is', async () => {
    const { traces } = await json(app, 'segment-traces');
    const up = traces.find((x) => String(x.masks) === String(UP));
    const q = await open(app, { path: `digit.html#project=${id}&trace=${up.id}&sample=2&turn=41.7` });
    assert.equal(await q.locator('#turn-now').textContent(), '41,7°');
    await stand(q, 'Mẫu 2, lật 41,7°');
    await eventually(async () => assert.equal((await asked(q)).turn, '41.7'));
    await q.close();
  });

  // Some browsers let a page change its address a hundred times in half a minute and then throw.
  await t.test('a slider held and moved does not run out of changes of the address', async () => {
    const { traces } = await json(app, 'segment-traces');
    const up = traces.find((x) => String(x.masks) === String(UP));
    const q = await open(app, { path: `digit.html#project=${id}&trace=${up.id}&sample=2` });
    const drag = (to) => q.evaluate(async (last) => {
      const way = document.getElementById('turn');
      const t0 = performance.now();
      for (let i = 0; i <= 90; i += 1) {
        way.value = last - 90 + i;
        way.dispatchEvent(new Event('input', { bubbles: true }));
        await new Promise((ok) => setTimeout(ok, 8));
      }
      return performance.now() - t0;
    }, to);
    await q.evaluate(() => {
      window.changes = 0;
      const was = history.replaceState.bind(history);
      history.replaceState = (...a) => {
        window.changes += 1;
        if (window.shut) throw new DOMException('too many', 'SecurityError');
        was(...a);
      };
    });
    const took = await drag(120);
    await eventually(async () => assert.equal((await asked(q)).turn, '120'));
    const changes = await q.evaluate(() => window.changes);
    assert.ok(changes <= took / 500 + 2, `${changes} changes in ${took.toFixed()} ms`);
    // And should a browser refuse all the same, only the address stays behind.
    await q.evaluate(() => (window.shut = true));
    await drag(150);
    await stand(q, 'Mẫu 2, lật 150°');
    assert.equal(await q.locator('#turn-now').textContent(), '150°');
    assert.equal((await asked(q)).turn, '120');
    await q.close();
  });

  await t.test('figures that make no shape leave the stand unknown, and it says so', async () => {
    const { traces } = await json(app, 'segment-traces');
    const up = traces.find((x) => String(x.masks) === String(UP));
    const q = await open(app, { path: `digit.html#project=${id}&trace=${up.id}&sample=2&turn=90` });
    await stand(q, 'Mẫu 2, lật 90°');
    await type(q, 'tray.depth', '2');
    await eventually(async () => assert.equal(await q.locator('#pose-now').textContent(), 'Mẫu 2, lật 90°: chưa có khối để soát góc này.'));
    await type(q, 'tray.depth', '7');
    assert.match(await stand(q, 'Mẫu 2, lật 90°'), /không thanh nào/);
    await q.close();
  });

  await t.test('a hand that drags is not overtaken by answers that come late', async () => {
    const { traces } = await json(app, 'segment-traces');
    await p.locator('#trace-after').selectOption(traces.find((x) => String(x.masks) === String(UP)).id);
    const text = JSON.stringify({ ...JSON.parse(await readFile(contract('fixture-two-eights'), 'utf8')), digits: Array(24).fill(2), masks: Array(24).fill(91) });
    const r = await dragged(p, async () => {
      const a = await fetch(`${app.url}api/segment-traces`, { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: app.url.slice(0, -1) }, body: JSON.stringify({ text }) });
      assert.equal(a.status, 201);
    }, '**/api/segment-traces');
    assert.match(r.shows.says, /^Mẫu 7\/11 • gửi số 6 • mặt nạ 125/);
    assert.equal(read(await bare(p), spec).mask, 125);
  });

  await t.test('a file that is not the contract is refused and leaves nothing', async () => {
    const before = (await json(app, 'segment-traces')).traces.length;
    const whole = JSON.parse(await readFile(contract('fixture-0-9-0'), 'utf8'));
    for (const [body, says] of [[JSON.stringify({ ...whole, masks: whole.masks.slice(1) }), /./], [`${' '.repeat(70_000)}{}`, /64 KiB/], ['{', /./]]) {
      await notice(p).evaluate((e) => (e.hidden = true));
      await p.locator('#trace-file').setInputFiles({ name: 'hong.json', mimeType: 'application/json', buffer: Buffer.from(body) });
      await p.locator('#notice.is-bad').waitFor();
      assert.match(await notice(p).textContent(), says);
    }
    assert.equal((await json(app, 'segment-traces')).traces.length, before);
  });

  await t.test('no control lies over another or runs out of sight, on a desk or in a hand', async () => {
    // The most samples a trace can have.
    const { traces } = await json(app, 'segment-traces');
    const { id: most } = traces.find((x) => x.masks.length === 24);
    const { id: strange } = traces.find((x) => x.unlikeDigits.length > 0);
    for (const [width, height] of SCREENS) {
      const q = await open(app, { width, height, path: `digit.html#project=${id}&trace=${most}&sample=2` });
      const over = await q.evaluate(() => {
        const all = [...document.querySelectorAll('.tools :is(button, input), .player :is(button, input:not(.sr), select, output, .now, .badge)')]
          .map((e) => ({ e, b: e.getBoundingClientRect() })).filter(({ b }) => b.width > 0);
        const out = all.filter(({ e, b }) => !e.closest('.strip') && (b.left < 0 || b.right > innerWidth)).map(({ e }) => `${e.id} runs out`);
        all.forEach((one, i) => all.slice(i + 1).forEach((other) => {
          const wide = Math.min(one.b.right, other.b.right) - Math.max(one.b.left, other.b.left);
          const high = Math.min(one.b.bottom, other.b.bottom) - Math.max(one.b.top, other.b.top);
          if (wide > 1 && high > 1 && !one.e.contains(other.e)) out.push(`${one.e.id} × ${other.e.id}`);
        }));
        if (document.documentElement.scrollWidth > innerWidth) out.push('the page runs over');
        return out;
      });
      assert.deepEqual(over, [], `${width} × ${height}`);
      const seenCell = await q.evaluate(() => {
        const [cell, strip] = [document.querySelector('.strip [aria-current]'), document.getElementById('strip')].map((e) => e.getBoundingClientRect());
        return cell.left >= strip.left - 1 && cell.right <= strip.right + 1;
      });
      assert.ok(seenCell, `${width} × ${height}: the sample shown is out of sight in the strip`);
      await shot(q, `digit-4-man-${width}x${height}`);
      // With a warning too, which takes a line more.
      await q.locator('#trace-after').selectOption(strange);
      await q.locator('.strip [data-sample="2"]').click();
      await q.locator('#odd').waitFor();
      assert.deepEqual(await unreachable(q), [], `${width} × ${height}`);
      await q.close();
    }
  });
});

/** Saves the draft as a milestone called `name`. */
async function keep(p, name) {
  await p.locator('#keep').click();
  await p.locator('#revision-name').fill(name);
  await p.keyboard.press('Enter');
  await p.locator('#dialog').waitFor({ state: 'hidden' });
}
const change = async (p, path, value) => {
  await type(p, path, value);
  await p.locator('#apply:enabled').click();
  await p.locator('#pending').waitFor({ state: 'hidden' });
  await seen(p);
};
/** What the program says of a package once it has opened it: the solids in its files and the bars. */
async function packed(file) {
  const told = await verify(file);
  assert.match(told, /^Gói MORPH ONE nguyên vẹn: /);
  return {
    // Read back, no corner is off by more than what doubles leave of a turn.
    solids: [...told.matchAll(/STEP \w+ +(\d+) khối, lệch lớn nhất (\S+) mm/g)].filter((m) => Number(m[2]) < 1e-12).map((m) => Number(m[1])),
    bars: [...told.matchAll(/Thanh (\w) +(\d+)° +(bật|tắt)/g)].map((m) => [m[1], Number(m[2]), m[3] === 'bật']),
  };
}
/** Which side each bar of a package has out, by its manifest. */
async function outward(file) {
  const { elements } = JSON.parse((await unzip(file))['manifest.json']);
  return elements.filter((e) => e.of === 'bar').map((e) => ({ light: 'sáng', dark: 'tối', edge: 'cạnh' })[e.sideToReader]);
}
const plain = async (p, css) => (await p.locator(css).textContent()).replaceAll('\u00a0', ' ');

test('milestones of a digit, and the files they are handed over in', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await open(app);
  const { project } = await asked(p);
  const stored = () => json(app, `digits/${project}`);
  const out = join(app.dir, 'out');

  await t.test('nothing is handed over that is not a milestone', async () => {
    assert.ok(await p.locator('#export').isDisabled());
    assert.equal(await p.locator('#export-state').textContent(), 'Lưu mốc trước');
    await keep(p, 'Khe 3,6');
    assert.match(await notice(p).textContent(), /Đã lưu mốc R1\. Mốc không đổi được nữa/);
    assert.equal(await p.locator('#export-state').textContent(), 'Mốc R1');
    assert.ok(await p.locator('#keep').isDisabled(), 'it is kept already');
  });

  await t.test('without a trace all bars stand still with their light side up', async () => {
    await p.locator('#export').click();
    assert.match(await p.locator('#reference').textContent(), /^Mô hình hình học tham khảo\. Chưa thiết kế cơ cấu truyền động, chưa xác nhận in được/);
    assert.match(await p.locator('#pack-met').textContent(), /Chưa có trace: cả bảy thanh đứng yên/);
    const file = await download(p, p.locator('#pack'), out);
    assert.match(file, /MORPH-ONE_R1_mask127\.zip$/);
    assert.deepEqual(await packed(file), { solids: [1, 1, 8], bars: [...'abcdefg'].map((b) => [b, 0, true]) });
  });

  await t.test('the files have the bars as the page shows them', async () => {
    await bring(p, 'fixture-0-9-0');
    await p.locator('.strip [data-sample="3"]').click();
    await p.locator('#turn').fill('60');
    await stand(p, 'Mẫu 3, lật 60°');
    await p.locator('#export').click();
    assert.match(await plain(p, '#pack-of'), /^Mốc R1 “Khe 3,6”, mẫu 3\/11 của trace \w{6} \(Dữ liệu thử\): mặt nạ 91, đang lật 60° từ mặt nạ 6\.$/);
    await p.locator('#pack:enabled').waitFor();
    assert.match(await p.locator('#pack-met').textContent(), /không khối nào chiếm chỗ của khối khác/);
    const angles = await p.locator('#pack-pins [data-angle]').evaluateAll((all) => all.map((e) => parseFloat(e.textContent)));
    // Which side a bar is to show is one thing, which one it has out on its way another.
    const sides = await p.locator('#pack-pins tbody tr').evaluateAll((all) => all.map((r) => [3, 5].map((i) => r.children[i].textContent)));
    assert.deepEqual(sides, [['sáng', 'tối'], ['sáng', 'sáng'], ['tối', 'sáng'], ['sáng', 'tối'], ['sáng', 'tối'], ['tối', 'tối'], ['sáng', 'tối']]);
    await shot(p, 'digit-6-xuat-step');
    const file = await download(p, p.locator('#pack'), out);
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    assert.match(file, /MORPH-ONE_R1_mask6-91_60deg\.zip$/);
    assert.match(await notice(p).textContent(), /Mô hình hình học tham khảo; STEP trong gói đã được đọc lại và đo khớp/);
    // What the program finds when it opens the package by itself.
    const told = await packed(file);
    // 6 has b and c lit, 91 has a, b, d, e and g: c goes dark, a, d, e and g come up, b stays.
    assert.deepEqual(angles, [120, 0, 60, 120, 120, 180, 120]);
    assert.deepEqual(told, { solids: [1, 1, 8], bars: [...'abcdefg'].map((b, k) => [b, angles[k], ((91 >> k) & 1) === 1]) });
    assert.deepEqual(await outward(file), sides.map(([, out]) => out));
    const { exports } = await stored();
    assert.deepEqual(exports.map((x) => [x.revision, x.stand.mask, x.stand.before, x.stand.turnDegrees]), [['R1', 127, 127, 180], ['R1', 91, 6, 60]]);
  });

  await t.test('a milestone that fails is not handed over, but laid beside another and gone back from', async () => {
    await change(p, 'bar.gap', '2');
    assert.ok(await findings(p).count() > 0);
    await keep(p, 'Khe 2');
    assert.match(await p.locator('#export-state').textContent(), /^Còn \d+ chỗ chưa đạt$/);
    assert.ok(await p.locator('#export').isDisabled());
    await p.locator('#open-milestones').click();
    const button = (id, text) => p.locator(`[data-revision="${id}"]`).getByRole('button', { name: text });
    assert.ok(await button('R2', 'Xuất STEP…').isDisabled());
    assert.ok(await button('R1', 'Xuất STEP…').isEnabled());
    await shot(p, 'digit-7-moc');
    await button('R1', 'So sánh…').click();
    const row = p.locator('#compared tr[data-path="bar.gap"] td');
    await row.first().waitFor();
    assert.deepEqual((await row.allTextContents()).map((x) => x.replaceAll('\u00a0', ' ')), ['3,6 mm', '2 mm']);
    assert.equal(await p.locator('#compared tbody tr').count(), 1);
    assert.match(await p.locator('#moved').textContent(), /Thanh a/);
    await p.locator('#compare-with').selectOption('R2');
    await eventually(async () => assert.equal(await p.locator('#compared thead th').nth(2).textContent(), 'R2'));
    await shot(p, 'digit-8-so-moc');
    await p.getByRole('button', { name: 'Về danh sách mốc' }).click();
    await button('R1', 'Quay về mốc này').click();
    await eventually(async () => assert.equal(await field(p, 'bar.gap').inputValue(), '3,6'));
    await seen(p);
    assert.equal(await p.locator('#draft-of').textContent(), 'Từ R1');
    assert.equal(await p.locator('#export-state').textContent(), 'Mốc R1');
    assert.equal((await stored()).revisions.length, 2);
  });

  await t.test('opened again, the milestones are there', async () => {
    const q = await open(app, { path: `digit.html#project=${project}` });
    assert.equal(await q.locator('#export-state').textContent(), 'Mốc R1');
    await q.locator('#open-projects').click();
    assert.match(await q.locator('.project-row small').first().textContent(), /^2 mốc • /);
    await q.close();
  });

  await t.test('two clients: the one that comes late writes nothing', async () => {
    const q = await open(app, { path: `digit.html#project=${project}` });
    const a = await Client.start(join(app.dir, 'data'), 'e2e-digit');
    t.after(() => a.end());
    const d = await a.call('cad_open', { project });
    // The agent has a change ready when the person here stores another.
    const late = await a.call('cad_propose', { project, version: d.version, set: { 'tray.wall': 3 } });
    await change(q, 'bar.width', '9');
    const no = await a.refused('cad_apply', { project, version: d.version, proposal: late.proposal });
    assert.equal(no.code, 'conflict');
    const kept = await a.refused('cad_save_revision', { project, version: d.version, name: 'Muộn', contentHash: d.contentHash });
    assert.equal(kept.code, 'conflict');
    assert.equal((await stored()).revisions.length, 2);
    // What it then keeps, having read again, is on both pages without loading them anew.
    const now = await a.call('cad_open', { project });
    const r = await a.call('cad_save_revision', { project, version: now.version, name: 'Thanh 9', contentHash: now.contentHash });
    assert.equal(r.revision, 'R3');
    for (const x of [p, q]) await eventually(async () => assert.equal(await x.locator('#export-state').textContent(), 'Mốc R3'));
    // And what a page shows is refused when the milestone it means is another's.
    const wrong = await fetch(`${app.url}api/digits/${project}/export`, { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: app.url.slice(0, -1) }, body: JSON.stringify({ revision: 'R3', contentHash: d.contentHash, stand: { mask: 127 } }) });
    assert.equal((await wrong.json()).error.code, 'wrongContent');
    await q.close();
  });

  await t.test('a milestone is saved of what was looked at, not of what came since', async () => {
    const a = await Client.start(join(app.dir, 'data'), 'e2e-moc');
    t.after(() => a.end());
    await change(p, 'tray.side', '2');
    const { revisions } = await stored();
    await p.locator('#keep').click();
    await p.locator('#revision-name').fill('Trước khi AI sửa');
    const d = await a.call('cad_open', { project });
    const q = await a.call('cad_propose', { project, version: d.version, set: { 'tray.side': 2.5 } });
    await a.call('cad_apply', { project, version: d.version, proposal: q.proposal });
    await eventually(async () => assert.equal(await field(p, 'tray.side').inputValue(), '2,5'));
    await seen(p);
    await p.locator('#revision-name').press('Enter');
    await eventually(async () => assert.match(await notice(p).textContent(), /vừa được sửa ở nơi khác/));
    assert.ok(await p.locator('#dialog').isVisible());
    // It is over the dialog, not under it.
    assert.ok(await notice(p).evaluate((e) => {
      const b = e.getBoundingClientRect();
      return e.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
    }));
    assert.equal((await stored()).revisions.length, revisions.length);
    // What was said does not go with the dialog, not for a moment.
    await p.evaluate(() => {
      const dialog = document.getElementById('dialog');
      window.stays = new Promise((go) => {
        new MutationObserver(() => go(document.getElementById('notice').getClientRects().length > 0)).observe(dialog, { attributes: true, attributeFilter: ['open'] });
      });
    });
    await p.keyboard.press('Escape');
    assert.ok(await p.evaluate(() => window.stays));
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    assert.ok(await notice(p).isVisible());
    // Looked at again, it is kept as it is now.
    await keep(p, 'Khe thành 2,5');
    const after = await stored();
    assert.deepEqual([after.draft.spec.tray.side, after.revisions.at(-1).contentHash], [2.5, after.contentHash]);
  });

  await t.test('work that ends late closes no dialog opened since, and says how it ended', async () => {
    await p.locator('#open-milestones').click();
    const button = (id, text) => p.locator(`[data-revision="${id}"]`).getByRole('button', { name: text });
    const title = () => p.locator('#dialog-title').textContent();
    let hold;
    const held = async (what, work, end) => {
      const gate = new Promise((go) => (hold = go));
      let is;
      const asked = new Promise((go) => (is = go));
      // In place before anything is asked, or this would wait for ever.
      await p.route(what, async (route) => {
        is();
        await gate;
        await end(route);
      }, { times: 1 });
      await work();
      await asked;
    };
    const export_ = `**/api/digits/${project}/export`;
    const openPack = async () => {
      if (!(await p.locator('#dialog').isVisible())) await p.locator('#open-milestones').click();
      await button('R1', 'Xuất STEP…').click();
      await p.locator('#pack:enabled').waitFor();
    };
    // A package that is ready once its dialog is gone comes all the same, and the next one stays.
    await openPack();
    await held(export_, () => p.locator('#pack').click(), (r) => r.continue());
    await p.keyboard.press('Escape');
    await p.locator('#weigh').click();
    const came = p.waitForEvent('download');
    hold();
    assert.match((await came).suggestedFilename(), /MORPH-ONE_R1_/);
    await eventually(async () => assert.match(await notice(p).textContent(), /^Đã tạo /));
    assert.equal(await title(), 'So khe cách góc');
    assert.ok(await p.locator('#dialog').isVisible());
    await p.keyboard.press('Escape');
    // One that fails then is told of, not lost.
    await openPack();
    await held(export_, () => p.locator('#pack').click(), (r) => r.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ error: { code: 'failed', message: 'Đĩa đầy.' } }) }));
    await p.keyboard.press('Escape');
    hold();
    await eventually(async () => assert.match(await notice(p).textContent(), /^Chưa tạo được gói của mốc R1\. Đĩa đầy\./));
    // Nor does a comparison come back once it was closed, or after one picked later.
    const compare = `**/api/digits/${project}/compare`;
    await p.locator('#open-milestones').click();
    await held(compare, () => button('R1', 'So sánh…').click(), (r) => r.continue());
    await p.keyboard.press('Escape');
    const answered = p.waitForResponse((r) => r.url().endsWith('/compare'));
    hold();
    await (await answered).finished();
    await p.evaluate(() => new Promise((go) => setTimeout(go, 100)));
    assert.ok(await p.locator('#dialog').isHidden());
    await p.locator('#open-milestones').click();
    await button('R1', 'So sánh…').click();
    await p.locator('#compare-with').waitFor();
    await held(compare, () => p.locator('#compare-with').selectOption('R2'), (r) => r.continue());
    await p.locator('#compare-with').selectOption('R3');
    const second = () => p.locator('#compared thead th').nth(2).textContent();
    await eventually(async () => assert.equal(await second(), 'R3'));
    const late = p.waitForResponse((r) => r.url().endsWith('/compare'));
    hold();
    await (await late).finished();
    await p.evaluate(() => new Promise((go) => setTimeout(go, 100)));
    assert.equal(await second(), 'R3');
    await p.keyboard.press('Escape');
  });

  await t.test('the buttons in the bar can be got at on every screen', async () => {
    const { traces } = await json(app, 'segment-traces');
    for (const [width, height] of SCREENS) {
      const q = await open(app, { width, height, path: `digit.html#project=${project}&trace=${traces[0].id}&sample=3&turn=60` });
      const amiss = await q.evaluate(() => {
        const all = [...document.querySelectorAll('.bar :is(button, .save)')].filter((e) => e.getClientRects().length > 0);
        const box = all.map((e) => e.getBoundingClientRect());
        const over = box.flatMap((a, i) => box.slice(i + 1).flatMap((b, k) => (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1 ? [`${all[i].id} × ${all[i + 1 + k].id}`] : [])));
        const hidden = all.filter((e, i) => {
          const b = box[i];
          // Words that run out of their box lie over whatever is beside it.
          const words = document.createRange();
          words.selectNodeContents(e);
          const w = words.getBoundingClientRect();
          return (!e.querySelector('.sr') && (w.left < b.left - 1 || w.right > b.right + 1)) || b.left < 0 || b.right > innerWidth || !e.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
        }).map((e) => e.id);
        return { over, hidden };
      });
      assert.deepEqual(amiss, { over: [], hidden: [] }, `${width} × ${height}`);
      assert.deepEqual(await unreachable(q), [], `${width} × ${height}`);
      await q.locator('#export').click();
      await q.locator('#pack:enabled').waitFor();
      const seenWhole = await q.locator('#pack').evaluate((e) => {
        e.scrollIntoView({ block: 'nearest' });
        const b = e.getBoundingClientRect();
        return e.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
      });
      assert.ok(seenWhole, `${width} × ${height}`);
      const room = await q.locator('#pack-pins').evaluate((e) => [e.scrollWidth, e.parentElement.clientWidth]);
      assert.ok(room[0] <= room[1], `${width} × ${height}: ${room}`);
      await shot(q, `digit-9-xuat-${width}x${height}`);
      await q.close();
    }
  });
});

test('an agent and a person on one digit', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await open(app);
  const { project } = await asked(p);
  const a = await Client.start(join(app.dir, 'data'), 'e2e-digit');
  t.after(() => a.end());
  const page = async () => p.locator('#project-name').textContent();

  await t.test('what the agent changes shows here, and can be undone', async () => {
    const d = await a.call('cad_open', { project });
    const q = await a.call('cad_propose', { project, version: d.version, set: { 'tray.depth': 8 } });
    await a.call('cad_apply', { project, version: d.version, proposal: q.proposal });
    await notice(p).filter({ hasText: 'AI (e2e-digit)' }).waitFor();
    await eventually(async () => assert.equal(await field(p, 'tray.depth').inputValue(), '8'));
    await seen(p);
    await p.locator('#undo').click();
    await eventually(async () => assert.equal(await field(p, 'tray.depth').inputValue(), '7'));
  });

  await t.test('a trace it brings in is shown at once, and what it plays is where it says', async () => {
    const text = await readFile(contract('fixture-0-9-0'), 'utf8');
    const x = await a.call('cad_import_segment_trace', { json: text });
    await eventually(async () => assert.match(await now(p), /^Mẫu 1\/11/));
    const f = await a.call('cad_digit_frame', { project, trace: x.trace, sample: 9, turn: 90, stateOnly: true });
    await loads(() => p.goto(f.page));
    await seen(p);
    assert.match(await now(p), /^Mẫu 9\/11 • gửi số 8 • mặt nạ 127/);
    assert.equal(await p.locator('#turn').inputValue(), '90');
    assert.deepEqual(f.met, []);
  });

  await t.test('typed and changed elsewhere at once, both are kept until one is chosen', async () => {
    await seen(p);
    await type(p, 'bar.width', '11');
    await seen(p);
    const d = await a.call('cad_open', { project });
    const q = await a.call('cad_propose', { project, version: d.version, set: { 'tray.wall': 3 } });
    await a.call('cad_apply', { project, version: d.version, proposal: q.proposal });
    await p.locator('#compare').click();
    const rows = await p.locator('.apart tbody tr').evaluateAll((all) => all.map((r) => r.dataset.path));
    assert.deepEqual(rows.sort(), ['bar.width', 'tray.wall']);
    await p.getByRole('button', { name: 'Đặt thay đổi ở đây lên bản mới' }).click();
    await seen(p);
    assert.deepEqual([await field(p, 'bar.width').inputValue(), await field(p, 'tray.wall').inputValue()], ['11', '3']);
    await p.locator('#drop').click();
    await seen(p);
    assert.equal(await page(), 'MORPH ONE');
  });
});

test('a digit saved to a file and opened from one', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await open(app);
  await p.locator('#keep').click();
  await p.locator('#revision-name').fill('Bản gửi đi');
  await p.keyboard.press('Enter');
  await p.locator('#dialog').waitFor({ state: 'hidden' });
  const made = await fetch(`${app.url}api/docks`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: 'Đèn' }) });
  const dock = await json(app, `docks/${(await made.json()).id}/file`);
  await outAndIn(app, p, {
    at: 'digits',
    tail: '.morph-one.json',
    figure: ['bar.gap', '4'],
    wrong: { body: JSON.stringify(dock), says: 'mở nó ở trang LightDock' },
    name: 'digit-10-tep',
  });
  const copy = await json(app, `digits/${(await asked(p)).project}`);
  assert.deepEqual([copy.version, copy.revisions.map((r) => r.name), copy.log.map((l) => l.what)], [1, ['Bản gửi đi'], ['Mở từ tệp']]);
  assert.equal((await json(app, 'digits')).digits.length, 2);
});
