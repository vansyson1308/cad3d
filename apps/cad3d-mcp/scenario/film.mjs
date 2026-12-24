// What a film of a page needs: a browser that records, the program on a data folder of its own, a
// ring where the pointer is, which a recording leaves out, hands that move as a person's do, and
// captions in a strip below the picture. Nothing else is laid over the page.

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { studio } from './client.mjs';

const CAPTION = 90;

/**
 * Films `play` on the program and leaves demo.webm, demo.vtt and, where ffmpeg is at hand, demo.mp4
 * in `out`. `before` prepares the data folder off the film and gives the address it begins at,
 * `after` looks once more at what was filmed. Nothing is left unless every check in them held, no
 * script of the page failed and the film is 45 to 60 seconds long.
 */
export async function filmed(out, { view, opening }, { before, play, after }) {
  const { chromium } = playwright();
  await mkdir(out, { recursive: true });
  const dir = await mkdtemp(join(tmpdir(), 'cad3d-demo-'));
  const { child, url } = await serve(join(dir, 'data'));
  const browser = await chromium.launch();
  const faults = [];
  try {
    const room = { viewport: view, acceptDownloads: true };
    const setup = await (await browser.newContext(room)).newPage();
    const address = await before(setup, url);
    await setup.close();

    const context = await browser.newContext({ ...room, recordVideo: { dir, size: view } });
    const p = await context.newPage();
    const began = performance.now();
    p.setDefaultTimeout(15_000);
    p.on('pageerror', (e) => faults.push(e.message));
    const captions = [];
    const seconds = () => (performance.now() - began) / 1000;
    await p.goto(address);
    await ready(p);
    await pointer(p);
    captions.push({ at: 0, text: opening });
    await play(p, {
      say: (text) => captions.push({ at: seconds(), text }),
      /** Lets the picture stand until `s` seconds after the caption came up. */
      hold: (s) => p.waitForTimeout(Math.max(0, 1000 * (captions.at(-1).at + s - seconds()))),
      ...hands(p),
    });
    const long = seconds();
    await context.close();
    if (after) await after(await (await browser.newContext(room)).newPage(), url);
    assert.deepEqual(faults, []);
    assert.ok(long >= 45 && long <= 60, `the film is ${long.toFixed(1)} s, not 45 to 60`);

    await writeFile(join(out, 'demo.webm'), await readFile(await p.video().path()));
    const time = (t) => new Date(1000 * t).toISOString().slice(11, 23);
    const ends = captions.map((c, i) => captions[i + 1]?.at ?? long);
    await writeFile(join(out, 'demo.vtt'), `WEBVTT\n\n${captions.map((c, i) => `${time(c.at)} --> ${time(ends[i])}\n${c.text}\n`).join('\n')}`);
    const both = await captioned(captions, ends);
    return { seconds: Math.round(10 * long) / 10, films: ['demo.webm', ...(both ? ['demo.mp4'] : [])], captions, added: 'a ring where the pointer is, and the captions; nothing else is laid over the page' };
  } finally {
    await browser.close();
    const gone = new Promise((r) => child.once('close', r));
    child.kill();
    await gone;
    await rm(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
  }

  /** The film with its captions in a strip of their own below the picture. */
  async function captioned(all, ends) {
    try {
      execFileSync('ffmpeg', ['-version'], { stdio: 'ignore' });
    } catch {
      return false;
    }
    const q = await (await browser.newContext({ viewport: { width: view.width, height: CAPTION } })).newPage();
    const inputs = [];
    let chain = `[0:v]pad=${view.width}:${view.height + CAPTION}:0:0:color=0x141b26[v0]`;
    for (const [i, c] of all.entries()) {
      await q.setContent('<body style="margin:0;height:90px;background:#141b26;color:#fff;display:flex;align-items:center;padding:0 36px;box-sizing:border-box;font:500 25px/1.3 sans-serif"></body>');
      await q.evaluate((t) => (document.body.textContent = t), c.text);
      await q.screenshot({ path: join(dir, `cap${i}.png`) });
      inputs.push('-i', join(dir, `cap${i}.png`));
      chain += `;[v${i}][${i + 1}:v]overlay=0:${view.height}:enable='between(t,${c.at.toFixed(2)},${ends[i].toFixed(2)})'[v${i + 1}]`;
    }
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', join(out, 'demo.webm'), ...inputs, '-filter_complex', chain, '-map', `[v${all.length}]`, '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '22', '-movflags', '+faststart', join(out, 'demo.mp4')]);
    return true;
  }
}

/** The pointer and the keys, at the speed of someone who shows a thing to others. */
function hands(p) {
  const press = async (what) => {
    // What an answer writes anew above it can move it on the way there: then the hand follows.
    let at = null;
    for (;;) {
      const now = await p.locator(what).boundingBox();
      if (at?.x === now.x && at.y === now.y) break;
      at = now;
      await p.mouse.move(at.x + at.width / 2, at.y + at.height / 2, { steps: 18 });
      await p.waitForTimeout(150);
    }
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
  /** Drags the slider at `what` to `value`, through those between. */
  const slide = async (what, value) => {
    const { box, now, least, most } = await p.locator(what).evaluate((e) => {
      const { x, y, width, height } = e.getBoundingClientRect();
      return { box: { x, y, width, height }, now: Number(e.value), least: Number(e.min), most: Number(e.max) };
    });
    const at = (v) => box.x + 8 + ((box.width - 16) * (v - least)) / (most - least);
    await p.mouse.move(at(now), box.y + box.height / 2, { steps: 15 });
    await p.mouse.down();
    await p.mouse.move(at(value), box.y + box.height / 2, { steps: 40 });
    await p.mouse.up();
  };
  return { press, type, slide };
}

export function ready(p) {
  // It may be hidden, where the digit is presented.
  return p.locator('.headline[aria-busy="false"]').waitFor({ state: 'attached' });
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
