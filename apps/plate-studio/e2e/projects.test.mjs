// Projects: one of the user's own from its first figure to its package, copies, names, and files
// that cannot be opened.

import assert from 'node:assert/strict';
import { join } from 'node:path';
import test from 'node:test';
import { download, field, findings, keep, settled, start, status, table, text, type, verify } from './app.mjs';
import { unzip } from './zip.mjs';

test('projects of the user’s own', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();
  const files = join(app.dir, 'files');
  const name = () => p.locator('#project-name').textContent();
  const projects = () => p.locator('#open-projects').click();
  const inDialog = (label) => p.locator('#dialog').getByRole('button', { name: label });

  await t.test('another plate, all its figures typed, goes the whole way', async () => {
    await projects();
    await inDialog('Dự án mới').click();
    await p.waitForFunction(() => document.getElementById('project-name').textContent === 'Dự án mới');
    await settled(p);
    await projects();
    await inDialog('Đổi tên…').click();
    await p.locator('#ask-name').fill('Gá bơm số 7');
    await p.keyboard.press('Enter');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    assert.equal(await name(), 'Gá bơm số 7');
    const figures = {
      'plate.width': '210,5', 'plate.height': '134,25', 'plate.thickness': '12,7',
      'a.pitchX': '150', 'a.pitchY': '90', 'a.diameter': '11', 'a.centerX': '-8,25', 'a.centerY': '3,5',
      'b.pitchX': '47,3', 'b.pitchY': '71', 'b.diameter': '5,5', 'b.centerX': '12', 'b.centerY': '-6,5',
      'rules.minHoleGap': '4,5', 'rules.minEdgeGap': '6',
    };
    for (const [path, v] of Object.entries(figures)) await type(p, path, v);
    await p.locator('#f-rules-source').fill('Xưởng Hòa, 12/2025');
    await p.locator('#inputs [role="radiogroup"]').nth(1).getByRole('radio', { name: '270°' }).click();
    await settled(p);
    // By hand: B.NE lies at (23.65, 35.5) of its own, turned 270° to (35.5, −23.65), then moved.
    const rows = await table(p);
    assert.equal(rows[0], 'A.NE 66,75 48,5 11');
    assert.equal(rows[4], 'B.NE 47,5 −30,15 5,5');
    assert.equal(rows[5], 'B.NW 47,5 17,15 5,5');
    assert.equal(rows[6], 'B.SW −23,5 17,15 5,5');
    const volume = 12.7 * (210.5 * 134.25 - Math.PI * 4 * (5.5 ** 2 + 2.75 ** 2));
    const said = /thể tích ([\d,]+)/.exec(await status(p, 'Khối hợp lệ').textContent())[1];
    assert.ok(Math.abs(Number(said.replace(',', '.')) - volume) < 0.006, `${said} for ${volume}`);
    assert.equal(await findings(p).count(), 0);
    await keep(p, 'Lần đầu');
    await p.locator('#export').click();
    const zip = await download(p, p.locator('#pack'), files);
    assert.match(zip, /Ga-bom-so-7_R1\.zip$/);
    assert.match(await verify(zip), /Xưởng|nguyên vẹn/);
    const inside = await unzip(zip);
    assert.match(inside['holes.csv'].toString(), /"B\.NE","B",47\.5,-30\.15,5\.5,through,mm/);
    assert.ok(inside['Ga-bom-so-7_R1.step'].toString().startsWith('ISO-10303-21;'));
    const m = JSON.parse(inside['manifest.json']);
    assert.ok(Math.abs(m.step.volumeMm3 - volume) < 1e-5);
    assert.equal(m.review.ruleSource, 'Xưởng Hòa, 12/2025');
    assert.equal(m.review.sampleRules, false);
  });

  await t.test('the package tells which milestone it was, later on', async () => {
    await p.locator('#open-milestones').click();
    assert.match(await p.locator('[data-revision="R1"]').textContent(), /Đã xuất 1 lần, gần nhất .*Ga-bom-so-7_R1\.zip/);
    await p.keyboard.press('Escape');
  });

  await t.test('comparing with another milestone changes the moves and the drawing', async () => {
    await type(p, 'b.centerX', '10');
    await settled(p);
    await keep(p, 'Dời B');
    await type(p, 'b.centerX', '9');
    await settled(p);
    assert.match((await table(p))[4], /X −3$/);
    await p.locator('#results select').selectOption('R2');
    await settled(p);
    assert.match((await table(p))[4], /X −1$/);
    assert.match(await p.locator('#results').textContent(), /Bốn lỗ B dịch 1.mm/);
    assert.match(await p.locator('#ghost-label').textContent(), /R2 nét đứt/);
    // And back to an older one to go another way from it.
    await p.locator('#open-milestones').click();
    await p.locator('[data-revision="R1"]').getByRole('button', { name: 'Sửa tiếp từ đây' }).click();
    await settled(p);
    assert.equal(await field(p, 'b.centerX').inputValue(), '12');
    assert.equal(await p.locator('#draft-of').textContent(), 'Đang ở R1');
    await type(p, 'plate.thickness', '15');
    await settled(p);
    await keep(p, 'Dày hơn');
    await p.locator('#open-milestones').click();
    assert.match(await p.locator('[data-revision="R3"]').textContent(), /sửa từ R1/);
    await p.keyboard.press('Escape');
  });

  await t.test('a copy goes its own way', async () => {
    await projects();
    await inDialog('Nhân bản').click();
    await p.waitForFunction(() => document.getElementById('project-name').textContent === 'Gá bơm số 7 (2)');
    await settled(p);
    await type(p, 'plate.width', '250');
    await settled(p);
    await projects();
    await p.locator('.project-row', { hasText: /^Gá bơm số 7\d* mốc|^Gá bơm số 7(?! \()/ }).first().click();
    await p.waitForFunction(() => document.getElementById('project-name').textContent === 'Gá bơm số 7');
    await settled(p);
    assert.equal(await field(p, 'plate.width').inputValue(), '210,5');
  });

  await t.test('a file that cannot be opened is explained and the open project stays', async () => {
    await p.locator('#export').click();
    const good = await text(await download(p, p.locator('#project-file'), files));
    await p.keyboard.press('Escape');
    await projects();
    const give = async (body) => {
      await p.locator('#import-file').setInputFiles({ name: 'x.json', mimeType: 'application/json', buffer: Buffer.from(body) });
      await p.locator('#dialog .hint.bad:not([hidden])').waitFor();
      return p.locator('#dialog .hint.bad').textContent();
    };
    assert.match(await give(good.slice(0, 900)), /Tệp không đọc được/);
    assert.match(await give(good.replace('"schemaVersion": 1', '"schemaVersion": 7')), /phiên bản 7.*bản Plate Studio mới hơn/);
    assert.match(await give(good.replace('"pitchX": 150.0', '"pitchX": 151.0')), /không khớp mã nội dung/);
    assert.equal(await name(), 'Gá bơm số 7');
    await p.locator('#import-file').setInputFiles({ name: 'x.json', mimeType: 'application/json', buffer: Buffer.from(good) });
    await p.waitForFunction(() => document.getElementById('project-name').textContent === 'Gá bơm số 7 (3)');
    await settled(p);
  });

  await t.test('a name another project has is refused', async () => {
    await projects();
    await inDialog('Đổi tên…').click();
    await p.locator('#ask-name').fill('Gá bơm số 7');
    await p.keyboard.press('Enter');
    await p.locator('#dialog .hint.bad:not([hidden])').waitFor();
    assert.match(await p.locator('#dialog .hint.bad').textContent(), /Đã có dự án tên/);
  });
});
