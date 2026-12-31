// Reads what a run of `review.mjs` of this folder has left and says whether it may pass. Like the gate of
// version 4 it takes no count and no verdict over from the runner: `profiles.json` says which cases a
// column has and which must pass, and `runtimes.json` which builds of CAD are known to have the fault.
//
//   node gate.mjs --run FOLDER [--columns direct,stdio,…] [--part cancel,firmware] [--package-sha256 SHA256] [--out FILE.json]
//
// Without --columns every column is asked for, and without --part both parts. Exit code: 0 all of it
// passes; 1 something failed, or a file is not what it should be; 3 nothing failed but something that has
// to pass was not run, or the build is one that has the fault; 2 for a call that made no sense.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { counted, read } from '../review4/gate.mjs';

const here = dirname(fileURLToPath(import.meta.url));
/** Which cases are of which part: the letter of their names says so. */
const LETTER = { cancel: 'K', firmware: 'E' };

/** Whether a build is `before` or `after`. The word of whoever ran it counts only where the list is silent. */
export function profileOf(runtime, runtimes) {
  const listed = runtimes[runtime?.sha]?.profile ?? null;
  const wrong = [];
  if (listed && runtime.profile !== listed) wrong.push(`chạy như ${runtime.profile}, runtimes.json ghi ${listed} cho bản này`);
  return { profile: listed ?? 'after', wrong };
}

/** One way in, held to `profiles` and to the files that its parts have left. */
function columnOf(run, id, { profiles, runtimes, parts, about }) {
  const letters = parts.map((p) => LETTER[p]);
  const mine = (x) => letters.includes(x[0]);
  const required = profiles.columns[id].required.filter(mine);
  const there = existsSync(join(run, id));
  const { value: r, wrong: none } = read(join(run, id, 'result.json'));
  if (none) return { status: there ? 'FAIL' : 'NOT_RUN', wrong: there ? [`result.json: ${none}`] : [], required: { of: required.length, passed: 0 }, unmet: required.map((x) => ({ id: x, status: null })), failed: [], counts: null };
  const { wrong, counts } = counted(r.cases, profiles.ids, r.counts);
  if (r.column !== id) wrong.push(`result.json là của ${r.column}`);
  if (r.clientVerified?.status !== 'NOT_RUN') wrong.push('bộ kiểm tự nhận đã xác nhận trong ứng dụng thật');
  for (const f of ['cad3d-mcp', 'plate-studio']) if (r.runtime?.files?.[f]?.sha256 !== about?.runtime?.files?.[f]?.sha256) wrong.push(`${f} khác với summary.json`);
  if ((r.package?.listSha256 ?? null) !== (about?.package?.listSha256 ?? null)) wrong.push('chạy trên một gói khác với summary.json');
  const { profile, wrong: said } = profileOf(r.runtime, runtimes);
  wrong.push(...said);
  // What the parts themselves have written says the same of every case.
  for (const part of parts) {
    if (!profiles.columns[id].required.some((x) => x[0] === LETTER[part])) continue;
    const { value: raw, wrong: bad } = read(join(run, id, `${part}.json`));
    if (bad) {
      wrong.push(`${part}.json: ${bad}`);
      continue;
    }
    const own = new Map();
    for (const c of raw.checks ?? []) {
      if (own.has(c.id)) wrong.push(`${part}.json: ${c.id} có hai lần`);
      own.set(c.id, c.status);
    }
    for (const c of r.cases ?? []) if (c.id?.[0] === LETTER[part] && (own.get(c.id) ?? null) !== c.status) wrong.push(`${c.id}: ${part}.json ghi ${own.get(c.id) ?? 'không có'}, result.json ghi ${c.status}`);
  }
  const of = (x) => (r.cases ?? []).find((c) => c.id === x);
  const unmet = required.filter((x) => of(x)?.status !== 'PASS').map((x) => ({ id: x, status: of(x)?.status ?? null }));
  const failed = (r.cases ?? []).filter((c) => c.status === 'FAIL').map((c) => c.id);
  const known = profiles.knownFaults[profile] ?? [];
  const news = failed.filter((x) => !known.some((k) => k.id === x && k.codes.includes(of(x).trouble?.code)));
  const status = wrong.length || news.length ? 'FAIL' : failed.length ? 'KNOWN_FAULT' : unmet.length ? 'OPEN' : 'PASS';
  return { status, profile, wrong, required: { of: required.length, passed: required.length - unmet.length }, unmet, failed, counts, launch: (r.launch ?? []).map((l) => l.form), times: r.times ?? null };
}

/** The gate over the folder `run`. */
export function gate(run, { profiles, runtimes, asked = Object.keys(profiles.columns), parts = Object.keys(LETTER), zip = null }) {
  const { value: about, wrong: none } = read(join(run, 'summary.json'));
  const wrong = [];
  if (none) wrong.push(`summary.json: ${none}`);
  else {
    if (about.schema !== 'hsa.cad-connect-review-summary/v5') wrong.push(`summary.json là ${about.schema}`);
    if (about.stopped) wrong.push(`lượt chạy dừng ngang: ${about.stopped.code}`);
    if (zip && about.package?.zipSha256 !== zip) wrong.push(`gói đã chạy có SHA-256 ${about.package?.zipSha256 ?? null}, cần ${zip}`);
  }
  const columns = Object.fromEntries(asked.map((id) => [id, columnOf(run, id, { profiles, runtimes, parts: id === 'direct' ? parts.filter((p) => p === 'cancel') : parts, about })]));
  const all = Object.values(columns).map((c) => c.status);
  const status = wrong.length || all.includes('FAIL') ? 'FAIL' : all.length && all.every((s) => s === 'PASS') ? 'PASS' : all.includes('KNOWN_FAULT') ? 'KNOWN_FAULT' : 'OPEN';
  return {
    schema: 'hsa.cad-connect-review-gate/v5', status, asked, parts, runtime: about?.runtime ?? null,
    package: about?.package ? { id: about.package.id, zipSha256: about.package.zipSha256 ?? null, listSha256: about.package.listSha256 } : null,
    on: about?.on ? { platform: about.on.platform, wine: about.on.wine, ci: about.on.ci } : null, wrong, columns,
    note: 'Chỉ nói về ca K và E của v5. Bảng 408 ca của v4 do review4/gate.mjs chấm. Không xác nhận trong ứng dụng thật, không ký, không duyệt.',
  };
}

export const codeOf = (status) => ({ PASS: 0, FAIL: 1 })[status] ?? 3;

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const text = { type: 'string' };
  const json = (name) => JSON.parse(readFileSync(join(here, name), 'utf8'));
  const profiles = json('profiles.json');
  let given;
  try {
    given = parseArgs({ options: { run: text, columns: text, part: text, 'package-sha256': text, out: text } }).values;
    if (!given.run || !existsSync(given.run)) throw new Error('--run is the folder that review.mjs has written into');
    given.asked = given.columns?.split(',');
    given.parts = given.part?.split(',');
    for (const c of given.asked ?? []) if (!profiles.columns[c]) throw new Error(`--columns: ${c} is none of ${Object.keys(profiles.columns).join(', ')}`);
    for (const p of given.parts ?? []) if (!LETTER[p]) throw new Error(`--part: ${p} is none of ${Object.keys(LETTER).join(', ')}`);
  } catch (e) {
    console.error(`${e.message}\nnode gate.mjs --run FOLDER [--columns NAME,…] [--part cancel,firmware] [--package-sha256 SHA256] [--out FILE.json]`);
    process.exit(2);
  }
  const g = gate(given.run, { profiles, runtimes: json('runtimes.json').runtimes, asked: given.asked, parts: given.parts, zip: given['package-sha256'] ?? null });
  if (given.out) writeFileSync(given.out, `${JSON.stringify(g, null, 2)}\n`);
  for (const w of g.wrong) console.log(`SAI  ${w}`);
  for (const [name, c] of Object.entries(g.columns)) {
    console.log(`${c.status.padEnd(12)} ${name.padEnd(14)} ${c.required.passed}/${c.required.of} ca bắt buộc${c.profile ? `, runtime ${c.profile}` : ''}`);
    for (const w of c.wrong.slice(0, 20)) console.log(`         sai: ${w}`);
    if (c.failed.length) console.log(`         hỏng: ${c.failed.join(' ')}`);
    if (c.unmet.length && c.status !== 'NOT_RUN') console.log(`         chưa đạt: ${c.unmet.map((u) => `${u.id} ${u.status}`).join(', ')}`);
  }
  console.log(g.status);
  process.exitCode = codeOf(g.status);
}
