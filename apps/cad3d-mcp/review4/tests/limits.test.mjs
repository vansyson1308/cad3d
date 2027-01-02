// The made-up mechanism of KNOWN-LIMITS.md, as far as it can be held to without the programs: what differs
// between the variants, and that the second set of names is the first with nothing else changed.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { NAMES, VARIANTS, bottomOf, four } from '../limits/four.mjs';
import { SAID } from '../limits/limits.mjs';

const swap = (model, from, to) => {
  const words = new Map(Object.keys(from).map((k) => [from[k], to[k]]));
  const any = (v) => (typeof v === 'string' ? words.get(v) ?? v : Array.isArray(v) ? v.map(any) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [words.get(k) ?? k, any(x)])) : v);
  return any(model);
};

test('the whole one has four bodies, and leaving the pin out takes one away', () => {
  assert.deepEqual(Object.keys(VARIANTS), Object.keys(SAID));
  assert.deepEqual(Object.keys(VARIANTS).map((v) => Object.keys(four(v).occurrences).length), [4, 3, 3, 4]);
  assert.deepEqual(Object.keys(VARIANTS).map(bottomOf), [8.2, null, null, 9.2]);
});

test('leaving the pin out keeps its joint, which then stands on the disc at the same place', () => {
  const [whole, less, none] = ['full', 'pin-left-out', 'pin-and-joint-left-out'].map((v) => four(v).motion.joints);
  const n = NAMES.first;
  assert.deepEqual(Object.keys(whole), [n.bearing, n.guide, n.seat, n.drive]);
  assert.deepEqual(Object.keys(less), [n.bearing, n.guide, n.drive]);
  assert.deepEqual(Object.keys(none), [n.bearing, n.guide]);
  assert.deepEqual(less[n.drive], { ...whole[n.drive], pin: { on: n.disc, origin: [12, 0, 0] } });
});

test('the second set of names changes the names and nothing else', () => {
  assert.equal(new Set([...Object.values(NAMES.first), ...Object.values(NAMES.second)]).size, 2 * Object.keys(NAMES.first).length);
  for (const v of Object.keys(VARIANTS)) for (const feeler of [false, true]) assert.deepEqual(swap(four(v, NAMES.first, { feeler }), NAMES.first, NAMES.second), four(v, NAMES.second, { feeler }), v);
});
