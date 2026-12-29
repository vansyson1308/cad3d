// What stands between a client and the two servers, held against the servers themselves: the same tools,
// answers and refusals, the same store, and nothing left behind however it ends. It is started exactly
// as its file says. No double stands in for one that was not given.
//
//   node adapter.mjs --programs PLACE --temp FOLDER --adapter FILE.json [--out FOLDER] [--lab SERVER.mjs [--node NODE]]
//     [--mode read-only]
//
// FILE.json: { "command": "…", "args": ["…"], "env": {}, "prefix": "", "store": "{data}", "own": [], "files": "…" }
// `{cad}` in it becomes cad3d-mcp, `{root}` a new folder of this run, `{data}` a store in it. `store` is
// where the CAD side then keeps its projects, `own` names tools that are the adapter's own, `files` the
// folder with its code, for its sum. --lab is Mạch Lab's own server, where the adapter passes its tools
// on too; one with only the CAD side behind it says `"lab": false`, and A07 is then left out. With
// --mode read-only no project is made, and what needs one is left out. PLACE, FOLDER and the exit code
// are as for probe.mjs, the result is `adapter.json`.

import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { isAbsolute, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, NOT_RUN } from './checks.mjs';
import { byDraft } from './draft.mjs';
import { finish } from './finish.mjs';
import { SAME } from './judge.mjs';
import { SERIES, agrees } from './light.mjs';
import { fileOf, programs, trialFolder } from './place.mjs';
import { redactor } from './redact.mjs';
import { canonical, difference } from './rights.mjs';
import { clientSide, compare, pageSide } from './sides.mjs';
import { changes, contents, same, sha256, storeCode } from './store.mjs';
import { task } from './task.mjs';
import { LineFault, Wire, stillRunning } from './wire.mjs';
import { meta } from './workbench.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, adapter: text, lab: text, node: text, mode: text } }).values;
  if (!given.programs || !given.temp || !given.adapter) throw new Error('--programs, --temp and --adapter are needed');
  if (![undefined, 'read-only', 'temporary-draft'].includes(given.mode)) throw new Error('--mode is read-only or temporary-draft');
} catch (e) {
  console.error(`${e.message}\nnode adapter.mjs --programs PLACE --temp FOLDER --adapter FILE.json [--out FOLDER] [--lab SERVER.mjs [--node NODE]]`);
  process.exit(2);
}
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

/** What a tool sent, but for what the one between may add beside it, and for how long this one call took. */
const sent = ({ _meta, ...rest }) => JSON.parse(JSON.stringify(rest, (k, v) => (k === 'milliseconds' ? 0 : k === 'text' && typeof v === 'string' ? v.replace(/"milliseconds":[0-9.eE+-]+/g, '"milliseconds":0') : v)));
/** That the two are one, else where they first part: whole answers of a CAD tool are too long to print. */
function one(through, direct, name) {
  const [x, y] = [canonical(through), canonical(direct)];
  if (x === y) return;
  let k = 0;
  while (x[k] === y[k]) k += 1;
  const at = (s) => s.slice(Math.max(0, k - 80), k + 80);
  throw new Error(`${name}: through the adapter …${at(x)}…, straight …${at(y)}…`);
}
const plain = (r) => JSON.parse(r.content.find((x) => x.type === 'text').text);

async function between() {
  const trial = trialFolder(given.temp);
  const a = JSON.parse(readFileSync(given.adapter, 'utf8'));
  const withLab = a.lab === false ? undefined : given.lab;
  const clean = redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, ...(a.env?.HOME && { '<hồ sơ thử>': a.env.HOME }), ...(a.files && { '<lớp giữa>': a.files }), ...(given.lab && { '<mạch lab>': resolve(given.lab, '../../../..') }) });
  const facts = {};
  const c = new Checks('adapter', clean, async () => {
    for (const w of stillRunning()) await w.kill();
  });
  /** A check that makes a project, or needs one that was made. A check that failed has had the servers
   *  stopped, so what comes after it starts them again: one fault is not told as many. */
  const drafts = async (id, what, run) => {
    if (given.mode !== 'read-only') return c.check(id, what, () => up().then(run));
    c.leave(id, what, NOT_RUN, 'chế độ chỉ đọc: phép này cần tạo bản nháp');
  };
  const p = programs(given.programs);
  const prefix = a.prefix ?? '';
  const heard = [];
  const places = (root) => {
    const data = join(root, 'cad');
    const put = (s) => s.replaceAll('{data}', p.seen(data)).replaceAll('{root}', p.seen(root)).replaceAll('{cad}', p.mcp);
    const store = a.store ? resolve(put(a.store)) : data;
    return { put, store };
  };
  const start = async (root, name = 'qua lớp giữa') => {
    const { put, store } = places(root);
    mkdirSync(store, { recursive: true });
    const w = await Wire.open(put(a.command), (a.args ?? []).map(put), { name, env: { ...process.env, ...Object.fromEntries(Object.entries(a.env ?? {}).map(([k, v]) => [k, put(v)])) } });
    heard.push(w);
    return { w, store };
  };
  const straight = async (store, name = 'nối thẳng') => {
    const w = await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(store)]), { name });
    heard.push(w);
    return w;
  };
  /** Whether nobody serves the page at `url` any more, waited for a little: a child ends after its parent. */
  const shut = async (url) => {
    for (const until = performance.now() + 15_000; performance.now() < until; await pause(100)) if (!(await meta(url))) return true;
    return false;
  };
  const root = trial.at('Kho qua lớp giữa');
  let [w, store, raw, lab] = [];
  let [tools, dock] = [];
  async function up() {
    if (w.ended) ({ w } = await start(root));
    if (!raw || raw.ended) raw = await straight(store);
    if (lab?.ended) lab = await labItself();
  }
  const labItself = async () => {
    const x = await Wire.open(given.node ?? process.execPath, [resolve(withLab)], { name: 'nối thẳng Mạch Lab' });
    heard.push(x);
    return x;
  };
  /** The project of A03, which some of the later checks need. */
  const made = () => {
    if (!dock) throw new CannotRun('A03 chưa tạo được bản nháp');
    return dock.project;
  };

  try {
    const opens = await c.check('A01', 'Lệnh của lớp giữa là tệp có thật, nêu bằng đường dẫn đầy đủ, chạy đúng hai chương trình đã nêu', async () => {
      const from = performance.now();
      const { put } = places(root);
      const command = put(a.command);
      if (!isAbsolute(command) || !existsSync(command)) throw Object.assign(new Error('the command of the adapter is not a file that was named in full'), { trouble: 'PROGRAM_MISSING' });
      const files = (a.args ?? []).map(put).filter((f) => isAbsolute(f) && existsSync(f) && statSync(f).isFile() && f !== p.mcp);
      facts.adapter = { command: fileOf(command), files: files.map((f) => ({ name: f.split(/[\\/]/).at(-1), ...fileOf(f) })), ...(a.files && { code: storeCode(a.files), fileCount: contents(a.files).length }), prefix, own: a.own ?? [] };
      facts.adapter.sha256 = facts.adapter.code ?? (files.length ? sha256(files.map((f) => fileOf(f).sha256).join('\n')) : facts.adapter.command.sha256);
      ({ w, store } = await start(root));
      facts.adapter.server = w.about.serverInfo;
      const answered = performance.now();
      const can = await w.call(`${prefix}cad_capabilities`);
      // Both servers behind it are started before it answers at all.
      facts.adapter.ms = { initialize: Math.round(answered - from), cad_capabilities: Math.round(performance.now() - from) };
      // The program that it started tells where its other half lies: beside it.
      if (can.workbench.app && !p.wine) assert.equal(fileOf(can.workbench.app).sha256, fileOf(p.studio).sha256, 'the adapter runs another build than the one that was named');
      return facts.adapter;
    });
    if (!opens) return c.report({ facts });

    await c.check('A02', 'Tên, mô tả, schema và quyền của mọi công cụ y như khi nối thẳng', async () => {
      raw = await straight(store);
      const direct = (await raw.tools()).tools;
      if (withLab) {
        lab = await labItself();
        direct.push(...(await lab.tools()).tools);
      }
      ({ tools } = await w.tools());
      const mine = tools.filter((t) => !(a.own ?? []).includes(t.name) && (withLab || a.lab === false || t.name.startsWith(`${prefix}cad_`)));
      const rows = difference(direct, mine, (n) => prefix + n);
      Object.assign(facts, { tools: { direct: direct.length, through: tools.length, own: tools.filter((t) => (a.own ?? []).includes(t.name)).map((t) => t.name), differences: rows, addsMeta: [...new Set(mine.flatMap((t) => Object.keys(t._meta ?? {})))], withLab: Boolean(lab) } });
      if (rows.length) throw Object.assign(new Error(rows.map((r) => `${r.tool}.${r.field}`).join('\n')), { trouble: 'ADAPTER_DIFFERS' });
      return facts.tools;
    });
    const both = async (tool, args = {}, from = raw) => {
      const say = (x, n) => x.ask('tools/call', { name: n, arguments: args }).then((r) => sent(r), (e) => ({ error: { code: e.code, message: e.message } }));
      return [await say(from, tool), await say(w, prefix + tool)];
    };
    await drafts('A03', 'Kết quả y như khi nối thẳng, từng byte, cả hình; chỉ khác số mili giây của chính lần gọi', async () => {
      dock = await w.call(`${prefix}cad_create_lightdock`, { name: 'Vỏ qua lớp giữa' });
      const project = dock.project;
      const names = [];
      for (const [tool, args] of [['cad_list_projects'], ['cad_open', { project }], ['cad_evaluate', { project }], ['cad_preview', { project }]]) {
        const [direct, through] = await both(tool, args);
        assert.ok(!direct.isError && !direct.error, tool);
        one(through, direct, tool);
        names.push(tool);
      }
      // Each of the two says of itself whether it serves the page, and where its own copy of the programs
      // lies (A01 has held what those are); all else is one.
      const [direct, through] = (await both('cad_capabilities')).map(plain);
      for (const x of [direct, through]) {
        delete x.workbench.servedByThisProcess;
        for (const k of ['startCommand', 'app']) x.workbench[k] = x.workbench[k]?.replaceAll(x.workbench.app ?? '', '<bàn làm việc>');
      }
      one(through, direct, 'cad_capabilities');
      if (lab) {
        const [mine, other] = await both('lab_list_presets', {}, lab);
        one(other, mine, 'lab_list_presets');
        names.push('lab_list_presets');
      }
      return { same: [...names, 'cad_capabilities'], tellsTheRun: Boolean(direct.workbench.run) };
    });
    await drafts('A04', 'Lời từ chối và lỗi y như khi nối thẳng: mã, lời và cách sửa', async () => {
      const plate = await w.call(`${prefix}cad_create_plate`, { name: 'Tấm qua lớp giữa' });
      const codes = {};
      for (const [name, tool, args] of [
        ['không có dự án', 'cad_open', { project: 'd-000000000000' }],
        ['chưa ai duyệt', 'cad_save_revision', { project: plate.project, version: plate.version, contentHash: plate.contentHash, name: 'Không ai duyệt' }],
        ['bản đã cũ', 'cad_propose', { project: made(), version: 99, set: { 'shell.depth': 51 } }],
        ['thiếu đối số', 'cad_open', {}],
      ]) {
        const [direct, through] = await both(tool, args);
        assert.ok(direct.isError || direct.error, name);
        one(through, direct, name);
        codes[name] = direct.error?.code ?? plain(direct).error.code;
      }
      const [direct, through] = await both('cad_khong_co');
      assert.ok(direct.error && through.error, 'a tool that is not there is answered');
      codes['không có công cụ này'] = { direct: direct.error.code, through: through.error.code };
      return codes;
    });
    await drafts('A05', 'Qua lớp giữa, nối thẳng và trang: cùng một phiên; nháp thử tên ngẫu nhiên thấy ở cả ba', async () => {
      const [mine, other] = [clientSide(w, prefix), clientSide(raw)];
      const page = pageSide((await other.see()).url);
      const v = await compare(page, mine);
      if (v.state !== SAME && v.code !== 'RUN_MISSING') throw Object.assign(new Error(JSON.stringify(v.told)), { trouble: v.code });
      const d = await byDraft(mine, [page, other], other);
      assert.equal(d.state, SAME, d.code);
      facts.identity = v.state === SAME ? { state: v.state, how: v.how } : { state: d.state, how: d.how };
      return { verdict: v.code ? `${v.state} ${v.code}` : v.state, draft: d.told };
    });
    await drafts('A06', 'Hủy một lệnh giữa chừng: không để lại gì, lệnh khác cùng lúc vẫn có trả lời', async () => {
      const from = performance.now();
      await w.call(`${prefix}cad_path_synthesize`, { name: 'Đo thời gian', target: task() });
      const takes = performance.now() - from;
      const before = contents(store);
      const { id } = w.send('tools/call', { name: `${prefix}cad_path_synthesize`, arguments: { name: 'Bị hủy qua lớp giữa', target: task(0.13) } });
      const beside = w.call(`${prefix}cad_list_projects`);
      await pause(takes / 2);
      w.takeBack(id);
      assert.ok((await beside).projects.length);
      await pause(2 * takes);
      const { projects } = await w.call(`${prefix}cad_list_projects`);
      assert.deepEqual(projects.filter((x) => x.name === 'Bị hủy qua lớp giữa'), []);
      const d = changes(before, contents(store));
      assert.ok(same(d), JSON.stringify(d));
      return { theSameTook: Math.round(takes), takenBackAfter: Math.round(takes / 2) };
    });
    if (!withLab) c.leave('A07', 'Ba chuỗi ánh sáng 40/60: Mạch Lab chạy firmware, CAD nhận và vẽ, tất cả qua lớp giữa', NOT_RUN, a.lab === false ? 'lớp giữa này khai là chỉ chuyển công cụ của CAD ("lab": false)' : 'cần --lab, và một lớp giữa chuyển cả công cụ của Mạch Lab');
    else
      await drafts('A07', 'Ba chuỗi ánh sáng 40/60: Mạch Lab chạy firmware, CAD nhận và vẽ, tất cả qua lớp giữa', async () => {
        const { presets } = await w.call(`${prefix}lab_list_presets`);
        const preset = presets.find((x) => x.onBelow === 40 && x.offAtOrAbove === 60);
        assert.ok(preset, 'there is no preset 40/60');
        const rows = [];
        for (const { samples, outputs } of SERIES) {
          const e = await w.call(`${prefix}lab_export_trace`, { preset: preset.id, samples });
          assert.equal(sha256(Buffer.from(e.text)), e.sha256);
          const t = await w.call(`${prefix}cad_import_light_trace`, { json: e.text, sha256: e.sha256 });
          assert.deepEqual([t.sha256, t.source], [e.sha256, 'labwired-wasm']);
          agrees(t.content);
          const lamp = [];
          for (const k of samples.keys()) lamp.push(Number((await w.call(`${prefix}cad_light_frame`, { project: made(), trace: t.trace, sample: k + 1, stateOnly: true })).led.on));
          assert.deepEqual(lamp, outputs);
          assert.equal((await w.call(`${prefix}lab_verify_trace`, { trace: JSON.parse(e.text) })).ok, true);
          rows.push({ samples, outputs: lamp, sha256: e.sha256 });
        }
        return rows;
      });
    await c.check('A08', 'Đóng đầu vào: lớp giữa tự dừng với mã 0, máy chủ bên trong dừng theo, trang đóng, kho còn nguyên', async () => {
      await up();
      const before = contents(store);
      await raw.close();
      const { url } = await clientSide(w, prefix).see();
      const end = await w.close();
      assert.equal(end.code, 0);
      if (!(await shut(url))) throw Object.assign(new Error('the page is still served'), { trouble: 'ORPHAN' });
      const d = changes(before, contents(store));
      assert.ok(same(d), JSON.stringify(d));
      return { ms: end.ms };
    });
    await drafts('A09', 'Lớp giữa bị cắt ngang: client biết ngay, máy chủ bên trong tự dừng, mở lại không cần xóa khóa, đúng dự án cũ', async () => {
      const cut = await start(root);
      const before = await cut.w.call(`${prefix}cad_open`, { project: made() });
      const { url } = await clientSide(cut.w, prefix).see();
      const { answer } = cut.w.send('tools/call', { name: `${prefix}cad_path_synthesize`, arguments: { name: 'Bị cắt ngang', target: task(0.23) } });
      await cut.w.kill();
      const e = await answer.then(() => null, (x) => x);
      assert.ok(e instanceof LineFault && e.code === 'SERVER_GONE', String(e));
      const from = performance.now();
      if (!(await shut(url))) throw Object.assign(new Error('a server of the adapter runs on without it'), { trouble: 'ORPHAN' });
      const took = Math.round(performance.now() - from);
      const again = await start(root);
      const now = await again.w.call(`${prefix}cad_open`, { project: made() });
      assert.deepEqual([now.version, now.contentHash], [before.version, before.contentHash]);
      await again.w.close();
      return { endedAfterMs: took, version: now.version };
    });
    await c.check('A10', 'stdout của lớp giữa chỉ có giao thức; không còn tiến trình nào', async () => {
      for (const x of stillRunning()) await x.close();
      const foreign = heard.flatMap((x) => x.foreign);
      if (foreign.length) throw Object.assign(new Error(foreign.slice(0, 5).join('\n')), { trouble: 'STDOUT_NOT_PROTOCOL' });
      assert.deepEqual(stillRunning(), []);
      return { started: heard.length, left: await trial.nothingLeft() };
    });
  } catch (e) {
    if (!(e instanceof CannotRun)) throw e;
  } finally {
    for (const x of stillRunning()) await x.kill();
    trial.remove();
  }
  return c.report({ facts });
}

finish('adapter', await between(), given.out, [given.temp, given.programs, given.adapter]);
