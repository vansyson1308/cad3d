// The LightDock page: figures tried and measured before they are stored, an agent at work on the
// same project, and a light trace played on the solids without a change to any project.

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { Client } from '../../cad3d-mcp/scenario/client.mjs';
import { Reference } from '../../cad3d-mcp/scenario/led.mjs';
import { bare, dragged, photographed, settled } from '../../cad3d-mcp/scenario/stage.mjs';
import { SCREENS, behind, crowded, download, eventually, field, findings, followed, outAndIn, seen, shot, start, type, unreachable, verify } from './app.mjs';

const contract = (name) => fileURLToPath(new URL(`../../lightdock/tests/contracts/light-trace-v1/${name}.json`, import.meta.url));

const lead = (p) => p.locator('.headline .lead').textContent();
const json = async (app, path) => (await fetch(`${app.url}api/${path}`)).json();
const idOf = (p) => p.evaluate(() => new URLSearchParams(location.hash.slice(1)).get('project'));
const notice = (p) => p.locator('#notice');
/** How much of the stage is darker than its ground: nothing where no solid is drawn. */
async function drawn(p) {
  const png = await p.locator('#model canvas').screenshot();
  return p.evaluate(async (b64) => {
    const img = await createImageBitmap(new Blob([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))]));
    const x = Object.assign(new OffscreenCanvas(img.width, img.height)).getContext('2d');
    x.drawImage(img, 0, 0);
    const { data } = x.getImageData(0, 60, img.width, img.height - 160);
    let n = 0;
    for (let i = 0; i < data.length; i += 4) if (data[i] + data[i + 1] + data[i + 2] < 420) n += 1;
    return (4 * n) / data.length;
  }, png.toString('base64'));
}

test('a LightDock on its page', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.dock();
  const id = await idOf(p);
  const stored = () => json(app, `docks/${id}`);

  await t.test('it opens with a dock whose sizes are called illustrative', async () => {
    assert.equal(await lead(p), 'Không thấy chỗ vướng');
    assert.equal(await p.locator('.tag-soft:visible').count(), 4);
    assert.match(await p.locator('#results').textContent(), /Kích thước minh họa/);
    assert.match(await p.locator('#export-state').textContent(), /Lưu mốc trước/);
    assert.doesNotMatch(await p.locator('body').innerText(), /false|undefined|NaN|\[object/);
    assert.ok((await drawn(p)) > 0.05);
  });

  await t.test('an opening that covers the plug is tried, measured, and not stored', async () => {
    await type(p, 'opening.width', '9');
    await seen(p);
    assert.equal(await lead(p), 'Có chỗ chưa đạt: 1 lỗi');
    // Two strips of 1.5 beside an opening of 9, 8 high, through a wall of 2.4.
    assert.match(await findings(p).textContent(), /Đế vướng Đầu cắm\s*57,6\smm³/);
    assert.match(await p.locator('#ways').textContent(), /Rút đầu cắm sang phảivướng Đế/);
    assert.match(await p.locator('#pending').textContent(), /Đang xem thử 1 thay đổi, chưa ghi/);
    assert.match(await p.locator('.field', { has: p.locator('[data-path="opening.width"]') }).textContent(), /đang lưu 14/);
    assert.ok(await p.locator('#export').isDisabled());
    await findings(p).locator('button').first().click();
    await p.locator('.solid-labels', { hasText: '57,6' }).waitFor();
    await shot(p, 'dock-1-vuong');
    const { version, draft } = await stored();
    assert.deepEqual([version, draft.spec.opening.width], [1, 14]);
    await p.locator('#drop').click();
    await seen(p);
    assert.equal(await field(p, 'opening.width').inputValue(), '14');
    assert.equal(await findings(p).count(), 0);
  });

  await t.test('a change is stored as it was measured, can be undone, and goes into a package', async () => {
    await type(p, 'shell.width', '84');
    await seen(p);
    await p.locator('#apply').click();
    await p.locator('#pending').waitFor({ state: 'hidden' });
    await seen(p);
    assert.equal((await stored()).draft.spec.shell.width, 84);
    await p.locator('#undo').click();
    await eventually(async () => assert.equal(await field(p, 'shell.width').inputValue(), '80'));
    await p.locator('#redo').click();
    await eventually(async () => assert.equal(await field(p, 'shell.width').inputValue(), '84'));
    await seen(p);
    await p.locator('#keep').click();
    await p.locator('#revision-name').fill('Vỏ rộng 84');
    await p.keyboard.press('Enter');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    await eventually(async () => assert.equal(await p.locator('#export-state').textContent(), 'Mốc R1'));
    const file = await download(p, p.locator('#export'), join(app.dir, 'out'));
    assert.match(await verify(file), /Gói LightDock nguyên vẹn: .* R1 .* Vỏ rộng 84/);
  });

  await t.test('what is typed while a write is on its way stays typed', async () => {
    // The answer to each write is held back while a figure is typed.
    const held = async (what, button) => {
      let there;
      const asked = new Promise((go) => (there = go));
      await p.route(`**/api/docks/*/${what}`, async (route) => {
        const answer = await route.fetch();
        await new Promise((go) => there(go));
        await route.fulfill({ response: answer });
      }, { times: 1 });
      await p.locator(button).click();
      return asked;
    };
    const values = async () => [await field(p, 'shell.width').inputValue(), await field(p, 'shell.height').inputValue()];
    await type(p, 'shell.width', '86');
    await seen(p);
    let go = await held('apply', '#apply');
    await type(p, 'shell.height', '30');
    // Longer than the page waits before it asks about a figure.
    await p.waitForTimeout(400);
    go();
    await p.locator('#pending', { hasText: 'Đang xem thử 1 thay đổi, chưa ghi' }).waitFor();
    await seen(p);
    assert.deepEqual(await values(), ['86', '30']);
    assert.equal((await stored()).draft.spec.shell.height, 26);
    await p.locator('#drop').click();
    await seen(p);
    assert.deepEqual(await values(), ['86', '26']);

    go = await held('step', '#undo');
    await type(p, 'shell.height', '3x');
    go();
    await eventually(async () => assert.deepEqual(await values(), ['84', '3x']));
    assert.match(await p.locator('#f-shell-height-why').textContent(), /không phải là một số/);
    await p.locator('#drop').click();
    await seen(p);
    assert.deepEqual(await values(), ['84', '26']);
  });

  await t.test('figures that make no solid leave no old picture', async () => {
    await type(p, 'shell.height', '6');
    await seen(p);
    assert.match(await lead(p), /^Số liệu chưa tạo thành khối/);
    await p.locator('.stage-note.is-bad').waitFor();
    // The words of the note are dark too.
    assert.ok((await drawn(p)) < 0.02);
    assert.ok(await p.locator('#apply').isEnabled());
    await type(p, 'shell.height', '26x');
    assert.match(await p.locator('#f-shell-height-why').textContent(), /không phải là một số/);
    assert.ok(await p.locator('#apply').isDisabled());
    await type(p, 'shell.height', '500');
    assert.match(await p.locator('#f-shell-height-why').textContent(), /Từ 6 tới 200 mm/);
    await type(p, 'shell.height', '26');
    await p.locator('#pending').waitFor({ state: 'hidden' });
    await seen(p);
    assert.ok((await drawn(p)) > 0.05);
  });

  await t.test('a cut and a part clicked on', async () => {
    await p.locator('#cut').selectOption('led');
    await p.locator('#look-right').click();
    assert.ok((await drawn(p)) > 0.05);
    await p.locator('#cut').selectOption('');
    await p.locator('#look-top').click();
    const box = await p.locator('#model canvas').boundingBox();
    await p.mouse.click(box.x + box.width * 0.3, box.y + box.height * 0.5);
    await p.locator('.solid-labels', { hasText: /Nắp • 84 × 50 × 6,4\smm/ }).waitFor();
    await p.locator('#look-iso').click();
  });
});

test('a light trace on the page', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.dock();
  const id = await idOf(p);
  const now = p.locator('#trace-now');
  const lit = (text) => p.locator('.solid-labels', { hasText: text }).waitFor();
  // All but how long the review took.
  const whole = async () => {
    const d = await json(app, `docks/${id}`);
    delete d.evaluation.milliseconds;
    return d;
  };
  const before = await whole();

  await t.test('a fixture is brought in and says so', async () => {
    assert.ok(await p.locator('#trace-play').isDisabled());
    await p.locator('#trace-file').setInputFiles(contract('golden-50-50'));
    await eventually(async () => assert.equal(await now.textContent(), 'Mẫu 1/11 • ánh sáng 80 • đèn TẮT'));
    await p.locator('#trace-file').setInputFiles(contract('golden-40-60'));
    await eventually(async () => assert.equal(await now.textContent(), 'Mẫu 1/11 • ánh sáng 80 • trước TẮT → sau TẮT'));
    assert.equal(await p.locator('#trace-label').textContent(), 'Dữ liệu thử');
    assert.match(await p.locator('#player').textContent(), /không do firmware tạo ra.*không phải số ADC/);
  });

  await t.test('slider, graph, LED and the two states go together', async () => {
    const [mine, theirs] = await Promise.all(
      ['golden-40-60', 'golden-50-50'].map(async (n) => JSON.parse(await readFile(contract(n), 'utf8'))),
    );
    const word = (v) => (v ? 'BẬT' : 'TẮT');
    for (let n = 1; n <= mine.samples.length; n += 1) {
      await p.locator('#trace-sample').fill(String(n));
      const [a, b] = [mine.outputs[n - 1], theirs.outputs[n - 1]].map(word);
      assert.equal(await now.textContent(), `Mẫu ${n}/11 • ánh sáng ${mine.samples[n - 1]} • trước ${b} → sau ${a}`);
      assert.equal(await p.locator('.trace .tick.on').textContent(), String(n));
      assert.deepEqual(await p.locator('.trace .cell.on text').allTextContents(), [String(theirs.outputs[n - 1]), String(mine.outputs[n - 1])]);
      await lit(`PB5 ${a}`);
      assert.equal(await p.locator('.shine').count(), mine.outputs[n - 1]);
    }
    await p.locator('.trace .reach[data-sample="6"]').click();
    assert.equal(await p.locator('#trace-sample').inputValue(), '6');
    await lit('PB5 BẬT');
    assert.deepEqual(await crowded(p.locator('.trace')), []);
    await shot(p, 'dock-2-trace');
  });

  await t.test('only the same samples are laid side by side', async () => {
    await p.locator('#trace-file').setInputFiles(contract('golden-hold'));
    await eventually(async () => assert.equal(await now.textContent(), 'Mẫu 1/5 • ánh sáng 80 • đèn TẮT'));
    assert.equal(await p.locator('#trace-before option:not([disabled])').count(), 1);
    assert.match(await p.locator('#trace-before').textContent(), /khác chuỗi mẫu/);
  });

  await t.test('played, it goes on by itself to the last sample and stops', async () => {
    await p.locator('#trace-play').click();
    await eventually(async () => assert.match(await now.textContent(), /^Mẫu 5\/5 • ánh sáng 80 • đèn TẮT/));
    await eventually(async () => assert.equal(await p.locator('#trace-play').textContent(), 'Phát lại'));
  });

  await t.test('a file that does not keep the contract is refused with a reason', async () => {
    const text = (await readFile(contract('golden-40-60'), 'utf8')).replace('"version":1', '"version":2');
    await p.locator('#trace-file').setInputFiles({ name: 'sai.json', mimeType: 'application/json', buffer: Buffer.from(text) });
    await p.locator('#notice.is-bad').waitFor();
    const big = Buffer.alloc(64 * 1024 + 1, 0x20);
    await p.locator('#trace-file').setInputFiles({ name: 'to.json', mimeType: 'application/json', buffer: big });
    await eventually(async () => assert.match(await notice(p).textContent(), /64 KiB/));
    assert.equal((await json(app, 'traces')).traces.length, 3);
  });

  await t.test('none of it changed the project, and the address opens the same again', async () => {
    assert.deepEqual(await whole(), before);
    const other = await app.dock({ path: `dock.html${await p.evaluate(() => location.hash)}` });
    assert.match(await other.locator('#trace-now').textContent(), /^Mẫu 5\/5/);
    await other.context().close();
    // An address someone wrote by hand.
    const hash = await p.evaluate(() => location.hash);
    for (const [sample, shown] of [['2.5', 3], ['99', 5], ['-1', 1], ['x', 1]]) {
      const odd = await app.dock({ path: `dock.html${hash.replace(/sample=\d+/, `sample=${sample}`)}` });
      assert.match(await odd.locator('#trace-now').textContent(), new RegExp(`^Mẫu ${shown}/5 • ánh sáng \\d+ • đèn`));
      await odd.context().close();
    }
    // The page writes what it shows into the address while a trace plays. Written over a link
    // followed just now, before the page has heard of it, that must not lose the link.
    await followed(p, hash.replace(/sample=\d+/, 'sample=2'));
    await eventually(async () => assert.match(await p.locator('#trace-now').textContent(), /^Mẫu 2\/5/));
    await eventually(async () => assert.match(await p.evaluate(() => location.hash), /sample=2/));
  });
});

test('an agent and the page on one LightDock', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.dock();
  const id = await idOf(p);
  const agent = await Client.start(join(app.dir, 'data'), 'claude-code');
  t.after(() => agent.end());
  /** Changes the dock as an agent does. */
  const change = async (set, label) => {
    const { version } = await agent.call('cad_open', { project: id });
    const q = await agent.call('cad_propose', { project: id, version, set, label });
    return agent.call('cad_apply', { project: id, proposal: q.proposal, version });
  };
  const width = async () => (await json(app, `docks/${id}`)).draft.spec.shell.width;

  await t.test('what an agent breaks and mends shows here as it happens', async () => {
    await change({ 'shell.width': 70 }, 'Thu vỏ còn 70 mm');
    await eventually(async () => assert.equal(await field(p, 'shell.width').inputValue(), '70'));
    await seen(p);
    // The board's 4 mm beside the opening, 8 high, in a wall of 2.4.
    assert.match(await p.locator('#results').textContent(), /Đế vướng Bo mạch\s*76,8\smm³/);
    assert.match(await notice(p).textContent(), /AI \(claude-code\): Thu vỏ còn 70 mm/);
    await shot(p, 'dock-3-ai-thu-vo');
    await change({ 'mount.x': 9 }, 'Dời bo mạch vào 5 mm');
    await eventually(async () => assert.equal(await lead(p), 'Không thấy chỗ vướng'));
  });

  await t.test('what is found is never shown beside figures it is not of', async () => {
    // The page has not heard yet that the board is back in the wall, and is asked to look again.
    await behind(p);
    await change({ 'mount.x': 14 }, 'Dời bo mạch ra');
    const middle = field(p, 'mount.x');
    assert.equal(await middle.inputValue(), '9');
    await type(p, 'shell.height', '30');
    await type(p, 'shell.height', '26');
    await eventually(async () => assert.equal(await middle.inputValue(), '14'));
    await seen(p);
    assert.match(await lead(p), /^Có chỗ chưa đạt/);
    await behind(p, false);
    await change({ 'mount.x': 9 }, 'Dời bo mạch vào lại');
    await eventually(async () => assert.equal(await lead(p), 'Không thấy chỗ vướng'));
  });

  await t.test('a milestone is saved of what was looked at, not of what came since', async () => {
    await p.locator('#keep').click();
    await p.locator('#revision-name').fill('Trước khi AI thu vỏ');
    await change({ 'shell.width': 82 }, 'Vỏ rộng 82 mm');
    await eventually(async () => assert.equal(await field(p, 'shell.width').inputValue(), '82'));
    await seen(p);
    await p.locator('#revision-name').press('Enter');
    await eventually(async () => assert.match(await notice(p).textContent(), /vừa được sửa ở nơi khác/));
    assert.equal(await p.locator('#dialog').isVisible(), true);
    assert.equal((await json(app, `docks/${id}`)).revisions.length, 0);
    await p.keyboard.press('Escape');
    await change({ 'shell.width': 70 }, 'Vỏ rộng 70 mm');
    await eventually(async () => assert.equal(await field(p, 'shell.width').inputValue(), '70'));
    await seen(p);
  });

  await t.test('what is typed here is kept, and laid beside the other', async () => {
    await type(p, 'shell.height', '30');
    await seen(p);
    await change({ 'shell.width': 90 }, 'Vỏ rộng 90 mm');
    await p.locator('#compare').waitFor();
    assert.equal(await field(p, 'shell.height').inputValue(), '30');
    assert.equal(await field(p, 'shell.width').inputValue(), '70');
    await p.locator('#compare').click();
    const row = (path) => p.locator(`.apart tr[data-path="${path}"] td`).allTextContents();
    assert.deepEqual((await row('shell.height')).map((s) => s.replace(/\s/g, ' ')), ['26 mm', '30 mm', '26 mm']);
    assert.deepEqual((await row('shell.width')).map((s) => s.replace(/\s/g, ' ')), ['70 mm', '70 mm', '90 mm']);
    assert.equal(await p.locator('.apart tr[data-path]').count(), 2);
    await shot(p, 'dock-4-so-sanh');
    await p.getByRole('button', { name: 'Đặt thay đổi ở đây lên bản mới' }).click();
    await seen(p);
    assert.deepEqual([await field(p, 'shell.height').inputValue(), await field(p, 'shell.width').inputValue()], ['30', '90']);
    assert.equal((await json(app, `docks/${id}`)).draft.spec.shell.height, 26);
    await p.locator('#apply').click();
    await eventually(async () => assert.equal((await json(app, `docks/${id}`)).draft.spec.shell.height, 30));
    await seen(p);
  });

  await t.test('a lock against agents is in no way of the user', async () => {
    assert.ok(await p.locator('[data-path="locks.components"]').isChecked());
    await type(p, 'board.length', '44');
    await seen(p);
    await p.locator('#apply').click();
    await eventually(async () => assert.equal((await json(app, `docks/${id}`)).draft.spec.board.length, 44));
    await seen(p);
  });

  await t.test('kept in a copy, both go on, with what the user alone may say', async () => {
    await p.locator('[data-path="measured.led"]').check();
    await p.locator('[data-path="locks.footprint"]').check();
    await seen(p);
    await change({ 'shell.width': 96 }, 'Vỏ rộng 96 mm');
    await p.locator('#compare').click();
    await p.getByRole('button', { name: 'Nhân bản bản ở trang này' }).click();
    await eventually(async () => assert.notEqual(await idOf(p), id));
    await seen(p);
    const copy = (await json(app, `docks/${await idOf(p)}`)).draft;
    assert.deepEqual([copy.spec.shell.width, copy.spec.measured.led, copy.locks.footprint], [90, true, true]);
    const first = (await json(app, `docks/${id}`)).draft;
    assert.deepEqual([first.spec.shell.width, first.spec.measured.led, first.locks.footprint], [96, false, false]);
    const held = await agent.refused('cad_propose', { project: await idOf(p), version: 1, set: { 'shell.width': 80 } });
    assert.equal(held.code, 'locked');
  });

  await t.test('a trace an agent brings is there to be played', async () => {
    const other = await agent.call('cad_import_light_trace', { json: await readFile(contract('golden-hold'), 'utf8') });
    await eventually(async () => assert.match(await p.locator('#trace-now').textContent(), /^Mẫu 1\/5/));
    assert.equal(await p.locator('#trace-after').inputValue(), other.trace);
    assert.equal(await width(), 96);
  });
});

test('the LED is lit in the picture itself where the file says so', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const agent = await Client.start(join(app.dir, 'data'), 'claude-code');
  t.after(() => agent.end());
  const dock = await agent.call('cad_create_lightdock', { name: 'Đèn' });
  const { project } = dock;
  const { spec } = dock.draft;
  const bring = async (name) => {
    const json = await readFile(contract(name), 'utf8');
    return { ...(await agent.call('cad_import_light_trace', { json })), want: JSON.parse(json).outputs };
  };
  const [one, two] = [await bring('golden-50-50'), await bring('golden-40-60')];
  const looks = { mcp: await Reference.kept('mcp', spec), page: await Reference.kept('page', spec) };
  const right = (look, png, r, n) => {
    const { lit, colour } = look.read(png);
    assert.equal(lit, r.want[n - 1] === 1, `sample ${n}: ${colour}`);
  };
  const frame = (r, sample) => agent.call('cad_light_frame', { project, trace: r.trace, sample });
  const p = await app.dock({ path: `dock.html#project=${project}&trace=${two.trace}&before=${one.trace}&sample=1` });
  await settled(p);

  await t.test('from the server and on the page, and 3 and 7 are the same light', async () => {
    for (const [r, samples] of [[two, [1, 3, 6, 7, 11]], [one, [3, 7]]]) {
      await p.locator('#trace-after').selectOption(r.trace);
      for (const n of samples) {
        right(looks.mcp, (await frame(r, n)).images[0], r, n);
        right(looks.page, await photographed(p, n), r, n);
      }
    }
  });

  await t.test('an LED of one colour is caught, though all that is said of it is right', async () => {
    await p.locator('#trace-after').selectOption(two.trace);
    for (const [n, stuck] of [[3, 'lit'], [7, 'dark']]) {
      const f = await frame(two, n);
      assert.equal(f.led.on, two.want[n - 1] === 1);
      assert.throws(() => right(looks.mcp, looks.mcp.repainted(f.images[0], stuck), two, n), /sample/);
      const png = await photographed(p, n);
      assert.throws(() => right(looks.page, looks.page.repainted(png, stuck), two, n), /sample/);
    }
  });

  await t.test('dragged fast from 1 to 11 to 7, nothing that comes late is laid over it', async () => {
    await p.locator('#trace-after').selectOption(two.trace);
    const list = await dragged(p, () => bring('golden-hold'));
    assert.match(list.shows.says, /^Mẫu 7\/11 • ánh sáng 51 • .*BẬT$/);
    assert.equal(await p.locator('#trace-after option').count(), 4);
    right(looks.page, await bare(p), two, 7);
    // The dock itself changed by an agent, and the page's own question about it answered late.
    const q = await agent.call('cad_propose', { project, version: dock.version, set: { 'lid.sensorHole': 5 }, label: 'Lỗ cảm biến 5 mm' });
    const other = await dragged(p, () => agent.call('cad_apply', { project, proposal: q.proposal, version: dock.version }), `**/api/docks/${project}`);
    await seen(p);
    assert.equal(await field(p, 'lid.sensorHole').inputValue(), '5');
    assert.match(other.shows.label, /PB5 BẬT/);
    right(looks.page, await bare(p), two, 7);
  });
});

test('on a narrow screen', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.dock({ width: 390, height: 844 });
  await p.locator('#trace-file').setInputFiles(contract('golden-40-60'));
  await p.locator('.trace').waitFor();
  assert.deepEqual(await crowded(p.locator('.trace')), []);
  assert.equal(await p.evaluate(() => document.documentElement.scrollWidth), 390);
  await p.locator('.tabs [data-panel="inputs"]').click();
  await type(p, 'opening.width', '9');
  await seen(p);
  await p.locator('.tabs [data-panel="results"]').click();
  assert.match(await p.locator('#results-tab').textContent(), /1 lỗi/);
  await findings(p).first().waitFor();
  await shot(p, 'dock-5-hep');
  await p.close();

  await t.test('every control can be got at, however low or narrow the screen', async () => {
    for (const [width, height] of SCREENS) {
      const q = await app.dock({ width, height });
      await q.locator('.trace').waitFor();
      assert.deepEqual(await unreachable(q), [], `${width} × ${height}`);
      const stage = await q.locator('#model').evaluate((e) => e.getBoundingClientRect().height);
      assert.ok(stage >= 120, `${width} × ${height}: the model is ${stage} high`);
      await shot(q, `dock-6-man-${width}x${height}`);
      await q.close();
    }
  });
});

test('a LightDock saved to a file and opened from one', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.dock();
  await p.locator('#keep').click();
  await p.locator('#revision-name').fill('Bản gửi đi');
  await p.keyboard.press('Enter');
  await p.locator('#dialog').waitFor({ state: 'hidden' });
  // The user's own word on the board goes along: it is part of what was saved.
  const board = p.locator('[data-path="measured.board"]');
  await board.check();
  await seen(p);
  await p.locator('#apply').click();
  await p.locator('#pending').waitFor({ state: 'hidden' });
  const plate = await fetch(`${app.url}api/projects`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ kind: 'sample' }) });
  await outAndIn(app, p, {
    at: 'docks',
    tail: '.lightdock.json',
    figure: ['shell.height', '30'],
    wrong: { body: JSON.stringify((await plate.json()).project), says: 'mở nó ở trang Plate Studio' },
    name: 'dock-10-tep',
  });
  const copy = await json(app, `docks/${await idOf(p)}`);
  assert.deepEqual([copy.version, copy.draft.spec.measured.board, copy.log.map((l) => l.what)], [1, true, ['Mở từ tệp']]);
  assert.equal((await json(app, 'docks')).docks.length, 2);
});
