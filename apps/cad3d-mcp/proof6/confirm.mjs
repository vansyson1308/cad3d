// Whether what Mạch Lab's CI has printed about one package holds together, and only then B's word on it.
// It reads one job's log, offline: the lines of the runners case by case, the list of the parts, and the
// report that Mạch Lab made of them. A word is about one package by its SHA-256 and about nothing else.
//
//   node confirm.mjs --expect FILE.json --log FILE --out FILE.json
//
// `--expect` is that of `report.mjs`, with `builtBy` "A" and `ranBy` "A_CI". `--out` may be there already:
// then the package is added, or said anew. Nothing is written when anything does not fit.
//
// Exit code: 0 confirmed; 1 not, and why; 2 for a call that made no sense.

import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { PINS, expected, fromLog, judge } from './report.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const sha = (x) => createHash('sha256').update(x).digest('hex');
/** The ways of spoiling the evidence that the contract asks Mạch Lab's own gate to find. */
export const SPOILS = ['thieu-x08', 'trung-id', 'log-rong', 'sai-pin', 'goi-khac', 'thieu-trinh-duyet', 'tron-ba-goi', 'chet-giua-chung', 'doi-byte'];
const plain = (text) => text.split(/\r?\n/).map((l) => l.replace(/^\uFEFF?\d{4}-\d\d-\d\dT[\d:.]+Z ?/, ''));

/** The file that the job printed under its name, or null. */
function printed(lines, name) {
  const from = lines.indexOf(`##[group]${name}`);
  const to = lines.indexOf('##[endgroup]', from);
  if (from < 0 || to < 0) return null;
  try { return JSON.parse(lines.slice(from + 1, to).join('\n')); } catch { return null; }
}
/** The printed list of the parts whose bytes have the digest `want`; a line feed or both signs may end a line. */
function listOf(lines, want) {
  for (let i = lines.indexOf('{'); i >= 0; i = lines.indexOf('{', i + 1)) {
    const to = lines.indexOf('}', i);
    if (to < 0) break;
    for (const eol of ['\n', '\r\n']) {
      const text = lines.slice(i, to + 1).join(eol);
      if ([text, text + eol].some((t) => sha(t) === want)) return JSON.parse(text);
    }
  }
  return null;
}

/** What does not fit, and the word for the package when nothing does not. */
export function confirm(text, expect, verdict) {
  const wrong = [];
  const say = (ok, w) => ok || wrong.push(w);
  say(expect.builtBy === 'A' && expect.ranBy === 'A_CI', 'chỉ xác nhận gói do bên A dựng và chạy ở CI của họ');
  const mine = judge(fromLog(text), { ...expect, suites: ['v4', 'v5', 'v6'] });
  mine.errors.slice(0, 40).forEach((e) => wrong.push(e));
  say(mine.status === 'PASS', `đọc nhật ký ra ${mine.status}, còn ${mine.open.length} ca bắt buộc mở`);
  say(mine.replaced.every((x) => x.status === 'PASS'), `A01–A10 chưa đủ: ${mine.replaced.filter((x) => x.status !== 'PASS').map((x) => x.from).join(' ')}`);

  const lines = plain(text);
  const [theirs, spoiled] = [printed(lines, 'report.json'), printed(lines, 'thu-hong.json')];
  if (!theirs) return { wrong: [...wrong, 'nhật ký không in report.json của bên A'], word: null, mine };
  const c = theirs.candidate ?? {};
  for (const k of ['package', 'lab', 'cad']) say(c[k] === expect[k], `report.json của bên A ghi ${k} ${c[k]}`);
  say({ 'linux-x64': 'linux', 'win-x64': 'win32', 'windows-x64': 'win32', 'win32-x64': 'win32' }[c.platform] === expect.platform, `report.json của bên A ghi hệ ${c.platform}`);
  say(Array.isArray(theirs.errors) && !theirs.errors.length, `report.json của bên A có ${theirs.errors?.length ?? 'không rõ bao nhiêu'} lỗi`);
  for (const [suite, pin] of Object.entries(PINS.runners)) {
    const s = theirs.suites?.[suite];
    say([pin.sha256, ...(pin.also ?? []).map((x) => x.sha256)].includes(s?.runner), `bộ kiểm ${suite} có mã ${s?.runner}, đã ghim ${pin.sha256}`);
    say(!s?.wrong?.length, `bên A ghi chỗ sai ở bộ ${suite}`);
  }
  // Case by case: what they say against what the runners have printed. Only the status counts, not their words.
  const key = (r) => `${r.suite} ${r.column} ${r.id}`;
  const [a, b] = [new Map((theirs.rows ?? []).map((r) => [key(r), r.status])), new Map(mine.rows.map((r) => [key(r), r.status]))];
  say(a.size === (theirs.rows ?? []).length, 'report.json của bên A có dòng trùng');
  const differ = [...new Set([...a.keys(), ...b.keys()])].filter((k) => a.get(k) !== b.get(k));
  say(!differ.length, `${differ.length} dòng khác nhau: ${differ.slice(0, 8).map((k) => `${k} (bên A ${a.get(k)}, nhật ký ${b.get(k)})`).join('; ')}`);
  const failed = (theirs.own ?? []).filter((x) => x.status === 'FAIL').map((x) => x.id);
  say((theirs.own ?? []).length > 0 && !failed.length, `phép thử của bên A hỏng: ${failed.join(' ') || 'không có dòng nào'}`);

  const list = listOf(lines, c.table);
  if (!list) wrong.push(`nhật ký không in bảng thành phần nào có mã ${c.table}`);
  else {
    say(list.package?.sha256 === expect.package, `bảng thành phần là của gói ${list.package?.sha256}`);
    say(list.sources?.lab === expect.lab && list.sources?.cad === expect.cad && list.sources?.recipe === c.recipe && list.sources?.dirty === false, 'bảng thành phần ghi nguồn khác, hoặc cây mã không sạch');
    say(list.payload?.sums === c.payload && list.extension?.sha256 === c.extension && ['claude', 'antigravity', 'openai'].every((p) => c.plugins?.[p] && list.plugins?.[p]?.sha256 === c.plugins[p]), 'bảng thành phần và report.json ghi mã khác nhau');
    say((list.setup?.sha256 ?? null) === (c.setup ?? null), 'bảng thành phần và report.json ghi tệp cài khác nhau');
  }
  // The four parts: accepted by the file of this folder, not by the package that is being looked at.
  const accepted = verdict.value.components.filter((x) => x.verdict === 'ACCEPTED');
  say(theirs.reviewed?.from === verdict.sha256, `bên A đọc kết luận có mã ${theirs.reviewed?.from}, ở đây là ${verdict.sha256}`);
  say([...(theirs.reviewed?.sha256 ?? [])].sort().join() === accepted.map((x) => x.contentSha256).sort().join(), 'bốn thành phần không phải đúng bốn mã đã nhận');
  say(accepted.some((x) => x.archiveSha256 === c.extension), `tiện ích có mã ${c.extension}, không phải tệp đã nhận`);
  const found = new Map((spoiled?.rows ?? []).map((r) => [r.id, r.status]));
  say(spoiled && !SPOILS.some((id) => found.get(id) !== 'PASS') && ![...found.values()].some((s) => s !== 'PASS'), `bằng chứng hỏng chưa bị bắt đủ: ${SPOILS.filter((id) => found.get(id) !== 'PASS').join(' ')}`);

  const word = {
    sha256: expect.package, platform: expect.platform, reviewedReport: true, replacements: true, reranSameBytes: false,
    lab: expect.lab, cad: expect.cad, recipe: c.recipe, table: c.table, setup: c.setup ?? null, extension: c.extension, ci: expect.ci,
    read: { v4: `${mine.totals?.v4.required.PASS}/${mine.totals?.v4.required.of}`, x08: `${mine.totals?.v4.x08.PASS}/${mine.totals?.v4.x08.of}`, v5: `${mine.totals?.v5.required.PASS}/${mine.totals?.v5.required.of}`, v6: `${mine.totals?.v6.required.PASS}/${mine.totals?.v6.required.of}`, rows: mine.rows.length },
    signing: c.signing ?? null, theirOpen: (theirs.open ?? []).map((x) => (typeof x === 'string' ? x : [x.suite, x.id, x.status].filter(Boolean).join(' '))),
  };
  return { wrong, word: wrong.length ? null : word, mine };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const one = { type: 'string' };
  let v;
  let expect;
  try {
    v = parseArgs({ options: { expect: one, log: one, out: one } }).values;
    if (!v.expect || !v.log || !v.out) throw new Error('--expect, --log and --out are needed');
    expect = JSON.parse(readFileSync(v.expect, 'utf8'));
    const bad = expected(expect);
    if (bad.length) throw new Error(`--expect: ${bad.join(', ')}`);
  } catch (e) {
    console.error(`${e.message}\nnode confirm.mjs --expect FILE.json --log FILE --out FILE.json`);
    process.exit(2);
  }
  const raw = readFileSync(join(here, 'verdict', 'components.json'));
  const r = confirm(readFileSync(v.log, 'utf8'), expect, { value: JSON.parse(raw), sha256: sha(raw) });
  if (r.wrong.length) {
    console.log(`KHÔNG xác nhận ${expect.package}:\n${r.wrong.map((w) => `  ${w}`).join('\n')}`);
    process.exit(1);
  }
  const before = existsSync(v.out) ? JSON.parse(readFileSync(v.out, 'utf8')) : { packages: [] };
  writeFileSync(v.out, `${JSON.stringify({
    schema: 'hsa.cad-package-word/v1',
    note: 'Lời của bên CAD về đúng những gói có mã dưới đây. reviewedReport: đã đọc nhật ký thô từng ca, đối chiếu với báo cáo của bên Lab, mã bộ kiểm và bảng thành phần. replacements: mười ca A01–A10 đã có ca thay đạt trên cả sáu đường của gói đó. reranSameBytes: bên CAD đã tự chạy lại trên cùng tệp. Không phải duyệt phát hành, không phải chữ ký, không phải đã kiểm trong ứng dụng có người đăng nhập. Viết ra bằng confirm.mjs.',
    packages: [...before.packages.filter((p) => p.sha256 !== expect.package), r.word],
  }, null, 2)}\n`);
  console.log(`Xác nhận ${expect.package}: ${r.word.read.rows} dòng khớp, v4 ${r.word.read.v4} và X08 ${r.word.read.x08}, v5 ${r.word.read.v5}, v6 ${r.word.read.v6}`);
}
