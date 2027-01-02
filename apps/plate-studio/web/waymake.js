// Asking for a mechanism by hand: the way of a tool as it is written and the limits that the
// mechanism has to keep. The server looks for it and says how many it tried. Where none fits, what
// stands in the way is told with its place, and nothing is made.

import { models } from './api.js';
import { h, kept, mark } from './dom.js';
import { writes } from './line.js';
import { placeName } from './modeltext.js';
import { parse, show } from './number.js';

export const TARGET = 'hsa.path-target/v1';
const UNITS = { mm: 'mm', deg: '°' };
/** Which figures of a limit are typed, where it is not one alone. */
const PARTS = { rollerRadiusMm: ['ít nhất', 'nhiều nhất'], baseRadiusMm: ['ít nhất', 'nhiều nhất'], roomMm: ['X', 'Y', 'Z'] };
const ABOUT = {
  rollerRadiusMm: 'bán kính con lăn', baseRadiusMm: 'bán kính nhỏ nhất của đường tâm con lăn', roomMm: 'hộp chứa cả cụm ở mọi góc',
};

let known = null;
/** The limits that the server knows of, asked for once. */
async function limits() {
  known ??= (await models.limits()).path.limits.synthesis.limits;
  return known;
}

/** Fields for the limits, folded away: whoever leaves them empty has the usual ones. `read()` gives
 * what was typed, or nothing where something in them is no number. */
export function bounds(changed = () => {}) {
  const why = h('p', { class: 'hint bad', role: 'alert', hidden: true });
  const list = h('div', { class: 'way-limits', oninput: () => changed() }, h('p', { class: 'mute', text: 'Đang đọc các giới hạn…' }));
  const node = h('details', { class: 'way-bounds', id: 'way-bounds' }, h('summary', { text: 'Giới hạn phải giữ (để trống thì dùng mức quen dùng)' }), list, why);
  let fields = [];
  limits().then((all) => {
    fields = Object.entries(all).map(([name, l]) => {
      const many = PARTS[name] ?? [null];
      const usual = [l.usual].flat();
      const inputs = many.map((part, k) => h('input', { type: 'text', inputmode: 'decimal', autocomplete: 'off', id: `limit-${name}${k || ''}`, 'data-limit': name, 'aria-label': `${ABOUT[name] ?? l.says}${part ? `, ${part}` : ''}`, placeholder: usual[k] === null || usual[k] === undefined ? 'tùy ý' : show(usual[k], 4) }));
      const says = ABOUT[name] ?? l.says;
      return { name, l, inputs, node: h('div', { class: 'figure-row' }, h('span', {}, `${says.charAt(0).toUpperCase()}${says.slice(1)}`, h('small', { text: kept(`${many[0] ? `${many.join(', ')}; ` : ''}${show(l.fromTo[0], 4)} tới ${show(l.fromTo[1], 4)} ${UNITS[l.unit]}`) })), h('span', { class: 'many' }, ...inputs.map((i) => h('span', { class: 'box' }, i, h('span', { class: 'unit', text: UNITS[l.unit] }))))) };
    });
    list.replaceChildren(...fields.map((f) => f.node));
  }).catch((e) => list.replaceChildren(h('p', { class: 'why', text: e.message })));
  return { node, read() {
    why.hidden = true;
    const out = {};
    for (const { name, l, inputs } of fields) {
      const typed = inputs.map((i) => i.value.trim());
      if (typed.every((t) => t === '')) continue;
      // Of a pair, one that is left empty is the usual one.
      const all = typed.map((t, k) => (t === '' && Array.isArray(l.usual) ? { ok: true, value: l.usual[k] } : parse(t)));
      const bad = all.findIndex((n) => !n.ok);
      if (bad >= 0) {
        node.open = true;
        why.hidden = false;
        why.textContent = `${inputs[bad].getAttribute('aria-label')}: ${all[bad].message}`;
        inputs[bad].focus();
        return null;
      }
      out[name] = all.length > 1 ? all.map((n) => n.value) : all[0].value;
    }
    return out;
  } };
}

/** The body that asks for a mechanism, with who gave the limits that were typed. */
export const asked = (target, within) => ({ target, limits: within, sources: Object.fromEntries(Object.keys(within).map((k) => [`limits.${k}`, { by: 'user', evidence: 'gõ trên trang Plate Studio' }])) });

/** Why there is none, with the places that are in the way. */
export function refused(e) {
  const all = (e.more?.problems ?? []).slice(0, 6);
  const search = e.more?.search;
  return h('div', { class: 'way-refused', id: 'way-refused', 'data-code': e.code },
    h('p', { class: 'hint bad' }, mark('rule'), h('span', { text: all.length ? { path_infeasible: 'Với kiểu cơ cấu ba cam này, không bộ kích thước nào giữ được các giới hạn đã nêu. Điều đó đã được chứng minh.', search_exhausted: 'Chưa tìm thấy trong số phương án được xét. Đây chưa phải là bằng chứng rằng không có.', invalid_target: 'Mục tiêu chưa đúng.', invalid_limits: 'Giới hạn chưa đúng.' }[e.code] ?? e.message : e.message })),
    all.length > 0 && h('ul', { class: 'faults' }, ...all.map((p) => h('li', { class: 'fault is-error', 'data-code': p.code }, mark('rule'), h('span', {}, p.path && h('code', { text: p.path }), ` ${p.reason} ${p.remedy ?? ''}`)))),
    search && h('p', { class: 'mute', text: `Đã xét ${search.tried} trong ${search.space} phương án.` }));
}

const HOW = { added: 'thêm tay', changed: 'sửa tay', removed: 'đã bỏ' };
/** The things themselves first, then what they are made of, then how they are joined. */
const rank = ({ path }) => (/^occurrences\.|^parts\.[^.]+$/.test(path) ? 0 : path.startsWith('parts.') ? 1 : 2);
/** What a new mechanism would take away of the model there is, each place by its name and its path,
 * and the way out: `beside(name)` makes a project of its own for it. */
export function losing(e, { model, name, beside }) {
  const { lost = [], lostInAll = lost.length, limits = [] } = e.more ?? {};
  const unit = (limit) => (limit.endsWith('Deg') ? 'deg' : 'mm');
  const own = h('input', { type: 'text', maxlength: 80, value: name.length > 66 ? 'Cơ cấu mới' : `${name}, cơ cấu mới`, id: 'make-beside-name', 'aria-label': 'Tên dự án mới' });
  const say = (v, limit) => kept(`${show(v, 4)} ${UNITS[unit(limit)]}`);
  return h('div', { class: 'way-refused', id: 'make-lost' },
    h('p', { class: 'hint caution' }, mark('caution'), h('span', { text: 'Chưa thay gì. Cơ cấu mới thay cả mô hình, và nó không có những chỗ dưới đây.' })),
    lost.length > 0 && h('table', { class: 'apart' }, h('thead', {}, h('tr', {}, ...['Chỗ sẽ mất', 'Từ đâu'].map((t) => h('th', { scope: 'col', text: t })))),
      h('tbody', {}, ...lost.toSorted((a, b) => rank(a) - rank(b)).map((l) => h('tr', { 'data-lost': l.path }, h('th', { scope: 'row' }, placeName(l.path, model), h('small', { class: 'path', text: l.path })), h('td', { text: HOW[l.change] ?? l.change }))))),
    lostInAll > lost.length && h('p', { class: 'mute', text: `Còn ${lostInAll - lost.length} chỗ nữa.` }),
    limits.length > 0 && h('ul', { class: 'faults' }, ...limits.map((l) => h('li', { 'data-limit-lost': l.limit }, `${PICKED[l.limit] ?? l.limit}: đang là ${say(l.was, l.limit)}, để trống thì thành ${say(l.now, l.limit)}. Gõ số muốn dùng vào phần giới hạn ở trên rồi tìm lại.`))),
    lost.length > 0 && h('div', {}, h('p', { text: 'Dự án này có thể để nguyên, cùng các mốc và lời duyệt của nó. Cơ cấu mới khi đó nằm trong một dự án khác, là bản nháp chưa ai duyệt, và các chỗ trên phải thêm lại nếu cần.' }),
      h('div', { class: 'row' }, h('span', { class: 'box' }, own), writes(h('button', { type: 'button', class: 'plain', id: 'make-beside', text: 'Tạo dự án mới, để nguyên dự án này', onclick: () => beside(own.value) })))));
}

const PICKED = { rollerRadiusMm: 'Bán kính con lăn', baseRadiusMm: 'Bán kính nhỏ nhất của đường tâm con lăn', camThicknessMm: 'Bề dày cam', pressureAngleDeg: 'Góc áp lực, giới hạn', curvatureMm: 'Bán kính cong lồi, giới hạn', camDiameterMm: 'Đường kính cam lớn nhất', gapMm: 'Khe giữa các chi tiết', playMm: 'Khe mỗi bên trong ổ', profileMm: 'Sai lệch của cung vẽ', roomMm: 'Hộp chứa cả cụm' };
/** What was found: how many were tried, and each size that was chosen, held to its limit. */
export function found({ search, chosen, outgrown = [] }) {
  const say = (v, unit) => (v === null || v === undefined ? 'không nêu' : kept(`${[v].flat().map((x) => show(x, 4)).join(' × ')} ${UNITS[unit] ?? ''}`.trim()));
  return h('div', { id: 'way-found', class: 'way-found' },
    h('p', { text: `Đã xét ${search.tried} phương án, ${search.fitting} phương án giữ được mọi giới hạn.` }),
    outgrown.length > 0 && h('div', { class: 'hint caution', id: 'make-outgrown' }, mark('caution'), h('div', {},
      h('span', { text: 'Cơ cấu mới vượt cơ cấu đang có ở những số dưới đây. Mô hình không lưu những giới hạn này, nên máy không biết trước đây chúng có được nêu hay không. Nếu có, gõ lại ở phần giới hạn rồi tìm lại.' }),
      h('ul', {}, ...outgrown.map((o) => h('li', { 'data-outgrown': o.limit }, `${PICKED[o.limit] ?? o.limit}: đang là ${say(o.was, 'mm')}, cơ cấu mới là ${say(o.now, 'mm')}.`))))),
    h('table', { class: 'apart' }, h('thead', {}, h('tr', {}, ...['Đã chọn', 'Giá trị', 'Giới hạn'].map((t) => h('th', { scope: 'col', text: t })))),
      h('tbody', {}, ...chosen.map((c) => h('tr', { 'data-chosen': c.id }, h('th', { scope: 'row' }, PICKED[c.id] ?? c.id, h('small', { class: 'path', text: c.why })), h('td', { text: say(c.value, c.unit) }), h('td', {}, say(c.limit, c.unit), h('small', { text: c.limitBy === 'caller' ? 'do người gọi nêu' : 'mức quen dùng' })))))));
}
