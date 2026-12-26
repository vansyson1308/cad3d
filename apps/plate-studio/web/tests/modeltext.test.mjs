import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { content, deed, edited, figure, following, formula, giver, isFigure, loopsOf, ordered, placeName, places, placing, plainly, shown, uses, written } from '../modeltext.js';

const fixture = (name) => JSON.parse(readFileSync(new URL(`../../../parametric/tests/fixtures/${name}.json`, import.meta.url), 'utf8'));
const [stand, lever] = ['stand-r1', 'lever'].map(fixture);
const P = (id) => ({ param: id });

test('a formula is read as it would be written by hand', () => {
  for (const [e, text] of [
    [12.5, '12,5'],
    [{ mm: 1 }, '1 mm'],
    [{ div: [{ deg: 360 }, P('N')] }, '360° / N'],
    [{ add: [P('base'), { mm: 1 }] }, 'base + 1 mm'],
    [{ add: [P('a'), { neg: P('b') }, { mm: -2 }] }, 'a − b − 2 mm'],
    [{ sub: [P('a'), { add: [P('b'), P('c')] }] }, 'a − (b + c)'],
    [{ sub: [{ sub: [P('a'), P('b')] }, P('c')] }, 'a − b − c'],
    [{ mul: [{ add: [P('a'), P('b')] }, 2] }, '(a + b) × 2'],
    [{ mul: [P('a'), -2] }, 'a × (−2)'],
    [{ div: [P('a'), { mul: [P('b'), 2] }] }, 'a / (b × 2)'],
    [{ mul: [{ div: [P('a'), P('b')] }, P('c')] }, 'a / b × c'],
    [{ mul: [P('c'), { div: [P('a'), P('b')] }] }, 'c × (a / b)'],
    [{ neg: { add: [P('a'), P('b')] } }, '−(a + b)'],
    [{ neg: { sqrt: { sub: [P('a'), P('b')] } } }, '−√(a − b)'],
    [{ min: [P('a'), 1.5, P('b')] }, 'min(a; 1,5; b)'],
    [{ abs: [P('a')] }, '|a|'],
    [{ floor: P('a') }, 'tròn xuống(a)'],
    [{ atan2: [P('y'), P('x')] }, 'atan2(y; x)'],
  ]) {
    assert.equal(formula(e), text);
    assert.ok(isFigure(e), text);
  }
  assert.deepEqual([figure(8, 'mm'), figure(72, 'deg'), figure(5, '1'), figure({ mm: 8 }, 'mm')], ['8 mm', '72°', '5', '8 mm']);
  assert.ok(![{ a: 1 }, [1, 2], 'x', null, { mm: 1, deg: 2 }].some(isFigure));
});

test('each feature stands after those it is made of, and what is not needed comes last', () => {
  assert.deepEqual(ordered(stand.parts.bracket).map((x) => x.id), ['plate', 'bore_tool', 'bolt_tool', 'bolt_ring', 'holed']);
  assert.deepEqual(ordered(lever.parts.arm).map((x) => x.id), ['plate', 'boss', 'joined', 'eye', 'body']);
  const extra = edited(stand.parts.bracket, { 'features.a_spare': { op: 'extrude', profile: 'bore', to: 3 } });
  assert.deepEqual(ordered(extra).at(-1), { id: 'a_spare', needed: false });
  // One that is not there, or two that wait for each other, do not keep it from ending.
  const round = { body: 'a', features: { a: { op: 'union', of: ['b', 'gone'] }, b: { op: 'union', of: ['a'] } } };
  assert.deepEqual(ordered(round).map((x) => x.id), ['b', 'a']);
});

test('what a feature, a profile and a place say', () => {
  const { bracket, flange } = stand.parts;
  assert.equal(deed(bracket.features.bore_tool), 'Đùn biên dạng bore từ −1 mm tới base + 1 mm');
  assert.equal(deed(bracket.features.holed), 'Lấy plate bớt đi bore_tool, bolt_ring');
  assert.equal(deed(bracket.features.bolt_ring), 'Nhân bolt_tool thành N bản quanh trục');
  assert.equal(deed(flange.features.ring), 'Xoay biên dạng section 360° quanh trục');
  assert.deepEqual(loopsOf(bracket.profiles.bore).at(-1), ['bore', 'Tròn ØD, tâm (x; y)']);
  assert.deepEqual(loopsOf(lever.parts.arm.profiles.slot).slice(-2).map((x) => x[1]), ['Đường kín 4 đoạn, 2 cung', 'Đường kín 2 đoạn, 1 cung']);
  assert.deepEqual(placing(lever.occurrences.arm), [['Xoay', 'tilt quanh hướng (0; 0; 1) qua (0; 0; 0)'], ['Dời', '(100; 10; 3)']]);
});

test('a place is told by what it is called', () => {
  assert.equal(placeName('parameters.N.value', stand), 'Số lỗ và ống lót (N)');
  assert.equal(placeName('parameters.N.min', stand), 'Số lỗ và ống lót (N) • mức thấp nhất');
  assert.equal(placeName('parts.bracket.features.plate.to', stand), 'Giá đỡ (bracket) • feature plate • tới');
  assert.equal(placeName('occurrences.sleeve.place.0.translate.0', stand), 'sleeve • cách đặt • số 1 • dời • số 1');
  assert.equal(placeName('parts.gone', stand), 'gone');
  assert.equal(placeName('schema', stand), 'Mô hình');
  assert.equal(plainly('parameters.N.value = 7, Đổi parts.gone.features.a', stand), 'Số lỗ và ống lót (N) = 7, Đổi gone • feature a');
  assert.equal(plainly('Lưu mốc “Bảy lỗ”', stand), 'Lưu mốc “Bảy lỗ”');
});

test('whatever stands at a place is told in words', () => {
  const walk = (v) => {
    const text = content(v);
    assert.doesNotMatch(text, /undefined|NaN|\[object/);
    if (v && typeof v === 'object') Object.values(v).forEach(walk);
  };
  [stand, lever].forEach(walk);
  assert.equal(content(undefined), 'không có');
  assert.equal(content([1, P('y'), 0]), '(1; y; 0)');
});

test('an edit leaves the model it was made from alone, and is found again', () => {
  const set = { 'parameters.N.value': 7, 'parts.bracket.features.plate': { op: 'extrude', profile: 'outline', to: 9 }, 'occurrences.flange': null };
  const now = edited(stand, set);
  assert.equal(stand.parameters.N.value, 5);
  assert.deepEqual([now.parameters.N.value, 'flange' in now.occurrences], [7, false]);
  assert.deepEqual(places(stand, now).sort(), Object.keys(set).sort());
  assert.deepEqual(places(stand, stand), []);
});

test('what a parameter reaches, through others too', () => {
  const ids = following(stand, 'N');
  assert.deepEqual([...ids], ['N', 'pitch']);
  assert.deepEqual(Object.keys(stand.parts).filter((id) => uses(stand.parts[id], ids)), ['bracket', 'flange']);
  assert.deepEqual(Object.keys(stand.occurrences).filter((id) => uses(stand.occurrences[id], ids)), ['sleeve']);
});

test('where a figure comes from is told with what there is to show for it, and no more', () => {
  assert.equal(written({ how: 'direct' }), 'số khai thẳng');
  assert.equal(written({ how: 'expression', uses: ['D', 'N'] }), 'công thức, tính từ D, N');
  assert.equal(written({ how: 'expression', uses: [] }), 'công thức');
  const said = (by) => ({ by, evidence: { kind: 'told', words: 'lỗ 20 mm', version: 4, at: '2026-12-26T02:57:23Z' } });
  assert.match(shown(said('user')), /^theo lời chương trình: người dùng đưa ra “lỗ 20 mm” \(.+, phiên bản 4\)$/);
  assert.match(shown(said('agent')), /^theo lời chương trình: trợ lý AI chọn “lỗ 20 mm” \(/);
  assert.equal(shown({ by: 'user', evidence: { kind: 'page', version: 3 } }), 'người dùng gõ trên trang (phiên bản 3)');
  // Without evidence it is of nobody, whatever name stands there.
  for (const none of [undefined, {}, { by: 'unknown' }, { by: 'user' }]) assert.deepEqual([giver(none), shown(none)], Array(2).fill('chưa rõ ai đưa ra'));
});
