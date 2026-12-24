// Two agents over MCP and a page on one project: each is its own process, as in use. What one does
// shows on the page without loading it again, and nobody's work is written over unseen.

import assert from 'node:assert/strict';
import { join } from 'node:path';
import test from 'node:test';
import { Client } from '../../cad3d-mcp/scenario/client.mjs';
import { approve, crowded, eventually, field, findings, followed, isApproved, settled, shot, start, type } from './app.mjs';

/** The plate of the acceptance scenario. */
const PLATE = {
  ...{ 'plate.width': 120, 'plate.height': 80, 'plate.thickness': 8 },
  ...{ 'a.pitchX': 80, 'a.pitchY': 50, 'a.diameter': 8, 'b.pitchX': 60, 'b.pitchY': 40, 'b.diameter': 6 },
  ...{ 'rules.minHoleGap': 3, 'rules.minEdgeGap': 3, 'rules.source': 'Số minh họa', 'rules.sample': true },
};

const value = async (p, path, want) => eventually(async () => assert.equal(await field(p, path).inputValue(), want));
const notice = (p) => p.locator('#notice');

/** Changes the project as an agent does: reads it, proposes, applies. */
async function change(agent, project, set, unlock = ['a_pattern', 'b_pattern', 'b_rotation', 'plate_size', 'thickness', 'rules']) {
  const { version } = await agent.call('cad_open', { project });
  const q = await agent.call('cad_propose', { project, version, set, unlock, label: `Đổi ${Object.keys(set).join(', ')}` });
  return agent.call('cad_apply', { project, proposal: q.proposal, version: q.baseVersion });
}

test('two agents and a page on one project', async (t) => {
  const app = await start();
  const p = await app.page();
  const [a, b] = await Promise.all(['claude-code', 'codex'].map((n) => Client.start(join(app.dir, 'data'), n)));
  await p.evaluate(() => (window.neverLoadedAgain = true));
  let project = null;

  await t.test('a project an agent makes is told of and opened from there', async () => {
    const at = await a.call('cad_capabilities');
    assert.equal(at.workbench.url, app.url);
    ({ project } = await a.call('cad_create_plate', { name: 'Cùng làm', set: PLATE }));
    await eventually(async () => assert.match(await notice(p).textContent(), /AI \(claude-code\) ở dự án “Cùng làm”/));
    await notice(p).getByRole('button', { name: 'Mở', exact: true }).click();
    await eventually(async () => assert.equal(await p.locator('#project-name').textContent(), 'Cùng làm'));
    await settled(p);
  });

  await t.test('what is proposed changes nothing here; what is applied shows, and can be undone', async () => {
    const { version } = await a.call('cad_open', { project });
    const q = await a.call('cad_propose', { project, version, set: { 'b.pitchX': 66 }, unlock: ['b_pattern'], label: 'Bước X của B 66' });
    assert.equal(await field(p, 'b.pitchX').inputValue(), '60');
    await a.call('cad_apply', { project, proposal: q.proposal, version });
    await value(p, 'b.pitchX', '66');
    await settled(p);
    assert.equal(await findings(p).count(), 4);
    assert.match(await notice(p).textContent(), /AI \(claude-code\): Bước X của B 66/);
    assert.deepEqual(await crowded(p.locator('#plan svg').first()), []);
    await shot(p, 'cung-lam-1-ai-sua');
    await p.locator('#undo').click();
    await settled(p);
    assert.equal(await field(p, 'b.pitchX').inputValue(), '60');
    assert.equal(await findings(p).count(), 0);
  });

  await t.test('a change made here stops an agent that has not seen it, and one agent stops the other', async () => {
    const seen = await b.call('cad_open', { project });
    const put = (agent, set) => agent.call('cad_propose', { project, version: seen.version, set, unlock: ['plate_size', 'b_pattern'] });
    const [one, two] = [await put(a, { 'plate.height': 84 }), await put(b, { 'b.pitchY': 42 })];
    await a.call('cad_apply', { project, proposal: one.proposal, version: seen.version });
    const late = await b.refused('cad_apply', { project, proposal: two.proposal, version: seen.version });
    assert.deepEqual([late.code, late.last.by], ['conflict', 'mcp:claude-code']);
    await value(p, 'plate.height', '84');
    await settled(p);
    const then = await b.call('cad_open', { project });
    const three = await b.call('cad_propose', { project, version: then.version, set: { 'b.pitchY': 42 }, unlock: ['b_pattern'] });
    await type(p, 'plate.height', '86');
    await p.locator('.save.is-saved').waitFor();
    await settled(p);
    await eventually(async () => assert.equal((await b.call('cad_open', { project })).draft.spec.plate.height, 86));
    const behind = await b.refused('cad_apply', { project, proposal: three.proposal, version: then.version });
    assert.deepEqual([behind.code, behind.last.by], ['conflict', 'browser']);
    assert.equal((await b.call('cad_open', { project })).draft.spec.b.pitchY, 40);
  });

  /** Leaves `height` typed here and not on disk while `agent` makes the plate `width` wide. */
  async function part(agent, height, width) {
    await p.route('**/draft', (r) => r.abort());
    await type(p, 'plate.height', height);
    await p.locator('.save.is-failed').waitFor();
    await change(agent, project, { 'plate.width': width });
    await p.locator('.save.is-conflict').waitFor();
    await p.unroute('**/draft');
    assert.equal(await field(p, 'plate.height').inputValue(), height);
    assert.notEqual(await field(p, 'plate.width').inputValue(), String(width));
  }
  const compare = async () => {
    await p.locator('#save').getByRole('button', { name: 'So sánh…' }).click();
    await p.locator('.apart').waitFor();
  };
  const row = (path) => p.locator(`.apart tr[data-path="${path}"] td`).allTextContents();
  const stored = async (id = project) => {
    const { width, height } = (await b.call('cad_open', { project: id })).draft.spec.plate;
    return [width, height];
  };

  await t.test('work here that is not on disk is kept, and laid beside the other', async () => {
    await part(a, '95', 130);
    assert.match(await p.locator('#save').textContent(), /AI \(claude-code\) vừa sửa dự án này/);
    await compare();
    assert.deepEqual(await row('plate.width'), ['120 mm', '120 mm', '130 mm']);
    assert.deepEqual(await row('plate.height'), ['86 mm', '95 mm', '86 mm']);
    assert.equal(await p.locator('.apart tr[data-path]').count(), 2);
    assert.match(await p.locator('#dialog .log').textContent(), /Đổi plate\.width.*AI \(claude-code\)/s);
    await shot(p, 'cung-lam-2-so-sanh');
    // The other goes on meanwhile; nothing here moves.
    await change(b, project, { 'plate.thickness': 10 });
    await p.keyboard.press('Escape');
    await eventually(async () => assert.match(await p.locator('#save').textContent(), /AI \(codex\)/));
    await shot(p, 'cung-lam-3-xung-dot');
    assert.equal(await field(p, 'plate.thickness').inputValue(), '8');
    await compare();
    assert.deepEqual(await row('plate.thickness'), ['8 mm', '8 mm', '10 mm']);
  });

  await t.test('kept in a copy, both go on', async () => {
    await p.locator('#dialog').getByRole('button', { name: 'Nhân bản bản ở trang này' }).click();
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    await settled(p);
    const copy = await p.evaluate(() => location.hash.slice(1));
    assert.notEqual(copy, project);
    assert.deepEqual(await stored(copy), [120, 95]);
    assert.deepEqual(await stored(), [130, 86]);
    await followed(p, project);
    await value(p, 'plate.width', '130');
    await settled(p);
  });

  await t.test('put on top, the other is one step back', async () => {
    await part(b, '97', 140);
    await compare();
    await p.locator('#dialog').getByRole('button', { name: 'Đưa bản ở trang này lên trên' }).click();
    await p.locator('.save.is-saved').waitFor();
    await settled(p);
    assert.deepEqual(await stored(), [130, 97]);
    await p.locator('#undo').click();
    await p.locator('.save.is-saved').waitFor();
    await settled(p);
    await eventually(async () => assert.deepEqual(await stored(), [140, 86]));
    assert.equal(await field(p, 'plate.width').inputValue(), '140');
  });

  await t.test('a figure half typed is not swept away, and gone again it holds nothing up', async () => {
    const f = field(p, 'plate.height');
    await f.fill('');
    await change(a, project, { 'plate.width': 150 });
    await p.locator('.save.is-conflict').waitFor();
    assert.equal(await f.inputValue(), '');
    assert.equal(await field(p, 'plate.width').inputValue(), '140');
    await compare();
    assert.match(await p.locator('#dialog').textContent(), /Ô đang nhập dở không đi theo: Chiều cao phôi/);
    await p.keyboard.press('Escape');
    await f.fill('86');
    await value(p, 'plate.width', '150');
    await p.locator('.save.is-saved').waitFor();
    await settled(p);
  });

  await t.test('a milestone an agent saves does not stop work here', async () => {
    await approve(p);
    await p.route('**/draft', (r) => r.abort());
    await type(p, 'plate.height', '88');
    await p.locator('.save.is-failed').waitFor();
    const { version, contentHash } = await a.call('cad_open', { project });
    await a.call('cad_save_revision', { project, version, name: 'Mốc của AI', contentHash });
    await eventually(async () => assert.match(await notice(p).textContent(), /AI \(claude-code\): Lưu mốc “Mốc của AI”/));
    await p.unroute('**/draft');
    await p.locator('#save').getByRole('button', { name: 'Thử lại' }).click();
    await p.locator('.save.is-saved').waitFor();
    await settled(p);
    assert.deepEqual(await stored(), [150, 88]);
    assert.equal(await p.locator('#draft-of').textContent(), 'Nháp từ R1');
    await p.locator('#open-milestones').click();
    await eventually(async () => assert.match(await p.locator('#dialog .log').textContent(), /Lưu mốc “Mốc của AI”AI \(claude-code\)/));
    await shot(p, 'cung-lam-4-ai-da-sua-gi');
    await p.keyboard.press('Escape');
  });

  await t.test('a milestone is saved of what was looked at, not of what came since', async () => {
    await approve(p);
    await isApproved(p).waitFor({ state: 'attached' });
    await p.locator('#keep').click();
    await p.locator('#ask-name').fill('Đã xem');
    await change(b, project, { 'plate.height': 92 });
    await value(p, 'plate.height', '92');
    await p.keyboard.press('Enter');
    await eventually(async () => assert.match(await p.locator('#dialog [role="alert"]').textContent(), /vừa được sửa ở nơi khác/));
    await p.keyboard.press('Escape');
    assert.equal((await b.call('cad_open', { project })).revisions.length, 1);
  });

  await t.test('the page was never loaded again, and hears again after the program was away', async () => {
    assert.equal(await p.evaluate(() => window.neverLoadedAgain), true);
    await app.kill();
    await app.again();
    // An agent finds the program again by itself.
    await change(a, project, { 'plate.height': 94 });
    await value(p, 'plate.height', '94');
    await settled(p);
    assert.equal(await p.evaluate(() => window.neverLoadedAgain), true);
  });

  await Promise.all([a.end(), b.end()]);
  await app.stop();
});
