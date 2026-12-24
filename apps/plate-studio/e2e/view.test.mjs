// The drawing and the solid: choosing in one shows in the others, by mouse and by keyboard, on a
// desk and on a phone, with WebGL and without.

import assert from 'node:assert/strict';
import test from 'node:test';
import { box, crowded, eventually, field, findings, settled, shot, start, status, still, table, type } from './app.mjs';

const chosen = (p) => p.locator('#plan .hole.on').evaluateAll((all) => all.map((x) => x.dataset.hole).sort());
const rows = (p) => p.locator('#table tr.on').evaluateAll((all) => all.map((x) => x.dataset.hole).sort());

test('on a desk', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();

  await t.test('a row and its hole are chosen together, from either side', async () => {
    await p.locator('#table tr[data-hole="A.SW"]').click();
    assert.deepEqual([await chosen(p), await rows(p)], [['A.SW'], ['A.SW']]);
    await p.locator('#plan [data-hole="B.SE"] .rim').click();
    assert.deepEqual([await chosen(p), await rows(p)], [['B.SE'], ['B.SE']]);
    await p.locator('#table tr[data-hole="B.NW"]').hover();
    assert.equal(await p.locator('#plan .hole.hover').getAttribute('data-hole'), 'B.NW');
    await p.locator('#plan [data-hole="A.NE"] .rim').hover();
    assert.equal(await p.locator('#table tr.hover').getAttribute('data-hole'), 'A.NE');
  });

  await t.test('the choice stays on the way to 3D and back', async () => {
    await p.locator('#to-3d').click();
    assert.equal(await p.locator('.solid-labels .tag.on').textContent(), 'B.SE');
    // From straight above, a hole of the solid lies where the plan has it.
    await p.locator('#look-top').click();
    const area = await box(p, 'canvas.solid');
    const at = (x, y) => {
      const k = Math.min((area.width - 72) / 120, (area.height - 96) / 80);
      return { x: area.width / 2 + x * k, y: area.height / 2 - y * k };
    };
    for (const [id, x, y] of [['A.NW', -40, 25], ['B.NE', 30, 20], ['A.SE', 40, -25]]) {
      await p.locator('canvas.solid').click({ position: at(x, y) });
      assert.deepEqual(await rows(p), [id]);
    }
    await p.locator('canvas.solid').click({ position: at(0, 0) });
    assert.deepEqual(await rows(p), []);
    await p.locator('#table tr[data-hole="A.SE"]').click();
    await p.locator('#to-2d').click();
    assert.deepEqual(await chosen(p), ['A.SE']);
  });

  await t.test('the solid is drawn, turns and comes back to fit', async () => {
    await p.locator('#to-3d').click();
    await p.locator('#look-iso').click();
    const look = () => p.locator('canvas.solid').screenshot().then((b) => b.toString('base64'));
    const differs = (from) => eventually(async () => assert.ok((await look()) !== from, 'the picture changes'));
    const iso = await look();
    await p.locator('canvas.solid').focus();
    for (let i = 0; i < 5; i += 1) await p.keyboard.press('ArrowRight');
    await differs(iso);
    const turned = await look();
    const area = await box(p, 'canvas.solid');
    await p.mouse.move(area.x + 100, area.y + 100);
    await p.mouse.down();
    await p.mouse.move(area.x + 220, area.y + 150, { steps: 5 });
    await p.mouse.up();
    await p.mouse.wheel(0, -400);
    await differs(turned);
    await p.locator('#look-iso').click();
    await eventually(async () => assert.ok((await look()) === iso, 'the first look comes back'));
    // The wall of a chosen hole changes colour, and so does nothing else's name.
    await p.locator('#table tr[data-hole="B.SW"]').click();
    await differs(iso);
    await p.locator('#table tr[data-hole="B.SW"]').click();
    await p.locator('#to-2d').click();
  });

  await t.test('pan, zoom and fit, by wheel, drag and keys', async () => {
    await p.locator('#plan .sheet').waitFor();
    const where = () => box(p, '#plan .sheet');
    const fit = await where();
    const plan = await box(p, '#plan');
    await p.mouse.move(plan.x + plan.width / 2, plan.y + plan.height / 2);
    await p.mouse.wheel(0, -500);
    await p.waitForFunction((w) => document.querySelector('#plan .sheet').getBoundingClientRect().width > w * 1.5, fit.width);
    const near = await where();
    await p.mouse.down();
    await p.mouse.move(plan.x + plan.width / 2 + 60, plan.y + plan.height / 2 + 40, { steps: 4 });
    await p.mouse.up();
    await eventually(async () => {
      const now = await where();
      assert.ok(Math.abs(now.x - near.x - 60) < 1 && Math.abs(now.y - near.y - 40) < 1);
    });
    await p.locator('#fit').click();
    await eventually(async () => assert.deepEqual(await where(), fit));
    await p.locator('#plan svg').focus();
    await p.keyboard.press('+');
    await p.keyboard.press('ArrowLeft');
    await eventually(async () => assert.ok((await where()).width > fit.width));
    await p.keyboard.press('0');
    await eventually(async () => assert.deepEqual(await where(), fit));
  });

  await t.test('a size on the drawing leads to its field', async () => {
    await p.locator('#plan [data-path="b.pitchY"] .tag').click();
    assert.equal(await p.evaluate(() => document.activeElement.dataset.path), 'b.pitchY');
    await p.keyboard.type('38');
    await p.keyboard.press('Enter');
    await settled(p);
    assert.match(await p.locator('#plan [data-path="b.pitchY"] text').textContent(), /B 38/);
    await p.keyboard.press('Control+z');
    await settled(p);
  });

  await t.test('B faces the way it is turned, even where its holes lie alike', async () => {
    const tip = () => p.locator('#plan .arrow.facing line').evaluate((l) => ['x1', 'y1', 'x2', 'y2'].map((a) => Number(l.getAttribute(a)))).then(([a, b, c, d]) => [Math.sign(Math.round(c - a)), Math.sign(Math.round(b - d))]);
    const turn = (deg) => p.locator('#inputs [role="radiogroup"]').nth(1).getByRole('radio', { name: deg, exact: true }).click();
    assert.deepEqual(await tip(), [1, 0]);
    const xy = (await table(p)).map((r) => r.split(' ').slice(1, 4).join()).sort();
    await turn('180°');
    await settled(p);
    assert.deepEqual(await tip(), [-1, 0]);
    // The same holes in the plate, by other names.
    assert.deepEqual((await table(p)).map((r) => r.split(' ').slice(1, 4).join()).sort(), xy);
    assert.match(await p.locator('#results').textContent(), /Hai bản khoan ra cùng một mặt bằng lỗ/);
    await turn('90°');
    await settled(p);
    assert.deepEqual(await tip(), [0, 1]);
    await turn('270°');
    await settled(p);
    assert.deepEqual(await tip(), [0, -1]);
    await turn('0°');
    await settled(p);
  });

  await t.test('a button pressed straight from a field being typed in does its work', async () => {
    await field(p, 'b.pitchX').fill('66');
    await settled(p);
    await findings(p).first().locator('button').first().click();
    assert.equal((await chosen(p)).length, 2);
    await field(p, 'b.pitchX').fill('62');
    await p.locator('#undo').click();
    await settled(p);
    assert.equal(await field(p, 'b.pitchX').inputValue(), '66');
    await p.locator('#undo').click();
    assert.equal(await field(p, 'b.pitchX').inputValue(), '60');
    await field(p, 'plate.width').fill('130');
    await p.locator('#keep').click();
    // Nobody approved these figures yet, so this is where the button leads.
    assert.equal(await p.locator('#to-approval').isVisible(), true);
    await p.keyboard.press('Escape');
    await p.locator('#undo').click();
    await settled(p);
  });

  await t.test('the older plate can be taken off the drawing', async () => {
    await type(p, 'b.centerX', '5');
    await settled(p);
    assert.equal(await p.locator('#plan .ghost circle').count(), 4);
    await p.locator('#ghost').uncheck();
    assert.equal(await p.locator('#plan .ghost').count(), 0);
    await p.locator('#ghost').check();
    await p.locator('#results select').selectOption('');
    await settled(p);
    assert.equal(await p.locator('#ghost-toggle').isVisible(), false);
    assert.equal(await p.locator('#table thead').textContent(), 'LỗXYØ');
    await p.locator('#results select').selectOption('R1');
    await settled(p);
    assert.match((await table(p))[4], /X \+5$/);
  });

  await t.test('names stay off each other at many sizes of plate and zoom', async () => {
    for (const [w, h, px, py] of [['120', '80', '66', '40'], ['300', '60', '40', '30'], ['90', '200', '60', '40'], ['600', '400', '66', '40']]) {
      await type(p, 'plate.width', w);
      await type(p, 'plate.height', h);
      await type(p, 'b.pitchX', px);
      await type(p, 'b.pitchY', py);
      await settled(p);
      await p.locator('#fit').click();
      await still(p);
      for (let z = 0; z < 5; z += 1) {
        assert.deepEqual(await crowded(p.locator('#plan svg')), [], `${w}×${h}, zoom ${z}`);
        await p.locator('#zoom-in').click();
      }
    }
  });
});

test('by keyboard alone', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();
  const now = () => p.evaluate(() => document.activeElement.id || document.activeElement.dataset.key || document.activeElement.textContent.trim());
  const reach = async (what, most = 90) => {
    for (let i = 0; i < most; i += 1) {
      await p.keyboard.press('Tab');
      if (what.test(await now())) {
        // Whoever cannot see where they are cannot work this way.
        const seen = await p.evaluate(() => {
          const e = document.activeElement;
          const box = e.closest('.box') ?? e;
          const c = getComputedStyle(box);
          const tag = e.querySelector?.('.tag, .rim');
          return c.outlineStyle !== 'none' || (tag && Number.parseFloat(getComputedStyle(tag).strokeWidth) >= 3);
        });
        assert.ok(seen, `the focus shows on ${await now()}`);
        return;
      }
    }
    assert.fail(`${what} is out of reach`);
  };
  await reach(/^f-b-pitchX$/);
  await p.keyboard.type('66');
  await p.keyboard.press('Enter');
  await settled(p);
  await reach(/^hole:B\.NE$/);
  await p.keyboard.press('Enter');
  assert.deepEqual(await rows(p), ['B.NE']);
  await reach(/^finding:R_HOLE_GAP/);
  await p.keyboard.press('Enter');
  assert.equal((await chosen(p)).length, 2);
  assert.match(await now(), /^finding:/, 'the focus stays where it was');
  await reach(/^allow:bRotation$/);
  await p.keyboard.press('Space');
  await settled(p);
  assert.equal(await now(), 'allow:bRotation');
  await reach(/^apply:/);
  await p.keyboard.press('Enter');
  assert.match(await now(), /Đã hiểu, áp dụng/);
  await p.keyboard.press('Enter');
  await settled(p);
  assert.equal(await findings(p).count(), 0);
});

test('on a phone 390 px wide', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page({ width: 390, height: 844, context: { hasTouch: true, isMobile: true, deviceScaleFactor: 2 } });
  const tab = (name) => p.locator(`.tabs [data-panel="${name}"]`);
  const fits = async () => {
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'nothing sticks out');
    for (const id of ['#export', '.stage']) {
      const b = await box(p, id);
      assert.ok(b.x >= 0 && b.x + b.width <= 391 && b.height > 30, id);
    }
  };
  await fits();
  await shot(p, 'm1-r1');
  await tab('inputs').tap();
  await field(p, 'b.pitchX').fill('66');
  await field(p, 'b.pitchX').press('Enter');
  await settled(p);
  await eventually(fits);
  assert.equal(await p.locator('#results-tab').textContent(), 'Kết quả • 4 lỗi');
  await tab('results').tap();
  await findings(p).first().locator('button').first().tap();
  await still(p);
  // The pair is in sight above the open drawer, and so is whether a package can go.
  const drawer = await box(p, '#results');
  for (const id of await chosen(p)) {
    const b = await box(p, `#plan [data-hole="${id}"] .rim`);
    assert.ok(b.y + b.height < drawer.y && b.x > 0 && b.x + b.width < 390, id);
  }
  assert.match(await p.locator('#export-state').textContent(), /Bị chặn/);
  await shot(p, 'm2-cap-lo');
  await p.getByLabel('Được phép thử xoay B 90°').check();
  await settled(p);
  await p.locator('.option').getByRole('button', { name: 'Xem trước' }).tap();
  await still(p);
  assert.equal(await p.locator('#results').evaluate((e) => e.classList.contains('open')), false);
  await shot(p, 'm3-xem-truoc');
  await p.locator('#preview-bar').getByRole('button', { name: 'Áp dụng…' }).tap();
  await p.locator('#dialog').getByRole('button', { name: 'Đã hiểu, áp dụng' }).tap();
  await settled(p);
  await p.locator('#to-3d').tap();
  await tab('table').tap();
  await p.locator('#table tr[data-hole="B.NE"] button').tap();
  assert.equal(await p.locator('.solid-labels .tag.on').textContent(), 'B.NE');
  await fits();
  await shot(p, 'm4-3d-bang');
  await p.keyboard.press('Escape');
  assert.equal(await p.evaluate(() => document.activeElement.dataset.panel), 'table');
});

test('without WebGL the 2D work goes on', async (t) => {
  const app = await start({ args: ['--disable-gpu', '--disable-software-rasterizer', '--disable-3d-apis'] });
  t.after(() => app.stop());
  const p = await app.page();
  assert.equal(await p.evaluate(() => document.createElement('canvas').getContext('webgl2')), null);
  await p.locator('#to-3d').click();
  assert.match(await p.locator('#stage-note').textContent(), /Không xem được 3D.*Mặt bằng 2D, soát lỗi và xuất hồ sơ vẫn dùng bình thường/);
  await p.locator('#stage-note').getByRole('button', { name: 'Về mặt bằng 2D' }).click();
  await type(p, 'b.pitchX', '66');
  await settled(p);
  assert.equal(await findings(p).count(), 4);
  assert.match(await status(p, 'Khối hợp lệ').textContent(), /Đạt/);
});
