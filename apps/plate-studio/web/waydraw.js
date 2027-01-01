// Two ways of one tool in one picture: where it was wanted, wide and pale, and on top of it, thin,
// where it goes as solved. Below, against the angle of the shaft, its height and how far it is off.
// The rows are the server's, one each tenth of a degree. Nothing is smoothed or drawn between them
// but the straight line from one to the next.

import { h, kept, s } from './dom.js';
import { fixed, off, turn } from './motionpanel.js';
import { show } from './number.js';

/** What the kinds of segments are called, and which of the three looks each has. */
export const SORTS = { draw: 'nét vẽ', lift: 'nhấc', lower: 'hạ', travel: 'chuyển trên cao', dwell: 'đứng yên' };
const LOOKS = { draw: 'draw', lift: 'lift', lower: 'lift', travel: 'travel', dwell: 'dwell' };
const LEGEND = [['draw', 'nét vẽ'], ['travel', 'chuyển trên cao'], ['lift', 'nhấc hoặc hạ, đứng yên XY']];
export const lookOf = (kind) => LOOKS[kind] ?? 'dwell';

const across = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** The answer `way` of the server as it is drawn from: rows by their angle, and those of a segment. */
export function read(way) {
  const rows = way.rows.map(([angle, a, b, c, x, y, z]) => ({ angle, wanted: [a, b, c], reached: [x, y, z] }));
  for (const r of rows) {
    r.xy = across(r.reached, r.wanted);
    r.z = r.reached[2] - r.wanted[2];
  }
  const at = (a) => {
    let [low, high] = [0, rows.length - 1];
    while (low < high) {
      const mid = (low + high) >> 1;
      if (rows[mid].angle < a) low = mid + 1;
      else high = mid;
    }
    return low > 0 && a - rows[low - 1].angle < rows[low].angle - a ? low - 1 : low;
  };
  const segments = way.segments.map((g) => ({ ...g, look: lookOf(g.kind), rows: rows.slice(at(g.from), at(g.to) + 1) }));
  const first = rows[0].angle;
  return {
    ...way, rows, segments, first, last: rows.at(-1).angle,
    /** The row nearest to the angle `a`, of whatever turn. */
    near: (a) => rows[at(first + ((((a - first) % 360) + 360) % 360))],
    of: (r) => segments.find((g) => r.angle < g.to - 1e-7) ?? segments.at(-1),
  };
}

/** The farthest that two ways are apart at the same angle, and the angle. */
export function between(a, b) {
  let worst = { mm: -1, angle: a.first };
  for (const r of a.rows) {
    const o = b.near(r.angle);
    const mm = Math.hypot(...r.reached.map((v, i) => v - o.reached[i]));
    if (mm > worst.mm) worst = { mm, angle: r.angle };
  }
  return worst;
}

/** Round steps for `span` that come out at about `most` of them. */
function step(span, most) {
  const rough = span / most;
  const ten = 10 ** Math.floor(Math.log10(rough));
  return [1, 2, 5, 10].map((k) => k * ten).find((v) => v >= rough * 0.999);
}
const ticks = (from, to, by) => Array.from({ length: Math.floor(to / by + 1e-9) - Math.ceil(from / by - 1e-9) + 1 }, (_, k) => (Math.ceil(from / by - 1e-9) + k) * by);
const line = (points) => points.map(([x, y], k) => `${k ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)}`).join('');
const say = (v) => show(v, 6).replace('-', '−');

/** An arrow head at `[x, y]` that points along `[dx, dy]`. */
function head([x, y], [dx, dy], look) {
  const n = Math.hypot(dx, dy);
  if (n < 1e-9) return null;
  const [ux, uy] = [dx / n, dy / n];
  return s('path', { class: `head is-${look}`, d: `${line([[x + ux * 5, y + uy * 5], [x - ux * 4 - uy * 4, y - uy * 4 + ux * 4], [x - ux * 4 + uy * 4, y - uy * 4 - ux * 4]])}Z` });
}

/** What is told of the row under the pointer. It stands beside it and never leaves the picture. */
function tip(host) {
  const box = h('div', { class: 'way-tip', hidden: true });
  host.append(box);
  return (at, lines) => {
    box.hidden = !at;
    if (!at) return;
    box.replaceChildren(...lines.map((t, k) => h(k ? 'span' : 'strong', { text: t })));
    const wide = host.clientWidth;
    const left = at[0] > wide / 2;
    box.style.left = left ? 'auto' : `${at[0] + 12}px`;
    box.style.right = left ? `${wide - at[0] + 12}px` : 'auto';
    box.style.top = `${Math.max(0, at[1] - 12)}px`;
  };
}

const told = (way, r) => {
  const g = way.of(r);
  return [`${turn(r.angle)} • ${g.id} (${SORTS[g.kind] ?? g.kind})`, kept(`lệch XY ${off(r.xy)} mm`), kept(`lệch Z ${off(r.z)} mm`)];
};

const WIDE = 344;

/**
 * Both ways seen from +Z, X to the right and Y up, a millimetre as long either way. `other` is a way
 * to hold beside them, drawn grey. `go(angle)` is where a click leads. Gives the figure, and `mark`
 * which puts the dot where the tool is at the angle that is shown.
 */
export function plan(way, { other = null, go = null }) {
  const all = [way, other].filter(Boolean).flatMap((w) => w.rows.flatMap((r) => [r.wanted, r.reached]));
  const reach = [0, 1].map((k) => all.reduce(([a, b], p) => [Math.min(a, p[k]), Math.max(b, p[k])], [Infinity, -Infinity]));
  const pad = { left: 30, right: 8, top: 8, bottom: 22 };
  const span = reach.map(([a, b]) => Math.max(b - a, 1e-3) * 1.08);
  const k = Math.min((WIDE - pad.left - pad.right) / span[0], 230 / span[1]);
  const tall = Math.max(70, span[1] * k) + pad.top + pad.bottom;
  const mid = reach.map(([a, b]) => (a + b) / 2);
  const centre = [(pad.left + WIDE - pad.right) / 2, (pad.top + tall - pad.bottom) / 2];
  const at = (p) => [centre[0] + (p[0] - mid[0]) * k, centre[1] - (p[1] - mid[1]) * k];
  const by = step(Math.max(...span), 6);
  const svg = s('svg', { viewBox: `0 0 ${WIDE} ${tall.toFixed(1)}`, role: 'img', 'aria-label': `Đường đi nhìn từ +Z: ${way.segments.length} đoạn, đường mong muốn dải rộng, đường giải ra nét mảnh` });
  const edge = { x: [pad.left, WIDE - pad.right], y: [pad.top, tall - pad.bottom] };
  const [x0, x1] = edge.x.map((x) => mid[0] + (x - centre[0]) / k);
  const [y1, y0] = edge.y.map((y) => mid[1] - (y - centre[1]) / k);
  for (const v of ticks(x0, x1, by)) {
    const [x] = at([v, 0]);
    svg.append(s('line', { class: 'grid', x1: x, x2: x, y1: edge.y[0], y2: edge.y[1] }), s('text', { class: 'tick', x, y: edge.y[1] + 14, 'text-anchor': 'middle', text: say(v) }));
  }
  for (const v of ticks(y0, y1, by)) {
    const [, y] = at([0, v]);
    svg.append(s('line', { class: 'grid', x1: edge.x[0], x2: edge.x[1], y1: y, y2: y }), s('text', { class: 'tick', x: edge.x[0] - 5, y: y + 3.5, 'text-anchor': 'end', text: say(v) }));
  }
  for (const g of way.segments) svg.append(s('path', { class: `wanted is-${g.look}`, d: line(g.rows.map((r) => at(r.wanted))) }));
  if (other) svg.append(s('path', { class: 'other', d: line(other.rows.map((r) => at(r.reached))) }));
  for (const g of way.segments) svg.append(s('path', { class: `solved is-${g.look}`, 'data-segment': g.id, d: line(g.rows.map((r) => at(r.reached))) }));
  for (const g of way.segments) {
    const m = g.rows[g.rows.length >> 1];
    const n = g.rows[Math.min(g.rows.length - 1, (g.rows.length >> 1) + 3)];
    if (across(g.start, g.at) * k > 16) {
      const [p, q] = [at(m.reached), at(n.reached)];
      const arrow = head(p, [q[0] - p[0], q[1] - p[1]], g.look);
      if (arrow) svg.append(arrow);
    } else if (g.look === 'lift') {
      const [x, y] = at(m.reached);
      svg.append(s('circle', { class: 'spot is-lift', cx: x, cy: y, r: 4 }));
    }
  }
  const [wantedDot, dot] = [s('circle', { class: 'now is-wanted', r: 7.5 }), s('circle', { class: 'now', r: 4.5 })];
  svg.append(wantedDot, dot);
  const host = h('div', { class: 'way-plan', id: 'way-plan' }, svg);
  const tell = tip(host);
  const under = (e) => {
    const r = svg.getBoundingClientRect();
    const f = WIDE / r.width;
    const [x, y] = [(e.clientX - r.left) * f, (e.clientY - r.top) * f];
    let best = { d: 14, r: null };
    for (const row of way.rows) {
      const [a, b] = at(row.reached);
      const d = Math.hypot(a - x, b - y);
      if (d < best.d) best = { d, r: row };
    }
    return best.r;
  };
  svg.addEventListener('pointermove', (e) => {
    const r = under(e);
    if (!r) return tell(null);
    const [x, y] = at(r.reached).map((v) => (v * svg.clientWidth) / WIDE);
    return tell([x, y], told(way, r));
  });
  svg.addEventListener('pointerleave', () => tell(null));
  if (go) {
    svg.classList.add('leads');
    svg.addEventListener('click', (e) => {
      const r = under(e);
      if (r) go(r.angle);
    });
  }
  return { node: h('figure', {}, h('figcaption', {}, h('span', { text: 'Nhìn từ trên xuống, mm' }), h('small', { text: 'X sang phải, Y lên trên' })), host), mark: (r) => {
    for (const [c, p] of [[wantedDot, r?.wanted], [dot, r?.reached]]) {
      c.toggleAttribute('hidden', !r);
      if (!p) continue;
      const [x, y] = at(p);
      c.setAttribute('cx', x.toFixed(2));
      c.setAttribute('cy', y.toFixed(2));
    }
  } };
}

/** What the looks mean, in words and with a piece of each. */
export function legend(way, other) {
  const there = new Set(way.segments.map((g) => g.look));
  const piece = (cls) => s('svg', { viewBox: '0 0 26 10', width: 26, height: 10, 'aria-hidden': 'true' }, ...cls.map((c) => s('path', { class: c, d: 'M2 5L24 5' })));
  return h('ul', { class: 'way-legend' },
    ...LEGEND.filter(([look]) => there.has(look)).map(([look, text]) => h('li', {}, piece([`solved is-${look}`]), h('span', { text }))),
    h('li', {}, piece(['wanted is-any']), h('span', { text: 'dải rộng: mong muốn' })),
    h('li', {}, piece(['solved is-any']), h('span', { text: 'nét mảnh: giải ra' })),
    other && h('li', {}, piece(['other']), h('span', { text: `xám: ${other}` })));
}

/**
 * Something of every row against the angle of the shaft. `lines` are `[look, figure of a row]`, drawn
 * in that order; `limit` is drawn where it is near enough to be seen beside them.
 */
export function graph(way, { id, title, lines, limit = null, zero = false, go = null }) {
  const [tall, pad] = [92, { left: 46, right: 8, top: 8, bottom: 24 }];
  const all = lines.flatMap(([, f]) => way.rows.map(f));
  let [low, high] = [Math.min(...all), Math.max(...all)];
  if (zero) low = Math.min(0, low);
  const near = limit !== null && Math.max(Math.abs(low), Math.abs(high)) > 0.25 * limit;
  if (near) {
    high = Math.max(high, limit);
    if (low < 0) low = Math.min(low, -limit);
  }
  if (high - low < 1e-9) [low, high] = [low - 1e-6, high + 1e-6];
  const room = (high - low) * 0.06;
  [low, high] = [zero && low === 0 ? 0 : low - room, high + room];
  const x = (a) => pad.left + ((a - way.first) / (way.last - way.first)) * (WIDE - pad.left - pad.right);
  const y = (v) => tall - pad.bottom - ((v - low) / (high - low)) * (tall - pad.top - pad.bottom);
  const worst = Math.max(...lines.map(([, f]) => way.rows.reduce((m, r) => Math.max(m, Math.abs(f(r))), 0)));
  const svg = s('svg', { viewBox: `0 0 ${WIDE} ${tall}`, role: 'img', 'aria-label': `${title} theo góc trục, lớn nhất ${off(worst)} mm` });
  const levels = [3, 6].map((n) => ticks(low, high, step(high - low, n)));
  for (const v of levels.find((l) => l.length > 1) ?? levels[1]) svg.append(s('line', { class: 'grid', x1: pad.left, x2: WIDE - pad.right, y1: y(v), y2: y(v) }), s('text', { class: 'tick', x: pad.left - 4, y: y(v) + 3.5, 'text-anchor': 'end', text: Math.abs(v) < 1e-12 ? '0' : say(Number(v.toPrecision(6))) }));
  for (const v of ticks(way.first, way.last, 90)) svg.append(s('text', { class: 'tick', x: x(v), y: tall - 2, 'text-anchor': v - way.first < 20 ? 'start' : way.last - v < 20 ? 'end' : 'middle', text: `${say(v)}°` }));
  // Which segment it is on, under all of it.
  for (const g of way.segments) svg.append(s('line', { class: `strip is-${g.look}`, x1: x(g.from) + 0.8, x2: Math.max(x(g.from) + 1, x(g.to) - 0.8), y1: tall - pad.bottom + 5, y2: tall - pad.bottom + 5 }));
  if (near) for (const v of low < 0 ? [limit, -limit] : [limit]) svg.append(s('line', { class: 'limit', x1: pad.left, x2: WIDE - pad.right, y1: y(v), y2: y(v) }));
  for (const [look, f] of lines) svg.append(s('path', { class: look, d: line(way.rows.map((r) => [x(r.angle), y(f(r))])) }));
  const [now, hair] = [s('line', { class: 'at', y1: pad.top, y2: tall - pad.bottom + 8 }), s('line', { class: 'hair', y1: pad.top, y2: tall - pad.bottom + 8, hidden: '' })];
  svg.append(now, hair);
  const host = h('div', { class: 'way-graph', id }, svg);
  const tell = tip(host);
  const under = (e) => {
    const r = svg.getBoundingClientRect();
    const share = ((e.clientX - r.left) * (WIDE / r.width) - pad.left) / (WIDE - pad.left - pad.right);
    return way.near(way.first + Math.min(1 - 1e-9, Math.max(0, share)) * (way.last - way.first));
  };
  const put = (l, r) => {
    l.toggleAttribute('hidden', !r);
    if (r) for (const end of ['x1', 'x2']) l.setAttribute(end, x(r.angle).toFixed(2));
  };
  svg.addEventListener('pointermove', (e) => {
    const r = under(e);
    put(hair, r);
    tell([(x(r.angle) * svg.clientWidth) / WIDE, 0], told(way, r));
  });
  svg.addEventListener('pointerleave', () => {
    put(hair, null);
    tell(null);
  });
  if (go) {
    svg.classList.add('leads');
    svg.addEventListener('click', (e) => go(under(e).angle));
  }
  const beyond = limit !== null && !near && worst > 0 ? `giới hạn ${say(limit)} mm nằm ngoài khung` : null;
  return { node: h('figure', {}, h('figcaption', {}, h('span', { text: title }), beyond && h('small', { text: kept(beyond) })), host), mark: (r) => put(now, r) };
}

/** Every how many rows a point is taken for the picture that turns: half a degree is enough there. */
const EVERY = 5;

/** Both ways as lines in space, in the axes of the frame, for the picture that turns. */
export function spatial(way) {
  const some = (g, side) => g.rows.filter((_, k) => k % EVERY === 0 || k === g.rows.length - 1).map((r) => r[side]);
  return way.segments.flatMap((g) => [{ look: `wanted is-${g.look}`, points: some(g, 'wanted') }]).concat(way.segments.map((g) => ({ look: `solved is-${g.look}`, points: some(g, 'reached') })));
}

/** The figures of the row nearest to the shown angle, in one line. */
export function standing(way, r) {
  const g = way.of(r);
  return [kept(`Ở ${show(r.angle, 4)}°, đoạn ${g.id} (${SORTS[g.kind] ?? g.kind})`), kept(`X ${fixed(r.reached[0])}  Y ${fixed(r.reached[1])}  Z ${fixed(r.reached[2])} mm`), kept(`lệch XY ${off(r.xy)} mm, Z ${off(r.z)} mm`)];
}
