// The whole acceptance scenario by hand and eye: every step through the page, every file real.

import assert from 'node:assert/strict';
import { join } from 'node:path';
import test from 'node:test';
import { approve, crowded, download, eventually, field, findings, isApproved, keep, loads, settled, shot, start, status, still, table, text, type, verify } from './app.mjs';

const R1 = [
  'A.NE 40 25 8 giữ nguyên',
  'A.NW −40 25 8 giữ nguyên',
  'A.SW −40 −25 8 giữ nguyên',
  'A.SE 40 −25 8 giữ nguyên',
  'B.NE 30 20 6 giữ nguyên',
  'B.NW −30 20 6 giữ nguyên',
  'B.SW −30 −20 6 giữ nguyên',
  'B.SE 30 −20 6 giữ nguyên',
];

test('from the customer’s change to a package that opens again', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page({ context: { deviceScaleFactor: 2 } });
  const files = join(app.dir, 'files');

  await t.test('R1 is on the bench at once', async () => {
    assert.equal(await p.locator('#project-name').textContent(), 'Đổi cụm gá • 01');
    assert.deepEqual(await table(p), R1);
    assert.match(await p.locator('.headline .lead').textContent(), /Đạt quy tắc đã nhập\. Chỗ sát nhất còn 4,18.mm/);
    assert.match(await status(p, 'Khối hợp lệ').textContent(), /1 khối, 8 lỗ xuyên, thể tích 74286,73.mm³/);
    assert.match(await status(p, 'Lắp ráp').textContent(), /Chưa kiểm tra/);
    // The sample comes with a revision nobody has approved.
    assert.equal(await p.locator('#export-state').textContent(), 'Duyệt R1 trước khi xuất');
    await approve(p, 'R1');
    await isApproved(p).waitFor({ state: 'attached' });
    await settled(p);
    assert.equal(await p.locator('#export-state').textContent(), 'R1 sẵn sàng');
    assert.equal(await p.locator('#plan .hole').count(), 8);
    await shot(p, '1-r1');
  });

  await t.test('B wider by 6 mm: four holes move 3 mm and four gaps fail', async () => {
    await type(p, 'b.pitchX', '66');
    await settled(p);
    const rows = await table(p);
    assert.deepEqual(rows.slice(0, 4), R1.slice(0, 4));
    assert.deepEqual(rows.slice(4), ['B.NE 33 20 6 X +3', 'B.NW −33 20 6 X −3', 'B.SW −33 −20 6 X −3', 'B.SE 33 −20 6 X +3']);
    const lead = await p.locator('.headline .lead').textContent();
    assert.match(lead, /Bốn lỗ B dịch 3.mm\. Phần vật liệu còn lại chỉ 1,60.mm/);
    assert.match(await p.locator('.headline .question').textContent(), /Hỏi khách: thiết bị B có được xoay 90° không\?/);
    assert.equal(await findings(p).count(), 4);
    assert.match(await status(p, 'Khối hợp lệ').textContent(), /Đạt.*74286,73.mm³/);
    assert.match(await status(p, 'Quy tắc xưởng').textContent(), /4 chỗ chưa đạt/);
    assert.equal(await p.locator('#export-state').textContent(), 'Bị chặn, còn 4 chỗ chưa đạt');
    assert.equal(await p.locator('.ghost circle').count(), 4);
    await shot(p, '2-chua-dat');
  });

  await t.test('each fault shows its two holes and the material between', async () => {
    for (let i = 0; i < 4; i += 1) {
      const f = findings(p).nth(i).locator('button').first();
      const pair = /^(\S+) và (\S+) chỉ còn 1,60/.exec((await f.locator('.finding-title').textContent()).replace(/\u00a0/g, ' '));
      await f.click();
      await still(p);
      const on = await p.locator('#plan .hole.on').evaluateAll((all) => all.map((h) => h.dataset.hole));
      assert.deepEqual(on.sort(), [pair[1], pair[2]].sort());
      assert.equal(await p.locator('#plan .gap.on .bar').count(), 1);
      assert.equal(await p.locator('#plan .callout text').textContent(), '1,60 mm');
      assert.match(await findings(p).nth(i).textContent(), /thiếu 1,40/);
      // Both holes are wholly in sight.
      await eventually(async () => {
        const out = await p.evaluate((ids) => {
          const f = document.querySelector('#plan').getBoundingClientRect();
          return ids.filter((id) => {
            const r = document.querySelector(`#plan [data-hole="${id}"] .rim`).getBoundingClientRect();
            return !(r.width > 0 && r.left > f.left && r.top > f.top && r.right < f.right && r.bottom < f.bottom);
          });
        }, on);
        assert.deepEqual(out, []);
      });
      if (i === 0) await shot(p, '3-chon-cap-lo');
    }
  });

  await t.test('a wider plate does not mend a gap between holes', async () => {
    await type(p, 'plate.width', '140');
    await settled(p);
    assert.equal(await findings(p).count(), 4);
    await p.locator('#undo').click();
    await settled(p);
    assert.equal(await field(p, 'plate.width').inputValue(), '120');
  });

  await t.test('no package, but a fault report marked as one', async () => {
    await p.locator('#export').click();
    assert.match(await p.locator('#pack-block').textContent(), /Bị chặn, còn 4 chỗ chưa đạt/);
    assert.equal(await p.locator('#pack').count(), 0);
    const file = await download(p, p.locator('#report'), files);
    assert.match(file, /BAO-CAO-LOI_Doi-cum-ga-01_[0-9a-f]{8}\.svg$/);
    assert.match(await text(file), /BÁO CÁO LỖI/);
    await p.keyboard.press('Escape');
  });

  await t.test('locked, the search says there is nothing to offer', async () => {
    assert.match(await p.locator('.explain').textContent(), /Không có phương án trong phạm vi đã thử/);
    assert.equal(await p.locator('.option').count(), 0);
  });

  await t.test('allowed, a turned B is shown apart from the draft', async () => {
    await p.getByLabel('Được phép thử xoay B 90°').check();
    await settled(p);
    assert.equal(await p.locator('.option').count(), 1);
    await p.locator('.option').getByRole('button', { name: 'Xem trước' }).click();
    await still(p);
    assert.match(await p.locator('#preview-bar').textContent(), /Bản nháp chưa đổi\. Chỗ sát nhất còn 4,00 mm\. Cần hỏi khách/);
    const rows = await table(p);
    assert.deepEqual(rows.slice(4).map((r) => r.split(' ').slice(0, 4).join(' ')), ['B.NE −20 33 6', 'B.NW −20 −33 6', 'B.SW 20 −33 6', 'B.SE 20 33 6']);
    assert.equal(await p.locator('#plan .gap.fits .callout text').textContent(), '4,00 mm');
    assert.equal(await field(p, 'b.rotation').getAttribute('aria-checked'), 'true');
    assert.deepEqual(await crowded(p.locator('#plan svg')), []);
    await shot(p, '4-xem-truoc-xoay');
    await p.locator('#preview-bar').getByRole('button', { name: 'Thoát' }).click();
    assert.match((await table(p))[4], /^B\.NE 33 20/);
    assert.equal(await findings(p).count(), 4);
  });

  await t.test('it is applied only after a warning is read, and can be undone and redone', async () => {
    await p.locator('.option').getByRole('button', { name: 'Áp dụng…' }).click();
    const dialog = p.locator('#dialog');
    assert.match(await dialog.textContent(), /Hỏi khách trước khi dùng bản này/);
    await dialog.getByRole('button', { name: 'Hủy' }).click();
    assert.equal(await findings(p).count(), 4);
    await p.locator('.option').getByRole('button', { name: 'Áp dụng…' }).click();
    await dialog.getByRole('button', { name: 'Đã hiểu, áp dụng' }).click();
    await settled(p);
    assert.equal(await findings(p).count(), 0);
    assert.match(await p.locator('#results').textContent(), /Hướng thiết bị B đổi 0° → 90°/);
    assert.match(await p.locator('.headline .question').textContent(), /Cần khách xác nhận hướng mới của thiết bị B/);
    assert.equal(await p.locator('#export-state').textContent(), 'Duyệt số trước khi xuất');
    await p.keyboard.press('Control+z');
    await settled(p);
    assert.equal(await findings(p).count(), 4);
    await p.keyboard.press('Control+Shift+z');
    await settled(p);
    assert.equal(await findings(p).count(), 0);
    assert.match((await table(p))[4], /^B\.NE −20 33 6/);
  });

  let zip;
  await t.test('R2 is saved, compared with R1 and sent out', async () => {
    await p.locator('#f-note').fill('Khách xem hướng cổng nối trước thứ Sáu');
    await keep(p, 'B xoay 90°, chờ khách xác nhận');
    assert.equal(await p.locator('#export-state').textContent(), 'R2 sẵn sàng');
    const changes = await p.locator('#results .group', { hasText: 'Thay đổi so với' }).textContent();
    assert.match(changes, /Bước X của B60 mm → 66 mm/);
    assert.match(changes, /Hướng của B0° → 90°/);
    assert.match(changes, /Lỗ A giữ nguyên vị trí/);
    await p.locator('#to-3d').click();
    await eventually(async () => assert.equal(await p.locator('.solid-labels .tag').count(), 8));
    assert.equal(await p.locator('#stage-note').isVisible(), false);
    await shot(p, '5-r2-3d');
    await p.locator('#to-2d').click();
    await p.locator('#export').click();
    zip = await download(p, p.locator('#pack'), files);
    assert.match(zip, /Doi-cum-ga-01_R2\.zip$/);
    await settled(p);
    const said = await verify(zip);
    assert.match(said, /R2/);
    assert.match(said, /74286[,.]725877/);
  });

  await t.test('after a crash of the program and a reload the bench is as it was', async () => {
    await app.restart();
    await loads(() => p.goto(app.url));
    await settled(p);
    assert.equal(await p.locator('#export-state').textContent(), 'R2 sẵn sàng');
    assert.match((await table(p))[4], /^B\.NE −20 33 6/);
    await p.locator('#undo').click();
    await settled(p);
    assert.equal(await findings(p).count(), 4);
    await p.locator('#redo').click();
    await settled(p);
    assert.equal(await p.locator('#export-state').textContent(), 'R2 sẵn sàng');
  });

  await t.test('another person opens the JSON of the package and finds the same R2', async () => {
    const { unzip } = await import('./zip.mjs');
    const inside = await unzip(zip);
    assert.deepEqual(Object.keys(inside), ['Doi-cum-ga-01_R2.step', 'project.json', 'holes.csv', 'review.svg', 'Doi-cum-ga-01_R2.dxf', 'manifest.json']);
    const manifest = JSON.parse(inside['manifest.json']);
    const sent = JSON.parse(inside['project.json']);
    const other = await start();
    try {
      const q = await other.page();
      await q.locator('#open-projects').click();
      await q.locator('#import-file').setInputFiles({ name: 'project.json', mimeType: 'application/json', buffer: inside['project.json'] });
      await q.locator('#notice').waitFor();
      await settled(q);
      assert.equal(await q.locator('#project-name').textContent(), 'Đổi cụm gá • 01 (2)');
      // The approval stayed with whoever gave it: here a person looks at the figures anew.
      assert.equal(await q.locator('#export-state').textContent(), 'Duyệt R2 trước khi xuất');
      const want = { 'plate.width': '120', 'plate.height': '80', 'plate.thickness': '8', 'a.pitchX': '80', 'a.pitchY': '50', 'a.diameter': '8', 'b.pitchX': '66', 'b.pitchY': '40', 'b.diameter': '6', 'rules.minHoleGap': '3', 'rules.minEdgeGap': '3' };
      for (const [path, v] of Object.entries(want)) assert.equal(await field(q, path).inputValue(), v, path);
      assert.equal(await q.locator('#inputs [role="radio"][aria-checked="true"]').nth(1).textContent(), '90°');
      // The table's coordinates are the CSV's, hole by hole.
      const csv = inside['holes.csv'].toString().trim().split('\r\n').slice(1).map((l) => l.replaceAll('"', '').split(','));
      const rows = (await table(q)).map((r) => r.replaceAll('−', '-').split(' ').slice(0, 4));
      assert.deepEqual(rows, csv.map(([id, , x, y, d]) => [id, x, y, d]));
      assert.match(await status(q, 'Khối hợp lệ').textContent(), /74286,73.mm³/);
      assert.ok(Math.abs(manifest.step.volumeMm3 - 74286.725877) < 1e-5);
      await q.locator('#open-milestones').click();
      assert.match(await q.locator('[data-revision="R2"]').textContent(), new RegExp(manifest.revision.revisionHash.slice(0, 12)));
      assert.match(await q.locator('[data-revision="R1"]').textContent(), new RegExp(sent.revisions[0].revisionHash.slice(0, 12)));
      await q.keyboard.press('Escape');

      // Work goes on, and what was sent stays as it was.
      await type(q, 'plate.thickness', '10');
      await settled(q);
      await keep(q, 'Dày 10');
      assert.equal(await q.locator('#export-state').textContent(), 'R3 sẵn sàng');
      await q.locator('#export').click();
      const now = JSON.parse(await text(await download(q, q.locator('#project-file'), files)));
      assert.deepEqual(now.revisions.slice(0, 2), sent.revisions);
      assert.equal(now.revisions[2].parent, 'R2');
    } finally {
      await other.stop();
    }
  });

  await t.test('the review sheet has no text on text', async () => {
    const { unzip } = await import('./zip.mjs');
    const svg = (await unzip(zip))['review.svg'].toString();
    const c = await app.browser.newContext({ viewport: { width: 1600, height: 1140 } });
    const q = await c.newPage();
    await q.setContent(`<body style="margin:0">${svg.replace(/<\?xml[^>]*\?>/, '')}</body>`);
    await q.locator('svg').evaluate((s) => (s.setAttribute('width', 1588), s.setAttribute('height', 1123)));
    assert.deepEqual(await crowded(q.locator('svg')), []);
    assert.match(svg, /Bản rà soát để hỏi giá • không đo theo tỷ lệ in/);
    await shot(q, '6-review-svg');
    await c.close();
  });
});
