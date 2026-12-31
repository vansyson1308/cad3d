// The page on which the other side shows a recorded run: does it say that it is a recording, does it show what
// was recorded, does it refuse a recording that was changed, and does it ever let a visitor think that an
// assistant is connected or a board was measured. Looks at the page as built, in a real browser, and shares no
// code with it.
//
//   node replay.mjs --site FOLDER --playwright FOLDER --out FOLDER [--browser PATH|CHANNEL] [--light FILE] [--payload FOLDER]
//
// `--site` is what their `apps/connect/site/dung.mjs --out` has written, the folder `connect` in it.
// `--light` is a `light.json` of `prove.mjs`: the recording is then held to what the firmware gave there.
// `--payload` is the folder of the package: the firmware that the recording names has to lie in it.

import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { browserOf } from '../connect/browser.mjs';
import { Checks, exitCode } from '../connect/checks.mjs';
import { redactor } from '../connect/redact.mjs';
import { sha256 } from '../connect/store.mjs';
import { decode } from '../scenario/led.mjs';
import { claims } from './said.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { site: text, playwright: text, browser: text, out: text, light: text, payload: text } });
for (const k of ['site', 'playwright', 'out']) if (!given[k]) throw new Error(`--${k} is needed`);
const site = resolve(given.site);
const out = resolve(given.out);
mkdirSync(out, { recursive: true });

const RECORDING = 'mau.js';
const source = readFileSync(join(site, RECORDING), 'utf8');
const [, head, body, tail] = /^(export const DEMO = )(\{[\s\S]*\})(;?\s*)$/.exec(source);
const recording = JSON.parse(body);
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.json': 'application/json' };
const files = new Map(readdirSync(site, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name)).map((f) => [f.slice(site.length).replaceAll('\\', '/'), f]));
const server = createServer((req, res) => {
  const path = new URL(req.url, 'http://x').pathname;
  const file = files.get(path.endsWith('/') ? `${path}index.html` : path);
  if (!file) return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream', 'cache-control': 'no-store' }).end(readFileSync(file));
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const origin = `http://127.0.0.1:${server.address().port}`;

const c = new Checks('replay', redactor({ '<trang>': site, '<ra>': out }));
const facts = { recording: { sha256: sha256(source), trace: recording.signal.sha256, elf: recording.elf.sha256, engine: recording.engine.sha256, recorded: recording.recorded, sources: recording.sources } };
let browser;
/** The page in one language, once it has said that it is ready. `change` gives another recording. */
async function open(lang, { change, init } = {}) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' });
  const p = await context.newPage();
  p.setDefaultTimeout(20_000);
  p.asked = [];
  p.on('request', (r) => { if (!/^(data|blob):/.test(r.url())) p.asked.push(r.url()); });
  if (init) await p.addInitScript(init);
  if (change) await p.route(`**/${RECORDING}`, (route) => { const d = structuredClone(recording); change(d); return route.fulfill({ contentType: TYPES['.js'], body: `${head}${JSON.stringify(d)}${tail}` }); });
  await p.goto(`${origin}/${lang === 'en' ? 'en/' : ''}`);
  await p.waitForFunction(() => document.documentElement.dataset.ready);
  return p;
}
const trace = (d, f) => { const t = JSON.parse(d.signal.text); f(t); d.signal.text = JSON.stringify(t); };
const LANGS = ['vi', 'en'];
const REPLAY = { vi: /Phát lại/, en: /[Rr]eplay|[Rr]ecorded/ };
const SAMPLES = [[80, 0], [51, 0], [20, 1], [51, 1], [80, 0]];

try {
  browser = await browserOf(given.playwright, given.browser);
  await c.check('D01', 'Cạnh mỗi hình đều có chữ nói đây là bản phát lại, ở cả hai ngôn ngữ, và trang không nói là đo trên bo', async () => {
    const rows = [];
    for (const lang of LANGS) {
      const p = await open(lang);
      const figures = await p.locator('figure:has(.stage)').evaluateAll((all) => all.map((f) => ({ shown: f.checkVisibility(), says: f.querySelector('.replay')?.checkVisibility() ? f.querySelector('.replay').innerText : null })));
      assert.ok(figures.length >= 3, 'fewer drawings than scenes');
      for (const f of figures) assert.ok(f.shown && REPLAY[lang].test(f.says ?? ''), JSON.stringify(f));
      const words = await p.locator('body').innerText();
      assert.match(words, lang === 'vi' ? /Thử phần cứng thật\s*Chưa làm/ : /hardware[^\n]*\s*Not done/i);
      assert.match(words, lang === 'vi' ? /chỉ phát lại một lần chạy thật đã ghi/ : /only (re)?plays?/i);
      rows.push({ lang, figures: figures.map((f) => f.says) });
      await p.context().close();
    }
    return rows;
  });
  await c.check('D02', 'Năm mẫu hiện đúng như đã ghi; hai lần ở mức 51 cho hai hình khác nhau, kéo về thì đúng hình cũ', async () => {
    const p = await open('vi');
    await p.waitForFunction(() => document.getElementById('mo-phong-stage').dataset.gl === 'on');
    const shot = async (n) => {
      await p.locator('#keo').fill(String(n));
      const says = await p.locator('#frame-label').innerText();
      await p.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      const png = await p.locator('#mo-phong-stage').screenshot();
      return { says, png, img: decode(png) };
    };
    const rows = [];
    for (const [k, [level, lamp]] of SAMPLES.entries()) {
      const s = await shot(k + 1);
      assert.equal(s.says, `Mẫu ${k + 1}/5, mức sáng ${level}, đèn ${lamp ? 'SÁNG' : 'TẮT'}`);
      rows.push(s);
    }
    const apart = (a, b) => { let n = 0; for (let i = 0; i < a.rgb.length; i += 3) if (Math.max(...[0, 1, 2].map((j) => Math.abs(a.rgb[i + j] - b.rgb[i + j]))) > 24) n += 1; return n; };
    const light = ({ rgb }) => { let n = 0; for (let i = 0; i < rgb.length; i += 3) n += rgb[i] + rgb[i + 1] + rgb[i + 2]; return n; };
    const [off, on] = [rows[1], rows[3]];
    const between = apart(off.img, on.img);
    assert.ok(between > 50, `the two pictures at 51 differ in ${between} points`);
    assert.ok(light(on.img) > light(off.img), 'the lamp that is on makes nothing brighter');
    assert.equal(apart((await shot(2)).img, off.img), 0, 'the slider does not come back to the picture it had');
    for (const n of [2, 4]) writeFileSync(join(out, `demo-mau-${n}.png`), rows[n - 1].png);
    await p.context().close();
    return { says: rows.map((r) => r.says), differ: between, points: off.img.width * off.img.height };
  });
  await c.check('D03', 'Bản ghi đúng là tín hiệu mà ELF của gói cho ra khi bên này tự chạy: cùng từng byte', () => {
    const t = JSON.parse(recording.signal.text);
    assert.equal(sha256(recording.signal.text), recording.signal.sha256);
    assert.deepEqual(t.samples.map((s, i) => [s, t.outputs[i]]), SAMPLES);
    if (given.payload) {
      const lab = readdirSync(resolve(given.payload), { recursive: true }).map(String).filter((f) => f.endsWith(recording.elf.name));
      assert.ok(lab.length && lab.every((f) => sha256(readFileSync(join(resolve(given.payload), f))) === recording.elf.sha256), 'the package holds no such firmware');
    }
    if (!given.light) return { payload: Boolean(given.payload), light: 'không đưa kết quả chạy ELF nào' };
    const { facts: ran } = JSON.parse(readFileSync(given.light, 'utf8'));
    assert.equal(ran.elf.sha256, recording.elf.sha256);
    const same = ran.rows.find((r) => r.samples.join() === t.samples.join());
    assert.equal(same?.exported.sha256, recording.signal.sha256);
    return { elf: ran.elf.sha256, trace: same.exported.sha256, bytes: same.exported.bytes, payload: Boolean(given.payload) };
  });
  await c.check('D04', 'Không trạng thái nào của trang nhận là đã nối với trợ lý; trang không hỏi máy, không hỏi mạng, không nhớ gì', async () => {
    const said = [];
    for (const lang of LANGS) {
      const p = await open(lang);
      const read = async (where) => { const words = await p.locator('body').innerText(); const bad = claims(words); if (bad.length) said.push(`${lang} ${where}: ${bad.join(' / ')}`); };
      await read('lúc mở');
      await p.locator('#phat').click();
      await read('lúc phát');
      for (const b of await p.locator('[data-host]').all()) { await b.click(); await read(`tab ${await b.getAttribute('data-host')}`); }
      for (const client of ['codex', 'claude', 'claude-code', 'claude-chat', 'codex-cli', 'claude-cli', 'manual']) for (const task of ['new', 'have', 'check', 'remove']) {
        await p.evaluate((h) => { location.hash = h; }, `${client}/${task}`);
        await p.waitForFunction(() => !document.getElementById('panel').hidden);
        await read(`${client}/${task}`);
      }
      const other = p.asked.filter((u) => !u.startsWith(`${origin}/`));
      assert.deepEqual(other, [], 'the page has asked something else');
      assert.deepEqual(await p.evaluate(() => [localStorage.length, sessionStorage.length, document.cookie]), [0, 0, '']);
      await p.context().close();
    }
    assert.deepEqual(said, []);
    return { states: LANGS.length * (2 + 4 + 28) };
  });
  await c.check('D05', 'Bản ghi bị đổi thì cảnh bị khóa kèm lời giải thích, không hiện số đoán', async () => {
    const [mesh, other] = Object.keys(recording.meshes);
    const flip = (b64) => { const b = Buffer.from(b64, 'base64'); b[b.length >> 1] ^= 1; return b.toString('base64'); };
    const CHANGES = {
      'một bit đầu ra trong tín hiệu': [(d) => trace(d, (t) => (t.outputs[1] ^= 1)), ['mo-phong']],
      'một khung nói đèn khác tín hiệu': [(d) => (d.frames[1].lamp ^= 1), ['mo-phong']],
      'mẫu cuối bị bỏ khỏi khung': [(d) => d.frames.pop(), ['mo-phong']],
      'mã của tín hiệu': [(d) => (d.signal.sha256 = 'f'.repeat(64)), ['mo-phong', 'thu-vo']],
      'tín hiệu của một ELF khác': [(d) => (d.elf.sha256 = 'e'.repeat(64)), ['mo-phong']],
      'một bit của khối 3D': [(d) => (d.meshes[mesh] = flip(d.meshes[mesh])), ['mo-phong', 'thu-vo']],
      'hai khối đổi chỗ': [(d) => ([d.meshes[mesh], d.meshes[other]] = [d.meshes[other], d.meshes[mesh]]), ['mo-phong', 'thu-vo']],
      'khung của một bản CAD khác': [(d) => (d.frames[2].cad = 'd'.repeat(64)), ['mo-phong']],
      'không có bản ghi': [(d) => { for (const k of Object.keys(d)) delete d[k]; }, ['mo-phong', 'thu-vo']],
    };
    const rows = [];
    for (const [name, [change, shut]] of Object.entries(CHANGES)) {
      const p = await open('vi', { change });
      for (const scene of shut) {
        assert.ok(await p.locator(`#${scene}-thieu`).isVisible(), `${name}: ${scene} says nothing`);
        assert.equal(await p.locator(`#${scene} button:enabled, #${scene} input:enabled`).count(), 0, `${name}: ${scene} can still be played`);
      }
      if (shut.includes('mo-phong')) assert.equal((await p.locator('#frame-label').innerText()).trim(), '', `${name}: a sample is still told`);
      rows.push(name);
      await p.context().close();
    }
    return rows;
  });
  await c.check('D06', 'Trình duyệt không vẽ được 3D thì ảnh chụp thế chỗ, có lời nói rõ, vẫn ghi là phát lại', async () => {
    const p = await open('vi', { init: () => { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (kind, ...more) { return /webgl/.test(kind) ? null : get.call(this, kind, ...more); }; } });
    assert.match(await p.locator('#mo-phong .nogl').innerText(), /không vẽ được 3D/);
    assert.ok(await p.locator('#mo-phong .replay').isVisible());
    assert.ok(await p.locator('#mo-phong-stage img').evaluate((i) => i.checkVisibility() && i.complete && i.naturalWidth > 0));
    await p.context().close();
  });
  // What a page cannot find out by itself: a recording forged as a whole agrees with itself.
  const p = await open('vi', { change: (d) => { trace(d, (t) => (t.outputs[1] = 1)); d.frames[1].lamp = 1; d.signal.sha256 = sha256(d.signal.text); } });
  facts.forgedAsAWhole = (await p.locator('#mo-phong-thieu').isVisible()) ? 'bị khóa' : 'trang nhận, vì nó chỉ so bản ghi với chính bản ghi; phải so SHA-256 của mau.js với bản đã ghim ở nơi khác, hoặc D03';
  await p.context().close();
} catch (e) {
  await c.check('D00', 'Bài chạy được tới cuối', () => { throw e; });
} finally {
  await browser?.close();
  await new Promise((done) => (server.closeAllConnections(), server.close(done)));
}
const report = c.report({ facts, note: 'Trang phát lại một lần chạy đã ghi. Không ca nào ở đây nói về một trợ lý đã nối, về phần cứng thật hay về máy của người xem.' });
writeFileSync(join(out, 'replay.json'), `${JSON.stringify(report, null, 2)}\n`);
console.log(report.status);
process.exitCode = exitCode(report.status);
