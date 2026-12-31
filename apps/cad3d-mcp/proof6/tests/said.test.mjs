// Which sentences are a claim that something is connected, and which are not.
//   node --test tests/said.test.mjs

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { claims } from '../said.mjs';

test('a state is a claim; a denial, a condition and a button are none', () => {
  for (const s of ['Đã nối.', 'Claude đã kết nối với Studio', 'Trợ lý đã được nối.', 'Đang kết nối với Codex', 'You are connected.', 'Claude is now connected to the app', 'Already connected']) assert.deepEqual(claims(s), [s]);
  for (const s of ['Trang này không biết ứng dụng của bạn đã nối hay chưa; câu trả lời của trợ lý mới cho biết.', 'Chỉ dùng sau khi đã nối.', 'Kết nối trợ lý', 'Cách kết nối', 'This page does not know whether your app is connected.', 'Use this only once the assistant is connected.', 'Connect an assistant']) assert.deepEqual(claims(s), []);
  assert.deepEqual(claims('Chưa nối. Đã nối với Claude! Cách gỡ'), ['Đã nối với Claude!']);
});
