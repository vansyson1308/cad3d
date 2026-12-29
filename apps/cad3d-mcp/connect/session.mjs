// Plate Studio, as a person has it open, and two clients: whether it can be told that all three work in
// one store, and that nothing else is ever taken for that. Every store is a new one under --temp.
//
//   node session.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--old PLACE]
//
// --old is an earlier build of the same two programs, one that does not yet tell which run of the
// workbench it is. PLACE, FOLDER and the exit code are as for probe.mjs, the result is `session.json`.
// `live.mjs` asks the same of a Studio that is open already.

import assert from 'node:assert/strict';
import { existsSync, mkdirSync, renameSync } from 'node:fs';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, NOT_RUN } from './checks.mjs';
import { byDraft } from './draft.mjs';
import { finish } from './finish.mjs';
import { MISMATCH, SAME, UNKNOWN, sameSession } from './judge.mjs';
import { fileOf, programs, trialFolder } from './place.mjs';
import { redactor } from './redact.mjs';
import { clientSide, compare, openStudios, pageSide, stopStudios, studio } from './sides.mjs';
import { copyTree, storeCode } from './store.mjs';
import { Wire, stillRunning } from './wire.mjs';
import { build, freePort, portOf, stranger } from './workbench.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, old: text } }).values;
  if (!given.programs || !given.temp) throw new Error('--programs and --temp are needed');
} catch (e) {
  console.error(`${e.message}\nnode session.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--old PLACE]`);
  process.exit(2);
}

async function sessions() {
  const trial = trialFolder(given.temp);
  const clean = redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, ...(given.old && { '<bản cũ>': given.old }) });
  const facts = {};
  const c = new Checks('session', clean, async () => {
    for (const w of stillRunning()) await w.kill();
    await stopStudios();
  });
  const p = programs(given.programs);
  if (!p.studio) {
    c.leave('S00', 'Chương trình để thử', 'BLOCKED', 'không có plate-studio bên cạnh cad3d-mcp');
    trial.remove();
    return c.report({ facts });
  }
  facts.programs = { version: p.say(p.mcp, '--version'), 'cad3d-mcp': fileOf(p.mcp), 'plate-studio': fileOf(p.studio) };
  const client = async (name, folder, { from = p, options = [] } = {}) => clientSide(await Wire.open(...from.start(from.mcp, ['--data-dir', from.seen(folder), ...options]), { name }));
  /** Closes clients and Studios, whichever are given. */
  const close = async (...sides) => {
    for (const s of sides) await (s.w ? s.w.close() : s.stop());
  };
  const store = trial.at("Kho 'chung' ba bên", 'cad');
  mkdirSync(store, { recursive: true });

  // Whether this build tells its run through a client. One that does not is held to less, and is told so.
  let tells = false;
  /** That two sides are in one store: by the run, or where this build cannot say, by nothing less than that nothing speaks against it. */
  const one = (v) => {
    if (v.state === SAME || (!tells && v.code === 'RUN_MISSING')) return v;
    throw Object.assign(new Error(JSON.stringify(v.told)), { trouble: v.code });
  };
  const two = (v, code) => {
    assert.deepEqual([v.state, v.code], [MISMATCH, code], JSON.stringify(v.told));
    return v;
  };

  try {
    await c.check('S01', 'Studio mở trước, client nối vào: cùng mã phiên, cùng địa chỉ, cùng mã kho', async () => {
      const [s, c1] = [await studio(p, store), await client('C1', store)];
      const seen = [await s.see(), await c1.see()];
      tells = Boolean(seen[1].run);
      const v = one(await compare(s, c1, { expected: seen[0].id }));
      facts.identity = { state: v.state, how: v.how, code: v.code };
      if (!tells) {
        const d = await byDraft(c1, [s]);
        assert.equal(d.state, SAME);
        facts.identity = { state: d.state, how: d.how, code: null };
      } else assert.match(seen[1].run, /^[0-9a-f]{16}$/);
      facts.clientTellsItsRun = tells;
      await close(c1, s);
      return { ...v, decidedBy: facts.identity.how };
    });

    await c.check('S02', 'Cách viết địa chỉ: phần sau #, tham số và localhost không làm lệch; địa chỉ lạ thì chưa kết luận và không bị gọi tới', async () => {
      const [s, c1] = [await studio(p, store), await client('C1', store)];
      const [port, other] = [portOf(s.url), await stranger()];
      const told = {};
      const see = async (name, url) => {
        const v = await compare(pageSide(url), c1);
        told[name] = v.code ? `${v.state} ${v.code}` : v.state;
        return v;
      };
      for (const [name, url] of Object.entries({ 'như client nêu': s.url, 'có đường dẫn, tham số và phần sau #': `${s.url}dock.html?x=1#project=d-000000000000&sample=2`, localhost: `http://localhost:${port}/`, 'localhost có phần sau #': `http://localhost:${port}/#project=d-000000000000` })) one(await see(name, url));
      for (const [name, url] of Object.entries({ 'IPv6 [::1]': `http://[::1]:${port}/`, https: `https://127.0.0.1:${port}/`, 'có tên người dùng': `http://a:b@127.0.0.1:${port}/`, 'tên máy khác': `http://studio.invalid:${port}/`, 'tên giống localhost': `http://localhost.invalid:${port}/`, 'không phải địa chỉ': 'kho của tôi' }))
        assert.deepEqual([(await see(name, url)).code, told[name].split(' ')[0]], ['ADDRESS_ODD', UNKNOWN], name);
      // A program that is no workbench, at another port: nothing is open there, so nothing is said.
      assert.equal((await see('cổng của chương trình khác', `http://127.0.0.1:${other.port}/`)).code, 'PAGE_CLOSED');
      assert.ok(other.asked > 0);
      await other.close();
      assert.equal((await see('cổng không ai nghe', `http://127.0.0.1:${await freePort()}/`)).code, 'PAGE_CLOSED');
      await close(c1, s);
      return told;
    });

    let dock;
    await c.check('S03', 'Bản nháp thử tên ngẫu nhiên: Studio và hai client đọc cùng mã, phiên bản, contentHash; đổi một số rồi trả lại, bên nào cũng thấy', async () => {
      const [s, c1, c2] = [await studio(p, store), await client('C1', store), await client('C2', store)];
      const v = await byDraft(c1, [s, c2], c2);
      assert.equal(v.state, SAME, v.code);
      dock = v.told.project;
      await close(c1, c2, s);
      return v.told;
    });

    await c.check('S04', 'Studio mở lại: bằng chứng cũ hết hiệu lực, mã phiên mới, dự án còn nguyên', async () => {
      const s = await studio(p, store);
      const kept = await s.see();
      const was = await s.project(dock);
      await close(s);
      const [again, c1] = [await studio(p, store, ['--port', String(portOf(s.url))]), await client('C1', store)];
      const now = await again.see();
      assert.equal(now.url, kept.url, 'the port is not used again: this shows nothing');
      assert.notEqual(now.run, kept.run, 'a new run under the code of the old one');
      // The one reading that was kept, and two new ones: the same address and the same id, and no verdict.
      const old = sameSession(kept, await c1.see(), await again.see());
      assert.deepEqual([old.state, old.code], [UNKNOWN, 'SESSION_CHANGED']);
      one(await compare(again, c1));
      for (const side of [again, c1]) {
        const p = await side.project(dock);
        assert.deepEqual([p.version, p.contentHash], [was.version, was.contentHash]);
      }
      await close(c1, again);
      return { runs: [kept.run, now.run], address: now.url, keptReading: `${old.state} ${old.code}`, project: { id: dock, version: was.version, contentHash: was.contentHash } };
    });

    await c.check('S05', 'Kho chép từ trước khi chạy: dự án cũ trùng mã, phiên bản và contentHash mà vẫn là hai kho; nháp mới thì lộ', async () => {
      const copy = trial.at('Bản chép có trước', 'cad');
      copyTree(store, copy);
      assert.equal(storeCode(copy), storeCode(store));
      const [s, c1] = [await studio(p, store), await client('C1', copy)];
      const [a, b] = [await s.project(dock), await c1.project(dock)];
      assert.deepEqual([b.name, b.version, b.contentHash], [a.name, a.version, a.contentHash], 'the copy does not hold the same project');
      const v = two(await compare(s, c1), 'STORE_OTHER');
      const d = await byDraft(c1, [s]);
      two(d, 'DRAFT_UNSEEN');
      await close(c1, s);
      return { theOldProjectAlone: 'trùng, không chứng minh được gì', verdict: `${v.state} ${v.code}`, by: v.how, draft: `${d.state} ${d.code}` };
    });

    await c.check('S06', 'Hai kho ở hai cổng cùng lúc, rồi một cổng dùng lại cho kho kia: chỉ so địa chỉ sẽ kết luận sai', async () => {
      const other = trial.at('Kho khác', 'cad');
      const [s, c1] = [await studio(p, store), await client('C1', other)];
      const first = await s.see();
      const both = two(await compare(s, c1), 'STORE_OTHER');
      assert.notEqual(both.told.addresses[0], both.told.addresses[1]);
      await close(c1, s);
      const c2 = await client('C2', other, { options: ['--port', String(portOf(first.url))] });
      const later = await c2.see();
      // What was read a moment ago and what is read now name one address, and are two stores.
      assert.equal(later.url, first.url);
      assert.notEqual(later.id, first.id);
      const v = sameSession(first, later, await pageSide(first.url).see());
      assert.deepEqual([v.state, v.code], [UNKNOWN, 'SESSION_CHANGED']);
      await close(c2);
      return { together: `${both.state} ${both.code}`, addressUsedAgain: later.url, addressAlone: 'trùng dù là hai kho', rule: `${v.state} ${v.code}` };
    });

    await c.check('S07', 'Hai kho lần lượt ở cùng đường dẫn, cùng cổng: mã kho, thư mục, địa chỉ và dự án cũ đều trùng, chỉ mã phiên và nháp mới phân biệt được', async () => {
      const at = trial.at('Một đường dẫn', 'cad');
      const next = trial.at('Bản sẽ thế chỗ');
      copyTree(store, at);
      copyTree(store, next);
      const s = await studio(p, at);
      const first = await s.see();
      const c1 = await client('C1', at);
      const { told } = await byDraft(c1, [s]);
      await close(c1, s);
      renameSync(at, trial.at('Bản đã dời đi'));
      renameSync(next, at);
      const again = await studio(p, at, ['--port', String(portOf(first.url))]);
      const later = await again.see();
      assert.deepEqual([later.id, later.folder, later.url], [first.id, first.folder, first.url], 'this shows nothing: something else told them apart');
      assert.equal((await again.project(dock)).contentHash, (await s.project(dock)).contentHash);
      assert.notEqual(later.run, first.run);
      const v = sameSession(first, later, await again.see());
      assert.equal(v.state, UNKNOWN);
      assert.equal(await again.project(told.project), null, 'the draft of the one store is in the other');
      await close(again);
      return { ids: [first.id, later.id], addresses: [first.url, later.url], runs: [first.run, later.run], idAndAddressAlone: 'trùng dù là hai kho', rule: `${v.state} ${v.code}`, draft: 'không có ở kho kia' };
    });

    await c.check('S08', 'Chỉ một bên đang mở: chưa kết luận, không mở thêm kho và không tạo thư mục nào', async () => {
      const lost = trial.at('Kho gõ sai', 'cad');
      const [s, c1] = [await studio(p, store), await client('C1', lost, { options: ['--read-only'] })];
      const v = await compare(s, c1);
      assert.deepEqual([v.state, v.code], [UNKNOWN, 'PAGE_CLOSED']);
      assert.equal(existsSync(lost), false);
      await close(s);
      const w = await compare(pageSide(s.url), c1);
      assert.deepEqual([w.state, w.code], [UNKNOWN, 'PAGE_CLOSED'], 'nobody is open, and yet something is said');
      await close(c1);
      return { oneOpen: `${v.state} ${v.code}`, noneOpen: `${w.state} ${w.code}` };
    });

    await c.check('S09', 'Ba bên mở theo sáu thứ tự: luôn một phiên; mở chéo, đổi một số, đề xuất cũ bị từ chối, đóng rồi mở lại vẫn đúng contentHash', async () => {
      const at = trial.at('Kho sáu thứ tự', 'cad');
      const orders = ['Studio C1 C2', 'Studio C2 C1', 'C1 Studio C2', 'C2 Studio C1', 'C1 C2 Studio', 'C2 C1 Studio'];
      const runs = new Set();
      let id;
      let last;
      for (const order of orders) {
        const by = {};
        for (const n of order.split(' ')) {
          by[n] = n === 'Studio' ? await studio(p, at) : await client(n, at);
          // A client opens the store with its first call, and that is the moment it takes its place.
          await by[n].see();
        }
        const { Studio: s, C1: c1, C2: c2 } = by;
        for (const pair of [[s, c1], [s, c2], [c1, c2]]) one(await compare(...pair));
        runs.add((await s.see()).run);
        id ??= (await c1.call('cad_create_lightdock', { name: 'Sáu thứ tự' })).project;
        const before = await c2.call('cad_open', { project: id });
        if (last) assert.deepEqual([before.version, before.contentHash], [last.version, last.contentHash], order);
        const set = (what, by) => ({ project: id, version: before.version, set: { [`shell.${what}`]: before.draft.spec.shell[what] + by } });
        const stale = await c1.call('cad_propose', { ...set('depth', 1), label: 'C1: đề xuất sẽ cũ' });
        const q = await c2.call('cad_propose', { ...set('width', 1), label: 'C2: đổi một số' });
        last = await c2.call('cad_apply', { project: id, proposal: q.proposal, version: q.baseVersion });
        assert.equal((await c1.w.refused('cad_apply', { project: id, proposal: stale.proposal, version: stale.baseVersion })).code, 'conflict');
        for (const side of [s, c1, c2]) {
          const seen = await side.project(id);
          assert.deepEqual([seen.version, seen.contentHash], [last.version, last.contentHash], `${side.name}, ${order}`);
        }
        for (const n of order.split(' ')) await close(by[n]);
      }
      assert.equal(runs.size, orders.length, 'two runs told the same code');
      return { orders, project: id, version: last.version, contentHash: last.contentHash };
    });

    await c.check('S10', 'Bên giữ bàn làm việc bị tắt, bên còn lại tiếp quản: mã phiên đổi, đọc mới thì vẫn cùng kho, dự án còn nguyên', async () => {
      const [c1, c2] = [await client('C1', store), await client('C2', store)];
      const kept = await pageSide((await c1.see()).url).see();
      await c2.see();
      const was = await c2.project(dock);
      await c1.w.kill();
      const now = await c2.see();
      assert.equal(now.serves, true);
      const s = pageSide(now.url);
      const { run } = await s.see();
      assert.notEqual(run, kept.run);
      assert.equal(sameSession(kept, now, await s.see()).state, UNKNOWN);
      one(await compare(s, c2));
      assert.deepEqual(await s.project(dock), was);
      await close(c2);
      return { runs: [kept.run, run], project: dock };
    });

    if (!given.old) c.leave('S11', 'Bản cũ và bản mới trên một máy: thiếu mã phiên thì chưa kết luận, nháp thử quyết định, bản cũ lộ ra', NOT_RUN, 'không nêu --old');
    else
      await c.check('S11', 'Bản cũ và bản mới trên một máy: thiếu mã phiên thì chưa kết luận, nháp thử quyết định, bản cũ lộ ra', async () => {
        const old = programs(given.old);
        const at = trial.at('Kho hai bản', 'cad');
        const told = { old: fileOf(old.mcp).sha256 };
        for (const [name, holds, joins] of [['bản cũ giữ bàn làm việc', old, p], ['bản mới giữ bàn làm việc', p, old]]) {
          const [s, c1] = [await studio(holds, at), await client('C1', at, { from: joins })];
          let seen;
          try {
            await c1.call('cad_list_projects');
            seen = await c1.see();
          } catch (e) {
            // From before round 8 or so, another version is refused, and nothing is compared.
            if (e.code !== 'shut') throw e;
            told[name] = 'từ chối nối: khác phiên bản';
            await close(c1, s);
            continue;
          }
          const v = await compare(s, c1);
          if (seen.run) assert.equal(v.state, SAME, v.code);
          else assert.deepEqual([v.state, v.code], [UNKNOWN, 'RUN_MISSING']);
          const d = await byDraft(c1, [s]);
          assert.equal(d.state, SAME);
          told[name] = { clientTellsItsRun: Boolean(seen.run), verdict: v.code ? `${v.state} ${v.code}` : v.state, draft: d.state, page: (await build(s.url)).sha256 };
          await close(c1, s);
        }
        const pages = Object.values(told).map((x) => x.page).filter(Boolean);
        if (pages.length === 2 && fileOf(old.studio).sha256 !== fileOf(p.studio).sha256) assert.notEqual(pages[0], pages[1], 'the page of the old build cannot be told from that of the new one');
        return told;
      });

    await c.check('S12', 'Đóng hết: không tiến trình nào còn lại, stdout sạch', async () => {
      const all = stillRunning();
      for (const w of all) await w.close();
      assert.deepEqual([stillRunning().length, openStudios()], [0, 0]);
      assert.deepEqual(all.flatMap((w) => w.foreign), []);
      return { closed: all.length, left: await trial.nothingLeft() };
    });
  } catch (e) {
    if (!(e instanceof CannotRun)) throw e;
  } finally {
    await stopStudios();
    for (const w of stillRunning()) await w.kill();
    trial.remove();
  }
  return c.report({ clients: 'hai tiến trình MCP của phép kiểm, không phải Claude hay Codex', facts });
}

finish('session', await sessions(), given.out, [given.temp, given.programs, given.old]);
