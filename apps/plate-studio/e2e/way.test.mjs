// Where the tool of a mechanism goes, on the page of declared models. The wanted way is worked out
// here from the points of the target and s(u) = 10u³ − 15u⁴ + 6u⁵ and never taken from the page. The
// other way is held to the server's own answers, and to be the way of the solids it must leave the
// wanted one where one cam is turned alone. The kernel, the search and the scan are the real ones.

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { ADDED, ALTERED, withAux } from '../../cad3d-mcp/scenario/second-output.mjs';
import { eventually, field, loads, reveal, seen, shot, start, type, unreachable } from './app.mjs';

const TASK = JSON.parse(await readFile(fileURLToPath(new URL('../../parametric/tests/fixtures/round10/two-strokes.target.json', import.meta.url)), 'utf8'));
const SCREENS = [[1280, 800], [1280, 720], [390, 844]];

const smooth = (u) => u ** 3 * (10 - 15 * u + 6 * u * u);
/** Where the tool of `target` is wanted at `a`. */
function wanted(target, a) {
  let [from, start] = [target.start.angle, target.start.at];
  for (const g of target.segments) {
    if (a <= g.to) return start.map((v, k) => v + smooth((a - from) / (g.to - from)) * (g.at[k] - v));
    [from, start] = [g.to, g.at];
  }
  throw new Error(`${a} is past the turn`);
}

const json = async (app, path, body) => {
  const how = body && { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) };
  const r = await fetch(`${app.url}api/${path}`, how);
  assert.ok(r.ok, `${path}: ${r.status} ${await r.clone().text()}`);
  return r.json();
};
const plain = (text) => text.replaceAll('\u00a0', ' ');
const says = async (l) => plain(await l.innerText());
const read = (text) => Number(text.replace('−', '-').replace(',', '.').replace(/[^\d.-]/g, ''));
const figures = (text) => (text.match(/[−-]?\d+(,\d+)?/g) ?? []).map(read);
const clean = async (p) => assert.doesNotMatch(await p.locator('body').innerText(), /undefined|null|NaN|\[object|Infinity/);
const shown = (p, status) => p.locator(`#way-state[data-status="${status}"]`).waitFor({ state: 'attached', timeout: 40_000 });
/** Waits until the pose at `angle` is solved and tried. */
const rested = (p, angle) => eventually(async () => {
  assert.match(await says(p.locator('#motion-now')), new RegExp(`^Đã giải ở đúng ${String(angle).replace('.', ',').replace('+', '\\+')}°.*(giao nhau|của nhau)`));
}, 20_000);
const go = async (p, angle) => {
  await p.locator('#motion-angle').fill(String(angle).replace('.', ','));
  await p.keyboard.press('Enter');
  await rested(p, angle);
};

/** The points of a drawn line, and which of the picture's paths it was. */
const lines = (p, css) => p.locator(`#way-plan svg path${css}`).evaluateAll((all) => all.map((e) => ({ of: e.dataset.segment ?? null, points: [...e.getAttribute('d').matchAll(/[ML](-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])]) })));
/** What the picture makes of a place in mm: the same scale either way, X to the right and Y up. */
function lens(target, drawn) {
  // From the first stroke's ends to the last one's: A lies at the least x, E at the greatest.
  const at = (a, b) => [wanted(target, a), wanted(target, b)];
  const [from, to] = at(30, 210);
  const [p, q] = [drawn[1].points[0], drawn[6].points.at(-1)];
  const k = (q[0] - p[0]) / (to[0] - from[0]);
  return { k, at: ([x, y]) => [p[0] + (x - from[0]) * k, p[1] - (y - from[1]) * k] };
}
const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** A page on `project` that counts what is asked of the way. */
async function open(app, project, o = {}) {
  const asked = [];
  const p = await app.page({
    path: 'icon.svg', sample: false, width: 1280, height: 900, ...o,
    ready: async (q) => {
      q.on('request', (r) => r.url().endsWith('/path') && asked.push(JSON.parse(r.postData())));
      await loads(() => q.goto(`${app.url}model.html${project ? `#project=${project}` : ''}`));
      if (!project) return q.locator('#begin-paste').waitFor();
      await seen(q);
      await shown(q, o.status ?? 'PASS');
    },
  });
  return Object.assign(p, { asked: () => asked.splice(0) });
}

test('where the tool goes beside where it is wanted', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const made = await json(app, 'models/synthesize', { target: TASK, name: 'Hai nét' });
  const p = await open(app, made.id);
  await rested(p, 0);
  const stored = () => json(app, `models/${made.id}`);
  let one = null;

  await t.test('both ways lie in one picture, the wanted one is the closed form and the other the solved one', async () => {
    const asked = p.asked();
    assert.deepEqual(asked.map((b) => [b.contentHash, b.drawn, b.angles]), [[made.contentHash, true, undefined]], 'it is asked for once and whole');
    const due = await lines(p, '.wanted:not(.is-any)');
    const is = await lines(p, '.solved[data-segment]');
    assert.deepEqual(is.map((g) => g.of), TASK.segments.map((g) => g.id));
    assert.equal(due.length, 10);
    const { k, at } = lens(TASK, due);
    assert.ok(k > 20, `${k} pixels a millimetre`);
    const { way } = await json(app, `models/${made.id}/path`, { drawn: true });
    let from = 0;
    let far = 0;
    for (const [n, g] of TASK.segments.entries()) {
      const count = Math.round((g.to - from) * 10) + 1;
      assert.deepEqual([due[n].points.length, is[n].points.length], [count, count], g.id);
      for (let i = 0; i < count; i += 1) {
        const a = from + i / 10;
        assert.ok(apart(due[n].points[i], at(wanted(TASK, Math.min(a, g.to)))) < 0.02, `${g.id} ${a}`);
        const row = way.rows[Math.round(a * 10)];
        assert.ok(Math.abs(row[0] - a) < 1e-9);
        assert.ok(apart(is[n].points[i], at(row.slice(4, 6))) < 0.02, `${g.id} ${a}`);
        far = Math.max(far, apart(row.slice(4, 6), wanted(TASK, Math.min(a, g.to))));
      }
      from = g.to;
    }
    // It keeps to the task and is still not the task itself.
    assert.ok(far > 1e-5 && far < 0.1, `${far}`);
    // Each of the three looks has another colour, in the picture and in the words under it.
    const looks = await p.evaluate(() => ['draw', 'travel', 'lift'].map((l) => ['#way-plan .solved', '.way-legend .solved'].map((c) => getComputedStyle(document.querySelector(`${c}.is-${l}`)).stroke)));
    assert.equal(new Set(looks.map((l) => l[0])).size, 3);
    for (const [a, b] of looks) assert.equal(a, b);
    // The arrows go the way the tool does: along each stroke from its beginning to its end.
    assert.equal(await p.locator('#way-plan .head').count(), 5);
    const heads = await lines(p, '.head.is-draw');
    const strokes = TASK.segments.filter((g) => g.kind === 'draw');
    for (const [n, { points: [tip, l, r] }] of heads.entries()) {
      const g = strokes[n];
      const before = TASK.segments[TASK.segments.indexOf(g) - 1].at;
      const [x, y] = [tip[0] - (l[0] + r[0]) / 2, (l[1] + r[1]) / 2 - tip[1]];
      const [dx, dy] = [g.at[0] - before[0], g.at[1] - before[1]];
      assert.ok((x * dx + y * dy) / (Math.hypot(x, y) * Math.hypot(dx, dy)) > 0.999, g.id);
    }
    assert.equal(await p.locator('#way-plan .other').count(), 0);
    await clean(p);
    await shot(p, 'way-1-mo');
  });

  await t.test('every figure of the proof stands there with its limit, and leads to its angle', async () => {
    const { proof } = await json(app, `models/${made.id}/path`, {});
    const cells = Object.fromEntries(await p.locator('#way-checks tbody tr').evaluateAll((all) => all.map((r) => [r.dataset.check, [...r.querySelectorAll('td.num')].map((c) => c.textContent)])));
    assert.deepEqual(Object.keys(cells).sort(), Object.keys(proof.checks).sort());
    for (const [id, c] of Object.entries(proof.checks)) {
      const [worst, limit] = cells[id].map(read);
      assert.ok(Math.abs(worst - c.worstMm) <= Math.max(6e-5, Math.abs(c.worstMm) * 0.06), `${id}: ${cells[id]} ${c.worstMm}`);
      assert.equal(limit, c.limitMm, id);
    }
    // The table of the task: which way of telling is held to what is this test's own knowledge.
    assert.deepEqual(['xyMax', 'xyRms', 'zMax', 'zDrawing', 'zClear', 'xyLifting', 'closing'].map((id) => proof.checks[id].limitMm), [0.1, 0.05, 0.1, 0.05, 2, 0.05, 0.01]);
    const { angle } = proof.worst.at;
    assert.equal(Number(await p.locator('#way-worst').getAttribute('data-go')), angle);
    await p.locator('#way-worst').click();
    await rested(p, angle);
    const cams = await p.locator('#way-cams tbody tr').evaluateAll((all) => all.map((r) => r.dataset.cam));
    // They are held to their pins, and nobody is to read out of the word that one was seen to roll.
    assert.match(await p.locator('#way-rollers').textContent(), /vật tì tròn lý tưởng.*Chưa mô phỏng nó quay tự do/);
    assert.deepEqual(cams, ['cam_x', 'cam_y', 'cam_z']);
    await shot(p, 'way-2-te-nhat');
  });

  await t.test('the dot is where the tool is at the angle under the hand, in the picture and in words', async () => {
    const { at } = lens(TASK, await lines(p, '.wanted:not(.is-any)'));
    for (const a of [45.6, 71.3, 135, 200.2, 301.7]) {
      await go(p, a);
      const { atAngles: [{ reached }] } = await json(app, `models/${made.id}/path`, { angles: [a], tell: true });
      await eventually(async () => {
        const dot = await p.locator('#way-plan circle.now:not(.is-wanted)').evaluate((c) => [Number(c.getAttribute('cx')), Number(c.getAttribute('cy'))]);
        assert.ok(apart(dot, at(reached)) < 0.02, `${a}: ${dot} ${at(reached)}`);
        const [told, x, y, z] = figures(await says(p.locator('#way-now')));
        assert.equal(told, a);
        [x, y, z].forEach((v, k) => assert.ok(Math.abs(v - reached[k]) <= 5.1e-5, `${a}: ${[x, y, z]} ${reached}`));
      });
    }
    assert.equal(p.asked().length, 0, 'the way is known whole: nothing is asked for again');
  });

  await t.test('one cam turned alone is told at once, by its name, before anything is stored', async () => {
    await type(p, 'parameters.phase_y.value', '10');
    await shown(p, 'FAIL');
    assert.equal(await says(p.locator('#results .lead').first()), 'Đầu công tác không đi đúng mục tiêu');
    assert.match(await says(p.locator('#pending')), /Nếu áp dụng: đầu công tác không đi đúng mục tiêu\./);
    assert.doesNotMatch(await says(p.locator('#pending')), /không thấy chỗ vướng/);
    const problems = await says(p.locator('#way-problems'));
    assert.match(problems, /cam_y/);
    assert.doesNotMatch(problems, /cam_x|cam_z/);
    // The picture shows it: the solved way leaves the wanted one by what the proof says, and lies
    // where the server solves it with the cam turned.
    const due = await lines(p, '.wanted:not(.is-any)');
    const is = await lines(p, '.solved[data-segment]');
    const { k } = lens(TASK, due);
    let far = 0;
    due.forEach((g, n) => g.points.forEach((q, i) => (far = Math.max(far, apart(q, is[n].points[i])))));
    const angle = Number(await p.locator('#way-worst').getAttribute('data-go'));
    const told = read(await p.locator('#way-checks [data-check="xyMax"] td.num').first().textContent());
    assert.ok(Math.abs(far / k - told) < 0.01 && told > 1, `${far / k} ${told}`);
    // Beside it, thin and grey, the way as stored.
    assert.equal(await p.locator('#way-plan .other').count(), 1);
    assert.match(await says(p.locator('#way-apart')), /Cùng một mục tiêu/);
    await p.locator('#way-worst').click();
    await rested(p, angle);
    await shot(p, 'way-3-lech-pha');
    assert.equal((await stored()).version, made.version);
    p.asked();
    await p.locator('#drop').click();
    await shown(p, 'PASS');
    assert.equal(p.asked().length, 0, 'what was known of the stored content is kept');
    assert.equal(await p.locator('#way-problems').count(), 0);
  });

  const sheet = (which) => p.locator(`#approval-state[data-state="${which}"]`);
  const kept = async (name) => {
    await p.locator('#approve:enabled').click({ timeout: 40_000 });
    await sheet('approved').waitFor();
    await p.locator('#go-keep').click();
    await p.locator('#revision-name').fill(name);
    await p.keyboard.press('Enter');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    return stored();
  };

  await t.test('the sheet of approval has the target whole, says who gave it, and both ways', async () => {
    // Between the end of the scan and the sheet as it is then, nobody may read that there was no result.
    let open;
    const free = new Promise((r) => (open = r));
    let sheets = 0;
    await p.route('**/approval/sheet', async (route) => {
      sheets += 1;
      if (sheets === 2) await free;
      await route.continue();
    });
    await p.locator('#open-approval').click();
    await eventually(async () => assert.equal(sheets, 2), 40_000);
    await p.waitForTimeout(200);
    assert.equal(await p.locator('#approval-state').getAttribute('data-state'), 'sweeping', await says(p.locator('#approval-state')));
    open();
    await sheet('pending').waitFor({ timeout: 40_000 });
    await p.unroute('**/approval/sheet');
    const part = p.locator('#approval-target');
    // What nobody drew is among what the yes takes for granted, with the parts it is about.
    const held = await says(p.locator('#approval-assumptions [data-assumption="held_fixed"]'));
    assert.match(held, /gắn cứng.*chưa vẽ và chưa tính\. \(.* – .*\)$/);
    assert.match(await says(p.locator('#approval-assumptions [data-assumption="ideal_return"]').first()), /Có gì đó luôn ép/);
    // Of two that are to touch no gap was found, and none is told.
    const pairs = await p.locator('#approval [data-pair]').evaluateAll((all) => all.map((li) => li.textContent));
    const touching = pairs.filter((text) => text.includes('chạm ở vùng đã khai'));
    assert.deepEqual([pairs.length, touching.length], [91, 10]);
    assert.deepEqual(touching.filter((text) => /hở/.test(text)), []);
    assert.ok(pairs.filter((text) => !touching.includes(text)).every((text) => /hở ít nhất [\d,]*[1-9]/.test(text)), pairs.join('\n'));
    // Sent by a program that said nothing of where it is from.
    assert.equal(await p.locator('#target-source').getAttribute('data-by'), 'unknown');
    assert.match(await says(p.locator('#target-source')), /Chưa rõ ai/);
    const rows = await p.locator('#target-table tbody tr').evaluateAll((all) => all.map((r) => [r.dataset.segment, ...[...r.querySelectorAll('[data-value]')].slice(1).map((c) => c.textContent)]));
    assert.deepEqual(rows.map(([id, to, xy, z]) => [id, read(to), ...xy.split(';').map(read), read(z)]), TASK.segments.map((g) => [g.id, g.to, ...g.at]));
    assert.ok(await part.locator('svg path.solved').count() >= 10);
    assert.ok(await part.locator('[data-check="xyMax"]').count());
    await part.scrollIntoViewIfNeeded();
    await clean(p);
    await shot(p, 'way-4-duyet');
    one = await kept('Hai nét');
    assert.deepEqual(one.revisions.map((r) => [r.id, r.approval.state]), [['R1', 'approved']]);
  });

  await t.test('one point moved by hand: it says that this mechanism does not go there, finds another, and it is the user\'s', async () => {
    await p.locator('[data-choose="target.segments.1"]').click();
    await p.locator('[data-json="target.segments.1"]').click();
    const g = JSON.parse(await p.locator('#json-text').inputValue());
    assert.deepEqual(g.at, [-2, 2, 0]);
    await p.locator('#json-text').fill(JSON.stringify({ ...g, at: [-2, 1.4, 0] }));
    await p.locator('#json-put').click();
    await shown(p, 'FAIL');
    // The old mechanism still goes to the old point, 0.6 mm off.
    const told = read(await p.locator('#way-checks [data-check="xyMax"] td.num').first().textContent());
    assert.ok(told > 0.59 && told < 0.605, `${told}`);
    await p.locator('#way-make').click();
    await p.locator('#make-look').click();
    await p.locator('#make-put').waitFor({ timeout: 40_000 });
    assert.match(await says(p.locator('#way-found')), /Đã xét \d+ phương án, \d+ phương án giữ được mọi giới hạn/);
    assert.equal((await stored()).version, one.version, 'nothing is stored by looking');
    await shot(p, 'way-5-tong-hop-lai');
    await p.locator('#make-put').click();
    await eventually(async () => assert.ok((await stored()).version > one.version));
    await seen(p);
    await shown(p, 'PASS');
    const now = await stored();
    assert.deepEqual(now.draft.model.target.segments[1].at, [-2, 1.4, 0]);
    // The point that was typed is the user's, and the rest of the way is of nobody known as before.
    const typed = Object.entries(now.valueOrigins).filter(([, v]) => v.source.evidence?.kind === 'page');
    assert.deepEqual(typed.map(([k, v]) => [k, v.source.by]), [['target.segments.net_AB.xy', 'user']]);
    assert.equal(now.approval.state, 'stale');
    // R1 is as it was.
    assert.equal(now.revisions[0].contentHash, one.revisions[0].contentHash);
    await p.locator('#open-approval').click();
    await sheet('stale').waitFor({ timeout: 40_000 });
    assert.equal(await says(p.locator('#target-table [data-place="segments.net_AB.xy"]')), 'gõ trên trang');
    assert.equal(await p.locator('#target-table [data-place="segments.net_AB.to"]').getAttribute('data-by'), 'unknown');
    await kept('Dời điểm B');
  });

  await t.test('looked for again without a change it is the same, and that is told and not stored', async () => {
    const { version } = await stored();
    await p.locator('#way-make').click();
    await p.locator('#make-look').click();
    await p.locator('#make-same').waitFor({ timeout: 40_000 });
    await p.keyboard.press('Escape');
    assert.equal((await stored()).version, version);
  });

  await t.test('while another milestone is read to compare with, what was compared before is gone, and shutting it is no fault', async () => {
    let open;
    /** Has the next answer of `what` wait until the function this gives back is called. */
    const hold = async (what) => {
      const free = new Promise((r) => (open = r));
      await p.route(what, async (route) => {
        await free;
        await route.continue().catch(() => {});
      });
      return async () => {
        open();
        await p.unroute(what);
      };
    };
    await p.locator('#open-milestones').click();
    await p.locator('[data-revision="R1"]').getByRole('button', { name: 'So sánh…' }).click();
    await p.locator('#versus').waitFor();
    let release = await hold('**/compare');
    await p.locator('#compare-with').selectOption('R2');
    // It says R2 above, so nothing of the draft may stand below, nor be pressed.
    await p.locator('#comparing').waitFor();
    assert.equal(await p.locator('#versus, #dialog table').count(), 0);
    await release();
    await p.locator('#versus').waitFor();
    assert.equal(await p.locator('#compare-with').inputValue(), 'R2');
    // An answer that does not come is told where it was waited for, and can be asked for again.
    await p.route('**/compare', (route) => route.fulfill({ status: 500, json: { error: { code: 'internal', message: 'Hỏng giữa chừng.' } } }));
    await p.locator('#compare-with').selectOption('');
    await p.locator('#comparing[role="alert"]', { hasText: 'Hỏng giữa chừng.' }).waitFor();
    await p.unroute('**/compare');
    await p.getByRole('button', { name: 'So lại' }).click();
    await p.locator('#versus').waitFor();
    release = await hold('**/look');
    await p.locator('#versus').click();
    await p.keyboard.press('Escape');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    await release();
    await p.waitForTimeout(300);
    assert.equal(await p.locator('#notice.is-bad').count(), 0, await says(p.locator('#notice')));
    assert.equal(await p.locator('#versus-off').count(), 0);
  });

  const beside = async (q) => {
    await q.locator('#open-milestones').click();
    await q.locator('[data-revision="R1"]').getByRole('button', { name: 'So sánh…' }).click();
    await q.locator('#compare-with').selectOption('R2');
    await q.locator('#versus').click();
    await q.locator('#versus-off').waitFor();
    await q.locator('#way-apart').waitFor({ timeout: 40_000 });
  };

  await t.test('R1 and R2 lie beside each other, farthest apart where the point was moved', async () => {
    await beside(p);
    const words = await says(p.locator('#way-apart'));
    assert.match(words, /Hai mục tiêu khác nhau/);
    const [mm] = figures(words);
    assert.ok(Math.abs(mm - 0.6) < 0.005, words);
    const angle = Number(await p.locator('#way-apart [data-go]').getAttribute('data-go'));
    assert.ok(Math.abs(angle - 60) < 2, `${angle}`);
    // The picture has both: at B the one goes to y = 2 and the other to 1.4.
    await p.locator('#side-0').click();
    const first = await lines(p, '.solved[data-segment]');
    const { at } = lens(TASK, await lines(p, '.wanted:not(.is-any)'));
    assert.ok(apart(first[1].points.at(-1), at([-2, 2])) < 0.1);
    const [{ points }] = await lines(p, '.other');
    assert.ok(Math.min(...points.map((q) => apart(q, at([-2, 1.4])))) < 0.1);
    await shot(p, 'way-6-r1-r2');
    await p.locator('#versus-off').click();
    assert.equal(await p.locator('#way-plan .other').count(), 0);
  });

  await t.test('after a cold start all of it is there again, to the last figure', async () => {
    const before = { now: await stored(), checks: await says(p.locator('#way-checks')), svg: await lines(p, '.solved[data-segment]') };
    await app.restart();
    const q = await open(app, made.id);
    const now = await stored();
    assert.deepEqual([now.contentHash, now.version, now.approval.state, now.revisions.map((r) => r.contentHash)], [before.now.contentHash, before.now.version, 'approved', before.now.revisions.map((r) => r.contentHash)]);
    assert.equal(await says(q.locator('#way-checks')), before.checks);
    assert.deepEqual(await lines(q, '.solved[data-segment]'), before.svg);
    await beside(q);
    assert.match(await says(q.locator('#way-apart')), /Hai mục tiêu khác nhau/);
    await q.close();
  });
});

test('a pasted way becomes a project, or is refused with its place', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const p = await open(app, null);
  const count = async () => (await json(app, 'models')).models.length;
  const paste = async (v) => {
    if (!(await p.locator('#new-model').isVisible())) await p.locator('#begin-paste').click();
    await p.locator('#new-model').fill(typeof v === 'string' ? v : JSON.stringify(v));
  };

  await t.test('what is no way is refused with each wrong place, and nothing is left behind', async () => {
    const open_ = structuredClone(TASK);
    open_.segments[9].to = 350;
    await paste(open_);
    assert.equal(await says(p.locator('#new-make')), 'Tổng hợp cơ cấu');
    await p.locator('#new-make').click();
    await p.locator('#way-refused[data-code="invalid_target"] [data-code="target_open"]').waitFor();
    assert.equal(await count(), 0);
  });

  await t.test('what this kind of mechanism cannot do is refused by the segment that asks too much', async () => {
    const fast = structuredClone(TASK);
    // From E back to A within 6° of the turn.
    fast.segments[8].to = 246;
    await paste(fast);
    await p.locator('#way-bounds summary').click();
    await p.locator('#limit-camDiameterMm').fill('90');
    await p.locator('#new-make').click();
    await p.locator('#way-refused[data-code="path_infeasible"]').waitFor({ timeout: 40_000 });
    assert.equal(await p.locator('[role="alert"] #way-refused').count(), 1, 'it is told of');
    assert.equal(await p.locator('[role="alert"] [role="alert"]').count(), 0, 'and told of once');
    const why = await says(p.locator('#way-refused'));
    assert.match(why, /target\.segments\.8/);
    assert.match(why, /không bộ kích thước nào/);
    assert.equal(await count(), 0);
    await clean(p);
    await shot(p, 'way-7-khong-the');
  });

  await t.test('a limit that is no number is told beside its field, before anything is sent', async () => {
    await paste(TASK);
    await p.locator('#limit-camDiameterMm').fill('to');
    await p.locator('#new-make').click();
    await p.locator('#way-bounds .hint.bad:not([hidden])').waitFor();
    assert.equal(await p.evaluate(() => document.activeElement?.id), 'limit-camDiameterMm');
    assert.equal(await count(), 0);
  });

  await t.test('and what it can do is there to be looked at, a draft that nobody approved', async () => {
    await p.locator('#limit-camDiameterMm').fill('90');
    await p.locator('#new-name').fill('Từ trang');
    await p.locator('#new-make').click();
    await p.locator('#dialog').waitFor({ state: 'hidden', timeout: 40_000 });
    await seen(p);
    await shown(p, 'PASS');
    const { models: [m] } = await json(app, 'models');
    const now = await json(app, `models/${m.id}`);
    assert.deepEqual([now.name, now.approval.state, now.revisions.length], ['Từ trang', 'pending', 0]);
    assert.deepEqual(now.draft.model.target.segments.map((g) => g.at), TASK.segments.map((g) => g.at));
  });
});

test('what no angle breaks is told apart from what one does, however near the limit is', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const made = async (clear) => (await json(app, 'models/synthesize', { target: { ...TASK, levels: { ...TASK.levels, clear } }, name: `Mức ${clear}` })).id;
  await t.test('the height of travel is the very level: not proved, and nobody is asked for less', async () => {
    const p = await open(app, await made(2.5), { status: 'INCONCLUSIVE' });
    const one = p.locator('#way-open li');
    assert.equal(await one.count(), 1);
    assert.deepEqual([await one.getAttribute('data-check'), await one.getAttribute('data-stands')], ['zClear', 'unproved']);
    const text = await says(one);
    for (const part of ['Chưa chứng minh được', '2,5 mm', 'đúng bằng', 'Không góc nào đã xét vi phạm', 'Giữ nguyên levels.clear']) assert.ok(text.includes(part), `${part}: ${text}`);
    assert.doesNotMatch(await says(p.locator('#way')), /đặt thấp hơn/);
    await p.locator('#way-segments summary').click();
    const rows = await p.locator('#way-segments tbody tr').evaluateAll((all) => all.map((r) => [r.dataset.segment, r.dataset.stands]));
    assert.deepEqual(rows, TASK.segments.map((g) => [g.id, g.kind === 'travel' ? 'unproved' : 'held']));
    // The farthest off of a segment is where the page says, by the server's own answer there.
    const cell = p.locator('#way-segments [data-segment="net_AB"] td').first();
    const at = Number(await cell.locator('button').getAttribute('data-go'));
    assert.ok(at >= 30 && at <= 60, String(at));
    await cell.locator('button').click();
    await rested(p, at);
    await p.locator('#way-segments').scrollIntoViewIfNeeded();
    await shot(p, 'muc-bang-do-cao');
    await clean(p);
  });
  await t.test('a billionth of a millimetre over it: broken, and both figures are told', async () => {
    const p = await open(app, await made(2.500000001), { status: 'FAIL' });
    const text = await says(p.locator('#way-open li[data-stands="broken"]'));
    for (const part of ['Vi phạm', 'là 2,5 mm', '2,500000001 mm', 'phản ví dụ']) assert.ok(text.includes(part), `${part}: ${text}`);
    const problem = await says(p.locator('#way-problems li').first());
    assert.ok(problem.includes('2,500000001 mm'), problem);
  });
});

test('in either scheme and on every screen the way can be read', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const { id } = await json(app, 'models/synthesize', { target: TASK, name: 'Hai nét' });
  for (const colorScheme of ['light', 'dark']) {
    for (const [width, height] of SCREENS) {
      await t.test(`${colorScheme}, ${width} × ${height}`, async () => {
        const p = await open(app, id, { width, height, context: { colorScheme, reducedMotion: 'reduce' } });
        await go(p, 45.6);
        assert.deepEqual(await unreachable(p), []);
        const fits = () => p.evaluate(() => [document.documentElement.scrollWidth, innerWidth, ...[...document.querySelectorAll('.side, .bar, .tools, .motion, .motion-table, #way, .way-plan, .way-graph, #dialog')].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.id || e.className)]);
        assert.deepEqual(await fits(), [width, width]);
        if (width < 1100) await p.locator('[data-panel="results"]').click();
        for (const part of ['#way-state', '#way-plan', '#way-off-z', '#way-checks', '#way-cams', '#way-make']) {
          await p.locator(part).scrollIntoViewIfNeeded();
          assert.ok(await p.locator(part).isVisible(), part);
        }
        assert.deepEqual(await fits(), [width, width]);
        const least = await contrast(p, '#way *');
        t.diagnostic(`${colorScheme} ${width} × ${height}: least contrast ${least.toFixed(2)}`);
        assert.ok(least >= 4.5);
        // The lines against the ground they lie on: graphics need 3 : 1.
        const ink = await p.evaluate(strokes);
        for (const [what, c] of ink) assert.ok(c >= 3, `${what}: ${c}`);
        const nameless = await p.evaluate(() => [...document.querySelectorAll('#way :is(button, input, select, svg[role])')].filter((e) => e.getClientRects().length && !(e.getAttribute('aria-label') || e.textContent.trim() || e.labels?.length || e.title)).map((e) => e.outerHTML.slice(0, 120)));
        assert.deepEqual(nameless, []);
        await p.locator('#way-plan').evaluate((e) => e.scrollIntoView({ block: 'center' }));
        await shot(p, `way-20-${colorScheme}-${width}x${height}`);
        await p.close();
      });
    }
  }
});

/** What the page itself needs to weigh one colour against another. */
const WEIGH = `
  const rgb = (c) => { const m = /rgba?\\(([^)]+)\\)/.exec(c)?.[1].split(/[ ,/]+/).map(Number); return m && [m[0], m[1], m[2], m[3] ?? 1]; };
  const light = ([r, g, b]) => { const [x, y, z] = [r, g, b].map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4)); return 0.2126 * x + 0.7152 * y + 0.0722 * z; };
  const over = ([r, g, b, a], [x, y, z]) => [r * a + x * (1 - a), g * a + y * (1 - a), b * a + z * (1 - a), 1];
  const ground = (e) => { if (!e) return [255, 255, 255, 1]; const c = rgb(getComputedStyle(e).backgroundColor); return c && c[3] === 1 ? c : c?.[3] ? over(c, ground(e.parentElement)) : ground(e.parentElement); };
  const ratio = (a, b) => { const [x, y] = [light(a), light(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };`;
/** The least contrast of the words under \`css\`, each against the first ground painted behind it. */
const contrast = (p, css) =>
  p.evaluate(`(() => { ${WEIGH}
    let least = 21;
    for (const e of document.querySelectorAll(${JSON.stringify(css)})) {
      if (!e.getClientRects().length || ![...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim()) || e.closest(':disabled, .sr')) continue;
      const back = ground(e);
      const own = getComputedStyle(e);
      least = Math.min(least, ratio(over(rgb(e instanceof SVGElement ? own.fill : own.color), back), back));
    }
    return least;
  })()`);
const strokes = `(() => { ${WEIGH}
  const e = document.querySelector('#way-plan');
  return ['.solved.is-draw', '.solved.is-travel', '.solved.is-lift'].map((c) => [c, ratio(over(rgb(getComputedStyle(e.querySelector(c)).stroke), ground(e)), ground(e))]);
})()`;

test('a mechanism with parts added by hand is not replaced: each is named, and the new one goes into a project of its own', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const { id, draft } = await json(app, 'models/synthesize', { target: TASK, name: 'Có đầu ra phụ' });
  const { proposal } = await json(app, `models/${id}/propose`, { version: 1, model: withAux(draft.model) });
  await json(app, `models/${id}/apply`, { version: 1, proposal: proposal.id });
  const stored = (of = id) => json(app, `models/${of}`);
  const old = await stored();
  const p = await open(app, id);

  // What a word on this way is not a word on stands beside it, and again before the yes.
  await shown(p, 'PASS');
  const beside = p.locator('#way [data-scope]');
  assert.equal(await beside.getAttribute('data-not-judged'), 'aux_cam aux_roller aux_slide');
  assert.match(await says(beside), /3 chi tiết chuyển động không được chấm: Đĩa lệch tâm phụ \(aux_cam\)/);
  assert.match(await says(beside.locator('summary')), /15 khớp chưa kiểm chứng/);
  await beside.locator('summary').click();
  assert.match(await says(beside), /guide_aux.*Ø3 mm/s);
  await shot(p, 'way-scope');
  await p.locator('#review').click();
  const sheet = p.locator('#approval-scope');
  await sheet.waitFor();
  assert.match(await says(sheet), /Con trượt phụ \(aux_slide\)\. Bấm duyệt không làm chúng thành đạt\./);
  assert.match(await says(sheet), /Chưa kiểm chứng.*guide_aux.*turn/s);
  await reveal(p, '#approval-scope');
  await shot(p, 'way-scope-sheet');
  await clean(p);
  await p.keyboard.press('Escape');

  // One point of the way, typed and put into the project first, as anybody would.
  await p.locator('[data-choose="target.segments.1"]').click();
  await p.locator('[data-json="target.segments.1"]').click();
  const g = JSON.parse(await p.locator('#json-text').inputValue());
  await p.locator('#json-text').fill(JSON.stringify({ ...g, at: [-2, 1.4, 0] }));
  await p.locator('#json-put').click();
  await shown(p, 'FAIL');
  await p.locator('#way-make').click();
  await p.locator('#make-look').click();
  await p.locator('#make-lost').waitFor({ timeout: 40_000 });
  const named = await p.locator('#make-lost [data-lost]').evaluateAll((all) => all.map((e) => e.dataset.lost));
  assert.deepEqual(named.toSorted(), [...ADDED, ...ALTERED].toSorted());
  assert.match(await says(p.locator('#make-lost [data-lost="parts.aux_slide"]')), /Con trượt phụ \(aux_slide\)[^]*thêm tay/);
  assert.match(await says(p.locator('#make-lost [data-lost="parts.shaft.features.bar.from"]')), /sửa tay/);
  assert.equal(await p.locator('#make-put').count(), 0, 'nothing offers to replace it');
  await clean(p);
  await shot(p, 'way-lost');
  const same = async () => {
    const now = await stored();
    assert.deepEqual([now.version, now.contentHash, now.draft.model], [old.version, old.contentHash, old.draft.model]);
  };
  await same();

  // What was refused is no longer what is typed once a limit is, so nothing is made of it.
  await p.locator('#way-bounds summary').click();
  await p.locator('#limit-camThicknessMm').fill('8');
  await p.locator('#make-typed').waitFor();
  assert.equal(await p.locator('#make-beside').count(), 0, 'the old answer is still offered');
  await p.locator('#make-look').click();
  await p.locator('#make-lost').waitFor({ timeout: 40_000 });

  // What was typed goes into the new project, so leaving it is no loss.
  p.once('dialog', (d) => d.accept());
  await p.locator('#make-beside-name').fill('Đường mới');
  await p.locator('#make-beside').click();
  await eventually(async () => assert.ok(!(await p.evaluate(() => location.hash)).includes(id)), 40_000);
  await shown(p, 'PASS');
  const { models } = await json(app, 'models');
  const other = models.find((m) => m.id !== id);
  assert.equal(models.length, 2);
  const made = await stored(other.id);
  assert.deepEqual([made.name, made.version, made.approval.state, made.revisions], ['Đường mới', 1, 'pending', []]);
  assert.deepEqual(made.draft.model.target.segments[1].at, [-2, 1.4, 0]);
  assert.equal(made.draft.model.parts.aux_slide, undefined);
  assert.equal(made.draft.model.parts.cam_x.features.disc.to, 8);
  assert.equal(made.valueOrigins['target.segments.net_AB.xy'].source.evidence.kind, 'page');
  assert.match(made.draft.note, /^Tách từ “Có đầu ra phụ”.*19 chỗ.*occurrences\.aux_cam/);
  await clean(p);
  await same();
});
