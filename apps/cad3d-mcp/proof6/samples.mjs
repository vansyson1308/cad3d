// Samples for `report.mjs`: one set of results that it has to accept, and one after another that it has to
// refuse, each spoiled in one way. The good set is written from the lists of cases, with sums that are plainly
// made up: it is a sample for the reader and says nothing about any program.
//
//   node samples.mjs --out FOLDER                        writes them, each with the command to read it
//   node samples.mjs --check [--from FOLDER --expect FILE.json]   reads them all and says whether it went as it must
//
// With `--from` the same is done to a copy of results that are real, which a run has just left. Those are not
// touched. Exit code: 0 the good one is accepted and every spoiled one refused for its own reason, 1 not so,
// 2 for a call that made no sense.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { CASES } from './cases.mjs';
import { PINS, PLAN, fromLog, fromRun, held, judge, sum } from './report.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const json = (...at) => JSON.parse(readFileSync(join(here, ...at), 'utf8'));
const V4 = json('..', 'review4', 'profiles.json');
const hex = (c) => c.repeat(64);
const STATUSES = ['PASS', 'FAIL', 'BLOCKED', 'NOT_RUN'];
const recount = (r) => (r.counts &&= Object.fromEntries(STATUSES.map((s) => [s, r.cases.filter((c) => c.status === s).length])));

export const EXPECT = { platform: 'linux', package: hex('a'), lab: '1'.repeat(40), cad: '434e8225242078968154bdcf076fdc466168b58c', builtBy: 'A', ranBy: 'A_CI', ci: null, suites: ['v4', 'v5', 'v6'] };
const MADE_UP = 'Mẫu dựng ra để thử bộ đọc. Không chương trình nào đã chạy.';

/** The files of three runs in which everything passed that has to, by their paths. */
export function good(expect = EXPECT) {
  const files = {};
  const pkg = { id: 'mẫu', zipSha256: expect.package, listSha256: hex('b'), lab: expect.lab, cad: expect.cad };
  const on = { platform: expect.platform, os: 'mẫu', arch: 'x64', wine: false, ci: null };
  const programs = { sha: expect.cad, profile: 'after', files: { 'cad3d-mcp': { sha256: hex('c') }, 'plate-studio': { sha256: hex('d') } } };
  const never = { status: 'NOT_RUN' };
  const cases = (suite, column, more = () => ({})) => {
    const p = PLAN[suite][column];
    const must = [...p.required, ...(p.x08 ?? [])];
    const order = suite === 'v4' && V4.columns[column] ? Object.keys(V4.cases) : [...must, ...p.optional];
    return order.map((id) => ({ id, ...more(id), required: must.includes(id), status: must.includes(id) ? 'PASS' : 'NOT_RUN', ...(!must.includes(id) && { why: 'không thuộc phần bắt buộc của cột này' }) }));
  };
  const counts = (list) => Object.fromEntries(STATUSES.map((s) => [s, list.filter((c) => c.status === s).length]));
  files['v4/summary.json'] = { schema: 'hsa.cad-connect-review-summary/v4', note: MADE_UP, begun: '2026-12-31T00:00:00.000Z', status: 'PASS', on, package: pkg, runner: PINS.runners.v4.sha256, clients: [{ id: 'x', clientVerified: never }], outputs: { files: 1, pictures: 0, found: [] } };
  for (const host of Object.keys(V4.columns)) {
    const list = cases('v4', host, (id) => ({ part: V4.cases[id].part }));
    files[`v4/${host}/result.json`] = { host, status: 'PASS', standIn: false, clientVerified: never, package: { listSha256: hex('b') }, launch: [{ form: 'companion' }], layer: { legacy: false }, total: list.length, counts: counts(list), cases: list };
    for (const part of ['host', 'layer', 'reach']) files[`v4/${host}/${part}.json`] = { status: 'PASS', checks: list.filter((c) => c.part === part).map(({ id, status, why }) => ({ id, status, why })) };
  }
  files['v4/trang/drawing.json'] = { status: 'PASS', checks: V4.page.map((id) => ({ id, status: 'PASS' })) };
  const old = V4.v2.ids.map((id) => (V4.v2.required.includes(id) ? { id, status: 'PASS' } : { id, status: 'NOT_RUN', why: 'không thuộc profile package' }));
  files['v4/v2/result.json'] = { status: 'PASS', probeFilesSha256: V4.v2.probeFilesSha256, counts: counts(old), cases: old };
  files['v5/summary.json'] = { schema: 'hsa.cad-connect-review-summary/v5', note: MADE_UP, begun: '2026-12-31T00:00:00.000Z', status: 'PASS', on, package: pkg, runtime: programs, parts: ['cancel', 'firmware'], runner: PINS.runners.v5.sha256 };
  files['v6/summary.json'] = { schema: 'hsa.cad-proof-summary/v6', note: MADE_UP, begun: '2026-12-31T00:00:00.000Z', status: 'PASS', on, package: pkg, runtime: programs, parts: ['lost', 'light'], runner: PINS.runners.v6.sha256 };
  for (const [suite, parts] of [['v5', { cancel: (id) => id[0] === 'K', firmware: (id) => id[0] === 'E' }], ['v6', { lost: (id) => id[0] === 'L', light: (id) => id[0] === 'G' }]]) {
    for (const column of Object.keys(PLAN[suite])) {
      const list = cases(suite, column);
      if (suite === 'v6') list.sort((a, b) => CASES.findIndex((c) => c.id === a.id) - CASES.findIndex((c) => c.id === b.id));
      files[`${suite}/${column}/result.json`] = { column, status: 'PASS', clientVerified: never, runtime: programs, package: { listSha256: hex('b') }, launch: [], times: 10, counts: counts(list), cases: list };
      for (const [part, mine] of Object.entries(parts)) if (column !== 'direct' || ['cancel', 'lost'].includes(part)) files[`${suite}/${column}/${part}.json`] = { status: 'PASS', checks: list.filter((c) => mine(c.id)).map(({ id, status, why }) => ({ id, status, why })) };
    }
  }
  return files;
}

const written = (root, files) => {
  for (const [name, v] of Object.entries(files)) {
    mkdirSync(dirname(join(root, name)), { recursive: true });
    writeFileSync(join(root, name), `${JSON.stringify(v, null, 1)}\n`);
  }
};
/** The sums of everything below `root`, as `sha256sum` writes them. */
export const sums = (root) => readdirSync(root, { recursive: true, withFileTypes: true }).filter((f) => f.isFile() && f.name !== 'SHA256SUMS').map((f) => join(f.parentPath, f.name)).sort().map((f) => `${createHash('sha256').update(readFileSync(f)).digest('hex')}  ${relative(root, f).split(sep).join('/')}\n`).join('');

/** One way each in which results lie, lack something or are of something else, and what the reader has to say of it. */
export const SPOILED = [
  ['thieu-x08', 'Thiếu ca X08 ở một plugin', /claude-plugin: X08: không có trong kết quả/, ({ edit }) => both(edit, 'v4', 'claude-plugin', (l) => l.filter((c) => c.id !== 'X08'))],
  ['x08-chua-chay', 'X08 có mặt nhưng chưa chạy', 'v4 claude-plugin X08', ({ edit }) => both(edit, 'v4', 'claude-plugin', (l) => l.map((c) => (c.id === 'X08' ? { ...c, status: 'NOT_RUN', why: 'không có bản trước phù hợp' } : c)))],
  ['trung-id', 'Một ca có hai lần', /codex-plugin: H01: có hai lần/, ({ edit }) => both(edit, 'v4', 'codex-plugin', (l) => [...l, l.find((c) => c.id === 'H01')])],
  ['trung-luot', 'Cùng một lượt đưa vào hai lần', /trùng khóa v5 direct K01/, ({ again }) => again('v5')],
  ['tep-rong', 'Tệp kết quả rỗng', /mcpb: result\.json: tệp rỗng/, ({ put }) => put('v5/mcpb/result.json', '')],
  ['nhat-ky-rong', 'Nhật ký rỗng', /nhật ký rỗng/, ({ log }) => log('')],
  ['nhat-ky-dut', 'Nhật ký đứt trước dòng kết thúc', /nhật ký đứt trước dòng kết thúc/, ({ log }) => log('== Bộ cài\nmẫu, 3 tệp đúng SHA256SUMS\nđã cài; CAD 434e8225242078968154bdcf076fdc466168b58c, profile after\n\n== Nối thẳng (direct)\nPASS     K01    x\n')],
  ['nhat-ky-goi-khac', 'Nhật ký của một gói khác, cùng hai commit', /nhật ký không nhắc tới gói/, ({ log }) => log(`mẫu.zip ${hex('9')}\n== Bộ cài\nmẫu, 3 tệp đúng SHA256SUMS\nđã cài; CAD 434e8225242078968154bdcf076fdc466168b58c, profile after\n\n== Nối thẳng (direct)\nPASS     K01    x\n\nKết quả: /x\n  PASS         direct         Nối thẳng: 1/1 ca bắt buộc\nPASS\n`)],
  ['sai-bo-kiem', 'Bộ kiểm không phải bản đã ghim', /bộ kiểm có mã 0{64}/, ({ edit }) => edit('v5/summary.json', (s) => (s.runner = hex('0')))],
  ['sai-runtime', 'Chạy trên một commit CAD khác', /nguồn CAD de5f00f5/, ({ edit }) => edit('v4/summary.json', (s) => (s.package.cad = 'de5f00f595e10316ffdb23b2a177d6b7601e3614'))],
  ['thieu-trinh-duyet', 'Không có trình duyệt: ca cần trang chưa chạy', 'v6 codex G06', ({ edit }) => both(edit, 'v6', 'codex', (l) => l.map((c) => (c.id === 'G06' ? { ...c, status: 'NOT_RUN', why: 'cần trình duyệt, xem --playwright' } : c)))],
  ['chet-giua-chung', 'Phép thử chết giữa chừng: có thư mục, không có kết quả', /stdio: result\.json: không có tệp/, ({ gone }) => gone('v5/stdio/result.json')],
  ['dung-ngang', 'Lượt chạy tự ghi là đã dừng ngang', /lượt chạy dừng ngang: NO_RESULT/, ({ edit }) => edit('v6/summary.json', (s) => (s.stopped = { code: 'NO_RESULT' }))],
  ['goi-doi-byte', 'Gói đổi một byte nên có mã khác', /chạy trên gói [0-9a-f]{64}, cần/, ({ edit }) => edit('v5/summary.json', (s) => (s.package.zipSha256 = `f${s.package.zipSha256.slice(1)}` === s.package.zipSha256 ? `e${s.package.zipSha256.slice(1)}` : `f${s.package.zipSha256.slice(1)}`))],
  ['bao-cao-doi-byte', 'Tệp kết quả bị sửa sau khi đã ghi mã băm', /v4\/v2\/result\.json: đã khác bản lúc ghi mã băm/, ({ sealed, root }) => (sealed(), writeFileSync(join(root, 'v4/v2/result.json'), `${readFileSync(join(root, 'v4/v2/result.json'), 'utf8')} `))],
  ['sua-thanh-dat', 'Một ca hỏng được sửa thành đạt ở bảng tổng, tệp của phần còn ghi hỏng', /K01: cancel\.json ghi FAIL, result\.json ghi PASS/, ({ edit }) => edit('v5/direct/cancel.json', (p) => (p.checks.find((c) => c.id === 'K01').status = 'FAIL'))],
  ['tu-noi-hong', 'Lượt chạy tự kết luận hỏng, mọi ca vẫn ghi đạt', /lượt chạy tự kết luận FAIL/, ({ edit }) => edit('v4/summary.json', (s) => (s.status = 'FAIL'))],
  ['cot-tu-noi-mo', 'Một tuyến tự kết luận còn mở, mọi ca bắt buộc vẫn ghi đạt', /codex: tự kết luận PARTIAL/, ({ edit }) => edit('v5/codex/result.json', (r) => (r.status = 'PARTIAL'))],
  ['phan-chet', 'Một phần đã chết, các ca của nó vẫn ghi đạt', /antigravity: host\.json tự kết luận FAIL, DIED/, ({ edit }) => edit('v4/antigravity/host.json', (p) => Object.assign(p, { status: 'FAIL', trouble: { code: 'DIED' } }))],
  ['ban-the', 'Chạy bằng bản thế của plugin ở v5', /codex-plugin: chạy bằng bản thế/, ({ edit }) => edit('v5/codex-plugin/result.json', (r) => (r.standIn = true))],
  ['khac-noi-dung', 'Cùng mã ZIP, một bộ chạy trên nội dung gói khác', /cùng một mã ZIP mà 2 nội dung gói khác nhau/, ({ edit, columns }) => { for (const f of ['summary', ...columns('v6').map((c) => `${c}/result`)]) edit(`v6/${f}.json`, (s) => (s.package.listSha256 = hex('9'))); }],
  ['khac-chuong-trinh', 'Một tuyến chạy tệp cad3d-mcp khác', /2 tệp cad3d-mcp khác nhau/, ({ edit }) => edit('v6/stdio/result.json', (r) => (r.runtime.files['cad3d-mcp'].sha256 = hex('9')))],
  ['khac-runtime-mot-tuyen', 'Một tuyến chạy runtime của commit khác', /có lượt gọi chạy runtime de5f00f5/, ({ edit }) => edit('v6/mcpb/result.json', (r) => (r.runtime.sha = 'de5f00f595e10316ffdb23b2a177d6b7601e3614'))],
  ['khac-he', 'Kết quả của hệ khác', /chạy trên darwin, cần/, ({ edit }) => edit('v4/summary.json', (s) => (s.on.platform = 'darwin'))],
  ['tu-nhan-client', 'Tự nhận đã xác nhận trong ứng dụng thật', /tự nhận đã xác nhận trong ứng dụng thật/, ({ edit }) => edit('v6/mcpb/result.json', (r) => (r.clientVerified = { status: 'PASS' }))],
];
/** A change of a list of cases, made alike in the result and in what the parts have written. */
function both(edit, suite, column, change) {
  const parts = { v4: ['host', 'layer', 'reach'], v5: ['cancel', 'firmware'], v6: ['lost', 'light'] }[suite];
  edit(`${suite}/${column}/result.json`, (r) => {
    r.cases = change(r.cases);
    if (r.total) r.total = r.cases.length;
    recount(r);
  });
  for (const p of parts) edit(`${suite}/${column}/${p}.json`, (r) => (r.checks = change(r.checks).filter(Boolean)));
}

/** Spoils the results below `root` in one way. Gives what else the reader is to be handed. */
function spoil(root, change) {
  const more = { runs: [], logs: [], sums: null };
  const edit = (name, f) => { const v = JSON.parse(readFileSync(join(root, name), 'utf8')); f(v); writeFileSync(join(root, name), `${JSON.stringify(v, null, 1)}\n`); };
  change({ root, edit, put: (name, t) => writeFileSync(join(root, name), t), gone: (name) => rmSync(join(root, name)), again: (suite) => more.runs.push(join(root, suite)), log: (t) => (writeFileSync(join(root, 'log.txt'), t), more.logs.push('log.txt')), columns: (suite) => readdirSync(join(root, suite), { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name), sealed: () => writeFileSync(join(root, 'SHA256SUMS'), (more.sums = sums(root))) });
  return more;
}
const readAll = (root, expect, { runs = [], logs = [], sums: list = null } = {}) => {
  const folders = expect.suites.map((s) => join(root, s));
  return judge([...folders, ...runs].map(fromRun).concat(logs.flatMap((f) => fromLog(readFileSync(join(root, f), 'utf8'), f))), expect, { altered: list ? held(list, folders, root) : [] });
};

/** Reads the good results and every spoiled copy of them. */
export function tried(files, expect, copy) {
  const said = [];
  const base = mkdtempSync(join(tmpdir(), 'hsa-mau-'));
  const say = (id, what, f) => { let why = null; try { f(); } catch (e) { why = String(e.message).split('\n')[0]; } said.push({ id, what, ok: !why, why }); };
  try {
    const fresh = (id) => { const at = join(base, id); if (copy) cpSync(copy, at, { recursive: true }); else written(at, files); return at; };
    const first = readAll(fresh('dat'), expect);
    say('dat', 'Bộ đủ và đúng thì được nhận', () => assert.equal(first.status, 'PASS', [...first.errors, ...first.open.map((o) => `${o.suite} ${o.column} ${o.id} ${o.status}`)].slice(0, 3).join(' / ')));
    for (const [id, what, word, change] of SPOILED) say(id, what, () => {
      const at = fresh(id);
      const r = readAll(at, expect, spoil(at, change));
      assert.notEqual(r.status, 'PASS');
      const told = typeof word === 'string' ? r.open.some((o) => `${o.suite} ${o.column} ${o.id}` === word) : r.errors.some((e) => word.test(e) && !first.errors.includes(e));
      assert.ok(told, `không nêu ${word}: ${r.errors.slice(0, 3).join(' / ')}`);
      if (typeof word !== 'string') assert.equal(r.totals, null, 'còn cho ra số tổng');
      rmSync(at, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    });
    // The three packages of round 04 with their real sums: 408 in all, and no result of any package.
    const three = [[124, '496bc316'], [112, 'ee5a3a6b'], [172, '4cf42414']].map(([passed, h]) => ({ passed, platform: 'win32', package: h.padEnd(64, '0') }));
    say('tron-ba-goi', '124 + 112 + 172 của ba gói khác nhau không thành 408', () => (assert.equal(three.reduce((n, p) => n + p.passed, 0), 408), assert.throws(() => sum(three), /3 cặp hệ và gói khác nhau/)));
    say('tron-hai-he', 'Cùng một gói mà hai hệ cũng không cộng', () => assert.throws(() => sum([{ passed: 1, platform: 'linux', package: hex('a') }, { passed: 1, platform: 'win32', package: hex('a') }]), /2 cặp/));
  } finally {
    rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
  return said;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const text = { type: 'string' };
  let v;
  try {
    v = parseArgs({ options: { out: text, check: { type: 'boolean', default: false }, from: text, expect: text } }).values;
    if (Boolean(v.out) === v.check) throw new Error('one of --out and --check is needed');
    if (v.out && existsSync(v.out)) throw new Error(`--out: ${v.out} is there already`);
    if (Boolean(v.from) !== Boolean(v.expect) || (v.from && !v.check)) throw new Error('--from goes with --expect and --check');
  } catch (e) {
    console.error(`${e.message}\nnode samples.mjs --out FOLDER | --check [--from FOLDER --expect FILE.json]`);
    process.exit(2);
  }
  if (v.check) {
    const said = v.from ? tried(null, JSON.parse(readFileSync(v.expect, 'utf8')), resolve(v.from)) : tried(good(), EXPECT, null);
    for (const x of said) console.log(`${x.ok ? 'PASS' : 'FAIL'}  ${x.id}: ${x.what}${x.why ? `. ${x.why}` : ''}`);
    process.exitCode = said.every((x) => x.ok) ? 0 : 1;
  } else {
    const root = resolve(v.out);
    const lines = ['# Mẫu cho bộ đọc báo cáo', '', `${MADE_UP} Mã băm trong mẫu là mã giả, viết lặp một chữ số.`, '', 'Đứng ở `apps/cad3d-mcp/proof6`, thay `MAU` bằng thư mục này. Mã thoát 0 là được nhận, 1 là bị từ chối, 3 là còn mở.', '', '| Mẫu | Là gì | Mã thoát | Lệnh |', '|---|---|---|---|'];
    writeFileSync((mkdirSync(root, { recursive: true }), join(root, 'expect.json')), `${JSON.stringify(EXPECT, null, 2)}\n`);
    for (const [id, what, word, change] of [['dat', 'Đủ và đúng', null, () => {}], ...SPOILED]) {
      written(join(root, id), good());
      const more = spoil(join(root, id), change);
      const command = `node report.mjs --expect MAU/expect.json --run MAU/${id}${more.runs.map((r) => ` --run MAU/${id}/${relative(join(root, id), r)}`).join('')}${more.logs.map((f) => ` --log MAU/${id}/${f}`).join('')}${more.sums ? ` --sums MAU/${id}/SHA256SUMS` : ''}`;
      lines.push(`| \`${id}\` | ${what} | ${word === null ? 0 : typeof word === 'string' ? 3 : 1} | \`${command}\` |`);
    }
    writeFileSync(join(root, 'README.md'), `${lines.join('\n')}\n`);
    console.log(`${SPOILED.length + 1} mẫu ở ${root}`);
  }
}
