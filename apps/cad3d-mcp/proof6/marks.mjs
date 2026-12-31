// The cancelling told mark by mark: how many calls were taken back at each delay, how many of them left a
// draft, and the sum over all marks beside it, named as a sum. What is told of one mark is never told of all.
//
//   node marks.mjs [--least N] [--out FILE.json] [--table FILE.md] RUN…
//
// Each RUN is a folder that `review5/review.mjs` has written into. A column is told apart by the system, by
// the sums of the two programs and by the way in, and no two of these are added up. Exit code: 0 every run
// has every mark at least N times (10), 1 a mark is missing, too seldom, or does not add up, 2 for a call that
// made no sense. How many drafts were left decides nothing here: that is the gate's part.

import { existsSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { read } from '../review4/gate.mjs';
import { DELAYS } from '../review5/cases.mjs';

const sum = (rows, f) => rows.reduce((n, r) => n + f(r), 0);

/** One way in of one run: its marks, their sum and what is wrong with them. */
export function marksOf({ facts, on, runtime, column, times }, least = 10) {
  const wrong = [];
  const given = facts?.cancel?.early?.rows ?? [];
  const rows = DELAYS.map((ms) => {
    const all = given.filter((r) => r.delay === `${ms} ms`);
    if (all.length !== 1) wrong.push(`${ms} ms: ${all.length ? 'có hơn một dòng' : 'không có dòng nào'}`);
    const r = all[0];
    if (r && r.tried < least) wrong.push(`${ms} ms: ${r.tried} lần, cần ít nhất ${least}`);
    if (r && (r.projects > r.tried || r.answered > r.tried)) wrong.push(`${ms} ms: ${r.projects} bản nháp, ${r.answered} câu trả lời trên ${r.tried} lần`);
    return { ms, tried: r?.tried ?? 0, drafts: r?.projects ?? null, answered: r?.answered ?? null };
  });
  for (const r of given) if (!DELAYS.some((ms) => r.delay === `${ms} ms`)) wrong.push(`${r.delay}: không thuộc danh sách mốc`);
  const total = { tried: sum(rows, (r) => r.tried), drafts: sum(rows, (r) => r.drafts ?? 0), answered: sum(rows, (r) => r.answered ?? 0) };
  if (facts?.cancel?.early && facts.cancel.early.calls !== total.tried) wrong.push(`bộ chạy ghi ${facts.cancel.early.calls} lời gọi, cộng các mốc được ${total.tried}`);
  const files = runtime?.files ?? {};
  if (!files['cad3d-mcp']?.sha256 || !files['plate-studio']?.sha256) wrong.push('không có mã băm của hai chương trình');
  return {
    key: [on?.platform ?? '?', on?.arch ?? '?', files['cad3d-mcp']?.sha256 ?? '?', files['plate-studio']?.sha256 ?? '?', column].join(' '),
    system: `${on?.platform ?? '?'} ${on?.arch ?? '?'} (${on?.os ?? on?.release ?? 'không rõ bản'})`, cad: runtime?.sha ?? null, column, times: times ?? null, rows, total, wrong,
  };
}

/** Every way in of the run in `folder`. */
export function runIn(folder, least) {
  const { value: s, wrong: none } = read(join(folder, 'summary.json'));
  if (none) return { folder: basename(resolve(folder)), wrong: [`summary.json: ${none}`], columns: [] };
  const names = readdirSync(folder, { withFileTypes: true }).filter((d) => d.isDirectory() && existsSync(join(folder, d.name, 'cancel.json'))).map((d) => d.name).sort();
  const columns = names.map((column) => {
    const { value: r, wrong } = read(join(folder, column, 'result.json'));
    return wrong ? { key: `${folder} ${column}`, column, rows: [], total: null, wrong: [`result.json: ${wrong}`] } : marksOf(r, least);
  });
  return { folder: basename(resolve(folder)), wrong: [...(s.stopped ? [`lượt chạy dừng ngang: ${s.stopped.code}`] : []), ...(names.length ? [] : ['không có đường nào'])], columns };
}

/** All runs together. The same programs, system and way in twice stand as two, and are told of. */
export function gathered(runs) {
  const wrong = runs.flatMap((r) => [...r.wrong.map((w) => `${r.folder}: ${w}`), ...r.columns.flatMap((c) => c.wrong.map((w) => `${r.folder}, ${c.column}: ${w}`))]);
  const keys = runs.flatMap((r) => r.columns.map((c) => c.key));
  const twice = keys.filter((k, i) => keys.indexOf(k) !== i);
  return { schema: 'hsa.cancel-marks/v1', status: wrong.length ? 'FAIL' : 'PASS', wrong, repeated: [...new Set(twice)], runs, note: 'Mỗi cột là một hệ, một cặp chương trình và một đường vào. Không cộng hai cột với nhau. Dòng tổng là tổng của các mốc, không phải kết quả của từng mốc.' };
}

/** For people: a line for each mark, `drafts/tries`, and the sum last. */
export function table(m) {
  const all = m.runs.flatMap((r) => r.columns.filter((c) => c.total).map((c) => ({ ...c, folder: r.folder })));
  const lines = ['# Bản nháp còn lại sau khi hủy, theo từng mốc', '', m.note, '', 'Mỗi ô: số bản nháp còn lại / số lần hủy ở mốc đó.', ''];
  const by = new Map();
  for (const c of all) {
    const k = `${c.system}, CAD ${c.cad?.slice(0, 8) ?? 'không rõ'}`;
    by.set(k, [...(by.get(k) ?? []), c]);
  }
  for (const [k, cs] of by) {
    lines.push(`## ${k}`, '', `| Hủy sau | ${cs.map((c) => `${c.column} (${c.folder})`).join(' | ')} |`, `|---|${cs.map(() => '---').join('|')}|`);
    for (const [i, ms] of DELAYS.entries()) lines.push(`| ${ms} ms | ${cs.map((c) => `${c.rows[i].drafts ?? 'không có'}/${c.rows[i].tried}`).join(' | ')} |`);
    lines.push(`| **Tổng ${DELAYS.length} mốc** | ${cs.map((c) => `**${c.total.drafts}/${c.total.tried}**`).join(' | ')} |`, '');
  }
  for (const w of m.wrong) lines.push(`- Sai: ${w}`);
  return `${lines.join('\n').trimEnd()}\n`;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  let v;
  try {
    v = parseArgs({ allowPositionals: true, options: { least: { type: 'string', default: '10' }, out: { type: 'string' }, table: { type: 'string' } } });
    if (!v.positionals.length) throw new Error('no run was given');
    for (const f of v.positionals) if (!existsSync(f)) throw new Error(`${f}: there is nothing`);
    if (!(Number.isInteger(Number(v.values.least)) && Number(v.values.least) > 0)) throw new Error('--least is a number above 0');
  } catch (e) {
    console.error(`${e.message}\nnode marks.mjs [--least N] [--out FILE.json] [--table FILE.md] RUN…`);
    process.exit(2);
  }
  const m = gathered(v.positionals.map((f) => runIn(f, Number(v.values.least))));
  if (v.values.out) writeFileSync(v.values.out, `${JSON.stringify(m, null, 2)}\n`);
  if (v.values.table) writeFileSync(v.values.table, table(m));
  process.stdout.write(table(m));
  process.exitCode = m.status === 'PASS' ? 0 : 1;
}
