// What stands between a client and the two servers, held against the servers themselves: the ten cases of
// version 2, whose A03 and A04 are two each here. The native layer has to answer to the byte as the pinned
// CAD does. The layer before the client has to be what the table of hsa.agent-view.v1 makes of that, which
// `oracle.mjs` works out from the raw answer by itself.
//
//   node layer.mjs --setup FILE.json --out FOLDER
//
// It is started as `host.mjs` is, by what the plugin declares. A call that makes something is made once
// before it is compared: the second and the third time it finds the same thing there and says so, so
// that the straight answer and the one through the layer can be held against each other.

import assert from 'node:assert/strict';
import { homedir, userInfo } from 'node:os';
import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join, relative } from 'node:path';
import { parseArgs } from 'node:util';

import { CannotRun, Checks } from '../connect/checks.mjs';
import { byDraft } from '../connect/draft.mjs';
import { finish } from '../connect/finish.mjs';
import { SAME } from '../connect/judge.mjs';
import { SERIES, agrees } from '../connect/light.mjs';
import { labIn } from '../connect/package.mjs';
import { fileOf, programs, trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { RIGHTS, difference } from '../connect/rights.mjs';
import { clientSide, compare, pageSide } from '../connect/sides.mjs';
import { changes, contents, same, sha256 } from '../connect/store.mjs';
import { task } from '../connect/task.mjs';
import { LineFault, Wire, stillRunning } from '../connect/wire.mjs';
import { meta } from '../connect/workbench.mjs';
import { MAKERS, READ_CALLS, tracesOf } from '../review/exercise.mjs';
import { unpack } from '../review/zip.mjs';
import { tried } from './faults.mjs';
import { Front, inside, message, storeIn } from './front.mjs';
import { addresses, expected, expectedNote, judge, told } from './oracle.mjs';
import { wordsIn } from './pictures.mjs';
import { fault } from './trouble.mjs';

const { values: given } = parseArgs({ options: { setup: { type: 'string' }, out: { type: 'string' } } });
if (!given.setup || !given.out) {
  console.error('node layer.mjs --setup FILE.json --out FOLDER');
  process.exit(2);
}
const setup = JSON.parse(readFileSync(given.setup, 'utf8'));
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const STATUS = 'studio_connection_status';
/** The profile of the trial has this as the name of its account, as a real one has that of a person. */
const ACCOUNT = basename(setup.profile);

async function between() {
  const trial = trialFolder(setup.temp);
  const p = programs(setup.app);
  const clean = redactor({ '<thử>': trial.root, '<hồ sơ thử>': setup.profile, '<ứng dụng đã cài>': setup.app, '<bộ cài>': setup.kit.root, '<tạm>': setup.temp, ...(setup.plugin && { '<plugin>': setup.plugin.folder }) });
  const facts = {};
  const c = new Checks('layer', clean, async () => {
    for (const w of stillRunning()) await w.kill();
  });
  const heard = [];
  const start = async (data, name = 'qua lớp giữa') => {
    const f = await Front.open(setup, name, { data });
    heard.push(...f.lines.map((l) => l.w));
    return f;
  };
  const cad = async (store, name = 'nối thẳng', program = p.mcp) => {
    const w = await Wire.open(program, ['--data-dir', store], { name });
    heard.push(w);
    return w;
  };
  const labServer = async (root = setup.app) => {
    const w = await Wire.open(join(root, 'app', 'node', `node${process.platform === 'win32' ? '.exe' : ''}`), [labIn(root)], { name: 'nối thẳng Mạch Lab' });
    heard.push(w);
    return w;
  };
  const shut = async (url) => {
    for (const until = performance.now() + 15_000; performance.now() < until; await pause(100)) if (!(await meta(url))) return true;
    return false;
  };

  const data = trial.at('Kho qua lớp giữa');
  const store = storeIn(data);
  let [f, raw, lab] = [];
  /** Everything that runs, opened again where a check that failed has stopped it: one fault is not told as many. */
  const up = async () => {
    if (!f || f.ended) f = await start(data);
    if (!raw || raw.ended) raw = await cad(store);
    if (!lab || lab.ended) lab = await labServer();
  };
  const check = (id, what, run) => c.check(id, what, () => up().then(run));
  const straight = (tool) => (tool.startsWith('lab_') ? lab : raw);
  const call = (tool, args) => straight(tool).call(tool, args);
  /** One call, straight and through the layer. */
  const both = async (tool, args = {}) => {
    const line = await f.line(tool);
    return Promise.all([message(straight(tool), tool, args), message(line, tool, args)]);
  };

  let places = null;
  /** The name of whoever runs this, unless it is a word that the programs use as well, such as `root` or `studio`. */
  let own = [];
  let [made, traces, dock, preset] = [];
  const known = () => {
    if (!places) throw new CannotRun('A01 chưa đọc được các thư mục ở lớp gốc');
    return places;
  };
  /** What no answer to an AI may have in it: the places, the account of the trial, and whoever runs this. */
  const secret = () => [...new Set([...Object.values(known()).flat(), setup.profile, ACCOUNT, setup.kit.root, homedir(), ...own])];
  /** The projects, the traces and the first revision, made straight: what the later calls find there. */
  const have = async () => {
    if (made) return;
    traces = await tracesOf(call);
    const all = {};
    for (const [tool, args] of MAKERS(traces, (kind) => `Lớp giữa ${kind}`)) all[tool] = await call(tool, args);
    const { project, version, contentHash } = all.cad_create_lightdock;
    await call('cad_save_revision', { project, version, contentHash, name: 'Mốc của lớp giữa' });
    // The first export is a change of its own, and moves the version on. From the second on nothing does.
    await call('cad_export_verified', { project, revision: 'R1', contentHash });
    dock = { project, contentHash };
    const { presets } = await call('lab_list_presets', {});
    preset = { own: presets.find((x) => x.onBelow === 40 && x.offAtOrAbove === 60).id, other: presets.find((x) => x.onBelow !== 40 || x.offAtOrAbove !== 60).id };
    made = all;
  };
  /** Calls that say the same however often they are made, one at least for every tool that can be called here. */
  const calls = async () => {
    const light = JSON.parse(traces.light.text);
    const segment = JSON.parse(traces.segment.text);
    const now = await call('cad_open', { project: dock.project });
    const change = { project: dock.project, version: now.version, set: { 'shell.width': 90 }, note: 'Ghi chú của lớp giữa' };
    const turn = { stepsPerTurn: 200, speedDegPerS: 360 };
    // The run is known by what it was made of, so that every server gives the same one its name.
    const { run } = await call('lab_run_axis', turn);
    return [
      ...READ_CALLS(made),
      ...MAKERS(traces, (kind) => `Lớp giữa ${kind}`),
      ['cad_propose', change],
      ['cad_save_revision', { project: dock.project, version: now.version, contentHash: now.contentHash, name: 'Mốc của lớp giữa' }],
      ['cad_compare', { project: dock.project, from: 'R1' }],
      ['cad_export_verified', { project: dock.project, revision: 'R1', contentHash: dock.contentHash }],
      ['lab_list_presets', {}], ['lab_capabilities', {}],
      ['lab_run_light', { preset: preset.own, samples: light.samples }],
      ['lab_compare_light', { presetA: preset.own, presetB: preset.other, samples: light.samples }],
      ['lab_export_trace', { preset: preset.own, samples: light.samples }],
      ['lab_verify_trace', { trace: light }],
      ['lab_run_digit', { digits: [8, 0] }], ['lab_export_segment_trace', { digits: [8, 0] }], ['lab_verify_segment_trace', { trace: segment }],
      ['lab_run_axis', turn],
      ['lab_read_axis_run', { run, what: 'events', limit: 5 }],
      ['lab_report_axis_run', { run, mechanism: { contentHash: made.cad_path_synthesize.contentHash } }],
      ['lab_verify_axis_run', { ...turn, run }],
    ];
  };
  /** What is wrong with `two` by the table, and wherever else it still tells of this computer. */
  const faultsOf = (tool, one, two) => [...judge({ tool, raw: one, got: two, places: known() }), ...told(two, secret()).map((x) => ({ code: 'PATH_LEFT', at: x.at.replaceAll('(JSON)', '') }))].map((x) => ({ tool, ...x }));
  /** Faults as they go into the report: the tool, the place and the kind, and never the value. */
  const listed = (rows) => rows.map(({ tool, code, at }) => ({ tool, code, at }));
  const held = (rows, code) => {
    if (rows.length) throw fault(code, `${rows.length} chỗ\n${rows.slice(0, 10).map((r) => `${r.code} ${r.tool} ${r.at}`).join('\n')}`);
  };

  try {
    const opens = await check('A01', 'Lớp giữa mở đúng bản đã cài và đúng kho: cùng mã phiên với máy chủ gốc nối thẳng, chương trình gốc là tệp của gói', async () => {
      const list = await f.tools();
      if (!list.some((t) => t.name.startsWith('cad_'))) throw fault('STATUS_NOT_READY', JSON.stringify(await f.call(STATUS)));
      const can = await raw.call('cad_capabilities');
      places = { exports: [can.exportsFolder], workspace: [can.workspace.folder, can.dataFolder], app: [setup.app, setup.home, ...(setup.tools ? [setup.tools] : [])] };
      const words = JSON.stringify([expected({ tool: 'cad_capabilities', raw: await message(raw, 'cad_capabilities'), places }), raw.about, await raw.tools(), lab.about, await lab.tools()]).toLowerCase();
      own = [userInfo().username].filter((x) => x.length > 2 && !words.includes(x.toLowerCase()));
      assert.equal(fileOf(p.mcp).sha256, setup.kit.programs['cad3d-mcp']);
      assert.equal(fileOf(can.workbench.app).sha256, setup.kit.programs['plate-studio']);
      assert.equal(can.workspace.folder, store, 'the straight server is on another store');
      const v = await compare(clientSide(raw), clientSide(f));
      if (v.state !== SAME && v.code !== 'RUN_MISSING') throw Object.assign(new Error(JSON.stringify(v.told)), { trouble: v.code });
      facts.layer = { form: setup.launches[0].form, server: f.lines[0].w.about.serverInfo, instructionsBytes: Buffer.byteLength(f.lines[0].w.about.instructions ?? '') };
      return { ...facts.layer, session: v.code ? `${v.state} ${v.code}` : v.state };
    });
    if (!opens) return c.report({ facts });

    await check('A02', 'Tên, khuôn dữ liệu và lời khai quyền của mọi công cụ y như khi nối thẳng; tiêu đề và mô tả chỉ được khác ở 13 công cụ của Mạch Lab', async () => {
      const direct = [...(await raw.tools()).tools, ...(await lab.tools()).tools];
      const all = await f.tools();
      const mine = all.filter((t) => t.name !== STATUS);
      const rows = difference(direct, mine);
      // On the way of a plugin the words of Mạch Lab are English, which the owner has agreed to.
      const words = (r) => r.tool.startsWith('lab_') && ['title', 'description', 'annotations'].includes(r.field);
      const hints = ({ title, ...rest } = {}) => JSON.stringify(Object.entries(rest).sort());
      const of = (list, name) => list.find((t) => t.name === name);
      const wrong = rows.filter((r) => !words(r) || (r.field === 'annotations' && hints(of(direct, r.tool).annotations) !== hints(of(mine, r.tool).annotations)));
      facts.tools = { direct: direct.length, through: all.length, own: all.length - mine.length, inOtherWords: [...new Set(rows.filter(words).map((r) => r.tool))].length, addsMeta: [...new Set(mine.flatMap((t) => Object.keys(t._meta ?? {})))] };
      if (wrong.length) throw Object.assign(new Error(wrong.map((r) => `${r.tool}.${r.field}`).join('\n')), { trouble: 'ADAPTER_DIFFERS' });
      return facts.tools;
    });

    /**
     * Every call once, at the same time to the installed server, to the one in the package and through the
     * layer: what the two native ones differ in, and what the layer gives that the table does not.
     */
    let swept = null;
    const scanned = async ({ waitSeconds, ...args }) => {
      for (let k = 0, v = await call('cad_motion_scan', { ...args, waitSeconds }); ['waiting', 'running'].includes(v.scan.state); k += 1) {
        if (k === 20) throw new Error('the scan did not end');
        v = await call('cad_motion_scan', { project: args.project, scan: v.scan.id, waitSeconds });
      }
    };
    const sweep = async () => {
      await have();
      const list = await calls();
      const [other, otherLab] = await Promise.all([cad(store, 'trong gói', setup.kit.mcp), labServer(join(setup.kit.root, 'ung-dung'))]);
      const [native, agent, sizes] = [[], [], {}];
      try {
        for (const [tool, args] of list) {
          const isLab = tool.startsWith('lab_');
          // The workbench remembers a scan by a name of its own. Asked for by three at once before it is
          // there, each may start one: so it is there first, and the three then read the same one.
          if (tool === 'cad_motion_scan') await scanned(args);
          const [one, twin, two] = await Promise.all([message(straight(tool), tool, args), message(isLab ? otherLab : other, tool, args), message(await f.line(tool), tool, args)]);
          if (one.error || one.result.isError) throw new Error(`${tool} refused what it was to do: ${JSON.stringify(one).slice(0, 300)}`);
          // Each names the folder of its own copy of the programs. That is the one thing that is not one.
          const [mine, theirs] = tool === 'cad_capabilities' ? [withoutPlace(one, setup.app), withoutPlace(twin, join(setup.kit.root, 'ung-dung'))] : [one, twin];
          native.push(...judge({ tool, raw: theirs, got: mine, places: known(), native: true }).map((x) => ({ tool, ...x })));
          agent.push(...faultsOf(tool, one, two), ...addresses(two).map((x) => ({ tool, code: 'ADDRESS', at: x.at })));
          sizes[tool] = (sizes[tool] ?? 0) + 1;
        }
      } finally {
        await Promise.all([other, otherLab].map((w) => w.close()));
      }
      // Called by nobody here: what only a person can open, and what is no second time the same.
      const notComparedHere = Object.keys(RIGHTS).filter((t) => !sizes[t]);
      return { native: dedupe(native), agent: dedupe(agent), told: { calls: list.length, tools: Object.keys(sizes).length, notComparedHere } };
    };
    await check('A03-native', 'Lớp gốc trong máy: máy chủ của bản đã cài trả lời đúng từng byte như máy chủ trong gói, đường dẫn thật còn đủ ở đó', async () => {
      swept ??= await sweep();
      held(swept.native, 'NATIVE_DIFFERS');
      const can = inside(await message(raw, 'cad_capabilities'));
      for (const [k, v] of Object.entries({ 'workspace.folder': can.workspace.folder, dataFolder: can.dataFolder, exportsFolder: can.exportsFolder, 'workbench.app': can.workbench.app, 'workbench.startCommand': can.workbench.startCommand })) if (!v?.includes(setup.home) && !v?.includes(data)) throw fault('NATIVE_DIFFERS', `${k}: lớp gốc không còn đường dẫn thật`);
      return swept.told;
    });

    await check('A03-agent', 'Lớp tới AI: mỗi câu trả lời đúng bằng thứ mà bảng hsa.agent-view.v1 tính ra từ câu gốc, không thiếu, không thừa, ảnh đúng từng byte', async () => {
      swept ??= await sweep();
      facts.agentView = { profile: 'hsa.agent-view.v1', ...swept.told, faults: listed(swept.agent).slice(0, 200) };
      held(swept.agent, 'VIEW_DIFFERS');
      return swept.told;
    });

    /** Refusals that every host can call forth, with what each is about. */
    const REFUSED = () => [
      ['không có dự án', 'cad_open', { project: 'd-000000000000' }],
      ['chưa ai duyệt', 'cad_save_revision', { project: made.cad_create_plate.project, version: made.cad_create_plate.version, contentHash: made.cad_create_plate.contentHash, name: 'Không ai duyệt' }],
      ['bản đã cũ', 'cad_propose', { project: dock.project, version: 99, set: { 'shell.depth': 51 } }],
      ['mốc không có', 'cad_export_verified', { project: dock.project, revision: 'R9', contentHash: '0'.repeat(64) }],
      ['đánh dấu đã đo', 'cad_propose', { project: dock.project, version: 1, set: { 'measured.board': true } }],
      ['mã băm của tệp khác', 'cad_import_light_trace', { json: traces.light.text, sha256: '0'.repeat(64) }],
      ['chưa duyệt chuyển động', 'cad_motion_export', { project: made.cad_path_synthesize.project, contentHash: made.cad_path_synthesize.contentHash }],
      ['thiếu đối số', 'cad_open', {}],
      ['đề lạ của Mạch Lab', 'lab_run_light', { preset: 'khong-co', samples: [80] }],
      ['lượt chạy không có', 'lab_read_axis_run', { run: 'khong-co', what: 'events' }],
    ];
    const refusals = async (other, native) => {
      await have();
      const [bad, codes] = [[], {}];
      for (const [what, tool, args] of REFUSED()) {
        const [one, two] = native ? await Promise.all([message(straight(tool), tool, args), message(tool.startsWith('lab_') ? other.lab : other.cad, tool, args)]) : await both(tool, args);
        assert.ok(one.error || one.result.isError, `${what}: ${tool} was to refuse`);
        // Mạch Lab refuses in words, `code: what is wrong`, and no JSON.
        codes[what] = one.error?.code ?? (tool.startsWith('lab_') ? one.result.content[0].text.split(':')[0] : inside(one).error.code);
        bad.push(...(native ? judge({ tool, raw: one, got: two, places: known(), native }) : faultsOf(tool, one, two)).map((x) => ({ ...x, tool: `${tool} (${codes[what]})` })));
      }
      return { bad: dedupe(bad), codes };
    };
    await check('A04-native', 'Lớp gốc: lời từ chối và lỗi của bản đã cài đúng từng byte như máy chủ trong gói', async () => {
      const [other, otherLab] = await Promise.all([cad(store, 'trong gói', setup.kit.mcp), labServer(join(setup.kit.root, 'ung-dung'))]);
      try {
        const { bad, codes } = await refusals({ cad: other, lab: otherLab }, true);
        held(bad, 'NATIVE_DIFFERS');
        return codes;
      } finally {
        await Promise.all([other, otherLab].map((w) => w.close()));
      }
    });
    await check('A04-agent', 'Lớp tới AI: lời từ chối giữ đủ mã, lời và cách sửa; không còn thư mục nào của máy, kể cả khi hệ điều hành báo lỗi kèm đường dẫn', async () => {
      const { bad, codes } = await refusals(null, false);
      // Where packages go stands a file: the refusal has the words of the system in it, with the whole path.
      const [at, away] = [places.exports[0], `${places.exports[0]}.cat-di`];
      const there = contents(store).some((x) => x.path.startsWith('exports/'));
      if (there) renameSync(at, away);
      try {
        writeFileSync(at, 'một tệp, không phải thư mục');
        const args = { project: dock.project, revision: 'R1', contentHash: dock.contentHash };
        const [one, two] = await both('cad_export_verified', args);
        assert.ok(one.result?.isError, 'a file where the folder was to be is no fault to it');
        const { code } = inside(one).error;
        codes['chỗ xuất là một tệp'] = code;
        bad.push(...faultsOf('cad_export_verified', one, two).map((x) => ({ ...x, tool: `cad_export_verified (${code})` })));
      } finally {
        rmSync(at, { force: true });
        if (there) renameSync(away, at);
      }
      facts.agentErrors = { codes, faults: listed(dedupe(bad)) };
      held(dedupe(bad), 'VIEW_DIFFERS');
      return codes;
    });

    await check('V01', 'Chữ người dùng gõ giống đường dẫn, giống nhãn che, giống cả thư mục thật của máy: tới AI đúng từng ký tự', async () => {
      await have();
      const names = ['C:\\Users\\Ân Bình\\Vỏ đèn\\bản 2', '/home/ai-do/thiết kế/vỏ.step', '<workspace>/vỏ <app> 100%', ACCOUNT, 'file:///C:/Users/%C3%82n/v%E1%BB%8F.step', 'R\\n\\u0041\\"nháy"'];
      const [bad, off] = [[], []];
      let noted = false;
      for (const name of names) {
        const { project } = await raw.call('cad_create_plate', { name });
        for (const [tool, args] of [['cad_create_plate', { name }], ['cad_open', { project }], ['cad_open', { project, brief: true }]]) {
          const [one, two] = await both(tool, args);
          bad.push(...judge({ tool, raw: one, got: two, places: known() }).map((x) => ({ tool, ...x })));
          if (inside(two).name !== name) off.push(tool);
        }
      }
      // The very folder of the store, as a person may note it down. A name has no room for it, a note has.
      const { project } = await raw.call('cad_create_lightdock', { name: 'Ghi chú có thư mục thật' });
      const change = { project, version: 1, set: { 'shell.width': 90 }, note: store };
      const { proposal } = await raw.call('cad_propose', change);
      await raw.call('cad_apply', { project, version: 1, proposal });
      for (const [tool, args] of [['cad_apply', { project, version: 1, proposal }], ['cad_open', { project }]]) {
        const [one, two] = await both(tool, args);
        bad.push(...judge({ tool, raw: one, got: two, places: known() }).map((x) => ({ tool, ...x })));
        if (JSON.stringify(inside(one)).includes(JSON.stringify(store)) && !JSON.stringify(inside(two)).includes(JSON.stringify(store))) off.push(`${tool} note`);
      }
      noted = JSON.stringify(await raw.call('cad_open', { project })).includes(JSON.stringify(store));
      const [one, two] = await both('cad_list_projects');
      bad.push(...judge({ tool: 'cad_list_projects', raw: one, got: two, places: known() }).map((x) => ({ tool: 'cad_list_projects', ...x })));
      for (const name of names) if (!inside(two).projects.some((x) => x.name === name)) off.push('cad_list_projects');
      held(dedupe(bad), 'VIEW_DIFFERS');
      assert.deepEqual(off, [], 'a name that a person has typed came back as another one');
      assert.ok(noted, 'the note with the real folder in it was not kept, so nothing was shown with it');
      return { names: names.length, note: 'thư mục thật của kho, trong ghi chú của một thay đổi' };
    });

    await check('V02', 'Lời chào, hướng dẫn, mô tả, danh sách tài nguyên và mọi thông báo tự gửi: không nói gì về máy này', async () => {
      const w = await f.line('cad_open');
      const found = {};
      const look = (what, v) => {
        const at = told(v, secret());
        if (at.length) found[what] = at.map((x) => x.at);
      };
      look('initialize', w.about);
      look('tools/list', await f.tools());
      const has = {};
      for (const method of ['resources/list', 'resources/templates/list', 'prompts/list']) {
        const r = await w.ask(method, {}).catch((e) => {
          if (!e.protocol) throw e;
          return { error: { code: e.code, message: e.message } };
        });
        has[method] = r.error?.code ?? Object.values(r).flat().length;
        look(method, r);
      }
      await w.ask('tools/call', { name: 'cad_motion_scan', arguments: { project: (await have(), made.cad_path_synthesize.project), from: 0, to: 10, waitSeconds: 20 }, _meta: { progressToken: 'do-tien-do' } });
      const notes = heard.filter((x) => f.lines.some((l) => l.w === x)).flatMap((x) => x.notes);
      for (const n of notes) {
        look(n.method, n);
        assert.deepEqual(expectedNote({ raw: n, places: known() }), n, `${n.method} still has a place in it`);
      }
      facts.messages = { ...has, notifications: [...new Set(notes.map((n) => n.method))] };
      if (Object.keys(found).length) throw fault('STILL_TELLS', Object.entries(found).map(([k, l]) => `${k}: ${l.join(', ')}`).join('\n'));
      return facts.messages;
    });

    await check('V04', 'Hồ sơ xuất ra và ảnh gửi tới AI: tên tệp, nội dung và chữ kèm trong ảnh không nêu thư mục hay tài khoản của máy', async () => {
      await have();
      const seen = await message(await f.line('cad_light_frame'), 'cad_light_frame', { project: dock.project, trace: made.cad_import_light_trace.trace, sample: 1 });
      const pictures = seen.result.content.filter((x) => x.type === 'image');
      assert.ok(pictures.length, 'the frame came without its picture');
      const found = [];
      const words = secret().flatMap((x) => [x, x.replaceAll('\\', '/'), JSON.stringify(x).slice(1, -1)]);
      const look = (what, bytes) => {
        for (const w of words) if (bytes.includes(Buffer.from(w, 'utf8')) || bytes.includes(Buffer.from(w, 'utf16le'))) found.push(what);
      };
      const files = (folder) => readdirSync(folder, { recursive: true, withFileTypes: true }).filter((x) => x.isFile()).map((x) => join(x.parentPath, x.name));
      const [packed, names] = [files(places.exports[0]), []];
      for (const [k, at] of packed.entries()) {
        const bytes = readFileSync(at);
        const all = [[relative(places.exports[0], at), bytes]];
        if (bytes.subarray(0, 4).toString('latin1') === 'PK\x03\x04') {
          const to = trial.at(`Hồ sơ đã mở ${k}`);
          unpack(bytes, to);
          for (const x of files(to)) all.push([relative(to, x), readFileSync(x)]);
        }
        for (const [name, b] of all) {
          names.push(name);
          look(`${name}: nội dung`, b);
          look(`${name}: tên`, Buffer.from(name));
        }
      }
      assert.ok(names.length > packed.length, 'no package was exported, so nothing was looked at');
      for (const x of pictures) {
        const bytes = Buffer.from(x.data, 'base64');
        look('ảnh', bytes);
        const { words, unread } = wordsIn(bytes);
        look('chữ kèm ảnh', Buffer.from(words.join('\n')));
        found.push(...unread.map((u) => `chữ kèm ảnh không đọc được: ${u}`));
      }
      facts.artifacts = { packages: packed.length, files: names.length, kinds: [...new Set(names.map((n) => n.split('.').at(-1)))].sort(), pictures: pictures.map((x) => x.mimeType) };
      if (found.length) throw fault('STILL_TELLS', [...new Set(found)].slice(0, 10).join('\n'));
      return facts.artifacts;
    });

    await check('V05', 'Phép chấm tự thử: làm hỏng chính câu trả lời thật vừa đạt, mỗi lần một chỗ; chỗ nào cũng phải bị bắt đúng loại lỗi', async () => {
      await have();
      const answers = {};
      for (const [name, tool, args] of [['capabilities', 'cad_capabilities', {}], ['dock', 'cad_open', { project: dock.project }], ['plate', 'cad_open', { project: made.cad_create_plate.project }], ['frame', 'cad_light_frame', { project: dock.project, trace: made.cad_import_light_trace.trace, sample: 1 }]]) {
        const [one, two] = await both(tool, args);
        answers[name] = { tool, raw: one, got: two };
      }
      const rows = tried(answers, known());
      const missed = rows.filter((r) => !r.seen);
      if (missed.length) throw fault('CHECK_IS_BLIND', missed.map((r) => `${r.what}: ${r.called.join(' ') || 'không thấy gì'}`).join('\n'));
      return { faults: rows.length, called: Object.fromEntries(rows.map((r) => [r.what, r.called])) };
    });

    await check('A05', 'Qua lớp giữa, nối thẳng và trang: cùng một phiên; nháp thử tên ngẫu nhiên thấy ở cả ba', async () => {
      const [mine, other] = [clientSide(f), clientSide(raw)];
      const page = pageSide((await other.see()).url);
      const v = await compare(page, mine);
      if (v.state !== SAME && v.code !== 'RUN_MISSING') throw Object.assign(new Error(JSON.stringify(v.told)), { trouble: v.code });
      const d = await byDraft(mine, [page, other], other);
      assert.equal(d.state, SAME, d.code);
      facts.identity = v.state === SAME ? { state: v.state, how: v.how } : { state: d.state, how: d.how };
      return { verdict: v.code ? `${v.state} ${v.code}` : v.state, draft: d.told };
    });
    await check('A06', 'Hủy một lệnh giữa chừng: không để lại gì, lệnh khác cùng lúc vẫn có trả lời', async () => {
      const from = performance.now();
      // A task of its own: what the workbench has made before takes no while the second time, and the
      // cancellation would come after the end.
      await f.call('cad_path_synthesize', { name: 'Đo thời gian', target: task(0.07) });
      const takes = performance.now() - from;
      const before = contents(store);
      const w = await f.line('cad_path_synthesize');
      const { id } = w.send('tools/call', { name: 'cad_path_synthesize', arguments: { name: 'Bị hủy qua lớp giữa', target: task(0.13) } });
      const beside = f.call('cad_list_projects');
      await pause(takes / 2);
      w.takeBack(id);
      assert.ok((await beside).projects.length);
      await pause(2 * takes);
      const { projects } = await f.call('cad_list_projects');
      assert.deepEqual(projects.filter((x) => x.name === 'Bị hủy qua lớp giữa'), []);
      const d = changes(before, contents(store));
      assert.ok(same(d), JSON.stringify(d));
      return { theSameTook: Math.round(takes), takenBackAfter: Math.round(takes / 2) };
    });
    await check('A07', 'Ba chuỗi ánh sáng 40/60: Mạch Lab chạy firmware, CAD nhận và vẽ, tất cả qua lớp giữa', async () => {
      await have();
      const rows = [];
      for (const { samples, outputs } of SERIES) {
        const e = await f.call('lab_export_trace', { preset: preset.own, samples });
        assert.equal(sha256(Buffer.from(e.text)), e.sha256);
        const t = await f.call('cad_import_light_trace', { json: e.text, sha256: e.sha256 });
        assert.deepEqual([t.sha256, t.source], [e.sha256, 'labwired-wasm']);
        agrees(t.content);
        const lamp = [];
        for (const k of samples.keys()) lamp.push(Number((await f.call('cad_light_frame', { project: dock.project, trace: t.trace, sample: k + 1, stateOnly: true })).led.on));
        assert.equal(lamp.length, outputs.length);
        assert.deepEqual(lamp, outputs);
        assert.equal((await f.call('lab_verify_trace', { trace: JSON.parse(e.text) })).ok, true);
        rows.push({ samples, outputs: lamp, sha256: e.sha256 });
      }
      return rows;
    });
    await check('A08', 'Đóng đầu vào: lớp giữa tự dừng với mã 0, máy chủ bên trong dừng theo, trang đóng, kho còn nguyên', async () => {
      const before = contents(store);
      await raw.close();
      const { url } = await clientSide(f).see();
      const ends = await f.close();
      assert.ok(ends.every((e) => e.code === 0), JSON.stringify(ends));
      if (!(await shut(url))) throw fault('ORPHAN', 'the page is still served');
      const d = changes(before, contents(store));
      assert.ok(same(d), JSON.stringify(d));
      return { ms: ends.map((e) => e.ms) };
    });
    await check('A09', 'Lớp giữa bị cắt ngang: client biết ngay, máy chủ bên trong tự dừng, mở lại không cần xóa khóa, đúng dự án cũ', async () => {
      await have();
      await raw.close();
      const before = await f.call('cad_open', { project: dock.project });
      const { url } = await clientSide(f).see();
      const { answer } = (await f.line('cad_path_synthesize')).send('tools/call', { name: 'cad_path_synthesize', arguments: { name: 'Bị cắt ngang', target: task(0.23) } });
      await f.kill();
      const e = await answer.then(() => null, (x) => x);
      assert.ok(e instanceof LineFault && e.code === 'SERVER_GONE', String(e));
      const from = performance.now();
      if (!(await shut(url))) throw fault('ORPHAN', 'a server of the layer runs on without it');
      const took = Math.round(performance.now() - from);
      f = await start(data);
      const now = await f.call('cad_open', { project: dock.project });
      assert.deepEqual([now.version, now.contentHash], [before.version, before.contentHash]);
      return { endedAfterMs: took, version: now.version };
    });
    await c.check('A10', 'stdout của lớp giữa chỉ có giao thức; không còn tiến trình nào', async () => {
      for (const x of stillRunning()) await x.close();
      const foreign = heard.flatMap((x) => x.foreign);
      if (foreign.length) throw fault('STDOUT_NOT_PROTOCOL', foreign.slice(0, 5).join('\n'));
      assert.deepEqual(stillRunning(), []);
      return { started: heard.length, left: await trial.nothingLeft() };
    });
  } finally {
    for (const x of stillRunning()) await x.kill();
    try {
      trial.remove();
    } catch (e) {
      await c.check('Z01', 'Thư mục thử phải dọn được', () => {
        throw fault('NOT_CLEANED', String(e.message));
      });
    }
  }
  return c.report({ facts });
}

/** `m` with the folder `root` of the programs under one name, in its fields and in the JSON of its text. */
function withoutPlace(m, root) {
  const once = JSON.stringify(root).slice(1, -1);
  const twice = JSON.stringify(once).slice(1, -1);
  return JSON.parse(JSON.stringify(m).replaceAll(twice, '<bản>').replaceAll(once, '<bản>'));
}

/** One row for each tool, place and kind, however many calls have shown it. */
function dedupe(rows) {
  const seen = new Set();
  return rows.filter((r) => {
    const k = `${r.tool} ${r.code} ${r.at}`;
    return !seen.has(k) && seen.add(k);
  });
}

mkdirSync(given.out, { recursive: true });
finish('layer', await between(), given.out, [setup.temp, setup.kit.root]);
