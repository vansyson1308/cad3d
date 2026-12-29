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
export async function drawsWith(p) {
  const by = await p.evaluate(() => {
    const gl = document.createElement('canvas').getContext('webgl2');
    return gl && String(gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER));
  });
  if (!by) throw new CannotRun('trình duyệt này không có WebGL 2, nên không trang nào vẽ được khối; dùng trình duyệt khác hoặc máy có đồ họa');
  return by;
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
      document.addEventListener(kind, () => window.drawingSaid.push(`${kind} ${Math.round(performance.now())}`), true);
  });

/** What there is to know of a picture that came out wrong: without it nobody can tell why it did. */
export const drawingNow = async (p) => ({
  note: await pictureNote(p),
  ...(await p.evaluate(() => {
    const canvas = document.querySelector('#model canvas');
    return { now: Math.round(performance.now()), lost: canvas?.getContext('webgl2')?.isContextLost() ?? null, said: window.drawingSaid, size: canvas && [canvas.width, canvas.height] };
  })),
});
