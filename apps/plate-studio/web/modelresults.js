// What was found of a declared model, in words: whether its solids can be made and share no room,
// how they meet, what there is of each, and what one content has that another has not.

import { h, kept, mark } from './dom.js';
import { line } from './dockpanels.js';
import { called, content, placeName } from './modeltext.js';
import { amount, boxed, volume } from './modeltree.js';
import { show } from './number.js';

/** What a status is called, and what it means and does not. */
export const WORDS = {
  ready: ['Dựng được, không khối nào giao nhau', 'Chỉ là hình học danh nghĩa của một cụm tĩnh.'],
  interference: ['Có khối chiếm chỗ của nhau', 'Chỗ giao tô đỏ trên hình.'],
  failed: ['Có chi tiết không dựng được', 'Chi tiết đó không có khối nào thay thế trên hình.'],
  unmet: ['Dựng được nhưng chưa đúng yêu cầu đã khai', 'Một mục bắt buộc sai hoặc chưa chứng minh được. Xem phần Yêu cầu đã khai.'],
  invalid: ['Mô hình chưa đúng', ''],
};
export const word = (status) => WORDS[status] ?? ['Không soát được', ''];
/** The same for what was found of a content, which may have joints: of those it says what a look at
 * one place alone can say. */
export function outcome(e) {
  if (!e?.motion && !e?.problems?.some((p) => p.path.startsWith('motion'))) return word(e?.status);
  if (e.status === 'ready') return [WORDS.ready[0], 'Đó là ở vị trí đặt, trên hình học danh nghĩa. Góc khác xem ở phần Chuyển động.'];
  // Everything is made, and it is the joints, or the way of the driver, that are not as declared.
  return e.status === 'unmet' && wrong(e, 'motion')
    ? wrong(e, 'requirements')
      ? ['Cơ cấu và yêu cầu đã khai đều chưa đúng', 'Các khối dựng được. Xem phần Yêu cầu đã khai và các lỗi bên dưới.']
      : ['Cơ cấu chưa đúng như khai', 'Các khối dựng được, nhưng khớp hoặc hành trình còn lỗi.']
    : word(e.status);
}
/** Whether an error, and not only a caution, is told of one block of the model. */
const wrong = (e, block) => (e.problems ?? []).some((p) => p.severity === 'error' && p.path.startsWith(block));
/** What one status changes to, short enough for a table. */
const SHORT = { ready: 'dựng được', interference: 'có khối giao nhau', failed: 'có chi tiết hỏng', unmet: 'có chỗ chưa đạt', invalid: 'chưa đúng', built: 'dựng được' };
const short = (status) => SHORT[status] ?? 'không rõ';

const KINDS = { parameter: 'Tham số', part: 'Chi tiết', occurrence: 'Chỗ đặt', model: 'Mô hình', joint: 'Khớp', driver: 'Khớp dẫn', probe: 'Điểm theo dõi', contact: 'Vùng tiếp xúc', target: 'Đường mục tiêu', segment: 'Đoạn', motion: 'Cơ cấu', requirement: 'Yêu cầu' };
const gone = (angle) => (typeof angle === 'number' ? kept(` ở ${show(angle, 2)}°`) : '');
/** What is wrong, in a few words: the sort of thing, and which one. */
const TITLES = {
  interference: (p) => `${p.details?.a} và ${p.details?.b} chiếm chung chỗ`,
  feature_failed: () => 'Kernel không dựng được',
  feature_mismatch: () => 'Khối khác với số liệu',
  body_not_one_solid: () => 'Thân không phải một khối',
  tool_misses: () => 'Phần bớt đi không chạm khối',
  feature_unused: () => 'Không góp vào thân',
  parameter_unused: () => 'Tham số không dùng ở đâu',
  part_not_placed: () => 'Chưa đặt trong cụm',
  reference_missing: () => 'Nhắc tới thứ không có',
  reference_cycle: () => 'Phụ thuộc vòng tròn',
  out_of_range: () => 'Ngoài khoảng cho phép',
  count_not_whole: () => 'Số lượng không nguyên',
  unit_mismatch: () => 'Sai đơn vị',
  profile_open: () => 'Đường chưa khép kín',
  profile_invalid: () => 'Biên dạng không dùng được',
  copies_coincide: () => 'Các bản trùng chỗ',
  joint_unknown: () => 'Nhắc tới khớp không có',
  ground_missing: () => 'Chưa có phần đứng yên',
  driver_invalid: () => 'Khai chưa dùng được',
  part_loose: () => 'Có chi tiết không khớp nào giữ',
  loop_unsupported: () => 'Vòng kín ngoài loại giải được',
  placement_off: () => 'Vị trí đặt không khớp nhau',
  underconstrained: () => 'Còn chỗ tự do khi trục đã đứng',
  joints_contradict: () => 'Các khớp mâu thuẫn nhau',
  joint_redundant: () => 'Khớp thừa',
  no_solution: (p) => `Không với tới được${gone(p.details?.angle)}`,
  singular: (p) => `Kẹt ở chỗ rẽ đôi${gone(p.details?.angle)}`,
  travel_exceeded: () => 'Đi quá giới hạn đã khai',
  angle_out_of_range: () => 'Góc ngoài khoảng của khớp dẫn',
  path_overlap: () => 'Có khối chiếm chỗ của nhau trên hành trình',
  path_unproven: () => 'Có đoạn hành trình chưa chứng minh được',
  path_touching: () => 'Chạm nhau ngoài vùng đã khai',
  path_off_target: (p) => `Đầu công tác đi lệch mục tiêu${gone(p.details?.angle)}`,
  target_unproven: () => 'Chưa chứng minh được giữa các góc đã thử',
  target_unsupported: () => 'Chưa làm được với cơ cấu này',
  target_angles: () => 'Góc các đoạn không nối nhau',
  target_segment_wrong: () => 'Đoạn không đúng loại đã khai',
  target_open: () => 'Đường không khép lại sau một vòng',
  cam_wall_unread: () => 'Không đọc được biên dạng cam',
  cam_wall_unsupported: () => 'Biên dạng cam có loại mặt chưa giải được',
  cam_too_small: () => 'Cam quá nhỏ cho hành trình này',
  pressure_angle_exceeded: (p) => `Cam đẩy xiên quá mức${gone(p.details?.angle)}`,
  cam_undercut: () => 'Chỗ lõm của cam không vừa con lăn',
  cam_edge: () => 'Cam có cạnh nhọn chỗ con lăn đi qua',
  cam_out_of_reach: () => 'Con lăn bị cam chặn trước chỗ của nó',
  cam_roller_unfit: () => 'Con lăn không đúng bán kính đã khai',
  rest_apart: () => 'Mặt tựa không chạm nhau',
  turn_not_closed: (p) => `Hết một vòng không về chỗ cũ${gone(p.details?.angle)}`,
  hole_count_wrong: () => 'Sai số lỗ',
  hole_diameter_wrong: () => 'Sai đường kính',
  hole_misplaced: () => 'Lỗ sai chỗ',
  hole_missing: () => 'Dao cắt không để lại lỗ',
  hole_not_through: () => 'Lỗ không xuyên',
  hole_not_blind: () => 'Lỗ không còn đáy hoặc vách kín',
  hole_blocked: () => 'Có vật liệu chắn trong lỗ',
  holes_merged: () => 'Lỗ dính vào chỗ khoét khác',
  hole_breaks_edge: () => 'Lỗ cắt ra mép',
  slot_wrong: () => 'Sai rãnh',
  wall_too_thin: () => 'Thành mỏng hơn yêu cầu',
  requirement_unproven: () => 'Chưa chứng minh được',
  requirement_invalid: () => 'Khai chưa dùng được',
};
const MOVES = { joint: 'joints', probe: 'probes', contact: 'contacts' };
const asked = (model, id) => model?.requirements?.holes?.[id] ?? model?.requirements?.walls?.[id];
/** The thing a problem is about, as the tree calls it. */
export function thing(p, model) {
  const { kind, id, part } = p.object ?? {};
  if (kind === 'profile' || kind === 'feature') return `${called(model?.parts?.[part], part)}, ${kind === 'profile' ? 'biên dạng' : 'feature'} ${id}`;
  if (!kind || kind === 'model') return KINDS.model;
  if (kind === 'motion' || kind === 'driver' || kind === 'target') return KINDS[kind];
  if (kind === 'segment') return `${KINDS.segment} ${model?.target?.segments?.[id]?.id ?? Number(id) + 1} của đường mục tiêu`;
  if (kind === 'requirement') return `${KINDS[kind]} ${called(asked(model, id), id)}`;
  if (MOVES[kind]) return `${KINDS[kind]} ${called(model?.motion?.[MOVES[kind]]?.[id], id)}`;
  const group = { parameter: 'parameters', part: 'parts', occurrence: 'occurrences' }[kind];
  return `${KINDS[kind]} ${called(model?.[group]?.[id], id)}`;
}
/** A problem as the list of findings shows it. */
export function titled(p, model) {
  const says = TITLES[p.code]?.(p);
  if (p.code === 'interference') return says;
  return says ? `${thing(p, model)}: ${says.charAt(0).toLowerCase()}${says.slice(1)}` : thing(p, model);
}
/** The row of the tree a problem belongs to. */
export function rowOf(p, model) {
  const steps = p.path.split('.');
  // What is asked for has no row of its own: it is about a part.
  if (steps[0] === 'requirements') {
    const { part } = asked(model, steps[2]) ?? {};
    return part ? `parts.${part}` : null;
  }
  if (p.code === 'interference') return p.details?.a ? `placed ${p.details.a}` : null;
  if (steps[0] === 'target') return steps[1] === 'segments' && steps[2] ? steps.slice(0, 3).join('.') : 'target';
  if (steps[0] === 'motion') {
    if (Object.values(MOVES).includes(steps[1]) && steps[2]) return steps.slice(0, 3).join('.');
    // What is wrong with all of it together is told where it is driven from.
    return steps[1] === 'ground' ? 'motion.ground' : 'motion.driver';
  }
  if (!steps[1]) return null;
  return steps.slice(0, steps[0] === 'parts' && ['profiles', 'features'].includes(steps[2]) && steps[3] ? 4 : 2).join('.');
}

/** How many solids stand there, and of how many places the solid is missing. */
export function stood(e) {
  const failed = new Set(e.parts.filter((p) => p.status === 'failed').map((p) => p.id));
  const gone = e.occurrences.filter((o) => failed.has(o.part)).length;
  return gone ? `${e.occurrences.length} chỗ đặt, ${gone} chỗ chưa có khối` : `${e.occurrences.length} khối từ ${e.parts.length} chi tiết`;
}

const STATES = { met: ['ok', 'is-ok', 'đúng'], failed: ['rule', 'is-bad', 'sai'], unproven: ['caution', 'is-open', 'chưa chứng minh được'] };
const HOLES = { through_hole: 'lỗ xuyên', blind_hole: 'lỗ cụt', slot: 'rãnh' };
const mm = (v) => kept(`${show(v)} mm`);

/** One thing that is asked for, with how it stands and what was found instead. */
function demand(id, r) {
  const [shape, look, text] = STATES[r.state] ?? STATES.unproven;
  const x = r.expected ?? {};
  const wants = r.kind ? [
    `${x.count ?? ''} ${HOLES[r.kind] ?? ''}`.trim(), x.diameterMm !== undefined && kept(`Ø${show(x.diameterMm)}`), x.lengthMm !== undefined && `dài ${mm(x.lengthMm)}`,
    x.at !== undefined && 'đúng vị trí đã khai', x.edgeMm !== undefined && `cách mép và lỗ khác ít nhất ${mm(x.edgeMm)}`,
  ] : [`thành dày ít nhất ${mm(x.leastMm)}`];
  const says = wants.filter(Boolean).join(', ');
  return h('li', { class: look, 'data-asked': id, 'data-state': r.state }, mark(shape),
    h('div', {}, h('span', { text: r.title ?? id }), h('small', { text: `${r.part}: ${says}${r.required ? '' : ' (không bắt buộc)'}` }),
      r.state === 'met' ? null : h('small', { text: (r.why ?? []).join(' ') })),
    h('span', { class: 'num', text }));
}

/** What the model says its holes and walls are for, each with whether that was shown on the solid,
 * and round cuts that leave no hole of their own where nobody said what was meant. */
export function demands(e) {
  const { holes = {}, walls = {} } = e.requirements ?? {};
  const all = [...Object.entries(holes), ...Object.entries(walls)];
  const open = e.undetermined ?? [];
  if (!all.length && !open.length) return null;
  const limits = [...new Set(all.flatMap(([, r]) => r.limits ?? []))];
  return h('section', { class: 'group', id: 'demands' }, h('h3', { text: all.length ? 'Yêu cầu đã khai' : 'Chưa rõ ý định' }),
    all.length > 0 && h('ul', { class: 'span-list' }, ...all.map(([id, r]) => demand(id, r))),
    ...open.map((p) => h('p', { class: 'hint caution', 'data-code': p.code }, mark('caution'), h('span', { text: `${p.reason} Không chặn duyệt. ${p.remedy ?? ''}` }))),
    limits.length > 0 && h('details', { 'data-key': 'asked-limits' }, h('summary', { text: 'Phép kiểm này tới đâu' }), h('ul', { class: 'plain-list' }, ...limits.map((t) => h('li', { text: t })))));
}

/** How two placed parts meet. */
export function meeting(p) {
  if (p.contact === 'overlapping') return line(false, `${p.a} – ${p.b}`, 'chiếm chung chỗ', kept(`${show(p.sharedMm3, 2)} mm³`));
  if (p.contact === 'touching') return line(true, `${p.a} – ${p.b}`, '', 'chạm nhau');
  return line(true, `${p.a} – ${p.b}`, '', kept(`hở ${show(p.gapMm)} mm`));
}

/** The parts there are, how many of each, and which could not be made. */
export function bill(e) {
  const heavy = e.bom.some((b) => b.massGrams !== undefined);
  return h('div', { class: 'wide-table' }, h('table', { class: 'bill', id: 'bill' },
    h('thead', {}, h('tr', {}, ...['Mục', 'Chi tiết', 'Số', 'Thể tích mỗi cái', heavy && 'Khối lượng'].filter(Boolean).map((t, k) => h('th', { scope: 'col', class: k > 1 ? 'num' : '', text: t })))),
    h('tbody', {}, ...e.bom.map((b) => {
      const failed = e.parts.find((p) => p.id === b.part)?.status === 'failed';
      return h('tr', { 'data-part': b.part, class: failed ? 'is-failed' : '' },
        h('td', { text: String(b.item) }), h('th', { scope: 'row' }, b.title ?? b.part, b.title && b.title !== b.part && h('small', { text: b.part })), h('td', { class: 'num', text: String(b.quantity) }),
        h('td', { class: 'num', text: failed || typeof b.volumeMm3 !== 'number' ? 'chưa có khối' : volume(b.volumeMm3) }),
        heavy && h('td', { class: 'num', text: typeof b.massGrams === 'number' ? kept(`${show(b.massGrams, 2)} g`) : 'chưa khai' }));
    }))));
}

const round = (r) => kept(`${r.side === 'hole' ? 'Lỗ' : 'Trụ'} Ø${show(r.diameterMm)}`);
const at = (p) => `(${p.map((v) => show(v)).join('; ')})`;
/** How far something went. What is less than can be read is not told as nothing. */
const far = (v, unit) => kept(v < 0.001 ? `dưới 0,001${unit}` : `${show(v)}${unit}`);

/** How many holes of a part, or placed copies, that moved are told before the rest is only counted or
 * folded away. */
const MOVED = 8;

/** One placed copy that is not where it was, or was not there, or is no more. */
function movedRow(o) {
  // A copy mostly bears the name of its part.
  const part = o.partBefore ? `${o.partBefore} → ${o.part}` : o.id.split('.')[0] !== o.part && o.part;
  const name = h('th', { scope: 'row' }, o.id, part && h('small', { class: 'path', text: part }));
  const says = [o.movedMm > 0 && `dời ${far(o.movedMm, ' mm')}`, o.turnedDeg > 0 && `xoay ${far(o.turnedDeg, '°')}`, o.change === 'otherPart' && 'thành chi tiết khác'].filter(Boolean).join(', ');
  const where = (p) => (p ? at(p.origin) : 'không có');
  return h('tr', { 'data-placed': o.id, 'data-change': o.change }, name, h('td', { text: where(o.before) }),
    h('td', { class: 'changed' }, o.after ? where(o.after) : 'đã bỏ', o.change === 'added' ? h('small', { text: 'thêm' }) : says && h('small', { text: says })));
}

function placedApart(all, names) {
  if (!all?.length) return [];
  const table = (some) => h('table', { class: 'apart moved' }, h('thead', {}, h('tr', {}, ...['Chỗ đặt', ...names].map((t) => h('th', { scope: 'col', text: t })))), h('tbody', {}, ...some.map(movedRow)));
  const rest = all.slice(MOVED);
  return [h('section', { class: 'placed-apart' }, h('h4', { text: `Vị trí đặt: ${all.length} chỗ đổi (gốc theo mm)` }), table(all.slice(0, MOVED)),
    rest.length > 0 && h('details', { 'data-key': 'placed' }, h('summary', { text: `${rest.length} chỗ đặt nữa` }), table(rest)))];
}

const pair = (name, was, is) => h('tr', { 'data-change': name }, h('th', { scope: 'row', text: name }), h('td', { text: was }), h('td', { class: was === is ? '' : 'changed', text: is }));

/** The part, and below it each of its figures that is not the same any more. */
function partRows({ id, sameShape, roundsMoved = [], before: a, after: b }, title) {
  const head = h('tr', { class: 'whose', 'data-part': id }, h('th', { scope: 'rowgroup', colspan: 3 }, title ?? id, title && h('code', { text: id })));
  if (!a) return [head, pair('Chi tiết', 'không có', `thêm, ${b.quantity} khối`)];
  if (!b) return [head, pair('Chi tiết', `${a.quantity} khối`, 'đã bỏ')];
  const made = (p, say) => (p.volumeMm3 === undefined || p.volumeMm3 === null ? 'chưa có khối' : say(p));
  const rows = [
    ['Trạng thái', short(a.status), short(b.status)],
    ['Số khối', String(a.quantity), String(b.quantity)],
    ['Lỗ xuyên', made(a, (p) => String(p.throughHoles)), made(b, (p) => String(p.throughHoles))],
    ['Thể tích', made(a, (p) => volume(p.volumeMm3)), made(b, (p) => volume(p.volumeMm3))],
    ['Kích thước', made(a, (p) => boxed(p.bboxMin, p.bboxMax)), made(b, (p) => boxed(p.bboxMin, p.bboxMax))],
  ].filter(([, was, is]) => was !== is);
  // A hole that is elsewhere leaves every one of these figures as it was.
  const seen = rows.some(([name]) => name !== 'Số khối');
  return [head, ...rows.map((r) => pair(...r)), ...(sameShape === false && !seen ? [pair('Hình dạng', 'như cũ', 'đã đổi')] : []),
    ...roundsMoved.slice(0, MOVED).map((r) => pair(`${round(r)} dời ${far(r.distanceMm, ' mm')}`, `trục qua ${at(r.before)}`, `trục qua ${at(r.after)}`)),
    ...(roundsMoved.length > MOVED ? [h('tr', {}, h('th', { scope: 'row', colspan: 3, text: `và ${roundsMoved.length - MOVED} lỗ hoặc trụ nữa đã dời` }))] : [])];
}

/**
 * What is different between two contents, called `names`: the figures, the parts, the whole, and
 * under a fold every place of the model that says something else.
 */
export function differs(d, model, names, open = false) {
  if (d.same) return h('div', { class: 'differs', id: 'compared' }, h('p', { text: 'Hai bên giống hệt nhau, từng chỗ một.' }));
  const { before: a, after: b } = d;
  const size = (x) => (x.size ? kept(`${x.size.map((v) => show(v, 2)).join(' × ')} mm`) : 'chưa có khối');
  const value = (v, unit) => (v === null || v === undefined ? 'không có' : amount(v, unit));
  const whole = [
    ['Số khối trong cụm', String(a.occurrences), String(b.occurrences)],
    ['Kích thước cụm', size(a), size(b)],
    ['Trạng thái', short(a.status), short(b.status)],
  ].filter(([, was, is]) => was !== is);
  const rows = [
    ...d.values.map((v) => {
      const row = pair(called(model.parameters[v.id], v.id), value(v.before, v.unit), value(v.after, v.unit));
      row.dataset.value = v.id;
      return row;
    }),
    ...whole.map(([name, was, is]) => pair(name, was, is)),
    ...d.parts.filter((p) => !p.same || p.before?.quantity !== p.after?.quantity).flatMap((p) => partRows(p, model.parts[p.id]?.title)),
  ];
  const head = (first) => h('thead', {}, h('tr', {}, ...[first, ...names].map((t) => h('th', { scope: 'col', text: t }))));
  return h('div', { class: 'differs', id: 'compared' },
    rows.length > 0 ? h('table', { class: 'apart' }, head('Đổi gì'), h('tbody', {}, ...rows)) : h('p', { text: d.occurrences?.length ? 'Không số đo nào đổi, chỉ có chỗ đặt.' : 'Không số đo nào đổi.' }),
    ...placedApart(d.occurrences, names),
    d.changes.length > 0 && h('details', { 'data-key': 'places', open }, h('summary', { text: `${d.changesInAll} chỗ trong mô hình` }),
      h('table', { class: 'apart' }, head('Chỗ'), h('tbody', {}, ...d.changes.map((c) => h('tr', { 'data-path': c.path },
        h('th', { scope: 'row' }, placeName(c.path, model), h('small', { class: 'path', text: c.path })),
        h('td', { text: kept(content(c.before)) }), h('td', { class: 'changed', text: kept(content(c.after)) }))))),
      d.changesInAll > d.changes.length && h('p', { class: 'mute', text: `Chỉ hiện ${d.changes.length} chỗ đầu.` })));
}

/** How a content stands with a person's yes to it. */
export const APPROVAL = {
  approved: ['ok', 'Đã duyệt', 'is-ok'],
  pending: ['note', 'Chưa duyệt', 'is-open'],
  stale: ['caution', 'Cần duyệt lại', 'is-open'],
  legacy: ['caution', 'Chưa có bằng chứng duyệt', 'is-open'],
};
export const WHY = {
  never: 'Chưa ai duyệt nội dung này.',
  edited: 'Nội dung đã đổi sau lần duyệt trước.',
  movedStore: 'Dự án được chép từ thư mục dữ liệu khác, nên lần duyệt ở đó không dùng ở đây.',
  altered: 'Ghi nhận duyệt không còn nguyên vẹn, nên không dùng được.',
  sourcesChanged: 'Nguồn của số liệu hoặc giả định đã đổi sau lần duyệt trước.',
  sourcesUnseen: 'Lần duyệt trước chưa kèm nguồn số và giả định. Hãy xem lại rồi duyệt lại.',
  noEvidence: 'Mốc này đến từ tệp hay thư mục khác, chưa ai duyệt nó ở đây.',
};
/** The mark and the word for how `approval` stands. */
export function standing(approval) {
  const [shape, text, look] = APPROVAL[approval?.state] ?? APPROVAL.pending;
  return h('span', { class: `word ${look}`, 'data-approval': approval?.state ?? 'pending' }, mark(shape), text);
}
