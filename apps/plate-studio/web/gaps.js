// The same digit with other gaps at its corners, side by side: how far apart the bars are at rest,
// what a turn in steps found, and whether the rooms their whole turns are held in stand apart. Each
// is a proposal the kernel examined; nothing is stored, and no gap is chosen for anybody.

import { digits } from './api.js';
import { h, kept } from './dom.js';
import { show } from './number.js';

/** The gaps held against the one that is there: one that collides, and the two round the limit. */
export const TRIED = [2, 3.5, 3.6];
const PATH = 'bar.gap';

/** What is found of the digit as it is on the page, but for its gap. */
async function examined(session, gap, signal) {
  if (gap === session.value(PATH)) return session.evaluation;
  try {
    return (await digits.propose(session.id, { version: session.version, set: { ...session.set, [PATH]: gap }, lane: `${session.lane} ${gap}` }, signal)).evaluation;
  } catch (e) {
    // The gap that is stored, while another is typed.
    if (e.code === 'noChange') return (await digits.look(session.id, { proposal: null, lane: `${session.lane} ${gap}` }, signal)).evaluation;
    throw e;
  }
}

/** The first of the least: what differs by rounding alone is the same. */
const least = (runs, of) => runs.reduce((a, b) => (of(b) < of(a) - 1e-9 ? b : a));
const mm = (v) => kept(`${show(v, 2)} mm`);

function row(gap, e, here) {
  const name = h('th', { scope: 'row' }, mm(gap), here && h('small', { text: 'đang xem' }));
  const m = e.motion;
  if (!m) return h('tr', { 'data-gap': gap }, name, h('td', { colspan: 5, text: 'chưa tạo thành khối' }));
  const rest = least(m.worst, (r) => r.restGapMm);
  const hit = m.worst.filter((r) => r.sharedMm3 > 0);
  const worst = hit.length ? least(hit, (r) => -r.sharedMm3) : least(m.worst, (r) => r.gapMm);
  const tray = least(m.tray, (r) => r.gapMm);
  const cell = (ok, text, small) => h('td', { class: ok ? 'is-ok' : 'is-bad' }, text, small && h('small', { text: small }));
  return h('tr', { 'data-gap': gap }, name,
    cell(rest.restGapMm > 0, `hở ${mm(rest.restGapMm)}`),
    cell(!hit.length && worst.gapMm > 0, hit.length ? kept(`giao ${show(worst.sharedMm3, 2)} mm³`) : `hở ${mm(worst.gapMm)}`, `${worst.a} – ${worst.b} ở ${show(worst.atDegrees, 0)}°`),
    cell(e.sweptApart, e.sweptApart ? 'tách rời' : 'chạm nhau'),
    cell(tray.gapMm > 0, `hở ${mm(tray.gapMm)}`),
    cell(e.status === 'meetsRules', e.status === 'meetsRules' ? 'đạt' : 'chưa đạt'));
}

/** Fills `host` with the comparison, one line as soon as each is known. */
export async function compared(host, session, signal) {
  const now = session.value(PATH);
  const all = [...new Set([...TRIED, now])].sort((a, b) => a - b);
  const rows = new Map(all.map((gap) => [gap, h('tr', { 'data-gap': gap }, h('th', { scope: 'row', text: mm(gap) }), h('td', { colspan: 5, class: 'mute', text: 'kernel đang dựng và lật…' }))]));
  host.replaceChildren(
    h('p', { text: 'Vẫn chữ số đang mở, chỉ thay khe ở góc. Mỗi dòng là khối kernel dựng và lật thật.' }),
    h('div', { class: 'wide-table' }, h('table', { class: 'gaps', id: 'gaps-table', 'aria-busy': 'true' },
      h('thead', {}, h('tr', {}, ...[['Khe góc'], ['Đứng yên', 'một tư thế, 0°'], ['Quét từng 5°', '37 góc mỗi lượt'], ['Bao quét', 'cả hành trình'], ['Với khung', 'quét từng 5°'], ['Ngưỡng', `từ ${mm(session.value('rules.minGap'))}`]].map(([t, small]) => h('th', { scope: 'col' }, t, small && h('small', { text: small }))))),
      h('tbody', {}, ...rows.values()))),
    h('ul', { class: 'plain-list' },
      h('li', { text: 'Đứng yên mà hở chưa nói gì về lúc lật: đó chỉ là một tư thế.' }),
      h('li', { text: 'Quét từng 5° tìm ra chỗ đụng ở các góc đã thử, chưa chứng minh các góc ở giữa.' }),
      h('li', { text: 'Bao quét là phần không gian ôm trọn cả vòng lật. Hai bao tách rời thì không góc nào chạm, với hình danh nghĩa.' })),
    h('p', { class: 'mute', id: 'gaps-word', text: 'Bảng chỉ để so. Nó không đổi dự án và không chọn khe thay ai: muốn dùng khe nào thì gõ vào ô Cách góc rồi áp dụng. Dung sai, độ rơ và cơ cấu lật chưa được tính.' }));
  await Promise.all(all.map(async (gap) => {
    let line;
    try {
      line = row(gap, await examined(session, gap, signal), gap === now);
    } catch (e) {
      if (signal.aborted) return;
      line = h('tr', { 'data-gap': gap }, h('th', { scope: 'row', text: mm(gap) }), h('td', { colspan: 5, class: 'is-bad', text: `Chưa soát được. ${e.message}` }));
    }
    rows.get(gap).replaceWith(line);
  }));
  host.querySelector('table').removeAttribute('aria-busy');
}
