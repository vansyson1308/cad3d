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

/** A person at a browser of their own, `after` whom it is to be shut. */
export async function person() {
  const browser = await playwright().launch();
  return {
    /** Opens the address an agent hands over, `approval.page`, and approves there. */
    async approve(address, how) {
      const page = await browser.newPage();
      page.setDefaultTimeout(15_000);
      try {
        await loads(() => page.goto(address));
        return await press(page, how);
      } finally {
        await page.close();
      }
    },
    close: () => browser.close(),
  };
}
