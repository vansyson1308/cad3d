// Two MCP clients of one person, each with a server process of its own, in one store and in several:
// C1 and C2 stand for two assistants. They are programs of this file, so what passes here says that
// two assistants can work together, not that Claude or Codex did.
//
//   node two-clients.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--old PLACE]
//
// --old is an earlier build of the same two programs: it is then left open on a store, as one is that
// nobody closed before an update. PLACE, FOLDER and the exit code are as for probe.mjs, the result is
// `two-clients.json`.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, NOT_RUN } from './checks.mjs';
import { byDraft } from './draft.mjs';
import { finish } from './finish.mjs';
import { MISMATCH, SAME, UNKNOWN, rightFolder, sameSession } from './judge.mjs';
import { fileOf, programs, trialFolder } from './place.mjs';
import { redactor } from './redact.mjs';
import { clientSide, compare, openStudios, stopStudios, studio } from './sides.mjs';
import { beforeOpening, changes, contents, copyTree, same } from './store.mjs';
import { codeOf, trouble } from './trouble.mjs';
import { Wire, stillRunning } from './wire.mjs';
import { build, get, meta, portOf, stranger } from './workbench.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, old: text } }).values;
  if (!given.programs || !given.temp) throw new Error('--programs and --temp are needed');
} catch (e) {
  console.error(`${e.message}\nnode two-clients.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--old PLACE]`);
  process.exit(2);
}
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const windows = process.platform === 'win32';

async function twoClients() {
  const trial = trialFolder(given.temp);
  const clean = redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, ...(given.old && { '<bản cũ>': given.old }) });
  const facts = {};
  // A check that did not pass leaves nothing running to the next, which then finds both clients anew.
  const c = new Checks('two-clients', clean, async () => {
    for (const w of stillRunning()) await w.kill();
    await stopStudios();
  });
  let p;
  let work;
  try {
    p = programs(given.programs);
    // Where they stay, which is not where they were built.
    work = trial.at('Cài đặt', 'bản 1');
    copyPrograms(p, work);
    p = { ...p, mcp: join(work, basename(p.mcp)), studio: p.studio && join(work, basename(p.studio)) };
    facts.programs = { version: p.say(p.mcp, '--version'), 'cad3d-mcp': fileOf(p.mcp), ...(p.studio && { 'plate-studio': fileOf(p.studio) }), startedThrough: p.wine ? 'wine' : null };
  } catch (e) {
    c.leave('C00', 'Chương trình để thử', 'BLOCKED', e.message);
    trial.remove();
    return c.report({ facts });
  }

  const store = trial.at("Kho 'chung' của hai trợ lý", 'cad');
  mkdirSync(store, { recursive: true });
  let [c1, c2, id, dock] = [];
  const open = async (name, folder, { from = p, options = [], ...more } = {}) => Wire.open(...from.start(from.mcp, ['--data-dir', from.seen(folder), ...options]), { name, ...more });
  const see = (w) => clientSide(w).see();
  /** Both asked while both are open, the first once more at the end: one of them may have taken over. */
  const together = async (a, b, options) => {
    await see(a);
    return compare(clientSide(a), clientSide(b), options);
  };
  /**
   * That the two are in one store. A build before CONNECT-02 does not tell its run: there nothing may
   * speak against it, and the project that they share, which each check opens on both, has to prove it.
   */
  const must = (v) => {
    if (v.state !== SAME && v.code !== 'RUN_MISSING') throw Object.assign(new Error(JSON.stringify(v.told)), { trouble: v.code });
    return v;
  };
  const keep = (folder) => {
    const at = join(folder, 'app.key');
    if (existsSync(at)) clean.secret(readFileSync(at, 'utf8').trim());
  };
  /** C1 and C2 on the common store, where one of them is not there. */
  const both = async () => {
    if (!c1 || c1.ended) c1 = await open('C1', store);
    await see(c1);
    if (!c2 || c2.ended) c2 = await open('C2', store);
    await see(c2);
  };
  const projects = async (w) => (await w.call('cad_list_projects')).projects.map((x) => x.project).sort();

  try {
    await c.check('C01', 'C1 mở trước, C2 mở sau: một mã kho, một địa chỉ, đúng một bên phục vụ trang', async () => {
      c1 = await open('C1', store);
      c2 = await open('C2', store);
      const v = must(await together(c1, c2));
      keep(store);
      assert.deepEqual([...v.told.serves].sort(), [false, true]);
      const seen = await see(c1);
      if (!p.wine) assert.ok(rightFolder(seen, store), seen.folder);
      id = seen.id;
      facts.store = { id, url: seen.url };
      return v.told;
    });
    await c.check('C02', 'C1 tạo LightDock; C2 mở đúng mã dự án và đọc được cùng số liệu', async () => {
      const made = await c1.call('cad_create_lightdock', { name: 'Đèn chung (thử)' });
      const seen = await c2.call('cad_open', { project: made.project });
      assert.deepEqual([seen.version, seen.contentHash, seen.page], [made.version, made.contentHash, made.page]);
      assert.deepEqual(seen.draft.spec, made.draft.spec);
      dock = made;
      facts.project = { project: made.project, version: made.version, contentHash: made.contentHash, page: made.page };
      return facts.project;
    });
    let stale;
    await c.check('C03', 'C2 đề xuất, xem hình rồi áp một kích thước theo đúng phiên bản; C1 thấy ngay', async () => {
      const before = await c2.call('cad_open', { project: dock.project });
      const width = before.draft.spec.shell.width + 4;
      // C1 has made up its mind about the same version, and does not know of the other yet.
      stale = await c1.call('cad_propose', { project: dock.project, version: before.version, set: { 'shell.depth': before.draft.spec.shell.depth + 6 }, label: 'C1: vỏ sâu hơn' });
      const q = await c2.call('cad_propose', { project: dock.project, version: before.version, set: { 'shell.width': width }, label: 'C2: vỏ rộng hơn' });
      assert.equal(q.status, 'meetsRules');
      const shown = await c2.call('cad_preview', { project: dock.project, proposal: q.proposal });
      assert.ok(shown.images.length > 0 && shown.images.every((i) => i.subarray(1, 4).toString() === 'PNG'));
      assert.equal((await c1.call('cad_open', { project: dock.project })).version, before.version, 'a proposal and its picture changed the draft');
      const done = await c2.call('cad_apply', { project: dock.project, proposal: q.proposal, version: q.baseVersion });
      const seen = await c1.call('cad_open', { project: dock.project });
      assert.deepEqual([seen.version, seen.contentHash, seen.draft.spec.shell.width], [done.version, done.contentHash, width]);
      assert.equal(done.version, before.version + 1);
      return { from: before.version, to: done.version, 'shell.width': [width - 4, width], pictures: shown.images.length, by: seen.recentChanges?.[0]?.by ?? null };
    });
    await c.check('C04', 'C1 áp đề xuất dựng trên bản đã cũ: bị báo xung đột, thay đổi mới còn nguyên', async () => {
      await both();
      const before = await c2.call('cad_open', { project: dock.project });
      const e = await c1.refused('cad_apply', { project: dock.project, proposal: stale.proposal, version: stale.baseVersion });
      assert.equal(e.code, 'conflict');
      assert.ok(e.recovery);
      const after = await c2.call('cad_open', { project: dock.project });
      assert.deepEqual([after.version, after.contentHash], [before.version, before.contentHash]);
      return { code: e.code, version: after.version };
    });
    await c.check('C05', 'Đóng bên mở trước: bên còn lại phục vụ tiếp, cùng kho, trang vẫn mở được', async () => {
      await both();
      const was = await see(c1);
      await c1.close();
      const on = await see(c2);
      assert.equal(on.serves, true);
      assert.equal(on.id, id);
      const seen = await c2.call('cad_open', { project: dock.project });
      assert.equal(seen.version, dock.version + 1);
      assert.equal((await get(seen.page.split('#')[0])).status, 200);
      return { urlBefore: was.url, urlAfter: on.url };
    });
    await c.check('C06', 'Tắt hết rồi mở lại theo thứ tự ngược: cùng mã kho, dữ liệu, một địa chỉ', async () => {
      await both();
      const last = await c2.call('cad_open', { project: dock.project });
      const files = contents(store);
      await c2.close();
      assert.equal((await get(last.page.split('#')[0], { wait: 3000 })).status, null, 'somebody still serves the page');
      c2 = await open('C2', store);
      await see(c2);
      c1 = await open('C1', store);
      const v = must(await together(c2, c1));
      assert.equal(v.told.ids[0], id);
      assert.equal((await see(c2)).serves, true);
      const seen = await c1.call('cad_open', { project: dock.project });
      assert.deepEqual([seen.version, seen.contentHash, seen.project], [last.version, last.contentHash, dock.project]);
      const d = changes(files, contents(store));
      assert.ok(same(d), JSON.stringify(d));
      keep(store);
      return { url: v.told.addresses[0], page: seen.page };
    });
    await c.check('C07', 'Cả hai mở cùng một lúc: vẫn chỉ một bên phục vụ', async () => {
      await both();
      await Promise.all([c1.close(), c2.close()]);
      [c1, c2] = await Promise.all([open('C1', store), open('C2', store)]);
      await Promise.all([see(c1), see(c2)]);
      const v = must(await together(c1, c2));
      assert.equal(v.told.serves.filter(Boolean).length, 1);
      return v.told;
    });

    await c.check('C07b', 'Sáu bản cùng mở một lúc trên một kho, mỗi bản đọc và một bản ghi: không khóa nhau, không mất gì', async () => {
      // One desktop application may start the same server several times over, once for each of its parts.
      await both();
      const more = await Promise.all(['a', 'b', 'c', 'd'].map((n) => open(`C1-${n}`, store)));
      const all = [c1, c2, ...more];
      const [made, ...lists] = await Promise.all([more[0].call('cad_create_plate', { name: 'Cùng lúc' }), ...all.map((w) => projects(w))]);
      const seen = [];
      for (const w of all) seen.push(await see(w));
      assert.equal(new Set(seen.map((x) => x.url)).size, 1);
      assert.equal(seen.filter((x) => x.serves).length, 1);
      assert.ok(lists.every((l) => l.includes(dock.project)));
      for (const w of all) assert.ok((await projects(w)).includes(made.project));
      for (const w of more) assert.equal((await w.close()).code, 0);
      return { copies: all.length, url: seen[0].url };
    });

    await c.check('C08', 'Thêm Studio: mở sau thì vào cùng trang, mở trước thì cả hai trợ lý nối vào', async () => {
      await both();
      if (!p.studio) throw new CannotRun('không có plate-studio bên cạnh');
      const url = (await see(c1)).url;
      // It says where the page is and ends: one store has one page.
      const said = execFileSync(...p.start(p.studio, ['--no-open', '--data-dir', p.seen(store)]), { encoding: 'utf8', timeout: 30_000, windowsHide: true });
      assert.ok(said.includes(url), said);
      await Promise.all([c1.close(), c2.close()]);
      const s = await studio(p, store);
      [c1, c2] = [await open('C1', store), await open('C2', store)];
      const v = must(await together(c1, c2));
      assert.deepEqual([v.told.addresses[0], v.told.serves], [s.url, [false, false]]);
      assert.equal((await meta(s.url)).place, id);
      // The page has to be opened by a person or by the app: no client opens a browser.
      const page = (await c2.call('cad_open', { project: dock.project })).page;
      assert.ok(page.startsWith(s.url) && page.endsWith(`#project=${dock.project}`), page);
      // The clients end, and the page stays.
      await Promise.all([c1.close(), c2.close()]);
      assert.equal((await get(page.split('#')[0])).status, 200);
      await s.stop();
      assert.equal((await get(page.split('#')[0], { wait: 3000 })).status, null);
      [c1, c2] = [await open('C1', store), await open('C2', store)];
      must(await together(c1, c2));
      return { studioFirst: v.told, pageAfterBothClientsLeft: 200, opensABrowserByItself: false };
    });

    await c.check('C09', 'Kho riêng: mã kho khác, không mở được dự án của kho kia bằng mã dự án', async () => {
      await both();
      const own = trial.at('Kho riêng', 'cad');
      const w = await open('C3', own);
      const v = await together(w, c1);
      assert.deepEqual([v.state, v.code], [MISMATCH, 'STORE_OTHER']);
      const e = await w.refused('cad_open', { project: dock.project });
      assert.equal(e.code, 'notFound');
      assert.ok(!JSON.stringify(e).includes('Đèn chung'), 'the other store shows through');
      assert.deepEqual(await projects(w), []);
      const state = beforeOpening(own);
      await w.close();
      return { ids: v.told.ids, code: e.code, told: v.what, emptyStoreIsTold: state.trouble.code };
    });
    await c.check('C10', 'Hai kho chép từ một nguồn, cùng đường dẫn, mở cùng lúc (như AppData bị chuyển hướng): mã kho trùng, mã phiên và địa chỉ lộ ra', async () => {
      const [mine, theirs] = [trial.at('Một đường dẫn'), trial.at('Bản riêng của ứng dụng')];
      const first = await open('C1', mine);
      const old = await first.call('cad_create_lightdock', { name: 'Có từ trước khi chép' });
      await first.close();
      copyTree(mine, theirs);
      if (process.platform !== 'linux' || p.wine) throw new CannotRun('chỉ dựng được trên Linux; hai kho cùng đường dẫn mở lần lượt có ở S07, còn MSIX thật cần Windows và ứng dụng thật');
      const unshare = ['/usr/bin/unshare', '/bin/unshare'].find((f) => existsSync(f));
      if (!unshare) throw new CannotRun('máy này không có lệnh unshare');
      // An administrator may have another view of the disk at once, another account where it may be one
      // to itself alone, which some systems do not let it.
      const apart = [['-m'], ['-r', '-m']].find((how) => {
        try {
          execFileSync(unshare, [...how, '/bin/sh', '-c', ':'], { stdio: 'ignore' });
          return true;
        } catch {
          return false;
        }
      });
      if (!apart) throw new CannotRun('tài khoản này không được tạo không gian mount riêng');
      // Another view of the disk for one process, as an application from the Store of Windows has it.
      const quote = (s) => `'${s.replaceAll("'", "'\\''")}'`;
      const line = `PATH=/usr/sbin:/usr/bin:/sbin:/bin mount --bind ${quote(theirs)} ${quote(mine)} && exec ${quote(p.mcp)} --data-dir ${quote(mine)}`;
      const w = await open('C1', mine);
      const other = await Wire.open(unshare, [...apart, '--propagation', 'private', '/bin/sh', '-c', line], { name: 'C2' });
      const v = await together(w, other);
      assert.equal(v.told.ids[0], v.told.ids[1], 'the code of the store told them apart');
      assert.deepEqual([v.state, v.code], [MISMATCH, 'STORE_TWIN']);
      // What was there before the copy is in both, and says nothing. What is made now is not.
      const shown = [];
      for (const x of [w, other]) shown.push(await clientSide(x).project(old.project));
      assert.deepEqual(shown[0], shown[1]);
      const d = await byDraft(clientSide(w), [clientSide(other)]);
      assert.deepEqual([d.state, d.code], [MISMATCH, 'DRAFT_UNSEEN']);
      const keys = [];
      for (const f of [mine, theirs]) {
        keep(f);
        keys.push(readFileSync(join(f, 'app.key'), 'utf8').trim());
      }
      assert.notEqual(keys[0], keys[1]);
      await Promise.all([w.close(), other.close()]);
      return { ...v.told, how: v.how, theOldProjectAlone: 'trùng, không chứng minh được gì', draft: d.code, twoKeys: true, verdict: `${v.state} ${v.code}`, todo: v.todo };
    });
    await c.check('C24', 'Mở lại một kho ở đúng cổng cũ: mã kho và địa chỉ đều trùng, mà số giữ từ lần trước vẫn không thành chứng cứ', async () => {
      // The same folder one after the other, so that both the code and the address may be used again.
      const at = trial.at('dùng lại');
      const w = await open('C1', at);
      const kept = await see(w);
      await w.close();
      const next = await open('C2', at, { options: ['--port', String(portOf(kept.url))] });
      const now = await see(next);
      await next.close();
      assert.deepEqual([now.id, now.url], [kept.id, kept.url]);
      const v = sameSession(kept, now, now);
      assert.equal(v.state, UNKNOWN, 'a reading that was kept is taken for a proof');
      return { id: now.id, address: now.url, both: 'trùng dù là hai lần mở khác nhau', rule: `${v.state} ${v.code}` };
    });

    await c.check('C11', 'Đường dẫn có dấu tiếng Việt, dấu cách, dấu nháy; thư mục làm việc bất kỳ', async () => {
      const seen = [];
      for (const cwd of [tmpdir(), dirname(process.execPath), trial.root]) {
        const w = await open('C4', store, { cwd });
        seen.push((await see(w)).id);
        await w.close();
      }
      assert.deepEqual(seen, [id, id, id]);
      return { folder: store, ids: seen };
    });
    await c.check('C12', '--data-dir tương đối: phép kiểm từ chối trước khi mở, vì kho sẽ đổi theo chỗ đứng', async () => {
      assert.equal(beforeOpening('kho/cad').trouble.code, 'PATH_NOT_ABSOLUTE');
      const [a, b] = [trial.at('đứng ở a'), trial.at('đứng ở b')];
      const ids = [];
      let warned = '';
      for (const cwd of [a, b]) {
        mkdirSync(cwd);
        const w = await Wire.open(...p.start(p.mcp, ['--data-dir', 'kho']), { cwd });
        ids.push((await see(w)).id);
        await w.close();
        warned = w.errors;
      }
      assert.notEqual(ids[0], ids[1]);
      assert.match(warned, /Give the whole path/);
      return { ids, serverWarns: true };
    });
    await c.check('C13', 'Cài bản mới ở thư mục khác: hai bản cùng kho, bỏ bản cũ thì bản mới chạy tiếp', async () => {
      await both();
      const next = trial.at('Cài đặt', 'bản 2');
      copyPrograms(p, next);
      const newer = { ...p, mcp: join(next, basename(p.mcp)) };
      const w = await open('C2', store, { from: newer });
      const v = must(await together(c1, w));
      const apps = [(await see(c1)).app, (await see(w)).app];
      if (p.studio) assert.notEqual(apps[0], apps[1]);
      await Promise.all([c1.close(), c2.close()]);
      assert.equal((await see(w)).id, id);
      assert.deepEqual((await w.call('cad_open', { project: dock.project })).project, dock.project);
      await w.close();
      [c1, c2] = [await open('C1', store), await open('C2', store)];
      await see(c1);
      return { apps, verdict: v.state };
    });
    await c.check('C14', 'Đổi cổng: người khác lấy mất cổng cũ thì địa chỉ đổi, mã dự án và mã kho không đổi', async () => {
      await both();
      const last = await see(c1);
      await Promise.all([c1.close(), c2.close()]);
      const port = portOf(last.url);
      const other = await stranger(port);
      [c1, c2] = [await open('C1', store), await open('C2', store)];
      await see(c1);
      const v = must(await together(c1, c2));
      const page = (await c2.call('cad_open', { project: dock.project })).page;
      await other.close();
      assert.notEqual(v.told.addresses[0], last.url);
      assert.ok(page.startsWith(v.told.addresses[0]));
      assert.equal(v.told.ids[0], id);
      return { before: last.url, after: v.told.addresses[0], page };
    });

    await c.check('C15', 'Bên đang phục vụ bị giết giữa lúc bên kia ghi: đọc lại nói đúng, không áp hai lần', async () => {
      await both();
      const runs = [];
      for (const after of [0, 3, 12, 40]) {
        const [a, b] = [await open('A', store), await open('B', store)];
        for (const w of [c1, c2]) if (w && !w.ended) await w.close();
        const owner = (await see(a)).serves ? a : b;
        const writer = owner === a ? b : a;
        await see(writer);
        const before = await writer.call('cad_open', { project: dock.project });
        const q = await writer.call('cad_propose', { project: dock.project, version: before.version, set: { 'shell.depth': before.draft.spec.shell.depth === 50 ? 51 : 50 }, label: 'giữa lúc ngắt' });
        const { answer } = writer.send('tools/call', { name: 'cad_apply', arguments: { project: dock.project, proposal: q.proposal, version: q.baseVersion } });
        if (after) await pause(after);
        await owner.kill();
        const r = await answer;
        const said = r.isError ? JSON.parse(r.content[0].text).error.code : 'applied';
        const now = await writer.call('cad_open', { project: dock.project });
        // Once or not at all, and what is read afterwards is what was answered, where it was known.
        assert.ok([before.version, before.version + 1].includes(now.version), `${before.version} → ${now.version}`);
        const applied = now.contentHash === q.contentHash;
        assert.equal(applied, now.version === before.version + 1);
        if (said === 'applied') assert.ok(applied);
        else assert.ok(['unsure', 'conflict', 'proposalGone'].includes(said), said);
        runs.push({ killedAfterMs: after, said, applied });
        await writer.close();
        keep(store);
      }
      [c1, c2] = [await open('C1', store), await open('C2', store)];
      await see(c1);
      return runs;
    });
    await c.check('C16', 'Sao kho rồi trả lại bản sao: cùng mã kho, đúng phiên bản cũ, không mất dự án', async () => {
      await both();
      const was = await c1.call('cad_open', { project: dock.project });
      await Promise.all([c1.close(), c2.close()]);
      const copy = trial.at('Bản sao kho');
      copyTree(store, copy);
      const files = contents(store);
      assert.ok(same(changes(files, contents(copy))));
      c1 = await open('C1', store);
      const q = await c1.call('cad_propose', { project: dock.project, version: was.version, set: { 'shell.height': was.draft.spec.shell.height + 2 }, label: 'sau khi sao' });
      await c1.call('cad_apply', { project: dock.project, proposal: q.proposal, version: q.baseVersion });
      await c1.close();
      for (const f of files) copyFileSync(join(copy, ...f.path.split('/')), join(store, ...f.path.split('/')));
      c1 = await open('C1', store);
      c2 = await open('C2', store);
      const now = await c1.call('cad_open', { project: dock.project });
      assert.deepEqual([now.version, now.contentHash], [was.version, was.contentHash]);
      assert.equal((await see(c1)).id, id);
      // The copy, opened where it lies, is another store with the same project in it.
      const w = await open('C5', copy);
      const v = await together(w, c1);
      assert.deepEqual([v.state, v.code], [MISMATCH, 'STORE_OTHER']);
      assert.equal((await w.call('cad_open', { project: dock.project })).contentHash, was.contentHash);
      await w.close();
      return { version: now.version, idOfTheCopy: v.told.ids[0] };
    });

    await c.check('C17', 'app.lock còn sót mà không ai giữ: mở được, tệp khóa vẫn ở đó', async () => {
      const at = trial.at('khóa còn sót');
      mkdirSync(at);
      writeFileSync(join(at, 'app.lock'), '');
      const w = await open('C6', at);
      assert.equal((await see(w)).serves, true);
      await w.close();
      assert.ok(existsSync(join(at, 'app.lock')));
      return { opened: true };
    });
    await c.check('C18', 'Kho đang bị một tiến trình treo giữ: báo mã, cách xử lý, không giành khóa', async () => {
      if (windows || p.wine) throw new CannotRun('Windows không có lệnh ngừng tạm một tiến trình; phần này chỉ chạy trên Linux và macOS');
      const at = trial.at('khóa đang giữ');
      const holder = await open('treo', at);
      await see(holder);
      process.kill(holder.pid, 'SIGSTOP');
      try {
        const w = await open('C7', at);
        const from = performance.now();
        const e = await w.refused('cad_list_projects');
        const code = codeOf(e);
        assert.deepEqual([e.code, code], ['shut', 'STORE_HELD']);
        const ms = Math.round(performance.now() - from);
        await w.close();
        return { code: e.code, afterMs: ms, told: trouble(code).todo };
      } finally {
        process.kill(holder.pid, 'SIGCONT');
        await holder.close();
      }
    });
    await c.check('C19', 'Kho chỉ đọc: báo không mở được, không tạo kho ở chỗ khác', async () => {
      const at = trial.at('Chỉ đọc');
      mkdirSync(at);
      const undo = readOnly(at);
      try {
        const w = await open('C8', at);
        const e = await w.refused('cad_create_lightdock', { name: 'Không ghi được' });
        assert.deepEqual([e.code, codeOf(e)], ['shut', 'STORE_SHUT']);
        assert.ok(e.recovery && e.workspace.folder);
        await w.close();
        assert.deepEqual(readdirSync(at), []);
        return { code: e.code, message: e.message };
      } finally {
        undo();
      }
    });
    await c.check('C20', 'Đường dẫn kho là một tệp: báo trước khi mở, và máy chủ cũng không đụng tệp', async () => {
      const at = trial.at('một tệp');
      writeFileSync(at, 'của ai đó');
      assert.equal(beforeOpening(at).trouble.code, 'STORE_NOT_A_FOLDER');
      const w = await open('C9', at);
      const e = await w.refused('cad_list_projects');
      await w.close();
      assert.equal(e.code, 'shut');
      assert.equal(readFileSync(at, 'utf8'), 'của ai đó');
      return { code: e.code };
    });

    if (!given.old) c.leave('C21', 'Ứng dụng bản cũ còn mở trên cùng kho: phải lộ ra', NOT_RUN, 'không nêu --old');
    else
      await c.check('C21', 'Ứng dụng bản cũ còn mở trên cùng kho: phải lộ ra', async () => {
        await both();
        const old = programs(given.old);
        const at = trial.at('Kho có bản cũ');
        const holder = await open('bản cũ', at, { from: old });
        await holder.call('cad_list_projects');
        const w = await open('bản mới', at);
        const mine = await build((await see(c1)).url);
        let told;
        try {
          const seen = await see(w);
          const theirs = await build(seen.url);
          assert.equal(seen.serves, false);
          assert.notEqual(theirs.sha256, mine.sha256, 'the two builds cannot be told apart by their pages');
          told = { answers: 'the old one', ...trouble('OLD_APP') };
        } catch (e) {
          if (!e.refused && !(e.code === 'shut')) throw e;
          assert.equal(codeOf(e), 'VERSION_OLDER');
          told = { answers: 'refused', ...trouble('VERSION_OLDER') };
        }
        await holder.close();
        // Once it is closed, the new one serves, with everything in it.
        const now = await see(w);
        assert.equal(now.serves, true);
        assert.equal((await build(now.url)).sha256, mine.sha256);
        await w.close();
        return { old: old.say(old.mcp, '--version'), ...told };
      });
    c.leave('C22', 'Hai tài khoản Windows trên cùng máy, mỗi tài khoản một kho', NOT_RUN, windows ? 'phép này không tạo tài khoản; cần làm tay với hai tài khoản có thật' : 'cần Windows và hai tài khoản có thật');

    await c.check('C23', 'Đóng hết: không tiến trình nào còn lại, stdout sạch', async () => {
      const all = stillRunning();
      for (const w of all) await w.close();
      assert.deepEqual(stillRunning(), []);
      assert.deepEqual(all.flatMap((w) => w.foreign), []);
      assert.equal(openStudios(), 0);
      return { closed: all.length, left: await trial.nothingLeft() };
    });
  } finally {
    await stopStudios();
    for (const w of stillRunning()) await w.kill();
    trial.remove();
  }
  return c.report({ clients: 'hai tiến trình MCP của phép kiểm, không phải Claude hay Codex', facts });
}

function copyPrograms(from, to) {
  mkdirSync(to, { recursive: true });
  for (const f of [from.mcp, from.studio].filter(Boolean)) {
    writeFileSync(join(to, basename(f)), readFileSync(f));
    if (!windows) chmodSync(join(to, basename(f)), 0o755);
  }
}

/** Takes the right to write in `folder` from this account, sees that it is gone, and gives back how to undo that. */
function readOnly(folder) {
  let undo;
  if (windows) {
    const icacls = (...args) => execFileSync(join(process.env.SystemRoot, 'System32', 'icacls.exe'), [folder, ...args], { stdio: 'ignore', windowsHide: true });
    const who = `${process.env.USERDOMAIN}\\${process.env.USERNAME}`;
    icacls('/deny', `${who}:(OI)(CI)(WD,AD)`);
    undo = () => icacls('/remove:d', who);
  } else {
    chmodSync(folder, 0o555);
    undo = () => chmodSync(folder, 0o755);
  }
  // An account may write all the same, as an administrator of Linux does: then nothing is learnt here.
  const trying = join(folder, 'thu-ghi');
  try {
    writeFileSync(trying, '');
  } catch {
    return undo;
  }
  undo();
  rmSync(trying);
  throw new CannotRun('quyền của thư mục không ngăn được tài khoản này ghi; chạy lại bằng tài khoản thường');
}

finish('two-clients', await twoClients(), given.out, [given.temp, given.programs, given.old]);
