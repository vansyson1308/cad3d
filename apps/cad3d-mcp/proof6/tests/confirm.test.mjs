// B's word on a package of Mạch Lab: given only when their log, their report and the list of the parts agree.
//   node --test tests/confirm.test.mjs

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { after, test } from 'node:test';

import { SPOILS, confirm } from '../confirm.mjs';
import { PINS, PLAN } from '../report.mjs';

const here = resolve(import.meta.dirname, '..');
const base = mkdtempSync(join(tmpdir(), 'hsa-loi-'));
after(() => rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }));
const sha = (x) => createHash('sha256').update(x).digest('hex');
const raw = readFileSync(join(here, 'verdict', 'components.json'));
const verdict = { value: JSON.parse(raw), sha256: sha(raw) };
const parts = verdict.value.components;
const EXPECT = { platform: 'linux', package: 'a1'.repeat(32), lab: 'b2'.repeat(20), cad: '434e8225242078968154bdcf076fdc466168b58c', builtBy: 'A', ranBy: 'A_CI', ci: 'https://example.invalid/1' };
const label = `0.1.0-${EXPECT.lab.slice(0, 8)}-${EXPECT.cad.slice(0, 8)}`;
const TITLE = { 'claude-plugin': 'Claude plugin', antigravity: 'Antigravity', 'codex-plugin': 'Codex, plugin', mcpb: 'MCPB, tab Chat', codex: 'Codex, STDIO', stdio: 'STDIO trực tiếp', trang: 'Trang trong trình duyệt, chương trình của gói', v2: 'Bộ kiểm v2 (97 ca), chương trình của gói' };
const all = (p) => [...p.required, ...(p.x08 ?? [])];

/** The log of a job of theirs where everything passed. `edit` changes the values, `last` the finished lines. */
function job({ edit = () => {}, last = (l) => l, eol = '\n' } = {}) {
  const table = {
    schema: 'hardware-studio.components', sources: { lab: EXPECT.lab, cad: EXPECT.cad, recipe: 'c3'.repeat(20), dirty: false }, package: { sha256: EXPECT.package },
    payload: { sums: 'd4'.repeat(32) }, extension: { sha256: parts.find((x) => x.id === 'mcpb').archiveSha256 }, plugins: Object.fromEntries(['claude', 'antigravity', 'openai'].map((k, i) => [k, { sha256: `e${i}`.repeat(32) }])), setup: null,
  };
  const rows = Object.entries(PLAN).flatMap(([suite, cols]) => Object.entries(cols).flatMap(([column, p]) => [...all(p).map((id) => ({ suite, column, id, status: 'PASS' })), ...p.optional.map((id) => ({ suite, column, id, status: 'NOT_RUN' }))]));
  const report = {
    candidate: { platform: 'linux-x64', package: EXPECT.package, lab: EXPECT.lab, cad: EXPECT.cad, signing: 'UNSIGNED', recipe: table.sources.recipe, table: null, payload: table.payload.sums, extension: table.extension.sha256, plugins: Object.fromEntries(Object.entries(table.plugins).map(([k, x]) => [k, x.sha256])), setup: null },
    reviewed: { status: 'PASS', from: verdict.sha256, sha256: parts.map((x) => x.contentSha256) }, suites: Object.fromEntries(Object.entries(PINS.runners).map(([k, p]) => [k, { runner: p.sha256, wrong: [] }])),
    own: [{ id: 'huy', status: 'PASS' }], errors: [], open: [{ id: 'chu-ky', status: 'BLOCKED' }], rows,
  };
  const spoiled = { status: 'PASS', rows: SPOILS.map((id) => ({ id, status: 'PASS' })) };
  const texts = { table: null };
  edit({ table, report, spoiled });
  texts.table = JSON.stringify(table, null, 2).split('\n').join(eol);
  report.candidate.table ??= sha(texts.table + eol);
  const lines = [...texts.table.split(eol), '==== v4', '== Bộ cài', `${label}, 3 tệp đúng SHA256SUMS; CAD ${EXPECT.cad}, Mạch Lab ${EXPECT.lab}`];
  const ran = (suite, column) => report.ran?.[`${suite} ${column}`] ?? [...all(PLAN[suite][column]).map((id) => ['PASS', id]), ...PLAN[suite][column].optional.map((id) => ['NOT_RUN', id])];
  const count = (suite, column) => ran(suite, column).filter(([s, id]) => s === 'PASS' && all(PLAN[suite][column]).includes(id)).length;
  for (const c of Object.keys(PLAN.v4)) lines.push('', c === 'trang' ? '== Trang trong trình duyệt' : c === 'v2' ? '== Bộ kiểm v2, trên cùng gói' : `== Đường (${c})`, ...ran('v4', c).map(([s, id]) => `${s.padEnd(8)} ${id.padEnd(6)} tên ca`));
  lines.push('', 'Kết quả: /x', ...Object.keys(PLAN.v4).map((c) => `  PASS               ${TITLE[c]}: ${count('v4', c)}/${count('v4', c)} ca bắt buộc`), 'PASS', '==== v5', '== Bộ cài', `${label}, 3 tệp đúng SHA256SUMS`, `đã cài; CAD ${EXPECT.cad}, profile after (runtimes.json)`);
  for (const c of Object.keys(PLAN.v5)) lines.push('', `== Đường (${c})`, ...ran('v5', c).map(([s, id]) => `${s.padEnd(8)} ${id.padEnd(6)} tên ca`));
  lines.push('', 'Kết quả: /x', ...Object.keys(PLAN.v5).map((c) => `  PASS         ${c.padEnd(14)} tên: ${count('v5', c)}/${count('v5', c)} ca bắt buộc`), 'PASS', '==== v6', `${label}, 3 tệp đúng SHA256SUMS`);
  for (const c of Object.keys(PLAN.v6)) lines.push(...ran('v6', c).map(([s, id]) => `${c.padEnd(14)} ${s.padEnd(8)} ${id.padEnd(6)} tên ca`));
  lines.push('', 'Kết quả: /x', ...Object.keys(PLAN.v6).map((c) => `  PASS      ${c.padEnd(14)} tên: ${count('v6', c)}/${count('v6', c)} ca bắt buộc`), 'PASS');
  delete report.ran;
  for (const [name, x] of [['report.json', report], ['thu-hong.json', spoiled]]) lines.push(`##[group]${name}`, ...JSON.stringify(x, null, 1).split('\n'), '', '##[endgroup]');
  return last(lines).map((l) => `2026-12-31T00:00:00.0000000Z ${l}`).join('\r\n');
}
const why = (more, expect = EXPECT) => confirm(job(more), expect, verdict).wrong.join('\n');

test('a log, a report and a list that agree are given one word, about that one package', () => {
  for (const eol of ['\n', '\r\n']) {
    const r = confirm(job({ eol }), EXPECT, verdict);
    assert.deepEqual(r.wrong, []);
    assert.deepEqual([r.word.sha256, r.word.reviewedReport, r.word.replacements, r.word.reranSameBytes], [EXPECT.package, true, true, false]);
    assert.deepEqual([r.word.read.v4, r.word.read.x08, r.word.read.v5, r.word.read.v6], ['408/408', '3/3', '168/168', '82/82']);
  }
});

test('whatever does not fit takes the word away, and is named', () => {
  assert.match(why({ edit: ({ report }) => (report.rows.find((r) => r.id === 'X10').status = 'PASS') }), /1 dòng khác nhau: v4 claude-plugin X10 \(bên A PASS, nhật ký NOT_RUN\)/);
  assert.match(why({ edit: ({ report }) => (report.ran = { 'v4 mcpb': all(PLAN.v4.mcpb).map((id) => [id === 'H01' ? 'FAIL' : 'PASS', id]) }) }), /v4 mcpb H01 hỏng/);
  assert.match(why({ edit: ({ report }) => (report.ran = { 'v4 codex-plugin': PLAN.v4['codex-plugin'].required.map((id) => ['PASS', id]) }) }), /còn 1 ca bắt buộc mở/);
  assert.match(why({ edit: ({ report }) => (report.rows.pop()) }), /1 dòng khác nhau/);
  assert.match(why({ edit: ({ report }) => (report.suites.v5.runner = '0'.repeat(64)) }), /bộ kiểm v5 có mã 0{64}/);
  assert.match(why({ edit: ({ report }) => (report.own[0].status = 'FAIL') }), /phép thử của bên A hỏng: huy/);
  assert.match(why({ edit: ({ report }) => (report.reviewed.sha256[0] = '0'.repeat(64)) }), /bốn thành phần không phải/);
  assert.match(why({ edit: ({ report }) => (report.reviewed.from = '0'.repeat(64)) }), /bên A đọc kết luận có mã 0{64}/);
  assert.match(why({ edit: ({ table }) => (table.package.sha256 = 'f'.repeat(64)) }), /bảng thành phần là của gói f{64}/);
  assert.match(why({ edit: ({ table }) => (table.sources.dirty = true) }), /cây mã không sạch/);
  assert.match(why({ edit: ({ report }) => (report.candidate.table = '9'.repeat(64)) }), /không in bảng thành phần nào có mã 9{64}/);
  assert.match(why({ edit: ({ spoiled }) => spoiled.rows.pop() }), /bằng chứng hỏng chưa bị bắt đủ: doi-byte/);
  assert.match(why({ last: (l) => l.slice(0, l.indexOf('##[group]report.json')) }), /không in report\.json/);
  assert.match(why({}, { ...EXPECT, package: 'f'.repeat(64) }), /report\.json của bên A ghi package/);
  assert.match(why({}, { ...EXPECT, platform: 'win32' }), /ghi hệ linux-x64/);
  assert.match(why({}, { ...EXPECT, builtBy: 'B' }), /chỉ xác nhận gói do bên A dựng/);
});

test('the command writes the word only when there is one, and keeps what it said of other packages', () => {
  const [log, expect, out] = ['log.txt', 'expect.json', 'loi.json'].map((f) => join(base, f));
  const run = () => spawnSync(process.execPath, [join(here, 'confirm.mjs'), '--expect', expect, '--log', log, '--out', out], { encoding: 'utf8' });
  writeFileSync(expect, JSON.stringify(EXPECT));
  writeFileSync(log, job({ edit: ({ report }) => report.rows.pop() }));
  assert.equal(run().status, 1);
  assert.equal(existsSync(out), false);
  writeFileSync(log, job());
  writeFileSync(out, JSON.stringify({ packages: [{ sha256: 'f'.repeat(64), reviewedReport: true }, { sha256: EXPECT.package, reviewedReport: false }] }));
  assert.equal(run().status, 0);
  assert.deepEqual(JSON.parse(readFileSync(out, 'utf8')).packages.map((p) => [p.sha256, p.reviewedReport]), [['f'.repeat(64), true], [EXPECT.package, true]]);
  assert.equal(spawnSync(process.execPath, [join(here, 'confirm.mjs')]).status, 2);
});
