// The ten cases that others stand for now: the list is the one of version 4, each has a case that shows its
// check to see the fault, and one that is lacking leaves its row blocked.
//   node --test tests/replaced.test.mjs

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { test } from 'node:test';

import { sha256 } from '../../connect/store.mjs';
import { PLAN, REPLACED, replaced, replacedPage } from '../report.mjs';

const root = resolve(import.meta.dirname, '..', '..');
const read = (...at) => readFileSync(resolve(root, ...at), 'utf8');

test('the ten rows are those of the mapping, and stand on the contract that was read', () => {
  const kept = JSON.parse(read('review4', 'mapping.json')).v2.adapterCases;
  assert.deepEqual(REPLACED.rows.map(({ from, to }) => [from, to]), kept.map(({ from, to }) => [from, to]));
  assert.equal(sha256(read(REPLACED.contract.file)), REPLACED.contract.sha256);
  for (const id of [...REPLACED.rows.flatMap((r) => r.to), REPLACED.judge]) for (const column of REPLACED.runs) assert.ok(PLAN.v4[column].required.includes(id), `${column} does not ask for ${id}`);
});

test('every row says what may differ and names a test that sees the fault', () => {
  for (const r of REPLACED.rows) {
    assert.ok(r.allowed && r.how && r.refuses && r.negatives.length, r.from);
    for (const [file, words] of r.negatives) assert.ok(read(file).includes(words), `${r.from}: ${file} has no "${words}"`);
  }
});

test('the page for people says what the list says', () => {
  assert.equal(read('proof6', 'A01-A10.md'), replacedPage());
});

test('one that is lacking on one way in is BLOCKED, one that failed is FAIL, and no other row suffers for it', () => {
  const all = REPLACED.runs.flatMap((column) => PLAN.v4[column].required.map((id) => ({ suite: 'v4', column, id, status: 'PASS' })));
  const of = (rows, usable = true) => Object.fromEntries(replaced(rows, usable).map((r) => [r.from, r.status]));
  assert.ok(Object.values(of(all)).every((s) => s === 'PASS'));
  const without = of(all.filter((r) => !(r.column === 'mcpb' && r.id === 'A03-agent')));
  assert.deepEqual([without.A03, without.A04, without.A01], ['BLOCKED', 'PASS', 'PASS']);
  assert.equal(of(all.map((r) => (r.id === 'A10' && r.column === 'codex' ? { ...r, status: 'FAIL' } : r))).A10, 'FAIL');
  const blind = of(all.filter((r) => r.id !== 'V05'));
  assert.deepEqual([blind.A03, blind.A04, blind.A02], ['BLOCKED', 'BLOCKED', 'PASS']);
  assert.ok(Object.values(of(all, false)).every((s) => s === 'BLOCKED'));
});
