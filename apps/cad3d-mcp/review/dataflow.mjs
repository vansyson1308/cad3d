// What each tool gives to the client that calls it, and what it leaves on the machine: measured on a
// store made for it, with a mark in every name, so that what is told of the data rests on what was seen
// and on no description. What the client then does with an answer is not seen from here.
//
//   node dataflow.mjs --programs PLACE --lab SERVER.mjs [--node NODE] --temp FOLDER --out FOLDER [--strace PROGRAM]
//
// The result is `dataflow.json`, and `TOOLS.md` with the same as a table: for each tool what its own hints say, which files of the store it
// changed, and every field of its answers that holds a path, an address, an id, a name that a person has
// given, a time, a picture. Errors are answers too, and are read in the same way. With --strace, on
// Linux, both servers are watched for every connection that they open or await.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { userInfo, hostname } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, NOT_RUN } from '../connect/checks.mjs';
import { finish } from '../connect/finish.mjs';
import { programs, trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { RIGHTS } from '../connect/rights.mjs';
import { changes, contents, sha256 } from '../connect/store.mjs';
import { Wire, stillRunning } from '../connect/wire.mjs';
import { MAKERS, READ_CALLS, tracesOf } from './exercise.mjs';
import { kindsIn, masked } from './mask.mjs';
import { swept } from './tidy.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { programs: text, lab: text, node: text, temp: text, out: text, strace: text } });
if (!given.programs || !given.lab || !given.temp || !given.out) {
  console.error('node dataflow.mjs --programs PLACE --lab SERVER.mjs [--node NODE] --temp FOLDER --out FOLDER [--strace PROGRAM]');
  process.exit(2);
}

const trial = trialFolder(given.temp);
const p = programs(given.programs);
const store = trial.at('Kho dự án', 'cad');
mkdirSync(store, { recursive: true });
mkdirSync(given.out, { recursive: true });
const NAME = 'TÊN-RIÊNG-7Q';
const PERSON = [NAME, 'GHI-CHÚ-RIÊNG-7Q'];
const CLIENT = 'client-cua-phep-do';
const known = { folders: [trial.root, resolve(given.programs), process.env.HOME ?? process.env.USERPROFILE].filter(Boolean), persons: PERSON, client: CLIENT, machine: [hostname(), userInfo().username].filter((x) => x.length > 3 && x !== 'root') };

const c = new Checks('dataflow', redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, '<mạch lab>': resolve(given.lab, '../../../..') }));
const facts = { tools: {}, errors: {} };
/** Every answer as it came, by tool: kept for as long as this runs, and written nowhere. */
const raw = new Map();
const keep = (tool, r) => raw.set(tool, [...(raw.get(tool) ?? []), r]);
const watched = (name, command, args) => (given.strace ? [given.strace, ['-f', '-qq', '-e', 'trace=network', '-o', join(trial.root, `${name}.strace`), command, ...args]] : [command, args]);
/** Every value of an answer by the class it falls in, each with the fields where it stands. */
const add = (into, answer) => {
  for (const { kind, at } of kindsIn(answer, known)) (into[kind] ??= new Set()).add(at);
};
const DOES = { read: 'đọc', preview: 'tính hoặc vẽ, không lưu', propose: 'giữ một đề xuất cạnh dự án', draft: 'ghi bản nháp', keep: 'lưu mốc hoặc gói' };
/** The table of all tools, from what was seen. A field in it is where the value stands in the answer. */
function table({ tools, errors }) {
  // A parameter of a design is named by whoever made it: one line for all of them.
  const at = (list) => (list?.length ? [...new Set(list.map((x) => x.replace(/^(valueOrigins\.\w+)\.\w+\./, '$1.<tên>.')))].map((x) => (x === 'text' ? 'lời kèm' : `\`${x}\``)).join(' ') : '·');
  const row = (cells) => `| ${cells.join(' | ')} |`;
  const head = (cells) => [row(cells), row(cells.map(() => '---'))];
  const all = Object.entries(tools);
  const which = (is) => all.filter(([, t]) => is(t)).map(([n]) => `\`${n}\``).join(', ') || 'không có công cụ nào';
  const kb = (n) => `${Math.max(1, Math.round(n / 1024))} KB`;
  return [
    '# Từng công cụ: khai gì, để lại gì, trả gì về',
    '',
    'Do `dataflow.mjs` viết từ lượt gọi thật trên một kho tạm có đủ bốn loại dự án. `·` là không thấy trong lượt đo này.',
    `- Công cụ ghi mà không khai \`destructiveHint: false\`: ${which((t) => !t.readOnlyHint && t.destructiveHint !== false)}.`,
    `- Công cụ không khai \`openWorldHint: false\`: ${which((t) => t.openWorldHint !== false)}.`,
    `- Công cụ đã làm mất một tệp của kho trong lượt đo: ${which((t) => t.leaves.gone.length)}.`,
    `- Công cụ khai chỉ đọc mà có để lại tệp: ${which((t) => t.readOnlyHint && t.leaves.added.length + t.leaves.changed.length)}.`,
    '',
    '## Quyền và tác động',
    '',
    ...head(['Công cụ', 'Tiêu đề', 'Việc', 'Khai chỉ đọc', 'Để lại trong kho', 'Người phải duyệt trước', 'Câu trả lời lớn nhất', 'Ảnh']),
    ...Object.entries(tools).map(([n, t]) => row([`\`${n}\``, t.title ?? '**không có**', DOES[RIGHTS[n]?.does] ?? 'đọc và mô phỏng', t.readOnlyHint ? 'có' : 'không', at([...t.leaves.added.map((f) => `+ ${f}`), ...t.leaves.changed.map((f) => `sửa ${f}`)]), RIGHTS[n]?.approved ? 'tấm và mô hình tham số' : '·', t.calls ? kb(t.answerBytes) : 'chỉ thấy lời từ chối', t.pictures || '·'])),
    '',
    '## Trường nói về máy hoặc về người dùng',
    '',
    ...head(['Công cụ', 'Đường dẫn trên máy', 'Địa chỉ trong máy', 'Tên và ghi chú của người dùng', 'Tên client', 'Giờ']),
    ...Object.entries(tools).filter(([, t]) => ['path', 'address', 'name', 'client', 'time'].some((k) => t.sees[k])).map(([n, t]) => row([`\`${n}\``, at(t.sees.path), at(t.sees.address), at(t.sees.name), at(t.sees.client), at(t.sees.time)])),
    '',
    'Mã dự án, đề xuất, trace, phiên và mã băm nội dung có ở hầu hết câu trả lời; danh sách từng trường nằm ở `id` và `digest` trong `dataflow.json`.',
    '',
    '## Câu trả lời lỗi',
    '',
    ...head(['Công cụ', 'Mã lỗi', 'Đường dẫn', 'Địa chỉ trong máy', 'Tên của người dùng', 'Tên client']),
    ...Object.values(errors).map((e) => row([`\`${e.tool}\``, `\`${e.code}\``, ...['path', 'address', 'name', 'client'].map((k) => (e.sees[k] ? '**có**' : '·'))])),
    '',
  ].join('\n');
}
const plain = (o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, v instanceof Set ? [...v].sort() : v]));

try {
  const [command, args] = p.start(p.mcp, ['--data-dir', p.seen(store)]);
  const cad = await Wire.open(...watched('cad', command, args), { name: CLIENT });
  const lab = await Wire.open(...watched('lab', given.node ?? process.execPath, [resolve(given.lab)]), { name: CLIENT });
  const sides = { cad, lab };
  const list = Object.fromEntries((await Promise.all(Object.values(sides).map((w) => w.tools()))).flatMap((l) => l.tools).map((t) => [t.name, t]));
  const side = (tool) => sides[tool.slice(0, 3)];
  for (const [name, t] of Object.entries(list))
    facts.tools[name] = { title: t.title ?? t.annotations?.title ?? null, ...t.annotations, calls: 0, answerBytes: 0, pictures: 0, sees: {}, takes: Object.keys(t.inputSchema?.properties ?? {}), leaves: { added: new Set(), changed: new Set(), gone: new Set() } };
  /** Calls a tool as a client does, and writes down what came and what it left in the store. */
  const call = async (tool, args = {}) => {
    const row = facts.tools[tool];
    const before = contents(store);
    const r = await side(tool).ask('tools/call', { name: tool, arguments: args });
    keep(tool, r);
    const d = changes(before, contents(store));
    for (const k of ['added', 'changed', 'gone']) for (const f of d[k] ?? []) row.leaves[k].add((f.path ?? f).replace(/\b[a-z]-[0-9a-f]{12,16}\b/g, '<mã>'));
    row.calls += 1;
    row.answerBytes = Math.max(row.answerBytes, Buffer.byteLength(JSON.stringify(r)));
    row.pictures = Math.max(row.pictures, r.content.filter((x) => x.type === 'image').length);
    const said = r.structuredContent ?? JSON.parse(r.content.find((x) => x.type === 'text').text);
    if (r.isError) {
      const e = said.error ?? said;
      const one = (facts.errors[`${tool} ${e.code}`] ??= { tool, code: e.code, sees: {} });
      add(one.sees, r);
      throw Object.assign(new Error(e.message), { code: e.code, refused: true });
    }
    add(row.sees, said);
    // What the words beside it say and the figures do not.
    add(row.sees, { text: r.content.filter((x) => x.type === 'text').map((x) => x.text).filter((x) => x !== JSON.stringify(said)).join('\n').slice(0, 1 << 20) });
    return said;
  };
  const refused = async (tool, args) => {
    const e = await call(tool, args).then(() => null, (x) => x);
    if (!e?.refused) throw e ?? new Error(`${tool} was to be refused`);
    return e.code;
  };

  let made = {};
  let dock;
  await c.check('D01', 'Gọi thật đủ mọi công cụ đang khai: ghi lại trường trả về và tệp mà mỗi công cụ để lại', async () => {
    const traces = await tracesOf(call);
    for (const [tool, args] of MAKERS(traces, (kind) => `${NAME} ${kind}`)) made[tool] = await call(tool, args);
    for (const [tool, args] of READ_CALLS(made)) await call(tool, args);
    const { project } = made.cad_create_lightdock;
    const q = await call('cad_propose', { project, version: 1, set: { 'shell.width': 90 }, note: PERSON[1] });
    let now = await call('cad_apply', { project, version: 1, proposal: q.proposal });
    now = await call('cad_undo', { project, version: now.version });
    now = await call('cad_undo', { project, version: now.version, redo: true });
    dock = await call('cad_save_revision', { project, version: now.version, contentHash: now.contentHash, name: `${NAME} mốc` });
    await call('cad_compare', { project, from: 'R1' });
    await call('cad_export_verified', { project, revision: 'R1', contentHash: now.contentHash });
    const path = made.cad_path_synthesize;
    facts.motionExport = await refused('cad_motion_export', { project: path.project, contentHash: path.contentHash });
    const light = JSON.parse(traces.light.text);
    const segment = JSON.parse(traces.segment.text);
    const { presets } = await call('lab_list_presets');
    const preset = presets.find((x) => x.onBelow === 40 && x.offAtOrAbove === 60).id;
    const rest = { lab_capabilities: {}, lab_run_light: { preset, samples: light.samples }, lab_verify_trace: { trace: light }, lab_run_digit: { digits: [8, 0] }, lab_verify_segment_trace: { trace: segment } };
    for (const [tool, args] of Object.entries(rest)) await call(tool, args);
    const others = presets.filter((x) => x.id !== preset);
    await call('lab_compare_light', { presetA: preset, presetB: others[0].id, samples: light.samples });
    const turn = { stepsPerTurn: 200, speedDegPerS: 360 };
    const run = await call('lab_run_axis', turn);
    await call('lab_read_axis_run', { run: run.run, what: 'events', limit: 5 });
    await call('lab_report_axis_run', { run: run.run, mechanism: { contentHash: path.contentHash } });
    await call('lab_verify_axis_run', { ...turn, run: run.run });
    // What is left has to be named: that a tool was not called is a hole in the table.
    const open = Object.entries(facts.tools).filter(([, t]) => !t.calls).map(([n]) => n);
    facts.notCalled = open;
    assert.deepEqual(open, []);
    return { called: Object.values(facts.tools).filter((t) => t.calls).length };
  });

  await c.check('D02', 'Câu trả lời lỗi: mã, lời và cách sửa có lộ đường dẫn, địa chỉ hay tên không', async () => {
    const { project } = made.cad_create_lightdock;
    const codes = [
      await refused('cad_open', { project: `${NAME} không có` }),
      await refused('cad_propose', { project, version: 1, set: { 'shell.width': 80 } }),
      await refused('cad_propose', { project, version: dock.version, set: { 'measured.board': true } }),
      await refused('cad_save_revision', { project: made.cad_create_plate.project, version: made.cad_create_plate.version, contentHash: made.cad_create_plate.contentHash, name: NAME }),
      await refused('cad_import_light_trace', { json: '{}' }),
      await refused('cad_light_frame', { project, trace: 't-0000000000000000', sample: 1 }),
      await refused('cad_export_verified', { project, revision: 'R9', contentHash: '0'.repeat(64) }),
      await refused('cad_create_model', { name: NAME, model: { schema: 'x' } }),
    ];
    // A server that only reads opens no workbench of its own: what it says then is how to open one.
    const quiet = trial.at('Kho chưa mở', 'cad');
    mkdirSync(quiet, { recursive: true });
    const reads = await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(quiet), '--read-only']), { name: CLIENT });
    const r = await reads.ask('tools/call', { name: 'cad_list_projects', arguments: {} });
    const { error } = r.structuredContent ?? JSON.parse(r.content[0].text);
    add((facts.errors[`cad_list_projects ${error.code}`] = { tool: 'cad_list_projects', code: error.code, sees: {} }).sees, r);
    keep('cad_list_projects', r);
    await reads.close();
    return { codes: [...codes, error.code] };
  });

  await c.check('D03', 'Trang chỉ nghe ở 127.0.0.1. Chương trình khác trên cùng máy đọc và sửa được bản nháp mà không cần khóa, nhưng không duyệt được như thế', async () => {
    const { workbench } = await call('cad_capabilities');
    const at = new URL(workbench.url);
    assert.equal(at.hostname, '127.0.0.1');
    const { project } = made.cad_create_lightdock;
    const seen = await (await fetch(new URL(`api/docks/${project}`, at))).text();
    const send = async (path, body, headers = {}) => {
      const r = await fetch(new URL(path, at), { method: 'POST', headers: { 'content-type': 'application/json', ...headers }, body: JSON.stringify(body) });
      return { status: r.status, code: r.ok ? null : ((await r.json()).error?.code ?? null) };
    };
    const { version } = await call('cad_open', { project });
    const elsewhere = await send(`api/docks/${project}/step`, { version, forward: false }, { origin: 'http://example.com' });
    const local = await send(`api/docks/${project}/step`, { version, forward: false });
    const plate = made.cad_create_plate;
    const yes = await send(`api/projects/${plate.project}/approval`, { version: plate.version, contentHash: plate.contentHash });
    facts.loopback = { listensOn: at.hostname, localProgramReads: seen.includes(NAME), localProgramChangesADraft: local.status === 200, pageOfAnotherSite: elsewhere, approvalWithoutThePage: yes };
    assert.deepEqual([elsewhere.status, yes.status >= 400], [403, true]);
    assert.notEqual((await call('cad_open', { project: plate.project })).approval.state, 'approved');
    return facts.loopback;
  });

  const FOREIGN = 'Tài khoản hệ điều hành khác trên cùng máy: có đọc được trang đang mở và thư mục kho không';
  if (process.platform !== 'linux' || process.getuid() !== 0 || !existsSync('/usr/bin/setpriv')) c.leave('D04', FOREIGN, NOT_RUN, 'cần Linux và quyền đổi tài khoản; trên Windows theo thẻ kiểm W-10');
  else
    await c.check('D04', FOREIGN, async () => {
      const { workbench } = await call('cad_capabilities');
      const as = (code, ...args) => execFileSync('/usr/bin/setpriv', ['--reuid=65534', '--regid=65534', '--clear-groups', process.execPath, '-e', code, ...args], { encoding: 'utf8', cwd: '/', env: {}, stdio: ['ignore', 'pipe', 'ignore'], timeout: 20_000 }).trim();
      const http = as('fetch(process.argv[1]).then((r) => r.text()).then((t) => console.log(t.includes(process.argv[2])))', new URL(`api/docks/${made.cad_create_lightdock.project}`, workbench.url).href, NAME);
      facts.otherAccount = { readsThroughThePage: http === 'true', storeMode: (statSync(store).mode & 0o777).toString(8), fileMode: (statSync(join(store, 'docks', readdirSync(join(store, 'docks')).find((f) => f.endsWith('.json')))).mode & 0o777).toString(8) };
      return facts.otherAccount;
    });

  await c.check('D09', 'Khóa của trang không có trong câu trả lời, lỗi, stderr hay tệp nào khác của kho; xem đèn được mà không gửi hình', async () => {
    const files = readdirSync(store).filter((f) => /\.key$/.test(f));
    const keys = files.map((f) => readFileSync(join(store, f), 'utf8').trim()).filter((k) => k.length >= 16);
    assert.ok(keys.length, 'no key lies in the store, so nothing was looked for');
    const places = {
      answers: JSON.stringify([...raw.values()]),
      stderr: Object.values(sides).map((w) => String(w.errors ?? '')).join('\n'),
      store: contents(store).filter((f) => !/\.key$/.test(f.path)).map((f) => readFileSync(join(store, ...f.path.split('/')), 'latin1')).join('\n'),
    };
    for (const [where, all] of Object.entries(places)) assert.ok(!keys.some((k) => all.includes(k)), `a key of the page is in: ${where}`);
    const [tool, args] = READ_CALLS(made).find(([n]) => n === 'cad_light_frame');
    const { views, width, ...rest } = args;
    const r = await cad.ask('tools/call', { name: tool, arguments: { ...rest, stateOnly: true } });
    keep(tool, r);
    assert.deepEqual([r.isError ?? false, r.content.filter((x) => x.type === 'image').length], [false, 0]);
    facts.keys = { files, seenElsewhere: false };
    facts.lampWithoutPictureBytes = Buffer.byteLength(JSON.stringify(r));
    return { keyFiles: files, lampWithoutPictureBytes: facts.lampWithoutPictureBytes };
  });

  await c.check('D05', 'Hai máy chủ dừng hẳn; dòng ghi ra stderr và mọi tệp để lại không có gì ngoài kho', async () => {
    const said = {};
    for (const [name, w] of Object.entries(sides)) {
      const end = await w.close();
      assert.equal(end.code, 0);
      assert.deepEqual(w.foreign, []);
      const err = String(w.errors ?? '');
      said[name] = { stderrBytes: Buffer.byteLength(err), stderr: err.slice(0, 400) };
    }
    facts.stderr = said;
    facts.storeFolders = [...new Set(contents(store).map((f) => f.path.split('/').slice(0, -1).join('/') || f.path))].sort();
    facts.filesWithTheClientsName = [...new Set(contents(store).filter((f) => /\.json$/.test(f.path) && readFileSync(join(store, ...f.path.split('/')), 'utf8').includes(CLIENT)).map((f) => f.path.split('/')[0]))];
    return { stderr: said, folders: facts.storeFolders, clientNameIn: facts.filesWithTheClientsName };
  });

  const NET = 'Mọi kết nối mạng của hai máy chủ trong suốt lượt đo, theo dõi ở mức hệ điều hành: chỉ trong máy';
  if (!given.strace) c.leave('D06', NET, NOT_RUN, 'cần Linux và --strace; trên Windows theo thẻ kiểm W-06');
  else
    await c.check('D06', NET, () => {
      const lines = ['cad', 'lab'].flatMap((n) => readFileSync(join(trial.root, `${n}.strace`), 'utf8').split('\n').map((l) => [n, l]));
      const places = {};
      for (const [n, l] of lines) {
        const m = /\b(connect|bind|sendto|sendmsg)\(.*?sa_family=(AF_\w+)(.*?)\}/.exec(l);
        if (!m) continue;
        const where = m[2] === 'AF_INET' ? /inet_addr\("([^"]+)"\)/.exec(m[3])?.[1] : m[2] === 'AF_INET6' ? /inet_pton\(AF_INET6, "([^"]+)"/.exec(m[3])?.[1] : null;
        const key = `${n} ${m[1]} ${m[2]}${where ? ` ${where}` : ''}`;
        places[key] = (places[key] ?? 0) + 1;
      }
      facts.network = places;
      if (!lines.some(([, l]) => l.includes('socket('))) throw new CannotRun('strace không ghi lại gì');
      const out = Object.keys(places).filter((k) => /AF_INET/.test(k) && !/ 127\.0\.0\.1$/.test(k));
      assert.deepEqual(out, [], 'a server connects to something outside of this machine');
      return places;
    });

  await c.check('D08', 'Bản che thử: mọi đường dẫn của máy đi hết khỏi câu trả lời và lỗi, khuôn câu trả lời giữ nguyên từng trường', () => {
    const app = resolve(given.programs);
    const shape = (v) => (Array.isArray(v) ? v.map(shape) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, shape(x)])) : typeof v);
    const told = {};
    for (const [tool, results] of raw) {
      let had = 0;
      for (const r of results) {
        const m = masked(tool, r, { kho: store, 'kho chưa mở': trial.at('Kho chưa mở', 'cad'), 'ứng dụng': app });
        assert.deepEqual(shape(m.structuredContent), shape(r.structuredContent), tool);
        assert.deepEqual([m.isError, m.content.map((x) => x.type)], [r.isError, r.content.map((x) => x.type)]);
        const left = [...kindsIn(m, known)].filter((x) => x.kind === 'path');
        assert.deepEqual(left, [], tool);
        had += [...kindsIn(r, known)].some((x) => x.kind === 'path') ? 1 : 0;
      }
      if (had) told[tool] = had;
    }
    assert.ok(told.cad_capabilities && told.cad_export_verified, 'nothing was masked, so nothing was shown');
    facts.masked = told;
    return { answersWithAPath: told, note: 'che thử ở phép đo; lớp plugin của Mạch Lab chưa làm việc này' };
  });

  await c.check('D07', 'Lời khai quyền so với việc đã thấy: công cụ khai chỉ đọc mà để lại tệp phải được nêu tên', () => {
    const odd = Object.entries(facts.tools).filter(([, t]) => t.readOnlyHint && Object.values(t.leaves).some((s) => s.size)).map(([n]) => n);
    facts.readOnlyButWrites = odd;
    // It is known and told: a proposal is kept so that it can be applied. Anything else is a fault.
    assert.deepEqual(odd, ['cad_propose']);
    const silent = Object.entries(facts.tools).filter(([n, t]) => n.startsWith('cad_') && t.calls && !t.readOnlyHint && !Object.values(t.leaves).some((s) => s.size)).map(([n]) => n);
    assert.deepEqual(silent.filter((n) => n !== 'cad_motion_export'), [], 'a tool that is told to write left nothing');
    assert.deepEqual(Object.keys(RIGHTS).filter((n) => !facts.tools[n]), []);
    return { readOnlyButWrites: odd, withoutTitle: Object.entries(facts.tools).filter(([, t]) => !t.title).map(([n]) => n) };
  });
} finally {
  for (const w of stillRunning()) await w.kill();
}
for (const t of Object.values(facts.tools)) Object.assign(t, { sees: plain(t.sees), leaves: plain(t.leaves) });
for (const e of Object.values(facts.errors)) e.sees = plain(e.sees);
facts.digest = sha256(JSON.stringify(facts.tools));
await swept(c, trial);
writeFileSync(join(given.out, 'TOOLS.md'), table(facts));
finish('dataflow', c.report({ facts }), given.out, [given.temp, given.programs]);
