// A line to the program that breaks before its answer came. A page is some twenty files and
// questions, each on a line of its own: whichever breaks once, the page opens all the same, and
// where one never comes the page says so instead of standing still.

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { loads, seen, settled, start } from './app.mjs';

const PAGES = [
  ['', settled],
  ['dock.html', seen],
  ['digit.html', seen],
  ['model.html', seen],
  ['approve.html', (p) => p.locator('#state[data-state="legacy"]').waitFor()],
];
/** Where each says that something did not come, and where it complains of what went wrong. */
const says = (path) => (path === 'approve.html' ? '#state' : '#results');
const complaint = (path) => (path === 'approve.html' ? '#picture-why' : '#notice');
const asks = (r) => `${r.method()} ${new URL(r.url()).pathname}`;

/**
 * Tries one line that breaks. Windows machines of the CI now and then refuse the browser a line of
 * their own (see `loads`): then more than the one broke, and it was not this that was tried. Only
 * for that error, told by the browser, it is tried anew, three times at most and aloud.
 */
async function tried(name, attempt) {
  for (let left = 3; ; left -= 1) {
    const refused = [];
    try {
      return await attempt(refused);
    } catch (e) {
      if (!refused.length) throw e;
      if (!left) throw new Error(`${e.message.split('\n')[0]} (${refused.join(', ')})`, { cause: e });
      console.log(`${name}: tried anew, the browser was given no line for ${refused.join(', ')}`);
    }
  }
}

test('only what Windows itself refused is tried anew, and never for ever', async (t) => {
  const told = t.mock.method(console, 'log', () => {});
  let times = 0;
  const failing = (n, line) => (refused) => {
    times += 1;
    if (times > n) return 'held';
    if (line) refused.push(line);
    throw new Error('it does not hold');
  };
  await assert.rejects(tried('a fault', failing(1, null)), /^Error: it does not hold$/);
  assert.deepEqual([times, told.mock.callCount()], [1, 0]);
  times = 0;
  assert.equal(await tried('no line', failing(3, 'GET /a.js')), 'held');
  assert.deepEqual([times, told.mock.callCount()], [4, 3]);
  times = 0;
  await assert.rejects(tried('no line', failing(9, 'GET /a.js')), /it does not hold \(GET \/a\.js\)/);
  assert.equal(times, 4);
});

test('a line that breaks', async (t) => {
  const app = await start();
  t.after(() => app.stop());

  /** Opens `path` in a session of its own; `answer` says what becomes of each request, and `refused`
   * is told of those that the browser was given no line for. */
  async function open(path, answer = () => 'continue', refused = []) {
    const context = await app.browser.newContext({ viewport: { width: 1440, height: 900 } });
    const p = await context.newPage();
    // Whether it opens is asked here, not how soon: three at a time, each drawing its solids without
    // a graphics card, need more than ten seconds on a machine that is busy with something else.
    p.setDefaultTimeout(30_000);
    const said = [];
    p.on('requestfailed', (r) => r.failure()?.errorText.includes('ERR_NO_BUFFER_SPACE') && refused.push(asks(r)));
    await p.route('**/*', (route) => {
      const what = asks(route.request());
      said.push(what);
      return answer(what) === 'break' ? route.abort('connectionreset') : route.continue();
    });
    await loads(() => p.goto(app.url + path));
    return { p, said, close: () => context.close() };
  }

  // Something to show on each: nothing is made in a folder by opening a page.
  let id = null;
  for (const [path, ready] of PAGES.slice(0, 3)) {
    const p = await app.page({ path, ready });
    id ??= new URL(p.url()).hash.slice(1);
    await p.context().close();
  }
  // A declared model has no sample to begin with: it is given one.
  const model = JSON.parse(await readFile(new URL('../../parametric/tests/fixtures/lever.json', import.meta.url), 'utf8'));
  const made = await fetch(`${app.url}api/models`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: 'Tay đòn', model }) });
  assert.ok(made.ok);

  for (const [page, ready] of PAGES) {
    const name = page || 'index.html';
    const path = page === 'approve.html' ? `${page}#project=${id}&revision=R1` : page;
    let whole;
    await t.test(`${name} opens, whichever of its requests breaks once`, async () => {
      const { p, said, close } = await open(path);
      await ready(p);
      whole = [...new Set(said)].filter((w) => !/^GET (\/|\/\w+\.html)$|\/api\/changes\//.test(w));
      await close();
      assert.ok(whole.length > (page === 'approve.html' ? 8 : 15), `${whole.length} requests`);
      const stuck = [];
      const breaks = async (what, refused) => {
        let broken = 0;
        const { p, said, close } = await open(path, (w) => (w === what && broken++ === 0 ? 'break' : 'continue'), refused);
        try {
          await ready(p);
          assert.equal(broken > 0, true, 'it was never asked');
          if (!/icon\.svg|start\.js/.test(what)) {
            // A page may stand without its style for the moment before it is opened anew.
            const end = Date.now() + 5000;
            while (said.filter((w) => w === what).length < 2 && Date.now() < end) await new Promise((r) => setTimeout(r, 20));
            assert.ok(said.filter((w) => w === what).length > 1, 'it was not asked again');
            await ready(p);
          }
          assert.equal(await p.locator(complaint(page)).evaluate((e) => e.checkVisibility() && e.innerText.trim()), false, 'the page complains');
          assert.equal(await p.evaluate(() => [...document.styleSheets].every((s) => s.cssRules.length > 0)), true, 'a style is missing');
        } finally {
          await close();
        }
      };
      const one = (what) => tried(`${name}, ${what}`, (refused) => breaks(what, refused)).catch((e) => stuck.push(`${what}: ${e.message.split('\n')[0]}`));
      const left = [...whole];
      await Promise.all([1, 2, 3].map(async () => {
        while (left.length) await one(left.shift());
      }));
      assert.deepEqual(stuck, []);
    });

    await t.test(`${name} says so when a file of it never comes, and opens once it does`, () => tried(name, async (refused) => {
      const script = whole.findLast((w) => w.endsWith('.js'));
      let gone = true;
      const { p, said, close } = await open(path, (w) => (gone && w === script ? 'break' : 'continue'), refused);
      try {
        const again = p.locator(says(page)).getByRole('button', { name: 'Thử lại' });
        await again.waitFor();
        assert.match(await p.locator(says(page)).innerText(), /Chưa tải đủ trang/);
        assert.equal(said.filter((w) => w === script).length, 3, 'the page is opened anew twice, not for ever');
        gone = false;
        await again.click();
        await ready(p);
      } finally {
        await close();
      }
    }));
  }

  await t.test('what is saved is never sent twice', async () => {
    const { p, said, close } = await open('', (w) => (/^PUT /.test(w) ? 'break' : 'continue'));
    await settled(p);
    await p.evaluate(async () => {
      const { api } = await import('./api.js');
      window.met = await api.rename('p-000000000000', 1, 'x').then(() => 'answered', (e) => e.code);
    });
    assert.equal(await p.evaluate(() => window.met), 'offline');
    assert.equal(said.filter((w) => /^PUT .*\/name$/.test(w)).length, 1);
    await close();
  });
});
