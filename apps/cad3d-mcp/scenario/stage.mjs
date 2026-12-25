// The LightDock page as a hand and an eye have it: its solids alone on a stage of a fixed size, for
// pictures to be laid beside a reference, and its slider dragged as a person drags it.

import assert from 'node:assert/strict';

/** What stands round the picture says how large the stage is; for a reference it is always this. */
const STAGE = { width: '800px', height: '480px' };

export const settled = async (p) => {
  await p.locator('.headline[aria-busy="false"]').waitFor();
  await p.evaluate(async (size) => {
    Object.assign(document.getElementById('model').style, size, { right: 'auto', bottom: 'auto' });
    // The page draws again when it is told of the new size.
    for (let i = 0; i < 3; i += 1) await new Promise(requestAnimationFrame);
  }, STAGE);
};

/**
 * The solids as they are drawn now, with all that stands over them on the stage hidden while it is
 * taken: some machines draw letters with coloured rims, which are no part of a solid.
 */
export async function bare(p) {
  const over = (to) => p.evaluate((v) => {
    const canvas = document.querySelector('#model canvas');
    for (const e of canvas.closest('.stage').querySelectorAll('*')) if (!e.contains(canvas)) e.style.visibility = v;
  }, to);
  await over('hidden');
  const png = await p.locator('#model canvas').screenshot();
  await over('');
  return png;
}

/** The same at `sample`. */
export async function photographed(p, sample) {
  await p.locator('#trace-sample').fill(String(sample));
  return bare(p);
}

/** What the page says of the sample it shows: four places that must agree. */
export const told = async (p) => ({
  slider: await p.locator('#trace-sample').inputValue(),
  says: await p.locator('#trace-now').textContent(),
  label: (await p.locator('.solid-labels').textContent()).trim(),
  address: await p.evaluate(() => new URLSearchParams(location.hash.slice(1)).get('sample')),
});

/**
 * The slider dragged by hand from the first sample to the last and back to 7, while answers asked
 * for before that are still on their way. `meanwhile` does something elsewhere that makes the page
 * ask; what it is answered is held until the hand has let go. What the page shows then, and what it
 * shows once the late answers have come, are the same: that is given back.
 */
export async function dragged(p, meanwhile, asks = '**/api/traces') {
  const held = [];
  let release;
  const gate = new Promise((r) => (release = r));
  await p.route(asks, async (route) => {
    // Answered as things stood when the page asked, and handed over late.
    const response = await route.fetch();
    held.push(new URL(route.request().url()).pathname);
    await gate;
    await route.fulfill({ response });
  });
  const slider = p.locator('#trace-sample');
  await slider.fill('1');
  await meanwhile();
  for (let i = 0; !held.length; i += 1) {
    assert.ok(i < 100, 'the page asked for nothing, so nothing could come late');
    await p.waitForTimeout(50);
  }
  const box = await slider.boundingBox();
  const at = (n) => box.x + 8 + ((box.width - 16) * (n - 1)) / 10;
  const y = box.y + box.height / 2;
  await p.mouse.move(at(1), y);
  await p.mouse.down();
  await p.mouse.move(at(11), y, { steps: 5 });
  assert.equal(await slider.inputValue(), '11');
  await p.mouse.move(at(7), y, { steps: 3 });
  await p.mouse.up();
  // The address follows a moving slider at most twice a second, so it may be half a second behind.
  for (let i = 0; i < 20 && (await told(p)).address !== '7'; i += 1) await p.waitForTimeout(50);
  const now = await told(p);
  assert.deepEqual([now.slider, now.address], ['7', '7']);
  const came = Promise.all(held.map((path) => p.waitForResponse((r) => new URL(r.url()).pathname === path)));
  release();
  await came;
  await p.waitForTimeout(500);
  await p.unroute(asks);
  assert.deepEqual(await told(p), now, 'something late was laid over what is shown');
  return { way: '1 → 11 → 7', answersThatCameAfter: held, shows: now };
}
