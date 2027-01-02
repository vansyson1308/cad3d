// The page of declared models: a model made by an agent or from its text, its figures changed by
// hand and seen before and after, what cannot be made named and not drawn, and a person's yes to
// one content, which nothing but their own press gives.

import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { Client } from '../../cad3d-mcp/scenario/client.mjs';
import { decode } from '../../cad3d-mcp/scenario/led.mjs';
import { bare } from '../../cad3d-mcp/scenario/stage.mjs';
import { SCREENS as EVERY, download, eventually, field, findings, loads, seen, shot, start, text, type, unreachable } from './app.mjs';
import { unzip } from './zip.mjs';

const fixture = async (name) => JSON.parse(await readFile(fileURLToPath(new URL(`../../parametric/tests/fixtures/${name}.json`, import.meta.url)), 'utf8'));
const SCREENS = [[1366, 768], [1920, 1080], [390, 844]];

const json = async (app, path) => (await fetch(`${app.url}api/${path}`)).json();
const id = (p) => p.evaluate(() => new URLSearchParams(location.hash.slice(1)).get('project'));
const says = async (l) => (await l.innerText()).replaceAll('\u00a0', ' ');
const lead = (p) => says(p.locator('.headline .lead'));
const notice = (p) => p.locator('#notice');
const row = (p, key) => p.locator(`#inputs [data-choose="${key}"]`);
/** What stands round that row: `css`, with all it says of the thing. */
const round = (p, css, key) => p.locator(`#inputs ${css}`, { has: p.locator(`[data-choose="${key}"]`) });
const open = (app, project = null, o = {}) => app.page({ path: `model.html${project ? `#project=${project}` : ''}`, ready: seen, sample: false, width: 1366, height: 768, ...o });
/** What the words on the page must never have: a value that is not one. */
const clean = async (p) => assert.doesNotMatch(await p.locator('body').innerText(), /undefined|null|NaN|\[object|Infinity/);

/** How much of the stage is of each colour, with nothing written over it. */
async function colours(p) {
  await p.mouse.move(1, 1);
  await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const { rgb } = decode(await bare(p));
  const n = { blue: 0, orange: 0, green: 0, red: 0 };
  for (let i = 0; i < rgb.length; i += 3) {
    const [r, g, b] = [rgb[i], rgb[i + 1], rgb[i + 2]];
    if (r > 110 && r > g + 90 && Math.abs(g - b) < 60) n.red += 1;
    else if (r > g + 25 && g > b + 25) n.orange += 1;
    else if (g > r + 20 && g > b + 15) n.green += 1;
    else if (b > r + 25 && b > g + 15) n.blue += 1;
  }
  return n;
}

/** The stand of the fixtures with `change` made to it. */
async function stand(change = () => {}) {
  const model = await fixture('stand-r1');
  change(model);
  return model;
}
/** A flange whose outline crosses the axis it is turned about: no solid comes of that. */
const crossed = (m) => (m.parts.flange.profiles.section.loops.ring = { polygon: [[-5, 0], [38, 0], [38, 6], [-5, 6]] });
/** Sleeves a millimetre away from the holes they stand in. */
const shifted = (m) => (m.occurrences.sleeve.place[0].translate[0] = { add: [{ param: 'x' }, { param: 'ring' }, { mm: 1 }] });

const agent = async (app, t, name = 'e2e-model') => {
  const a = await Client.start(join(app.dir, 'data'), name);
  t.after(() => a.end());
  return a;
};
const make = async (a, name, model) => (await a.call('cad_create_model', { name, model })).project;
/** An agent's change of what is stored, proposed and applied. */
async function change(a, project, set) {
  const { version } = await a.call('cad_open', { project });
  const { proposal } = await a.call('cad_propose', { project, version, set });
  return a.call('cad_apply', { project, version, proposal });
}

test('an empty folder says how to begin, and shows no product', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await open(app, null, { ready: (q) => q.locator('#begin-paste').waitFor() });
  const said = await p.locator('body').innerText();
  assert.match(said, /Chưa có thiết kế nào/);
  assert.match(said, /nhờ trợ lý AI đang nối với Plate Studio qua MCP/);
  assert.deepEqual((await json(app, 'models')).models, []);
  await clean(p);
  await shot(p, 'model-0-trong');

  await t.test('what is no model is refused in words, and nothing is made', async () => {
    await p.locator('#begin-paste').click();
    await p.locator('#new-model').fill('{ "schema": ');
    await p.locator('#new-make').click();
    await p.locator('#dialog [role="alert"]', { hasText: 'Chưa phải JSON' }).waitFor();
    await p.locator('#new-model').fill('{ "schema": "hsa.parametric-model/v1" }');
    await p.locator('#new-make').click();
    await p.locator('#new-why:not(:has-text("Chưa phải JSON"))').waitFor();
    assert.deepEqual((await json(app, 'models')).models, []);
  });

  await t.test('the least shape there is begins a project', async () => {
    await p.locator('#new-least').click();
    await p.locator('#new-name').fill('Khối thử');
    await p.locator('#new-make').click();
    await seen(p);
    assert.equal(await p.locator('#project-name').textContent(), 'Khối thử');
    assert.equal(await lead(p), 'Dựng được, không khối nào giao nhau');
    assert.match(await says(p.locator('#assembly')), /10 × 10 × 10 mm/);
  });

  await t.test('what an agent makes shows by itself where nothing is open', async (u) => {
    const other = await start();
    u.after(() => other.stop());
    const q = await open(other, null, { ready: (x) => x.locator('#begin-paste').waitFor() });
    const a = await agent(other, u);
    const project = await make(a, 'Giá đỡ', await stand());
    await seen(q);
    assert.equal(await id(q), project);
    assert.equal(await q.locator('#project-name').textContent(), 'Giá đỡ');
  });
});

test('a declared model on its page', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const a = await agent(app, t);
  const project = await make(a, 'Giá đỡ cảm biến', await stand());
  const p = await open(app, project);
  const stored = () => json(app, `models/${project}`);

  await t.test('it is reached from every page, and says what it is and is not', async () => {
    for (const path of ['', 'dock.html', 'digit.html']) {
      const html = await (await fetch(app.url + path)).text();
      assert.match(html, /<a href="model\.html">Thiết kế tự do<\/a>/, path);
    }
    assert.equal(await lead(p), 'Dựng được, không khối nào giao nhau');
    assert.equal(await says(p.locator('#still')), 'Cụm tĩnh: chỉ có vị trí đặt, chưa kiểm chuyển động.');
    await p.locator('#results summary', { hasText: 'Những gì chưa kiểm' }).click();
    assert.match(await says(p.locator('#results')), /Dung sai, kiểu lắp/);
    await clean(p);
  });

  await t.test('the tree has the parameters, the parts in the order they build, and where they stand', async () => {
    assert.equal(await field(p, 'parameters.D.value').inputValue(), '20');
    // A figure worked out from others is told as it is worked out, and is no field to type in.
    assert.match(await says(round(p, '.param', 'parameters.pitch')), /Bước góc\s+pitch\s+72°[^=]*= 360° \/ N/);
    assert.equal(await field(p, 'parameters.pitch.value').count(), 0);
    const steps = await p.locator('#inputs [data-choose^="parts.bracket.features."]').evaluateAll((all) => all.map((e) => e.dataset.choose.split('.').at(-1)));
    const { parts: { bracket: { features } } } = (await stored()).draft.model;
    assert.deepEqual(steps.toSorted(), Object.keys(features).toSorted());
    for (const [k, f] of steps.entries()) {
      const { of, base, tools = [] } = features[f];
      for (const n of [of, base, ...tools].filter(Boolean)) assert.ok(steps.indexOf(n) < k, `${f} stands before ${n}, which it is made from`);
    }
    assert.equal(steps.at(-1), 'holed');
    assert.equal(await round(p, '.piece', 'parts.bracket.features.holed').locator('.body-of').textContent(), 'thân');
    await p.locator('[data-fold="occurrences.sleeve"]').click();
    assert.equal(await p.locator('#inputs [data-choose^="placed sleeve."]').count(), 5);
  });

  await t.test('what is chosen shows its figures and is picked out on the stage', async () => {
    const all = await colours(p);
    assert.ok(all.blue > 5000 && all.orange > 5000 && all.green > 200, JSON.stringify(all));
    assert.equal(all.red, 0);
    await row(p, 'parts.flange').click();
    assert.equal(await p.locator('#picked strong').textContent(), 'flange');
    const more = await says(p.locator('.node.part.on .facts').first());
    assert.match(more, /Kích thước\s+76 × 76 × 6 mm/);
    assert.match(more, /Lỗ xuyên\s+6/);
    assert.match(more, /Lỗ Ø20, dọc Z/);
    await eventually(async () => assert.equal((await colours(p)).orange, 0, 'the chosen part is painted anew'));
    await shot(p, 'model-1-chon');
  });

  await t.test('a part or a copy is hidden, shown alone, seen through and brought back', async () => {
    await p.locator('#hide').click();
    const none = await colours(p);
    assert.equal(none.orange, 0);
    await p.locator('#show-all').click();
    await p.locator('#alone').click();
    await row(p, 'parts.bracket').click();
    await eventually(async () => assert.equal((await colours(p)).green, 0, 'the sleeves are away'));
    await p.locator('#show-all').click();
    // By the eye on the row of one copy.
    await p.locator('[data-eye="placed sleeve.2"]').click();
    assert.equal(await p.locator('[data-eye="placed sleeve.2"]').getAttribute('aria-pressed'), 'true');
    assert.equal(await p.locator('#show-all').textContent(), 'Hiện tất cả (1 đang ẩn)');
    await p.locator('#show-all').click();
    await p.locator('#thin').click();
    assert.equal(await p.locator('#thin').getAttribute('aria-pressed'), 'true');
    await p.locator('#show-all').click();
    assert.equal((await stored()).version, 1, 'looking changes nothing');
  });

  await t.test('two copies are measured, and near ones are told', async () => {
    assert.match(await says(p.locator('#pairs')), /bracket – flange\s+chạm nhau/);
    assert.match(await says(p.locator('#pairs')), /hở 0,2 mm/);
    await p.locator('#measure-a').selectOption('sleeve.1');
    await p.locator('#measure-b').selectOption('sleeve.2');
    await p.locator('#measure').click();
    // Two of five on a circle of 29 mm, less their two radii of 4 mm.
    const gap = 2 * 29 * Math.sin(Math.PI / 5) - 8;
    const told = await says(p.locator('#measured li'));
    assert.equal(Number(/hở ([\d,]+) mm/.exec(told)[1].replace(',', '.')), Math.round(gap * 1000) / 1000);
    // In the picture it is not in the colour of what shares room.
    for (const colorScheme of ['dark', 'light']) {
      await p.emulateMedia({ colorScheme });
      const [line, tag, fault, room] = await p.evaluate(() => {
        const has = (node, what) => getComputedStyle(node)[what];
        const line = document.querySelector('.measured line');
        const [gap, other] = [document.querySelector('.measured + .tag'), h('tag value')];
        const fault = h('');
        fault.style.color = 'var(--bad)';
        const all = [has(line, 'stroke'), has(gap, 'backgroundColor'), has(fault, 'color'), has(other, 'backgroundColor')];
        fault.remove();
        other.remove();
        return all;
        function h(name) {
          const node = document.createElement('span');
          node.className = name;
          return document.querySelector('.solid-labels').prepend(node) ?? node;
        }
      });
      assert.notEqual(line, fault, colorScheme);
      assert.notEqual(tag, room, colorScheme);
    }
  });

  await t.test('a section is the kernel\'s own picture of this content', async () => {
    await p.locator('#cut-axis').selectOption('y');
    const picture = p.locator('#section img');
    await picture.waitFor();
    assert.match(await picture.getAttribute('src'), /^data:image\/png;base64,/);
    assert.match(await says(p.locator('#section figcaption')), new RegExp(`Mặt cắt Y = 0 mm.*${(await stored()).contentHash.slice(0, 12)}`, 's'));
    const at = await picture.getAttribute('src');
    await p.locator('#cut-mm').fill('3');
    await p.keyboard.press('Enter');
    await eventually(async () => {
      assert.match(await says(p.locator('#section figcaption')), /Y = 3 mm/);
      assert.notEqual(await picture.getAttribute('src'), at);
    });
    await shot(p, 'model-2-mat-cat');
    // Moved away and back before an answer came, it shows where it stands.
    await p.locator('#cut-at').focus();
    await p.keyboard.press('ArrowRight');
    await p.keyboard.press('ArrowLeft');
    await p.waitForTimeout(600);
    assert.match(await says(p.locator('#section figcaption')), /Y = 3 mm/);
    assert.equal(await p.locator('#section').getAttribute('aria-busy'), null);
    await p.locator('#cut-off').click();
    await p.locator('#section').waitFor({ state: 'hidden' });
    assert.equal((await stored()).version, 1);
  });

  await t.test('a part whose holes moved is named, though every figure of it reads as before', async () => {
    await type(p, 'parameters.x.value', '3,5');
    await p.locator('#side-1[aria-pressed="true"]').waitFor();
    await seen(p);
    const parts = p.locator('#difference tr[data-part]');
    assert.deepEqual(await parts.evaluateAll((all) => all.map((e) => e.dataset.part)), ['bracket']);
    assert.deepEqual(await p.locator('#difference tr[data-part="bracket"] + tr td').allTextContents(), ['như cũ', 'đã đổi']);
    // How far its bore went, and each copy that went with it: all of them from x = −6 mm.
    const told = await says(p.locator('#difference'));
    assert.match(told, /Lỗ Ø20 dời 9,5 mm\s+trục qua \(−6; [^)]*\)\s+trục qua \(3,5; [^)]*\)/);
    assert.match(told, /Vị trí đặt: 6 chỗ đổi/);
    const went = await p.locator('#difference tr[data-placed]').evaluateAll((all) => all.map((r) => [r.dataset.placed, r.dataset.change, r.querySelector('td.changed small').textContent.replace('\u00a0', ' ')]));
    assert.deepEqual(went.map((r) => r[0]).toSorted(), ['flange', ...[1, 2, 3, 4, 5].map((k) => `sleeve.${k}`)]);
    assert.ok(went.every(([, change, far]) => change === 'moved' && far === 'dời 9,5 mm'), JSON.stringify(went));
    await clean(p);
    await p.locator('#difference .moved').scrollIntoViewIfNeeded();
    await shot(p, 'model-2-doi-cho');
    await p.locator('#drop').click();
    await seen(p);
    assert.equal(await p.locator('#difference').count(), 0);
  });

  await t.test('a figure typed is seen before and after, and stored only when applied', async () => {
    await type(p, 'parameters.N.value', '7');
    await p.locator('#side-1[aria-pressed="true"]').waitFor();
    await seen(p);
    const cells = async (css) => (await p.locator(`#difference ${css} td`).allTextContents()).map((x) => x.replaceAll('\u00a0', ' '));
    assert.deepEqual(await cells('tr[data-value="N"]'), ['5', '7']);
    assert.deepEqual(await cells('tr[data-value="pitch"]'), ['72°', '51,429°']);
    assert.deepEqual(await cells('tr[data-change="Số khối trong cụm"]'), ['7', '9']);
    assert.match(await says(p.locator('#difference')), /Lỗ xuyên\s+6\s+8/);
    const after = await colours(p);
    await shot(p, 'model-3-sau');
    await p.locator('#side-0').click();
    const was = await colours(p);
    await shot(p, 'model-3-truoc');
    assert.ok(after.green > was.green * 1.2, `seven sleeves show more than five: ${after.green}, ${was.green}`);
    assert.equal((await stored()).version, 1, 'nothing is stored yet');
    await p.locator('#apply').click();
    await eventually(async () => assert.equal((await stored()).version, 2));
    await p.locator('#pending').waitFor({ state: 'hidden' });
    const now = await stored();
    assert.equal(now.draft.model.parameters.N.value, 7);
    assert.equal(now.log.at(-1).what, 'Số lỗ và ống lót (N): 5 → 7');
    await seen(p);
    assert.match(await says(p.locator('#assembly')), /9 khối từ 3 chi tiết/);
  });

  const origin = (key) => p.locator('#inputs .param', { has: p.locator(`[data-choose="parameters.${key}"]`) }).locator('.origin');
  await t.test('what was typed here is told as typed, and of the rest that nobody knows', async () => {
    assert.equal(await says(origin('N')), 'Nguồn: người dùng gõ trên trang');
    for (const key of ['D', 'pitch']) assert.equal(await says(origin(key)), 'Nguồn: chưa rõ ai đưa ra');
    const { source } = (await stored()).valueOrigins['parameters.N'];
    assert.deepEqual([source.by, source.evidence.kind, source.evidence.version], ['user', 'page', 2]);
    await row(p, 'parameters.N').click();
    assert.match(await says(p.locator('.param.on .facts')), /Cách khai\s+số khai thẳng\s+Nguồn\s+người dùng gõ trên trang \(.*, phiên bản 2\)/);
    await row(p, 'parameters.pitch').click();
    assert.match(await says(p.locator('.param.on .facts')), /Cách khai\s+công thức, tính từ N\s+Nguồn\s+chưa rõ ai đưa ra/);
    await row(p, 'parameters.pitch').click();
    // Not of a value that is only being typed.
    await type(p, 'parameters.D.value', '21');
    await seen(p);
    assert.equal(await says(origin('D')), 'Nguồn: ghi khi áp dụng');
    await shot(p, 'model-3-nguon');
    await p.locator('#drop').click();
    await seen(p);
    assert.equal(await says(origin('D')), 'Nguồn: chưa rõ ai đưa ra');
  });

  await t.test('it is undone and done again', async () => {
    await p.locator('#undo').click();
    await eventually(async () => assert.equal(await field(p, 'parameters.N.value').inputValue(), '5'));
    assert.equal(await says(origin('N')), 'Nguồn: chưa rõ ai đưa ra');
    await seen(p);
    await p.locator('#redo').click();
    await eventually(async () => assert.equal(await field(p, 'parameters.N.value').inputValue(), '7'));
    assert.equal(await says(origin('N')), 'Nguồn: người dùng gõ trên trang');
    await seen(p);
  });

  await t.test('a formula is changed as JSON, or becomes a number only by an act of its own', async () => {
    await row(p, 'parameters.pitch').click();
    await p.locator('[data-json="parameters.pitch.value"]').click();
    assert.equal(await says(p.locator('#json-reads')), 'Đọc là: 360° / N');
    await p.locator('#json-text').fill('{ "div": [{ "deg": 360 ');
    await p.locator('#dialog [role="alert"]', { hasText: 'Chưa phải JSON' }).waitFor();
    await p.keyboard.press('Escape');
    await p.locator('[data-json="parameters.pitch.value"]').click();
    await p.locator('#json-number').click();
    await seen(p);
    await p.locator('#side-1').waitFor();
    assert.equal(await field(p, 'parameters.pitch.value').count(), 1);
    await p.locator('#drop').click();
    await seen(p);
    assert.equal(await field(p, 'parameters.pitch.value').count(), 0);
  });

  await t.test('what does not hold together is told at its place, and cannot be applied', async () => {
    const { version } = await stored();
    // What is no count is refused where it is typed.
    await type(p, 'parameters.N.value', '5,5');
    assert.match(await says(round(p, '.param', 'parameters.N')), /Số lượng là một số nguyên/);
    assert.ok(await p.locator('#apply').isDisabled());
    await p.locator('#drop').click();
    await seen(p);
    // What only the whole model shows to be wrong is refused by the program, with the place. The row
    // is still the one chosen.
    await p.locator('[data-json="parameters.pitch.value"]').click();
    await p.locator('#json-text').fill('{ "param": "none" }');
    await p.locator('#json-put').click();
    await seen(p);
    assert.match(await lead(p), /^Mô hình chưa đúng/);
    assert.match(await says(p.locator('#results')), /Bước góc \(pitch\): nhắc tới thứ không có/);
    assert.match(await says(round(p, '.param', 'parameters.pitch')), /none/);
    assert.ok(await p.locator('#apply').isDisabled());
    await clean(p);
    await shot(p, 'model-4-chua-dung');
    await p.locator('#drop').click();
    await seen(p);
    assert.equal((await stored()).version, version);
  });

  await t.test('what this page locks an agent cannot change', async () => {
    await p.locator('[data-lock="parameters.D"]').click();
    await p.locator('[data-lock="parameters.D"][aria-pressed="true"]').waitFor();
    const { version, locks } = await stored();
    assert.deepEqual(locks, ['parameters.D']);
    const no = await a.refused('cad_propose', { project, version, set: { 'parameters.D.value': 22 } });
    assert.equal(no.code, 'locked');
    await p.locator('[data-lock="parts.flange"]').click();
    await p.locator('[data-lock="parts.flange"][aria-pressed="true"]').waitFor();
    assert.deepEqual((await stored()).locks.toSorted(), ['parameters.D', 'parts.flange']);
    for (const path of ['parameters.D', 'parts.flange']) {
      await p.locator(`[data-lock="${path}"]`).click();
      await p.locator(`[data-lock="${path}"][aria-pressed="false"]`).waitFor();
    }
    assert.deepEqual((await stored()).locks, []);
  });

  await t.test('it is renamed, and taken away and brought back as a file', async () => {
    await p.locator('#open-projects').click();
    await p.locator('#rename').fill('Giá đỡ mới');
    await p.getByRole('button', { name: 'Đổi tên', exact: true }).click();
    await eventually(async () => assert.equal(await p.locator('#project-name').textContent(), 'Giá đỡ mới'));
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    await p.locator('#open-projects').click();
    const file = await download(p, p.locator('#project-file'), join(app.dir, 'out'));
    const kept = JSON.parse(await text(file));
    assert.equal(kept.name, 'Giá đỡ mới');
    await p.locator('#import-file').setInputFiles(file);
    await eventually(async () => assert.equal(await p.locator('#project-name').textContent(), 'Giá đỡ mới (2)'));
    await seen(p);
    assert.notEqual(await id(p), project);
    // A model alone, as an agent or a person has written it down, begins a project of its own.
    await p.locator('#open-projects').click();
    await p.locator('#dialog[open]').waitFor();
    await p.locator('#import-file').setInputFiles({ name: 'lever.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(await fixture('lever'))) });
    await eventually(async () => assert.match(await says(p.locator('#inputs')), /Tay đòn/));
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    await seen(p);
    assert.equal(await lead(p), 'Dựng được, không khối nào giao nhau');
    await clean(p);
    await shot(p, 'model-4-tay-don');
  });
});

test('what cannot be made is named and not drawn, and what shares room is shown', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const a = await agent(app, t);

  await t.test('a feature that fails is marked at its row, and nothing stands in for its part', async () => {
    const p = await open(app, await make(a, 'Bích hỏng', await stand(crossed)));
    assert.match(await lead(p), /^Có chi tiết không dựng được/);
    const failed = round(p, '.piece', 'parts.flange.features.ring');
    await findings(p).first().locator('button').first().click();
    assert.match(await says(failed), /chưa được/);
    assert.match(await says(failed), /Kernel không dựng được feature này/);
    assert.match(await says(p.locator('#results .finding-more')), /parts\.flange\.features\.ring feature_failed/);
    assert.match(await says(p.locator('#missing')), /Bích\s+flange\s+thiếu 1 khối/);
    assert.match(await says(p.locator('#stage-note')), /Không có trên hình vì không dựng được: Bích\./);
    const drawn = await colours(p);
    assert.equal(drawn.orange, 0, 'something orange is drawn where the flange could not be made');
    assert.ok(drawn.blue > 5000 && drawn.green > 200);
    assert.ok(await p.locator('#export').isDisabled());
    await clean(p);
    await shot(p, 'model-5-hong');
    await p.locator('#open-approval').click();
    await p.locator('#approval-state[data-state="barred"]').waitFor();
    assert.equal(await p.locator('#approve').count(), 0, 'what is barred has no button');
    assert.match(await says(p.locator('#approval-faults')), /kernel không dựng được/i);
    assert.match(await says(p.locator('#approval')), /7 chỗ đặt, 1 chỗ chưa có khối/);
    await shot(p, 'model-5-khong-duyet');
    await p.close();
  });

  await t.test('room that two take is red, with their names and how much', async () => {
    const p = await open(app, await make(a, 'Ống lệch', await stand(shifted)));
    assert.equal(await lead(p), 'Có khối chiếm chỗ của nhau: 10 lỗi');
    assert.ok((await colours(p)).red > 300);
    assert.match(await says(p.locator('.solid-labels')), /sleeve\.1/);
    await findings(p).filter({ hasText: 'flange và sleeve.2' }).locator('button').first().click();
    assert.match(await says(p.locator('.solid-labels')), /flange – sleeve\.2/);
    assert.match(await says(p.locator('#results .finding-more')), /chiếm chung [\d.,]+ mm³/);
    await clean(p);
    await shot(p, 'model-6-giao');
    await p.locator('#open-approval').click();
    await p.locator('#approval-state[data-state="barred"]').waitFor();
    assert.equal(await p.locator('#approve').count(), 0);
    await p.close();
  });
});

test('what the holes are for is said, shown on the solid, and bars the yes while it is not so', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const a = await agent(app, t);
  const model = await stand((m) => {
    m.requirements = { schema: 'hsa.requirements/v1', holes: {
      bolts: { title: 'Lỗ bắt vào nền', part: 'bracket', feature: 'bolt_ring', kind: 'through_hole', count: 5, diameter: 8.4, edge: 4 },
      bore: { part: 'bracket', feature: 'bore_tool', kind: 'through_hole', diameter: 20 },
    } };
  });
  const project = await make(a, 'Có yêu cầu', model);
  const p = await open(app, project);
  const asked = (id) => p.locator(`#demands [data-asked="${id}"]`);
  await asked('bolts').waitFor();
  assert.deepEqual([await asked('bolts').getAttribute('data-state'), await asked('bore').getAttribute('data-state')], ['met', 'met']);
  assert.match(await says(asked('bolts')), /Lỗ bắt vào nền\s*bracket: 5 lỗ xuyên, Ø8,4, cách mép và lỗ khác ít nhất 4 mm\s*đúng/);
  // One hole fewer than is asked for: every solid still can be made.
  await change(a, project, { 'parameters.N.value': 4 });
  await p.locator('#demands [data-asked="bolts"][data-state="failed"]').waitFor();
  assert.equal(await lead(p), 'Dựng được nhưng chưa đúng yêu cầu đã khai: 1 lỗi');
  assert.match(await says(findings(p).first()), /Yêu cầu Lỗ bắt vào nền \(bolts\): sai số lỗ/);
  await clean(p);
  await shot(p, 'model-20-yeu-cau');
  await p.locator('#open-approval').click();
  await p.locator('#approval-state[data-state="barred"]').waitFor();
  assert.equal(await p.locator('#approve').count(), 0);
  assert.equal(await p.locator('#approval [data-asked="bolts"]').getAttribute('data-state'), 'failed');
  await clean(p);
  await p.keyboard.press('Escape');
  await change(a, project, { 'parameters.N.value': 5 });
  await p.locator('#demands [data-asked="bolts"][data-state="met"]').waitFor();
  assert.equal(await lead(p), 'Dựng được, không khối nào giao nhau');
});

test('one content is approved by a person, kept and handed over', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const a = await agent(app, t);
  const project = await make(a, 'Giá đỡ', await stand());
  const p = await open(app, project);
  const stored = () => json(app, `models/${project}`);
  const state = (want, q = p) => q.locator(`#approval-state[data-state="${want}"]`).waitFor();

  await t.test('without a yes nothing is kept: the sheet opens instead', async () => {
    assert.match(await says(p.locator('#open-approval')), /Chưa duyệt/);
    await p.locator('#keep').click();
    await state('pending');
    assert.deepEqual((await stored()).revisions, []);
    await p.keyboard.press('Escape');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
  });

  await t.test('an address opens the sheet and approves nothing', async () => {
    const q = await open(app, `${project}&approve=draft`);
    await state('pending', q);
    const { contentHash, approval } = await stored();
    assert.equal(await q.locator('#approval-hash').textContent(), contentHash);
    const sheet = await says(q.locator('#approval'));
    for (const has of ['Giá đỡ', '148 × 100 × 14 mm', '7 khối từ 3 chi tiết', 'Chưa có mốc nào trước', 'Độ bền']) assert.ok(sheet.includes(has), has);
    await q.locator('#approval img').waitFor();
    // The key that presses a button is not on this one unless a person puts it there.
    assert.notEqual(await q.evaluate(() => document.activeElement?.id), 'approve');
    await q.waitForTimeout(400);
    assert.equal(approval.state, 'pending');
    assert.equal((await stored()).approval.state, 'pending');
    assert.equal(await q.evaluate(() => new URLSearchParams(location.hash.slice(1)).get('approve')), 'draft');
    await clean(q);
    await shot(q, 'model-7-duyet');
    await q.close();
  });

  await t.test('changed by an agent under the open sheet, it has to be looked at again', async () => {
    await p.locator('#open-approval').click();
    await state('pending');
    await p.locator('#approve').waitFor();
    await change(a, project, { 'parameters.N.value': 7 });
    await state('moved');
    assert.match(await says(p.locator('#approval-state')), /Dự án vừa được sửa\. Bảng này đang hiện nội dung cũ/);
    assert.ok(await p.locator('#approve').isDisabled());
    await shot(p, 'model-8-sua-khi-duyet');
    await p.locator('#reread').click();
    await state('pending');
    const { contentHash } = await stored();
    await eventually(async () => assert.equal(await p.locator('#approval-hash').textContent(), contentHash));
    assert.equal((await stored()).approval.state, 'pending');
  });

  await t.test('it marks each figure nobody is known to have given, and says who said the others', async () => {
    const all = Object.keys((await stored()).draft.model.parameters).length;
    const of = (key) => p.locator(`#approval-values [data-value="${key}"]`);
    assert.match(await says(p.locator('#approval-unknown')), new RegExp(`^${all} trong ${all} giá trị chưa rõ ai đưa ra`));
    assert.equal(await p.locator('#approval-values .origin .mark-caution').count(), all);
    assert.match(await says(of('pitch')), /công thức, tính từ N; chưa rõ ai đưa ra/);
    // Told of while the sheet is open, it is the same content and has to be looked at again.
    const { version, contentHash } = await stored();
    const words = 'tin nhắn đầu: “lỗ giữa 20”';
    const { proposal } = await a.call('cad_propose', { project, version, sources: { 'parameters.D': { by: 'user', evidence: words }, 'parameters.ring': { by: 'agent', evidence: 'chọn cho đủ chỗ' } } });
    await a.call('cad_apply', { project, version, proposal });
    await state('moved');
    assert.ok(await p.locator('#approve').isDisabled());
    await p.locator('#reread').click();
    await state('pending');
    assert.equal(await p.locator('#approval-hash').textContent(), contentHash);
    assert.match(await says(p.locator('#approval-unknown')), new RegExp(`^${all - 2} trong ${all} `));
    const d = await says(of('D'));
    assert.ok(d.includes(`số khai thẳng; theo lời chương trình: người dùng đưa ra “${words}” (`), d);
    assert.match(await says(of('ring')), /theo lời chương trình: trợ lý AI chọn “chọn cho đủ chỗ” \(/);
    assert.equal(await of('D').locator('.mark').count(), 0);
    assert.match(await says(p.locator('#approval-values')), /chương trình tự khai\. Bàn làm việc chép lại chứ không kiểm được/);
    await clean(p);
    await p.locator('#approval-values').evaluate((e) => e.scrollIntoView({ block: 'start' }));
    await shot(p, 'model-8-nguon-so');
  });

  await t.test('a press that comes too late is refused by the server, and says so', async () => {
    // The agent stores its change while the press is on its way.
    await p.route('**/api/models/*/approval', async (route) => {
      await change(a, project, { 'parameters.D.value': 22 });
      await route.continue();
    });
    const answered = p.waitForResponse((r) => new URL(r.url()).pathname.endsWith('/approval'));
    await p.locator('#approve:enabled').click();
    assert.equal((await answered).status(), 409);
    await state('moved');
    assert.ok(await p.locator('#approve').isDisabled());
    assert.equal((await stored()).approval.state, 'pending');
    await p.unroute('**/api/models/*/approval');
    await p.locator('#reread').click();
    await state('pending');
  });

  await t.test('a real press approves this very content', async () => {
    await p.locator('#approve:enabled').click();
    await state('approved');
    const now = await stored();
    assert.deepEqual([now.approval.state, now.approval.contentHash], ['approved', now.contentHash]);
    assert.equal(await p.locator('#approve').count(), 0);
    assert.match(await says(p.locator('#open-approval')), /Đã duyệt/);
    await shot(p, 'model-9-da-duyet');
  });

  let first = null;
  await t.test('it is kept as R1, and handed over in a package', async () => {
    await p.locator('#go-keep').click();
    await p.locator('#revision-name').fill('Bảy lỗ');
    await p.keyboard.press('Enter');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    first = await stored();
    assert.deepEqual(first.revisions.map((r) => [r.id, r.name, r.approval.state]), [['R1', 'Bảy lỗ', 'approved']]);
    await eventually(async () => assert.equal(await p.locator('#export-state').textContent(), 'Mốc R1'));
    const file = await download(p, p.locator('#export'), join(app.dir, 'out'));
    assert.match(file, /R1.*\.zip$/);
    const files = await unzip(file);
    const steps = Object.keys(files).filter((n) => n.endsWith('.step'));
    assert.ok(steps.length >= 3, `the package has ${Object.keys(files)}`);
    for (const n of steps) assert.match(files[n].toString('latin1').slice(0, 20), /^ISO-10303-21;/);
    await notice(p).filter({ hasText: /Đã tạo .*R1.*\.zip từ mốc R1 “Bảy lỗ”/ }).waitFor();
    assert.equal((await stored()).exports.length, 1);
  });

  await t.test('changed after the yes, it needs a new one, and the sheet says what changed since', async () => {
    await type(p, 'parameters.N.value', '9');
    await seen(p);
    await p.locator('#apply').click();
    await eventually(async () => assert.match(await says(p.locator('#open-approval')), /Cần duyệt lại/));
    await seen(p);
    assert.equal(await p.locator('#export-state').textContent(), 'Duyệt rồi lưu mốc');
    await p.locator('#open-approval').click();
    await state('stale');
    assert.match(await says(p.locator('#approval-state')), /Nội dung đã đổi sau lần duyệt trước/);
    assert.match(await says(p.locator('#approval-since')), /Đổi gì so với mốc R1 “Bảy lỗ”/);
    const cells = await p.locator('#approval-since tr[data-value="N"] td').allTextContents();
    assert.deepEqual(cells, ['7', '9']);
    await shot(p, 'model-10-duyet-lai');
    await p.locator('#approve:enabled').click();
    await state('approved');
    await p.locator('#go-keep').click();
    await p.locator('#revision-name').fill('Chín lỗ');
    await p.keyboard.press('Enter');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    assert.equal((await stored()).revisions.length, 2);
  });

  await t.test('two revisions are laid side by side, on the stage too, and one is gone on from', async () => {
    await p.locator('#open-milestones').click();
    const button = (r, name) => p.locator(`[data-revision="${r}"]`).getByRole('button', { name });
    assert.match(await says(p.locator('[data-revision="R1"]')), /Đã duyệt/);
    await shot(p, 'model-11-moc');
    await button('R1', 'So sánh…').click();
    await p.locator('#compare-with').selectOption('R2');
    await eventually(async () => assert.deepEqual(await p.locator('#compared tr[data-value="N"] td').allTextContents(), ['7', '9']));
    await shot(p, 'model-12-so-moc');
    await p.locator('#versus').click();
    await p.locator('#versus-off').waitFor();
    const nine = await colours(p);
    await p.locator('#side-0').click();
    assert.ok(nine.green > (await colours(p)).green * 1.15);
    await p.locator('#versus-off').click();
    await p.locator('#open-milestones').click();
    await button('R1', 'Quay về mốc này').click();
    await eventually(async () => assert.equal(await field(p, 'parameters.N.value').inputValue(), '7'));
    await seen(p);
    // The same content as was approved before is approved: it is the content a yes is for.
    const now = await stored();
    assert.equal(now.contentHash, first.contentHash);
    // Handed over once, it is given again from the list, and is the same package.
    await p.locator('#open-milestones').click();
    const again = await download(p, button('R1', 'Tải lại hồ sơ'), join(app.dir, 'out2'));
    const [x, y] = await Promise.all([again, again.replace('out2', 'out')].map((f) => readFile(f)));
    assert.ok(x.equals(y));
    await p.keyboard.press('Escape');
  });

  await t.test('a revision brought from a file has no yes here', async () => {
    await p.locator('#open-projects').click();
    const file = await download(p, p.locator('#project-file'), join(app.dir, 'out'));
    await p.locator('#import-file').setInputFiles(file);
    await eventually(async () => assert.equal(await p.locator('#project-name').textContent(), 'Giá đỡ (2)'));
    await seen(p);
    const copy = await id(p);
    await loads(() => p.goto(`${app.url}model.html#project=${copy}&approve=R1`));
    await loads(() => p.reload());
    await state('legacy');
    assert.match(await says(p.locator('#approval-state')), /chưa ai duyệt nó ở đây/);
    assert.equal((await json(app, `models/${copy}`)).revisions[0].approval.state, 'legacy');
  });
});

test('an agent and a person on one model', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const a = await agent(app, t);
  const project = await make(a, 'Giá đỡ', await stand());
  const p = await open(app, project);

  await t.test('what the agent changes shows here at once, and can be undone', async () => {
    await change(a, project, { 'parameters.N.value': 7 });
    await notice(p).filter({ hasText: 'AI (e2e-model): Số lỗ và ống lót (N) = 7. Có thể hoàn tác.' }).waitFor();
    await eventually(async () => assert.equal(await field(p, 'parameters.N.value').inputValue(), '7'));
    await seen(p);
    assert.match(await says(p.locator('#assembly')), /9 khối/);
    await p.locator('#undo').click();
    await eventually(async () => assert.equal(await field(p, 'parameters.N.value').inputValue(), '5'));
    await seen(p);
  });

  await t.test('typed and changed elsewhere at once, both are kept until one is chosen', async () => {
    await type(p, 'parameters.base.value', '10');
    await seen(p);
    await change(a, project, { 'parameters.N.value': 6 });
    await p.locator('#compare').click();
    const rows = await p.locator('#dialog .apart tbody tr').evaluateAll((all) => all.map((r) => r.dataset.path));
    assert.deepEqual(rows.toSorted(), ['parameters.N.value', 'parameters.base.value']);
    await clean(p);
    await shot(p, 'model-13-hai-ben');
    await p.getByRole('button', { name: 'Đặt thay đổi ở đây lên bản mới' }).click();
    await seen(p);
    assert.deepEqual([await field(p, 'parameters.base.value').inputValue(), await field(p, 'parameters.N.value').inputValue()], ['10', '6']);
    // Before is what is stored now, though this page never looked at it alone.
    await p.locator('#side-0').waitFor();
    await p.locator('#drop').click();
    await seen(p);
  });

  await t.test('another program at the file as a change is applied: the page reads again, and writes only when told to', async () => {
    const file = join(app.dir, 'data', 'models', `${project}.json`);
    const kept = async () => Object.fromEntries(Object.entries(JSON.parse(await text(file)).model.parameters).map(([k, v]) => [k, v.value]));
    const message = 'Một chương trình khác vừa thay tệp này trong kho.';
    let asked = 0;
    await p.route('**/apply', async (route) => {
      asked += 1;
      const s = JSON.parse(await text(file));
      s.model.parameters.N.value = 4;
      await writeFile(file, JSON.stringify(s));
      return route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ error: { code: 'changed_outside', message, file: 'changed' } }) });
    });
    await type(p, 'parameters.base.value', '9');
    await seen(p);
    await p.locator('#apply').click();
    await p.locator('#compare').waitFor();
    assert.match(await says(notice(p)), /Một chương trình khác vừa thay/);
    assert.equal(await field(p, 'parameters.base.value').inputValue(), '9');
    await new Promise((r) => setTimeout(r, 1500));
    assert.equal(asked, 1);
    assert.deepEqual([(await kept()).N, (await kept()).base], [4, 8]);
    await p.unroute('**/apply');
    await p.locator('#compare').click();
    await p.getByRole('button', { name: 'Đặt thay đổi ở đây lên bản mới' }).click();
    await seen(p);
    await p.locator('#apply').click();
    await eventually(async () => assert.deepEqual([(await kept()).N, (await kept()).base], [4, 9]));
    await seen(p);
  });

  await t.test('a feature the agent adds that fails is named here at its row', async () => {
    const model = await stand(crossed);
    await change(a, project, { 'parts.flange.profiles.section.loops.ring': model.parts.flange.profiles.section.loops.ring });
    await eventually(async () => assert.match(await lead(p), /^Có chi tiết không dựng được/));
    assert.match(await says(round(p, '.node.part', 'parts.flange')), /Không dựng được nên không có khối nào để hiện/);
    assert.equal((await colours(p)).orange, 0);
  });
});

test('in either scheme and on every screen all of it can be reached', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const a = await agent(app, t);
  const all = { dung: await make(a, 'Giá đỡ', await stand()), giao: await make(a, 'Ống lệch', await stand(shifted)) };

  for (const colorScheme of ['light', 'dark']) {
    for (const [width, height] of SCREENS) {
      await t.test(`${colorScheme}, ${width} × ${height}`, async () => {
        for (const [name, project] of Object.entries(all)) {
          const p = await open(app, project, { width, height, context: { colorScheme, reducedMotion: 'reduce' } });
          const phone = width < 1100;
          assert.deepEqual(await unreachable(p), []);
          const fits = () => p.evaluate(() => [document.documentElement.scrollWidth, innerWidth, ...[...document.querySelectorAll('.side, .bar, .tools, #dialog')].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.id || e.className)]);
          assert.deepEqual(await fits(), [width, width]);
          assert.ok(await contrast(p) >= 4.5);
          await shot(p, `model-20-${name}-${colorScheme}-${width}`);
          for (const panel of phone ? ['inputs', 'results'] : []) {
            await p.locator(`[data-panel="${panel}"]`).click();
            await p.locator(`#${panel}`).waitFor();
            assert.deepEqual(await fits(), [width, width], panel);
            await shot(p, `model-21-${name}-${panel}-${colorScheme}-${width}`);
            await p.locator(`[data-panel="${panel}"]`).click();
          }
          await p.locator('#open-approval').click();
          await p.locator('#approval img').waitFor();
          assert.deepEqual(await fits(), [width, width], 'the sheet');
          if (name === 'dung') {
            await p.locator('#approve').scrollIntoViewIfNeeded();
            assert.ok(await p.locator('#approve').evaluate((e) => {
              const b = e.getBoundingClientRect();
              return e.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
            }));
          }
          await shot(p, `model-22-${name}-${colorScheme}-${width}`);
          await p.close();
        }
      });
    }
  }

  await t.test('on a tablet and on phones upright and on their side', async () => {
    for (const [width, height] of EVERY) {
      const p = await open(app, all.giao, { width, height });
      assert.deepEqual(await unreachable(p), [], `${width} × ${height}`);
      assert.equal(await p.evaluate(() => document.documentElement.scrollWidth), width);
      await p.close();
    }
  });

  await t.test('the bar of every page holds the four kinds, however long the name', async () => {
    const long = await make(a, 'Giá đỡ cảm biến khoảng cách cho băng chuyền số 2', await stand());
    for (const path of ['', 'dock.html', 'digit.html', `model.html#project=${long}`]) {
      const p = await app.page({ path, ready: seen, width: 1100, height: 768 });
      for (const width of [1100, 1239, 1240, 1339, 1340, 1366]) {
        await p.setViewportSize({ width, height: 768 });
        const [wide, end, links] = await p.evaluate(() => [document.documentElement.scrollWidth, document.getElementById('export').getBoundingClientRect().right, document.querySelectorAll('.pages a').length]);
        assert.ok(wide <= width && end <= width && links === 4, `${path || 'index'} at ${width}: ${[wide, end, links]}`);
      }
      await p.close();
    }
  });

  await t.test('by the keyboard alone, with a name on every control', async () => {
    const p = await open(app, all.dung);
    const nameless = await p.evaluate(() => [...document.querySelectorAll('button, input, select, textarea, a')].filter((e) => e.getClientRects().length && !(e.getAttribute('aria-label') || e.textContent.trim() || e.labels?.length || e.title)).map((e) => e.outerHTML.slice(0, 120)));
    assert.deepEqual(nameless, []);
    await row(p, 'parts.sleeve').focus();
    await p.keyboard.press('Enter');
    assert.equal(await p.locator('#picked strong').textContent(), 'sleeve ×5');
    assert.equal(await p.evaluate(() => document.activeElement?.dataset.choose), 'parts.sleeve');
    // Typing keeps its place while the kernel answers.
    await field(p, 'parameters.N.value').focus();
    await p.keyboard.press('ControlOrMeta+a');
    await p.keyboard.type('6');
    await p.locator('#side-1').waitFor();
    await seen(p);
    assert.equal(await p.evaluate(() => document.activeElement?.dataset.path), 'parameters.N.value');
    await p.keyboard.press('Enter');
    await eventually(async () => assert.equal((await json(app, `models/${all.dung}`)).draft.model.parameters.N.value, 6));
    const before = await colours(p);
    await p.locator('#model canvas').focus();
    await p.keyboard.press('ArrowLeft');
    assert.notDeepEqual(await colours(p), before);
  });
});

/** The least contrast of the texts in sight, each against the first ground painted behind it. */
const contrast = (p) =>
  p.evaluate(() => {
    const rgb = (c) => {
      const m = /rgba?\(([^)]+)\)/.exec(c)?.[1].split(/[ ,/]+/).map(Number);
      return m && [m[0], m[1], m[2], m[3] ?? 1];
    };
    const light = ([r, g, b]) => {
      const [x, y, z] = [r, g, b].map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * x + 0.7152 * y + 0.0722 * z;
    };
    const over = ([r, g, b, a], [x, y, z]) => [r * a + x * (1 - a), g * a + y * (1 - a), b * a + z * (1 - a), 1];
    const ground = (e) => {
      if (!e) return [255, 255, 255, 1];
      const c = rgb(getComputedStyle(e).backgroundColor);
      return c && c[3] === 1 ? c : c?.[3] ? over(c, ground(e.parentElement)) : ground(e.parentElement);
    };
    let least = 21;
    for (const e of document.querySelectorAll('#inputs *, #results *, .bar *, .tools *')) {
      if (!e.getClientRects().length || ![...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim()) || e.closest(':disabled, .is-shut, .sr')) continue;
      const back = ground(e);
      const ink = over(rgb(getComputedStyle(e).color), back);
      const [x, y] = [light(ink), light(back)].sort((m, n) => n - m);
      const r = (x + 0.05) / (y + 0.05);
      if (r < 4.5) console.log(`contrast ${r.toFixed(2)}: ${e.textContent.trim().slice(0, 40)}`);
      least = Math.min(least, r);
    }
    return least;
  });
