// The lists of cases against each other: what the runner has, what the gate asks for, and where every case
// of the versions before has gone. And what the table makes of a case that nobody has spoken of.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import * as v2 from '../../connect/cases.mjs';
import * as v3 from '../../review/cases.mjs';
import { CASES, DRAWING, NEEDS, required, table, verdict } from '../cases.mjs';

const json = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const ids = CASES.map((c) => c.id);
const profiles = json('profiles.json');
const mapping = json('mapping.json');
const twice = (l) => l.filter((x, k) => l.indexOf(x) !== k);

/** The reports of all parts in which every case is `status`, but those in `but`. */
const reports = (but = {}, status = 'PASS') => Object.fromEntries([...new Set(CASES.map((c) => c.part))].map((p) => [p, { checks: CASES.filter((c) => c.part === p && but[c.id] !== null).map((c) => {
  const s = but[c.id] ?? status;
  return { id: c.id, status: s, what: c.id, ms: 1, ...(s === 'FAIL' ? { trouble: { code: 'X', why: 'x' } } : s !== 'PASS' && { why: 'x' }) };
}) }]));

test('every code stands once, and every need has its words', () => {
  assert.deepEqual(twice([...ids, ...DRAWING]), []);
  for (const c of CASES) for (const n of c.needs) assert.ok(NEEDS[n], `${c.id}: ${n}`);
});

test('profiles.json holds the same cases, and asks of each column what its way in can have', () => {
  assert.deepEqual(Object.keys(profiles.cases), ids);
  for (const c of CASES) assert.deepEqual(profiles.cases[c.id], { part: c.part, needs: c.needs });
  assert.deepEqual(Object.keys(profiles.columns).sort(), ['antigravity', 'claude-plugin', 'codex', 'codex-plugin', 'mcpb', 'stdio']);
  for (const [host, p] of Object.entries(profiles.columns)) {
    assert.deepEqual(p.required, CASES.filter((c) => required(c, p.has)).map((c) => c.id), host);
    // What is not asked for is named with its reason, so that the two together are the whole list.
    assert.deepEqual([...p.required, ...Object.keys(p.notRequired)].sort(), [...ids].sort(), host);
    for (const why of Object.values(p.notRequired)) assert.ok(why?.length > 10);
    // The layer before the client is asked of every way in, and so are the names it shows.
    for (const id of ['A03-native', 'A03-agent', 'A04-native', 'A04-agent', 'V01', 'V02', 'V04', 'V05', 'T01', 'T02']) assert.ok(p.required.includes(id), `${host} ${id}`);
  }
  assert.deepEqual(profiles.page, DRAWING);
  assert.equal(profiles.v2.ids.length, 97);
  assert.deepEqual(profiles.v2.ids, v2.CASES.map((c) => c.id));
  assert.equal(profiles.v2.required.length, 76);
});

test('no case of version 2 or 3 is lost on the way', () => {
  const rows = mapping.v3.rows;
  assert.deepEqual(rows.map((r) => r.from), [...v3.CASES.map((c) => c.id), ...v3.DRAWING]);
  assert.deepEqual(mapping.v2.adapterCases.map((r) => r.from), v2.CASES.filter((c) => c.part === 'adapter').map((c) => c.id));
  for (const r of [...rows, ...mapping.v2.adapterCases]) {
    for (const id of r.to) assert.ok(ids.includes(id) || DRAWING.includes(id), `${r.from} leads to ${id}, which is not there`);
    assert.equal(r.how === 'kept', r.to.length === 1 && r.to[0] === r.from && !r.why, r.from);
    if (r.how !== 'kept') assert.ok(r.why.length > 20, r.from);
  }
  const met = new Set([...rows, ...mapping.v2.adapterCases].flatMap((r) => r.to));
  assert.deepEqual(ids.filter((id) => !met.has(id)), mapping.v4.added.map((a) => a.id));
});

test('the three cases of version 2 that were left over are those that pass and need not', () => {
  const how = { profile: 'package', mode: 'trial', has: ['old', 'browser'] };
  const { cases, notRun } = mapping.remaining;
  assert.deepEqual(v2.CASES.filter((c) => !v2.required(c, how)).map((c) => c.id).sort(), [...cases.map((c) => c.id), ...notRun].sort());
  assert.equal(cases.length + notRun.length + 76, 97);
});

test('a case of which nobody has spoken is not run, is told as missing, and nothing passes over it', () => {
  const { has } = profiles.columns['claude-plugin'];
  const whole = verdict(table(reports(Object.fromEntries(CASES.filter((c) => !required(c, has)).map((c) => [c.id, 'NOT_RUN']))), has));
  assert.deepEqual([whole.status, whole.unmet, whole.missing, whole.total], ['PASS', [], [], ids.length]);
  for (const c of CASES) {
    const rows = table(reports({ [c.id]: null }), has);
    const gone = rows.find((r) => r.id === c.id);
    assert.deepEqual([gone.status, gone.missing], ['NOT_RUN', true], c.id);
    const v = verdict(rows);
    assert.deepEqual([v.status, v.missing], ['PARTIAL', [c.id]], c.id);
    assert.equal(Object.values(v.counts).reduce((a, b) => a + b), v.total);
    assert.equal(verdict(table(reports({ [c.id]: 'FAIL' }), has)).status, 'FAIL', c.id);
  }
  assert.equal(verdict(table({}, has)).status, 'PARTIAL');
  assert.equal(verdict([]).status, 'PARTIAL');
});
