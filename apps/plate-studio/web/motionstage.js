// What the joints of a mechanism look like on the picture: axes, ways to slide, the middle lines of
// slots, the watched points and where parts are meant to touch. All of it is worked out from where
// the joints lie on each part, as the model declares and the server resolves it, taken along by the
// solver's own place of that part. Here nothing is guessed at and nothing turns by itself.

import { h, s } from './dom.js';

/** Where a pose puts each part: the figures a picture takes, by the part's name. */
const made = new WeakMap();
export function places(pose) {
  if (!made.has(pose)) {
    made.set(pose, new Map(pose.parts.map(({ id, rotation: r, origin: t }) => [id, [r[0][0], r[1][0], r[2][0], 0, r[0][1], r[1][1], r[2][1], 0, r[0][2], r[1][2], r[2][2], 0, ...t, 1]])));
  }
  return made.get(pose);
}

/** A point, or with `w` 0 a direction, taken along by the place `m`. */
export const along = (m, [x, y, z], w = 1) => [0, 1, 2].map((i) => m[i] * x + m[4 + i] * y + m[8 + i] * z + m[12 + i] * w);
const go = (p, d, by) => p.map((v, i) => v + d[i] * by);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v) => {
  const n = Math.hypot(...v);
  return v.map((x) => x / n);
};
/** Some direction square to `d`. */
const beside = (d) => unit(cross(d, Math.abs(d[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0]));
const TURNS = 36;
/** A circle about `at`, square to `d`, as a line of points. */
function ring(at, d, radius) {
  const u = beside(d);
  const v = cross(d, u);
  return Array.from({ length: TURNS + 1 }, (_, k) => {
    const a = (2 * Math.PI * k) / TURNS;
    return at.map((x, i) => x + radius * (Math.cos(a) * u[i] + Math.sin(a) * v[i]));
  });
}

/** The room the placed parts take over all the poses of `grid`, for the eye to stand still while
 * they move. The boxes of the parts are the kernel's, `box(id)` each in its own axes. */
export function swept(grid, box) {
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  const every = Math.max(1, Math.floor(grid.length / 72));
  for (let k = 0; k < grid.length; k += every) {
    if (!grid[k].solved) continue;
    for (const [id, m] of places(grid[k])) {
      const b = box(id);
      if (!b) continue;
      for (let c = 0; c < 8; c += 1) {
        along(m, [0, 1, 2].map((i) => b[(c >> i) & 1][i])).forEach((v, i) => {
          min[i] = Math.min(min[i], v);
          max[i] = Math.max(max[i], v);
        });
      }
    }
  }
  return min[0] <= max[0] ? { min, max, size: max.map((v, i) => v - min[i]) } : null;
}

/**
 * What there is to draw of the mechanism `facts` where `at` puts the parts: lines and dots in mm, in
 * the axes of the model. `size` is how far across the model is; `about` has the pose's figures where
 * the solver gave them, `named(kind, id)` what a thing is called, and which joints are `chosen`.
 */
export function marks(facts, at, size, { pose = null, named, chosen = new Set() }) {
  const out = [];
  const joints = new Map((pose?.joints ?? []).map((j) => [j.id, j.value]));
  const on = (side) => at.get(side.on);
  const spot = (side) => on(side) && along(on(side), side.origin);
  for (const j of facts.joints) {
    const a = j.anchors;
    if (!a) continue;
    const picked = chosen.has(j.id);
    const mine = { kind: j.type, id: j.id, chosen: picked, driver: j.id === facts.driver.joint };
    if (j.type === 'pin_in_slot') {
      const [slot, pin] = [on(a.slot), on(a.pin)];
      if (!slot || !pin) continue;
      const o = along(slot, a.slot.origin);
      const x = along(slot, a.slot.x, 0);
      // As far as it is declared to go, or else as far as it goes.
      const ends = [j.min ?? j.least?.value, j.max ?? j.most?.value];
      const cap = cross(along(slot, a.slot.axis, 0), x);
      if (typeof ends[0] === 'number' && typeof ends[1] === 'number') {
        const tips = ends.map((e) => go(o, x, e));
        out.push({ ...mine, lines: [tips, ...tips.map((t) => [go(t, cap, -size * 0.018), go(t, cap, size * 0.018)])], bounded: j.min !== null && j.max !== null });
      }
      if (joints.has(j.id)) out.push({ ...mine, part: 'at', dot: go(o, x, joints.get(j.id)), text: picked ? named('joints', j.id) : null });
    } else if (j.type === 'prismatic') {
      const base = on(a.base);
      if (!base) continue;
      const o = along(base, a.base.origin);
      const d = along(base, a.base.axis, 0);
      const ends = [j.min ?? j.least?.value ?? 0, j.max ?? j.most?.value ?? 0];
      const tips = [go(o, d, ends[0]), go(o, d, ends[1])];
      out.push({ ...mine, lines: [tips], arrow: true, bounded: j.min !== null && j.max !== null });
      if (joints.has(j.id)) out.push({ ...mine, part: 'at', dot: go(o, d, joints.get(j.id)), text: picked ? named('joints', j.id) : null });
    } else if (j.type === 'revolute') {
      const base = on(a.base);
      if (!base) continue;
      const o = along(base, a.base.origin);
      const d = along(base, a.base.axis, 0);
      const reach = size * (mine.driver ? 0.3 : 0.2);
      out.push({ ...mine, lines: [[go(o, d, -reach * 0.6), go(o, d, reach)], ring(o, d, size * 0.035)], arrow: true, tag: mine.driver || picked ? { at: go(o, d, reach), text: named('joints', j.id) } : null });
    }
  }
  for (const j of facts.joints) {
    // What leans on something is drawn from the middle of one to that of the other.
    const [a, b] = { cam_roller: ['cam', 'roller'], point_on_plane: ['plane', 'point'] }[j.type] ?? [];
    const [from, to] = a && j.anchors ? [spot(j.anchors[a]), spot(j.anchors[b])] : [];
    if (!from || !to) continue;
    const mine = { kind: j.type, id: j.id, chosen: chosen.has(j.id), text: chosen.has(j.id) ? named('joints', j.id) : null };
    if (j.type === 'cam_roller') out.push({ ...mine, dot: to, lines: [ring(to, along(on(j.anchors.roller), j.anchors.roller.axis, 0), j.radius), [from, to]] });
    else out.push({ ...mine, dot: to });
  }
  for (const c of facts.regions ?? []) {
    const m = on(c);
    if (!m) continue;
    const o = along(m, c.origin);
    const d = along(m, c.axis, 0);
    const u = beside(d);
    const v = cross(d, u);
    const ends = [c.from, c.to].map((e) => go(o, d, e));
    const sides = [[u, 1], [u, -1], [v, 1], [v, -1]].map(([w, way]) => ends.map((e) => go(e, w, way * c.radius)));
    out.push({ kind: 'contact', id: c.id, chosen: chosen.has(`contact ${c.id}`), lines: [...ends.map((e) => ring(e, d, c.radius)), ...sides] });
  }
  for (const p of pose?.probes ?? []) {
    out.push({ kind: 'probe', id: p.id, chosen: chosen.has(`probe ${p.id}`), dot: p.world, text: named('probes', p.id) });
  }
  return out;
}

/** The edges of a box, for where two parts share room. */
export function edges([from, to]) {
  const corner = (c) => [0, 1, 2].map((i) => ((c >> i) & 1 ? to : from)[i]);
  const lines = [];
  for (let c = 0; c < 8; c += 1) for (const bit of [1, 2, 4]) if (!(c & bit)) lines.push([corner(c), corner(c | bit)]);
  return { kind: 'clash', id: null, lines };
}

/** Under this height of the picture only what is chosen is named: more names would cover it. */
const LOW = 300;

/** Lays `all`, what `marks` made, over the picture `stage`: every line on a ground of its own, so
 * that it is seen on parts of any colour, and the names beside what they name, none on another.
 * Of the `spots` that are named besides, those of parts find their place among them. */
export function overlay(stage, all, spots = []) {
  const at = (p) => stage.project(p);
  const root = s('svg', { class: 'joints', width: stage.w, height: stage.h });
  const tags = [];
  const taken = [];
  const named = (m) => m.chosen || stage.h >= LOW;
  for (const spot of spots) {
    const [x, y] = at(spot.at);
    if (spot.part) tags.push({ x, y, text: spot.text, kind: 'part', chosen: false });
    else {
      const wide = 1.1 * wideOf(stage, spot.text) + 8;
      taken.push({ x: x - wide / 2, y: y - (spot.up ?? 0) - 11, wide });
    }
  }
  for (const m of all.filter((x) => x.kind === 'path')) {
    const d = m.points.map(at).map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('');
    root.append(s('path', { class: `trace ${m.look}`, d }));
  }
  for (const m of all.filter((x) => x.kind !== 'path')) {
    const g = s('g', { class: `joint is-${m.kind}${m.chosen ? ' is-chosen' : ''}${m.driver ? ' is-driver' : ''}${m.bounded === false ? ' is-open' : ''}`, 'data-joint': m.id });
    for (const [k, line] of (m.lines ?? []).entries()) {
      const px = line.map(at);
      const d = px.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('');
      const own = k === 0 ? 'way' : 'edge';
      g.append(s('path', { class: 'ground', d }), s('path', { class: own, d }));
      if (k === 0 && m.arrow) {
        const [[x0, y0], [x1, y1]] = px;
        const n = Math.hypot(x1 - x0, y1 - y0);
        // Seen along its own way it has no head to show.
        if (n > 14) {
          const [ux, uy] = [(x1 - x0) / n, (y1 - y0) / n];
          const tip = `M${(x1 + ux * 5).toFixed(1)} ${(y1 + uy * 5).toFixed(1)}L${(x1 - ux * 7 - uy * 4.5).toFixed(1)} ${(y1 - uy * 7 + ux * 4.5).toFixed(1)}L${(x1 - ux * 7 + uy * 4.5).toFixed(1)} ${(y1 - uy * 7 - ux * 4.5).toFixed(1)}Z`;
          g.append(s('path', { class: 'tip', d: tip }));
        }
      }
    }
    if (m.dot) {
      const [x, y] = at(m.dot);
      g.append(s('circle', { cx: x, cy: y, r: m.kind === 'probe' ? 4.5 : 3.5 }));
      if (m.text && named(m)) tags.push({ x, y, text: m.text, kind: m.kind, chosen: m.chosen });
    }
    if (m.tag && named(m)) {
      const [x, y] = at(m.tag.at);
      tags.push({ x, y, text: m.tag.text, kind: m.kind, chosen: m.chosen });
    }
    root.append(g);
  }
  stage.labels.append(root);
  lay(stage, root, tags, taken);
}

const letters = document.createElement('canvas').getContext('2d');
const widths = new Map();
/** How wide a name stands on the picture, px. */
function wideOf(stage, text) {
  if (!widths.has(text)) {
    letters.font = `700 12px ${getComputedStyle(stage.labels).fontFamily}`;
    widths.set(text, Math.ceil(letters.measureText(text).width) + 8);
  }
  return widths.get(text);
}

/** Puts each name beside its point, further out where another stands there already. */
function lay(stage, root, tags, taken) {
  const [high, gap] = [18, 3];
  for (const t of tags.toSorted((a, b) => a.y - b.y || a.x - b.x)) {
    const wide = wideOf(stage, t.text);
    const tries = [];
    for (let k = 0; k < 12; k += 1) for (const right of [true, false]) tries.push([right ? t.x + 12 : t.x - 12 - wide, t.y - high / 2 + Math.ceil(k / 2) * (k % 2 ? 1 : -1) * (high + gap)]);
    const free = ([x, y]) => x > 2 && y > 2 && x + wide < stage.w - 2 && y + high < stage.h - 2 && !taken.some((o) => x < o.x + o.wide && o.x < x + wide && y < o.y + high + 1 && o.y < y + high + 1);
    const spot = tries.find(free);
    // On a small picture some have no room: what they are called stands in the figures too.
    if (!spot) continue;
    const [x, y] = spot;
    taken.push({ x, y, wide });
    const near = x > t.x ? x : x + wide;
    root.append(s('line', { class: 'leader', x1: t.x, y1: t.y, x2: near, y2: y + high / 2 }));
    const tag = h('span', { class: `tag joint-tag is-${t.kind}${t.kind === 'part' ? ' on' : ''}${t.chosen ? ' is-chosen' : ''}`, text: t.text });
    tag.style.transform = `translate(${x}px, ${y}px)`;
    stage.labels.append(tag);
  }
}
