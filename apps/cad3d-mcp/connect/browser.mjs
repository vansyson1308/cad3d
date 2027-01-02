// A browser for the checks that look at the page as a person has it. Nothing is installed for it:
// Playwright is taken from the folder that is named, and the browser of the machine can be used.

import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';

import { CannotRun } from './checks.mjs';

/** Playwright, or its core alone, in `folder`: a node_modules, or the folder that holds one. */
export function playwrightIn(folder) {
  for (const at of [folder, join(folder, 'node_modules')])
    for (const name of ['playwright', 'playwright-core']) {
      const from = join(resolve(at), name);
      if (existsSync(join(from, 'package.json'))) return createRequire(join(from, 'package.json'))('.');
    }
  throw new CannotRun(`không có playwright trong ${folder}`);
}

/** Opened without a window. `browser` is a channel of Playwright's, as `msedge`, or the path of a program. */
export async function browserOf(folder, browser) {
  const { chromium } = playwrightIn(folder);
  const how = !browser ? {} : existsSync(browser) ? { executablePath: browser } : { channel: browser };
  try {
    return await chromium.launch(how);
  } catch (e) {
    throw new CannotRun(`trình duyệt không mở được: ${String(e.message).split('\n')[0]}`);
  }
}

/** What this browser draws solids with, in its own words; without WebGL 2 no page of the program can draw one. */
export async function drawsWith(p, wait = 10_000) {
  const by = () => {
    const gl = document.createElement('canvas').getContext('webgl2');
    return gl && String(gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER));
  };
  // While its graphics process starts anew a browser has none to give, though it will.
  const found = await p.waitForFunction(by, null, { timeout: wait, polling: 500 }).catch(() => null);
  if (!found) throw new CannotRun('trình duyệt này không có WebGL 2, nên không trang nào vẽ được khối; dùng trình duyệt khác');
  return found.jsonValue();
}

/** What the page itself says of its picture, when it says anything. */
export const pictureNote = (p) =>
  p.evaluate(() => {
    const note = document.getElementById('stage-note');
    return note && !note.hidden ? note.innerText : '';
  });

/** To be asked for before a page is opened: it then keeps when its drawing was taken from it, and when given back. */
export const watchDrawing = (p) =>
  p.addInitScript(() => {
    window.drawingSaid = [];
    for (const kind of ['webglcontextlost', 'webglcontextrestored'])
      document.addEventListener(kind, () => window.drawingSaid.push(`${kind.slice(12)} ${Math.round(performance.now())} ms`), true);
  });

/** What there is to know of a picture that came out wrong: without it nobody can tell why it did. */
export const drawingNow = async (p) => ({
  note: await pictureNote(p),
  ...(await p.evaluate(() => {
    const canvas = document.querySelector('#model canvas');
    return { now: Math.round(performance.now()), lost: canvas?.getContext('webgl2')?.isContextLost() ?? null, said: window.drawingSaid, size: canvas && [canvas.width, canvas.height] };
  })),
});

/**
 * What `see` finds on the page while the page has its drawing. A browser may take that away, as Edge
 * does now and then while it runs for the first time on a machine. The page says then that there is
 * nothing to see, so a picture taken meanwhile is none to judge: the page has to come back by itself in
 * `back` ms, and is looked at again. Each time goes into `taken`; a page that does not come back, that
 * shows nothing without a word, or that keeps losing its drawing, fails.
 */
export async function whileDrawn(p, taken, see, { back = 20_000, word = 2000 } = {}) {
  const losses = () => p.evaluate(() => window.drawingSaid.filter((x) => x.startsWith('lost')).length);
  for (;;) {
    const before = await losses();
    let [found, wrong] = [null, null];
    if (!(await pictureNote(p))) {
      try {
        found = await see();
      } catch (e) {
        wrong = e;
        // The word that a drawing is gone may come after the picture without it.
        await p.waitForFunction((n) => window.drawingSaid.filter((x) => x.startsWith('lost')).length > n, before, { timeout: word }).catch(() => {});
      }
      if ((await losses()) === before) {
        if (wrong) throw new Error(`${wrong.message}; ${JSON.stringify(await drawingNow(p))}`);
        return found;
      }
    }
    const said = await pictureNote(p);
    const begun = Date.now();
    await p.waitForFunction(() => document.getElementById('stage-note').hidden, null, { timeout: back }).catch(() => {});
    const now = await drawingNow(p);
    taken.push({ said, back: now.note ? null : Date.now() - begun, page: now.said });
    if (now.note) throw new Error(`the page did not get its drawing back in ${back} ms; ${JSON.stringify(now)}`);
    if (taken.length > 3) throw new Error(`the browser keeps taking the drawing away; ${JSON.stringify(taken)}`);
  }
}
