import assert from 'node:assert/strict';
import test from 'node:test';
import { covered } from '../motionscan.js';

test('a stretch that is proved is told apart from the whole way, and from one that is not', () => {
  const none = { intervals: 0, degrees: 0 };
  assert.match(covered({ coverage: 'continuous', proved: true, unproved: none }), /cả hành trình, không chỉ/);
  assert.match(covered({ coverage: 'partial', proved: true, unproved: none }), /đoạn đã quét, chưa phải cả hành trình/);
  assert.match(covered({ coverage: 'partial', proved: false, unproved: { intervals: 2, degrees: 0.5 } }), /Còn 2 khoảng, tổng 0,5°/);
});
