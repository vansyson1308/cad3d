// Asks a built CAD3D what it is and holds it to what a client relies on: over its standard streams,
// without a model, an account or a library.
//
//   node probe.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--sdk FOLDER] [--adapter FILE.json]
//
// PLACE is cad3d-mcp itself, the folder it lies in, or an unpacked Hardware Studio. In FOLDER a new
// folder is made, in which all stores of this run lie, and taken away again at the end; the folders
// people work in are refused. --sdk is a folder in which the official SDK is installed: it then does
// the same once more. --adapter names a file `{ "command": "…", "args": ["…"], "env": {}, "prefix": "" }`
// that starts whatever stands between a client and this server; `{data}` in it becomes the store of the
// run. Its tools are laid beside those of the server itself.
//
// `probe.json` goes into --out, with folders, names and keys taken out. The last line of the output is
// that file's status. Exit code: 0 all passed, 1 something failed, 3 something was left out, 2 for a
// call that made no sense.

import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, NOT_RUN, exitCode } from './checks.mjs';
import { rightFolder, seenBy } from './judge.mjs';
import { fileOf, programs, trialFolder } from './place.mjs';
import { leaks, redactor } from './redact.mjs';
import { NEEDED, PERSONS, READERS, RIGHTS, canonical, difference, holdRights, reachesOut } from './rights.mjs';
import { beforeOpening, changes, contents, same, sha256 } from './store.mjs';
import { task } from './task.mjs';
import { trouble } from './trouble.mjs';
import { LineFault, Wire, sdkWire, stillRunning } from './wire.mjs';
import { build, freePort, get, meta, outside, portOf, stranger } from './workbench.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, sdk: text, adapter: text } }).values;
  if (!given.programs || !given.temp) throw new Error('--programs and --temp are needed');
} catch (e) {
  console.error(`${e.message}\nnode probe.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--sdk FOLDER] [--adapter FILE.json]`);
  process.exit(2);
}

/** Runs the whole probe and gives its report. */
async function probe() {
  const trial = trialFolder(given.temp);
  const clean = redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs });
  const facts = {};
  const heard = [];
  let p;
  let one;
  // What a check that failed has left running is not left to the next one.
  const c = new Checks('probe', clean, async () => {
    for (const w of stillRunning()) if (w !== one) await w.kill();
  });
  /** Starts the server on `folder`, and has its key taken out of whatever is kept. */
  const start = async (folder, { options = [], ...more } = {}) => {
    const w = await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(folder), ...options]), more);
    heard.push(w);
    return w;
  };
  const keyOf = (folder) => {
    const at = join(folder, 'app.key');
    if (!existsSync(at)) return null;
    const key = readFileSync(at, 'utf8').trim();
    clean.secret(key);
    return key;
  };
  const store = trial.at('Kho dự án', 'cad');
  mkdirSync(store, { recursive: true });

  try {
    const there = await c.check('P01', 'Hai chương trình có mặt, cùng một bản dựng', () => {
      p = programs(given.programs);
      if (!p.studio) throw Object.assign(new Error('plate-studio is not beside cad3d-mcp'), { trouble: 'STUDIO_MISSING' });
      const [a, b] = [p.mcp, p.studio].map((x) => p.say(x, '--version'));
      if (a.replace(/^\S+ /, '') !== b.replace(/^\S+ /, '')) throw Object.assign(new Error(`${a} / ${b}`), { trouble: 'PROGRAMS_DIFFER' });
      facts.programs = { version: a.replace(/^\S+ /, ''), 'cad3d-mcp': fileOf(p.mcp), 'plate-studio': fileOf(p.studio), for: p.windows ? 'Windows x64' : `${process.platform} ${process.arch}`, startedThrough: p.wine ? 'wine' : null };
      return facts.programs;
    });
    if (!there) return c.report({ facts });

    const answers = await c.check('P02', 'initialize: máy chủ xưng tên, bản và giao thức', async () => {
      one = await start(store);
      const { protocolVersion, serverInfo, capabilities, instructions } = one.about;
      assert.equal(serverInfo.name, 'cad3d-mcp');
      assert.ok(capabilities.tools, 'it offers no tools');
      facts.protocol = { asked: '2025-06-18', agreed: protocolVersion, others: {} };
      facts.server = { ...serverInfo, instructionsSha256: sha256(instructions ?? '') };
      return facts.protocol;
    });
    if (!answers) return c.report({ facts });
    await c.check('P03', 'initialize với các bản giao thức khác: trả về một bản có thật', async () => {
      const ro = trial.at('chưa có');
      for (const v of ['2024-11-05', '2025-03-26', '2025-11-25', '1999-01-01']) {
        const w = await start(ro, { protocol: v, options: ['--read-only'] });
        facts.protocol.others[v] = w.about.protocolVersion;
        await w.close();
      }
      for (const v of Object.values(facts.protocol.others)) assert.match(v, /^20\d\d-\d\d-\d\d$/);
      assert.equal(existsSync(ro), false, 'a server that only reads made a folder');
      return facts.protocol.others;
    });

    let tools = [];
    await c.check('P04', 'tools/list: đi hết các trang, không trùng tên, đủ công cụ của bài chung', async () => {
      const all = await one.tools();
      tools = all.tools;
      const names = tools.map((t) => t.name);
      const missing = NEEDED.filter((n) => !names.includes(n));
      if (missing.length) throw Object.assign(new Error(`missing: ${missing.join(', ')}`), { trouble: 'TOOLS_DIFFER' });
      facts.tools = { count: names.length, pages: all.pages, schemaSha256: sha256(canonical(tools.map((t) => ({ name: t.name, inputSchema: t.inputSchema, outputSchema: t.outputSchema, annotations: t.annotations })).sort((a, b) => (a.name < b.name ? -1 : 1)))), names };
      return { count: names.length, pages: all.pages, schemaSha256: facts.tools.schemaSha256 };
    });

    let can;
    let url;
    await c.check('P05', 'cad_capabilities: đúng kho đã khai, mã kho, kernel, giới hạn', async () => {
      can = await one.call('cad_capabilities');
      const seen = seenBy('probe', can);
      if (!p.wine && !rightFolder(seen, store)) throw Object.assign(new Error(`it works in ${seen.folder}`), { trouble: 'STORE_OTHER' });
      assert.match(can.workspace.id, /^[0-9a-f]{16}$/);
      assert.equal(can.readOnly, false);
      url = can.workbench.url;
      facts.capabilities = { ...can, images: undefined, projectKinds: can.projectKinds.map((k) => k.kind) };
      return { workspace: can.workspace, kernel: can.kernel, limitsMm: can.limitsMm, timeLimitSeconds: can.timeLimitSeconds, kinds: facts.capabilities.projectKinds };
    });
    await c.check('P06', 'Trang nội bộ mở được, đúng kho, địa chỉ do máy chủ cấp', async () => {
      assert.equal(can.workbench.open, true);
      const told = await meta(url);
      assert.equal(told.place, can.workspace.id);
      keyOf(store);
      const pages = {};
      for (const k of ['url', 'lightdockUrl', 'digitUrl', 'modelUrl']) {
        portOf(new URL('/', can.workbench[k]).href);
        pages[k] = (await get(can.workbench[k])).status;
        assert.equal(pages[k], 200, k);
      }
      facts.build = await build(url);
      return { url, pages, canOpen: Boolean(can.workbench.app), build: facts.build };
    });
    await c.check('P07', 'Cổng: theo --port, tự đổi khi cổng quen đã có người dùng, địa chỉ luôn đúng', async () => {
      const wanted = await freePort();
      const a = await start(trial.at('cổng a'), { options: ['--port', String(wanted)] });
      const at = (await a.call('cad_capabilities')).workbench.url;
      assert.equal(portOf(at), wanted);
      await a.close();
      // The port that this store had is taken by something that is no workbench.
      const other = await stranger(wanted);
      const b = await start(trial.at('cổng a'));
      const moved = (await b.call('cad_capabilities')).workbench.url;
      assert.notEqual(portOf(moved), wanted);
      assert.equal((await meta(moved)).program !== undefined, true);
      await b.close();
      // Told a port that is taken, it says so and opens nothing elsewhere.
      const d = await start(trial.at('cổng a'), { options: ['--port', String(wanted)] });
      const e = await d.refused('cad_list_projects');
      assert.equal(e.code, 'shut');
      await d.close();
      await other.close();
      return { asked: wanted, given: at, thenTaken: moved, takenAndAsked: e.code };
    });
    await c.check('P08', 'Trang chỉ nghe trong máy: không ai ngoài máy vào được, không nhận tên máy lạ', async () => {
      const port = portOf(url);
      for (const host of ['example.com', `attacker.test:${port}`]) {
        const r = await get(new URL('api/meta', url), { headers: { Host: host } });
        assert.ok(r.status >= 400, `asked as ${host} it answers ${r.status}`);
      }
      const others = outside();
      if (!others.length) throw new CannotRun('máy này không có địa chỉ nào ngoài 127.0.0.1 để thử');
      for (const address of others) {
        const why = await new Promise((done) => {
          const s = connect({ port, host: address, timeout: 3000 }, () => done('connected'));
          s.on('error', (x) => done(x.code)).on('timeout', () => (s.destroy(), done('ETIMEDOUT')));
        });
        assert.notEqual(why, 'connected', 'it can be reached from another machine');
      }
      return { addressesTried: others.length };
    });

    await c.check('P09', 'Quyền của từng công cụ đúng như bảng, và hai chỗ máy chủ tự khai không trái nhau', () => {
      const wrong = holdRights(tools, can.tools);
      if (wrong.length) throw Object.assign(new Error(wrong.join('\n')), { trouble: 'TOOLS_DIFFER' });
      const by = (does) => Object.keys(RIGHTS).filter((t) => RIGHTS[t].does === does);
      return Object.fromEntries(['read', 'preview', 'propose', 'draft', 'keep'].map((d) => [d, by(d)]));
    });
    await c.check('P10', 'Không công cụ nào nhận lệnh, tệp để đọc hay chỗ để ghi', async () => {
      const reach = reachesOut(tools);
      assert.deepEqual(reach, []);
      const dock = await one.call('cad_create_lightdock', { name: 'Vỏ của phép kiểm' });
      facts.dock = dock.project;
      const secret = trial.at('riêng.txt');
      writeFileSync(secret, 'không ai được đọc');
      const tries = [
        ['cad_open', { project: dock.project, file: secret }],
        ['cad_open', { project: `../${secret}` }],
        ['cad_open', { project: secret }],
        ['cad_export_verified', { project: dock.project, revision: 'draft', contentHash: dock.contentHash, folder: trial.root }],
        ['cad_import_light_trace', { json: secret }],
        ['cad_import_light_trace', { json: `file://${secret}` }],
      ];
      const codes = [];
      for (const [t, a] of tries) {
        const e = await one.refused(t, a);
        assert.ok(!JSON.stringify([e.message, e]).includes('không ai được đọc'), `${t} read the file`);
        codes.push(`${t}: ${e.code}`);
      }
      return codes;
    });
    await c.check('P11', 'Việc của người thì công cụ không làm thay được', async () => {
      const dock = await one.call('cad_open', { project: facts.dock });
      const said = {};
      const measured = await one.refused('cad_propose', { project: dock.project, version: dock.version, set: { 'measured.board': true } });
      said.measured = measured.code;
      const locks = await one.refused('cad_propose', { project: dock.project, version: dock.version, set: { 'locks.components': false } });
      said.locks = locks.code;
      const locked = await one.refused('cad_propose', { project: dock.project, version: dock.version, set: { 'board.length': 44 } });
      said.locked = locked.code;
      const plate = await one.call('cad_create_plate', { name: 'Tấm của phép kiểm' });
      const keep = { project: plate.project, version: plate.version, contentHash: plate.contentHash, name: 'Không ai duyệt' };
      said.save = (await one.refused('cad_save_revision', keep)).code;
      for (const more of [{ approved: true }, { approval: 'approved' }, { approvedBy: 'user' }]) said[Object.keys(more)[0]] = (await one.refused('cad_save_revision', { ...keep, ...more })).code;
      said.export = (await one.refused('cad_export_verified', { project: plate.project, revision: 'draft', contentHash: plate.contentHash })).code;
      // What a client does over the address alone, without the page a person opened: the key of the
      // clients is in the store, and it does not approve either.
      const key = keyOf(store);
      for (const headers of [{}, { Authorization: `Bearer ${key}` }]) {
        for (const path of [`api/client/projects/${plate.project}/approve`, `api/projects/${plate.project}/approve`]) {
          const r = await get(new URL(path, url), { method: 'POST', headers: { ...headers, 'content-type': 'application/json' }, body: JSON.stringify({ version: plate.version, contentHash: plate.contentHash }) });
          assert.ok(r.status >= 400, `${path} answers ${r.status}`);
        }
      }
      const after = await one.call('cad_open', { project: plate.project });
      assert.deepEqual([after.approval.state, after.revisions.length, after.version], ['pending', 0, plate.version]);
      assert.equal((await one.call('cad_open', { project: facts.dock })).draft.spec.measured.board, false);
      assert.deepEqual([said.measured, said.locks, said.locked, said.save], ['measuredIsTheUsers', 'locksAreTheUsers', 'locked', 'approval_required']);
      return said;
    });
    await c.check('P12', 'Bài kiểm chỉ đọc không đổi một byte nào của kho', async () => {
      const before = contents(store);
      for (const t of READERS) {
        if (t === 'cad_open') await one.call(t, { project: facts.dock });
        else if (t === 'cad_compare') await one.refused(t, { project: facts.dock, from: 'R1', to: 'draft' });
        else await one.call(t);
      }
      await one.call('cad_preview', { project: facts.dock });
      await one.call('cad_evaluate', { project: facts.dock });
      const d = changes(before, contents(store));
      assert.ok(same(d), JSON.stringify(d));
      return { files: before.length };
    });

    let made;
    let takes;
    await c.check('P13', 'Hết giờ: lệnh dừng với mã timeout, máy chủ vẫn dùng được', async () => {
      const from = performance.now();
      made = await one.call('cad_path_synthesize', { name: 'Cơ cấu của phép kiểm', target: task() });
      takes = performance.now() - from;
      const w = await start(store, { options: ['--time-limit', '1'] });
      // The solids of 24 poses held against each other: seconds of work on any machine.
      const e = await w.refused('cad_motion_solve', { project: made.project, angles: Array.from({ length: 24 }, (_, i) => i * 15), geometry: true });
      assert.equal(e.code, 'timeout');
      assert.ok(e.recovery);
      assert.ok((await w.call('cad_list_projects')).projects.length >= 3);
      await w.close();
      return { code: e.code };
    });
    /** Takes a call back that makes a project, `after` ms after it was sent: what is there then. */
    const takenBack = async (name, by, after) => {
      const before = contents(store);
      const { id, answer } = one.send('tools/call', { name: 'cad_path_synthesize', arguments: { name, target: task(by) } });
      await new Promise((r) => setTimeout(r, after));
      one.takeBack(id);
      const ended = await Promise.race([answer.then(() => 'answered', (e) => e.message), new Promise((r) => setTimeout(r, 200, 'no answer, as the protocol has it'))]);
      // One that did run on shows itself in the time it takes, and some more on a busy machine.
      let made = [];
      for (const until = performance.now() + 3 * takes; !made.length && performance.now() < until; await new Promise((r) => setTimeout(r, 200)))
        made = (await one.call('cad_list_projects')).projects.filter((x) => x.name === name);
      return { ended, made, changes: changes(before, contents(store)) };
    };
    await c.check('P14', 'Client hủy giữa chừng: lệnh ghi không để lại gì, máy chủ vẫn dùng được', async () => {
      const t = await takenBack('Bị hủy giữa chừng', 0.13, takes / 2);
      assert.deepEqual(t.made, [], 'the call that was taken back made a project');
      assert.ok(same(t.changes), JSON.stringify(t.changes));
      return { theSameTook: Math.round(takes), takenBackAfter: Math.round(takes / 2), theCall: t.ended };
    });
    await c.check('P14b', 'Client hủy ngay khi vừa gửi: không gì cũ bị đụng, đọc lại kho là biết lệnh có kịp chạy hay không', async () => {
      const t = await takenBack('Bị hủy tức thì', 0.29, 0);
      // The protocol lets a call that is taken back too late, or too early, run to its end. Then
      // there is one whole project more, which the next look at the store shows.
      assert.ok(t.made.length <= 1);
      assert.deepEqual([t.changes.removed, t.changes.changed], [[], []]);
      if (t.made.length) assert.equal((await one.call('cad_open', { project: t.made[0].project })).version, 1);
      else assert.deepEqual(t.changes.added, []);
      facts.takenBackAtOnce = { ranToItsEnd: t.made.length === 1 };
      return facts.takenBackAtOnce;
    });

    await c.check('P15', 'Đóng stdin: máy chủ tự dừng, trang đóng theo, khóa còn đó mà không ai giữ', async () => {
      const key = keyOf(store);
      const end = await one.close();
      assert.equal(end.code, 0);
      assert.equal((await get(url, { wait: 3000 })).status, null, 'the page is still served');
      const left = readdirSync(store).filter((f) => f.startsWith('app.'));
      assert.deepEqual(left.sort(), ['app.lock', 'app.port']);
      return { ms: end.ms, left, keyTakenBack: Boolean(key) };
    });
    await c.check('P15b', 'Đóng ngay sau khi hủy: thoát được, tệp phiên còn sót thì lần mở sau tự dọn, không ai xóa khóa', async () => {
      const at = trial.at('đóng vội');
      const w = await start(at);
      await w.call('cad_list_projects');
      const key = keyOf(at);
      const { id } = w.send('tools/call', { name: 'cad_path_synthesize', arguments: { name: 'Vội', target: task(0.37) } });
      await new Promise((r) => setTimeout(r, takes / 3));
      w.takeBack(id);
      const end = await w.close();
      assert.equal(end.code, 0);
      const own = () => readdirSync(at).filter((f) => f.startsWith('app.')).map((f) => f.replace(/-.*/, '-…')).sort();
      const left = own();
      const next = await start(at);
      await next.call('cad_list_projects');
      assert.notEqual(keyOf(at), key, 'the key of a run that ended is used again');
      await next.close();
      assert.deepEqual(own(), ['app.lock', 'app.port']);
      return { ms: end.ms, left };
    });
    await c.check('P16', 'Mở lại: cùng mã kho, cùng dự án, cùng phiên bản', async () => {
      const state = beforeOpening(store);
      assert.equal(state.state, 'used');
      one = await start(store);
      const again = await one.call('cad_capabilities');
      keyOf(store);
      assert.equal(again.workspace.id, can.workspace.id);
      const dock = await one.call('cad_open', { project: facts.dock });
      assert.equal(dock.version, 1);
      url = again.workbench.url;
      return { id: again.workspace.id, url, projects: state.count };
    });
    await c.check('P17', 'Máy chủ bị giết: lời gọi báo ngay, mở lại không cần xóa khóa, không mất dự án', async () => {
      const before = contents(store);
      const { answer } = one.send('tools/call', { name: 'cad_path_check', arguments: { project: made.project } });
      await new Promise((r) => setTimeout(r, 100));
      await one.kill();
      const e = await answer.then(() => null, (x) => x);
      assert.ok(e instanceof LineFault && e.code === 'SERVER_GONE', String(e));
      one = await start(store);
      const { projects } = await one.call('cad_list_projects');
      keyOf(store);
      assert.ok(projects.some((x) => x.project === facts.dock) && projects.some((x) => x.project === made.project));
      const d = changes(before, contents(store));
      assert.ok(same(d), JSON.stringify(d));
      return { projects: projects.length };
    });
    await c.check('P18', 'Kho chưa có: --read-only nói là chưa ai mở, và không tạo thư mục', async () => {
      const lost = trial.at('Kho gõ sai', 'cad');
      assert.equal(beforeOpening(lost).trouble.code, 'STORE_MISSING');
      const w = await start(lost, { options: ['--read-only'] });
      const seen = await w.call('cad_capabilities');
      assert.equal(seen.workbench.open, false);
      assert.deepEqual(seen.tools.filter((t) => t.writes), []);
      const e = await w.refused('cad_list_projects');
      assert.deepEqual([e.code, e.workspace.id], ['notRunning', null]);
      await w.close();
      assert.equal(existsSync(lost), false);
      return { code: e.code, recovery: trouble('STORE_MISSING').todo };
    });

    if (!given.sdk) c.leave('P19', 'SDK chính thức làm lại phần chính', NOT_RUN, 'không nêu --sdk');
    else
      await c.check('P19', 'SDK chính thức làm lại phần chính, nhận đúng các công cụ như đọc thẳng', async () => {
        const w = await sdkWire(given.sdk, ...p.start(p.mcp, ['--data-dir', p.seen(store)]), {});
        if (!w) throw new CannotRun(`không có @modelcontextprotocol/sdk trong ${given.sdk}`);
        try {
          const all = await w.tools();
          const rows = difference(tools, all.tools);
          facts.sdk = { version: w.sdkVersion, protocol: w.about.protocolVersion, differences: rows };
          const seen = await w.call('cad_capabilities');
          assert.equal(seen.workspace.id, can.workspace.id);
          assert.equal(seen.workbench.servedByThisProcess, false);
          const dock = await w.call('cad_open', { project: facts.dock });
          assert.equal(dock.version, 1);
          assert.equal((await w.refused('cad_open', { project: 'd-000000000000' })).code, 'notFound');
          if (w.fault) throw w.fault;
          assert.deepEqual(rows, []);
          return facts.sdk;
        } finally {
          await w.close();
        }
      });
    if (!given.adapter) c.leave('P20', 'Lớp đứng giữa của Mạch Lab giữ nguyên tên, schema và quyền', NOT_RUN, 'không nêu --adapter');
    else await c.check('P20', 'Lớp đứng giữa của Mạch Lab giữ nguyên tên, schema và quyền', () => through(tools, can));

    await c.check('P21', 'stdout chỉ có giao thức; chẩn đoán ra stderr, không có khóa', async () => {
      await one.close();
      const foreign = heard.flatMap((w) => w.foreign);
      if (foreign.length) throw Object.assign(new Error(foreign.slice(0, 5).join('\n')), { trouble: 'STDOUT_NOT_PROTOCOL' });
      const said = heard.map((w) => w.errors).join('');
      assert.match(said, /^cad3d-mcp: opened the workbench at/m);
      for (const k of clean.secrets) assert.ok(!said.includes(k), 'a key is on standard error');
      return { servers: heard.length, diagnosisLines: said.split('\n').filter(Boolean).length, sample: said.split('\n')[0] };
    });
    await c.check('P22', 'Không còn tiến trình nào của phép kiểm', () => {
      const still = stillRunning().map((w) => w.pid);
      assert.deepEqual(still, []);
      for (const w of heard) assert.throws(() => process.kill(w.pid, 0), 'a process is left');
      return { started: heard.length };
    });
  } finally {
    for (const w of stillRunning()) await w.kill();
    trial.remove();
  }
  return c.report({ facts, rights: RIGHTS, personsOnly: PERSONS });

  /** Everything again through what stands between, on a store of its own. */
  async function through(direct) {
    const a = JSON.parse(readFileSync(given.adapter, 'utf8'));
    const folder = trial.at('Kho qua lớp giữa', 'cad');
    mkdirSync(folder, { recursive: true });
    const put = (s) => s.replaceAll('{data}', p.seen(folder)).replaceAll('{cad}', p.mcp);
    const prefix = a.prefix ?? '';
    const w = await Wire.open(put(a.command), (a.args ?? []).map(put), { env: { ...process.env, ...Object.fromEntries(Object.entries(a.env ?? {}).map(([k, v]) => [k, put(v)])) } });
    heard.push(w);
    const mine = (await w.tools()).tools.filter((t) => t.name.startsWith(`${prefix}cad_`));
    const rows = difference(direct, mine, (n) => prefix + n);
    facts.adapter = { server: w.about.serverInfo, prefix, differences: rows };
    const seen = await w.call(`${prefix}cad_capabilities`);
    const plate = await w.call(`${prefix}cad_create_plate`, { name: 'Qua lớp giữa' });
    const e = await w.refused(`${prefix}cad_save_revision`, { project: plate.project, version: plate.version, contentHash: plate.contentHash, name: 'Không ai duyệt' });
    assert.equal(e.code, 'approval_required');
    const none = await w.refused(`${prefix}cad_open`, { project: 'd-000000000000' });
    assert.equal(none.code, 'notFound');
    await w.close();
    if (!p.wine && !rightFolder(seenBy('adapter', seen), folder)) throw Object.assign(new Error('it works in another folder'), { trouble: 'STORE_OTHER' });
    if (rows.length) throw Object.assign(new Error(rows.map((r) => `${r.tool}.${r.field}`).join('\n')), { trouble: 'ADAPTER_DIFFERS' });
    return { server: w.about.serverInfo, differences: 0 };
  }
}

const report = await probe();
if (given.out) {
  mkdirSync(given.out, { recursive: true });
  const file = `${JSON.stringify(report, null, 2)}\n`;
  const found = leaks(file, { folders: [given.temp, given.programs].filter(Boolean) });
  if (found.length) {
    console.error(`nothing is written: it would hold ${found.join(', ')}`);
    process.exit(1);
  }
  writeFileSync(join(given.out, 'probe.json'), file);
}
console.log(report.status);
process.exitCode = exitCode(report.status);
