// Where a project and its packages are on this machine, as the page shows it and as an agent is
// told it: the same folder, the same address, the same files.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync } from 'node:fs';
import { chmod, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import test from 'node:test';
import { Client } from '../../cad3d-mcp/scenario/client.mjs';
import { approve, eventually, isApproved, loads, settled, shot, shots, start, verify } from './app.mjs';

const PLATE = {
  ...{ 'plate.width': 120, 'plate.height': 80, 'plate.thickness': 8 },
  ...{ 'a.pitchX': 80, 'a.pitchY': 50, 'a.diameter': 8, 'b.pitchX': 40, 'b.pitchY': 30, 'b.diameter': 6 },
  ...{ 'rules.minHoleGap': 3, 'rules.minEdgeGap': 3, 'rules.source': 'Số minh họa', 'rules.sample': true },
};
const notice = (p) => p.locator('#notice');
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const windows = process.platform === 'win32';

/** A folder with a file manager that only writes down what it was asked to show, or fails. */
async function manager(says) {
  const dir = await mkdtemp(join(tmpdir(), 'plate-studio-files-'));
  const log = join(dir, 'shown.txt');
  const name = process.platform === 'darwin' ? 'open' : 'xdg-open';
  await writeFile(join(dir, name), `#!/bin/sh\nprintf '%s\\n' "$1" >> '${log}'\n${says}\n`);
  await chmod(join(dir, name), 0o755);
  return { dir, shown: async () => (existsSync(log) ? (await readFile(log, 'utf8')).trim().split('\n') : []) };
}

test('the page and an agent are told of the same folder, project and files', async (t) => {
  const files = await manager('exit 0');
  const before = process.env.PATH;
  if (!windows) process.env.PATH = files.dir + delimiter + before;
  const app = await start();
  const data = join(app.dir, 'data');
  const exports = join(data, 'exports');
  const p = await app.page();
  const a = await Client.start(data, 'claude-code');
  const made = await a.call('cad_create_plate', { name: 'Tấm gá số 1', set: PLATE });
  const id = made.project;

  await t.test('an address an agent gives opens that project', async () => {
    assert.equal(made.page, `${app.url}#${id}`);
    const q = await app.page({ path: made.page.slice(app.url.length) });
    assert.equal(await q.locator('#project-name').textContent(), 'Tấm gá số 1');
    await q.close();
  });

  await t.test('the page shows the folder, its code and the address of the open project', async () => {
    const can = await a.call('cad_capabilities');
    await loads(() => p.goto(made.page));
    await loads(() => p.reload());
    await settled(p);
    await p.locator('#open-projects').click();
    const where = p.locator('#whereabouts');
    assert.equal(await where.locator('#project-address').inputValue(), made.page);
    assert.equal(await where.locator('#project-code').textContent(), id);
    assert.equal(await where.locator('#workspace-code').textContent(), can.workspace.id);
    assert.match(can.workbench.run, /^[0-9a-f]{16}$/);
    assert.equal(await where.locator('#run-code').textContent(), can.workbench.run);
    assert.match(await where.textContent(), /Chỉ cùng mã kho \(workspace\) thì chưa chắc cùng kho/);
    const text = await where.textContent();
    assert.ok(text.includes(can.workspace.folder) && text.includes(can.exportsFolder), text);
    // What lets a program in is told to nobody.
    const key = (await readFile(join(data, 'app.key'), 'utf8')).trim();
    assert.ok(key.length > 20);
    assert.ok(!text.includes(key) && !JSON.stringify(can).includes(key) && !(await p.content()).includes(key));
    await shot(p, 'dossier-where');
    await p.keyboard.press('Escape');
  });

  let kept = null;
  await t.test('a package made on the page says its revision, its name and its file', async () => {
    // Nobody approved it yet: the way to do so is all that is offered, and nothing is written.
    await p.locator('#export').click();
    await p.locator('#to-approval').waitFor();
    assert.equal(await p.getByRole('button', { name: 'Lưu mốc rồi xuất' }).count(), 0);
    await p.keyboard.press('Escape');
    assert.ok(!existsSync(exports) || (await readdir(exports)).length === 0);
    await approve(p);
    await isApproved(p).waitFor({ state: 'attached' });
    await p.locator('#export').click();
    await p.getByRole('button', { name: 'Lưu mốc rồi xuất' }).click();
    await p.locator('#ask-name').fill('Bản gửi hỏi giá');
    const [download] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Lưu rồi xuất' }).click()]);
    await eventually(async () => assert.match(await notice(p).textContent(), /Đã tạo .*_R1\.zip từ mốc R1 “Bản gửi hỏi giá”/));
    const [name, ...more] = await readdir(exports);
    assert.deepEqual([name, more], [download.suggestedFilename(), []]);
    kept = join(exports, name);
    assert.ok((await notice(p).textContent()).includes(kept));
    assert.deepEqual(await readFile(kept), await readFile(await download.path()));
    assert.match(await verify(kept), /R1/);
    if (shots) await p.screenshot({ path: join(shots, 'dossier-kept.png') });
  });

  await t.test('its folder is shown with one click', async () => {
    const answer = p.waitForResponse('**/api/exports/open');
    await notice(p).getByRole('button', { name: 'Mở thư mục' }).click();
    assert.deepEqual(await (await answer).json(), { folder: exports });
    if (!windows) assert.deepEqual(await files.shown(), [exports]);
    // From the milestones too, a week later.
    await p.locator('#open-milestones').click();
    const again = p.waitForResponse('**/api/exports/open');
    await p.getByRole('button', { name: 'Mở thư mục hồ sơ' }).click();
    assert.equal((await again).status(), 200);
    await p.keyboard.press('Escape');
  });

  await t.test('an agent that exports the same revision is told of the same file', async () => {
    const { revisions } = await a.call('cad_open', { project: id });
    const out = await a.call('cad_export_verified', { project: id, revision: 'R1', contentHash: revisions[0].contentHash });
    assert.equal(out.artifact.file, kept);
    assert.equal(out.artifact.sha256, sha256(await readFile(kept)));
    assert.equal(out.revision.name, 'Bản gửi hỏi giá');
    assert.equal((await readdir(exports)).length, 1);
  });

  await t.test('a new name changes neither the address nor the link', async () => {
    await p.locator('#open-projects').click();
    await p.getByRole('button', { name: 'Đổi tên…' }).click();
    await p.locator('#ask-name').fill('Khách hàng B');
    await p.locator('.dialog-body button.primary').click();
    await eventually(async () => assert.equal(await p.locator('#project-name').textContent(), 'Khách hàng B'));
    const { projects } = await a.call('cad_list_projects');
    const mine = projects.find((x) => x.project === id);
    assert.deepEqual([mine.name, mine.page], ['Khách hàng B', made.page]);
    assert.equal((await a.call('cad_open', { project: id })).page, made.page);
  });

  await a.end();
  await app.stop();
  process.env.PATH = before;
  await rm(files.dir, { recursive: true, force: true });
});

test('the page names the folder of whichever program answers it now', async () => {
  const app = await start();
  const data = join(app.dir, 'data');
  const own = join(app.dir, 'hồ sơ gửi xưởng');
  const p = await app.page();
  const a = await Client.start(data, 'claude-code', ['--exports-dir', own]);
  const { exportsFolder, workbench } = await a.call('cad_capabilities');
  assert.equal(exportsFolder, own);
  const said = async () => {
    await p.locator('#open-projects').click();
    const text = await p.locator('dialog[open] #whereabouts').textContent();
    await p.keyboard.press('Escape');
    await p.locator('dialog[open]').waitFor({ state: 'detached' });
    return text;
  };
  assert.ok((await said()).includes(join(data, 'exports')));
  // The program of the page goes, and the agent's takes over its address with its next call.
  await app.kill();
  assert.equal((await a.call('cad_capabilities')).workbench.url, workbench.url);
  await eventually(async () => assert.ok((await said()).includes(own)), 15_000);
  await a.end();
  await app.stop();
});

test('the page shows the run of the program that answers it now, and none while nobody does', async () => {
  const app = await start();
  const data = join(app.dir, 'data');
  // An empty folder shows it too, for whoever is about to set an agent to work there.
  const p = await app.page({ sample: false, ready: (q) => q.locator('#empty #run-code').waitFor() });
  const a = await Client.start(data, 'claude-code');
  const run = async () => (await a.call('cad_capabilities')).workbench.run;
  const first = await run();
  assert.equal(await p.locator('#empty #run-code').textContent(), first);
  await p.locator('#begin-sample').click();
  await settled(p);
  await p.locator('#open-projects').click();
  const shown = p.locator('dialog[open] #run-code');
  assert.equal(await shown.textContent(), first);
  await app.kill();
  await eventually(async () => assert.equal(await shown.textContent(), 'chưa rõ, đang nối lại'), 15_000);
  await app.again();
  const second = await run();
  assert.notEqual(second, first);
  await eventually(async () => assert.equal(await shown.textContent(), second), 15_000);
  await a.end();
  await app.stop();
});

test('where the folder cannot be shown or written, the page says so and the package is still good', { skip: windows && 'a file manager that fails cannot be put in place there' }, async () => {
  const files = await manager('exit 3');
  const before = process.env.PATH;
  process.env.PATH = files.dir + delimiter + before;
  const app = await start();
  const exports = join(app.dir, 'data', 'exports');
  const p = await app.page();
  await approve(p, 'R1');
  const pack = async () => {
    await p.locator('#open-milestones').click();
    const [download] = await Promise.all([p.waitForEvent('download'), p.locator('[data-revision="R1"]').getByRole('button', { name: 'Xuất bộ gửi xưởng' }).click()]);
    await eventually(async () => assert.match(await notice(p).textContent(), /^Đã tạo /));
    return download.path();
  };
  await verify(await pack());
  await notice(p).getByRole('button', { name: 'Mở thư mục' }).click();
  await eventually(async () => assert.match(await notice(p).textContent(), /Máy không mở được thư mục/));
  assert.ok((await notice(p).textContent()).includes(exports));

  await rm(exports, { recursive: true });
  await writeFile(exports, 'a file where the folder should be');
  await verify(await pack());
  assert.match(await notice(p).textContent(), /Chỉ có bản trình duyệt tải về/);
  assert.equal(await notice(p).getByRole('button', { name: 'Mở thư mục' }).count(), 0);
  await app.stop();
  process.env.PATH = before;
  await rm(files.dir, { recursive: true, force: true });
});
