// Who gave each place of a wanted way: the points may be the user's, the angles a program's, and the
// way back nobody's choice. Where only a word on the whole way is known, that is what is told.

import { h, kept, mark } from './dom.js';
import { figure, shown } from './modeltext.js';
import { CHECKS } from './way.js';
import { SORTS } from './waydraw.js';

const UNDER = 'target.';
const ORDER = ['unknown', 'user', 'agent', 'derived', 'default'];

/** Who, in as few words as a cell of a table has room for. */
function briefly({ by, evidence } = {}) {
  const kind = evidence?.kind;
  if (kind === 'page') return 'gõ trên trang';
  if (kind === 'usual') return 'mặc định';
  if (kind === 'rule' || by === 'derived') return 'suy ra';
  return { user: 'lời kể: người dùng', agent: 'trợ lý AI' }[by] ?? 'chưa rõ';
}

/** The source of every place there is a word on, by its path without `target.`. None where only the
 * whole is told of. */
export const places = (origins) => new Map(Object.entries(origins ?? {}).filter(([k]) => k.startsWith(UNDER)).map(([k, v]) => [k.slice(UNDER.length), v.source ?? { by: 'unknown' }]));

const two = (at) => kept(`(${at.slice(0, 2).map((v) => figure(v, 'mm').replace(/\s*mm$/, '')).join('; ')})`);

/** A value with who gave it under it. */
function cell(value, place, all) {
  const source = all.get(place);
  const by = source?.by ?? 'unknown';
  return h('td', {}, h('span', { 'data-value': place, text: value }), source && h('small', { class: 'by', 'data-place': place, 'data-by': by, title: shown(source) }, by === 'unknown' && mark('caution'), h('span', { text: briefly(source) })));
}

/** One sentence on who gave the way: how many of its places each did. */
export function told(origins) {
  const all = places(origins);
  const whole = origins?.target?.source;
  const say = (by, text) => h('p', { class: by === 'unknown' ? 'hint caution' : '', id: 'target-source', 'data-by': by }, by === 'unknown' && mark('caution'), h('span', { text }));
  if (!all.size) {
    if ((whole?.by ?? 'unknown') === 'unknown') return [say('unknown', 'Chưa rõ ai đưa ra đường này. Hãy tự xem bảng dưới có đúng ý không.')];
    return [say(whole.by, `Nguồn: ${shown(whole)}`),
      h('p', { class: 'hint caution', id: 'target-whole' }, mark('caution'), h('span', { text: 'Lời này nói về cả đường. Không có lời nào về từng đoạn, nên chưa rõ góc và đoạn nối nào do người dùng đưa ra.' }))];
  }
  const count = new Map(ORDER.map((by) => [by, [...all.values()].filter((s) => s.by === by).length]));
  const gone = [...all].filter(([, s]) => s.by === 'unknown').map(([k]) => k);
  const rest = `${count.get('user')} chỗ do người dùng, ${count.get('agent')} do trợ lý AI chọn, ${count.get('derived')} suy ra từ chỗ khác, ${count.get('default')} mặc định.`;
  if (!gone.length) return [say('known', `Đủ nguồn cho ${all.size} chỗ của đường: ${rest}`)];
  return [say('unknown', `Chưa rõ ai đưa ra ${gone.length} trong ${all.size} chỗ của đường, như ${gone.slice(0, 3).join(', ')}. Hãy tự xem các chỗ đó. Còn lại: ${rest}`)];
}

/** The segments with who gave each part of them, then the start, the heights and the limits. */
export function tables(target, origins) {
  const all = places(origins);
  const head = (names) => h('thead', {}, h('tr', {}, ...names.map((text) => h('th', { scope: 'col', text }))));
  const row = (place, name, value) => h('tr', { 'data-row': place }, h('th', { scope: 'row', text: name }), cell(value, place, all));
  const { start, levels, tolerance, segments } = target;
  const rest = [
    ['start.angle', 'Góc bắt đầu', figure(start.angle, 'deg')], ['start.xy', 'X; Y lúc bắt đầu', two(start.at)], ['start.z', 'Z lúc bắt đầu', figure(start.at[2], 'mm')],
    ...(levels ? [['levels.drawing', 'Mức vẽ', figure(levels.drawing, 'mm')], ['levels.clear', 'Mức an toàn khi chuyển', figure(levels.clear, 'mm')]] : []),
    ...Object.entries(tolerance ?? {}).map(([k, v]) => [`tolerance.${k}`, `Ngưỡng: ${(CHECKS[k] ?? k).toLowerCase()}`, figure(v, 'mm')]),
  ];
  return [
    h('details', { 'data-key': 'target-segments', open: segments.length <= 12 }, h('summary', { text: `${segments.length} đoạn` }),
      h('table', { class: 'apart by-place', id: 'target-table' }, head(['Đoạn', 'Loại', 'Tới góc', 'Tới X; Y', 'Tới Z']),
        h('tbody', {}, ...segments.map((g) => {
          const of = (field) => `segments.${g.id}.${field}`;
          return h('tr', { 'data-segment': g.id }, h('th', { scope: 'row', text: g.title ?? g.id }), cell(SORTS[g.kind] ?? g.kind, of('kind'), all), cell(figure(g.to, 'deg'), of('to'), all), cell(two(g.at), of('xy'), all), cell(figure(g.at[2], 'mm'), of('z'), all));
        })))),
    h('details', { 'data-key': 'target-rest' }, h('summary', { text: 'Điểm đầu, độ cao và ngưỡng' }),
      h('table', { class: 'apart by-place', id: 'target-rest' }, head(['Chỗ', 'Giá trị']), h('tbody', {}, ...rest.map((r) => row(...r))))),
    words(all),
  ];
}

/** What the programs said, each once, with the places it is about. */
function words(all) {
  const by = new Map();
  for (const [place, source] of all) if (source.evidence?.kind === 'told') by.set(shown(source), [...(by.get(shown(source)) ?? []), place]);
  if (!by.size) return null;
  return h('details', { 'data-key': 'target-words', id: 'target-words' }, h('summary', { text: `${by.size} lời khai của chương trình` }),
    h('p', { class: 'mute', text: 'Chương trình tự khai. Bàn làm việc chép lại chứ không kiểm được, và không xác nhận người dùng là ai.' }),
    h('ul', { class: 'plain-list' }, ...[...by].map(([says, of]) => h('li', {}, `${says}: `, h('span', { class: 'mute', text: of.join(', ') })))));
}

/** Who gave what of the thing `key` of the tree: one segment, or all that is no segment. */
export function of(key, id, origins) {
  const all = places(origins);
  const mine = [...all].filter(([k]) => (key === 'target' ? !k.startsWith('segments.') : k.startsWith(`segments.${id}.`)));
  if (!mine.length) return null;
  const last = (k) => (key === 'target' ? k : k.split('.').at(-1));
  return h('dl', { class: 'facts from' }, ...mine.map(([k, s]) => h('div', { 'data-place': k, 'data-by': s.by }, h('dt', { text: { kind: 'Loại', to: 'Góc', xy: 'X; Y', z: 'Z' }[last(k)] ?? k }), h('dd', { text: shown(s) }))));
}
