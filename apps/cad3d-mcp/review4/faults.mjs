// Whether the check itself would see what it is there for. Each of these takes an answer that has just
// come through the layer and was found right, spoils one thing in it, and says by which kind of fault the
// oracle has to call it. An answer that is still found right after that means that a PASS of the oracle
// says nothing, so the column is red, whatever the layer did.
//
// Nothing here is sent anywhere, and no server is told of it: the answers are copies in memory.

import { judge } from './oracle.mjs';
import { edited, leaves, spanAt, spansOf } from './spans.mjs';

const at = (o, pointer, by) => {
  const keys = pointer.split('/').slice(1);
  const last = keys.pop();
  const g = keys.reduce((x, k) => x[k], o);
  if (by === undefined) Array.isArray(g) ? g.splice(Number(last), 1) : delete g[last];
  else g[last] = by;
};
const text = (m) => m.result.content.find((c) => c.type === 'text');
/** Puts `value` at `pointer`, in the text by its letters alone and in the fields beside it. */
const put = (pointer, value) => (m) => {
  const c = text(m);
  const s = spanAt(spansOf(c.text), pointer);
  if (!s) throw new Error(`${pointer} is not in the answer`);
  c.text = edited(c.text, [{ from: s.from, to: s.to, by: JSON.stringify(typeof value === 'function' ? value(s.value) : value) }]);
  if (m.result.structuredContent) at(m.result.structuredContent, pointer, typeof value === 'function' ? value(s.value) : value);
};
/** Takes what stands at `pointer` away, from both. */
const drop = (pointer) => (m) => {
  const c = text(m);
  const whole = JSON.parse(c.text);
  at(whole, pointer);
  c.text = JSON.stringify(whole);
  if (m.result.structuredContent) at(m.result.structuredContent, pointer);
};
/** The first figure that is written with a 0 behind the point loses it: 80.0 is 80, to a program the same. */
const lastZero = (m) => {
  const c = text(m);
  const s = [...leaves(spansOf(c.text))].find((x) => x.kind === 'number' && c.text.slice(x.from, x.to).endsWith('.0'));
  c.text = edited(c.text, [{ from: s.from, to: s.to, by: c.text.slice(s.from, s.to - 2) }]);
};
const onePixel = (m) => {
  const p = m.result.content.find((c) => c.type === 'image');
  const bytes = Buffer.from(p.data, 'base64');
  bytes[bytes.length >> 1] ^= 1;
  p.data = bytes.toString('base64');
};

/** `[what is spoiled, which answer, how, the kind of fault it has to be called]`. `raw` tells the real folder. */
export const FAULTS = [
  ['sót một đường dẫn, cả ở chữ lẫn ở trường', 'capabilities', (m, raw) => put('/workspace/folder', JSON.parse(text(raw).text).workspace.folder)(m), 'PATH_LEFT'],
  ['sót một đường dẫn chỉ ở phần chữ', 'capabilities', (m, raw) => {
    const kept = structuredClone(m.result.structuredContent);
    put('/exportsFolder', JSON.parse(text(raw).text).exportsFolder)(m);
    m.result.structuredContent = kept;
  }, 'PATH_LEFT'],
  ['nhãn sai chỗ: nơi xuất mang nhãn của ứng dụng', 'capabilities', put('/exportsFolder', '<app>'), 'WRONG_LABEL'],
  ['đổi một kích thước', 'dock', put('/draft/spec/shell/width', (v) => v + 1), 'CHANGED'],
  ['thiếu một giới hạn đã nêu', 'dock', drop('/evaluation/notChecked/0'), 'LENGTH'],
  ['thiếu hẳn trường giới hạn', 'dock', drop('/evaluation/notChecked'), 'FIELD_MISSING'],
  ['sửa trạng thái duyệt', 'plate', put('/approval/state', 'approved'), 'CHANGED'],
  ['đổi phiên bản', 'dock', put('/version', (v) => v + 1), 'CHANGED'],
  ['đổi một chữ của mã băm', 'dock', put('/contentHash', (v) => `${v.slice(0, -1)}${v.endsWith('0') ? '1' : '0'}`), 'CHANGED'],
  ['bỏ số 0 cuối', 'dock', lastZero, 'RESPELLED'],
  ['sửa một bit của ảnh', 'frame', onePixel, 'PICTURE'],
  ['che quá tay: tên người dùng đặt thành nhãn', 'dock', put('/name', '<workspace>'), 'OVER_MASKED'],
];

/** `answers` by name, each `{ tool, raw, got }`: what each fault was called, and those that were not seen. */
export function tried(answers, places) {
  const rows = [];
  for (const [what, name, spoil, code] of FAULTS) {
    const { tool, raw, got } = answers[name];
    const before = judge({ tool, raw, got, places });
    if (before.length) throw new Error(`${tool} was not right to begin with: ${before[0].code} ${before[0].at}`);
    const bad = structuredClone(got);
    spoil(bad, raw);
    const found = [...new Set(judge({ tool, raw, got: bad, places }).map((f) => f.code))].sort();
    rows.push({ what, tool, called: found, seen: found.includes(code) });
  }
  return rows;
}
