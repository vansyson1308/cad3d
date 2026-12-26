// The joints of a model in its tree: what stands still, what is driven, each joint with the two parts
// it holds and how far it may go, the points that are watched and where parts are meant to touch.
// A figure is typed here as any other of the model, and goes the same way: looked at first, and
// stored only when the user says so. What the motion shows never writes any of it.

import { same } from './docksession.js';
import { h, kept } from './dom.js';
import { JOINTS, called, figure, formula, isFigure, sidesOf } from './modeltext.js';
import { format, parse, show } from './number.js';
import { SORTS } from './waydraw.js';
import { of as given } from './waysource.js';

const SYMBOLS = { mm: ' mm', deg: '°', 'deg/s': '°/s' };
const plain = (v) => (typeof v === 'number' ? v : isFigure(v) && typeof (v.mm ?? v.deg) === 'number' ? (v.mm ?? v.deg) : null);
/** The figure `v` with another number in it, as it was written. */
const renewed = (v, n) => (v === undefined || v === null || typeof v === 'number' ? n : 'mm' in v ? { mm: n } : { deg: n });
const unitOf = (type) => (type === 'revolute' ? 'deg' : 'mm');
/** The joints that slide or turn between ends of their own. */
const BOUNDED = ['revolute', 'prismatic', 'pin_in_slot'];
const say = (v, unit) => kept(`${show(v, 4)}${SYMBOLS[unit]}`);

/** Whether something else stands at `path` than what is stored. */
const changed = (session, path) => !same(session.now(path), session.was(path));

/** The rows of the declared motion, `[key, sign, make]` each, for `tree`. None without one. */
export function rows(tree) {
  const { motion } = tree.session.model;
  if (!motion) return [];
  const all = [
    ['motion.ground', 'ground', () => ({ word: 'đứng yên', text: (motion.ground ?? []).join(', '), title: 'Phần đứng yên' })],
    ['motion.driver', 'driver', () => ({ word: 'khớp dẫn', text: motion.driver?.joint ?? 'chưa khai', title: 'Khớp dẫn' })],
    ...Object.entries(motion.joints ?? {}).map(([id, j]) => [`motion.joints.${id}`, 'joint', () => ({ id, name: j.title, word: JOINTS[j.type] ?? j.type, text: sidesOf(j).map(([, v]) => v?.on ?? v).join(' – '), title: `Khớp ${called(j, id)}` })]),
    ...Object.entries(motion.probes ?? {}).map(([id, p]) => [`motion.probes.${id}`, 'probe', () => ({ id, name: p.title, word: 'điểm theo dõi', text: `trên ${p.on}${p.in ? `, đọc theo ${p.in}` : ''}`, title: `Điểm theo dõi ${called(p, id)}` })]),
    ...Object.entries(motion.contacts ?? {}).map(([id, c]) => [`motion.contacts.${id}`, 'contact', () => ({ id, name: c.title, word: 'vùng được chạm', text: (c.between ?? []).join(' – '), title: `Vùng tiếp xúc ${called(c, id)}` })]),
  ];
  const { evaluation, stored } = tree.session;
  return all.map(([key, kind, about]) => {
    const on = tree.view.chosen === key;
    const shape = shapeOf(tree, key, kind);
    const told = on && (evaluation?.motion?.joints ?? []).find((j) => `motion.joints.${j.id}` === key);
    return [key, JSON.stringify([stored.id, about(), on, shape, faultsOf(tree, key), told || null, on && evaluation?.motion?.reach]), () => row(tree, key, kind, about(), on)];
  });
}

/** What is wrong at a row; at the driver's also what is wrong with all the joints together. */
const faultsOf = (tree, key) => [...tree.faults(key), ...(key === 'motion.driver' ? (tree.session.evaluation?.problems ?? []).filter((p) => ['motion', 'motion.joints'].includes(p.path)) : [])];

/** The figures that are typed at a row: `[path, name, unit, whether it may be left out]`. */
function fieldsOf(tree, key, kind) {
  if (kind === 'driver') return [[`${key}.from`, 'Từ', 'deg', false], [`${key}.to`, 'Tới', 'deg', false], [`${key}.speed`, 'Tốc độ', 'deg/s', true]];
  const j = kind === 'joint' && tree.session.now(key);
  if (!j || !BOUNDED.includes(j.type)) return [];
  return [[`${key}.min`, 'Thấp nhất', unitOf(j.type), true], [`${key}.max`, 'Cao nhất', unitOf(j.type), true]];
}

/** Which of them are plain numbers: a row is made anew only where that is another. */
const shapeOf = (tree, key, kind) => fieldsOf(tree, key, kind).map(([path, , , may]) => editable(tree.session.now(path), may));
const editable = (v, may) => plain(v) !== null || (may && (v === undefined || v === null));

function row(tree, key, kind, { id, name, word, text, title }, on) {
  const { session } = tree;
  const faults = faultsOf(tree, key);
  const node = h('li', { class: `piece joint-row${on ? ' on' : ''}${faults.some((f) => f.severity !== 'caution') ? ' is-failed' : ''}`, 'data-key': key },
    h('div', { class: 'node-row' }, tree.name(key, id ? name ?? null : title, id ?? key.split('.')[1]), id && h('small', { text: word })),
    h('p', { class: 'deed', text }),
    ...tree.why(faults));
  const fields = on ? fieldsOf(tree, key, kind).map((f) => figureRow(tree, ...f)) : [];
  if (on) {
    const joint = session.evaluation?.motion?.joints?.find((j) => j.id === id);
    node.append(h('div', { class: 'more' }, ...fields.map((f) => f.node), ...told(tree, key, kind, joint), tree.json(key, title)));
  } else {
    // Folded it still says how far it may go, and what of that is new.
    node.append(h('p', { class: 'deed limits' }));
  }
  node.renew = () => {
    for (const f of fields) f.renew();
    for (const d of node.querySelectorAll('.solved-fact')) d.classList.toggle('stale', !session.fresh);
    if (!on) limits(tree, node.querySelector('.limits'), key, kind);
  };
  node.renew();
  return node;
}

/** The bounds of a folded row, in a few words. */
function limits(tree, line, key, kind) {
  const all = fieldsOf(tree, key, kind).map(([path, label, unit]) => [label, tree.session.now(path), unit, changed(tree.session, path)]);
  const word = ([, v, unit]) => (v === undefined || v === null ? null : kept(figure(v, unit === 'deg/s' ? '1' : unit) + (unit === 'deg/s' ? '°/s' : '')));
  const [a, b, c] = all.map(word);
  line.hidden = !all.length;
  line.textContent = kind === 'driver' ? `${a} tới ${b}${c ? `, ${c}` : ''}` : a || b ? `giới hạn ${a ?? '…'} tới ${b ?? '…'}` : 'không khai giới hạn';
  line.classList.toggle('is-new', all.some(([, , , other]) => other));
}

/** One figure of a joint or the driver, typed where it is a plain number. */
function figureRow(tree, path, label, unit, may) {
  const { session } = tree;
  const now = () => session.now(path);
  const why = h('p', { class: 'why', id: `why-${path}`, hidden: true });
  const was = h('small', { class: 'was', hidden: true });
  if (!editable(now(), may)) {
    const value = h('span', { class: 'formula' });
    return { node: h('div', { class: 'figure-row' }, h('span', { text: label }), value), renew: () => {
      value.textContent = kept(`= ${formula(now())}`);
    } };
  }
  const input = h('input', { type: 'text', inputmode: 'decimal', autocomplete: 'off', id: `f-${path}`, 'data-path': path, 'data-at': `field ${path}`, 'aria-describedby': why.id, placeholder: may ? 'không' : null });
  input.addEventListener('input', () => {
    const text = input.value.replace(/\s*(°\/s|°)\s*$/, '');
    if (may && text.trim() === '') return void session.put(path, session.was(path) === undefined ? undefined : null);
    const n = parse(text);
    if (!n.ok) session.spoil(path, n.message);
    else session.put(path, renewed(plain(session.was(path)) !== null ? session.was(path) : now(), n.value));
  });
  input.addEventListener('blur', () => {
    if (!session.bad.has(path)) input.value = plain(now()) === null ? '' : format(plain(now()));
  });
  input.addEventListener('keydown', (e) => e.key === 'Enter' && tree.act.enter());
  const box = h('span', { class: 'box' }, input, h('span', { class: 'unit', text: SYMBOLS[unit].trim() }));
  return { node: h('div', { class: 'figure-row' }, h('label', { for: input.id, text: label }), box, was, why), renew: () => {
    const bad = session.bad.get(path) ?? null;
    const other = changed(session, path);
    const v = plain(now());
    const n = parse(input.value);
    const typing = input === document.activeElement && (v === null ? input.value.trim() === '' : n.ok && n.value === v);
    if (!bad && !typing) input.value = v === null ? '' : format(v);
    box.classList.toggle('is-new', other);
    input.setAttribute('aria-invalid', String(bad !== null));
    why.hidden = bad === null;
    why.textContent = bad ?? '';
    was.hidden = !other;
    const old = session.was(path);
    was.textContent = other ? kept(`đang lưu ${old === undefined ? 'không khai' : figure(old, unit === 'deg/s' ? '1' : unit)}`) : '';
  } };
}

/** What the solver found of a joint, and what it holds, with the way to there. */
function told(tree, key, kind, found) {
  const { session } = tree;
  const v = session.now(key);
  const go = (to, text) => h('button', { type: 'button', class: 'link', onclick: () => tree.act.choose(to), text });
  const part = (on) => {
    const single = on in session.model.occurrences;
    return go(single ? `occurrences.${on}` : `placed ${on}`, on);
  };
  const line = (name, ...what) => h('div', {}, h('dt', { text: name }), h('dd', {}, ...what));
  // What the solver found is of the content that was looked at last.
  const solved = (name, ...what) => h('div', {}, h('dt', { text: name }), h('dd', { class: 'solved-fact' }, ...what));
  const list = (all) => all.flatMap((x, k) => (k ? [', ', x] : [x]));
  const out = [];
  if (kind === 'ground') out.push(line('Chi tiết', ...list(v.map(part))));
  if (kind === 'driver') {
    out.push(line('Khớp', go(`motion.joints.${v.joint}`, v.joint)));
    const reach = session.evaluation?.motion?.reach;
    if (reach) out.push(solved('Giải được', h('span', { text: `${say(reach[0], 'deg')} tới ${say(reach[1], 'deg')}` })));
  }
  if (kind === 'joint') {
    const names = { base: 'Phần gốc', moving: 'Phần động', slot: 'Rãnh ở', pin: 'Chốt ở', cam: 'Cam', roller: 'Con lăn', plane: 'Mặt đỡ ở', point: 'Điểm tựa ở' };
    for (const [name, side] of sidesOf(v)) out.push(line(names[name], part(side?.on ?? side)));
    if (v.type === 'cam_roller' && found?.radius) out.push(solved('Con lăn', h('span', { text: kept(`bán kính ${show(found.radius, 4)} mm, ${found.maxPressureAngle === null || found.maxPressureAngle === undefined ? 'không khai góc áp lực' : `góc áp lực tối đa ${show(found.maxPressureAngle, 4)}°`}`) })));
    if (found?.least && found.most) out.push(solved('Đi từ', h('span', { text: `${say(found.least.value, found.unit)} (ở ${say(found.least.angle, 'deg')})` }), ' ', h('span', { text: `tới ${say(found.most.value, found.unit)} (ở ${say(found.most.angle, 'deg')})` })));
  }
  if (kind === 'probe') {
    out.push(line('Nằm trên', part(v.on)));
    if (v.in) out.push(line('Đọc theo', part(v.in)));
  }
  if (kind === 'contact') {
    out.push(line('Giữa', ...list((v.between ?? []).map(part))));
    const r = session.evaluation?.motion?.regions?.find((x) => x.id === key.split('.')[2]);
    if (r) out.push(line('Vùng', h('span', { text: kept(`trụ Ø${show(2 * r.radius)} mm dài ${show(r.to - r.from)} mm, theo trục của ${r.on}`) })), line('Soát tới', h('span', { text: kept(`${show(r.depth)} mm`) })));
  }
  return [h('dl', { class: 'facts' }, ...out)];
}

/** The rows of the way that the tool was wanted to go, as `rows`. A segment is changed as it is
 * written, or all of them at once. */
export function wanted(tree) {
  const { target } = tree.session.model;
  if (!target) return [];
  const { evaluation, stored } = tree.session;
  const origins = stored.valueOrigins;
  const at = (v) => (v ? kept(`(${v.map((x) => formula(x)).join('; ')})`) : '…');
  const all = [
    ['target', { title: 'Cả đường mục tiêu', word: `${target.segments?.length ?? 0} đoạn`, text: `đầu “${target.tool}” theo trục của ${target.frame}, bắt đầu ở ${at(target.start?.at)}, góc ${formula(target.start?.angle ?? 0)}°` }],
    ...(target.segments ?? []).map((g, k) => [`target.segments.${k}`, { id: g.id ?? String(k + 1), name: g.title, word: SORTS[g.kind] ?? g.kind, text: kept(`tới ${formula(g.to)}° ở ${at(g.at)}`), title: `Đoạn ${g.id ?? k + 1} của đường mục tiêu` }]),
  ];
  return all.map(([key, about]) => {
    const on = tree.view.chosen === key;
    const faults = key === 'target' ? tree.faults('target').filter((p) => !/^target\.segments\.\d/.test(p.path)) : tree.faults(key);
    const other = changed(tree.session, key);
    const from = on && !other ? origins : null;
    return [key, JSON.stringify([stored.id, about, on, faults, other, from, evaluation?.contentHash && null]), () => {
      const { id, name, word, text, title } = about;
      return h('li', { class: `piece joint-row${on ? ' on' : ''}${faults.some((f) => f.severity !== 'caution') ? ' is-failed' : ''}`, 'data-key': key },
        h('div', { class: 'node-row' }, tree.name(key, id ? name ?? null : title, id ?? 'target'), h('small', { text: word })),
        h('p', { class: `deed${other ? ' is-new' : ''}`, text }), ...tree.why(faults),
        on && h('div', { class: 'more' }, other ? h('p', { class: 'mute', text: 'Nguồn: ghi khi áp dụng' }) : given(key, id, from), tree.json(key, title)));
    }];
  });
}

/** The joints that hold the placed part `id`. */
export const jointsOf = (facts, id) => (facts?.joints ?? []).filter((j) => j.between.includes(id));
