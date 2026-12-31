// What may be said of a call whose answer was lost, and what may not.
//   node --test tests/settle.test.mjs

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { IDENTIFIED, UNDETERMINED, newest, said, settle } from '../settle.mjs';

const H = 'a'.repeat(64);
const row = (project, more = {}) => ({ project, name: 'Cam', kind: 'parametric', version: 1, savedAt: '2026-01-01T00:00:00Z', ...more });
const is = { contentHash: H, version: 1, by: 'mcp:mine' };
const sent = { name: 'Cam', kind: 'parametric', client: 'mcp:mine', contentHash: H };
const old = row('a-old', { name: 'Khác' });
const of = (after, opened, more = {}) => settle({ sent, before: [old], after: [old, ...after], opened, ...more });

test('one new project, its name, its kind, its content, its client, as it was made: that one', () => {
  const r = of([row('a-1')], { 'a-1': is });
  assert.deepEqual([r.state, r.project, r.version, r.contentHash], [IDENTIFIED, 'a-1', 1, H]);
  assert.match(said(r), /a-1.*Không cần gọi lại/);
});

test('whatever else there is, nothing is said to be it, and every one that could be is named', () => {
  const cases = {
    NOTHING_NEW: of([], {}),
    NO_LIST_BEFORE: of([row('a-1')], { 'a-1': is }, { before: null }),
    SEVERAL_OF_THAT_NAME: of([row('a-1'), row('a-2')], { 'a-1': is, 'a-2': { ...is, contentHash: 'b'.repeat(64) } }),
    OTHER_CONTENT: of([row('a-1')], { 'a-1': { ...is, contentHash: 'b'.repeat(64) } }),
    CHANGED_SINCE: of([row('a-1', { version: 2 })], { 'a-1': { ...is, version: 2 } }),
    MADE_BY_ANOTHER: of([row('a-1')], { 'a-1': { ...is, by: 'mcp:other' } }),
    CONTENT_NOT_KNOWN: of([row('a-1')], {}),
  };
  for (const [why, r] of Object.entries(cases)) {
    assert.deepEqual([r.state, r.why, r.project], [UNDETERMINED, why, undefined]);
    assert.match(said(r), /^Chưa xác định/, why);
    assert.match(said(r), /Chưa gọi lại và chưa xóa gì/, why);
    for (const c of r.candidates) assert.ok(said(r).includes(c.project), why);
  }
});

test('what is not known of the call is never taken as agreeing', () => {
  for (const key of ['client', 'contentHash']) {
    const { [key]: _, ...less } = sent;
    assert.equal(settle({ sent: less, before: [], after: [row('a-1')], opened: { 'a-1': is } }).state, UNDETERMINED, key);
  }
});

test('a project of that name from before is told of, and is not the one that was made', () => {
  const r = settle({ sent, before: [row('a-0')], after: [row('a-0')], opened: { 'a-0': is } });
  assert.deepEqual([r.state, r.why, r.candidates, r.older], [UNDETERMINED, 'NOTHING_NEW', [], ['a-0']]);
  assert.match(said(r), /a-0/);
});

test('one of another kind under the same name is not a candidate, once the kind is asked for', () => {
  const after = [row('a-1'), row('d-1', { kind: 'lightdock', savedAt: '2026-01-01T00:00:01Z' })];
  const opened = { 'a-1': is, 'd-1': { ...is, contentHash: 'c'.repeat(64) } };
  assert.equal(newest('Cam', after), 'd-1');
  assert.equal(settle({ sent, before: [], after, opened }).project, 'a-1');
  assert.equal(settle({ sent: { ...sent, kind: undefined }, before: [], after, opened }).why, 'SEVERAL_OF_THAT_NAME');
});
