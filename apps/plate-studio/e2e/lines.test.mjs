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

test('a line that breaks', async (t) => {
  const app = await start();
  t.after(() => app.stop());

  /** Opens `path` in a session of its own; `answer` says what becomes of each request. */
  async function open(path, answer = () => 'continue') {
    const context = await app.browser.newContext({ viewport: { width: 1440, height: 900 } });
    const p = await context.newPage();
    p.setDefaultTimeout(10_000);
    const said = [];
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
      const one = async (what) => {
        let broken = 0;
        const { p, said, close } = await open(path, (w) => (w === what && broken++ === 0 ? 'break' : 'continue'));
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
        } catch (e) {
          stuck.push(`${what}: ${e.message.split('\n')[0]}`);
        } finally {
          await close();
        }
      };
      const left = [...whole];
      await Promise.all([1, 2, 3].map(async () => {
        while (left.length) await one(left.shift());
      }));
      assert.deepEqual(stuck, []);
    });

    await t.test(`${name} says so when a file of it never comes, and opens once it does`, async () => {
      const script = whole.findLast((w) => w.endsWith('.js'));
      let gone = true;
      const { p, said, close } = await open(path, (w) => (gone && w === script ? 'break' : 'continue'));
      const again = p.locator(says(page)).getByRole('button', { name: 'Thử lại' });
      await again.waitFor();
      assert.match(await p.locator(says(page)).innerText(), /Chưa tải đủ trang/);
      assert.equal(said.filter((w) => w === script).length, 3, 'the page is opened anew twice, not for ever');
      gone = false;
      await again.click();
      await ready(p);
      await close();
    });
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
