// The program that holds the store dies under an open page. The page says so, writes nothing until it
// has read the store, the project, its version and its content again, and never sends a write anew
// whose answer it did not get.

import assert from 'node:assert/strict';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { approve, eventually, field, keep, loads, seen, settled, shot, start, type } from './app.mjs';

const line = (p) => p.locator('#line');
const lost = (p) => p.locator('#line[data-line="down"]').waitFor();
/** What the page says while the program is gone. Every so often it tries to reach it again, and says
 * that instead until it has failed, so its words are read of the line as it is down. */
const gone = (p) => p.locator('#line[data-line="down"]').innerText();
/** Reached again, and all that writing depends on read again. */
const back = (p) => p.locator('#line[data-line="back"]').waitFor();
const shut = (p, css) => eventually(async () => assert.equal(await p.locator(css).isDisabled(), true, `${css} can be pressed`));
const free = (p, css) => eventually(async () => assert.equal(await p.locator(css).isDisabled(), false, `${css} is shut`));
const idOf = (p) => p.evaluate(() => new URLSearchParams(location.hash.slice(1)).get('project') ?? location.hash.slice(1));

/** Every request of the page that writes, in the order it was sent. */
function writes(p) {
  const sent = [];
  p.on('request', (r) => {
    const path = new URL(r.url()).pathname;
    if (r.method() !== 'GET' && !/\/(evaluate|build|sheet|look|frame|compare|file|report)$/.test(path)) sent.push(`${r.method()} ${path.split('/').at(-1)}`);
  });
  return sent;
}

/** Everything the folder `folder` of the app holds of projects, by file. */
function kept(app, folder = 'data') {
  const out = {};
  for (const kind of ['projects', 'docks', 'digits', 'traces', 'segment-traces']) {
    const dir = join(app.dir, folder, kind);
    for (const f of readdirSync(dir)) out[`${kind}/${f}`] = readFileSync(join(dir, f), 'utf8');
  }
  return out;
}

/** The answer to the next write at `what` is lost: `after` the program has done it, or before. */
async function drop(p, what, after, then = async () => {}) {
  let lost = false;
  await p.route(what, async (route) => {
    if (lost || route.request().method() === 'GET') return route.fallback();
    lost = true;
    if (after) await route.fetch();
    await then();
    return route.abort('connectionreset');
  });
}
/** Shuts what the page still says of the last time, and waits until all else is done. */
async function calm(p) {
  if (await line(p).isVisible()) await line(p).getByRole('button', { name: 'Đóng' }).click();
  await line(p).waitFor({ state: 'hidden' });
}

test('a plate', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();
  const sent = writes(p);
  const file = join(app.dir, 'data', 'projects', `${await idOf(p)}.json`);
  const stored = () => JSON.parse(readFileSync(file, 'utf8'));
  await type(p, 'b.pitchX', '56');
  await keep(p, 'Trước khi mất');

  await t.test('says at once that the program is gone, and shuts all that writes', async () => {
    const before = kept(app);
    await app.kill();
    await lost(p);
    const said = await gone(p);
    assert.match(said, /Mất liên lạc với Plate Studio/);
    assert.match(said, /Chưa ghi được gì/);
    for (const css of ['#keep', '#export']) await shut(p, css);
    // Typing goes on, and stays here.
    await type(p, 'b.pitchX', '57');
    await p.locator('.save.is-failed').waitFor();
    await shot(p, 'mat-lien-lac-1-tam');
    assert.deepEqual(kept(app), before);
  });

  await t.test('reads all again before it writes, says so, and sends nothing by itself', async () => {
    const n = sent.length;
    // Slowed down, so that what lies between can be seen.
    await p.route('**/api/meta', async (r) => {
      await new Promise((go) => setTimeout(go, 700));
      await r.continue();
    }, { times: 1 });
    await app.again();
    await p.locator('#line[data-line="checking"]').waitFor();
    for (const css of ['#keep', '#export']) await shut(p, css);
    await back(p);
    const { version } = stored();
    assert.match(await line(p).innerText(), new RegExp(`phiên bản ${version}\\b`));
    assert.match(await line(p).innerText(), /mã nội dung [0-9a-f]{12}/);
    assert.match(await line(p).innerText(), /không đổi/);
    await free(p, '#export');
    // Nothing else on the page goes on about the silence.
    assert.doesNotMatch(await p.locator('body').innerText(), /[Mm]ất liên lạc|Không liên lạc được/);
    assert.match(await p.locator('#save').innerText(), /Chưa lưu được.*chưa ghi vào kho/);
    await shot(p, 'mat-lien-lac-2-tam-noi-lai');
    await p.waitForTimeout(900);
    assert.equal(sent.length, n, sent.slice(n).join(', '));
    assert.equal(await field(p, 'b.pitchX').inputValue(), '57');
    assert.notEqual(stored().project.draft.spec.b.pitchX, 57);
    await p.locator('#save').getByRole('button', { name: 'Thử lại' }).click();
    await p.locator('.save.is-saved').waitFor();
    assert.equal(stored().project.draft.spec.b.pitchX, 57);
    await p.getByRole('button', { name: 'Soát lại' }).first().click();
    await settled(p);
  });

  for (const [after, says, word] of [[true, /đã vào máy/, 'stored'], [false, /chưa vào máy/, 'not stored']]) {
    await t.test(`a draft whose answer was lost is looked up, not sent again: ${word}`, async () => {
      await calm(p);
      const n = sent.length;
      const [from, to] = after ? ['57', '58'] : ['58', '59'];
      assert.equal(await field(p, 'b.pitchX').inputValue(), from);
      await drop(p, '**/draft', after, () => app.kill());
      await field(p, 'b.pitchX').fill(to);
      await lost(p);
      assert.match(await line(p).innerText(), /Không rõ .*đã vào máy hay chưa/);
      await app.again();
      await back(p);
      assert.match(await line(p).innerText(), says);
      await p.waitForTimeout(900);
      assert.deepEqual(sent.slice(n), ['PUT draft']);
      // Stored the first time, and not the second.
      assert.equal(stored().project.draft.spec.b.pitchX, 58);
      assert.equal(await field(p, 'b.pitchX').inputValue(), to);
      await p.locator(after ? '.save.is-saved' : '.save.is-failed').waitFor();
      if (!after) {
        await p.locator('#save').getByRole('button', { name: 'Thử lại' }).click();
        await p.locator('.save.is-saved').waitFor();
        assert.equal(stored().project.draft.spec.b.pitchX, 59);
      }
      await p.keyboard.press('Tab');
    });
  }

  await t.test('a name whose answer was lost is looked up as well', async () => {
    const name = async (text) => {
      await p.locator('#open-projects').click();
      await p.getByRole('button', { name: 'Đổi tên…' }).click();
      await p.locator('#ask-name').fill(text);
      await p.keyboard.press('Enter');
    };
    for (const [after, says] of [[true, /đã vào máy/], [false, /chưa vào máy/]]) {
      await calm(p);
      const n = sent.length;
      await drop(p, '**/name', after);
      await name(after ? 'Tên mới' : 'Tên khác');
      await back(p);
      assert.match(await line(p).innerText(), says);
      await p.keyboard.press('Escape');
      assert.deepEqual(sent.slice(n), ['PUT name']);
      assert.equal(await p.locator('#project-name').textContent(), 'Tên mới');
    }
  });

  await t.test('a project whose answer was lost as it was made is found in the list', async () => {
    await calm(p);
    const n = sent.length;
    const before = Object.keys(kept(app)).length;
    await drop(p, '**/api/projects', true);
    await p.locator('#open-projects').click();
    await p.getByRole('button', { name: 'Dự án mới', exact: true }).click();
    await back(p);
    assert.match(await line(p).innerText(), /“Dự án mới” đã vào máy/);
    await p.keyboard.press('Escape');
    assert.deepEqual(sent.slice(n), ['POST projects']);
    assert.equal(Object.keys(kept(app)).length, before + 1);
  });

  /** Puts the project back as a copy with another figure, under `version`, while nobody has it open. */
  const putBack = (pitch, version) => {
    const s = stored();
    s.project.draft.spec.b.pitchX = pitch;
    s.version = version;
    writeFileSync(file, `${JSON.stringify(s, null, 2)}\n`);
  };

  await t.test('another content under the same version is shown and told, not written over', async () => {
    await calm(p);
    await settled(p);
    const { version } = stored();
    await app.kill();
    await lost(p);
    putBack(54, version);
    const before = kept(app);
    await app.again();
    await back(p);
    assert.match(await line(p).innerText(), /đã khác/);
    await eventually(async () => assert.equal(await field(p, 'b.pitchX').inputValue(), '54'));
    assert.deepEqual(kept(app), before);
  });

  await t.test('typed over such a copy, or an older one, both are kept and the user says', async () => {
    for (const [pitch, back_] of [[53, 0], [52, 2]]) {
      await calm(p);
      await settled(p);
      const { version } = stored();
      await app.kill();
      await lost(p);
      await type(p, 'plate.height', '87');
      putBack(pitch, version - back_);
      const before = kept(app);
      await app.again();
      await p.locator('.save.is-conflict').waitFor();
      await back(p);
      assert.match(await line(p).innerText(), new RegExp(back_ ? `phiên bản ${version} → ${version - back_}` : 'mã nội dung [0-9a-f]{12} → [0-9a-f]{12}'));
      await p.waitForTimeout(700);
      assert.deepEqual(kept(app), before);
      assert.equal(await field(p, 'plate.height').inputValue(), '87');
      await p.locator('#save').getByRole('button', { name: 'So sánh…' }).click();
      await p.locator('.apart tr[data-path="b.pitchX"]').waitFor();
      await p.locator('#dialog').getByRole('button', { name: 'Dùng bản mới nhất' }).click();
      await p.locator('.save.is-conflict').waitFor({ state: 'detached' });
      await eventually(async () => assert.equal(await field(p, 'b.pitchX').inputValue(), String(pitch)));
    }
  });

  await t.test('another store at the same address is named, and nothing goes into it', async () => {
    await settled(p);
    await app.kill();
    await app.again('kho-khac');
    await p.locator('#line[data-line="other"]').waitFor();
    assert.match(await line(p).innerText(), /kho khác/);
    assert.ok((await line(p).innerText()).includes(join(app.dir, 'data')), 'the folder to open is named');
    await shot(p, 'mat-lien-lac-3-kho-khac');
    for (const css of ['#keep', '#export']) await shut(p, css);
    await type(p, 'plate.height', '88');
    await p.locator('.save.is-failed').waitFor();
    await p.locator('#open-projects').click();
    for (const name of ['Dự án mới', 'Tạo dự án mẫu', 'Nhân bản', 'Mở tệp JSON…']) {
      assert.equal(await p.locator('#dialog').getByRole('button', { name, exact: true }).isDisabled(), true, name);
    }
    await p.keyboard.press('Escape');
    assert.deepEqual(kept(app, 'kho-khac'), {});
    await app.kill();
    await app.again();
    await back(p);
    await free(p, '#export');
    await p.locator('#save').getByRole('button', { name: 'Thử lại' }).click();
    await p.locator('.save.is-saved').waitFor();
    assert.equal(stored().project.draft.spec.plate.height, 88);
    assert.deepEqual(kept(app, 'kho-khac'), {});
  });

  await t.test('a page that was out of sight as the program changed writes nothing unread either', async () => {
    await settled(p);
    const { version } = stored();
    // Behind another tab it does not hear that the program went.
    await p.evaluate(() => {
      Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
      document.dispatchEvent(new Event('visibilitychange'));
    });
    await app.kill();
    putBack(51, version);
    const before = kept(app);
    await app.again();
    await type(p, 'plate.height', '89');
    await p.locator('.save.is-conflict').waitFor();
    assert.deepEqual(kept(app), before);
    assert.equal(await field(p, 'plate.height').inputValue(), '89');
  });
});

test('a LightDock', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.dock();
  const sent = writes(p);
  const file = join(app.dir, 'data', 'docks', `${await idOf(p)}.json`);
  const stored = () => JSON.parse(readFileSync(file, 'utf8'));

  await t.test('says it, shuts what writes, and gives it free once all is read again', async () => {
    await type(p, 'shell.width', '88');
    await seen(p);
    const before = kept(app);
    await app.kill();
    await lost(p);
    for (const css of ['#apply', '#undo', '#redo', '#keep', '#export', '#trace-file']) await shut(p, css);
    await shot(p, 'mat-lien-lac-4-lightdock');
    await app.again();
    await back(p);
    assert.match(await line(p).innerText(), new RegExp(`phiên bản ${stored().version}\\b.*không đổi`, 's'));
    assert.equal(await field(p, 'shell.width').inputValue(), '88');
    assert.deepEqual(kept(app), before);
    await seen(p);
    await free(p, '#apply');
    await p.locator('#apply').click();
    await eventually(async () => assert.equal(stored().draft.spec.shell.width, 88));
    await seen(p);
  });

  for (const [after, says] of [[true, /đã vào máy/], [false, /chưa vào máy/]]) {
    await t.test(`a change whose answer was lost is looked up: ${after ? 'stored' : 'not stored'}`, async () => {
      const want = after ? 90 : 92;
      await type(p, 'shell.width', String(want));
      await seen(p);
      await free(p, '#apply');
      const n = sent.filter((x) => x === 'POST apply').length;
      await drop(p, '**/apply', after, () => app.kill());
      await p.locator('#apply').click();
      await lost(p);
      assert.match(await line(p).innerText(), /Không rõ .*đã vào máy hay chưa/);
      await app.again();
      await back(p);
      assert.match(await line(p).innerText(), says);
      await seen(p);
      assert.equal(sent.filter((x) => x === 'POST apply').length, n + 1);
      assert.equal(stored().draft.spec.shell.width, 90);
      assert.equal(await field(p, 'shell.width').inputValue(), String(want));
      assert.equal(await p.locator('#apply').isVisible(), !after);
      if (!after) await p.locator('#drop').click();
      await seen(p);
    });
  }

  await t.test('another content under the same version is not written over', async () => {
    const { version } = stored();
    await type(p, 'shell.height', '31');
    await seen(p);
    await app.kill();
    await lost(p);
    const s = stored();
    s.draft.spec.shell.width = 85;
    writeFileSync(file, `${JSON.stringify(s, null, 2)}\n`);
    await app.again();
    await back(p);
    await p.locator('#compare').waitFor();
    assert.match(await line(p).innerText(), /đã khác/);
    assert.equal(await field(p, 'shell.height').inputValue(), '31');
    assert.deepEqual([stored().version, stored().draft.spec.shell.width], [version, 85]);
    await p.locator('#compare').click();
    await p.locator('#dialog').getByRole('button', { name: 'Lấy bản trên máy chủ' }).click();
    await eventually(async () => assert.equal(await field(p, 'shell.width').inputValue(), '85'));
    await seen(p);
  });

  await t.test('another store at the same address is named, and nothing goes into it', async () => {
    await app.kill();
    await app.again('kho-khac');
    await p.locator('#line[data-line="other"]').waitFor();
    for (const css of ['#undo', '#keep', '#export', '#trace-file']) await shut(p, css);
    await p.locator('#open-projects').click();
    for (const name of ['Tạo dự án mới', 'Mở tệp JSON…', 'Đổi tên']) {
      assert.equal(await p.locator('#dialog').getByRole('button', { name, exact: true }).isDisabled(), true, name);
    }
    await p.keyboard.press('Escape');
    assert.deepEqual(kept(app, 'kho-khac'), {});
  });
});

test('a digit', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page({ path: 'digit.html', ready: seen });
  await app.kill();
  await lost(p);
  for (const css of ['#undo', '#redo', '#keep', '#export', '#trace-file']) await shut(p, css);
  await shot(p, 'mat-lien-lac-5-morph');
  await app.again();
  await back(p);
  assert.match(await line(p).innerText(), /không đổi/);
  await free(p, '#keep');
});

test('a folder with nothing in it', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page({ sample: false, ready: (q) => q.locator('#begin-new, #begin-blank').waitFor() });
  await app.kill();
  await lost(p);
  for (const css of ['#begin-blank', '#begin-file', '#begin-sample']) await shut(p, css);
  await app.again('kho-khac');
  await p.locator('#line[data-line="other"]').waitFor();
  await shut(p, '#begin-blank');
  await app.kill();
  await app.again();
  await back(p);
  // Made, though the page never heard: it is opened, and not made twice.
  const sent = writes(p);
  await drop(p, '**/api/projects', true);
  await p.locator('#begin-blank').click();
  await settled(p);
  assert.equal(await p.locator('#project-name').textContent(), 'Dự án mới');
  assert.deepEqual(sent, ['POST projects']);
  assert.equal(Object.keys(kept(app)).length, 1);
});

test('the page of approval', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await app.page();
  const id = await idOf(p);
  const file = join(app.dir, 'data', 'projects', `${id}.json`);
  const stored = () => JSON.parse(readFileSync(file, 'utf8'));
  await type(p, 'b.pitchX', '61');
  await settled(p);
  const context = await app.browser.newContext({ viewport: { width: 1440, height: 1100 } });
  const q = await context.newPage();
  q.setDefaultTimeout(10_000);
  const sent = writes(q);
  await loads(() => q.goto(`${app.url}approve.html#project=${id}`));
  const ready = async () => {
    if (await q.locator('#manual').isVisible()) await q.locator('#manual').check();
    for (const box of await q.locator('input[data-confirm]').all()) await box.check();
  };
  const yes = () => sent.filter((x) => x === 'POST approval').length;

  await t.test('says who else could press, where the button is', async () => {
    assert.match(await q.locator('.say-yes').innerText(), /tài khoản khác/);
    await shot(q, 'duyet-nhieu-tai-khoan');
  });

  await t.test('says that the program is gone and lets nobody press', async () => {
    await ready();
    await free(q, '#approve');
    await app.kill();
    await lost(q);
    for (const css of ['#approve', '#image']) await shut(q, css);
    await shot(q, 'mat-lien-lac-6-duyet');
    await app.again();
    await back(q);
    assert.match(await line(q).innerText(), /không đổi/);
    assert.equal(yes(), 0);
  });

  await t.test('a yes whose answer was lost and that was not stored is told so, and not sent again', async () => {
    await ready();
    await free(q, '#approve');
    await drop(q, '**/approval', false, () => app.kill());
    await q.locator('#approve').click();
    await lost(q);
    assert.match(await line(q).innerText(), /Không rõ .*lần duyệt.* đã vào máy hay chưa/);
    await shut(q, '#approve');
    await app.again();
    await back(q);
    assert.match(await line(q).innerText(), /chưa vào máy/);
    assert.equal(yes(), 1);
    assert.equal(await q.locator('#state').getAttribute('data-state'), 'pending');
  });

  await t.test('figures put back under the same version are not approved unseen', async () => {
    await ready();
    await app.kill();
    await lost(q);
    const s = stored();
    s.project.draft.spec.b.pitchX = 62;
    writeFileSync(file, `${JSON.stringify(s, null, 2)}\n`);
    await app.again();
    await q.locator('#state[data-state="moved"]').waitFor();
    await shut(q, '#approve');
    await q.locator('#reread').click();
    await eventually(async () => assert.equal(await q.locator('[data-figure="b.pitchX"]').getAttribute('data-value'), '62'));
    assert.equal(yes(), 1);
  });

  await t.test('a yes whose answer was lost and that was stored is told of as such', async () => {
    await ready();
    await free(q, '#approve');
    await drop(q, '**/approval', true, () => app.kill());
    await q.locator('#approve').click();
    await lost(q);
    await app.again();
    await back(q);
    assert.match(await line(q).innerText(), /đã vào máy/);
    await q.locator('#state[data-state="approved"]').waitFor();
    assert.equal(yes(), 2);
  });

  await t.test('another store at the same address takes no yes', async () => {
    await app.kill();
    await app.again('kho-khac');
    await q.locator('#line[data-line="other"]').waitFor();
    await shut(q, '#approve');
  });
  await context.close();
});
