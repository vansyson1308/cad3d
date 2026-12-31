// The reader of the results: what it accepts, what it refuses and why, and what it can take from a log.
//   node --test tests/report.test.mjs

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { after, test } from 'node:test';

import { PINS, PLAN, expected, fromLog, fromRun, judge, kitOf, markdown } from '../report.mjs';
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
  lines.push('', 'Kết quả: /x', ...Object.keys(PLAN.v5).map((c) => `  PASS         ${c.padEnd(14)} tên: 1/1 ca bắt buộc`), 'PASS', 'dòng của việc khác');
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
  assert.equal(says(log((l) => l.toSpliced(7, 1))).status, 'OPEN');
  assert.match(says(log((l) => l.map((x, k) => (k === 7 ? x.replace('PASS   ', 'FAIL   ') : x)))).errors.join('\n'), /v5 direct K01 hỏng/);
  assert.match(says(log((l) => l.map((x) => x.replace(EXPECT.cad, '2'.repeat(40))))).errors.join('\n'), /nguồn CAD/);
  assert.match(says(log((l) => l.map((x) => x.replace(EXPECT.package, '3'.repeat(64))))).errors.join('\n'), /nhật ký không nhắc tới gói/);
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
