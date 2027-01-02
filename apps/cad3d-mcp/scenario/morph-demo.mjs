// The MORPH ONE demo: about a minute on the real page, done by hand and recorded.
//
//   node apps/cad3d-mcp/scenario/morph-demo.mjs [FOLDER] [--trace FILE.json]
//
// A trace of simulated firmware is brought in, presented on the whole screen and played; one bar is
// stopped edge on, seen from above and on a light ground; then the gap of 2 mm, where bars that
// stand clear of each other run into each other on their way. Every caption is held against the page
// before the recording goes on. After it every sample is read off the pixels of the same program's
// picture, in both views: where one bar is not as the trace says, there is no film.
//
// Without a file one that Mạch Lab exported is played: 8, 0, 8, 6, 1, 9 typed by hand. FOLDER,
// `morph-demo-out` without one, receives demo.webm, demo.vtt, report.json, and, where ffmpeg is at
// hand, demo.mp4 with the captions under the picture.

import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { NAMES, VIEWS, seen } from './bars.mjs';
import { studio } from './client.mjs';
import { filmed, ready } from './film.mjs';
import { sha256 } from './record.mjs';
import { bare } from './stage.mjs';

const { values: given, positionals: [out = 'morph-demo-out'] } = parseArgs({ allowPositionals: true, options: { trace: { type: 'string' } } });
const file = given.trace ?? fileURLToPath(new URL('../fixtures/morph-one/segment-tu-nhap.json', import.meta.url));
const trace = JSON.parse(await readFile(file, 'utf8'));
// What the captions below speak of.
assert.deepEqual([trace.source, trace.digits, trace.masks], ['labwired-wasm', [8, 0, 8, 6, 1, 9], [127, 63, 127, 125, 6, 111]]);
const count = trace.masks.length;
const pixels = {};

const film = await filmed(out, {
  view: { width: 1440, height: 810 },
  opening: 'MORPH ONE: một chữ số gồm bảy thanh, mỗi thanh một mặt sáng một mặt tối. Khối do kernel dựng.',
}, {
  before: async (p, url) => {
    await p.goto(`${url}digit.html`);
    await p.locator('#begin-new').click();
    await ready(p);
    return p.url();
  },
  play: async (p, { say, hold, press, type, slide }) => {
    const said = (id) => p.locator(id).textContent().then((t) => t.replaceAll('\u00a0', ' '));
    const key = async (k, after = 250) => {
      await p.keyboard.press(k);
      await p.waitForTimeout(after);
    };
    const met = async () => {
      await p.waitForFunction(() => !/đang/.test(document.getElementById('board-met').textContent));
      return said('#board-met');
    };
    assert.equal(await p.locator('.headline .lead').textContent(), 'Không thấy va chạm ở các góc đã thử');
    await press('#look-show');
    await hold(5);

    say('Nạp trace Mạch Lab xuất ra: firmware mô phỏng vừa nhận dãy 8 – 0 – 8 – 6 – 1 – 9 gõ tay.');
    await p.locator('#trace-file').setInputFiles(file);
    await p.waitForFunction((n) => document.getElementById('trace-now').textContent.startsWith(`Mẫu 1/${n} `), count);
    assert.equal(await said('#trace-label'), 'Phát lại mô phỏng firmware');
    await p.waitForTimeout(1500);
    await press('#present');
    await hold(5.5);

    say('Bên phải: số đã gửi, mặt nạ đọc ở bảy chân và mặt từng thanh phải hiện. Bấm Phát lại.');
    assert.deepEqual([await said('#board-digit'), await said('#board-mask b')], ['8', '127']);
    await hold(3);
    await press('#trace-play');
    for (let n = 2; n <= count; n += 1) {
      await p.waitForFunction((k) => document.getElementById('board-at').textContent.startsWith(`Mẫu ${k}/`), n);
      assert.deepEqual([await said('#board-digit'), await said('#board-mask b')], [String(trace.digits[n - 1]), String(trace.masks[n - 1])]);
    }
    await p.waitForFunction(() => document.getElementById('trace-play').textContent === 'Phát lại');
    await hold(11.5);

    say('Mẫu 4: từ 8 sang 6 chỉ thanh b lật. Dừng ở 90°, kernel soát đúng tư thế này: không vướng gì.');
    await press('[data-sample="4"]');
    await slide('#turn', 90);
    if (await said('#turn-now') !== '90°') await p.locator('#turn').fill('90');
    assert.match(await said('#board-at'), /^Mẫu 4\/6 • lật 90°: b$/);
    assert.deepEqual(await Promise.all(NAMES.map((k) => said(`[data-angle="${k}"]`))), ['0°', '90°', '0°', '0°', '0°', '0°', '0°']);
    assert.equal(await met(), 'Ở góc này: không thanh nào chiếm chỗ của thanh khác hay của khung.');
    await hold(7.5);

    say('Nhìn thẳng từ trên để kiểm tra, nền sáng. Đổi mẫu thì góc nhìn giữ nguyên.');
    await p.locator('#turn').blur();
    await key('1', 900);
    await key('n', 900);
    assert.equal(await p.evaluate(() => document.body.classList.contains('on-dark')), false);
    await key('ArrowRight', 900);
    await key('ArrowRight', 900);
    assert.deepEqual([await said('#board-digit'), await said('#board-mask b')], ['9', '111']);
    await hold(6);

    say('Khe góc 2 mm: đứng yên vẫn hở, nhưng lật tới 90° thì thanh ăn vào nhau.');
    await key('Escape');
    await type('bar.gap', '2');
    await press('[data-sample="6"]');
    await slide('#turn', 90);
    if (await said('#turn-now') !== '90°') await p.locator('#turn').fill('90');
    await p.waitForFunction(() => /chiếm chung/.test(document.getElementById('pose').textContent));
    await press('#look-show');
    await hold(8.5);
    await press('#drop');
    // The answer below the figures is written anew, and what is pressed next stands under it.
    await p.locator('#pending').waitFor({ state: 'hidden' });
    await p.locator('.headline[aria-busy="false"] .lead', { hasText: 'Không thấy va chạm' }).waitFor();

    say('Quét từng 5° chỉ thử các góc rời; bao quét ôm cả hành trình. Với 3,5 và 3,6 mm các bao tách rời.');
    await p.locator('#weigh').scrollIntoViewIfNeeded();
    await press('#weigh');
    await p.locator('#gaps-table:not([aria-busy])').waitFor();
    const rows = await p.locator('#gaps-table tbody tr').evaluateAll((all) => all.map((r) => [r.children[0].firstChild.textContent, r.children[3].textContent, r.children[5].textContent].map((t) => t.replaceAll('\u00a0', ' '))));
    assert.deepEqual(rows, [['2 mm', 'chạm nhau', 'chưa đạt'], ['3,5 mm', 'tách rời', 'đạt'], ['3,6 mm', 'tách rời', 'đạt']]);
    await hold(8.5);
  },
  after: async (p, url) => {
    const [{ id }] = (await (await fetch(`${url}api/digits`)).json()).digits;
    const { draft: { spec } } = await (await fetch(`${url}api/digits/${id}`)).json();
    await p.goto(`${url}digit.html#project=${id}&trace=s-${sha256(await readFile(file)).slice(0, 16)}&sample=1&show=1`);
    await ready(p);
    for (const [view, key] of [['top', '1'], ['show', '2']]) {
      await p.keyboard.press(key);
      await p.keyboard.press('Home');
      pixels[view] = [];
      for (let n = 1; n <= count; n += 1) {
        pixels[view].push(seen(await bare(p), spec, { ground: [2, 240], view: VIEWS[view] }).mask);
        await p.keyboard.press('ArrowRight');
      }
      assert.deepEqual(pixels[view], trace.masks, `the picture from ${view} does not show the trace`);
    }
  },
});

await writeFile(join(out, 'report.json'), `${JSON.stringify({
  ...film,
  program: { sha256: sha256(await readFile(studio)) },
  trace: { sha256: sha256(await readFile(file)), source: trace.source, digits: trace.digits, masks: trace.masks },
  readFromPixels: pixels,
  limits: 'Phát lại mô phỏng, không phải bo thật và không theo thời gian thực. Khối danh nghĩa, chưa có cơ cấu lật.',
}, null, 2)}\n`);
console.log(`${film.seconds.toFixed(1)} s, every caption held. ${film.films.reverse().join(' and ')} are in ${out}`);
