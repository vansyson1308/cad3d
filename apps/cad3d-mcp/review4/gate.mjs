// Reads what a run of `review.mjs` has left and says whether it may pass. It takes nothing over from the
// runner: no code, no count and no verdict. `profiles.json` says which cases a column has and which of
// them must pass, the same for every run, so that a run that lacked something is not measured by less.
//
//   node gate.mjs --run FOLDER [--columns claude-plugin,stdio,…] [--package-sha256 SHA256] [--out FILE.json]
//
// Without --columns every column is asked for. Exit code: 0 all of them pass; 1 something failed, or a file
// is not what it should be; 3 nothing failed, but something that has to pass was not run; 2 for a call
// that made no sense.

import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const STATUSES = ['PASS', 'FAIL', 'BLOCKED', 'NOT_RUN'];
const EXTRA = ['trang', 'v2'];

/** The JSON in `file`, or what is wrong with it. A file that is there and has nothing in it is no file. */
export function read(file) {
  if (!existsSync(file)) return { wrong: 'không có tệp' };
  if (!statSync(file).size) return { wrong: 'tệp rỗng' };
  try {
    const value = JSON.parse(readFileSync(file, 'utf8'));
    return value !== null && typeof value === 'object' && !Array.isArray(value) ? { value } : { wrong: 'không phải một đối tượng JSON' };
  } catch {
    return { wrong: 'không phải JSON trọn vẹn' };
  }
}

const twiceIn = (ids) => [...new Set(ids.filter((id, k) => ids.indexOf(id) !== k))];

/**
 * A list of cases by itself: every id once, no other and none left out, every status one of the four, the
 * four adding up to what is told. Gives the faults and the counts, which it has counted itself.
 */
export function counted(cases, ids, told) {
  const wrong = [];
  if (!Array.isArray(cases) || !cases.length) return { wrong: ['không có ca nào'], counts: null };
  const have = cases.map((c) => c?.id);
  for (const id of twiceIn(have)) wrong.push(`${id}: có hai lần`);
  for (const id of ids) if (!have.includes(id)) wrong.push(`${id}: không có trong kết quả`);
  for (const id of new Set(have)) if (!ids.includes(id)) wrong.push(`${id}: không thuộc danh sách`);
  const counts = Object.fromEntries(STATUSES.map((s) => [s, 0]));
  for (const c of cases) {
    if (!STATUSES.includes(c.status)) wrong.push(`${c.id}: trạng thái ${c.status}`);
    else counts[c.status] += 1;
    if (c.missing) wrong.push(`${c.id}: phần kiểm không để lại kết quả`);
    if ((c.status === 'NOT_RUN' || c.status === 'BLOCKED') && !c.why) wrong.push(`${c.id}: ${c.status} mà không nói vì sao`);
  }
  const sum = STATUSES.reduce((n, s) => n + counts[s], 0);
  if (sum !== ids.length) wrong.push(`tổng ${sum}, danh sách có ${ids.length}`);
  for (const s of STATUSES) if (told?.[s] !== undefined && told[s] !== counts[s]) wrong.push(`${s}: kết quả ghi ${told[s]}, đếm lại được ${counts[s]}`);
  for (const [s, n] of Object.entries(told ?? {})) if (!STATUSES.includes(s) && n) wrong.push(`${n} ca ${s}`);
  return { wrong, counts };
}

/** What a column comes to: `unmet` are the cases that must pass and did not, `failed` those that failed. */
function judged(cases, required, wrong) {
  const of = (id) => cases.find((c) => c.id === id)?.status ?? null;
  const unmet = required.filter((id) => of(id) !== 'PASS').map((id) => ({ id, status: of(id) }));
  const failed = cases.filter((c) => c.status === 'FAIL').map((c) => c.id);
  return { status: wrong.length || failed.length ? 'FAIL' : unmet.length ? 'OPEN' : 'PASS', wrong, required: { of: required.length, passed: required.length - unmet.length }, unmet, failed };
}

/** One way in: its `result.json`, held to its profile and to the files that its parts have left. */
function columnOf(run, host, profiles, about) {
  const p = profiles.columns[host];
  const ids = Object.keys(profiles.cases);
  const { value: r, wrong: none } = read(join(run, host, 'result.json'));
  if (none) return { status: existsSync(join(run, host)) ? 'FAIL' : 'NOT_RUN', wrong: existsSync(join(run, host)) ? [`result.json: ${none}`] : [], required: { of: p.required.length, passed: 0 }, unmet: p.required.map((id) => ({ id, status: null })), failed: [] };
  const { wrong, counts } = counted(r.cases, ids, r.counts);
  if (r.host !== host) wrong.push(`result.json là của ${r.host}`);
  if (r.standIn) wrong.push('chạy bằng bản thế, không phải plugin thật');
  if (r.total !== ids.length) wrong.push(`total ghi ${r.total}`);
  if (r.clientVerified?.status !== 'NOT_RUN') wrong.push('bộ kiểm tự nhận đã xác nhận trong ứng dụng thật');
  if (r.package?.listSha256 !== about.package?.listSha256) wrong.push('chạy trên một gói khác với summary.json');
  // What the parts themselves have written says the same of every case.
  for (const part of ['host', 'layer', 'reach']) {
    const { value: raw, wrong: bad } = read(join(run, host, `${part}.json`));
    if (bad) {
      wrong.push(`${part}.json: ${bad}`);
      continue;
    }
    for (const id of twiceIn((raw.checks ?? []).map((c) => c.id))) wrong.push(`${part}.json: ${id} có hai lần`);
    for (const c of r.cases ?? []) if (c.part === part) {
      const own = raw.checks?.find((x) => x.id === c.id);
      if (!own) wrong.push(`${c.id}: ${part}.json không có ca này`);
      else if (own.status !== c.status) wrong.push(`${c.id}: ${part}.json ghi ${own.status}, result.json ghi ${c.status}`);
    }
    for (const c of raw.checks ?? []) if (!ids.includes(c.id)) wrong.push(`${part}.json: ${c.id} không thuộc danh sách`);
  }
  // A run says of itself what was asked of it. Less than the profile is told, and measured by the profile.
  const less = p.required.filter((id) => !(r.cases ?? []).find((c) => c.id === id)?.required);
  return { ...judged(r.cases ?? [], p.required, wrong), counts, ...(less.length && { notAskedForInThisRun: less }), launch: (r.launch ?? []).map((l) => l.form), legacy: r.layer?.legacy ?? null };
}

/** The gate over the folder `run`. `asked` are the columns, `zip` the sum of the package that is expected. */
export function gate(run, { profiles, asked = [...Object.keys(profiles.columns), ...EXTRA], zip = null }) {
  const { value: about, wrong: none } = read(join(run, 'summary.json'));
  const wrong = [];
  if (none) wrong.push(`summary.json: ${none}`);
  else {
    if (about.stopped) wrong.push(`lượt chạy dừng ngang: ${about.stopped.code}`);
    if (about.outputs?.found?.length) wrong.push(...about.outputs.found.map((x) => `tệp kết quả: ${x}`));
    if (zip && about.package?.zipSha256 !== zip) wrong.push(`gói đã chạy có SHA-256 ${about.package?.zipSha256}, cần ${zip}`);
    if ((about.clients ?? []).some((c) => c.clientVerified?.status !== 'NOT_RUN')) wrong.push('summary.json tự nhận đã xác nhận trong ứng dụng thật');
  }
  const columns = {};
  for (const host of asked) {
    if (host === 'v2') {
      const { value: r, wrong: bad } = read(join(run, 'v2', 'result.json'));
      if (bad) columns.v2 = { status: existsSync(join(run, 'v2')) ? 'FAIL' : 'NOT_RUN', wrong: existsSync(join(run, 'v2')) ? [bad] : [], required: { of: profiles.v2.required.length, passed: 0 }, unmet: [], failed: [] };
      else {
        const { wrong: w, counts } = counted(r.cases, profiles.v2.ids, r.counts);
        if (r.probeFilesSha256 !== profiles.v2.probeFilesSha256) w.push('tệp của bộ kiểm v2 đã khác bản đã giao');
        columns.v2 = { ...judged(r.cases ?? [], profiles.v2.required, w), counts };
      }
    } else if (host === 'trang') {
      const { value: r, wrong: bad } = read(join(run, 'trang', 'drawing.json'));
      if (bad) columns.trang = { status: existsSync(join(run, 'trang')) ? 'FAIL' : 'NOT_RUN', wrong: existsSync(join(run, 'trang')) ? [bad] : [], required: { of: profiles.page.length, passed: 0 }, unmet: [], failed: [] };
      else {
        const cases = (r.checks ?? []).filter((c) => profiles.page.includes(c.id));
        const { wrong: w, counts } = counted(cases, profiles.page, null);
        columns.trang = { ...judged(r.checks ?? [], profiles.page, w), counts };
      }
    } else columns[host] = columnOf(run, host, profiles, about ?? {});
  }
  const all = Object.values(columns).map((c) => c.status);
  const status = wrong.length || all.includes('FAIL') ? 'FAIL' : all.every((s) => s === 'PASS') ? 'PASS' : 'OPEN';
  return { schema: 'hsa.cad-connect-review-gate/v4', status, asked, package: about?.package ? { id: about.package.id, zipSha256: about.package.zipSha256 ?? null, listSha256: about.package.listSha256 } : null, on: about?.on ? { platform: about.on.platform, wine: about.on.wine, ci: about.on.ci } : null, wrong, columns, note: 'Cổng này chỉ nói về lượt chạy của bộ kiểm. Nó không xác nhận trong ứng dụng thật, không ký, không duyệt.' };
}

export const codeOf = (status) => ({ PASS: 0, FAIL: 1, OPEN: 3 })[status];

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const text = { type: 'string' };
  let given;
  const profiles = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'profiles.json'), 'utf8'));
  try {
    given = parseArgs({ options: { run: text, columns: text, 'package-sha256': text, out: text } }).values;
    if (!given.run || !existsSync(given.run)) throw new Error('--run is the folder that review.mjs has written into');
    given.asked = given.columns?.split(',');
    for (const c of given.asked ?? []) if (!profiles.columns[c] && !EXTRA.includes(c)) throw new Error(`--columns: ${c} is none of ${[...Object.keys(profiles.columns), ...EXTRA].join(', ')}`);
  } catch (e) {
    console.error(`${e.message}\nnode gate.mjs --run FOLDER [--columns NAME,…] [--package-sha256 SHA256] [--out FILE.json]`);
    process.exit(2);
  }
  const g = gate(given.run, { profiles, asked: given.asked, zip: given['package-sha256'] ?? null });
  if (given.out) writeFileSync(given.out, `${JSON.stringify(g, null, 2)}\n`);
  for (const w of g.wrong) console.log(`SAI  ${w}`);
  for (const [name, c] of Object.entries(g.columns)) {
    console.log(`${c.status.padEnd(8)} ${name.padEnd(14)} ${c.required.passed}/${c.required.of} ca bắt buộc${c.counts ? `; ${STATUSES.map((s) => `${s} ${c.counts[s]}`).join(', ')}, tổng ${STATUSES.reduce((n, s) => n + c.counts[s], 0)}` : ''}`);
    for (const w of c.wrong.slice(0, 20)) console.log(`         sai: ${w}`);
    if (c.failed.length) console.log(`         hỏng: ${c.failed.join(' ')}`);
    if (c.unmet.length && c.status !== 'NOT_RUN') console.log(`         chưa đạt: ${c.unmet.map((u) => `${u.id} ${u.status}`).join(', ')}`);
  }
  console.log(g.status);
  process.exitCode = codeOf(g.status);
}
