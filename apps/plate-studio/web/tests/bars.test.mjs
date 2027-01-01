import assert from 'node:assert/strict';
import test from 'node:test';
import { eased, into, letters, lit, place, pose } from '../bars.js';

/** Where a placement takes a point. */
const at = (m, [x, y, z]) => [0, 1, 2].map((i) => m[i] * x + m[4 + i] * y + m[8 + i] * z + m[12 + i]);
const near = (a, b) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) < 1e-12, `${a} is not ${b}`));

test('bit 0 is a, bit 6 is g', () => {
  assert.deepEqual([letters(1), letters(64), letters(63), letters(0)], ['a', 'g', 'abcdef', 'không thanh nào']);
  assert.ok(lit(64, 6) && !lit(63, 6));
});

test('a bar turns only where its bit changes, over to go dark and back to light up', () => {
  // From 1, bars b and c, to 7, a as well.
  assert.deepEqual(pose(6, 7, 60), [120, 0, 0, 180, 180, 180, 180]);
  assert.deepEqual(pose(7, 6, 60), [60, 0, 0, 180, 180, 180, 180]);
  assert.deepEqual(pose(127, 127, 60), Array(7).fill(0));
  // The first sample has nothing before it.
  assert.deepEqual(pose(null, 6, 60), [180, 0, 0, 180, 180, 180, 180]);
  for (const mask of [0, 6, 63, 127]) assert.deepEqual(pose(127 - mask, mask, 180), pose(null, mask, 180));
});

test('a bar is turned right-handed about its own long axis, wherever it lies', () => {
  const lies = { through: [1, 2, 3], along: 'x' };
  const stands = { through: [1, 2, 3], along: 'y' };
  for (const axis of [lies, stands]) {
    // Its middle never moves, and half way over its light side looks sideways.
    for (const d of [0, 37, 90, 180]) near(at(place(axis, d), [0, 0, 0]), [1, 2, 3]);
    near(at(place(axis, 0), [0, 0, 1]), [1, 2, 4]);
    near(at(place(axis, 180), [0, 0, 1]), [1, 2, 2]);
  }
  // About +x, z goes to -y; about +y, z goes to +x.
  near(at(place(lies, 90), [0, 0, 1]), [1, 1, 3]);
  near(at(place(stands, 90), [0, 0, 1]), [2, 2, 3]);
  // Its length runs along its axis at every angle.
  near(at(place(lies, 25), [5, 0, 0]), [6, 2, 3]);
  near(at(place(stands, 25), [5, 0, 0]), [1, 7, 3]);
  // No mirror: the three ways of a placement are right-handed.
  const [a, b, c] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].map((v) => at(place(stands, 25), v).map((w, i) => w - [1, 2, 3][i]));
  near([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], c);
});

test('a turn taken up again goes on from where it stood', () => {
  for (const x of [0, 0.1, 0.25, 0.5, 0.8, 1]) assert.ok(Math.abs(eased(into(x)) - x) < 1e-9);
});
