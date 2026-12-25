// Typing: commas and points, what is refused, one step back a change, and what survives a reload.

import assert from 'node:assert/strict';
import test from 'node:test';
import { field, findings, keep, loads, settled, start, status, table, type } from './app.mjs';

test('typing figures', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();
  const why = (path) => p.locator(`#f-${path.replace('.', '-')}-why`);

  await t.test('a comma and a point are the same number', async () => {
    await type(p, 'b.pitchX', '62,5');
    await settled(p);
    assert.match((await table(p))[4], /^B\.NE 31,25 20 6 X \+1,25/);
    await type(p, 'b.pitchX', '62.5');
    assert.equal(await field(p, 'b.pitchX').inputValue(), '62,5');
    await type(p, 'b.pitchX', '60');
    await settled(p);
  });

  await t.test('a text of two readings is refused and shuts the export at once', async () => {
    await field(p, 'b.pitchX').fill('1.234');
    assert.match(await why('b.pitchX').textContent(), /có thể là 1234 hoặc 1,234/);
    assert.equal(await p.locator('#export-state').textContent(), 'Có ô nhập chưa đọc được');
    assert.equal(await field(p, 'b.pitchX').getAttribute('aria-invalid'), 'true');
    assert.match(await p.locator('.headline').textContent(), /Có ô chưa đọc được/);
    await p.keyboard.press('Tab');
    assert.equal(await field(p, 'b.pitchX').inputValue(), '1.234', 'what was typed stays to be mended');
    for (const bad of ['', 'abc', '1e3', '1,2,3']) {
      await field(p, 'b.pitchX').fill(bad);
      assert.equal(await why('b.pitchX').isVisible(), true, bad);
    }
    await type(p, 'b.pitchX', '60');
    await settled(p);
    assert.equal(await p.locator('#export-state').textContent(), 'Duyệt R1 trước khi xuất');
  });

  await t.test('a number the app cannot use is named beside its field', async () => {
    for (const [text, says] of [['0', /phải lớn hơn 0/], ['-6', /phải lớn hơn 0/], ['5000', /nhận từ 0,1 đến 500 mm/]]) {
      await type(p, 'b.diameter', text);
      await settled(p);
      assert.match(await why('b.diameter').textContent(), says);
      assert.match(await p.locator('#export-state').textContent(), /Bị chặn/);
      assert.match(await p.locator('#stage-note').textContent(), /Hình dưới là bản đọc được gần nhất/);
      assert.match(await status(p, 'Khối hợp lệ').textContent(), /Chưa xét được/);
    }
    await type(p, 'b.diameter', '6');
    await settled(p);
    assert.equal(await why('b.diameter').isVisible(), false);
    assert.equal(await p.locator('#stage-note').isVisible(), false);
  });

  await t.test('typing 6, 65, 65,5 is one step back', async () => {
    const before = await p.locator('#undo').getAttribute('title');
    await field(p, 'b.pitchY').click();
    await field(p, 'b.pitchY').press('ControlOrMeta+a');
    await p.keyboard.type('35,5', { delay: 40 });
    await p.keyboard.press('Tab');
    await settled(p);
    assert.match((await table(p))[4], /^B\.NE 30 17,75/);
    await p.keyboard.press('Control+z');
    await settled(p);
    assert.equal(await field(p, 'b.pitchY').inputValue(), '40');
    assert.equal(await p.locator('#undo').getAttribute('title'), before);
  });

  await t.test('arrow keys step a figure', async () => {
    await field(p, 'b.pitchX').click();
    await p.keyboard.press('ArrowUp');
    assert.equal(await field(p, 'b.pitchX').inputValue(), '61');
    await p.keyboard.press('Alt+ArrowDown');
    assert.equal(await field(p, 'b.pitchX').inputValue(), '60,9');
    await p.keyboard.press('Control+z');
    await settled(p);
    assert.equal(await field(p, 'b.pitchX').inputValue(), '60');
  });

  await t.test('own figures for the rules are no sample any more', async () => {
    assert.equal(await p.locator('#results').getByText('Đang dùng quy tắc mẫu').count(), 1);
    await type(p, 'rules.minHoleGap', '4,2');
    await settled(p);
    assert.equal(await p.locator('#results').getByText('Đang dùng quy tắc mẫu').count(), 0);
    assert.equal(await p.locator('#results').getByText('Quy tắc chưa ghi nguồn').count(), 1);
    assert.equal(await findings(p).count(), 4);
    assert.match(await findings(p).first().textContent(), /chỉ còn 4,18.mm.*thiếu 0,02/);
    await p.locator('#f-rules-source').fill('Xưởng Minh, tháng 12');
    await p.keyboard.press('Tab');
    await settled(p);
    assert.equal(await p.locator('#results').getByText('Quy tắc chưa ghi nguồn').count(), 0);
    // √125 − 7, to more figures than it is shown with, passes a rule just under it.
    await type(p, 'rules.minHoleGap', '4,1803');
    await settled(p);
    assert.equal(await findings(p).count(), 0);
    assert.match(await p.locator('#results').textContent(), /đạt nhưng sát ngưỡng/);
  });

  await t.test('a reload brings back the draft, its steps and its redo', async () => {
    await type(p, 'b.centerY', '-1,5');
    await settled(p);
    await p.locator('#undo').click();
    await settled(p);
    await loads(() => p.reload());
    await settled(p);
    assert.equal(await field(p, 'rules.minHoleGap').inputValue(), '4,1803');
    assert.equal(await p.locator('#f-rules-source').inputValue(), 'Xưởng Minh, tháng 12');
    await p.locator('#redo').click();
    await settled(p);
    assert.equal(await field(p, 'b.centerY').inputValue(), '−1,5'.replace('−', '-'));
    assert.match((await table(p))[4], /^B\.NE 30 18,5 6 Y −1,5/);
    // The place of B, the rule, its source, the rule: a step each.
    for (let i = 0; i < 4; i += 1) await p.locator('#undo').click();
    await settled(p);
    assert.equal(await field(p, 'rules.minHoleGap').inputValue(), '3');
    assert.equal(await p.locator('#export-state').textContent(), 'Duyệt R1 trước khi xuất');
  });

  await t.test('an edit written as the page goes is there when it comes back', async () => {
    await field(p, 'plate.thickness').fill('9,25');
    await loads(() => p.reload());
    await settled(p);
    assert.equal(await field(p, 'plate.thickness').inputValue(), '9,25');
    await p.locator('#undo').click();
    await settled(p);
    assert.equal(await field(p, 'plate.thickness').inputValue(), '8');
  });

  await t.test('an edge shortfall offers a plate, and a failed draft can be a milestone', async () => {
    await type(p, 'a.pitchX', '110');
    await settled(p);
    assert.match(await p.locator('#results').textContent(), /phôi nhỏ nhất đạt quy tắc mép là 124 × 80 mm/);
    await keep(p, 'A rộng, thiếu mép');
    assert.equal(await p.locator('#export-state').textContent(), 'Bị chặn, còn 4 chỗ chưa đạt');
    await p.locator('#open-milestones').click();
    const r2 = p.locator('[data-revision="R2"]');
    assert.match(await r2.textContent(), /4 chỗ chưa đạt/);
    assert.equal(await r2.getByRole('button', { name: 'Xuất bộ gửi xưởng' }).isDisabled(), true);
    await p.keyboard.press('Escape');
    await p.getByRole('button', { name: 'Đổi phôi thành 124 × 80 mm' }).click();
    await settled(p);
    assert.equal(await field(p, 'plate.width').inputValue(), '124');
    assert.equal(await findings(p).count(), 0);
  });
});
