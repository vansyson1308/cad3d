// The helper that loads a page again where the browser was given no line. It must not hide a fault of
// the program: only a question that was never sent is asked again, only a few times, and aloud.

import assert from 'node:assert/strict';
import test from 'node:test';

import { beside, loads, start } from './app.mjs';

const noLine = () => new Error('page.goto: net::ERR_NO_BUFFER_SPACE at http://127.0.0.1:1/\nCall log:');

/** Something that fails `n` times and then loads, and how often it was asked. */
function failing(n, error) {
  let asked = 0;
  const go = async () => {
    asked += 1;
    if (asked <= n) throw error();
    return 'loaded';
  };
  return { go, asked: () => asked };
}

test('no line for the browser: asked again three times at most, and each time is told', async (t) => {
  const told = t.mock.method(console, 'log', () => {});
  for (const n of [0, 1, 3]) {
    told.mock.resetCalls();
    const { go, asked } = failing(n, noLine);
    assert.equal(await loads(go), 'loaded');
    assert.deepEqual([asked(), told.mock.callCount()], [n + 1, n]);
  }
  const { go, asked } = failing(9, noLine);
  await assert.rejects(loads(go), /ERR_NO_BUFFER_SPACE/);
  assert.equal(asked(), 4);
});

test('a program that had the question and gave no answer is a fault, and stands', async (t) => {
  for (const said of ['ERR_CONNECTION_REFUSED', 'ERR_CONNECTION_RESET', 'ERR_EMPTY_RESPONSE', 'ERR_TIMED_OUT']) {
    const { go, asked } = failing(9, () => new Error(`page.goto: net::${said}`));
    await assert.rejects(loads(go), new RegExp(said));
    assert.equal(asked(), 1, said);
  }
  // The same with a real browser, and a server that hangs up once it has read the question.
  const app = await start();
  t.after(() => app.stop());
  let had = 0;
  const url = await beside(t, (request) => {
    if (request.url === '/') had += 1;
    request.socket.destroy();
  });
  const context = await app.browser.newContext();
  const page = await context.newPage();
  let asked = 0;
  await assert.rejects(loads(() => {
    asked += 1;
    return page.goto(url);
  }), /ERR_EMPTY_RESPONSE|ERR_CONNECTION_RESET/);
  assert.equal(asked, 1);
  assert.ok(had > 0, 'the server never had it');
});
