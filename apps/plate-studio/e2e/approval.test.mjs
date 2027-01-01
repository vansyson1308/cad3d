// A person approves the figures of a plate on the page for it, in a real browser: beside the
// drawing, one press for what is shown, and nothing for what came since. And a folder nobody put
// anything in stays empty.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { Client } from '../../cad3d-mcp/scenario/client.mjs';
import { press } from '../../cad3d-mcp/scenario/person.mjs';
import { approve, behind, beside, crowded, download, eventually, field, isApproved, keep, loads, settled, shot, start, status, type, verify } from './app.mjs';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
/** The figures of a plate, one of them, `a.pitchY`, left out: the program puts its own 60 there. */
const GIVEN = {
  ...{ 'plate.width': 140, 'plate.height': 90, 'plate.thickness': 6 },
  ...{ 'a.pitchX': 100, 'a.diameter': 6, 'a.centerX': 0, 'a.centerY': 0 },
  ...{ 'b.pitchX': 64, 'b.pitchY': 36, 'b.diameter': 4, 'b.centerX': 5, 'b.centerY': 3 },
};
const files = (dir, kind) => (existsSync(join(dir, kind)) ? readdirSync(join(dir, kind)) : []);
const state = (p) => p.locator('#state').getAttribute('data-state');
const reads = (p, want) => eventually(async () => assert.equal(await state(p), want));

test('nothing is made in an empty folder by opening it', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const data = join(app.dir, 'data');
  const work = () => ['projects', 'docks', 'digits'].flatMap((kind) => files(data, kind));
  const waits = (p) => p.locator('#empty').waitFor();

  await t.test('each page says so and offers what can be begun with', async () => {
    for (const [path, first] of [['', '#begin-blank'], ['dock.html', '#begin-new'], ['digit.html', '#begin-new']]) {
      const p = await app.page({ path, sample: false, ready: waits });
      await p.locator(first).waitFor();
      assert.equal(await p.locator('#project-name').textContent(), 'Chưa có dự án');
      // What means nothing without a project cannot be reached.
      assert.equal(await p.locator('#export').evaluate((b) => b.closest('[inert]') !== null), true);
      await shot(p, `trong-${path.replace('.html', '') || 'tam'}`);
      await loads(() => p.reload());
      await waits(p);
      await p.context().close();
    }
    assert.deepEqual(work(), []);
  });

  await t.test('on a phone too', async () => {
    const p = await app.page({ width: 390, height: 844, sample: false, ready: waits, context: { hasTouch: true, isMobile: true, deviceScaleFactor: 2 } });
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    for (const id of ['#begin-blank', '#begin-sample']) assert.equal(await p.locator(id).isVisible(), true, id);
    await shot(p, 'trong-dien-thoai');
    await p.context().close();
    assert.deepEqual(work(), []);
  });

  await t.test('a page that waits opens what an agent makes', async () => {
    const p = await app.page({ sample: false, ready: waits });
    const a = await Client.start(data, 'claude-code');
    assert.deepEqual((await a.call('cad_list_projects')).projects, []);
    // Which folder it is can be held against what the agent says before anything is made.
    await p.locator('#workspace-code').waitFor();
    assert.equal(await p.locator('#workspace-code').textContent(), (await a.call('cad_capabilities')).workspace.id);
    const { project } = await a.call('cad_create_plate', { name: 'Tấm đầu tiên' });
    await p.waitForFunction((id) => location.hash === `#${id}`, project);
    await settled(p);
    assert.equal(await p.locator('#project-name').textContent(), 'Tấm đầu tiên');
    assert.equal(await p.locator('#empty').count(), 0);
    assert.deepEqual(work(), [`${project}.json`]);
    await p.context().close();
    await a.end();
  });
});

test('a plate drawn by an agent is approved by a person', async (t) => {
  const app = await start();
  const data = join(app.dir, 'data');
  const a = await Client.start(data, 'claude-code');
  t.after(async () => {
    await a.end();
    await app.stop();
  });
  const made = await a.call('cad_create_plate', { name: 'Chờ người duyệt', set: GIVEN });
  const id = made.project;
  const p = await app.page({ path: `#${id}` });
  // Two pictures for drawings: views of the plate itself, as PNG files of this very moment.
  const pictures = [join(app.dir, 'ban-ve-1.png'), join(app.dir, 'ban-ve-2.png')];
  for (const f of pictures) {
    await p.locator('.stage').screenshot({ path: f });
    await p.locator('#to-3d').click();
    await p.waitForTimeout(200);
  }
  await p.locator('#to-2d').click();
  const codes = pictures.map((f) => sha256(readFileSync(f)));
  assert.notEqual(codes[0], codes[1]);
  const exports = () => files(data, 'exports');

  await t.test('until then it can be looked at, and neither saved nor packed', async () => {
    assert.equal(await p.locator('#export-state').textContent(), 'Duyệt số trước khi xuất');
    await p.locator('#keep').click();
    await p.locator('#to-approval').waitFor();
    assert.equal(await p.locator('#ask-name').count(), 0);
    await shot(p, 'duyet-1-chua');
    await p.keyboard.press('Escape');
    const no = await a.refused('cad_save_revision', { project: id, version: made.version, name: 'Mốc', contentHash: made.contentHash });
    assert.equal(no.code, 'approval_required');
    assert.deepEqual(exports(), []);
  });

  await t.test('the page of approval says which figure nobody gave, and asks for it by its value', async () => {
    await p.locator('[data-act="approve"]').click();
    await p.waitForURL('**/approve.html#project=*');
    await reads(p, 'pending');
    const rows = await p.locator('[data-figure]').evaluateAll((all) => all.map((r) => [r.dataset.figure, Number(r.dataset.value), r.dataset.origin]));
    assert.deepEqual(rows.toSorted(), Object.entries({ ...GIVEN, 'a.pitchY': 60 }).map(([k, v]) => [k, v, k === 'a.pitchY' ? 'defaulted' : 'provided']).toSorted());
    assert.deepEqual(await p.locator('input[data-confirm]').evaluateAll((all) => all.map((c) => c.dataset.confirm)), ['a.pitchY']);
    assert.equal(await p.locator('#approve').isDisabled(), true);
    assert.match(await p.locator('#why').textContent(), /Chọn ảnh bản vẽ, hoặc đánh dấu/);
    await p.locator('#manual').check();
    assert.match(await p.locator('#why').textContent(), /Còn 1 số chưa ai nhập, cần xác nhận: Bước Y A/);
    assert.equal(await p.locator('#approve').isDisabled(), true);
    await p.locator('#manual').uncheck();
  });

  await t.test('approved beside its drawing, from there back to the bench', async () => {
    const [chooser] = await Promise.all([p.waitForEvent('filechooser'), p.locator('label[for="image"]').click()]);
    await chooser.setFiles(pictures[0]);
    await p.locator(`#drawing img[src$="${codes[0]}"]`).waitFor();
    assert.equal(await p.locator('#drawing img').evaluate(async (i) => (await i.decode(), i.naturalWidth > 0)), true);
    assert.equal(await p.locator('#by-hand').isVisible(), false);
    await p.locator('input[data-confirm="a.pitchY"]').check();
    await shot(p, 'duyet-2-san-sang');
    await p.locator('#approve').click();
    await reads(p, 'approved');
    assert.equal(await p.locator('.say-yes').isVisible(), false);
    await shot(p, 'duyet-3-da-duyet');
    const now = await a.call('cad_open', { project: id });
    assert.deepEqual([now.approval.state, now.approval.source.kind, now.approval.source.sha256, now.source.sha256], ['approved', 'drawing', codes[0], codes[0]]);
    assert.equal(now.fieldOrigins['a.pitchY'], 'defaulted', 'to confirm is not to give');
    await p.locator('#back').click();
    await settled(p);
    await isApproved(p).waitFor({ state: 'attached' });
    assert.equal(await p.locator('#export-state').textContent(), 'Lưu mốc trước khi xuất');
  });

  let one = null;
  await t.test('the yes outlives a crash, goes into R1, and R1 is packed with it', async () => {
    await app.restart();
    // The program that was killed has served the page too: the agent serves now, or the new one.
    const now = await a.call('cad_open', { project: id });
    assert.equal(now.approval.state, 'approved');
    one = await a.call('cad_save_revision', { project: id, version: now.version, name: 'Bản đầu', contentHash: now.contentHash });
    const packed = await a.call('cad_export_verified', { project: id, revision: 'R1', contentHash: one.contentHash });
    assert.deepEqual([packed.approval.source.sha256, packed.approval.contentHash], [codes[0], one.contentHash]);
    assert.match(await verify(packed.artifact.file), /R1/);
    one.zip = packed.artifact;
  });

  const q = await app.page({ path: `approve.html#project=${id}`, sample: false, ready: (q) => q.locator('#state:not([data-state="loading"])').waitFor() });
  await t.test('a figure that changes while the page is open takes the button away', async () => {
    const { version } = await a.call('cad_open', { project: id });
    const x = await a.call('cad_propose', { project: id, version, set: { 'plate.thickness': 8 }, unlock: ['thickness'], label: 'Dày 8' });
    await a.call('cad_apply', { project: id, proposal: x.proposal, version });
    await reads(q, 'moved');
    assert.equal(await q.locator('#approve').isDisabled(), true);
    await q.locator('#reread').click();
    await reads(q, 'stale');
    assert.match(await q.locator('[data-figure="plate.thickness"]').textContent(), /8 mm.*trước: 6/);
    assert.equal(await q.locator('.was').count(), 1);
    // The bench tells the same without being asked.
    await settled(p);
    await loads(() => p.goto(`${app.url}#${id}`));
    await settled(p);
    assert.match(await p.locator('.status', { hasText: 'Duyệt số liệu' }).textContent(), /Cần duyệt lại/);
    assert.equal(await p.locator('#export-state').textContent(), 'Duyệt số trước khi xuất');
    await shot(q, 'duyet-4-can-lai');
  });

  await t.test('pressed in the moment between a change and the word of it, it counts for nothing', async () => {
    // What was confirmed once at its value, against the same drawing, is not asked for again.
    assert.equal(await q.locator('input[data-confirm]').count(), 0);
    assert.equal(await q.locator('#approve').isDisabled(), false);
    // Behind another tab it hears of no change.
    await behind(q);
    const { version } = await a.call('cad_open', { project: id });
    const x = await a.call('cad_propose', { project: id, version, set: { 'plate.thickness': 9 }, unlock: ['thickness'], label: 'Dày 9' });
    await a.call('cad_apply', { project: id, proposal: x.proposal, version });
    assert.match(await q.locator('[data-figure="plate.thickness"]').textContent(), /8 mm/);
    const answer = q.waitForResponse((r) => r.request().method() === 'POST' && r.url().endsWith('/approval'));
    await q.locator('#approve').click();
    assert.equal((await answer).status(), 409);
    await reads(q, 'moved');
    await behind(q, false);
    const now = await a.call('cad_open', { project: id });
    assert.deepEqual([now.draft.spec.plate.thickness, now.approval.state], [9, 'stale']);
    await loads(() => q.reload());
    await reads(q, 'stale');
    assert.match(await q.locator('[data-figure="plate.thickness"]').textContent(), /9 mm/);
  });

  await t.test('another picture asks for another yes, and R1 keeps its own', async () => {
    assert.equal((await press(q)).before, 'stale');
    assert.equal((await a.call('cad_open', { project: id })).approval.state, 'approved');
    await q.locator('#image').setInputFiles({ name: 'khac.png', mimeType: 'image/png', buffer: readFileSync(pictures[1]) });
    await reads(q, 'stale');
    assert.match(await q.locator('#state').textContent(), /Bản vẽ hoặc nguồn đối chiếu đã đổi/);
    const now = await a.call('cad_open', { project: id });
    assert.deepEqual([now.approval.reason, now.source.sha256], ['sourceChanged', codes[1]]);
    const [r1] = now.revisions;
    assert.deepEqual([r1.id, r1.approval.state, r1.approval.source.sha256], ['R1', 'approved', codes[0]]);
    await q.locator('#which a', { hasText: 'R1' }).click();
    await reads(q, 'approved');
    await q.locator(`#drawing img[src$="${codes[0]}"]`).waitFor();
    assert.equal(await q.locator('label[for="image"]').isVisible(), false);
    await q.locator('#which a', { hasText: 'Bản nháp' }).click();
    await reads(q, 'stale');
  });

  await t.test('R2 on the page after its own yes, and R1 to the byte what it was', async () => {
    await type(p, 'plate.thickness', '8');
    await settled(p);
    await keep(p, 'Dày 8');
    await p.locator('#export').click();
    const zip = await download(p, p.locator('#pack'), join(app.dir, 'files'));
    assert.match(await verify(zip), /R2/);
    assert.equal(sha256(readFileSync(one.zip.file)), one.zip.sha256);
    const again = await a.call('cad_export_verified', { project: id, revision: 'R1', contentHash: one.contentHash });
    assert.deepEqual(again.artifact, one.zip);
    await p.locator('#open-milestones').click();
    await p.locator('[data-revision="R2"]').waitFor();
    assert.deepEqual(await p.locator('[data-revision]').evaluateAll((all) => all.map((r) => [r.dataset.revision, r.querySelector('[data-approval]').dataset.approval]).toSorted()), [['R1', 'approved'], ['R2', 'approved']]);
    await shot(p, 'duyet-5-moc');
    await p.keyboard.press('Escape');
  });

  await t.test('a page of another address can neither show it nor press it', async () => {
    await type(p, 'plate.thickness', '7');
    await settled(p);
    const { origin } = new URL(app.url);
    const evil = await beside(t, (req, res) => {
      res.writeHead(200, { 'Content-Type': 'text/html' });
      res.end(`<iframe src="${origin}/approve.html#project=${id}"></iframe>`);
    });
    const e = await q.context().newPage();
    await loads(() => e.goto(evil));
    await e.waitForTimeout(300);
    const inside = await Promise.all(e.frames().slice(1).map((f) => f.locator('#approve').count().catch(() => 0)));
    assert.deepEqual(inside, [0]);
    // The browser that holds the session of the page sends it from there: it is refused all the same.
    await e.evaluate(async ([to, project]) => {
      for (const [path, body] of [['approval/sheet', { revision: null }], ['approval', { ticket: 'x', confirmed: {}, manual: true }]]) {
        await fetch(`${to}/api/projects/${project}/${path}`, { method: 'POST', mode: 'no-cors', credentials: 'include', body: JSON.stringify(body) }).catch(() => {});
      }
    }, [origin, id]);
    assert.equal((await a.call('cad_open', { project: id })).approval.state, 'stale');
    await e.close();
  });

  await t.test('what is no picture is refused in words, and the page goes on', async () => {
    await loads(() => q.reload());
    await reads(q, 'stale');
    const bad = join(app.dir, 'khong-phai-anh.png');
    writeFileSync(bad, 'not a picture');
    await q.locator('#image').setInputFiles({ name: 'x.png', mimeType: 'image/png', buffer: readFileSync(bad) });
    await q.locator('#picture-why:not([hidden])').waitFor();
    assert.match(await q.locator('#picture-why').textContent(), /PNG|JPEG|ảnh/);
    assert.equal(await state(q), 'stale');
    // The head of a picture and nothing after it: the page does not take it either.
    const { source: was } = await a.call('cad_open', { project: id });
    const head = readFileSync(pictures[0]).subarray(0, 33);
    await q.locator('#image').setInputFiles({ name: 'dau.png', mimeType: 'image/png', buffer: head });
    await q.locator('#picture-why:not([hidden])').waitFor();
    assert.deepEqual((await a.call('cad_open', { project: id })).source, was);
    await press(q);
    await reads(q, 'approved');
  });

  await t.test('a drawing nobody can see is no drawing to approve against', async () => {
    const { source, version } = await a.call('cad_open', { project: id });
    const file = readdirSync(join(data, 'images')).find((f) => f.startsWith(source.sha256));
    renameSync(join(data, 'images', file), join(app.dir, 'cat-di.png'));
    const x = await a.call('cad_propose', { project: id, version, set: { 'plate.thickness': 11 }, unlock: ['thickness'], label: 'Dày 11' });
    await a.call('cad_apply', { project: id, proposal: x.proposal, version });
    const v = await q.context().newPage();
    await loads(() => v.goto(q.url()));
    await reads(v, 'stale');
    await v.locator('#drawing .nothing').waitFor();
    await eventually(async () => assert.match(await v.locator('#why').textContent(), /Chưa có ảnh bản vẽ xem được/));
    assert.equal(await v.locator('#approve').isDisabled(), true);
    await shot(v, 'duyet-7-mat-anh');
    // The same picture once more, by its code and not by its name, and it can be held against it.
    await v.locator('#image').setInputFiles({ name: 'tim-lai.png', mimeType: 'image/png', buffer: readFileSync(join(app.dir, 'cat-di.png')) });
    await v.locator(`#drawing img[src$="${source.sha256}"]`).waitFor();
    await press(v);
    assert.deepEqual((await a.call('cad_open', { project: id })).approval.state, 'approved');
    await v.close();
  });

  await t.test('two tabs, and a page of another port that puts a cookie in the way', async () => {
    const one = await a.call('cad_create_plate', { name: 'Hai thẻ', set: { ...GIVEN, 'a.pitchY': 60, 'b.diameter': 5.0000004 } });
    const at = `${app.url}approve.html#project=${one.project}`;
    const tabs = [];
    for (let k = 0; k < 2; k += 1) {
      const tab = await q.context().newPage();
      await loads(() => tab.goto(at));
      await reads(tab, 'pending');
      tabs.push(tab);
    }
    const { port } = new URL(app.url);
    const other = await beside(t, (req, res) => {
      res.writeHead(200, { 'Content-Type': 'text/html' });
      res.end(`<script>document.cookie = 'approve-${port}=x; path=/api/projects';</script>`);
    });
    const o = await q.context().newPage();
    await loads(() => o.goto(other));
    assert.match(await o.evaluate(() => fetch('/').then(() => document.cookie)), /^$/, 'it is set for a longer path');
    await o.close();
    // To its last digit: this is the number that is answered for.
    assert.match(await tabs[0].locator('[data-figure="b.diameter"]').textContent(), /5,0000004 mm/);
    // The older of the two, at the first press.
    const answer = tabs[0].waitForResponse((r) => r.request().method() === 'POST' && r.url().endsWith('/approval'));
    await tabs[0].locator('#manual').check();
    await tabs[0].locator('#approve').click();
    assert.equal((await answer).status(), 200);
    await reads(tabs[0], 'approved');
    await loads(() => tabs[1].reload());
    await reads(tabs[1], 'approved');
    for (const tab of tabs) await tab.close();
  });

  await t.test('on a phone the whole of it can be read and pressed', async () => {
    await type(p, 'plate.thickness', '7,5');
    await settled(p);
    const m = await app.page({ path: `approve.html#project=${id}`, width: 390, height: 844, sample: false, ready: (m) => reads(m, 'stale'), context: { hasTouch: true, isMobile: true, deviceScaleFactor: 2 } });
    assert.ok(await m.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'it is wider than the phone');
    assert.deepEqual(await crowded(m.locator('#figures')).catch(() => []), []);
    const { height } = await m.locator('#approve').evaluate((b) => b.getBoundingClientRect());
    assert.ok(height >= 44, `${height}`);
    await shot(m, 'duyet-6-dien-thoai');
    await press(m);
    await m.context().close();
    assert.equal((await a.call('cad_open', { project: id })).approval.state, 'approved');
  });

  await t.test('the saved revision of a file brought in is approved by itself', async () => {
    const { project } = JSON.parse(readFileSync(join(data, 'projects', `${id}.json`), 'utf8'));
    await p.locator('#open-projects').click();
    await p.locator('#import-file').setInputFiles({ name: 'project.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(project)) });
    await p.waitForFunction((was) => location.hash.length > 1 && location.hash !== was, `#${id}`);
    await settled(p);
    await p.locator('#open-milestones').click();
    const r1 = p.locator('[data-revision="R1"]');
    const stands = (r) => p.locator(`[data-revision="${r}"] [data-approval]`).getAttribute('data-approval');
    assert.equal(await stands('R1'), 'legacy');
    assert.equal(await r1.getByRole('button', { name: 'Xuất bộ gửi xưởng' }).count(), 0);
    await p.keyboard.press('Escape');
    const seen = await approve(p, 'R1');
    // Where its figures came from did not come along either, so each is confirmed.
    assert.deepEqual([seen.before, seen.confirmed.length], ['legacy', 13]);
    await p.locator('#open-milestones').click();
    await eventually(async () => assert.equal(await stands('R1'), 'approved'));
    assert.equal(await stands('R2'), 'legacy');
    const zip = await download(p, r1.getByRole('button', { name: 'Xuất bộ gửi xưởng' }), join(app.dir, 'files'));
    assert.match(await verify(zip), /R1/);
    assert.equal(await field(p, 'plate.thickness').inputValue(), '7,5');
  });
});

// The solid of a figure can be here before the word that the figure is stored, and that word is what
// tells whether anybody approved it.
test('the panel says approved only of the figures that were', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();
  // Figures of its own: of a saved revision the panel tells how that one stands.
  const given = '12';
  await type(p, 'plate.thickness', given);
  await settled(p);
  await approve(p);
  await isApproved(p).waitFor({ state: 'attached' });
  const panel = async () => (await status(p, 'Duyệt số liệu').textContent()).replace(/\s+/g, ' ');

  // What the program answers about these two comes here only once it may. They are held all the while: to
  // let go of a path would send on what still waits there.
  const may = {};
  const paths = { draft: '**/api/projects/*/draft', build: '**/api/build' };
  for (const [what, path] of Object.entries(paths)) {
    await p.route(path, async (route) => {
      const response = await route.fetch();
      await may[what];
      await route.fulfill({ response });
    });
  }
  const held = (step, what) => {
    let give;
    may[what] = new Promise((r) => (give = r));
    // What a step that fails has not told would keep the next one waiting.
    step.after(give);
    return give;
  };
  /** Types the thickness `to`, whose solid comes while the draft is being written. Gives back what ends the writing. */
  const typed = async (step, to) => {
    const [written, built] = [held(step, 'draft'), held(step, 'build')];
    const asked = Promise.all(Object.values(paths).map((path) => p.waitForRequest(path)));
    await type(p, 'plate.thickness', to);
    await asked;
    await p.locator('#results', { hasText: 'Kernel đang dựng' }).waitFor();
    built();
    await p.locator('#results', { hasText: 'Kernel dựng 1 khối' }).waitFor();
    return written;
  };

  await t.test('not of others that are being written, nor once they are', async (step) => {
    const written = await typed(step, '13');
    assert.match(await panel(), /Đang soát/);
    assert.equal(await isApproved(p).count(), 0);
    written();
    await settled(p);
    assert.match(await panel(), /Cần duyệt lại.*Số liệu đã đổi sau lần duyệt trước/);
    assert.equal(await isApproved(p).count(), 0);
    await status(p, 'Duyệt số liệu').getByRole('button', { name: 'Mở trang duyệt…' }).waitFor();
  });

  await t.test('the same figures again ask for a yes of their own', async (step) => {
    const written = await typed(step, given);
    assert.match(await panel(), /Đang soát/);
    written();
    await settled(p);
    assert.match(await panel(), /Cần duyệt lại/);
    await approve(p);
    await isApproved(p).waitFor({ state: 'attached' });
    assert.match(await panel(), /Đã duyệt.*Đúng các số này/);
  });

  await t.test('while more is typed it waits for all of it', async (step) => {
    const written = await typed(step, '14');
    await type(p, 'plate.thickness', '15');
    written();
    await settled(p);
    assert.match(await panel(), /Cần duyệt lại/);
    assert.equal(await field(p, 'plate.thickness').inputValue(), '15');
  });
});
