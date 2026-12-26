// A declared model in words: its figures as they are read, what a feature is made of, and in which
// order things build on each other. Nothing here is worked out that the kernel should say.

import { day } from './dom.js';
import { exact } from './number.js';

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const several = (v) => (Array.isArray(v) ? v : [v]);
const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);

// Figures. Within an expression each piece knows how tightly it holds together, so that brackets
// stand only where they are needed.

const [SUM, PRODUCT, SIGN, WHOLE] = [1, 2, 3, 4];
const held = (x, least) => (x.tight < least ? `(${x.text})` : x.text);
const CALLS = { sin: 'sin', cos: 'cos', tan: 'tan', atan2: 'atan2', min: 'min', max: 'max', floor: 'tròn xuống', ceil: 'tròn lên', round: 'làm tròn' };

function piece(e) {
  if (typeof e === 'number') return { text: exact(e), tight: e < 0 ? SIGN : WHOLE };
  const [[name, of]] = Object.entries(e);
  if (name === 'param') return { text: of, tight: WHOLE };
  if (name === 'mm') return { text: `${exact(of)} mm`, tight: of < 0 ? SIGN : WHOLE };
  if (name === 'deg') return { text: `${exact(of)}°`, tight: of < 0 ? SIGN : WHOLE };
  const all = several(of).map(piece);
  if (name === 'add') {
    // What is added with a minus is taken away.
    const text = all.slice(1).reduce((t, x) => (x.text.startsWith('−') && x.tight > PRODUCT ? `${t} − ${x.text.slice(1)}` : `${t} + ${x.text}`), all[0].text);
    return { text, tight: SUM };
  }
  if (name === 'sub') return { text: `${all[0].text} − ${held(all[1], PRODUCT)}`, tight: SUM };
  if (name === 'mul') return { text: all.map((x, k) => held(x, k ? WHOLE : PRODUCT)).join(' × '), tight: PRODUCT };
  if (name === 'div') return { text: `${held(all[0], PRODUCT)} / ${held(all[1], WHOLE)}`, tight: PRODUCT };
  if (name === 'neg') return { text: `−${held(all[0], WHOLE)}`, tight: SIGN };
  if (name === 'abs') return { text: `|${all[0].text}|`, tight: WHOLE };
  if (name === 'sqrt') return { text: `√(${all[0].text})`, tight: WHOLE };
  return { text: `${CALLS[name] ?? name}(${all.map((x) => x.text).join('; ')})`, tight: WHOLE };
}

const LITERALS = ['mm', 'deg', 'param', 'add', 'sub', 'mul', 'div', 'neg', 'abs', 'sqrt', ...Object.keys(CALLS)];
/** Whether `v` is one figure, however long the tree it is written as. */
export const isFigure = (v) => typeof v === 'number' || (isObject(v) && Object.keys(v).length === 1 && LITERALS.includes(Object.keys(v)[0]));

/** A figure as it is read: `360° / N`. */
export const formula = (e) => piece(e).text;

const SYMBOLS = { mm: ' mm', deg: '°', 1: '' };
/** `v` with its unit, `mm`, `deg` or `1` as the server names them. */
export const measured = (v, unit) => `${v}${SYMBOLS[unit] ?? ''}`;
/** A figure that has the unit of its place where it is a plain number. */
export const figure = (e, unit) => (typeof e === 'number' ? measured(exact(e), unit) : formula(e));
/** A point or a direction. */
export const point = (p) => `(${p.map(formula).join('; ')})`;

// Where a figure comes from, as the server tells it: how it is written, and who gave it.

/** How a value is written. */
export const written = ({ how, uses: from = [] }) => (how === 'direct' ? 'số khai thẳng' : from.length ? `công thức, tính từ ${from.join(', ')}` : 'công thức');

/** What a place is called there where it stands by itself: a parameter by its id, a place of the
 * target without the word they all begin with. */
export const placed = (path) => path.replace(/^(parameters|target)\./, '');

/** Who gave a value, in a few words. What a program said is told as said by it, and no more. */
export function giver({ by, evidence, from = [] } = {}) {
  const kind = evidence?.kind;
  if (kind === 'page') return 'người dùng gõ trên trang';
  if (kind === 'usual') return 'mặc định, không ai chọn';
  if (kind === 'rule') return `suy ra theo luật của đường, từ ${from.map(placed).join(', ')}`;
  if (kind === 'told') return `theo lời chương trình: ${{ user: 'người dùng đưa ra', agent: 'trợ lý AI chọn', derived: `suy ra từ ${from.map(placed).join(', ')}` }[by] ?? by}`;
  return 'chưa rõ ai đưa ra';
}

/** The same with what there is to show for it. */
export function shown(source) {
  const { evidence: e } = source ?? {};
  if (!e?.version) return giver(source);
  const when = `${e.at ? `${day(e.at)}, ` : ''}phiên bản ${e.version}`;
  return `${giver(source)}${e.kind === 'told' ? ` “${e.words}”` : ''} (${when})`;
}

// Features.

/** The features `f` is made of. */
export const needs = (f) => ({ cut: () => [f.from, ...f.tools], union: () => f.of, circular_pattern: () => [f.of] })[f.op]?.() ?? [];

/** The features of `part`, each after those it is made of; last those its body does not need. */
export function ordered(part) {
  const out = [];
  const seen = new Set();
  const visit = (id) => {
    if (seen.has(id) || !part.features[id]) return;
    seen.add(id);
    needs(part.features[id]).forEach(visit);
    out.push(id);
  };
  visit(part.body);
  const needed = out.length;
  Object.keys(part.features).sort().forEach(visit);
  return out.map((id, k) => ({ id, needed: k < needed }));
}

const ORIGIN = [0, 0, 0];
const UP = [0, 0, 1];

/** What a feature does, in one line. */
export function deed(f) {
  return {
    extrude: () => `Đùn biên dạng ${f.profile} từ ${figure(f.from ?? 0, 'mm')} tới ${figure(f.to, 'mm')}`,
    revolve: () => `Xoay biên dạng ${f.profile} ${figure(f.angle ?? 360, 'deg')} quanh trục`,
    cut: () => `Lấy ${f.from} bớt đi ${f.tools.join(', ')}`,
    union: () => `Gộp ${f.of.join(', ')}`,
    circular_pattern: () => `Nhân ${f.of} thành ${formula(f.count)} bản quanh trục`,
  }[f.op]?.() ?? f.op;
}

const turned = (t) => [
  ['Số bản', formula(t.count)],
  ['Bước góc', figure(t.step, 'deg')],
  ['Góc đầu', figure(t.start ?? 0, 'deg')],
  ['Trục qua', point(t.axis.origin ?? ORIGIN)],
  ['Hướng trục', point(t.axis.direction ?? UP)],
  ...(t.skip?.length ? [['Bỏ bản số', t.skip.join(', ')]] : []),
];

/** The figures of a feature, each with its name. */
export const sizesOf = (f) => ({
  extrude: () => [['Từ', figure(f.from ?? 0, 'mm')], ['Tới', figure(f.to, 'mm')]],
  revolve: () => [['Góc', figure(f.angle ?? 360, 'deg')], ['Trục qua', point(f.axis.origin ?? [0, 0])], ['Hướng trục', point(f.axis.direction)]],
  circular_pattern: () => turned(f),
})[f.op]?.() ?? [];

function outline(l) {
  if (l.circle) return `Tròn Ø${figure(l.circle.diameter, 'mm')}, tâm ${point(l.circle.center ?? [0, 0])}`;
  if (l.polygon) return `Đa giác ${l.polygon.length} đỉnh`;
  const arcs = l.path.segments.filter((x) => x.arc).length;
  return `Đường kín ${l.path.segments.length} đoạn${arcs ? `, ${arcs} cung` : ''}`;
}

/** The plane of a profile and its loops, each with its name. */
export const loopsOf = (p) => [
  ['Gốc mặt phẳng', point(p.plane?.origin ?? ORIGIN)],
  ['Pháp tuyến', point(p.plane?.normal ?? UP)],
  ['Hướng x', point(p.plane?.x ?? [1, 0, 0])],
  ...Object.entries(p.loops).map(([id, l]) => [id, outline(l)]),
];

/** The steps that put a part in its place, first to last. */
export const placing = (o) => [
  ...(o.place ?? []).map((m) => (m.translate ? ['Dời', point(m.translate)] : ['Xoay', `${figure(m.rotate.angle, 'deg')} quanh hướng ${point(m.rotate.axis)} qua ${point(m.rotate.through ?? ORIGIN)}`])),
  ...(o.pattern ? turned(o.pattern) : []),
];

// Places, and what stands there.

const FIELDS = { value: '', title: 'tên', kind: 'loại', min: 'mức thấp nhất', max: 'mức cao nhất', density: 'khối lượng riêng', body: 'thân', profiles: 'biên dạng', features: 'feature', plane: 'mặt phẳng', loops: 'vòng', from: 'từ', to: 'tới', count: 'số bản', step: 'bước góc', start: 'góc đầu', skip: 'bản bỏ qua', speed: 'tốc độ', ground: 'phần đứng yên', type: 'loại', base: 'phần gốc', moving: 'phần động', pin: 'chốt', slot: 'rãnh', on: 'chi tiết', x: 'hướng x', point: 'điểm', in: 'hệ trục', between: 'hai chi tiết', region: 'vùng', radius: 'bán kính', depth: 'độ sâu soát', angle: 'góc', axis: 'trục', place: 'cách đặt', pattern: 'nhân bản', tools: 'phần bớt đi', of: 'từ', profile: 'biên dạng', diameter: 'đường kính', center: 'tâm', part: 'chi tiết', translate: 'dời', rotate: 'xoay', origin: 'gốc', direction: 'hướng', feature: 'feature', required: 'bắt buộc', at: 'vị trí', edge: 'khoảng cách mép', least: 'bề dày ít nhất', through: 'cửa đi qua', tolerance: 'sai lệch cho phép', length: 'chiều dài', cam: 'cam', roller: 'con lăn', maxPressureAngle: 'góc áp lực lớn nhất', kept: 'cách giữ tiếp xúc', endless: 'quay không giới hạn', frame: 'hệ trục cố định', tool: 'đầu công tác', law: 'luật nội suy', levels: 'mức cao', clear: 'mức nhấc cao', drawing: 'mức vẽ', segments: 'đoạn', xyMax: 'lệch XY lớn nhất', xyRms: 'lệch XY trung bình bình phương', zMax: 'lệch Z lớn nhất', zDrawing: 'lệch mức vẽ', xyLifting: 'lệch XY khi nhấc hạ', closing: 'độ hở khi khép vòng' };
/** What `id` is called: its title with the id beside it, or the id alone. */
export const called = (thing, id) => (thing?.title ? `${thing.title} (${id})` : id);

/** What the kinds of joints and of what stands beside them are called. */
export const JOINTS = { revolute: 'khớp quay', prismatic: 'khớp trượt', pin_in_slot: 'chốt trong rãnh', cam_roller: 'cam đẩy con lăn', point_on_plane: 'điểm tựa trên mặt phẳng', fixed: 'gắn cứng' };
const MOVES = { joints: 'Khớp', probes: 'Điểm theo dõi', contacts: 'Vùng tiếp xúc' };
/** The two sides of a joint by their names, the one its angle or travel is counted on first. */
const SIDES = { pin_in_slot: ['slot', 'pin'], cam_roller: ['cam', 'roller'], point_on_plane: ['plane', 'point'] };
export const sidesOf = (j) => (SIDES[j.type] ?? ['base', 'moving']).map((name) => [name, j[name]]);

/** Where in `model` the place `path` is, as a person would say it. */
export function placeName(path, model) {
  const [group, id, ...rest] = path.split('.');
  const words = (steps) => steps.map((s) => FIELDS[s] ?? (/^\d+$/.test(s) ? `số ${Number(s) + 1}` : s)).filter(Boolean);
  if (!id) return { parameters: 'Tham số', parts: 'Chi tiết', occurrences: 'Chỗ đặt', motion: 'Khớp', requirements: 'Yêu cầu', target: 'Đường mục tiêu' }[group] ?? 'Mô hình';
  if (group === 'motion') {
    if (!MOVES[id]) return [id === 'driver' ? 'Khớp dẫn' : `Chuyển động: ${words([id]).join(' ')}`, ...words(rest)].join(' • ');
    const [one, ...more] = rest;
    return one ? [`${MOVES[id]} ${called(model?.motion?.[id]?.[one], one)}`, ...words(more)].join(' • ') : MOVES[id];
  }
  if (group === 'target') {
    if (id !== 'segments' || !rest.length) return ['Đường mục tiêu', ...words([id, ...rest])].join(' • ');
    const s = model?.target?.segments?.[rest[0]];
    return [`Đường mục tiêu: đoạn ${s?.id ?? Number(rest[0]) + 1}`, ...words(rest.slice(1))].join(' • ');
  }
  if (group === 'requirements') {
    const [one, ...more] = rest;
    return [one ? `Yêu cầu ${called(model?.requirements?.[id]?.[one], one)}` : 'Yêu cầu', ...words(more)].join(' • ');
  }
  const thing = model?.[group]?.[id];
  if (group === 'parts' && ['profiles', 'features'].includes(rest[0]) && rest[1]) {
    return [called(thing, id), `${FIELDS[rest[0]]} ${rest[1]}`, ...words(rest.slice(2))].join(' • ');
  }
  return [called(thing, id), ...words(rest)].join(' • ');
}

/** `text` with each place of `model` that it names by its path called as the tree calls it. */
export const plainly = (text, model) => text.replace(/\b(?:parameters|parts|occurrences|motion|requirements|target)(?:\.[\w-]+)+/g, (path) => placeName(path, model));

/** What stands at a place, short enough for a table. */
export function content(v) {
  if (v === undefined || v === null) return 'không có';
  if (isFigure(v)) return formula(v);
  if (typeof v !== 'object') return String(v);
  if (Array.isArray(v)) return v.length <= 3 && v.every(isFigure) ? point(v) : v.every((x) => typeof x !== 'object') ? v.join(', ') : `danh sách ${v.length} mục`;
  if (v.op) return deed(v);
  if (v.loops) return Object.values(v.loops).map(outline).join('; ');
  if (v.kind && 'value' in v) return content(v.value);
  if (v.features) return `chi tiết ${Object.keys(v.features).length} feature`;
  if (JOINTS[v.type]) return `${JOINTS[v.type]} ${sidesOf(v).map(([, x]) => x?.on ?? '?').join(' – ')}`;
  if (v.segments) return `đường mục tiêu ${v.segments.length} đoạn`;
  if (v.joints) return `${Object.keys(v.joints).length} khớp`;
  if (v.holes || v.walls) return `${Object.keys(v.holes ?? {}).length + Object.keys(v.walls ?? {}).length} yêu cầu`;
  if (v.region) return `vùng trên ${v.region.on}`;
  if (v.on) return `trên ${v.on}${v.point ? ` ${point(v.point)}` : ''}`;
  if (v.part) return `đặt ${v.part}${v.pattern ? `, ${formula(v.pattern.count)} bản` : ''}`;
  return `nhóm ${Object.keys(v).length} mục`;
}

// Changing.

/** `model` with every place of `set` as it says; the model itself stays as it was. */
export function edited(model, set) {
  const out = structuredClone(model);
  for (const [path, v] of Object.entries(set)) {
    const steps = path.split('.');
    const last = steps.pop();
    const here = steps.reduce((o, s) => o?.[s], out);
    if (!here) continue;
    if (v === null) delete here[last];
    else here[last] = v;
  }
  return out;
}

const ONE = /^(parameters\.[^.]+\.[^.]+|occurrences\.[^.]+|parts\.[^.]+\.(title|density|body)|parts\.[^.]+\.(profiles|features)\.[^.]+|motion\.(schema|title|ground)|motion\.driver\.[^.]+|motion\.(joints|probes|contacts)\.[^.]+\.[^.]+|target\.[^.]+)$/;
/** The places where two models say something else, each as large as what is edited at once. */
export function places(a, b) {
  const out = [];
  const under = (x, y, path) => {
    if (same(x, y)) return;
    if (ONE.test(path) || !isObject(x) || !isObject(y)) return void out.push(path);
    for (const k of new Set([...Object.keys(x), ...Object.keys(y)])) under(x[k], y[k], path ? `${path}.${k}` : k);
  };
  under(a, b, '');
  return out;
}

/** The parameters that follow from `id`, itself among them. */
export function following(model, id) {
  const out = new Set([id]);
  const names = (v) => JSON.stringify(v);
  for (let had = 0; had !== out.size; ) {
    had = out.size;
    for (const [other, p] of Object.entries(model.parameters)) if ([...out].some((x) => names(p.value).includes(`{"param":"${x}"}`))) out.add(other);
  }
  return out;
}
/** Whether `thing` is made with one of the parameters `ids`. */
export const uses = (thing, ids) => [...ids].some((x) => JSON.stringify(thing).includes(`{"param":"${x}"}`));
