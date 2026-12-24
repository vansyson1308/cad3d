import assert from 'node:assert/strict';
import test from 'node:test';
import { exact, format, parse, show, signed } from '../number.js';

const value = (t) => parse(t).value;

test('a comma and a point both mark decimals', () => {
  assert.equal(value('66,5'), 66.5);
  assert.equal(value('66.5'), 66.5);
  assert.equal(value(' 66 mm '), 66);
  assert.equal(value('Ø6,8'), 6.8);
  assert.equal(value('−3,25'), -3.25);
  assert.equal(value(',5'), 0.5);
  assert.equal(value('0,125'), 0.125);
  assert.equal(value('12,3450'), 12.345);
  assert.ok(Object.is(value('-0'), 0));
});

test('what somebody answers for is shown to its last digit', () => {
  assert.deepEqual([5.0000004, 6.4999996, 60, -0.1, 0].map(exact), ['5,0000004', '6,4999996', '60', '−0,1', '0']);
  assert.equal(show(5.0000004, 6), '5');
});

test('a text of two readings is refused with both', () => {
  for (const t of ['1.234', '1,234', '66.000', '-12,345']) {
    const r = parse(t);
    assert.equal(r.ok, false, t);
    assert.match(r.message, /hoặc/);
  }
  for (const t of ['1.234,5', '1,234.5', '1.234.567', '1 000', '1,2,3', '6..6']) {
    assert.equal(parse(t).ok, false, t);
  }
});

test('what is no number is refused', () => {
  for (const t of ['', '  ', 'abc', '1e3', '0x10', 'Infinity', 'NaN', '6 6', '--5', '5-', '9'.repeat(400)]) {
    assert.equal(parse(t).ok, false, t);
  }
});

test('what the app writes in a field it reads back to the bit', () => {
  let seed = 7;
  const next = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
  for (let i = 0; i < 20000; i += 1) {
    const places = i % 7;
    const v = Number(((next() - 0.3) * 1200).toFixed(places)) + 0;
    const t = format(v);
    assert.deepEqual(parse(t), { ok: true, value: v }, t);
  }
  assert.equal(format(12.345), '12,3450');
  assert.equal(format(0.1 + 0.2), '0,30000000000000004');
  assert.equal(format(1e-7), '0,0000001');
});

test('numbers for reading', () => {
  assert.equal(show(-20), '−20');
  assert.equal(show(52.5221, 2), '52,52');
  assert.equal(show(-0.0001, 2), '0');
  assert.equal(signed(3), '+3');
  assert.equal(signed(-3), '−3');
  assert.equal(signed(0), '0');
});
