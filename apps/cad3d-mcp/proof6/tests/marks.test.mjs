// The table by marks: every mark by itself, the sum as a sum, and nothing told where something is missing.
//   node --test tests/marks.test.mjs

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { DELAYS } from '../../review5/cases.mjs';
import { gathered, marksOf, table } from '../marks.mjs';

const files = { 'cad3d-mcp': { sha256: 'a'.repeat(64) }, 'plate-studio': { sha256: 'b'.repeat(64) } };
/** A run in which the first `bad` marks left a draft of every call. */
const run = (bad = 0, tried = 10) => ({
  column: 'direct', times: tried, on: { platform: 'linux', arch: 'x64', os: 'Linux' }, runtime: { sha: 'c'.repeat(40), files },
  facts: { cancel: { early: { calls: tried * DELAYS.length, rows: DELAYS.map((ms, k) => ({ delay: `${ms} ms`, tried, projects: k < bad ? tried : 0, answered: 0 })) } } },
});
const told = (r) => gathered([{ folder: 'x', wrong: [], columns: [marksOf(r)] }]);

test('thirteen marks, each with its own figures, and one sum', () => {
  const m = told(run(8));
  assert.equal(m.status, 'PASS');
  const [c] = m.runs[0].columns;
  assert.deepEqual(c.rows.map((r) => `${r.drafts}/${r.tried}`), [...Array(8).fill('10/10'), ...Array(5).fill('0/10')]);
  assert.deepEqual(c.total, { tried: 130, drafts: 80, answered: 0 });
  assert.equal(table(m).split('\n').filter((l) => /^\| \d+ ms/.test(l)).length, 13);
  assert.match(table(m), /Tổng 13 mốc\*\* \| \*\*80\/130/);
});

test('a mark that is missing, twice, too seldom, strange, or a sum that is not the sum: refused', () => {
  const spoil = (change) => {
    const r = run();
    change(r.facts.cancel.early, r);
    return told(r).wrong.join('\n');
  };
  assert.match(spoil((e) => e.rows.splice(3, 1)), /10 ms: không có dòng nào/);
  assert.match(spoil((e) => e.rows.push(e.rows[0])), /0 ms: có hơn một dòng/);
  assert.match(spoil((e) => ((e.rows[5].tried = 9), (e.calls = 129))), /24 ms: 9 lần, cần ít nhất 10/);
  assert.match(spoil((e) => e.rows.push({ delay: '7 ms', tried: 10, projects: 0, answered: 0 })), /7 ms: không thuộc/);
  assert.match(spoil((e) => (e.calls = 10)), /ghi 10 lời gọi, cộng các mốc được 130/);
  assert.match(spoil((e) => (e.rows[0].projects = 11)), /11 bản nháp/);
  assert.match(spoil((e, r) => delete r.runtime.files['plate-studio']), /không có mã băm/);
  assert.match(spoil((e, r) => delete r.facts.cancel), /0 ms: không có dòng nào/);
});

test('the same programs on the same system twice are named, and never added up', () => {
  const m = gathered([{ folder: 'x', wrong: [], columns: [marksOf(run())] }, { folder: 'y', wrong: [], columns: [marksOf(run())] }]);
  assert.equal(m.repeated.length, 1);
  assert.ok(m.runs.every((r) => r.columns[0].total.tried === 130));
});
