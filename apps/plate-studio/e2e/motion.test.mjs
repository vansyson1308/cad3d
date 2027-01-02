// How a mechanism moves on the page of declared models. What is drawn is compared with what the
// solver answered, matrix by matrix, and the figures with closed forms worked out here: two slides on
// one shaft stand at R cos a and r sin(a + 30°), and two posts of 1 mm on a radius of 100 mm begin to
// share room where the chord between them is 1 mm. The scan is the server's own, but for the test of a
// slow one, which says so.

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { eventually, field, findings, loads, seen, shot, start, type, unreachable } from './app.mjs';

const fixture = async (name) => JSON.parse(await readFile(fileURLToPath(new URL(`../../parametric/tests/fixtures/${name}.json`, import.meta.url)), 'utf8'));
const SCREENS = [[1280, 800], [1280, 720], [390, 844]];
const rad = Math.PI / 180;

/** The two slides: a scotch yoke on each of two pins, R = 12 at 0° and r = 8 at 30°. */
const slides = (a, R = 12) => ({
  slot_a: [R * Math.cos(a * rad), 0],
  slot_b: [0, 8 * Math.sin((a + 30) * rad)],
  pin_a: [R * Math.cos(a * rad), R * Math.sin(a * rad)],
  pin_b: [8 * Math.cos((a + 30) * rad), 8 * Math.sin((a + 30) * rad)],
});

const json = async (app, path) => (await fetch(`${app.url}api/${path}`)).json();
/** A model of its own at the server, as a program makes one. */
async function make(app, name, model) {
  const r = await fetch(`${app.url}api/models`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name, model }) });
  assert.equal(r.status, 201, await r.clone().text());
  return r.json();
}
/** The same changed by another program: proposed and applied. */
async function change(app, id, set) {
  const send = async (path, body) => (await fetch(`${app.url}api/models/${id}/${path}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })).json();
  const { version } = await json(app, `models/${id}`);
  const { proposal } = await send('propose', { version, set });
  return send('apply', { version, proposal: proposal.id });
}
const plain = (text) => text.replaceAll('\u00a0', ' ');
const says = async (l) => plain(await l.innerText());
const now = (p) => says(p.locator('#motion-now'));
const read = (text) => Number(text.replace('−', '-').replace(',', '.').replace(/[^\d.-]/g, ''));
/** The figures of one watched point as the page tells them. */
const probe = (p, id) => p.locator(`[data-probe="${id}"] .value`).evaluateAll((all) => all.map((c) => c.textContent)).then((all) => all.map(read));
const value = async (p, joint) => read(await p.locator(`[data-joint="${joint}"] .value`).textContent());
const state = async (p, id) => says(p.locator(`[data-state-of="${id}"] dd`));
const close = (have, want, off, what = '') => have.forEach((v, k) => assert.ok(Math.abs(v - want[k]) <= off, `${what} ${have} is not ${want} within ${off}`));
/** Waits until the pose at `angle` is shown, solved and with its solids tried. */
const rested = (p, angle) => eventually(async () => {
  assert.match(await now(p), new RegExp(`^Đã giải ở đúng ${String(angle).replace('.', ',')}°.*(giao nhau|của nhau|thiếu khối)`));
});
const go = async (p, angle, typed = String(angle).replace('.', ',')) => {
  await p.locator('#motion-angle').fill(typed);
  await p.keyboard.press('Enter');
  await rested(p, angle);
};
const clean = async (p) => assert.doesNotMatch(await p.locator('body').innerText(), /undefined|null|NaN|\[object|Infinity/);

/** What the solver's `part` is to the picture: the figures of its place as the card takes them. */
const matrix = ({ rotation: r, origin: t }) => [r[0][0], r[1][0], r[2][0], 0, r[0][1], r[1][1], r[2][1], 0, r[0][2], r[1][2], r[2][2], 0, ...t, 1].map(Math.fround).join();

/**
 * A page on `project` that keeps account of itself: every place a solid was drawn at, every pose the
 * solver answered, and every request but for a GET.
 */
async function open(app, project, o = {}) {
  const asked = [];
  const answered = new Set();
  const p = await app.page({
    path: 'icon.svg', sample: false, width: 1280, height: 800, ...o,
    ready: async (q) => {
      await q.addInitScript(() => {
        window.drawn = new Set();
        const own = WebGL2RenderingContext.prototype;
        const names = new WeakMap();
        const [find, send] = [own.getUniformLocation, own.uniformMatrix4fv];
        own.getUniformLocation = function (program, name) {
          const at = find.call(this, program, name);
          if (at) names.set(at, name);
          return at;
        };
        own.uniformMatrix4fv = function (at, ...rest) {
          if (names.get(at) === 'place') window.drawn.add(Array.from(rest[1], Math.fround).join());
          return send.call(this, at, ...rest);
        };
      });
      q.on('request', (r) => r.method() !== 'GET' && asked.push({ path: new URL(r.url()).pathname, body: r.postData() ? JSON.parse(r.postData()) : null, at: performance.now() }));
      q.on('response', async (r) => {
        if (!r.url().endsWith('/motion/solve') || r.status() !== 200) return;
        const { poses } = await r.json().catch(() => ({ poses: [] }));
        for (const pose of poses) for (const part of pose.parts ?? []) answered.add(matrix(part));
      });
      await loads(() => q.goto(`${app.url}model.html#project=${project}${o.hash ?? ''}`));
      await seen(q);
    },
  });
  /** What was asked of the solver, and what besides, since the last time of asking. */
  const since = () => {
    const all = asked.splice(0);
    return { solves: all.filter((r) => r.path.endsWith('/motion/solve')), others: all.filter((r) => !r.path.includes('/motion/')) };
  };
  /** Whether every place anything was drawn at since is one the solver named, or one of `also`. */
  const drawn = async (also = new Set()) => {
    const all = await p.evaluate(() => [...window.drawn.values()]);
    await p.evaluate(() => window.drawn.clear());
    await p.waitForTimeout(100);
    const known = (m) => answered.has(m) || also.has(m);
    return { count: all.length, strange: all.filter((m) => !known(m)) };
  };
  return Object.assign(p, { since, drawn, answered });
}
/** The places the parts are declared at. */
const placed = (stored) => new Set(stored.evaluation.occurrences.map(matrix));

test('a mechanism on its page', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const made = await make(app, 'Hai con trượt', await fixture('two-slides'));
  const p = await open(app, made.id);
  await rested(p, 0);
  const still = placed(made);

  await t.test('a model that stands still has none of this, and asks for none', async () => {
    const q = await open(app, (await make(app, 'Giá đỡ', await fixture('stand-r1'))).id);
    await q.waitForTimeout(300);
    assert.ok(await q.locator('#motion').isHidden());
    assert.equal(await q.locator('#motion-figures, #scan').count(), 0);
    assert.ok(await q.locator('[data-group="motion"]').isHidden());
    assert.equal(await says(q.locator('#still')), 'Cụm tĩnh: chỉ có vị trí đặt, chưa kiểm chuyển động.');
    assert.match(await says(q.locator('#whole')), /^Cả cụm: /);
    assert.equal(q.since().solves.length, 0);
    await q.close();
  });

  await t.test('it opens where the parts are placed, with every pose asked for once and this one tried', async () => {
    const { solves } = p.since();
    const of = { version: made.version, contentHash: made.contentHash };
    for (const { body } of solves) assert.deepEqual({ version: body.version, contentHash: body.contentHash }, of);
    const ranges = solves.filter((r) => r.body.range);
    assert.deepEqual(ranges.map((r) => r.body.range), [{ from: 0, to: 360, step: 1 }]);
    assert.deepEqual(solves.filter((r) => r.body.geometry).map((r) => r.body.angles), [[0]]);
    const { slot_a: [x], slot_b: [, y] } = slides(0);
    close(await probe(p, 'slot_a'), [x, 0, 8.4], 5.1e-5);
    close(await probe(p, 'slot_b'), [0, y, 15.8], 5.1e-5);
    assert.deepEqual(await Promise.all(['kinematicSolved', 'geometryVerified', 'pathCoverage', 'commandSource', 'physicallyMeasured'].map((s) => state(p, s))),
      ['đã giải ở góc này', 'không khối nào giao nhau', 'chưa quét', 'góc đặt trên trang này, không phải lệnh của firmware', 'chưa']);
    assert.match(await says(p.locator('#still')), /ở vị trí đặt, trục dẫn ở 0°/);
    assert.doesNotMatch(await says(p.locator('#results')), /an toàn|chắc chắn|đủ bền/);
    await clean(p);
    await shot(p, 'motion-1-mo');
  });

  await t.test('an angle typed with a comma or a point is asked for as it is, and the figures are its own', async () => {
    for (const [angle, typed] of [[37.43, '37,43'], [200.5, '200.5'], [359.9, '359,9°'], [90, '90']]) {
      p.since();
      await go(p, angle, typed);
      const { solves, others } = p.since();
      assert.deepEqual(others, []);
      assert.ok(solves.every((r) => r.body.angles.length === 1 && r.body.angles[0] === angle && r.body.contentHash === made.contentHash), typed);
      assert.equal(solves.filter((r) => r.body.geometry).length, 1, typed);
      for (const [name, at] of Object.entries(slides(angle))) close((await probe(p, name)).slice(0, 2), at, 5.1e-5, `${name} at ${angle}`);
      // The slot of A is crossed by its pin at R sin a, that of B at r cos(a + 30°), seen from its own end.
      close([await value(p, 'pin_a'), Math.abs(await value(p, 'pin_b'))], [12 * Math.sin(angle * rad), Math.abs(8 * Math.cos((angle + 30) * rad))], 5.1e-5);
      close([read(await p.locator('#shown-seconds').textContent())], [angle / 60], 5.1e-5);
      assert.equal(await p.locator('#motion-shown').textContent(), `ở ${String(angle).replace('.', ',')}°`);
    }
    const { strange } = await p.drawn(still);
    assert.deepEqual(strange, []);
  });

  await t.test('what is no angle, or not on its way, is refused in words and moves nothing', async () => {
    p.since();
    for (const [typed, why] of [['400', /Khớp dẫn chỉ đi từ 0° tới 360°\./], ['1,234', /có thể là 1234 hoặc 1,234/], ['ba', /không phải là một số/]]) {
      await p.locator('#motion-angle').fill(typed);
      await p.keyboard.press('Enter');
      assert.match(await says(p.locator('#motion-why')), why);
      assert.equal(await p.locator('#motion-angle').getAttribute('aria-invalid'), 'true');
    }
    assert.match(await now(p), /^Đã giải ở đúng 90°/);
    assert.deepEqual(p.since().solves, []);
    await p.locator('#motion-angle').press('Tab');
    assert.equal(await p.locator('#motion-angle').inputValue(), '90');
    assert.ok(await p.locator('#motion-why').isHidden());
  });

  await t.test('it goes step by step, by the buttons and by the keyboard, and says so in words', async () => {
    await p.locator('#motion-more').click();
    await rested(p, 91);
    await p.locator('#motion-step').selectOption('0.5');
    await p.locator('#motion-less').click();
    await rested(p, 90.5);
    await p.locator('#motion-step').selectOption('15');
    await p.locator('#motion-at').focus();
    await p.keyboard.press('ArrowRight');
    await rested(p, 105.5);
    await p.keyboard.press('ArrowDown');
    await rested(p, 90.5);
    assert.equal(await p.locator('#motion-at').getAttribute('aria-valuetext'), '90,5 độ, 1,51 giây, đã giải, trong giới hạn, không khối nào giao nhau');
    await p.keyboard.press('End');
    await rested(p, 360);
    assert.ok(await p.locator('#motion-more').isDisabled());
    await p.keyboard.press('Home');
    await rested(p, 0);
    await p.locator('#motion-step').selectOption('1');
  });

  await t.test('it plays through solved poses only, forward and back, and asks anew where it stops', async () => {
    // Two seconds of way or more to either end, so that a slow machine has looked eight times before it rests there.
    await go(p, 120);
    await p.drawn(still);
    p.since();
    for (const [button, way] of [['#motion-play', 1], ['#motion-back', -1]]) {
      const from = read(await p.locator('#motion-shown').textContent());
      const begun = performance.now();
      await p.locator(button).click();
      assert.equal(await p.locator(button).getAttribute('aria-pressed'), 'true');
      const angles = [];
      for (let k = 0; k < 8; k += 1) {
        await p.waitForTimeout(90);
        // What the page tells at one moment belongs to one and the same solved pose.
        const at = await p.evaluate(() => ({ said: document.getElementById('motion-now').textContent, angle: document.getElementById('motion-shown').textContent, x: document.querySelector('[data-probe="slot_a"] .value').textContent, y: document.querySelectorAll('[data-probe="slot_b"] .value')[1].textContent }));
        const angle = read(at.angle);
        assert.equal(angle, Math.round(angle));
        assert.ok(plain(at.said).includes(`tư thế đã giải ở ${angle}°`), at.said);
        close([read(at.x), read(at.y)], [slides(angle).slot_a[0], slides(angle).slot_b[1]], 5.1e-5, `at ${angle}`);
        angles.push(angle);
      }
      const { solves, others } = p.since();
      assert.deepEqual([solves.length, others.length], [0, 0], 'nothing is asked while it plays');
      assert.ok(angles.every((a, k) => k === 0 || way * (a - angles[k - 1]) >= 0) && angles.at(-1) !== angles[0], `${angles}`);
      const passed = (performance.now() - begun) / 1000;
      const gone = way * (angles.at(-1) - from);
      t.diagnostic(`${way > 0 ? 'forward' : 'back'}: ${gone}° in ${passed.toFixed(2)} s at 60°/s, over ${angles.join(' ')}`);
      assert.ok(gone > 5 && gone <= 60 * passed + 1, `${gone}° in ${passed} s`);
      await p.locator('#motion-stop').click();
      await eventually(async () => assert.match(await now(p), /^Đã giải ở đúng .*giao nhau$/));
      const at = read(await p.locator('#motion-shown').textContent());
      const last = p.since().solves;
      assert.deepEqual(last.map((r) => [r.body.angles, r.body.geometry]), [[[at], true]]);
    }
    const { count, strange } = await p.drawn();
    t.diagnostic(`${count} places drawn, every one the solver's`);
    assert.ok(count > 40, `${count} places drawn`);
    assert.deepEqual(strange, []);
    // At its end it rests by itself, and goes again from the other one.
    await go(p, 355);
    await p.locator('#motion-play').click();
    await rested(p, 360);
    assert.equal(await p.locator('#motion-play').getAttribute('aria-pressed'), 'false');
    await p.locator('#motion-play').click();
    await eventually(async () => assert.match(await now(p), /^Đang chạy thuận • tư thế đã giải ở [1-9]\d?°/));
    await p.locator('#motion-stop').click();
  });

  await t.test('dragged, it asks now and then, shows only what is solved, and ends on the angle let go at', async () => {
    await go(p, 0);
    await p.drawn(still);
    p.since();
    const { x, y, width, height } = await p.locator('#motion-at').boundingBox();
    await p.mouse.move(x + 8, y + height / 2);
    await p.mouse.down();
    const begun = performance.now();
    for (let k = 1; k <= 60; k += 1) {
      await p.mouse.move(x + 8 + (k / 60) * (width * 0.6), y + height / 2);
      await p.waitForTimeout(8);
    }
    const passed = performance.now() - begun;
    const during = p.since();
    await p.mouse.up();
    await eventually(async () => assert.match(await now(p), /^Đã giải ở đúng .*giao nhau$/));
    const after = p.since();
    t.diagnostic(`${during.solves.length} questions in ${Math.round(passed)} ms over 60 moves, then ${after.solves.length}`);
    assert.ok(during.solves.length <= passed / 60 + 2, `${during.solves.length} in ${passed} ms`);
    assert.ok(during.solves.every((r) => !r.body.geometry));
    assert.deepEqual([...during.others, ...after.others], []);
    const angle = Number(await p.locator('#motion-at').inputValue());
    assert.deepEqual(after.solves.at(-1).body.angles, [read(await p.locator('#motion-shown').textContent())]);
    assert.equal(after.solves.at(-1).body.geometry, true);
    close([after.solves.at(-1).body.angles[0]], [angle], 0.051);
    close((await probe(p, 'slot_a')).slice(0, 1), [12 * Math.cos(after.solves.at(-1).body.angles[0] * rad)], 5.1e-5);
    const { strange } = await p.drawn(still);
    assert.deepEqual(strange, []);
  });

  await t.test('an answer that comes late, or of another content, is not shown', async () => {
    await go(p, 0);
    await p.drawn(still);
    let free = null;
    const gate = new Promise((r) => (free = r));
    let held = 0;
    await p.route('**/motion/solve', async (route) => {
      const { angles } = route.request().postDataJSON();
      if (angles?.[0] === 50.25) {
        held += 1;
        const answer = await route.fetch();
        await gate;
        return route.fulfill({ response: answer }).catch(() => {});
      }
      if (angles?.[0] === 61.5) {
        const answer = await route.fetch();
        const body = await answer.json();
        return route.fulfill({ response: answer, json: { ...body, contentHash: '0'.repeat(64) } });
      }
      return route.continue();
    });
    await p.locator('#motion-angle').fill('50,25');
    await p.keyboard.press('Enter');
    await eventually(async () => assert.ok(held > 0));
    // Until it comes the nearest solved pose is there, under its own name.
    assert.match(await now(p), /^Đang tới 50,25° • hình là tư thế đã giải ở 50°/);
    await go(p, 80.75);
    free();
    await p.waitForTimeout(250);
    assert.match(await now(p), /^Đã giải ở đúng 80,75°/);
    close((await probe(p, 'slot_a')).slice(0, 1), [12 * Math.cos(80.75 * rad)], 5.1e-5);
    // One that says it is of another content is let go too.
    await p.locator('#motion-angle').fill('61,5');
    await p.keyboard.press('Enter');
    await p.waitForTimeout(400);
    assert.match(await now(p), /hình là tư thế đã giải ở 6[12]°/);
    assert.doesNotMatch(await now(p), /^Đã giải/);
    await p.unroute('**/motion/solve');
    await go(p, 0);
  });

  await t.test('all of that wrote nothing', async () => {
    const stored = await json(app, `models/${made.id}`);
    assert.deepEqual([stored.version, stored.contentHash, stored.log.length, stored.approval.state, stored.revisions.length], [made.version, made.contentHash, made.log.length, 'pending', 0]);
    assert.equal(await p.locator('#pending').isVisible(), false);
  });

  await t.test('what is chosen is picked out with its joints, on the picture, in the tree and in the figures', async () => {
    await p.locator('#inputs [data-choose="occurrences.shaft"]').click();
    assert.deepEqual(await p.locator('#inputs [data-held="shaft"] .link').allTextContents(), ['bearing', 'pin_a', 'pin_b']);
    assert.deepEqual(await p.locator('.joints .is-chosen').evaluateAll((all) => [...new Set(all.map((g) => g.dataset.joint))]), ['bearing', 'pin_a', 'pin_b']);
    assert.deepEqual(await p.locator('#motion-joints tr.on').evaluateAll((all) => all.map((r) => r.dataset.joint)), ['bearing', 'pin_a', 'pin_b']);
    await p.locator('#inputs [data-held="shaft"] .link', { hasText: 'pin_b' }).click();
    const row = p.locator('#tree-motion [data-key="motion.joints.pin_b"]');
    assert.match(await says(row), /chốt trong rãnh[\s\S]*Rãnh ở\s*slide_b[\s\S]*Chốt ở\s*shaft/);
    assert.equal(await p.locator('#picked strong').textContent(), 'shaft, slide_b');
    assert.equal(await p.locator('#motion-joints tr.on').getAttribute('data-joint'), 'pin_b');
    await shot(p, 'motion-2-chon');
  });

  await t.test('axes, slots and points stand where the solver puts them, and can be put away', async () => {
    await p.locator('#look-top').click();
    const spots = () => p.evaluate(() => {
      const one = (id) => {
        const c = document.querySelector(`.joints .is-probe[data-joint="${id}"] circle`);
        return [Number(c.getAttribute('cx')), Number(c.getAttribute('cy'))];
      };
      const line = document.querySelector('.joints .is-pin_in_slot[data-joint="pin_a"] .way').getAttribute('d').match(/-?[\d.]+/g).map(Number);
      return { slot_a: one('slot_a'), slot_b: one('slot_b'), pin_a: one('pin_a'), pin_b: one('pin_b'), line };
    });
    await go(p, 0);
    const first = await spots();
    // Seen from above, X runs right and Y up; one scale has to do for all of them, at every angle.
    const k = (first.pin_a[0] - first.slot_b[0]) / 12;
    const [ox, oy] = [first.slot_b[0], first.pin_a[1]];
    assert.ok(k > 3);
    for (const angle of [0, 90, 215]) {
      await go(p, angle);
      const at = await spots();
      for (const [name, [x, y]] of Object.entries(slides(angle))) close(at[name], [ox + k * x, oy - k * y], 0.2, `${name} at ${angle}`);
      // The middle line of slot A goes as far as is declared, 15 mm to each side of it, along Y.
      const x = ox + k * 12 * Math.cos(angle * rad);
      close([at.line[0], at.line[2]], [x, x], 0.2);
      close([Math.abs(at.line[3] - at.line[1])], [30 * k], 0.2);
    }
    assert.deepEqual(await p.locator('.joints .is-revolute').evaluateAll((all) => all.map((g) => g.dataset.joint)), ['bearing']);
    assert.deepEqual(await p.locator('.joints .is-prismatic').evaluateAll((all) => [...new Set(all.map((g) => g.dataset.joint))]), ['guide_a', 'guide_b']);
    const names = await p.locator('.joint-tag').allTextContents();
    for (const name of ['Tâm rãnh A', 'Tâm rãnh B', 'Tâm chốt A', 'Tâm chốt B', 'bearing']) assert.ok(names.includes(name), `${name} in ${names}`);
    const boxes = await p.locator('.joint-tag').evaluateAll((all) => all.map((e) => e.getBoundingClientRect()).map((b) => [b.left, b.top, b.right, b.bottom]));
    for (const [i, a] of boxes.entries()) for (const b of boxes.slice(i + 1)) assert.ok(a[2] <= b[0] + 1 || b[2] <= a[0] + 1 || a[3] <= b[1] + 1 || b[3] <= a[1] + 1, `${a} on ${b}`);
    await shot(p, 'motion-3-tren');
    await p.locator('#motion-marks').uncheck();
    assert.equal(await p.locator('.joints, .joint-tag').count(), 0);
    await p.locator('#motion-marks').check();
    assert.equal(await p.locator('.joints .is-probe').count(), 4);
    await p.locator('#look-iso').click();
  });

  await t.test('where a contact is declared, its region is drawn where the solver puts its part', async () => {
    const model = await fixture('two-slides');
    // The end of the pin of A in its slot, declared on the shaft: about (12, 0), from 5,3 to 8,3 up.
    model.motion.contacts = { side: { title: 'Mặt chốt A', between: ['shaft', 'slide_a'], region: { on: 'shaft', origin: [{ mm: 12 }, 0, 0], radius: { mm: 3.2 }, from: { mm: 5.3 }, to: { mm: 8.3 } } } };
    const { id } = await make(app, 'Có vùng tiếp xúc', model);
    const q = await open(app, id);
    await q.locator('#look-top').click();
    await go(q, 90);
    // Seen from above the ring is a circle round the centre of the pin.
    const [ring, pin] = await q.evaluate(() => {
      const all = [...document.querySelectorAll('.joints .is-contact[data-joint="side"] .edge, .joints .is-contact[data-joint="side"] .way')].flatMap((e) => e.getAttribute('d').match(/-?[\d.]+ -?[\d.]+/g).map((d) => d.split(' ').map(Number)));
      const c = document.querySelector('.joints .is-probe[data-joint="pin_a"] circle');
      const [x, y] = [0, 1].map((i) => all.map((v) => v[i]));
      return [[(Math.min(...x) + Math.max(...x)) / 2, (Math.min(...y) + Math.max(...y)) / 2], [Number(c.getAttribute('cx')), Number(c.getAttribute('cy'))]];
    });
    close(ring, pin, 1.5);
    await q.locator('#tree-motion [data-choose="motion.contacts.side"]').click();
    assert.match(await says(q.locator('#tree-motion [data-key="motion.contacts.side"]')), /Mặt chốt A[\s\S]*shaft – slide_a/);
    assert.ok(await q.locator('.joints .is-contact.is-chosen').count() > 0);
    await shot(q, 'motion-3-vung');
    await q.close();
  });

  await t.test('a section says that it is of the place the parts are put at', async () => {
    await p.locator('#cut-axis').selectOption('y');
    await p.locator('#section figcaption').waitFor();
    assert.match(await says(p.locator('#section figcaption')), /ở vị trí đặt, kernel cắt thật/);
    await p.locator('#cut-off').click();
  });

  await t.test('the address holds the angle, and opens there again', async () => {
    await go(p, 123.45);
    await eventually(async () => assert.match(p.url(), /angle=123\.45/));
    const q = await open(app, made.id, { hash: '&angle=123.45' });
    await rested(q, 123.45);
    close((await probe(q, 'slot_a')).slice(0, 1), [12 * Math.cos(123.45 * rad)], 5.1e-5);
    await q.close();
    await p.locator('#motion-home').click();
    await rested(p, 0);
    await eventually(async () => assert.doesNotMatch(p.url(), /angle=/));
  });
});

test('a mechanism that is changed', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const made = await make(app, 'Hai con trượt', await fixture('two-slides'));
  const p = await open(app, made.id);
  await rested(p, 0);
  const stored = () => json(app, `models/${made.id}`);

  await t.test('changed by another program, its old poses are gone at once, and a late one stays away', async () => {
    await go(p, 45);
    await p.route('**/motion/solve', async (route) => {
      const { contentHash } = route.request().postDataJSON();
      const answer = await route.fetch();
      // What is of the old content comes well after the new one is there.
      if (contentHash === made.contentHash) await new Promise((r) => setTimeout(r, 1500));
      return route.fulfill({ response: answer }).catch(() => {});
    });
    await p.locator('#motion-angle').fill('60,5');
    await p.keyboard.press('Enter');
    await change(app, made.id, { 'parameters.RA.value': 11 });
    await eventually(async () => close((await probe(p, 'slot_a')).slice(0, 1), [11 * Math.cos(60.5 * rad)], 5.1e-5));
    await rested(p, 60.5);
    await p.waitForTimeout(1600);
    close((await probe(p, 'slot_a')).slice(0, 1), [11 * Math.cos(60.5 * rad)], 5.1e-5);
    await p.unroute('**/motion/solve');
  });

  await t.test('a figure typed on the page is seen moving before it is stored', async () => {
    const before = await stored();
    p.since();
    await type(p, 'parameters.RA.value', '10');
    await p.locator('#side-1').waitFor();
    await eventually(async () => close((await probe(p, 'slot_a')).slice(0, 1), [10 * Math.cos(60.5 * rad)], 5.1e-5));
    const { solves } = p.since();
    assert.ok(solves.at(-1).body.proposal, 'asked of the proposal');
    assert.match(await says(p.locator('#scan-body')), /Quét chạy trên bản đã lưu/);
    assert.ok(await p.locator('#scan-start').isDisabled());
    await p.locator('#side-0').click();
    await eventually(async () => close((await probe(p, 'slot_a')).slice(0, 1), [11 * Math.cos(60.5 * rad)], 5.1e-5));
    await p.locator('#drop').click();
    assert.equal((await stored()).version, before.version);
  });

  await t.test('the bounds of a joint are typed in the tree, looked at, and stored only when applied', async () => {
    await p.locator('#tree-motion [data-choose="motion.joints.guide_a"]').click();
    const row = p.locator('#tree-motion [data-key="motion.joints.guide_a"]');
    // How far it goes is of the content that was looked at last: until this one was, it is pale.
    const pale = row.locator('dd.stale', { hasText: 'mm (ở 180°)' });
    await type(p, 'parameters.RA.value', '10');
    await p.locator('#side-1').waitFor();
    await seen(p);
    assert.match(await says(row), /Đi từ\s*−10 mm \(ở 180°\)\s*tới 10 mm \(ở 0°\)/);
    assert.equal(await pale.count(), 0);
    let open;
    const free = new Promise((r) => (open = r));
    await p.route('**/look', async (route) => {
      await free;
      await route.continue().catch(() => {});
    });
    await p.locator('#drop').click();
    await pale.waitFor();
    open();
    await p.unroute('**/look');
    await seen(p);
    assert.match(await says(row), /Đi từ\s*−11 mm \(ở 180°\)\s*tới 11 mm \(ở 0°\)/);
    assert.equal(await pale.count(), 0);
    const before = await stored();
    await type(p, 'motion.joints.guide_a.max', '10,5');
    await findings(p).first().waitFor();
    assert.match(await says(findings(p).first()), /Khớp guide_a: đi quá giới hạn đã khai/);
    assert.equal((await stored()).version, before.version);
    assert.match(await says(p.locator('.headline')), /Cơ cấu chưa đúng như khai: 1 lỗi/);
    assert.match(await says(row), /đang lưu 14,5 mm/);
    // Every solid is made: it is the joint that is not as declared.
    assert.match(await says(p.locator('#difference [data-change="Trạng thái"]')), /dựng được\s+có chỗ chưa đạt/);
    // At 0° the slide is at 11 mm, half a millimetre past what is declared now.
    await findings(p).first().locator('button').first().click();
    await p.locator('#results [data-go="0"]').click();
    await rested(p, 0);
    assert.match(await says(p.locator('#shown-limits')), /vượt: guide_a quá 0,5000 mm/);
    assert.match(await now(p), /có khớp vượt giới hạn đã khai/);
    await shot(p, 'motion-4-vuot');
    await type(p, 'motion.joints.guide_a.max', '12');
    await p.locator('#apply:enabled').click();
    await eventually(async () => assert.equal((await stored()).draft.model.motion.joints.guide_a.max, 12));
    assert.equal((await stored()).version, before.version + 1);
    await seen(p);
  });

  await t.test('a bound taken out is gone, a formula stays one until it is changed as JSON', async () => {
    await type(p, 'motion.joints.guide_a.max', '');
    await p.locator('#apply:enabled').click();
    await eventually(async () => assert.equal('max' in (await stored()).draft.model.motion.joints.guide_a, false));
    await seen(p);
    assert.match(await says(p.locator('[data-joint="guide_a"]').last()), /từ −14,5 mm/);
    await p.locator('#tree-motion [data-choose="motion.joints.pin_b"]').click();
    const row = p.locator('#tree-motion [data-key="motion.joints.pin_b"]');
    assert.match(await says(row), /Cao nhất\s*= slot/);
    assert.equal(await field(p, 'motion.joints.pin_b.max').count(), 0);
    await row.locator('[data-json]').click();
    await p.locator('#json-text').fill(JSON.stringify({ ...(await stored()).draft.model.motion.joints.pin_b, max: 14 }));
    await p.locator('#json-put').click();
    await field(p, 'motion.joints.pin_b.max').waitFor();
    // Typed into what was put as JSON and is not stored yet, it goes with it.
    await type(p, 'motion.joints.pin_b.max', '13');
    await p.locator('#apply:enabled').click();
    await eventually(async () => assert.equal((await stored()).draft.model.motion.joints.pin_b.max, 13));
    await seen(p);
  });

  await t.test('a narrower way of the driver takes the slider along', async () => {
    await go(p, 200);
    await p.locator('#tree-motion [data-choose="motion.driver"]').click();
    await type(p, 'motion.driver.to', '120');
    await eventually(async () => assert.equal(await p.locator('#motion-at').getAttribute('max'), '120'));
    await rested(p, 120);
    await type(p, 'motion.driver.to', '360');
    await eventually(async () => assert.equal(await p.locator('#motion-at').getAttribute('max'), '360'));
    assert.equal(await p.locator('#pending').isVisible(), false);
  });
});

test('where it goes wrong it is led to', async (t) => {
  const app = await start();
  t.after(() => app.stop());

  await t.test('two that share room at an angle are named there, and only there', async () => {
    const { id } = await make(app, 'Trụ giữa đường', await fixture('post-between'));
    const p = await open(app, id);
    await rested(p, 0);
    // No speed is declared: there are no seconds, and the pace is for the eye.
    assert.ok(await p.locator('#shown-seconds').isHidden());
    assert.match(await says(p.locator('#motion-speed')), /1°\/s, chỉ để xem/);
    assert.equal(await state(p, 'geometryVerified'), 'không khối nào giao nhau');
    // The posts begin to share room 2 asin(1 / 200) before they stand in one another at 2,5°.
    const edge = 2.5 - (2 * Math.asin(1 / 200)) / rad;
    await go(p, 1.92);
    assert.ok(1.92 < edge && edge < 1.94);
    assert.match(await now(p), /không khối nào giao nhau/);
    await go(p, 1.94);
    assert.match(await now(p), /1 cặp chiếm chỗ của nhau/);
    await go(p, 2.5);
    // Two posts Ø1 one in the other over 5 mm: 5π/4 mm³.
    assert.match(await says(p.locator('#motion-pairs')), /arm – post[\s\S]*3,93 mm³/);
    assert.ok(Math.abs(3.93 - (5 * Math.PI) / 4) < 0.005);
    assert.equal(await state(p, 'geometryVerified'), '1 cặp chiếm chỗ của nhau');
    assert.equal(await says(p.locator('.solid-labels .value')), 'arm – post');
    assert.ok(await p.locator('.joints .is-clash').count() === 1);
    // What was found where the parts are placed still says that.
    assert.match(await says(p.locator('.headline')), /không khối nào giao nhau[\s\S]*ở vị trí đặt/);
    await shot(p, 'motion-5-giao');
    await p.locator('#motion-home').click();
    await rested(p, 0);
    assert.equal(await p.locator('.joints .is-clash, .solid-labels .value').count(), 0);
    await p.close();
  });

  await t.test('a way that ends has its angle, and nothing is drawn past it', async () => {
    const model = await fixture('crank-rod-slide');
    // A rod of 33 on a crank of 30 with the way 10 beside: it ends where 30 sin a = 10 − 33.
    model.parameters.r = { ...model.parameters.r, value: 30, max: 60 };
    delete model.parameters.l.min;
    model.parameters.l.value = 33;
    model.parameters.e.value = 10;
    const end = 180 + Math.asin(23 / 30) / rad;
    const made = await make(app, 'Thanh truyền ngắn', model);
    const p = await open(app, made.id);
    await rested(p, 30);
    const one = findings(p).first();
    assert.match(await says(one), /Khớp dẫn: không với tới được ở 230,06°/);
    await one.locator('button').first().click();
    assert.equal(await p.locator('#tree-motion .on').getAttribute('data-key'), 'motion.driver');
    const last = p.locator('#results [data-go]', { hasText: 'góc cuối còn tư thế' });
    const at = Number(await last.getAttribute('data-go'));
    assert.ok(at <= end && end - at < 1e-3, `${at} is not just before ${end}`);
    await last.click();
    await eventually(async () => assert.match(await now(p), /^Đã giải ở đúng 230,055\d°/));
    // What turns there are the crank and what it turns in: those are picked out.
    assert.equal(await p.locator('#picked strong').textContent(), 'bed, crank');
    // Past it the solver has no pose: that is told, and what is seen keeps the name of its own angle.
    const before = await p.locator('#motion-shown').textContent();
    await p.locator('#motion-angle').fill('260');
    await p.keyboard.press('Enter');
    await eventually(async () => assert.match(await now(p), /^Không có tư thế ở 260°: .* Hình là tư thế đã giải ở 230,055\d°\.$/));
    assert.equal(await p.locator('#motion-shown').textContent(), before);
    assert.match(await state(p, 'kinematicSolved'), /không giải được ở 260°/);
    await shot(p, 'motion-6-het-duong');
    // Played towards it, it stops on the last solved pose of its steps.
    // So it does where the frames come late and each goes on by several poses.
    for (const late of [0, 70, 95]) {
      await p.evaluate((ms) => {
        window.frames_ ??= window.requestAnimationFrame;
        window.requestAnimationFrame = ms ? (f) => setTimeout(() => f(performance.now()), ms) : window.frames_;
      }, late);
      for (const from of [224, 223, 222]) {
        await go(p, from);
        await p.locator('#motion-play').click();
        await eventually(async () => assert.match(await now(p), /^Dừng ở /));
        assert.match(await now(p), /^Dừng ở 230°: sau góc này không còn tư thế\./, `${late} ms, from ${from}°`);
      }
    }
    await p.evaluate(() => (window.requestAnimationFrame = window.frames_));
    const { count, strange } = await p.drawn(placed(made));
    assert.ok(count > 5);
    assert.deepEqual(strange, []);
    await clean(p);
    await p.close();
  });

  await t.test('joints that leave a part loose are told at their place, with no pose made up', async () => {
    const model = await fixture('two-slides');
    delete model.motion.joints.guide_b;
    const made = await make(app, 'Thiếu dẫn hướng', model);
    const p = await open(app, made.id);
    await eventually(async () => assert.match(await now(p), /^Không có tư thế ở 0°: .* Hình là vị trí đặt\.$/));
    assert.match(await says(findings(p).first()), /Cơ cấu: còn chỗ tự do khi trục đã đứng/);
    assert.match(await says(p.locator('#tree-motion [data-key="motion.driver"]')), /vẫn còn tự do ở: pin_b/);
    const { strange } = await p.drawn(placed(made));
    assert.deepEqual(strange, []);
    await clean(p);
    await p.close();
  });
});

/** Where two round posts of 1 mm, one on a ring of 100 mm, begin and end to share room, and what they
 * share at `a`: the lens between two circles, over 5 mm. */
const APART = 2 * Math.asin(0.5 / 100) / rad;
const lens = (a) => {
  const d = 200 * Math.sin((Math.abs(a - 2.5) * rad) / 2);
  return d >= 1 ? 0 : 5 * (0.5 * Math.acos(d) - (d / 2) * Math.sqrt(1 - d * d));
};

test('the whole way is scanned by the server, and what it found is of one content', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const made = await make(app, 'Trụ giữa đường', await fixture('post-between'));
  const p = await open(app, made.id);
  await rested(p, 0);
  const scanned = async (verdict) => {
    await p.locator('#scan-start').click();
    await p.locator(`#scan-verdict[data-verdict="${verdict}"]`).waitFor();
  };

  await t.test('two that meet between two harmless ends are found, with the way to it', async () => {
    assert.equal(await state(p, 'pathCoverage'), 'chưa quét');
    p.since();
    await scanned('overlap');
    assert.equal(await says(p.locator('#scan-verdict')), 'Có khối chiếm chỗ của nhau trong hành trình');
    assert.equal(await says(p.locator('#scan-coverage')), 'Đã xét liên tục cả hành trình, không chỉ ở từng góc rời.');
    assert.match(await says(p.locator('#scan-work')), /^Quét trong [\d,]+ giây trên [1-9][\d.]* tam giác của [1-9]\d* khối\.$/);
    assert.equal(await state(p, 'pathCoverage'), 'xét liên tục: có khối chiếm chỗ của nhau trong hành trình');
    assert.equal(await p.locator('#conclusion').getAttribute('data-conclusion'), 'FAIL');
    assert.equal(await says(p.locator('#conclusion .verdict')), 'Kết luận kỹ thuật: không đạt');
    assert.match(await says(p.locator('#conclusion [data-layer="clearance"]')), /có khối chiếm chỗ của nhau/);
    const row = p.locator('#scan [data-pair]').first();
    assert.deepEqual((await row.getAttribute('data-pair')).split(' ').sort(), ['arm', 'post']);
    const [, from, to, at, much] = /Chiếm chỗ từ ([\d,]+)° tới ([\d,]+)°; ở ([\d,]+)° chung ([\d,]+) mm³/.exec(await says(row)).map(read);
    close([from, to], [2.5 - APART, 2.5 + APART], 2e-3, 'where they share room');
    // The angle is told to four places, and what is shared changes by 9 mm³ in a degree at the most.
    close([much], [lens(at)], 2e-3, `what is shared at ${at}°`);
    assert.doesNotMatch(await says(p.locator('#scan')), /an toàn/);
    const go = row.locator('[data-go]').first();
    const exact = Number(await go.getAttribute('data-go'));
    await go.click();
    await eventually(async () => assert.match(await now(p), /1 cặp chiếm chỗ của nhau/));
    close([exact], [at], 1e-3);
    // The two are named on the picture: where they share room, and as what is looked at.
    assert.deepEqual((await p.locator('.solid-labels .value, .joint-tag.is-part').allTextContents()).sort(), ['arm', 'arm – post', 'post']);
    assert.deepEqual(p.since().others, []);
    assert.equal((await json(app, `models/${made.id}`)).version, made.version);
    // The head of the results is no longer that of the place where the parts stand well.
    assert.match(await says(p.locator('.headline.is-bad')), /^Có va chạm trong hành trình[\s\S]*Ở vị trí đặt thì không khối nào giao nhau/);
    await shot(p, 'motion-8-quet');
    await clean(p);
  });

  await t.test('once the model is another, it is taken away, and comes back with the old content', async () => {
    await change(app, made.id, { 'parameters.off.value': 1.5 });
    await p.locator('#scan-old').waitFor();
    assert.equal(await says(p.locator('#scan-old')), 'Kết quả quét là của nội dung cũ, nên không còn hiện ở đây.');
    assert.equal(await p.locator('#scan-verdict').count(), 0);
    assert.equal(await state(p, 'pathCoverage'), 'chưa quét');
    await p.locator('#undo').click();
    await p.locator('#scan-verdict[data-verdict="overlap"]').waitFor();
  });

  await t.test('two that never meet are told so, with how near they come', async () => {
    await change(app, made.id, { 'parameters.off.value': 1.5 });
    await p.locator('#scan-old').waitFor();
    await scanned('clear');
    // The post stands 1.5 mm farther out: at 2.5° there is half a millimetre between them.
    const gap = read(/hở ít nhất ([\d,]+) mm/.exec(await says(p.locator('#scan [data-pair]').first()))[1]);
    assert.ok(gap > 0.4 && gap <= 0.5 + 1e-3, `${gap}`);
    assert.equal(await p.locator('#conclusion').getAttribute('data-conclusion'), 'PASS');
  });

  await t.test('two that only touch are not told to be free', async () => {
    await change(app, made.id, { 'parameters.off.value': 1 });
    await p.locator('#scan-old').waitFor();
    await p.locator('#scan-start').click();
    await p.locator('#scan-verdict').waitFor();
    assert.ok(['touching', 'inconclusive'].includes(await p.locator('#scan-verdict').getAttribute('data-verdict')));
    assert.notEqual(await p.locator('#conclusion').getAttribute('data-conclusion'), 'PASS');
    assert.equal(await p.locator('#scan .verdict.is-ok').count(), 0);
    await clean(p);
    await shot(p, 'motion-8-cham');
  });
});

/** STOOD IN FOR: a scan that goes on for long, which none of these small ones does. */
async function slowly(p) {
  const log = [];
  let [progress, state, of] = [0, 'waiting', {}];
  await p.route(/\/motion\/scan(\/|$)/, async (route) => {
    const path = new URL(route.request().url()).pathname;
    const body = route.request().postDataJSON();
    log.push({ path, body });
    if (path.endsWith('/scan')) [progress, state, of] = [0, 'running', body];
    else if (path.endsWith('/cancel')) state = 'canceled';
    else if (state === 'running') {
      await new Promise((r) => setTimeout(r, 150));
      progress = Math.min(0.99, progress + 0.4);
    }
    const scan = { id: 's-1', contentHash: of.contentHash, from: 0, to: 5, state, progress, seconds: 10 * progress, why: null };
    await route.fulfill({ json: { schema: 'hsa.motion-scan/v1', id: 'x', version: of.version, contentHash: of.contentHash, isDraft: true, revisions: [], scan, result: null } }).catch(() => {});
  });
  return log;
}

test('STOOD IN FOR: a scan that takes long, by a route of the test, tells how far it is and is stopped', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const made = await make(app, 'Trụ giữa đường', await fixture('post-between'));
  const p = await open(app, made.id);
  await rested(p, 0);
  const log = await slowly(p);
  await p.locator('#scan-start').click();
  await eventually(async () => assert.match(await says(p.locator('#scan-percent')), /^(40|80)%$/));
  assert.match(await state(p, 'pathCoverage'), /^đang quét, \d+%$/);
  await shot(p, 'motion-7-dang-quet');
  assert.deepEqual({ ...log[0].body, wait: undefined }, { version: made.version, contentHash: made.contentHash, wait: undefined });
  await p.locator('#scan-cancel').click();
  await p.locator('#scan-canceled').waitFor();
  assert.ok(log.some((r) => r.path.endsWith('/s-1/cancel')));
  assert.equal(await p.locator('#scan-verdict').count(), 0);
  // The sheet waits for it as long, has no button meanwhile, and says why there is none once it is stopped.
  const sheet = (which) => p.locator(`#approval-state[data-state="${which}"]`);
  await p.locator('#open-approval').click();
  await sheet('sweeping').waitFor();
  assert.match(await says(p.locator('#approval-state')), /Trang không tự duyệt/);
  assert.equal(await p.locator('#approve').count(), 0);
  await shot(p, 'motion-9-duyet-quet');
  await eventually(async () => assert.match(await says(p.locator('#approval #scan-percent')), /^(40|80|99)%$/));
  await p.locator('#approval #scan-cancel').click();
  await sheet('unswept').waitFor();
  assert.match(await says(p.locator('#approval-state')), /Đã hủy lần quét/);
  assert.equal(await p.locator('#approve').count(), 0);
});

test('the sheet of a mechanism waits for the whole way, and never says yes by itself', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const made = await make(app, 'Hai con trượt', await fixture('two-slides'));
  const p = await open(app, made.id);
  await rested(p, 0);
  const sheet = (which) => p.locator(`#approval-state[data-state="${which}"]`);
  const now_ = () => json(app, `models/${made.id}`);

  await t.test('it has the way scanned, tells what that came to, and only a press is a yes', async () => {
    assert.equal((await now_()).approval.state, 'pending');
    await p.locator('#open-approval').click();
    await sheet('pending').waitFor();
    const said = await says(p.locator('#approval-motion'));
    assert.match(said, /Khớp dẫn\s*bearing, từ 0° tới 360°, 60°\/s đã khai/);
    assert.match(said, /Bậc tự do\s*1 khi trục còn tự do, 0 khi trục đứng ở một góc/);
    assert.equal(await p.locator('#path-verdict').getAttribute('data-verdict'), 'clear');
    assert.equal(await says(p.locator('#path-coverage')), 'Đã xét liên tục cả hành trình, không chỉ ở từng góc rời.');
    assert.match(said, /Từng cặp trong lần quét \(6\)/);
    assert.match(said, /Kết luận kỹ thuật: đạt trên cả hành trình, trong phạm vi mô phỏng/);
    assert.match(await says(p.locator('#approval-assumptions')), /Giả định/);
    assert.ok(await p.locator('#approval-assumptions [data-assumption="ideal_joints"]').count());
    assert.ok(await p.locator('#approve').isEnabled());
    assert.notEqual(await p.evaluate(() => document.activeElement?.id), 'approve');
    await p.waitForTimeout(400);
    assert.equal((await now_()).approval.state, 'pending');
    await clean(p);
    await shot(p, 'motion-10-duyet');
    await p.locator('#approve').click();
    await sheet('approved').waitFor();
    const { approval } = await now_();
    assert.deepEqual([approval.state, approval.path.coverage, approval.path.verdict], ['approved', 'continuous', 'clear']);
    assert.equal(await p.locator('#approved-open').count(), 0);
    await p.keyboard.press('Escape');
  });

  await t.test('where the scan is another than the one that was approved, it asks again', async () => {
    // Only this one answer is altered here. When the server gives it is tried in tests/motion.rs.
    const path = '**/approval/sheet';
    await p.route(path, async (route) => {
      const response = await route.fetch();
      const answer = await response.json();
      answer.path.why = 'path_changed';
      await route.fulfill({ response, json: answer });
    });
    await p.locator('#open-approval').click();
    await sheet('stale').waitFor();
    assert.match(await says(p.locator('#approval-state')), /Cần duyệt lại: kết quả quét đã khác/);
    assert.ok(await p.locator('#approve').isEnabled());
    assert.equal(await p.locator('#go-keep').count(), 0);
    await clean(p);
    await shot(p, 'motion-10b-duyet-lai');
    await p.unroute(path);
    await p.keyboard.press('Escape');
  });

  await t.test('approved is not proved: where the way is not concluded the sheet says so beside the yes', async () => {
    // Again only the answer is altered: which scans come to this is tried in parametric.
    const path = '**/approval/sheet';
    await p.route(path, async (route) => {
      const response = await route.fetch();
      const answer = await response.json();
      const layer = { status: 'INCONCLUSIVE', codes: ['bounds_unproven'] };
      answer.path.conclusion = { ...answer.path.conclusion, status: 'INCONCLUSIVE', layers: { ...answer.path.conclusion.layers, clearance: layer } };
      await route.fulfill({ response, json: answer });
    });
    await p.locator('#open-approval').click();
    await sheet('approved').waitFor();
    assert.equal(await says(p.locator('#approved-open')), 'Duyệt là đồng ý lưu nội dung này. Cả hành trình chưa được kết luận là đạt.');
    assert.equal(await says(p.locator('#conclusion .verdict')), 'Kết luận kỹ thuật: chưa kết luận được');
    assert.match(await says(p.locator('#conclusion')), /khớp chưa chứng minh nằm trong giới hạn/);
    assert.equal(await p.locator('#approval-motion .verdict.is-ok').count(), 0);
    await clean(p);
    await shot(p, 'motion-10c-duyet-chua-dat');
    await p.unroute(path);
    await p.keyboard.press('Escape');
  });

  await t.test('steering leaves the yes, and another figure takes it away with the scan', async () => {
    await go(p, 137.5);
    assert.equal((await now_()).approval.state, 'approved');
    await change(app, made.id, { 'parameters.RB.value': 9 });
    await eventually(async () => assert.equal(await p.locator('#open-approval').getAttribute('data-state'), 'stale'));
    assert.equal(await state(p, 'pathCoverage'), 'chưa quét');
  });

  await t.test('a way on which two share room is not to be approved', async () => {
    const other = await make(app, 'Trụ giữa đường', await fixture('post-between'));
    const q = await open(app, other.id, { hash: '&approve=draft' });
    await q.locator('#approval-state[data-state="barred"]').waitFor();
    assert.equal(await q.locator('#approve').count(), 0);
    assert.equal(await says(q.locator('#path-verdict')), 'Có khối chiếm chỗ của nhau trong hành trình');
    assert.equal((await json(app, `models/${other.id}`)).approval.state, 'pending');
    await shot(q, 'motion-11-chan');
    await clean(q);
    await q.close();
  });
});

test('in either scheme and on every screen the motion can be steered and read', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const { id } = await make(app, 'Hai con trượt', await fixture('two-slides'));
  for (const colorScheme of ['light', 'dark']) {
    for (const [width, height] of SCREENS) {
      await t.test(`${colorScheme}, ${width} × ${height}`, async () => {
        const p = await open(app, id, { width, height, context: { colorScheme, reducedMotion: 'reduce' } });
        await go(p, 37.43);
        const fits = () => p.evaluate(() => [document.documentElement.scrollWidth, innerWidth, ...[...document.querySelectorAll('.side, .bar, .tools, .motion, .motion-table, #dialog')].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.id || e.className)]);
        assert.deepEqual(await fits(), [width, width]);
        assert.deepEqual(await unreachable(p), []);
        assert.ok(await p.locator('.stage').evaluate((e) => e.clientHeight) >= 260, 'the picture has room left');
        const least = await contrast(p);
        t.diagnostic(`${colorScheme} ${width} × ${height}: least contrast ${least.toFixed(2)}`);
        assert.ok(least >= 4.5);
        await shot(p, `motion-20-${colorScheme}-${width}x${height}`);
        for (const panel of width < 1100 ? ['inputs', 'results'] : []) {
          await p.locator(`[data-panel="${panel}"]`).click();
          if (panel === 'inputs') await p.locator('[data-choose="motion.joints.guide_a"]').first().click();
          await p.locator(panel === 'inputs' ? '#tree-motion' : '#motion-figures').evaluate((e) => e.scrollIntoView({ block: 'start' }));
          assert.deepEqual(await fits(), [width, width], panel);
          assert.ok(await contrast(p) >= 4.5, panel);
          await shot(p, `motion-21-${panel}-${colorScheme}-${width}`);
          await p.locator(`[data-panel="${panel}"]`).click();
        }
        // The strip is as high whatever it says while it plays: nothing under the hand moves.
        const top = () => p.locator('#motion').evaluate((e) => e.getBoundingClientRect().top);
        const tops = new Set([await top()]);
        await p.locator('#motion-play').click();
        for (let k = 0; k < 6; k += 1) {
          await p.waitForTimeout(80);
          tops.add(await top());
        }
        assert.equal(tops.size, 1, `the strip moved: ${[...tops]}`);
        await p.locator('#motion-stop').click();
        await p.close();
      });
    }
  }

  await t.test('on phones on their side, and with a name on every control', async () => {
    for (const [width, height] of [[844, 390], [360, 640], [1024, 768]]) {
      const p = await open(app, id, { width, height });
      assert.deepEqual(await unreachable(p), [], `${width} × ${height}`);
      assert.equal(await p.evaluate(() => document.documentElement.scrollWidth), width);
      const nameless = await p.evaluate(() => [...document.querySelectorAll('#motion :is(button, input, select)')].filter((e) => e.getClientRects().length && !(e.getAttribute('aria-label') || e.textContent.trim() || e.labels?.length || e.title)).map((e) => e.outerHTML.slice(0, 120)));
      assert.deepEqual(nameless, []);
      await shot(p, `motion-22-${width}x${height}`);
      await p.close();
    }
  });
});

/** The least contrast of the words about the motion, each against the first ground painted behind it. */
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
    for (const e of document.querySelectorAll('#motion *, #motion-figures *, #scan *, #tree-motion *, .joint-tag')) {
      if (!e.getClientRects().length || ![...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim()) || e.closest(':disabled, .sr')) continue;
      const back = ground(e);
      const ink = over(rgb(getComputedStyle(e).color), back);
      const [x, y] = [light(ink), light(back)].sort((m, n) => n - m);
      least = Math.min(least, (x + 0.05) / (y + 0.05));
    }
    return least;
  });
