// Who gave each place of a wanted way, on the page: the points and strokes of the user, the angles and
// lifts of the program, and what nobody chose. What is due is written here by hand from who said what,
// and never read back from the page's own answers. A file of the round before knows only the whole.

import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { eventually, seen, shot, start } from './app.mjs';

const read = async (name) => JSON.parse(await readFile(fileURLToPath(new URL(`../../parametric/tests/fixtures/round10/${name}`, import.meta.url)), 'utf8'));
const TASK = await read('two-strokes.target.json');
const user = (evidence) => ({ by: 'user', evidence });
const agent = (evidence) => ({ by: 'agent', evidence });
const SAID = {
  'target.start.xy': user('điểm A(-4; -2)'),
  'target.segments.net_AB.kind': user('nét AB'),
  'target.segments.net_AB.xy': user('điểm B(-2; 2)'),
  'target.segments.*.kind': agent('chèn nhấc, sang và hạ'),
  'target.segments.*.to': agent('chia đều 30 độ một đoạn'),
  'target.segments.*.z': agent('nhấc 2,5 mm'),
  'target.segments.ve_A.xy': { by: 'derived', from: ['target.start.xy'], evidence: 'về điểm đầu' },
};

const says = async (l) => (await l.innerText()).replaceAll('\u00a0', ' ');
const send = async (app, path, body) => {
  const r = await fetch(`${app.url}api/${path}`, body && { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  assert.ok(r.ok, `${path}: ${r.status} ${await r.clone().text()}`);
  return r.json();
};
const open = async (app, id, o = {}) => {
  const p = await app.page({ path: 'icon.svg', sample: false, width: 1280, height: 900, ...o, ready: async (q) => {
    // A second page waits while the turn is swept for the sheet of the first, about 5 s where nothing
    // else runs.
    q.setDefaultTimeout(40_000);
    await q.goto(`${app.url}model.html#project=${id}`);
    await seen(q);
    q.setDefaultTimeout(10_000);
  } });
  await p.locator('#open-approval').click();
  await p.locator('#target-table').waitFor({ timeout: 40_000 });
  return p;
};

test('the sheet says of each place of a way who gave it', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const { id } = await send(app, 'models/synthesize', { target: TASK, name: 'Nguồn từng đoạn', sources: SAID });
  const p = await open(app, id);
  const by = (place) => p.locator(`#approval-target [data-place="${place}"]`);

  await t.test('stroke by stroke, with the words there are to show', async () => {
    assert.equal(await says(by('segments.net_AB.xy')), 'lời kể: người dùng');
    assert.equal(await says(by('segments.net_AB.to')), 'trợ lý AI');
    assert.equal(await says(by('segments.nhac_C.kind')), 'trợ lý AI');
    assert.equal(await says(by('segments.nhac_C.z')), 'trợ lý AI');
    assert.equal(await says(by('segments.nhac_C.xy')), 'suy ra');
    assert.equal(await says(by('segments.ve_A.xy')), 'suy ra');
    assert.equal(await says(by('segments.net_BC.xy')), 'chưa rõ');
    assert.match(await by('segments.nhac_C.xy').getAttribute('title'), /^suy ra theo luật của đường, từ segments\.net_BC\.xy$/);
    // Ten segments of four places, each with its value beside it.
    assert.equal(await p.locator('#target-table [data-place]').count(), 40);
    assert.equal(await p.locator('#target-table [data-value]').count(), 40);
    // Nothing that a program said is told as if it were known.
    const words = p.locator('#target-words');
    await words.locator('summary').click();
    assert.match(await says(words), /theo lời chương trình: người dùng đưa ra “điểm B\(-2; 2\)” \(.*phiên bản 1\): segments\.net_AB\.xy/);
    assert.match(await says(words), /không kiểm được, và không xác nhận người dùng là ai/);
  });

  await t.test('the places nobody spoke of are counted and named, and the limits are among them', async () => {
    // By hand: B's stroke apart, the points C, D and E, two kinds of figures of the start, the two
    // heights and the six limits.
    const gone = ['segments.net_BC.xy', 'segments.net_DE.xy', 'segments.sang_D.xy', 'start.angle', 'start.z', 'levels.drawing', 'levels.clear', ...Object.keys(TASK.tolerance).map((k) => `tolerance.${k}`)];
    const seenGone = await p.locator('#approval-target [data-place][data-by="unknown"]').evaluateAll((all) => all.map((e) => e.dataset.place));
    assert.deepEqual(seenGone.sort(), gone.sort());
    const line = p.locator('#target-source');
    assert.equal(await line.getAttribute('data-by'), 'unknown');
    // 40 of the segments, 3 of the start, 2 heights, 6 limits, the law and the turn.
    assert.match(await says(line), new RegExp(`^Chưa rõ ai đưa ra ${gone.length} trong 53 chỗ của đường, như .* Còn lại: 3 chỗ do người dùng, 20 do trợ lý AI chọn, \\d+ suy ra từ chỗ khác, 2 mặc định\\.$`));
    assert.equal(await p.locator('#target-whole').count(), 0);
    await p.locator('#approval-target').scrollIntoViewIfNeeded();
    await shot(p, 'nguon-1-tung-doan');
  });

  await t.test('on a narrow screen the table stays within it', async () => {
    const q = await open(app, id, { width: 390, height: 844 });
    const wide = await q.locator('#target-table').evaluate((e) => [e.getBoundingClientRect().right, document.documentElement.clientWidth]);
    assert.ok(wide[0] <= wide[1] + 1, `${wide}`);
    await q.locator('#target-table').scrollIntoViewIfNeeded();
    await shot(q, 'nguon-2-man-hep');
    await q.close();
  });

  await t.test('another source while the sheet is open makes the person look again', async () => {
    await p.locator('#approval-state[data-state="pending"]').waitFor({ timeout: 60_000 });
    const now = await send(app, `models/${id}`);
    const q = await send(app, `models/${id}/propose`, { version: now.version, sources: { 'target.segments.net_AB.to': user('người dùng xác nhận 60 độ') } });
    assert.equal(q.proposal.contentHash, now.contentHash);
    await send(app, `models/${id}/apply`, { proposal: q.proposal.id, version: now.version });
    await eventually(async () => assert.ok(await p.locator('#approve').isDisabled()));
    await p.locator('#reread').click();
    await eventually(async () => assert.equal(await says(by('segments.net_AB.to')), 'lời kể: người dùng'), 40_000);
  });

  await t.test('the tree has it of the one segment that is chosen', async () => {
    await p.keyboard.press('Escape');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    await p.locator('[data-choose="target.segments.1"]').click();
    const facts = p.locator('[data-key="target.segments.1"] .from');
    await facts.waitFor();
    assert.match(await says(facts.locator('[data-place$=".xy"]')), /người dùng đưa ra “điểm B\(-2; 2\)”/);
    assert.match(await says(facts.locator('[data-place$=".z"]')), /suy ra theo luật của đường, từ levels\.drawing/);
    await facts.scrollIntoViewIfNeeded();
    await shot(p, 'nguon-4-cay');
  });
});

test('of a file of the round before only the whole is known, and that is what the sheet says', async (t) => {
  const app = await start();
  t.after(() => app.stop());
  const { id } = await send(app, 'models/synthesize', { target: TASK, name: 'Bản vòng 10', sources: { target: user('bảng của đề') } });
  // As a program of round 10 wrote it: no place, and nothing that nobody chose.
  await app.kill();
  const file = join(app.dir, 'data', 'models', `${id}.json`);
  const f = JSON.parse(await readFile(file, 'utf8'));
  f.sources = Object.fromEntries(Object.entries(f.sources).filter(([k, of]) => !k.startsWith('.target.') && of.kind !== 'usual'));
  await writeFile(file, JSON.stringify(f));
  await app.again();
  const p = await open(app, id);
  assert.equal(await p.locator('#target-source').getAttribute('data-by'), 'user');
  assert.match(await says(p.locator('#target-whole')), /Không có lời nào về từng đoạn/);
  assert.equal(await p.locator('#approval-target [data-place]').count(), 0);
  assert.equal(await p.locator('#target-table [data-value]').count(), 40);
  await shot(p, 'nguon-3-ban-cu');
});
