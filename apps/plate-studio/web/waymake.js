// Asking for a mechanism by hand: the way of a tool as it is written and the limits that the
// mechanism has to keep. The server looks for it and says how many it tried. Where none fits, what
// stands in the way is told with its place, and nothing is made.

import { models } from './api.js';
import { h, kept, mark } from './dom.js';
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
export function bounds() {
  const why = h('p', { class: 'hint bad', role: 'alert', hidden: true });
  const list = h('div', { class: 'way-limits' }, h('p', { class: 'mute', text: 'Đang đọc các giới hạn…' }));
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

const PICKED = { rollerRadiusMm: 'Bán kính con lăn', baseRadiusMm: 'Bán kính nhỏ nhất của đường tâm con lăn', camThicknessMm: 'Bề dày cam', pressureAngleDeg: 'Góc áp lực, giới hạn', curvatureMm: 'Bán kính cong lồi, giới hạn', camDiameterMm: 'Đường kính cam lớn nhất', gapMm: 'Khe giữa các chi tiết', playMm: 'Khe mỗi bên trong ổ', profileMm: 'Sai lệch của cung vẽ', roomMm: 'Hộp chứa cả cụm' };
/** What was found: how many were tried, and each size that was chosen, held to its limit. */
export function found({ search, chosen }) {
  const say = (v, unit) => (v === null || v === undefined ? 'không nêu' : kept(`${[v].flat().map((x) => show(x, 4)).join(' × ')} ${UNITS[unit] ?? ''}`.trim()));
  return h('div', { id: 'way-found', class: 'way-found' },
    h('p', { text: `Đã xét ${search.tried} phương án, ${search.fitting} phương án giữ được mọi giới hạn.` }),
    h('table', { class: 'apart' }, h('thead', {}, h('tr', {}, ...['Đã chọn', 'Giá trị', 'Giới hạn'].map((t) => h('th', { scope: 'col', text: t })))),
      h('tbody', {}, ...chosen.map((c) => h('tr', { 'data-chosen': c.id }, h('th', { scope: 'row' }, PICKED[c.id] ?? c.id, h('small', { class: 'path', text: c.why })), h('td', { text: say(c.value, c.unit) }), h('td', {}, say(c.limit, c.unit), h('small', { text: c.limitBy === 'caller' ? 'do người gọi nêu' : 'mức quen dùng' })))))));
}
