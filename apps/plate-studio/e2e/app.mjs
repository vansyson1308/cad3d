// What the browser tests share: the real program on a folder of its own, and a page on it.
// Playwright is not a dependency of the app: `npm install --no-save playwright` beside these
// files, or have it on NODE_PATH.

import { execFile, spawn } from 'node:child_process';
import { existsSync, rmSync } from 'node:fs';
import { mkdir, mkdtemp, readFile, rm } from 'node:fs/promises';
import http from 'node:http';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

import { loads } from '../../cad3d-mcp/scenario/pair.mjs';
import { press } from '../../cad3d-mcp/scenario/person.mjs';

export { loads };

const { chromium } = createRequire(import.meta.url)('playwright');
const here = fileURLToPath(new URL('.', import.meta.url));
const exe = process.platform === 'win32' ? '.exe' : '';
export const program =
  process.env.PLATE_STUDIO ??
  ['release', 'debug'].map((p) => join(here, '..', '..', 'target', p, `plate-studio${exe}`)).find(existsSync);
/** Where pictures go, if anywhere. */
export const shots = process.env.SHOTS ?? null;
const run = promisify(execFile);

/** Runs the program's own check of a package: its answer, or its complaint. */
export const verify = async (file) => (await run(program, ['verify', file])).stdout;

/** Starts the program on `dir`, on `port` or on any that is free. */
async function serve(dir, port = 0) {
  const child = spawn(program, ['--no-open', '--port', String(port), '--data-dir', dir], { stdio: ['ignore', 'pipe', 'pipe'] });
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

/**
 * A server of the test `t` itself, which `answer`s at the address given back. It ends with the test: what
 * a step that fails leaves listening would keep the file from ending.
 */
export async function beside(t, answer) {
  const server = http.createServer(answer);
  t.after(() => {
    server.closeAllConnections();
    server.close();
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return `http://127.0.0.1:${server.address().port}/`;
}

/** What went wrong under each page: requests that failed, answers that were faults, errors. */
const troubles = new WeakMap();

/**
 * Waits for `ready`. Where it does not come, the error tells what the page says and what went wrong
 * under it: a page that could not begin gives its reason and never becomes ready.
 */
async function until(p, ready) {
  try {
    await ready;
  } catch (e) {
    const says = await p.evaluate(() => ['results', 'notice', 'stage-note'].map((id) => document.getElementById(id)?.innerText).filter(Boolean).join('\n')).catch((x) => x.message);
    throw new Error(`${e.message}\nthe page says: ${says || 'nothing'}\nunder it: ${troubles.get(p)?.join('\n') || 'nothing went wrong'}`, { cause: e });
  }
}

export async function start({ args = [] } = {}) {
  const dir = await mkdtemp(join(tmpdir(), 'plate-studio-e2e-'));
  let { child, url } = await serve(join(dir, 'data'));
  const browser = await chromium.launch({ args });
  const errors = [];
  // A test that fails does not reach `stop`: its program and its folder must not outlive it.
  const clear = () => {
    child.kill('SIGKILL');
    rmSync(dir, { recursive: true, force: true });
  };
  process.once('exit', clear);
  const app = {
    dir,
    browser,
    get url() {
      return url;
    },
    /**
     * A page of its own session, as another person's browser would be. In an empty folder it begins
     * with the `sample`, or with the project the page of another kind offers, unless told not to.
     */
    async page({ width = 1440, height = 900, path = '', context = {}, ready = settled, sample = true } = {}) {
      const c = await browser.newContext({ viewport: { width, height }, acceptDownloads: true, ...context });
      const p = await c.newPage();
      p.setDefaultTimeout(10_000);
      const wrong = [];
      troubles.set(p, wrong);
      p.on('requestfailed', (r) => r.failure()?.errorText !== 'net::ERR_ABORTED' && wrong.push(`${r.method()} ${r.url()}: ${r.failure()?.errorText}`));
      p.on('response', (r) => r.status() >= 400 && wrong.push(`${r.request().method()} ${r.url()}: ${r.status()}`));
      p.on('pageerror', (e) => {
        wrong.push(e.message);
        errors.push(`${e.message}\n${e.stack}`);
      });
      p.on('console', (m) => {
        if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errors.push(m.text());
      });
      await loads(() => p.goto(url + path));
      if (sample) {
        const first = p.locator('#begin-sample, #begin-new');
        const opened = p.waitForFunction(() => !['…', 'Chưa có dự án'].includes(document.getElementById('project-name')?.textContent)).catch(() => {});
        await Promise.race([first.waitFor().catch(() => {}), opened]);
        if (await first.isVisible()) await first.click();
      }
      await ready(p);
      return p;
    },
    /** The same on the LightDock page. */
    dock(o = {}) {
      return app.page({ path: 'dock.html', ready: seen, ...o });
    },
    /** Ends the program at once, as a crash would, and starts it again on the same folder. */
    async restart() {
      child.removeAllListeners('exit');
      child.kill('SIGKILL');
      await new Promise((r) => child.once('close', r));
      ({ child, url } = await serve(join(dir, 'data')));
    },
    /** Starts the program again where it was, for the page still open on it; on another `folder` it
     * is another store that answers there. */
    async again(folder = 'data') {
      ({ child, url } = await serve(join(dir, folder), Number(new URL(url).port)));
    },
    async kill() {
      if ((child.exitCode ?? child.signalCode) !== null) return;
      child.removeAllListeners('exit');
      child.kill('SIGKILL');
      await new Promise((r) => child.once('close', r));
    },
    async stop() {
      await browser.close();
      child.removeAllListeners('exit');
      process.off('exit', clear);
      // A program still running holds its files: on Windows they cannot be removed under it.
      const gone = child.exitCode ?? child.signalCode ?? new Promise((r) => child.once('close', r));
      child.kill();
      await gone;
      await rm(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
      if (errors.length) throw new Error(`the page reported:\n${errors.join('\n')}`);
    },
  };
  return app;
}

/** Waits until the review, the solid and the saved file have all caught up with the draft. */
export const settled = (p) =>
  until(p, p.waitForFunction(() => {
    const text = (id) => document.getElementById(id)?.textContent ?? '';
    const busy = document.querySelector('.headline')?.getAttribute('aria-busy') !== 'false';
    return !busy && !/Đang|…/.test(text('export-state')) && !/Đang lưu|chưa lưu/.test(text('save'));
  }));

/** Waits until the LightDock page has examined what is typed there. Its review may be in a drawer. */
export const seen = (p) => until(p, p.locator('.headline[aria-busy="false"]').waitFor({ state: 'attached' }));

/** Follows a link to `hash`, over which the page at once writes what it showed until then. */
export const followed = (p, hash) =>
  p.evaluate((to) => {
    const before = location.hash;
    location.hash = to;
    history.replaceState(null, '', before);
  }, hash);

/**
 * Lays the page behind another tab, where it hears of no changes, and brings it to the front again.
 * What a page does in the moment before it hears of a change is tested so.
 */
export const behind = (p, hidden = true) =>
  p.evaluate((h) => {
    if (h) Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    else delete document.visibilityState;
    document.dispatchEvent(new Event('visibilitychange'));
  }, hidden);

/** Waits until `check` holds, for what moves into place; its last complaint if it never does. */
export async function eventually(check, within = 8000) {
  const end = performance.now() + within;
  for (;;) {
    try {
      return await check();
    } catch (e) {
      if (performance.now() > end) throw e;
      await new Promise((r) => setTimeout(r, 40));
    }
  }
}

/**
 * Where the thing at `css` lies in the window. The drawing is made anew each time it changes, so it is
 * found and measured in one go: found first and measured after, it can be gone in between.
 */
export function box(p, css) {
  return p.evaluate((c) => {
    const { x, y, width, height } = document.querySelector(c).getBoundingClientRect();
    return { x, y, width, height };
  }, css);
}

/** Waits until the plan has stopped moving. */
export async function still(p) {
  let last = null;
  await eventually(async () => {
    const now = JSON.stringify(await box(p, '#plan .sheet'));
    const before = last;
    last = now;
    await p.waitForTimeout(80);
    if (now !== before) throw new Error('the plan is still moving');
  });
}

/** Types a figure as a user does and leaves the field. */
export async function type(p, path, text) {
  const f = field(p, path);
  await f.click();
  await f.fill(text);
  await f.press('Tab');
}
export const field = (p, path) => p.locator(`#inputs [data-path="${path}"]`);
export const findings = (p) => p.locator('#results .finding.is-geometry, #results .finding.is-rule, #results .finding.is-input');
export const status = (p, name) => p.locator('.status', { hasText: name });

/** Approves at `address`, the page of approval that was named, in a tab of its own of `context`. */
export async function approveAt(context, address, how) {
  const tab = await context.newPage();
  try {
    await loads(() => tab.goto(address));
    return await press(tab, how);
  } finally {
    await tab.close();
  }
}
/** Approves what the page shows, or its saved `revision`, on the page for it in another tab. */
export function approve(p, revision = null, how = {}) {
  const id = new URL(p.url()).hash.slice(1);
  return approveAt(p.context(), new URL(`approve.html#project=${id}${revision ? `&revision=${revision}` : ''}`, p.url()).href, how);
}
export const isApproved = (p) => p.locator('.status.is-ok', { hasText: 'Duyệt số liệu' });

/** Saves the draft as a revision called `name`, once a person has approved it. */
export async function keep(p, name) {
  await settled(p);
  if ((await isApproved(p).count()) === 0) {
    await approve(p);
    await isApproved(p).waitFor({ state: 'attached' });
  }
  await p.locator('#keep').click();
  await p.locator('#ask-name').fill(name);
  await p.keyboard.press('Enter');
  await p.locator('#dialog').waitFor({ state: 'hidden' });
  await settled(p);
}

/** The table as text, one hole a row: `B.NE 33 20 6 X +3`. */
export async function table(p) {
  return p.locator('#table tbody tr').evaluateAll((rows) =>
    rows.map((r) => [...r.children].map((c) => c.textContent.replace(/\s+/g, ' ').trim()).join(' ')),
  );
}

/** Presses `button` and keeps the file it gives. */
export async function download(p, button, dir) {
  const [d] = await Promise.all([p.waitForEvent('download'), button.click()]);
  await mkdir(dir, { recursive: true });
  const file = join(dir, d.suggestedFilename());
  await d.saveAs(file);
  return file;
}
export const text = (file) => readFile(file, 'utf8');

/** Scrolls to what `css` finds, looked for and scrolled to in one go: a sheet draws itself anew with each
 * answer of the kernel, and what was found before that is on the page no more. */
export const reveal = (p, css) => p.evaluate((s) => document.querySelector(s).scrollIntoView({ block: 'nearest' }), css);

export async function shot(p, name) {
  if (!shots) return;
  await mkdir(shots, { recursive: true });
  // It may lie under a dialog, where no pointer reaches it.
  await p.evaluate(() => document.getElementById('notice')?.setAttribute('hidden', ''));
  // Off the drawing and the table, which light up under the pointer.
  await p.mouse.move(1, 1);
  await p.screenshot({ path: join(shots, `${name}.png`) });
}

/** The controls over the model and under it that a hand cannot reach on this screen, not even by
 * scrolling what can be scrolled: covered by something, or past an edge. */
export const unreachable = (p) =>
  p.evaluate(() => {
    const held = [document.documentElement, document.body, document.querySelector('.bench')];
    const all = document.querySelectorAll('#model, .tools :is(button, input, select), .player :is(button, input:not(.sr), select, .as-button), .motion :is(button, input, select)');
    return [...all].filter((e) => e.getClientRects().length > 0).flatMap((e) => {
      e.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      // A script can scroll these, a hand cannot.
      const slid = held.some((x) => x.scrollTop !== 0 || x.scrollLeft !== 0);
      for (const x of held) x.scrollTo(0, 0);
      const b = e.getBoundingClientRect();
      const top = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
      return !slid && top && e.contains(top) ? [] : [`${e.id || e.textContent} under ${top?.id || top?.className || top?.tagName || 'nothing'}`];
    });
  });
/** Screens the pages are opened on: a desk, a tablet, and phones upright and on their side. */
export const SCREENS = [[1440, 900], [1024, 768], [390, 844], [375, 667], [360, 640], [844, 390], [915, 412], [667, 375]];
/** Pairs of texts of an SVG that lie on each other by more than a hair, by the browser's own boxes. */
export const crowded = (svg) =>
  svg.evaluate((root) => {
    const all = [...root.querySelectorAll('text')]
      .filter((t) => t.textContent.trim() !== '')
      .map((t) => ({ t: t.textContent.trim(), b: t.getBoundingClientRect() }));
    const out = [];
    for (let i = 0; i < all.length; i += 1) {
      for (let j = i + 1; j < all.length; j += 1) {
        const [a, b] = [all[i].b, all[j].b];
        const w = Math.min(a.right, b.right) - Math.max(a.left, b.left);
        const h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        // Line boxes are taller than letters: a third of a line may be shared by neighbours.
        if (w > 1 && h > 0.35 * Math.min(a.height, b.height)) out.push(`${all[i].t} × ${all[j].t}`);
      }
    }
    return out;
  });

/**
 * Saves the project open on `p` to a file and opens that file again, on a page of a LightDock or a
 * digit. `at` is where that kind is kept, `tail` what its files end with, `wrong` a file of another
 * kind with what the page says of it, and `name` begins the pictures.
 */
export async function outAndIn(app, p, { at, tail, figure, wrong, name }) {
  const id = () => p.evaluate(() => new URLSearchParams(location.hash.slice(1)).get('project'));
  const own = await id();
  const title = await p.locator('#project-name').textContent();
  const source = join(app.dir, 'data', at, `${own}.json`);
  const projects = () => p.locator('#open-projects').click();

  // What is typed and not applied is in no file, and the page says so.
  await type(p, figure[0], figure[1]);
  await seen(p);
  await projects();
  if (!(await p.locator('#project-file').isDisabled())) throw new Error('a file without what is typed');
  await p.locator('#dialog', { hasText: 'Áp dụng hoặc bỏ những số đang gõ' }).waitFor();
  await p.keyboard.press('Escape');
  await p.locator('#drop').click();
  await seen(p);

  await projects();
  const file = await download(p, p.locator('#project-file'), join(app.dir, 'out'));
  const good = await text(file);
  const was = await text(source);
  if (!file.endsWith(tail) || good !== was) throw new Error(`${file} is not what is stored`);

  const give = (body) => p.locator('#import-file').setInputFiles({ name: 'x.json', mimeType: 'application/json', buffer: Buffer.from(body) });
  const says = async (body, words) => {
    await give(body);
    // The words stand in the dialog, where they can be read, and it stays open.
    await p.locator('#dialog #notice.is-bad', { hasText: words }).waitFor();
  };
  await says(good.slice(0, 900), /Tệp không đọc được/);
  await says(wrong.body, wrong.says);
  const altered = JSON.parse(good);
  const [group, one] = figure[0].split('.');
  altered.revisions[0].spec[group][one] = Number(figure[1]);
  await says(JSON.stringify(altered), /Số liệu của mốc R1 không khớp mã nội dung/);
  if (shots) await p.screenshot({ path: join(shots, `${name}-tu-choi.png`) });
  if ((await id()) !== own) throw new Error('a refused file was opened');

  // By the keyboard alone, from the button to the file.
  const button = p.getByRole('button', { name: 'Mở tệp JSON…' });
  // The browser is told to hand the choice over here well before the key: told at the same moment, it
  // may open a window of its own that nobody sees.
  p.on('filechooser', () => {});
  await p.evaluate(() => new Promise((r) => setTimeout(r, 300)));
  await button.focus();
  const [chosen] = await Promise.all([p.waitForEvent('filechooser'), p.keyboard.press('Enter')]);
  await chosen.setFiles(file);
  await p.waitForFunction((t) => document.getElementById('project-name').textContent === t, `${title} (2)`);
  await seen(p);
  await p.locator('#notice', { hasText: `Đã mở “${title} (2)” thành dự án riêng, 1 mốc.` }).waitFor();
  if ((await id()) === own) throw new Error('the copy took the place of the project');
  if ((await text(source)) !== was || (await text(file)) !== good) throw new Error('the file it came from was written');

  // On every screen both buttons are there to be pressed.
  for (const [width, height] of SCREENS) {
    await p.setViewportSize({ width, height });
    await projects();
    for (const b of [button, p.locator('#project-file')]) {
      await b.scrollIntoViewIfNeeded();
      const amiss = await b.evaluate((e) => {
        const r = e.getBoundingClientRect();
        const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        return r.left < 0 || r.right > innerWidth || !e.contains(top) || document.getElementById('dialog').scrollWidth > document.getElementById('dialog').clientWidth;
      });
      if (amiss) throw new Error(`${width} × ${height}: ${await b.textContent()} is out of reach`);
    }
    if (shots && [1440, 390].includes(width)) await p.screenshot({ path: join(shots, `${name}-${width}.png`) });
    await p.keyboard.press('Escape');
  }
}
