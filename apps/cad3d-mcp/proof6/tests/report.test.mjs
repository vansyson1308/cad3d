// The reader of the results: what it accepts, what it refuses and why, and what it can take from a log.
//   node --test tests/report.test.mjs

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { after, test } from 'node:test';

import { PINS, PLAN, expected, fromLog, fromRun, judge, kitOf, markdown, runsIn } from '../report.mjs';
import { runnerOf } from '../runner.mjs';
import { EXPECT, SPOILED, good, tried } from '../samples.mjs';

const base = mkdtempSync(join(tmpdir(), 'hsa-doc-'));
after(() => rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }));
const here = resolve(import.meta.dirname, '..');

test('the lists are those of the contract: 408 in the fixed order, three X08, and each suite by itself', () => {
  assert.deepEqual(Object.entries(PLAN.v4).map(([c, p]) => [c, p.required.length]), [['claude-plugin', 63], ['antigravity', 61], ['codex-plugin', 62], ['mcpb', 50], ['codex', 46], ['stdio', 46], ['trang', 4], ['v2', 76]]);
  assert.deepEqual(Object.entries(PLAN.v4).filter(([, p]) => p.x08?.length).map(([c]) => c), ['claude-plugin', 'antigravity', 'codex-plugin']);
  const of = (s) => Object.values(PLAN[s]).reduce((n, p) => n + p.required.length, 0);
  assert.deepEqual([of('v4'), of('v5'), of('v6')], [408, 168, 82]);
  assert.equal(PINS.runners.v6.sha256, runnerOf(here), 'pins.json is not of the files that lie here');
});

test('the good sample is accepted, and each spoiled one refused for its own reason', () => {
  for (const x of tried(good(), EXPECT, null)) assert.ok(x.ok, `${x.id}: ${x.why}`);
});

test('the samples as files, read by the command that lies beside them, end with the code that it says', () => {
  const out = join(base, 'mau');
  assert.equal(spawnSync(process.execPath, [join(here, 'samples.mjs'), '--out', out]).status, 0);
  const lines = readFileSync(join(out, 'README.md'), 'utf8').split('\n').filter((l) => l.startsWith('| `'));
  assert.equal(lines.length, SPOILED.length + 1);
  for (const l of lines) {
    const [, id, , code, command] = l.split('|').map((x) => x.trim());
    const args = command.replaceAll('`', '').replaceAll('MAU', out).split(' ').slice(1);
    const r = spawnSync(process.execPath, args, { cwd: here, encoding: 'utf8' });
    assert.equal(r.status, Number(code), `${id}: ${r.stdout.split('\n').slice(-3)}${r.stderr}`);
  }
});

/** What the runner of version 5 prints, with the time before each line as a job of the CI has it. */
const log = (change = (l) => l) => {
  const lines = [`mẫu-linux-x64.zip ${EXPECT.package}`, '== Bộ cài', 'mẫu, 3 tệp đúng SHA256SUMS', '', `đã cài; CAD ${EXPECT.cad}, profile after (runtimes.json)`];
  for (const [c, p] of Object.entries(PLAN.v5)) lines.push('', `== Đường (${c})`, ...p.required.map((id) => `PASS     ${id.padEnd(6)} tên ca`), ...p.optional.map((id) => `NOT_RUN  ${id.padEnd(6)} tên ca: cần thứ khác`));
  lines.push('', 'Kết quả: /x', ...Object.keys(PLAN.v5).map((c) => `  PASS         ${c.padEnd(14)} tên: ${PLAN.v5[c].required.length}/${PLAN.v5[c].required.length} ca bắt buộc`), 'PASS', 'dòng của việc khác');
  return change(lines).map((l) => `2026-12-31T00:00:00.0000000Z ${l}`).join('\r\n');
};
const only5 = { ...EXPECT, suites: ['v5'] };
const says = (text) => judge(fromLog(text), only5);

test('a log gives every case by its id, and never more than that it was read', () => {
  const r = says(log());
  assert.equal(r.status, 'PASS', r.errors.join('\n'));
  assert.equal(r.totals.v5.required.PASS, 168);
  assert.deepEqual([r.levels.B_REVIEWED_REPORT.status, r.levels.B_PROBE_ON_A_CI.status, r.levels.B_RERAN_SAME_BYTES.status], ['PASS', 'PASS', 'NOT_RUN']);
  assert.match(says(log((l) => l.slice(0, -4))).errors.join('\n'), /đứt trước dòng kết thúc/);
  assert.match(says(log((l) => l.toSpliced(7, 0, l[7]))).errors.join('\n'), /có hai lần/);
  // A case that is nowhere is open, once the end of the run does not claim it either.
  assert.equal(says(log((l) => l.toSpliced(7, 1).map((x) => x.replace('direct         tên: 14/14', 'direct         tên: 13/14')))).status, 'OPEN');
  assert.match(says(log((l) => l.map((x, k) => (k === 7 ? x.replace('PASS   ', 'FAIL   ') : x)))).errors.join('\n'), /v5 direct K01 hỏng/);
  assert.match(says(log((l) => l.map((x) => x.replace(EXPECT.cad, '2'.repeat(40))))).errors.join('\n'), /nguồn CAD/);
  assert.match(says(log((l) => l.map((x) => x.replace(EXPECT.package, '3'.repeat(64))))).errors.join('\n'), /nhật ký không nhắc tới gói/);
});

/** What the runner of version 6 prints: no heading, each line with its column, two columns by turns. */
const log6 = (change = (l) => l) => {
  const lines = [`mẫu-linux-x64.zip ${EXPECT.package}`, `0.1.0-${EXPECT.lab.slice(0, 8)}-${EXPECT.cad.slice(0, 8)}, 3 tệp đúng SHA256SUMS`];
  for (const [c, p] of Object.entries(PLAN.v6)) lines.push(...p.required.map((id) => `${c.padEnd(14)} PASS     ${id.padEnd(6)} tên ca`), ...p.optional.map((id) => `${c.padEnd(14)} NOT_RUN  ${id.padEnd(6)} tên ca: cần thứ khác`));
  lines.push('', 'Kết quả: /x', ...Object.entries(PLAN.v6).map(([c, p]) => `  PASS      ${c.padEnd(14)} tên: ${p.required.length}/${p.required.length} ca bắt buộc`), 'PASS');
  return change(lines).map((l) => `2026-12-31T00:00:00.0000000Z ${l}`).join('\r\n');
};

test('a log of version 6 is read too, alone and after version 5, and held to its own end', () => {
  const six = (text) => judge(fromLog(text), { ...EXPECT, suites: ['v6'] });
  const r = six(log6());
  assert.equal(r.status, 'PASS', r.errors.join('\n'));
  assert.equal(r.totals.v6.required.PASS, 82);
  const both = judge(fromLog(`${log()}\r\n${log6()}`), { ...EXPECT, suites: ['v5', 'v6'] });
  assert.equal(both.status, 'PASS', both.errors.join('\n'));
  assert.deepEqual([both.totals.v5.required.PASS, both.totals.v6.required.PASS], [168, 82]);
  assert.match(six(log6((l) => l.slice(0, -1))).errors.join('\n'), /đứt trước dòng kết thúc/);
  assert.match(six(log6((l) => l.map((x) => x.replace(EXPECT.lab.slice(0, 8), '33333333')))).errors.join('\n'), /bản 0\.1\.0-33333333/);
  assert.match(six(log6((l) => l.map((x) => x.replace(EXPECT.package, '3'.repeat(64))))).errors.join('\n'), /nhật ký không nhắc tới gói/);
  // Version 5 broken off before version 6 began: neither run lends the other its lines or its end.
  assert.match(judge(fromLog(`${log((l) => l.slice(0, -11))}\r\n${log6()}`), { ...EXPECT, suites: ['v5', 'v6'] }).errors.join('\n'), /v5: nhật ký đứt/);
});

test('the end of a run and its lines have to say the same', () => {
  const lost = (l) => l.toSpliced(l.findIndex((x) => / PASS {5}L03/.test(x)), 1);
  assert.match(judge(fromLog(log6(lost)), { ...EXPECT, suites: ['v6'] }).errors.join('\n'), /dòng tổng kết ghi \d+ ca đạt, đếm được \d+/);
  assert.match(judge(fromLog(log6((l) => l.filter((x) => !/^ {2}PASS +mcpb/.test(x)))), { ...EXPECT, suites: ['v6'] }).errors.join('\n'), /mcpb: không có dòng tổng kết/);
});

test('a run that calls itself failed is no evidence, though all its lines are green', () => {
  const last = (word) => (l) => l.map((x, k) => (/^ {2}PASS /.test(x) ? x.replace('PASS', word) : x === 'PASS' && k > 9 ? word : x));
  for (const word of ['FAIL', 'KNOWN_FAULT']) {
    const said = says(log(last(word))).errors.join('\n');
    assert.match(said, new RegExp(`lượt chạy tự kết luận ${word}`));
    assert.match(said, new RegExp(`direct: tự kết luận ${word}`));
  }
  // The word alone, and the word of one way in alone.
  assert.match(says(log((l) => l.map((x) => (x === 'PASS' ? 'FAIL' : x)))).errors.join('\n'), /lượt chạy tự kết luận FAIL/);
  assert.match(says(log((l) => l.map((x) => (/^ {2}PASS +mcpb/.test(x) ? x.replace('PASS', 'FAIL') : x)))).errors.join('\n'), /mcpb: tự kết luận FAIL/);
  assert.match(says(log((l) => l.map((x) => (x === 'PASS' ? 'PARTIAL' : x)))).errors.join('\n'), /tự kết luận PARTIAL, mà mọi ca bắt buộc đều ghi đạt/);
  // Open where something is open is what it should say.
  const open = says(log((l) => l.map((x, k) => (k === 7 ? x.replace('PASS   ', 'NOT_RUN') : x === 'PASS' ? 'PARTIAL' : x.replace(/^ {2}PASS( +direct .*)14\/14/, '  NOT_RUN$113/14')))));
  assert.deepEqual([open.status, open.errors], ['OPEN', []]);
});

test('a log is of the system that it was written on, and names its package outside the runs', () => {
  const windows = log((l) => l.map((x) => x.replace('Kết quả: /x', 'Kết quả: D:\\a\\_temp\\kq\\v5')));
  assert.match(says(windows).errors.join('\n'), /nhật ký của Windows, cần linux/);
  assert.match(judge(fromLog(log()), { ...only5, platform: 'win32' }).errors.join('\n'), /một hệ không phải Windows, cần win32/);
  assert.equal(judge(fromLog(windows), { ...only5, platform: 'win32' }).status, 'PASS');
  const named = (line, at = 0) => says(log((l) => { const x = l.toSpliced(0, 1); x.splice(at, 0, line); return x; })).errors.join('\n');
  assert.equal(named(`ZIP ${EXPECT.package}, 3 tệp`), '');
  const other = '9'.repeat(64);
  for (const line of [`gói khác: mong ${EXPECT.package}, có ${other}`, `##[error]cần ${EXPECT.package}`, `FAIL cần ${EXPECT.package}`]) assert.match(named(line), /nhật ký không nhắc tới gói/, line);
  assert.match(named(`mong ${EXPECT.package}`, 8), /nhật ký không nhắc tới gói/, 'inside a run');
});

test('a run that died before its summary is found among the others, not passed over', () => {
  const root = join(base, 'chet');
  for (const f of ['v5/direct', 'v5-lai/direct', 'v6', 'anh', 'khac/direct']) mkdirSync(join(root, f), { recursive: true });
  writeFileSync(join(root, 'v5', 'summary.json'), '{}');
  assert.deepEqual(runsIn(root).map((f) => f.slice(root.length + 1)), ['khac', 'v5', 'v5-lai', 'v6']);
  assert.deepEqual(runsIn(join(root, 'v5-lai')), [join(root, 'v5-lai')], 'named by itself');
  assert.match(fromRun(join(root, 'v5-lai')).wrong.join('\n'), /summary\.json: không có tệp/);
});

test('the level of the evidence is not raised by who has built and run it', () => {
  const at = (more) => judge(fromLog(log()), { ...only5, ...more }).levels;
  assert.equal(at({ builtBy: 'B', ranBy: 'B_CI' }).B_REVIEWED_REPORT.status, 'NOT_RUN');
  assert.match(at({ builtBy: 'B', ranBy: 'B_CI' }).B_RERAN_SAME_BYTES.why, /SOURCE_PINNED/);
  assert.equal(at({ ranBy: 'B_LOCAL' }).B_RERAN_SAME_BYTES.status, 'NOT_RUN', 'a log does not say which bytes ran');
  assert.deepEqual(expected({ ...EXPECT, package: 'x', ranBy: 'me' }), ['package', 'ranBy']);
  assert.match(markdown(judge(fromLog(log()), only5)), /\| Nối thẳng cad3d-mcp \| \*\*PASS\*\* \|/);
});

test('the digest of the kit is found where the name of the account has hidden its key, and nowhere else', () => {
  const [pin, other] = [PINS.runners.v5.sha256, '0'.repeat(64)];
  assert.equal(kitOf({ runner: pin }), pin);
  assert.equal(kitOf({ '<người dùng>': pin }), pin);
  assert.equal(kitOf({ runner: other, '<người dùng>': pin }), other, 'what is said openly goes first');
  for (const s of [{}, { '<máy>': pin }, { kit: pin }, { '<người dùng>': 'x' }]) assert.equal(kitOf(s), null);
});

test('of version 6 the kit of the commit before is taken as well, since no case has changed; no other is', () => {
  const { sha256, also } = PINS.runners.v6;
  assert.deepEqual(also.map((x) => x.commit), ['c7ca61effade59cb96941616792a227fe9e5a97d']);
  const root = join(base, 'bo-truoc');
  for (const [name, v] of Object.entries(good()).filter(([n]) => n.startsWith('v6/'))) {
    mkdirSync(dirname(join(root, name)), { recursive: true });
    writeFileSync(join(root, name), JSON.stringify(v));
  }
  const by = (runner) => judge([{ ...fromRun(join(root, 'v6')), runner }], { ...EXPECT, suites: ['v6'] });
  for (const kit of [sha256, also[0].sha256]) assert.deepEqual(by(kit).errors, []);
  for (const kit of [PINS.runners.v5.sha256, null]) assert.match(by(kit).errors.join('\n'), /bộ kiểm có mã .*, đã ghim/);
});
