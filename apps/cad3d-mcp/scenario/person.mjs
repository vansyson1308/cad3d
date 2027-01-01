// The person who approves, for the scenarios: a hand on the real page in a real browser. No tool
// approves anything, so whoever tries out the whole way needs this, and no agent is to be given it.

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { basename } from 'node:path';

import { loads, playwright } from './pair.mjs';

/**
 * What a person does on the open page of approval: links the `picture` where one is given, or says
 * there is none, confirms each figure nobody gave, and presses the button. `expect` holds the
 * figures that person reads off the drawing: where the page shows others they do not press.
 * The answer is what stood there.
 */
export async function press(page, { picture = null, expect = null } = {}) {
  const state = page.locator('#state');
  await page.locator('#state:not([data-state="loading"])').waitFor();
  const before = await state.getAttribute('data-state');
  assert.ok(['pending', 'stale', 'legacy', 'approved'].includes(before), `the page of approval says: ${await state.innerText()}`);
  const figures = await page.locator('[data-figure]').evaluateAll((rows) => Object.fromEntries(rows.map((r) => [r.dataset.figure, Number(r.dataset.value)])));
  assert.equal(Object.keys(figures).length, 13, 'all thirteen figures are shown');
  if (expect) assert.deepEqual(Object.fromEntries(Object.keys(expect).map((k) => [k, figures[k]])), expect);
  const confirmed = await page.locator('input[data-confirm]').evaluateAll((all) => all.map((c) => c.dataset.confirm));
  if (before === 'approved') return { before, figures, confirmed };
  if (picture) {
    const linked = page.waitForResponse((r) => r.request().method() === 'PUT' && r.url().endsWith('/source'));
    // Handed over by its bytes: a browser started without a language set cannot open every path.
    const kind = /\.jpe?g$/i.test(picture) ? 'jpeg' : 'png';
    await page.locator('#image').setInputFiles({ name: basename(picture), mimeType: `image/${kind}`, buffer: await readFile(picture) });
    assert.equal((await linked).status(), 200, 'the picture is linked');
    await page.locator('#drawing img').waitFor();
  } else if (await page.locator('#manual').isVisible()) {
    await page.locator('#manual').check();
  }
  for (const path of confirmed) await page.locator(`input[data-confirm="${path}"]`).check();
  await page.locator('#approve').click();
  await page.locator('#state[data-state="approved"]').waitFor();
  return { before, figures, confirmed };
}

/**
 * What a person does on the sheet of approval of a project of declared parts: they look at whether it
 * is the content they were told of, and press the button. `hash` is the code of that content,
 * `solids` how many stand in the assembly, and `beside` the parts that move and that nobody judged,
 * which the sheet has to name before the button is pressed. The answer is the state that stood there
 * before.
 */
export async function pressModel(page, { hash, solids, beside = null, picture = null } = {}) {
  // Of a mechanism the sheet has the whole way scanned before it has a button.
  const state = page.locator('#approval-state:not([data-state="sweeping"])');
  await state.waitFor({ timeout: 90_000 });
  const before = await state.getAttribute('data-state');
  assert.ok(['pending', 'stale', 'approved'].includes(before), `the sheet of approval says: ${await state.innerText()}`);
  if (hash) assert.equal(await page.locator('#approval-hash').innerText(), hash, 'another content is on the sheet');
  if (solids) assert.match(await page.locator('#approval').innerText(), new RegExp(`(^|\\D)${solids} khối từ `), 'how many stand there');
  if (beside) {
    const scope = page.locator('#approval-scope');
    assert.equal(await scope.getAttribute('data-not-judged'), beside.join(' '), 'what is not judged');
    for (const id of beside) assert.match(await scope.innerText(), new RegExp(`chưa được chấm: [^.]*${id}`));
  }
  // The picture of this very content, which a person looks at before anything else.
  await page.locator('#approval figure img').waitFor();
  if (before !== 'approved') {
    await page.locator('#approve').click();
    await page.locator('#approval-state[data-state="approved"]').waitFor();
  }
  if (picture) await page.screenshot({ path: picture });
  return before;
}

/** A person at a browser of their own, `after` whom it is to be shut. */
export async function person() {
  const browser = await playwright().launch();
  /** Opens `address` in a page of its own and does `act` there. */
  const at = async (address, act, options) => {
    const page = await browser.newPage(options);
    page.setDefaultTimeout(15_000);
    try {
      await loads(() => page.goto(address));
      return await act(page);
    } finally {
      await page.close();
    }
  };
  return {
    /** Opens the address an agent hands over, `approval.page`, and approves there. */
    approve: (address, how) => at(address, (page) => press(page, how)),
    /** The same of declared parts, whose sheet of approval is on the page of the project. */
    approveModel: (address, how) => at(address, (page) => pressModel(page, how), { viewport: { width: 1440, height: 900 }, deviceScaleFactor: how?.picture ? 2 : 1 }),
    close: () => browser.close(),
  };
}
