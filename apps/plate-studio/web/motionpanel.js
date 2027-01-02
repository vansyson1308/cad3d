// What steers the motion, under the picture, and the figures of the pose that is shown, beside it.
// Every figure is the solver's, for the angle that is named with it; how the solids meet there is the
// kernel's. While it plays or is dragged the fields change in place, so that nothing jumps.

import { h, icon, kept, mark } from './dom.js';
import { meeting } from './modelresults.js';
import { JOINTS, called } from './modeltext.js';
import { speeds } from './motion.js';
import { format, parse, show } from './number.js';

const STEPS = [0.5, 1, 5, 15];
/** A turn as it is read. */
export const turn = (a) => kept(`${show(a, 4)}°`);
/** `v` with as many decimals whatever it is, so that a column of them stands still. */
export const fixed = (v, places = 4) => v.toFixed(places).replace(/^-(0[.0]*)$/, '$1').replace('.', ',').replace('-', '−');
const UP = { '-': '⁻', 0: '⁰', 1: '¹', 2: '²', 3: '³', 4: '⁴', 5: '⁵', 6: '⁶', 7: '⁷', 8: '⁸', 9: '⁹' };
/** How far something is off: next to nothing is told by its size and not as nought. */
export function off(v) {
  if (v === 0) return '0';
  if (Math.abs(v) >= 1e-4) return fixed(v);
  const [n, e] = v.toExponential(1).split('e');
  return `${n.replace('.', ',').replace('-', '−')}·10${[...String(Number(e))].map((c) => UP[c]).join('')}`;
}
const UNITS = { mm: ' mm', deg: '°' };
const bound = (j) => {
  const [a, b] = [j.min, j.max].map((v) => (v === null ? null : show(v)));
  const unit = UNITS[j.unit];
  if (a && b) return kept(`${a} tới ${b}${unit}`);
  return a ? kept(`từ ${a}${unit}`) : b ? kept(`tới ${b}${unit}`) : 'không khai';
};
/** Puts `text` into `node` where it says something else, and nothing is read out twice. */
const put = (node, text) => {
  if (node.textContent !== text) node.textContent = text;
};

/** How the solids meet at the pose shown, in a few words, and whether that is well: null where
 * nobody knows yet. */
function met(m) {
  if (m.way) return ['khi dừng mới thử', null];
  if (m.tried) {
    const n = m.tried.interfering;
    if (n) return [`${n} cặp chiếm chỗ của nhau`, false];
    return m.tried.clear ? ['không khối nào giao nhau', true] : ['có chỗ chưa xét được', false];
  }
  if (m.blind) return ['không thử được vì thiếu khối', false];
  return [m.waits === 'solids' && m.exact ? 'đang thử…' : 'chưa thử', null];
}

export class Controls {
  constructor(host, motion, about) {
    Object.assign(this, { host, motion, about });
    this.by = 1;
    const button = (id, name, text, title, run) => h('button', { type: 'button', class: 'plain small', id, title, onclick: run }, icon(name), h('span', { text }));
    this.back = button('motion-back', 'back', 'Ngược', 'Chạy ngược', () => motion.toggle(-1));
    this.stop = button('motion-stop', 'stop', 'Dừng', 'Dừng ở tư thế đang thấy', () => motion.pause());
    this.fore = button('motion-play', 'play', 'Thuận', 'Chạy thuận', () => motion.toggle(1));
    this.slider = h('input', { type: 'range', id: 'motion-at', step: 'any', 'aria-label': 'Góc khớp dẫn',
      oninput: () => motion.drag(this.reached()),
      onchange: () => motion.rest(this.reached()) });
    this.slider.addEventListener('keydown', (e) => this.key(e));
    this.slider.addEventListener('keyup', () => motion.held && motion.rest(motion.at));
    this.field = h('input', { type: 'text', id: 'motion-angle', inputmode: 'decimal', autocomplete: 'off', 'aria-label': 'Góc, độ', 'aria-describedby': 'motion-why' });
    this.field.addEventListener('change', () => this.typed());
    this.field.addEventListener('keydown', (e) => e.key === 'Enter' && this.typed());
    this.field.addEventListener('blur', () => this.draw());
    this.why = h('p', { class: 'why', id: 'motion-why', role: 'alert', hidden: true });
    this.less = button('motion-less', 'minus', 'Lùi', 'Lùi một bước', () => this.step(-1));
    this.more = button('motion-more', 'plus', 'Tới', 'Tới một bước', () => this.step(1));
    this.steps = h('select', { id: 'motion-step', 'aria-label': 'Mỗi bước', onchange: () => {
      this.by = Number(this.steps.value);
    } }, ...STEPS.map((v) => h('option', { value: v, text: `${show(v)}°`, selected: v === this.by })));
    this.home = button('motion-home', 'home', 'Vị trí đặt', 'Về góc mà các khối được đặt', () => motion.rest(motion.home));
    this.pace = h('select', { id: 'motion-speed', 'aria-label': 'Tốc độ xem', onchange: () => {
      motion.times = this.pace.value;
    } });
    this.marks = h('input', { type: 'checkbox', id: 'motion-marks', checked: true, onchange: () => about.marked(this.marks.checked) });
    this.trace = h('input', { type: 'checkbox', id: 'motion-trace', checked: true, onchange: () => about.traced(this.trace.checked) });
    this.near = button('motion-near', 'plus', 'Phóng tới đường', 'Phóng to chỗ đầu công tác đi qua');
    this.ways = h('span', { class: 'motion-ways', hidden: true }, h('label', { class: 'check' }, this.trace, h('span', { text: 'Đường đi' })), this.near);
    this.now = h('p', { class: 'motion-now', id: 'motion-now' });
    this.again = h('button', { type: 'button', class: 'link', id: 'motion-again', text: 'Hỏi lại', hidden: true, onclick: () => motion.rest(motion.at) });
    this.body = h('div', { class: 'motion-body' },
      h('div', { class: 'motion-row' },
        h('span', { class: 'pair plays', role: 'group', 'aria-label': 'Chạy' }, this.back, this.stop, this.fore),
        this.slider,
        h('span', { class: 'box' }, this.field, h('span', { class: 'unit', text: '°' }))),
      this.why,
      h('div', { class: 'motion-row' },
        h('span', { class: 'pair', role: 'group', 'aria-label': 'Từng bước' }, this.less, this.steps, this.more),
        this.home,
        h('label', { class: 'motion-pace' }, h('span', { text: 'Tốc độ' }), this.pace),
        h('label', { class: 'check' }, this.marks, h('span', { text: 'Trục, rãnh, điểm' }))),
      h('div', { class: 'motion-row' }, this.now, this.again, this.ways));
    this.idle = h('p', { class: 'mute', id: 'motion-idle' });
    host.replaceChildren(this.body, this.idle);
  }

  /** Where the slider stands: to a tenth of a degree, or finer on a short way, and right at its ends. */
  reached() {
    const [from, to] = this.motion.range;
    const v = Number(this.slider.value);
    const hair = (to - from) / Math.max(200, this.slider.clientWidth);
    if (v - from < hair / 2) return from;
    if (to - v < hair / 2) return to;
    const tens = to - from < 20 ? 100 : 10;
    return Math.round(v * tens) / tens;
  }

  step(way, by = this.by) {
    const { motion } = this;
    // Added up in steps it stays the number it reads as.
    const to = Math.round((motion.at + way * by) * 1e6) / 1e6;
    motion.rest(to);
  }

  key(e) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const { motion } = this;
    const [from, to] = motion.range;
    const by = { ArrowRight: this.by, ArrowUp: this.by, ArrowLeft: -this.by, ArrowDown: -this.by, PageUp: 10 * this.by, PageDown: -10 * this.by }[e.key];
    const at = { Home: from, End: to }[e.key];
    if (by === undefined && at === undefined) return;
    e.preventDefault();
    const goal = at ?? Math.round((motion.at + by) * 1e6) / 1e6;
    // Held down it goes on as under a hand, and comes to rest when it is let go.
    if (e.repeat) motion.drag(goal);
    else motion.rest(goal);
  }

  typed() {
    const { motion, field } = this;
    const n = parse(field.value.replace(/\s*(°|độ|deg)\s*$/i, ''));
    const [from, to] = motion.range;
    const wrong = !n.ok ? n.message : n.value < from || n.value > to ? `Khớp dẫn chỉ đi từ ${turn(from)} tới ${turn(to)}.` : null;
    field.setAttribute('aria-invalid', String(wrong !== null));
    this.why.hidden = wrong === null;
    this.why.textContent = wrong ?? '';
    if (wrong) return;
    field.value = format(n.value);
    if (n.value !== motion.at || motion.way || !motion.exact) motion.rest(n.value);
  }

  /** What is shown, in one line. */
  said() {
    const { motion: m } = this;
    if (m.failed) return ['bad', `Chưa hỏi được solver ở ${turn(m.at)}: ${m.failed}`];
    const shown = m.pose ? `Hình là tư thế đã giải ở ${turn(m.pose.angle)}.` : 'Hình là vị trí đặt.';
    if (m.none) return ['bad', `Không có tư thế ở ${turn(m.at)}: ${m.none.reason} ${shown}`];
    if (m.ends) return ['bad', `Dừng ở ${turn(m.at)}: sau góc này không còn tư thế. ${m.ends.reason}`];
    if (!m.pose) return ['wait', 'Đang hỏi solver…'];
    const time = m.pose.seconds === undefined ? '' : ` • ${kept(`${fixed(m.pose.seconds, 2)} giây`)}`;
    if (m.way) return ['', `Đang chạy ${m.way > 0 ? 'thuận' : 'ngược'} • tư thế đã giải ở ${turn(m.pose.angle)}${time}`];
    if (!m.exact) return ['wait', `Đang tới ${turn(m.at)} • hình là tư thế đã giải ở ${turn(m.pose.angle)}`];
    if (m.held) return ['', `Đã giải ở đúng ${turn(m.at)}${time} • thả tay để thử khối`];
    const [solids, well] = met(m);
    const past = m.pose.limits === 'exceeded' ? ' • có khớp vượt giới hạn đã khai' : '';
    return [well === false || past ? 'bad' : '', `Đã giải ở đúng ${turn(m.at)}${time} • ${solids}${past}`];
  }

  /** `why` is told where there is no motion to steer; `ways` is whether there are ways to draw. */
  /** `ways` tells of the way of a tool: `ready` where it is known and can be drawn; or there is none. */
  draw(why = this.reason, ways = this.tool) {
    this.reason = why;
    this.tool = ways;
    this.ways.hidden = !ways;
    this.near.disabled = !ways?.ready;
    const { motion: m } = this;
    const there = m.of !== null;
    this.host.hidden = !there && !why;
    this.body.hidden = !there;
    this.idle.hidden = there;
    put(this.idle, there ? '' : why ?? '');
    if (!there) return;
    const [from, to] = m.range;
    if (this.slider.min !== String(from)) this.slider.min = from;
    if (this.slider.max !== String(to)) this.slider.max = to;
    // Under a hand it stays where the hand has it.
    if (!m.held || Number(this.slider.value) !== m.at) this.slider.value = m.at;
    if (this.field !== document.activeElement || m.way) {
      this.field.value = format(Math.round(m.at * 1e6) / 1e6);
      this.field.removeAttribute('aria-invalid');
      this.why.hidden = true;
    }
    const ready = m.grid.length > 0;
    for (const [b, way] of [[this.back, -1], [this.fore, 1]]) {
      b.disabled = !ready;
      b.setAttribute('aria-pressed', String(m.way === way));
    }
    this.less.disabled = m.at <= from;
    this.more.disabled = m.at >= to;
    this.home.disabled = m.home === null;
    this.paces();
    const [kind, text] = this.said();
    this.now.className = `motion-now${kind ? ` is-${kind}` : ''}`;
    put(this.now, text);
    // Read out where it comes to rest, not at every pose on the way.
    this.now.setAttribute('aria-live', m.way || m.held ? 'off' : 'polite');
    this.again.hidden = !m.failed;
    this.slider.setAttribute('aria-valuetext', this.spoken());
  }

  /** The same in words, for who cannot see it. */
  spoken() {
    const { motion: m } = this;
    const parts = [`${show(m.at, 4)} độ`];
    if (m.none) parts.push('không có tư thế');
    else if (m.exact) {
      if (m.pose.seconds !== undefined) parts.push(`${show(m.pose.seconds, 2)} giây`);
      parts.push('đã giải', m.pose.limits === 'exceeded' ? 'vượt giới hạn' : 'trong giới hạn');
      if (m.tried || m.blind) parts.push(met(m)[0]);
    } else if (m.pose) parts.push(`đang thấy tư thế ở ${show(m.pose.angle, 4)} độ`);
    return parts.join(', ');
  }

  paces() {
    const { driver } = this.motion.facts;
    const all = speeds(driver);
    const declared = driver.speedDegPerS !== null;
    const sign = JSON.stringify(all.map((s) => [s.id, s.speed, declared]));
    if (this.pace.sign !== sign) {
      this.pace.sign = sign;
      const name = ({ times, speed }) => kept(`${show(speed)}°/s${times === null ? ', chậm để xem' : times === 1 ? (declared ? ', đã khai' : ', chỉ để xem') : ` (×${show(times)})`}`);
      this.pace.replaceChildren(...all.map((s) => h('option', { value: s.id, text: name(s) })));
      if (!all.some((s) => s.id === this.motion.times)) this.motion.times = 'x1';
    }
    this.pace.value = this.motion.times;
  }
}

/** The five things that are known of a motion each for itself, in words. */
const STATES = [
  ['kinematicSolved', 'Động học'],
  ['geometryVerified', 'Khối ở góc này'],
  ['pathCoverage', 'Cả hành trình'],
  ['commandSource', 'Nguồn lệnh'],
  ['physicallyMeasured', 'Đo vật thật'],
];
const SHAPES = new Map([[true, 'ok'], [false, 'rule'], [null, 'note']]);

export class Figures {
  /** `about` has `choose(key)`, `covered()` for what a scan of the whole way said, in words and
   * whether that is well, and `chosen()`, the joints that are looked at. */
  constructor(motion, about) {
    Object.assign(this, { motion, about });
    this.title = h('span', { id: 'motion-shown' });
    this.states = new Map(STATES.map(([id, name]) => [id, { name, shape: h('span', { class: 'state-mark' }), text: h('dd', {}) }]));
    this.lines = new Map(['angle', 'seconds', 'off', 'limits'].map((id) => [id, h('dd', { class: 'num', id: `shown-${id}` })]));
    const row = (name, dd) => h('div', {}, h('dt', { text: name }), dd);
    this.time = row('Thời gian', this.lines.get('seconds'));
    this.joints = h('tbody', {});
    this.probes = h('tbody', {});
    const table = (id, names, body) => h('table', { class: 'motion-table', id }, h('thead', {}, h('tr', {}, ...names.map((n, k) => h('th', { scope: 'col', class: k ? 'num' : '', text: n })))), body);
    this.within = h('h4', {});
    this.watched = h('div', { class: 'motion-part' }, this.within, table('motion-probes', ['Điểm', 'X', 'Y', 'Z'], this.probes));
    this.pairs = h('div', { class: 'motion-part', id: 'motion-pairs' });
    this.node = h('section', { class: 'group', id: 'motion-figures' },
      h('h3', {}, 'Chuyển động', this.title),
      h('dl', { class: 'states', id: 'motion-states' }, ...[...this.states].map(([id, s]) => h('div', { 'data-state-of': id }, s.shape, h('dt', { text: s.name }), s.text))),
      h('dl', { class: 'facts' }, row('Góc khớp dẫn', this.lines.get('angle')), this.time, row('Sai số khép khớp', this.lines.get('off')), row('Giới hạn đã khai', this.lines.get('limits'))),
      h('div', { class: 'motion-part' }, h('h4', { text: 'Các khớp' }), table('motion-joints', ['Khớp', 'Đang ở', 'Giới hạn'], this.joints)),
      this.watched, this.pairs);
  }

  /** Makes the rows anew where the mechanism, or what things are called, is another. */
  rows(model) {
    const { facts, pose } = this.motion;
    const joints = facts.joints.filter((j) => j.unit);
    const probes = pose?.probes ?? [];
    const names = model.motion ?? {};
    const sign = JSON.stringify([joints.map((j) => [j.id, j.min, j.max, j.type, names.joints?.[j.id]?.title]), probes.map((p) => [p.id, p.in, names.probes?.[p.id]?.title])]);
    if (this.sign === sign) return;
    this.sign = sign;
    const name = (group, id, small) => h('th', { scope: 'row' }, h('button', { type: 'button', class: 'link', 'data-choose': `motion.${group}.${id}`, onclick: () => this.about.choose(`motion.${group}.${id}`), text: names[group]?.[id]?.title ?? id }), small && h('small', { text: small }));
    this.values = new Map(joints.map((j) => [j.id, h('td', { class: 'num value' })]));
    this.joints.replaceChildren(...joints.map((j) => h('tr', { 'data-joint': j.id }, name('joints', j.id, `${JOINTS[j.type]}${j.id === facts.driver.joint ? ', khớp dẫn' : ''}`), this.values.get(j.id), h('td', { class: 'num', text: bound(j) }))));
    this.spots = new Map(probes.map((p) => [p.id, [0, 1, 2].map(() => h('td', { class: 'num value' }))]));
    // Where all are told in the same axes, that is said once.
    const axes = (p) => `theo trục của ${p.in ?? 'cụm'}`;
    const one = new Set(probes.map(axes)).size === 1;
    put(this.within, `Điểm theo dõi, mm${one ? `, ${axes(probes[0])}` : ''}`);
    this.probes.replaceChildren(...probes.map((p) => h('tr', { 'data-probe': p.id }, name('probes', p.id, one ? null : axes(p)), ...this.spots.get(p.id))));
    this.watched.hidden = !probes.length;
  }

  draw(model) {
    const { motion: m } = this;
    this.node.hidden = !m.of;
    if (!m.of) return this.node;
    this.rows(model);
    const p = m.pose;
    put(this.title, p ? `ở ${turn(p.angle)}` : 'chưa có tư thế');
    this.node.classList.toggle('is-near', !m.exact);
    this.stood(p);
    const say = (id, text) => put(this.lines.get(id), text);
    say('angle', p ? `${fixed(p.angle)}°` : '…');
    this.time.hidden = p?.seconds === undefined;
    say('seconds', p?.seconds === undefined ? '' : `${fixed(p.seconds)} giây`);
    say('off', p ? `${off(p.residualMm)} mm; ${off(p.residualDeg)}°` : '…');
    const past = (p?.joints ?? []).filter((j) => j.pastBound > 0);
    const name = (id) => called(model.motion?.joints?.[id], id);
    say('limits', !p ? '…' : past.length ? `vượt: ${past.map((j) => `${name(j.id)} quá ${fixed(j.pastBound)}${UNITS[j.unit]}`).join(', ')}` : 'mọi khớp trong giới hạn');
    this.lines.get('limits').classList.toggle('is-bad', past.length > 0);
    const chosen = this.about.chosen();
    for (const j of p?.joints ?? []) {
      const cell = this.values.get(j.id);
      if (!cell) continue;
      put(cell, `${fixed(j.value)}${UNITS[j.unit]}`);
      cell.classList.toggle('is-bad', j.pastBound > 0);
      cell.parentElement.classList.toggle('on', chosen.has(j.id));
    }
    for (const w of p?.probes ?? []) (this.spots.get(w.id) ?? []).forEach((cell, k) => put(cell, fixed((w.at ?? w.world)[k])));
    this.meet();
    return this.node;
  }

  stood(p) {
    const { motion: m } = this;
    const { facts } = m;
    const from = facts.reach ? `mọi góc từ ${turn(facts.reach[0])} tới ${turn(facts.reach[1])}` : '';
    const says = {
      kinematicSolved: m.none ? [`không giải được ở ${turn(m.at)}`, false] : !p ? ['đang hỏi…', null] : [facts.kinematicSolved ? 'đã giải ở góc này' : `đã giải ở góc này, nhưng không phải ${from || 'mọi góc'}`, facts.kinematicSolved],
      geometryVerified: met(m),
      pathCoverage: this.about.covered(),
      commandSource: ['góc đặt trên trang này, không phải lệnh của firmware', null],
      physicallyMeasured: ['chưa', null],
    };
    for (const [id, [text, well]] of Object.entries(says)) {
      const s = this.states.get(id);
      put(s.text, text);
      if (s.well === well) continue;
      s.well = well;
      s.shape.replaceChildren(mark(SHAPES.get(well)));
      s.shape.className = `state-mark${well === null ? '' : well ? ' is-ok' : ' is-bad'}`;
    }
  }

  /** How the solids meet at the pose shown. */
  meet() {
    const { motion: m } = this;
    if (this.met === (m.tried ?? m.way !== 0)) return;
    this.met = m.tried ?? m.way !== 0;
    const near = m.tried?.near ?? [];
    const [bad, rest] = [near.filter((p) => p.contact === 'overlapping'), near.filter((p) => p.contact !== 'overlapping')];
    const open = this.pairs.querySelector('details')?.open ?? false;
    this.pairs.replaceChildren(...(m.tried ? [
      bad.length > 0 && h('h4', { text: 'Chiếm chỗ của nhau ở góc này' }),
      bad.length > 0 && h('ul', { class: 'span-list' }, ...bad.map(meeting)),
      rest.length > 0 && h('details', { open }, h('summary', { text: `${rest.length} cặp gần nhau ở góc này` }), h('ul', { class: 'span-list' }, ...rest.map(meeting))),
      h('p', { class: 'mute', text: `Đã soát ${m.tried.pairsInAll} cặp, chỉ ở đúng góc này.` }),
    ].filter(Boolean) : []));
  }
}
