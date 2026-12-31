// Reads what the runs have left, offline, and says case by case what it comes to. It starts nothing, asks
// nobody, and takes no count and no verdict over from a run. A line is known by system, package, suite,
// column and id together; two results for one line, or results of two packages, are never put together.
//
//   node report.mjs --expect FILE.json [--run FOLDER]… [--log FILE]… [--sums FILE] [--v2-zip FILE] [--out FILE.json] [--table FILE.md]
//   node report.mjs --replaced FILE.md      writes `replaced.json` for people, and nothing else
//
// `--expect` says what the results have to be of, and comes from whoever has measured the package:
//
//   { "platform": "win32", "package": SHA-256 of the ZIP, "lab": COMMIT, "cad": COMMIT, "builtBy": "A",
//     "ranBy": "A_CI", "ci": URL or null, "suites": ["v4", "v5", "v6"] }
//
// `--run` is a folder of `review4/review.mjs`, `review5/review.mjs` or `prove.mjs`, or one that holds such
// folders. `--log` is what such a run printed, as the page of the job gives it: it has every case by its id
// and why it did not pass, and less than the folder. `--sums` is a list as `sha256sum` writes it, of the files
// in the folders; then a file that was changed since is found. `--v2-zip` is the package of round 02, which only
// tells where the old report came from. `pins.json` says which runners may have run.
//
// Exit code: 0 everything that has to pass did; 1 something failed, or cannot be used as evidence; 3 nothing
// failed and something is open; 2 for a call that made no sense.

import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { counted, gate as gate4, read } from '../review4/gate.mjs';
import { gate as gate5 } from '../review5/gate.mjs';
import { CASES, NEEDS, required as asks } from './cases.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const json = (...at) => JSON.parse(readFileSync(join(here, ...at), 'utf8'));
const [V4, V5, RUNTIMES] = [json('..', 'review4', 'profiles.json'), json('..', 'review5', 'profiles.json'), json('..', 'review5', 'runtimes.json').runtimes];
export const PINS = json('pins.json');
export const REPLACED = json('replaced.json');
const STATUSES = ['PASS', 'FAIL', 'BLOCKED', 'NOT_RUN'];
const X08 = ['claude-plugin', 'antigravity', 'codex-plugin'];
/** The order in which the table of version 4 is written. */
const ORDER = ['claude-plugin', 'antigravity', 'codex-plugin', 'mcpb', 'codex', 'stdio', 'trang', 'v2'];
const NAME = { 'claude-plugin': 'Claude plugin', antigravity: 'Antigravity', 'codex-plugin': 'Codex plugin', mcpb: 'MCPB', codex: 'Codex STDIO', stdio: 'STDIO trực tiếp', trang: 'Trang web', v2: 'Nền v2', direct: 'Nối thẳng cad3d-mcp' };
const COMPANIONS = ['claude-plugin', 'antigravity', 'codex-plugin', 'mcpb'];
const has6 = (column) => (column === 'direct' ? [] : ['lab', 'page', ...(COMPANIONS.includes(column) ? ['mask'] : [])]);

/** Which cases each column of each suite has: `required`, the one named X08, and those that may stay open. */
export const PLAN = {
  v4: Object.fromEntries(ORDER.map((c) => {
    if (c === 'trang') return [c, { required: V4.page, optional: [] }];
    if (c === 'v2') return [c, { required: V4.v2.required, optional: V4.v2.ids.filter((x) => !V4.v2.required.includes(x)) }];
    const rest = Object.keys(V4.cases).filter((x) => !V4.columns[c].required.includes(x));
    return [c, { required: V4.columns[c].required, x08: X08.includes(c) ? ['X08'] : [], optional: rest.filter((x) => !(X08.includes(c) && x === 'X08')) }];
  })),
  v5: Object.fromEntries(Object.entries(V5.columns).map(([c, p]) => [c, { required: p.required, optional: V5.ids.filter((x) => !p.required.includes(x)) }])),
  v6: Object.fromEntries(['direct', ...ORDER.slice(0, 6)].map((c) => [c, { required: CASES.filter((x) => asks(x, has6(c))).map((x) => x.id), optional: CASES.filter((x) => !asks(x, has6(c))).map((x) => x.id) }])),
};
const needOf = (suite, column, id) => (PLAN[suite][column].required.includes(id) ? 'required' : PLAN[suite][column].x08?.includes(id) ? 'x08' : PLAN[suite][column].optional.includes(id) ? 'optional' : null);

/** The run of `prove.mjs` in `run`, held to the cases and to what its two parts have written themselves. */
export function gate6(run, asked) {
  const { value: about, wrong: none } = read(join(run, 'summary.json'));
  const wrong = none ? [`summary.json: ${none}`] : about.stopped ? [`lượt chạy dừng ngang: ${about.stopped.code}`] : [];
  const columns = Object.fromEntries(asked.map((column) => {
    const { value: r, wrong: bad } = read(join(run, column, 'result.json'));
    if (bad) return [column, { wrong: [`result.json: ${bad}`] }];
    const { wrong: w } = counted(r.cases, CASES.map((c) => c.id), r.counts);
    if (r.column !== column) w.push(`result.json là của ${r.column}`);
    if (r.clientVerified?.status !== 'NOT_RUN') w.push('bộ kiểm tự nhận đã xác nhận trong ứng dụng thật');
    if ((r.package?.listSha256 ?? null) !== (about?.package?.listSha256 ?? null)) w.push('chạy trên một gói khác với summary.json');
    for (const part of column === 'direct' ? ['lost'] : ['lost', 'light']) {
      const { value: raw, wrong: empty } = read(join(run, column, `${part}.json`));
      if (empty) { w.push(`${part}.json: ${empty}`); continue; }
      const own = raw.checks ?? [];
      for (const c of own) if (own.filter((x) => x.id === c.id).length > 1) w.push(`${part}.json: ${c.id} có hai lần`);
      for (const c of r.cases ?? []) if (CASES.some((x) => x.id === c.id && x.part === part)) {
        const said = own.find((x) => x.id === c.id)?.status ?? null;
        if (said !== null && said !== c.status) w.push(`${c.id}: ${part}.json ghi ${said}, result.json ghi ${c.status}`);
        if (said === null && c.status === 'PASS') w.push(`${c.id}: ${part}.json không có ca này`);
      }
    }
    return [column, { wrong: w }];
  }));
  return { wrong, columns };
}

/**
 * The digest of the kit that a run was made with. An account that is called `runner`, as that of a Linux
 * machine of the CI is, takes the name of this very key out of the summary, since names of people are taken out
 * of keys as well. One key taken out in this way, and one alone, is read; what it holds has to be the pin all the same.
 */
export const kitOf = (s) => {
  if (s.runner !== undefined) return s.runner;
  const hidden = Object.entries(s).filter(([k, v]) => k === '<người dùng>' && /^[0-9a-f]{64}$/.test(v));
  return hidden.length === 1 ? hidden[0][1] : null;
};

/**
 * Why what a run says of itself speaks against it: `said` is its own word, `must` the rows that it had to pass. Its
 * PASS is never taken over, but a run that calls itself failed is none, however green its lines are.
 */
function against(said, must) {
  if (!['PASS', 'PARTIAL', 'NOT_RUN'].includes(said)) return `tự kết luận ${said ?? 'không gì cả'}`;
  if (said !== 'PASS' && must.length && must.every((r) => r.status === 'PASS')) return `tự kết luận ${said}, mà mọi ca bắt buộc đều ghi đạt`;
  return null;
}
const isMust = (suite) => (r) => ['required', 'x08'].includes(needOf(suite, r.column, r.id));

const SUITE = { 'hsa.cad-connect-review-summary/v4': 'v4', 'hsa.cad-connect-review-summary/v5': 'v5', 'hsa.cad-proof-summary/v6': 'v6' };

/** The folder of one run: what it ran on, every case by its key, and why it is no evidence if it is none. */
export function fromRun(folder) {
  const from = resolve(folder).split(sep).slice(-2).join('/');
  const { value: s, wrong: none } = read(join(folder, 'summary.json'));
  if (none) return { from, kind: 'raw', suite: null, wrong: [`summary.json: ${none}`], rows: [] };
  const suite = SUITE[s.schema];
  if (!suite) return { from, kind: 'raw', suite: null, wrong: [`summary.json là ${s.schema}`], rows: [] };
  const names = readdirSync(folder, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name);
  const asked = names.filter((n) => PLAN[suite][n]);
  const g = suite === 'v4' ? gate4(folder, { profiles: V4, asked }) : suite === 'v5' ? gate5(folder, { profiles: V5, runtimes: RUNTIMES, asked, parts: s.parts }) : gate6(folder, asked);
  const wrong = [...g.wrong];
  for (const n of names) if (!PLAN[suite][n]) wrong.push(`có cột lạ ${n}`);
  if (!asked.length) wrong.push('không có cột nào');
  if (s.on?.wine) wrong.push('chạy trên Wine, không phải Windows');
  for (const [k, c] of Object.entries(s.columns ?? {})) if (['FAIL', 'KNOWN_FAULT'].includes(c.status) || c.trouble) wrong.push(`summary.json: cột ${k} ghi ${c.status}${c.trouble ? `, ${c.trouble.code}` : ''}`);
  // The bytes that ran, as each place names them: the summary, and the result of every way in.
  const [payloads, commits, programs] = [new Set([s.package?.listSha256 ?? null]), new Set([s.package?.cad, s.runtime?.sha].filter(Boolean)), new Set()];
  const ran = (files) => { for (const f of ['cad3d-mcp', 'plate-studio']) if (files?.[f]) programs.add(`${f} ${files[f].sha256 ?? files[f]}`); };
  ran(s.package?.programs);
  ran(s.runtime?.files);
  const rows = asked.flatMap((column) => {
    for (const w of g.columns[column].wrong) wrong.push(`${column}: ${w}`);
    const { value: r } = read(join(folder, column, column === 'trang' ? 'drawing.json' : 'result.json'));
    if (r?.standIn) wrong.push(`${column}: chạy bằng bản thế, không phải plugin thật`);
    if (r?.package) payloads.add(r.package.listSha256 ?? null);
    if (r?.runtime) (commits.add(r.runtime.sha ?? null), ran(r.runtime.files));
    // Each part has its own word too: one that died has none of its cases that could be asked for.
    for (const part of PARTS[suite]) {
      const { value: own } = read(join(folder, column, `${part}.json`));
      if (own && (!['PASS', 'PARTIAL', 'NOT_RUN'].includes(own.status) || own.trouble)) wrong.push(`${column}: ${part}.json tự kết luận ${own.status ?? 'không gì cả'}${own.trouble ? `, ${own.trouble.code}` : ''}`);
    }
    return (r?.cases ?? r?.checks ?? []).filter((c) => needOf(suite, column, c.id)).map((c) => ({ column, id: c.id, status: c.status, why: c.status === 'PASS' ? null : (c.trouble?.why ?? c.why ?? c.trouble?.code ?? null) }));
  });
  for (const column of asked) {
    const { value: r } = read(join(folder, column, column === 'trang' ? 'drawing.json' : 'result.json'));
    const w = r && against(r.status, rows.filter((x) => x.column === column && isMust(suite)(x)));
    if (w) wrong.push(`${column}: ${w}`);
  }
  const w = against(s.status, rows.filter(isMust(suite)));
  if (w) wrong.push(`lượt chạy ${w}`);
  return { from, kind: 'raw', suite, wrong, rows, verdict: s.status ?? null, payloads: [...payloads], commits: [...commits], programs: [...programs], begun: s.begun ?? null, runner: kitOf(s), platform: s.on?.platform ?? null, os: s.on?.os ?? s.on?.release ?? null, package: s.package?.zipSha256 ?? null, payload: s.package?.listSha256 ?? null, lab: s.package?.lab ?? null, cad: s.package?.cad ?? s.runtime?.sha ?? null };
}

/** What the parts of each suite leave beside `result.json`. */
const PARTS = { v4: ['host', 'layer', 'reach'], v5: ['cancel', 'firmware'], v6: ['lost', 'light'] };
const TITLES = Object.fromEntries([['Claude plugin', 'claude-plugin'], ['Antigravity', 'antigravity'], ['Codex, plugin', 'codex-plugin'], ['MCPB, tab Chat', 'mcpb'], ['Codex, STDIO', 'codex'], ['STDIO trực tiếp', 'stdio'], ['Trang trong trình duyệt, chương trình của gói', 'trang'], ['Bộ kiểm v2 (97 ca), chương trình của gói', 'v2']]);
/**
 * What the runners of versions 4, 5 and 6 have printed, one after the other or alone. The words of a case are not
 * read, only its id, what came of it and why. The end of each run has to be there, with a line for each column
 * that says as many passed as there are lines of cases.
 */
export function fromLog(text, from = 'log') {
  const parts = [];
  // A log tells of a package only if it names its sum: a build of the same commits may be another file. It has to
  // stand in a line of its own, outside the runs. One beside another sum may as well say that the two differ.
  const names = new Set();
  let [run, column] = [null, null];
  const begin = (suite) => (parts.push(run = { from: `${from}, ${suite}`, kind: 'log', suite, wrong: [], rows: [], ended: null, columns: new Set(), names }), (column = null));
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.replace(/^\uFEFF?\d{4}-\d\d-\d\dT[\d:.]+Z ?/, '').replace(/\x1b\[[\d;]*m/g, '');
    let m;
    if (/^== Bộ cài$/.test(line)) { begin(null); continue; }
    const named = run ? [] : [...new Set(line.match(/\b[0-9a-f]{64}\b/g) ?? [])];
    if (named.length === 1 && !/^(##\[error\]|FAIL|SAI|HỎNG)/.test(line)) names.add(named[0]);
    if ((m = /^(\S+), \d+ tệp đúng SHA256SUMS(?:; CAD ([0-9a-f]{40}), Mạch Lab ([0-9a-f]{40}))?/.exec(line))) {
      // Version 6 has no heading of its own: it starts with this line, and names its commits by eight signs only.
      if (!m[2] && (!run || run.suite)) begin('v6');
      run ?? begin(null);
      run.label = m[1];
      if (run.suite === 'v6') run.short = /-([0-9a-f]{8})-([0-9a-f]{8})$/.exec(m[1])?.slice(1) ?? [];
      if (m[2]) Object.assign(run, { cad: m[2], lab: m[3], suite: 'v4' });
      continue;
    }
    if (!run) continue;
    if ((m = /^đã cài; CAD ([0-9a-f]{40}), profile (\w+)/.exec(line))) { Object.assign(run, { cad: m[1], suite: 'v5', profile: m[2] }); continue; }
    if ((m = /^== .* \(([\w-]+)\)$/.exec(line)) && PLAN[run.suite]?.[m[1]]) { run.columns.add(column = m[1]); continue; }
    if (line === '== Trang trong trình duyệt') { run.columns.add(column = 'trang'); continue; }
    if (line === '== Bộ kiểm v2, trên cùng gói') { run.columns.add(column = 'v2'); continue; }
    if ((m = /^\nKết quả: |^Kết quả: /.exec(line))) {
      // The folder is written as the system of the run writes it, and there is no other word on that in a log.
      run.ended = [];
      run.windows = /^Kết quả: [A-Za-z]:[\\/]/.test(line);
      column = null;
      continue;
    }
    if (run.ended && (m = /^ {2}(PASS|FAIL|NOT_RUN|KNOWN_FAULT|NOT_APPROVED)\s+(.+?)(?:: (\d+)\/(\d+) ca bắt buộc.*)?$/.exec(line))) { run.ended.push({ status: m[1], title: m[2].trim(), passed: Number(m[3] ?? NaN), of: Number(m[4] ?? NaN) }); continue; }
    if (run.ended && /^(PASS|FAIL|PARTIAL|KNOWN_FAULT)$/.test(line)) { run.verdict = line; run = null; continue; }
    // Two columns at a time are told apart by the name before the line.
    const own = /^([\w-]+) +(?=(?:PASS|FAIL|BLOCKED|NOT_RUN) )/.exec(line);
    const at = own && PLAN[run.suite]?.[own[1]] ? own[1] : column;
    if ((m = /^(PASS|FAIL|BLOCKED|NOT_RUN) +([A-Z][A-Za-z0-9-]*\d[\w-]*)\s+(.*)$/.exec(own && at === own[1] ? line.slice(own[0].length) : line)) && at) {
      if (run.rows.some((r) => r.column === at && r.id === m[2])) run.wrong.push(`${at}: ${m[2]} có hai lần`);
      if (!needOf(run.suite, at, m[2])) { run.wrong.push(`${at}: ca lạ ${m[2]}`); continue; }
      run.columns.add(at);
      run.rows.push({ column: at, id: m[2], status: m[1], why: m[1] === 'PASS' ? null : m[3] });
    }
  }
  for (const r of parts) {
    r.from = `${from}, ${r.suite ?? 'không rõ bộ'}`;
    if (!r.suite) r.wrong.push('không rõ là bộ nào');
    if (!r.rows.length) r.wrong.push('không có ca nào');
    if (!r.verdict) r.wrong.push('nhật ký đứt trước dòng kết thúc');
    else if (r.suite) for (const c of r.columns) {
      const end = r.ended.find((x) => TITLES[x.title] === c || x.title.split(/\s/)[0] === c);
      const [must, x08] = ['required', 'x08'].map((need) => r.rows.filter((x) => x.column === c && x.status === 'PASS' && needOf(r.suite, c, x.id) === need).length);
      if (!end) r.wrong.push(`${c}: không có dòng tổng kết`);
      else if (![must, must + x08].includes(end.passed)) r.wrong.push(`${c}: dòng tổng kết ghi ${end.passed} ca đạt, đếm được ${must + x08}`);
      const w = end && against(end.status, r.rows.filter((x) => x.column === c && isMust(r.suite)(x)));
      if (w) r.wrong.push(`${c}: ${w}`);
    }
    const w = r.verdict && r.suite && against(r.verdict, r.rows.filter(isMust(r.suite)));
    if (w) r.wrong.push(`lượt chạy ${w}`);
    r.columns = [...r.columns];
  }
  if (!parts.length) parts.push({ from, kind: 'log', suite: null, wrong: [text.trim() ? 'không có lượt chạy nào' : 'nhật ký rỗng'], rows: [] });
  return parts;
}

/** The files under `folders` against a list of sums. One that is in the list and nowhere, or in no list, is told. */
export function held(list, folders, base) {
  const said = new Map(list.split(/\r?\n/).filter(Boolean).map((l) => { const m = /^([0-9a-f]{64}) [ *](.+)$/.exec(l); return m ? [m[2], m[1]] : [l, null]; }));
  const wrong = [...said].filter(([, h]) => !h).map(([l]) => `dòng lạ trong danh sách: ${l.slice(0, 80)}`);
  if (!said.size) wrong.push('danh sách mã băm rỗng');
  const there = new Set(folders.flatMap((f) => readdirSync(f, { recursive: true, withFileTypes: true }).filter((x) => x.isFile()).map((x) => relative(base, join(x.parentPath, x.name)).split(sep).join('/'))));
  for (const f of there) {
    if (!said.has(f)) wrong.push(`${f}: không có trong danh sách mã băm`);
    else if (said.get(f) && createHash('sha256').update(readFileSync(join(base, f))).digest('hex') !== said.get(f)) wrong.push(`${f}: đã khác bản lúc ghi mã băm`);
  }
  for (const [f, h] of said) if (h && !there.has(f)) wrong.push(`${f}: có trong danh sách mà không có tệp`);
  return wrong;
}

const count = (rows) => ({ of: rows.length, ...Object.fromEntries(STATUSES.map((s) => [s, rows.filter((r) => r.status === s).length])) });

/** A sum over what ran on one package and one system. Anything else is no sum. */
export function sum(parts) {
  const keys = new Set(parts.map((p) => `${p.platform}|${p.package}`));
  if (keys.size !== 1 || !/^[^|]+\|[0-9a-f]{64}$/.test([...keys][0])) throw new Error(`không cộng ${parts.map((p) => p.passed).join(' + ')}: ${keys.size} cặp hệ và gói khác nhau`);
  return parts.reduce((n, p) => n + p.passed, 0);
}

/**
 * The ten cases of version 2 that others stand for now. A row passes when each of those has passed on every way
 * in, on this one package, and the judge has found every fault put into the real answers there.
 */
export function replaced(rows, usable) {
  const at = (column, id) => rows.find((r) => r.suite === 'v4' && r.column === column && r.id === id)?.status ?? 'NOT_RUN';
  return REPLACED.rows.map((r) => {
    const lacks = REPLACED.runs.flatMap((column) => [...r.to, ...(r.to.some((id) => id.endsWith('-agent')) ? [REPLACED.judge] : [])].filter((id) => at(column, id) !== 'PASS').map((id) => `${column} ${id} ${at(column, id)}`));
    return { from: r.from, to: r.to, status: lacks.some((l) => l.endsWith(' FAIL')) ? 'FAIL' : lacks.length || !usable ? 'BLOCKED' : 'PASS', ...(lacks.length ? { lacks } : !usable && { lacks: ['kết quả không dùng được'] }), old: 'giữ nguyên trong báo cáo v2, không sửa' };
  });
}

/** Everything together, held to `expect`. */
export function judge(parts, expect, { altered = [], oldZip = null } = {}) {
  const errors = altered.map((w) => `tệp kết quả: ${w}`);
  const lines = new Map();
  const suites = expect.suites ?? ['v4', 'v5', 'v6'];
  const systems = new Set();
  const packages = new Set();
  const [payloads, programs] = [new Map(), new Map()];
  for (const p of parts) {
    const say = (w) => errors.push(`${p.from}: ${w}`);
    p.wrong.forEach(say);
    if (!p.suite) continue;
    if (!suites.includes(p.suite)) say(`bộ ${p.suite} không được hỏi`);
    if (p.kind === 'raw') {
      systems.add(p.platform);
      packages.add(p.package);
      if (p.platform !== expect.platform) say(`chạy trên ${p.platform}, cần ${expect.platform}`);
      if (p.package !== expect.package) say(`chạy trên gói ${p.package}, cần ${expect.package}`);
      const pinned = PINS.runners[p.suite];
      if (![pinned.sha256, ...(pinned.also ?? []).map((x) => x.sha256)].includes(p.runner)) say(`bộ kiểm có mã ${p.runner}, đã ghim ${PINS.runners[p.suite].sha256}`);
    }
    for (const x of p.payloads ?? []) payloads.set(x, p.from);
    for (const x of p.programs ?? []) programs.set(x, p.from);
    for (const x of p.commits ?? []) if (x !== expect.cad) say(`có lượt gọi chạy runtime ${x}, cần ${expect.cad}`);
    if (p.windows !== undefined && p.windows !== (expect.platform === 'win32')) say(`nhật ký của ${p.windows ? 'Windows' : 'một hệ không phải Windows'}, cần ${expect.platform}`);
    if (p.names && !p.names.has(expect.package)) say(`nhật ký không nhắc tới gói ${expect.package}`);
    if (p.lab !== undefined && p.lab !== expect.lab) say(`nguồn Lab ${p.lab}, cần ${expect.lab}`);
    if (p.short) {
      if (!(p.short.length === 2 && expect.lab.startsWith(p.short[0]) && expect.cad.startsWith(p.short[1]))) say(`bản ${p.label}, cần Lab ${expect.lab.slice(0, 8)} và CAD ${expect.cad.slice(0, 8)}`);
    } else if (p.cad !== expect.cad) say(`nguồn CAD ${p.cad}, cần ${expect.cad}`);
    for (const r of p.rows) {
      const key = [expect.platform, expect.package, p.suite, r.column, r.id].join('|');
      if (lines.has(key)) say(`trùng khóa ${p.suite} ${r.column} ${r.id}`);
      else lines.set(key, { suite: p.suite, column: r.column, id: r.id, need: needOf(p.suite, r.column, r.id), status: r.status, why: r.why, from: p.from });
    }
  }
  if (packages.size > 1) errors.push(`không cộng kết quả của ${packages.size} gói khác nhau: ${[...packages].join(', ')}`);
  if (systems.size > 1) errors.push(`không cộng kết quả của ${systems.size} hệ khác nhau: ${[...systems].join(', ')}`);
  // The ZIP is named by whoever starts a run; what was in it, each run has read for itself.
  if (payloads.size > 1) errors.push(`cùng một mã ZIP mà ${payloads.size} nội dung gói khác nhau: ${[...payloads].map(([x, from]) => `${x} (${from})`).join(', ')}`);
  for (const f of ['cad3d-mcp', 'plate-studio']) {
    const all = [...programs.keys()].filter((x) => x.startsWith(`${f} `));
    if (all.length > 1) errors.push(`${all.length} tệp ${f} khác nhau: ${all.map((x) => `${x.split(' ')[1]} (${programs.get(x)})`).join(', ')}`);
  }
  if (!parts.length) errors.push('không có kết quả nào');
  const rows = suites.flatMap((suite) => Object.entries(PLAN[suite]).flatMap(([column, p]) => [...p.required, ...(p.x08 ?? []), ...p.optional].map((id) => lines.get([expect.platform, expect.package, suite, column, id].join('|')) ?? { suite, column, id, need: needOf(suite, column, id), status: 'NOT_RUN', why: 'không có kết quả nào cho ca này', from: null })));
  const must = rows.filter((r) => r.need !== 'optional');
  for (const r of rows.filter((x) => x.status === 'FAIL')) errors.push(`${r.suite} ${r.column} ${r.id} hỏng: ${String(r.why ?? 'không ghi lý do').split('\n')[0].slice(0, 200)}`);
  const open = must.filter((r) => ['BLOCKED', 'NOT_RUN'].includes(r.status));
  // A total is told only of results that may be used at all.
  const totals = errors.length ? null : Object.fromEntries(suites.map((suite) => {
    const fixed = count(rows.filter((r) => r.suite === suite && r.need === 'required'));
    if (suite !== 'v4') return [suite, { required: fixed }];
    const x08 = count(rows.filter((r) => r.suite === suite && r.need === 'x08'));
    return [suite, { required: fixed, x08, all: { of: fixed.of + x08.of, PASS: sum([fixed, x08].map((c) => ({ platform: expect.platform, package: expect.package, passed: c.PASS }))) } }];
  }));
  const routes = Object.fromEntries(['direct', ...ORDER].map((column) => {
    const of = Object.fromEntries(suites.filter((s) => PLAN[s][column]).map((s) => {
      const mine = must.filter((r) => r.suite === s && r.column === column);
      return [s, { ...count(mine), status: mine.some((r) => r.status === 'FAIL') ? 'FAIL' : mine.every((r) => r.status === 'PASS') ? 'PASS' : 'OPEN' }];
    }));
    const all = Object.values(of).map((x) => x.status);
    // A run that cannot be used says nothing about a route, however green its lines are.
    return [column, { name: NAME[column], status: all.includes('FAIL') ? 'FAIL' : errors.length ? 'NOT_USABLE' : all.every((x) => x === 'PASS') ? 'PASS' : 'OPEN', suites: of }];
  }));
  const status = errors.length ? 'FAIL' : open.length ? 'OPEN' : 'PASS';
  const [raw, whole] = [parts.length > 0 && parts.every((p) => p.kind === 'raw'), status === 'PASS'];
  // A report was read whole only where it has a line for each case that has to be in it, passed or not.
  const unread = must.filter((r) => r.from === null).length;
  const level = (ok, why) => (ok ? { status: 'PASS' } : { status: 'NOT_RUN', why });
  return {
    schema: 'hsa.proof-report/v1', status, stage: 'RC_INTERNAL', trial: 'CLOSED', public: 'CLOSED', expect, pins: PINS.runners,
    levels: {
      A_SELF_TESTED: { status: 'NOT_SAID', why: 'là lời của bên A, bộ đọc này không nói thay' },
      B_PROBE_ON_A_CI: level(whole && expect.builtBy === 'A' && expect.ranBy === 'A_CI', expect.ranBy === 'A_CI' ? 'chưa đủ mọi ca bắt buộc' : 'lượt này không chạy ở CI của bên A'),
      B_REVIEWED_REPORT: level(parts.length > 0 && !errors.length && !unread && expect.builtBy === 'A', expect.builtBy !== 'A' ? 'gói này không do bên A dựng' : errors.length || !parts.length ? 'báo cáo không dùng được' : `báo cáo thiếu hẳn ${unread} ca bắt buộc`),
      B_RERAN_SAME_BYTES: level(whole && raw && expect.builtBy === 'A' && ['B_CI', 'B_LOCAL'].includes(expect.ranBy), expect.builtBy === 'A' ? 'bên B chưa chạy lại trên cùng tệp' : 'gói này do bên B tự dựng từ nguồn của A: SOURCE_PINNED, không phải cùng tệp'),
    },
    read: parts.map(({ rows: r, columns, ended, names, wrong, payloads: _, commits, programs: __, ...p }) => ({ ...p, cases: r.length, usable: !wrong.length })), totals, routes,
    replaced: suites.includes('v4') ? replaced(rows, !errors.length) : null,
    historical: { what: REPLACED.historical.what, sha256: REPLACED.historical.sha256, status: oldZip === null ? 'UNVERIFIED' : oldZip === REPLACED.historical.sha256 ? 'VERIFIED' : 'OTHER_FILE', note: REPLACED.historical.note },
    errors, open: open.map(({ suite, column, id, need, status: s, why }) => ({ suite, column, id, need, status: s, why })), rows,
    note: 'Chỉ nói về đúng gói, đúng hệ ở expect. Ba bộ báo riêng, không cộng thành một số. Đây là số phép kiểm, không phải số tính năng hay số người dùng. Windows Server CI không thay cho Windows 11. Không dòng nào là phiên có người đăng nhập, là chữ ký hay là duyệt phát hành.',
  };
}

const cell = (t) => String(t ?? '').replaceAll('|', '\\|').replace(/\s+/g, ' ').slice(0, 220);
/** The report for people. */
export function markdown(r) {
  const of = (x) => (x ? `${x.PASS}/${x.of}${x.status && x.status !== 'PASS' ? ` ${x.status}` : ''}` : '');
  const system = { linux: 'Linux', win32: r.expect.ranBy === 'WINDOWS_11' ? 'Windows 11' : 'Windows Server CI' }[r.expect.platform] ?? r.expect.platform;
  return `${[
    `# Báo cáo đọc độc lập, ${system}: ${r.status}`, '', r.note, '',
    '| Thứ | Giá trị |', '|---|---|', `| Gói ZIP, SHA-256 | \`${r.expect.package}\` |`, `| Ai dựng, ai chạy | ${r.expect.builtBy}, ${r.expect.ranBy} |`, `| Nguồn Lab | \`${r.expect.lab}\` |`, `| Runtime CAD | \`${r.expect.cad}\` |`, `| CI | ${r.expect.ci ?? 'không có'} |`, ...Object.entries(r.pins).map(([k, p]) => `| Bộ kiểm ${k} | \`${p.sha256}\` |`), '',
    '## Mức bằng chứng', '', '| Mức | | Vì sao |', '|---|---|---|', ...Object.entries(r.levels).map(([k, x]) => `| ${k} | ${x.status} | ${x.why ?? ''} |`), '',
    '## Từng tuyến', '', `| Tuyến | Kết luận | ${Object.keys(PLAN).join(' | ')} |`, `|---|---|${Object.keys(PLAN).map(() => '---').join('|')}|`, ...Object.values(r.routes).filter((x) => Object.keys(x.suites).length).map((x) => `| ${x.name} | **${x.status}** | ${Object.keys(PLAN).map((s) => of(x.suites[s])).join(' | ')} |`), '',
    ...(r.totals ? [...(r.totals.v4 ? [`v4: bảng cố định ${of(r.totals.v4.required)}, X08 ${of(r.totals.v4.x08)}, cả hai ${r.totals.v4.all.PASS}/${r.totals.v4.all.of}.`] : []), ...['v5', 'v6'].filter((s) => r.totals[s]).map((s) => `${s}: ${of(r.totals[s].required)} theo bảng ca của ${s}.`), ''] : ['Không có số tổng nào: có kết quả không dùng được.', '']),
    ...(r.replaced ? ['## Thay mười ca A01–A10 của v2', '', '| Mã cũ | Mã thay | | Còn thiếu |', '|---|---|---|---|', ...r.replaced.map((x) => `| ${x.from} | ${x.to.join(', ')} | ${x.status} | ${cell((x.lacks ?? []).join('; '))} |`), '', `${r.historical.what}: ${r.historical.status}. ${r.historical.note}`, ''] : []),
    ...(r.errors.length ? ['## Hỏng hoặc không dùng được', '', ...r.errors.slice(0, 200).map((e) => `- ${cell(e)}`), ''] : []),
    ...(r.open.length ? ['## Bắt buộc mà còn mở', '', '| Bộ | Tuyến | Ca | Trạng thái | Lý do |', '|---|---|---|---|---|', ...r.open.slice(0, 400).map((o) => `| ${o.suite} | ${NAME[o.column]} | ${o.id} | ${o.status} | ${cell(o.why)} |`), ''] : []),
    '## Không bắt buộc và chưa chạy', '', '| Bộ | Ca | Tuyến | Lý do |', '|---|---|---|---|',
    ...[...r.rows.filter((x) => x.need === 'optional' && x.status !== 'PASS').reduce((m, x) => { const k = `| ${x.suite} | ${x.id} `; const v = m.get(k) ?? { at: [], why: cell(x.why) }; v.at.push(NAME[x.column]); return m.set(k, v); }, new Map())].map(([k, v]) => `${k}| ${v.at.join(', ')} | ${v.why} |`),
  ].join('\n').trimEnd()}\n`;
}

/** The table of `replaced.json` for people, as it lies in `A01-A10.md`. */
export const replacedPage = (all = REPLACED) => `${[
  '# Mười ca A01–A10 của v2 và ca thay cho chúng', '', '<!-- Viết ra từ replaced.json bằng: node report.mjs --replaced A01-A10.md. Sửa ở replaced.json. -->', '', all.note, '',
  `Hợp đồng che: \`${all.contract.id}\`, SHA-256 \`${all.contract.sha256}\`. Sáu đường: ${all.runs.map((c) => NAME[c]).join(', ')}. Ca chấm chính người chấm: \`${all.judge}\`, đặt lỗi vào câu trả lời thật rồi xem có bị bắt.`, '',
  '| Mã cũ | Mã thay | Được phép khác | So thế nào | Phải từ chối |', '|---|---|---|---|---|',
  ...all.rows.map((r) => `| ${[r.from, r.to.join(', '), r.allowed, r.how, r.refuses].map((t) => t.replaceAll('|', '\\|')).join(' | ')} |`), '',
  '## Ca âm', '', 'Phép thử làm hỏng có chủ đích để thấy ca đó bắt được. Đường dẫn tính từ `apps/cad3d-mcp`.', '', '| Mã cũ | Tệp | Phép thử |', '|---|---|---|',
  ...all.rows.flatMap((r) => r.negatives.map(([file, words]) => `| ${r.from} | \`${file}\` | ${words.replaceAll('|', '\\|')} |`)), '',
  `Báo cáo cũ: \`${all.historical.what}\`, SHA-256 \`${all.historical.sha256}\`. ${all.historical.note}`,
].join('\n')}\n`;

export const codeOf = (status) => ({ PASS: 0, FAIL: 1 })[status] ?? 3;
const COLUMNS = new Set(Object.values(PLAN).flatMap(Object.keys));
/** The runs in `f`. One that died before its summary was written is a run too, known by the columns it had begun. */
export const runsIn = (f) => {
  if (existsSync(join(f, 'summary.json'))) return [f];
  const inside = readdirSync(f, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name);
  // A folder that has columns itself is a run without its summary, not a place where runs lie.
  if (inside.some((n) => COLUMNS.has(n))) return [f];
  return inside.filter((n) => PLAN[n] || existsSync(join(f, n, 'summary.json')) || readdirSync(join(f, n)).some((x) => COLUMNS.has(x))).map((n) => join(f, n)).sort();
};

/** What `--expect` must say, or why it cannot be used. */
export function expected(e) {
  const bad = [];
  for (const [k, form] of [['package', /^[0-9a-f]{64}$/], ['lab', /^[0-9a-f]{40}$/], ['cad', /^[0-9a-f]{40}$/], ['platform', /^(linux|win32)$/], ['builtBy', /^[AB]$/], ['ranBy', /^(A_CI|B_CI|B_LOCAL|WINDOWS_11)$/]]) if (!form.test(e?.[k] ?? '')) bad.push(k);
  if (e?.suites?.some((s) => !PLAN[s])) bad.push('suites');
  return bad;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const text = { type: 'string' };
  const many = { type: 'string', multiple: true, default: [] };
  let [v, expect] = [null, null];
  try {
    v = parseArgs({ options: { expect: text, run: many, log: many, sums: text, 'v2-zip': text, out: text, table: text, replaced: text } }).values;
    if (v.replaced) {
      writeFileSync(v.replaced, replacedPage());
      process.exit(0);
    }
    if (!v.expect || !(v.run.length || v.log.length)) throw new Error('--expect and at least one --run or --log are needed');
    for (const f of [v.expect, ...v.run, ...v.log, ...(v.sums ? [v.sums] : []), ...(v['v2-zip'] ? [v['v2-zip']] : [])]) if (!existsSync(f)) throw new Error(`${f}: there is nothing`);
    expect = JSON.parse(readFileSync(v.expect, 'utf8'));
    const bad = expected(expect);
    if (bad.length) throw new Error(`--expect does not say, or not as it has to: ${bad.join(', ')}`);
  } catch (e) {
    console.error(`${e.message}\nnode report.mjs --expect FILE.json [--run FOLDER]… [--log FILE]… [--sums FILE] [--v2-zip FILE] [--out FILE.json] [--table FILE.md]`);
    process.exit(2);
  }
  const altered = v.sums ? held(readFileSync(v.sums, 'utf8'), v.run.map((f) => resolve(f)), dirname(resolve(v.sums))).filter((w) => !w.startsWith(relative(dirname(resolve(v.sums)), resolve(v.sums)))) : [];
  const parts = [...v.run.flatMap((f) => (runsIn(f).length ? runsIn(f) : [f])).map(fromRun), ...v.log.flatMap((f) => fromLog(readFileSync(f, 'utf8'), resolve(f).split(sep).at(-1)))];
  const r = judge(parts, expect, { altered, oldZip: v['v2-zip'] ? createHash('sha256').update(readFileSync(v['v2-zip'])).digest('hex') : null });
  if (v.out) writeFileSync(v.out, `${JSON.stringify(r, null, 1)}\n`);
  if (v.table) writeFileSync(v.table, markdown(r));
  console.log(markdown(r).split('\n## Không bắt buộc')[0]);
  console.log(r.status);
  process.exitCode = codeOf(r.status);
}
