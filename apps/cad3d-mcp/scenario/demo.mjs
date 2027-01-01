// The LightDock demo: about a minute on the real page, done by hand and recorded.
//
//   node apps/cad3d-mcp/scenario/demo.mjs [FOLDER] [--trace FILE.json] [--before FILE.json]
//
// The shell is opened; cut to 70 mm it runs into the board, the clash is pointed at and the package
// is held back; the board is moved; an opening of 9 mm is tried and left; two traces of simulated
// firmware meet at sample 7; then the lid, and the package of revision R2. Every click and key goes
// to the page as a person's would, on a data folder of its own, and what each caption says is read
// off the page or worked out here before the recording goes on: where it is not so, there is no
// film. Two things are added to the picture for whoever watches: a ring where the pointer is, which
// a recording leaves out, and the captions below it.
//
// Without files two that Mạch Lab exported are played. FOLDER, `demo-out` without one, receives
// demo.webm as recorded, demo.vtt with the captions, goi-R2.zip, report.json, and, where ffmpeg is
// at hand, demo.mp4 with the captions under the picture.

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { studio } from './client.mjs';
import { sha256 } from './record.mjs';

const kept = (name) => fileURLToPath(new URL(`../fixtures/lightdock/mach-lab/${name}.json`, import.meta.url));
const { values: given, positionals } = parseArgs({ allowPositionals: true, options: { trace: { type: 'string' }, before: { type: 'string' } } });
const [out = 'demo-out'] = positionals;
const files = { after: given.trace ?? kept('light-40-60'), before: given.before ?? kept('light-50') };
const [after, before] = await Promise.all([files.after, files.before].map(async (f) => JSON.parse(await readFile(f, 'utf8'))));
// The film is about these: the same light at samples 3 and 7, told apart by what came before.
assert.deepEqual([after.samples, after.samples[2], after.samples[6]], [before.samples, 51, 51]);
assert.deepEqual([before.outputs[2], before.outputs[6], after.outputs[2], after.outputs[6]], [0, 0, 0, 1]);
const VIEW = { width: 1440, height: 810 };
const CAPTION = 90;

const { chromium } = playwright();
await mkdir(out, { recursive: true });
const dir = await mkdtemp(join(tmpdir(), 'lightdock-demo-'));
const { child, url } = await serve(join(dir, 'data'));
const browser = await chromium.launch();
const faults = [];
try {
  const room = { viewport: VIEW, acceptDownloads: true };
  // A dock kept as R1 is there before the film begins.
  const setup = await (await browser.newContext(room)).newPage();
  await setup.goto(`${url}dock.html`);
  await ready(setup);
  await keep(setup, 'Vỏ 80 mm');
  const address = setup.url();
  await setup.close();

  const context = await browser.newContext({ ...room, recordVideo: { dir, size: VIEW } });
  const p = await context.newPage();
  const began = performance.now();
  p.setDefaultTimeout(15_000);
  p.on('pageerror', (e) => faults.push(e.message));
  const captions = [];
  const seconds = () => (performance.now() - began) / 1000;
  const say = (text) => captions.push({ at: seconds(), text });
  /** Lets the picture stand until `s` seconds after the caption came up. */
  const hold = (s) => p.waitForTimeout(Math.max(0, 1000 * (captions.at(-1).at + s - seconds())));
  const lead = p.locator('.headline .lead');
  const press = async (what) => {
    const at = await p.locator(what).boundingBox();
    await p.mouse.move(at.x + at.width / 2, at.y + at.height / 2, { steps: 18 });
    await p.waitForTimeout(150);
    await p.mouse.down();
    await p.mouse.up();
  };
  const type = async (path, text) => {
    const box = `[data-path="${path}"]`;
    await p.locator(box).scrollIntoViewIfNeeded();
    await press(box);
    await p.keyboard.press('ControlOrMeta+A');
    await p.keyboard.type(text, { delay: 120 });
    await p.locator('#pending').waitFor();
    await ready(p);
  };

  await p.goto(address);
  await ready(p);
  await pointer(p);
  captions.push({ at: 0, text: 'Vỏ đèn 80 × 50 mm, khối do kernel dựng. Kích thước linh kiện là số minh họa, chưa ai đo.' });
  assert.equal(await lead.textContent(), 'Không thấy chỗ vướng');
  assert.equal(await p.locator('.tag-soft:visible').count(), 4);
  await press('#lid-up');
  await hold(6.5);

  say('Thu vỏ còn 70 mm: thành đế ăn vào bo mạch. Kernel đo được 76,8 mm³ và bản này không xuất được.');
  await press('#lid-up');
  await type('shell.width', '70');
  await press('#apply');
  await p.locator('#pending').waitFor({ state: 'hidden' });
  await ready(p);
  // The board's 4 mm beside the opening, 8 high, through a wall of 2.4.
  const clash = '.finding button:has-text("Đế vướng Bo mạch")';
  assert.match((await p.locator(clash).textContent()).replace(/\s/g, ' '), /76,8 mm³/);
  await press(clash);
  await p.locator('.solid-labels', { hasText: '76,8' }).waitFor();
  await p.waitForTimeout(1500);
  const away = await p.locator('#export').boundingBox();
  await p.mouse.move(away.x + away.width / 2, away.y + away.height / 2, { steps: 25 });
  assert.ok(await p.locator('#export').isDisabled());
  assert.match(await p.locator('#export-state').textContent(), /^Còn \d+ chỗ chưa đạt$/);
  await hold(12.5);

  say('Dời bo mạch vào 5 mm và đo lại: hết chỗ vướng, bo mạch cách thành 1,1 mm.');
  await type('mount.x', '9');
  assert.equal(await lead.textContent(), 'Không thấy chỗ vướng');
  assert.match((await p.locator('#results').textContent()).replace(/\s/g, ' '), /Bo mạch tới thành đế.{0,12}?1,1 mm/);
  await press('#apply');
  await p.locator('#pending').waitFor({ state: 'hidden' });
  await ready(p);
  await hold(8);

  say('Thử lỗ đầu cắm 9 mm: đầu cắm rộng 12 mm bị che. Đây mới là xem thử, chưa ghi, nên bỏ đi.');
  await type('opening.width', '9');
  assert.match((await p.locator('.findings').first().textContent()).replace(/\s/g, ' '), /Đế vướng Đầu cắm ?57,6 mm³/);
  await press('.finding button:has-text("Đế vướng Đầu cắm")');
  await p.locator('.solid-labels', { hasText: '57,6' }).waitFor();
  await hold(6.5);
  await press('#drop');
  await ready(p);
  assert.equal(await lead.textContent(), 'Không thấy chỗ vướng');
  await hold(8);

  say('Hai trace Mạch Lab chạy từ firmware mô phỏng: trước là một ngưỡng 50, sau là hai ngưỡng 40/60.');
  for (const f of [files.before, files.after]) {
    await p.locator('#trace-file').setInputFiles(f);
    await p.waitForFunction((n) => document.getElementById('trace-after').selectedOptions[0]?.textContent.startsWith(n), f === files.after ? '40/60' : '50/50');
  }
  assert.equal(await p.locator('#trace-label').textContent(), 'Phát lại mô phỏng firmware');
  await slide(3);
  assert.match(await p.locator('#trace-now').textContent(), /^Mẫu 3\/11 • ánh sáng 51 • trước TẮT → sau TẮT$/);
  await hold(6);

  say('Mẫu 3 và mẫu 7 cùng mức sáng 51. Ở mẫu 7, bản một ngưỡng TẮT, bản hai ngưỡng vẫn BẬT.');
  await slide(7);
  assert.match(await p.locator('#trace-now').textContent(), /^Mẫu 7\/11 • ánh sáng 51 • trước TẮT → sau BẬT$/);
  await p.locator('.solid-labels', { hasText: 'PB5 BẬT' }).waitFor();
  await hold(7);

  say('Nắp nhấc thẳng lên không vướng gì. Lưu mốc R2, xuất gói: đế, nắp và cụm lắp ở dạng STEP.');
  await press('#lid-up');
  await p.waitForTimeout(1200);
  await press('#lid-up');
  await press('#keep');
  await p.keyboard.type('Vỏ 70 mm', { delay: 60 });
  await p.keyboard.press('Enter');
  await p.locator('#dialog').waitFor({ state: 'hidden' });
  await p.waitForFunction(() => document.getElementById('export-state').textContent === 'Mốc R2');
  const coming = p.waitForEvent('download');
  await press('#export');
  await (await coming).saveAs(join(out, 'goi-R2.zip'));
  const said = execFileSync(studio, ['verify', join(out, 'goi-R2.zip')], { encoding: 'utf8' });
  assert.match(said, /Gói LightDock nguyên vẹn: .* R2 /);
  await hold(8);
  const long = seconds();
  await context.close();
  assert.deepEqual(faults, []);
  assert.ok(long >= 45 && long <= 60, `the film is ${long.toFixed(1)} s, not 45 to 60`);

  await rename(await p.video().path(), join(out, 'demo.webm')).catch(async () => writeFile(join(out, 'demo.webm'), await readFile(await p.video().path())));
  const time = (t) => new Date(1000 * t).toISOString().slice(11, 23);
  const ends = captions.map((c, i) => captions[i + 1]?.at ?? long);
  await writeFile(join(out, 'demo.vtt'), `WEBVTT\n\n${captions.map((c, i) => `${time(c.at)} --> ${time(ends[i])}\n${c.text}\n`).join('\n')}`);
  const film = await captioned(captions, ends);
  await writeFile(join(out, 'report.json'), `${JSON.stringify({
    seconds: Math.round(10 * long) / 10,
    films: ['demo.webm', ...(film ? ['demo.mp4'] : [])],
    program: { sha256: sha256(await readFile(studio)) },
    traces: await Promise.all(Object.entries(files).map(async ([as, f]) => ({ as, sha256: sha256(await readFile(f)), source: (as === 'after' ? after : before).source }))),
    package: { file: 'goi-R2.zip', sha256: sha256(await readFile(join(out, 'goi-R2.zip'))), verify: said.trim().split('\n')[0] },
    captions,
    added: 'a ring where the pointer is, and the captions; nothing else is laid over the page',
  }, null, 2)}\n`);
  console.log(`${long.toFixed(1)} s, every caption held. ${film ? 'demo.mp4 and ' : ''}demo.webm are in ${out}`);

  /** Drags the slider of the samples to `n`, through those between. */
  async function slide(n) {
    const box = await p.locator('#trace-sample').boundingBox();
    const at = (k) => box.x + 8 + ((box.width - 16) * (k - 1)) / 10;
    const from = Number(await p.locator('#trace-sample').inputValue());
    await p.mouse.move(at(from), box.y + box.height / 2, { steps: 15 });
    await p.mouse.down();
    await p.mouse.move(at(n), box.y + box.height / 2, { steps: 40 });
    await p.mouse.up();
  }

  /** The film with its captions in a strip of their own below the picture. */
  async function captioned(all, ends) {
    try {
      execFileSync('ffmpeg', ['-version'], { stdio: 'ignore' });
    } catch {
      return false;
    }
    const q = await (await browser.newContext({ viewport: { width: VIEW.width, height: CAPTION } })).newPage();
    const inputs = [];
    let chain = `[0:v]pad=${VIEW.width}:${VIEW.height + CAPTION}:0:0:color=0x141b26[v0]`;
    for (const [i, c] of all.entries()) {
      await q.setContent('<body style="margin:0;height:90px;background:#141b26;color:#fff;display:flex;align-items:center;padding:0 36px;box-sizing:border-box;font:500 25px/1.3 sans-serif"></body>');
      await q.evaluate((t) => (document.body.textContent = t), c.text);
      await q.screenshot({ path: join(dir, `cap${i}.png`) });
      inputs.push('-i', join(dir, `cap${i}.png`));
      chain += `;[v${i}][${i + 1}:v]overlay=0:${VIEW.height}:enable='between(t,${c.at.toFixed(2)},${ends[i].toFixed(2)})'[v${i + 1}]`;
    }
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', join(out, 'demo.webm'), ...inputs, '-filter_complex', chain, '-map', `[v${all.length}]`, '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '22', '-movflags', '+faststart', join(out, 'demo.mp4')]);
    return true;
  }
} finally {
  await browser.close();
  const gone = new Promise((r) => child.once('close', r));
  child.kill();
  await gone;
  await rm(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}

function ready(p) {
  return p.locator('.headline[aria-busy="false"]').waitFor();
}

async function keep(p, name) {
  await p.locator('#keep').click();
  await p.locator('#revision-name').fill(name);
  await p.keyboard.press('Enter');
  await p.locator('#dialog').waitFor({ state: 'hidden' });
}

/** A ring that goes where the pointer goes. */
function pointer(p) {
  return p.evaluate(() => {
    const ring = document.createElement('div');
    Object.assign(ring.style, { position: 'fixed', left: '-40px', top: '-40px', width: '22px', height: '22px', margin: '-13px 0 0 -13px', border: '3px solid #d6336c', borderRadius: '50%', background: 'rgba(214, 51, 108, .18)', pointerEvents: 'none', zIndex: 99999 });
    document.body.append(ring);
    addEventListener('mousemove', (e) => Object.assign(ring.style, { left: `${e.clientX}px`, top: `${e.clientY}px` }), true);
    addEventListener('mousedown', () => (ring.style.background = 'rgba(214, 51, 108, .6)'), true);
    addEventListener('mouseup', () => (ring.style.background = 'rgba(214, 51, 108, .18)'), true);
  });
}

async function serve(data) {
  const child = spawn(studio, ['--no-open', '--port', String(20000 + Math.floor(Math.random() * 12000)), '--data-dir', data], { stdio: ['ignore', 'pipe', 'pipe'] });
  const url = await new Promise((done, fail) => {
    let said = '';
    const hear = (b) => {
      said += b;
      const at = /http:\/\/127\.0\.0\.1:\d+\//.exec(said);
      if (at) done(at[0]);
    };
    child.stdout.on('data', hear);
    child.stderr.on('data', hear);
    child.on('exit', () => fail(new Error(`the program ended: ${said}`)));
  });
  return { child, url };
}

function playwright() {
  for (const from of [import.meta.url, new URL('../../plate-studio/', import.meta.url).href]) {
    try {
      return createRequire(from)('playwright');
    } catch {
      // Looked for in the next place.
    }
  }
  throw new Error('Playwright is not at hand, and the demo is done in a browser');
}
