// Answers that come late, out of order or not at all: the page never shows an old one as the
// present, and never lets a package go while it does not know.

import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import test from 'node:test';
import { behind, download, field, findings, keep, loads, settled, start, status, table, text, type } from './app.mjs';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

test('late and lost answers', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();
  const state = () => p.locator('#export-state').textContent();

  await t.test('the export is shut from the first key', async () => {
    const seen = await p.evaluate(async () => {
      const input = document.querySelector('[data-path="b.pitchX"]');
      input.focus();
      input.value = '61';
      input.dispatchEvent(new Event('input', { bubbles: true }));
      await Promise.resolve();
      return document.getElementById('export-state').textContent;
    });
    assert.equal(seen, 'Đang soát thay đổi');
    await settled(p);
    await type(p, 'b.pitchX', '60');
    await settled(p);
  });

  await t.test('an old review that comes last changes nothing', async () => {
    // The page cancels a request it no longer needs. Here the cancelling is taken away too, so
    // that the old answer does arrive, after the new one.
    await p.evaluate(() => {
      const real = window.fetch;
      let first = true;
      window.late = 0;
      window.fetch = async (url, o = {}) => {
        const slow = url === '/api/evaluate' && first;
        if (slow) {
          first = false;
          window.asked = true;
        }
        const answer = await real(url, url === '/api/evaluate' ? { ...o, signal: undefined } : o);
        if (slow) {
          await new Promise((r) => setTimeout(r, 900));
          window.late += 1;
        }
        return answer;
      };
      window.restore = () => {
        window.fetch = real;
      };
    });
    await field(p, 'b.pitchX').fill('66');
    await p.waitForFunction(() => window.asked);
    await field(p, 'b.pitchX').fill('58');
    await p.keyboard.press('Tab');
    await settled(p);
    assert.equal(await findings(p).count(), 0);
    await p.waitForFunction(() => window.late === 1);
    await wait(100);
    assert.equal(await findings(p).count(), 0);
    assert.match((await table(p))[4], /^B\.NE 29 20/);
    await p.evaluate(() => window.restore());
  });

  await t.test('an old solid that comes last is not shown as the new one', async () => {
    let held = null;
    let late = false;
    await p.route('**/api/build', async (route) => {
      if (held === null) {
        held = route.fetch();
        const answer = await held;
        await wait(1200);
        await route.fulfill({ response: answer }).catch(() => {});
        late = true;
      } else {
        await route.continue();
      }
    });
    await type(p, 'plate.thickness', '9');
    await p.waitForFunction(() => document.getElementById('export-state').textContent === 'Đang dựng khối');
    await type(p, 'plate.thickness', '10');
    await settled(p);
    const volume = /thể tích ([\d,]+)/.exec(await status(p, 'Khối hợp lệ').textContent())[1];
    assert.equal(volume, '92858,41');
    while (!late) await wait(50);
    await wait(100);
    assert.match(await status(p, 'Khối hợp lệ').textContent(), /92858,41/);
    await p.unroute('**/api/build');
  });

  await t.test('while a solid is being built the last one is marked as such', async () => {
    await p.locator('#to-3d').click();
    let let_go;
    const gate = new Promise((r) => (let_go = r));
    await p.route('**/api/build', async (route) => {
      await gate;
      await route.continue();
    });
    await type(p, 'plate.thickness', '12');
    await p.locator('#stage-note').waitFor();
    assert.match(await p.locator('#stage-note').textContent(), /Hình dưới là khối hợp lệ gần nhất, không phải bản đang sửa/);
    assert.equal(await p.locator('#export').evaluate((b) => b.classList.contains('is-shut')), true);
    await p.locator('#export').click();
    assert.equal(await p.locator('#pack').count(), 0);
    await p.keyboard.press('Escape');
    let_go();
    await settled(p);
    assert.equal(await p.locator('#stage-note').isVisible(), false);
    await p.unroute('**/api/build');
    await p.locator('#to-2d').click();
  });

  await t.test('a layout with no solid still has its plan and its reason', async () => {
    await type(p, 'b.pitchX', '76');
    await type(p, 'b.pitchY', '46');
    await settled(p);
    assert.match(await p.locator('.headline .lead').textContent(), /Hình chưa dựng được/);
    assert.match(await findings(p).first().textContent(), /cắt vào/);
    assert.equal(await p.locator('#plan .hole').count(), 8);
    await p.locator('#to-3d').click();
    assert.match(await p.locator('#stage-note').textContent(), /không dựng thành khối được\. Hình dưới là khối hợp lệ gần nhất/);
    await p.locator('#to-2d').click();
    // One centre on another: a mark of its own, and nothing divided by 0.
    await type(p, 'b.pitchX', '80');
    await type(p, 'b.pitchY', '50');
    await settled(p);
    assert.match(await findings(p).first().textContent(), /trùng tâm/);
    await findings(p).first().locator('button').first().click();
    await p.locator('#plan .gap.on .same').waitFor();
    assert.equal(await p.locator('#plan .callout text').textContent(), 'Trùng tâm');
    await type(p, 'b.pitchX', '60');
    await type(p, 'b.pitchY', '40');
    await type(p, 'plate.thickness', '8');
    await settled(p);
    assert.equal(await state(), 'Duyệt R1 trước khi xuất');
  });

  await t.test('a write the disk refuses is said, and the work can be taken away', async () => {
    await p.route('**/draft', (route) =>
      route.fulfill({ status: 507, contentType: 'application/json', body: JSON.stringify({ error: { code: 'diskFull', message: 'Ổ đĩa đã đầy, chưa ghi được.' } }) }),
    );
    await type(p, 'b.pitchX', '64');
    await p.locator('.save.is-failed').waitFor();
    assert.match(await p.locator('#save').textContent(), /Chưa lưu được\. Ổ đĩa đã đầy/);
    const file = await download(p, p.locator('#save').getByRole('button', { name: 'Tải tệp dự án' }), join(app.dir, 'files'));
    assert.equal(JSON.parse(await text(file)).draft.spec.b.pitchX, 64);
    await p.unroute('**/draft');
    await p.locator('#save').getByRole('button', { name: 'Thử lại' }).click();
    await settled(p);
    assert.match(await p.locator('#save').textContent(), /Đã lưu/);
  });

  await t.test('another program at the file as it is written: the page reads again, and writes again only when told to', async () => {
    const id = await p.evaluate(() => location.hash.slice(1));
    const file = join(app.dir, 'data', 'projects', `${id}.json`);
    const message = 'Một chương trình khác vừa thay tệp này trong kho.';
    let asked = 0;
    let meanwhile = () => {};
    await p.route('**/draft', async (route) => {
      asked += 1;
      if (asked > 1) return route.continue();
      await meanwhile();
      return route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ error: { code: 'changed_outside', message, file: 'changed' } }) });
    });
    // The same figures are there: what is typed waits here for the user.
    await type(p, 'b.pitchX', '63');
    await p.locator('.save.is-failed').waitFor();
    assert.match(await p.locator('#save').textContent(), /Chưa lưu được\. Một chương trình khác vừa thay/);
    await wait(1500);
    assert.equal(asked, 1);
    await p.locator('#save').getByRole('button', { name: 'Thử lại' }).click();
    await p.locator('.save.is-saved').waitFor();
    assert.equal(JSON.parse(await text(file)).project.draft.spec.b.pitchX, 63);
    // Other figures are there: both are kept, and the user says which goes on.
    asked = 0;
    meanwhile = async () => {
      const s = JSON.parse(await text(file));
      s.project.draft.spec.plate.width = 140;
      await writeFile(file, JSON.stringify(s));
    };
    await type(p, 'plate.height', '88');
    await p.locator('.save.is-conflict').waitFor();
    assert.equal(await field(p, 'plate.height').inputValue(), '88');
    await wait(1500);
    assert.equal(asked, 1);
    assert.deepEqual(JSON.parse(await text(file)).project.draft.spec.plate, { width: 140, height: 80, thickness: 8 });
    await p.locator('#save').getByRole('button', { name: 'Mở bản mới nhất' }).click();
    await p.locator('.save.is-conflict').waitFor({ state: 'detached' });
    await settled(p);
    assert.equal(await field(p, 'plate.width').inputValue(), '140');
    await p.unroute('**/draft');
  });

  await t.test('two windows: the one behind is told and loses nothing', async () => {
    const q = await app.page({ path: await p.evaluate(() => location.hash) });
    await behind(p);
    await type(q, 'plate.width', '130');
    await settled(q);
    await type(p, 'plate.height', '90');
    await p.locator('.save.is-conflict').waitFor();
    assert.match(await p.locator('#save').textContent(), /sửa ở cửa sổ khác/);
    assert.equal(await field(p, 'plate.height').inputValue(), '90');
    const file = await download(p, p.locator('#save').getByRole('button', { name: 'Tải bản đang sửa' }), join(app.dir, 'files'));
    assert.equal(JSON.parse(await text(file)).draft.spec.plate.height, 90);
    await p.locator('#save').getByRole('button', { name: 'Mở bản mới nhất' }).click();
    await p.locator('.save.is-conflict').waitFor({ state: 'detached' });
    await settled(p);
    assert.equal(await field(p, 'plate.width').inputValue(), '130');
    assert.equal(await field(p, 'plate.height').inputValue(), '80');
    await behind(p, false);
    await q.context().close();
  });

  await t.test('without the program the page says so and picks up when it is back', async () => {
    await keep(p, 'Rộng 130');
    await app.kill();
    await field(p, 'b.pitchX').fill('55');
    await p.getByRole('button', { name: 'Soát lại' }).first().waitFor();
    assert.match(await p.locator('.headline').textContent(), /Không liên lạc được với Plate Studio/);
    assert.equal(await state(), 'Chưa soát được');
    await p.locator('.save.is-failed').waitFor();
    assert.match(await p.locator('#save').textContent(), /Chưa lưu được/);
    await app.again();
    await p.locator('#save').getByRole('button', { name: 'Thử lại' }).click();
    await p.locator('.save.is-saved').waitFor();
    await p.getByRole('button', { name: 'Soát lại' }).first().click();
    await settled(p);
    assert.match((await table(p))[4], /^B\.NE 27,5 20/);
    await loads(() => p.reload());
    await settled(p);
    assert.equal(await field(p, 'b.pitchX').inputValue(), '55');
  });
});
