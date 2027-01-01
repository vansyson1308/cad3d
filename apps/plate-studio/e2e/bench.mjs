// Times what a user waits for in the page: from a typed figure to its review and to its solid, and
// from the press of the button to the package on the disk. `node e2e/bench.mjs [SAMPLES]`

import { cpus } from 'node:os';
import { join } from 'node:path';
import { download, field, keep, settled, start } from './app.mjs';

const n = Number(process.argv[2] ?? 40);
const app = await start();
const p = await app.page();
const [review, solid, pack] = [[], [], []];
for (let i = 0; i < n; i += 1) {
  // The page keeps the time itself, so that talking to the browser is not part of it.
  const [r, s] = await p.evaluate(async (v) => {
    const input = document.querySelector('[data-path="b.pitchX"]');
    const until = (done) =>
      new Promise((ok) => {
        const look = () => (done() ? ok(performance.now()) : requestAnimationFrame(look));
        look();
      });
    const state = () => document.getElementById('export-state').textContent;
    const t0 = performance.now();
    input.focus();
    input.value = v;
    input.dispatchEvent(new Event('input', { bubbles: true }));
    await new Promise((ok) => setTimeout(ok));
    const seen = await until(() => document.querySelector('.headline').getAttribute('aria-busy') === 'false');
    const built = await until(() => !/^Đang/.test(state()));
    input.blur();
    return [seen - t0, built - t0];
  }, (50 + i / 8).toFixed(4).replace('.', ','));
  review.push(r);
  solid.push(s);
  await settled(p);
}
await field(p, 'b.pitchX').blur();
await keep(p, 'Bench');
for (let i = 0; i < n; i += 1) {
  await p.locator('#export').click();
  const t0 = performance.now();
  await download(p, p.locator('#pack'), join(app.dir, 'files'));
  pack.push(performance.now() - t0);
  await settled(p);
  if (await p.locator('#dialog').isVisible()) await p.keyboard.press('Escape');
  // Not timed: Chromium drops an eleventh file from one page within a second, whatever the page is.
  await p.waitForTimeout(100);
}
await app.stop();
const rank = (v, q) => v.sort((a, b) => a - b)[Math.ceil(q * v.length) - 1].toFixed(0);
console.log(`${n} mẫu • ${cpus()[0].model} • ${cpus().length} luồng • ${process.platform} • Chromium không cửa sổ`);
for (const [what, v] of [['Gõ xong tới kết quả soát', review], ['Gõ xong tới khối đã kiểm', solid], ['Bấm tạo tới ZIP nằm trên đĩa', pack]]) {
  console.log(`${what.padEnd(32)} p50 ${rank(v, 0.5)} ms   p95 ${rank(v, 0.95)} ms   max ${rank(v, 1)} ms`);
}
