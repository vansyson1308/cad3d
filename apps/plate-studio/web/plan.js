// The plate from above: the surface the user works on. It draws the holes the server listed and
// the segments the server measured, in screen pixels, so lines keep their weight at any zoom.

import { s } from './dom.js';
import { show } from './number.js';

/** Room round the plate for its sizes, and where the frame is too low to show them. */
const ROOM = { top: 66, right: 26, bottom: 30, left: 66 };
const TIGHT = { top: 24, right: 24, bottom: 24, left: 24 };
const LOW = 280;
const LABEL = 12;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');

const turned = (x, y, deg) =>
  ({ 0: [x, y], 90: [-y, x], 180: [-x, -y], 270: [y, -x] })[deg] ?? [x, y];

/** How much of box `a` lies on `b`, a box or a disc, in px². */
const overlap = (a, b) => {
  if (b.r === undefined) {
    return (
      Math.max(0, Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0)) *
      Math.max(0, Math.min(a.y1, b.y1) - Math.max(a.y0, b.y0))
    );
  }
  const dx = Math.max(a.x0 - b.x, 0, b.x - a.x1);
  const dy = Math.max(a.y0 - b.y, 0, b.y - a.y1);
  const deep = b.r - Math.hypot(dx, dy);
  return deep > 0 ? deep * Math.min(2 * b.r, a.x1 - a.x0) : 0;
};

const box = (x0, y0, x1, y1) => ({
  x0: Math.min(x0, x1),
  y0: Math.min(y0, y1),
  x1: Math.max(x0, x1),
  y1: Math.max(y0, y1),
});

const measure = document.createElement('canvas').getContext('2d');
let family = '';
function width(text, size, weight = 400) {
  family ||= getComputedStyle(document.body).fontFamily;
  measure.font = `${weight} ${size}px ${family}`;
  return measure.measureText(text).width;
}

export class Plan extends EventTarget {
  constructor(host) {
    super();
    this.svg = s('svg', {
      class: 'plan',
      tabindex: '0',
      role: 'group',
      'aria-label': 'Mặt bằng tấm nhìn từ trên. Phím mũi tên để dời, dấu cộng và trừ để phóng, số 0 để vừa khung.',
    });
    host.append(this.svg);
    this.view = { x: 0, y: 0, k: 1 };
    this.shown = null;
    // What stays in sight when the frame changes: the whole plate, a finding, or null where the user
    // has moved the drawing by hand.
    this.aim = 'all';
    this.hover = null;
    this.pointers = new Map();
    new ResizeObserver(() => this.resized(host)).observe(host);
    this.listen();
  }

  resized(host) {
    const { clientWidth: w, clientHeight: h } = host;
    if (w === 0 || h === 0) return;
    this.w = w;
    this.h = h;
    this.svg.setAttribute('viewBox', `0 0 ${w} ${h}`);
    if (this.aim === 'all') this.fit(false);
    else if (this.aim) this.zoomTo(this.aim, false);
    else this.draw();
  }

  say(type, detail) {
    this.dispatchEvent(new CustomEvent(type, { detail }));
  }

  /**
   * What to draw. `spec`, `holes` and `findings` are of one review; `chosen` is a finding or null,
   * `pointed` the holes to point out, `ghost` the older plate, `preview` a candidate's holes.
   */
  show(what) {
    const first = !this.shown;
    const size = (o) => o && [o.spec.plate.width, o.spec.plate.height].join();
    const grown = !first && size(what) !== size(this.shown);
    const chosen = what.chosen?.key;
    const moved = chosen !== this.shown?.chosen?.key;
    const previewed = what.preview?.id !== this.shown?.preview?.id;
    this.shown = what;
    if (first || (grown && this.aim === 'all')) this.fit(false);
    // A candidate is judged whole, and so is the draft one comes back to.
    else if (previewed) this.fit();
    else if (moved && what.chosen) this.zoomTo(what.chosen);
    else this.draw();
  }

  // The view: `k` px a mm, with (x, y) in mm at the middle.

  at(x, y) {
    return [this.w / 2 + (x - this.view.x) * this.view.k, this.h / 2 - (y - this.view.y) * this.view.k];
  }

  back(px, py) {
    return [this.view.x + (px - this.w / 2) / this.view.k, this.view.y - (py - this.h / 2) / this.view.k];
  }

  /** The extent of the plate and of any hole past its edge. */
  extent() {
    const { spec, holes, preview } = this.shown;
    const plate = preview?.spec.plate ?? spec.plate;
    let x = plate.width / 2;
    let y = plate.height / 2;
    for (const h of preview?.holes ?? holes) {
      x = Math.max(x, Math.abs(h.x) + h.d / 2);
      y = Math.max(y, Math.abs(h.y) + h.d / 2);
    }
    return [x, y];
  }

  fit(smooth = true) {
    if (!this.shown || !this.w) return;
    const [x, y] = this.extent();
    const r = this.h < LOW ? TIGHT : ROOM;
    const k = Math.max(
      0.02,
      Math.min((this.w - r.left - r.right) / (2 * x), (this.h - r.top - r.bottom) / (2 * y)),
    );
    this.aim = 'all';
    this.go({ x: (r.right - r.left) / 2 / k, y: (r.top - r.bottom) / 2 / k, k }, smooth);
  }

  /** Brings a finding's two holes, or its hole and edge, to the middle. */
  zoomTo(f, smooth = true) {
    const holes = this.shown.holes.filter((h) => f.holes.includes(h.id));
    if (holes.length === 0 || f.holes.length > 2) {
      this.draw();
      return;
    }
    const b = { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity };
    const add = (x, y, r) => {
      b.x0 = Math.min(b.x0, x - r);
      b.y0 = Math.min(b.y0, y - r);
      b.x1 = Math.max(b.x1, x + r);
      b.y1 = Math.max(b.y1, y + r);
    };
    for (const h of holes) add(h.x, h.y, h.d / 2);
    for (const p of f.segment ?? []) add(p.x, p.y, 0);
    const k = Math.min((this.w * 0.5) / (b.x1 - b.x0), (this.h * 0.5) / (b.y1 - b.y0), 60);
    this.aim = f;
    this.go({ x: (b.x0 + b.x1) / 2, y: (b.y0 + b.y1) / 2, k }, smooth);
  }

  go(to, smooth) {
    cancelAnimationFrame(this.frame);
    if (!smooth || reduced.matches || !this.w) {
      this.view = to;
      this.draw();
      return;
    }
    // What is chosen shows at once; only the way there takes its time.
    this.draw();
    const from = { ...this.view };
    const t0 = performance.now();
    const step = (now) => {
      const t = Math.min(1, (now - t0) / 260);
      const e = 1 - (1 - t) ** 3;
      const k = from.k * (to.k / from.k) ** e;
      this.view = { x: from.x + (to.x - from.x) * e, y: from.y + (to.y - from.y) * e, k };
      if (t === 1) this.view = to;
      this.draw();
      if (t < 1) this.frame = requestAnimationFrame(step);
    };
    this.frame = requestAnimationFrame(step);
  }

  zoom(by, px = this.w / 2, py = this.h / 2) {
    cancelAnimationFrame(this.frame);
    const [mx, my] = this.back(px, py);
    const k = Math.min(400, Math.max(0.05, this.view.k * by));
    this.view = { k, x: mx - (px - this.w / 2) / k, y: my + (py - this.h / 2) / k };
    this.aim = null;
    this.draw();
  }

  pan(dx, dy) {
    cancelAnimationFrame(this.frame);
    this.view = { ...this.view, x: this.view.x - dx / this.view.k, y: this.view.y + dy / this.view.k };
    this.aim = null;
    this.draw();
  }

  listen() {
    const { svg, pointers } = this;
    const local = (e) => {
      const r = svg.getBoundingClientRect();
      return [e.clientX - r.left, e.clientY - r.top];
    };
    svg.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        this.zoom(Math.exp(-e.deltaY * (e.deltaMode === 1 ? 0.05 : 0.0016)), ...local(e));
      },
      { passive: false },
    );
    svg.addEventListener('pointerdown', (e) => {
      if (e.button > 1) return;
      pointers.set(e.pointerId, local(e));
      this.travel = 0;
      this.pressed = e.target.closest?.('[data-hole], [data-finding], [data-path]') ?? null;
    });
    svg.addEventListener('pointermove', (e) => {
      const was = pointers.get(e.pointerId);
      if (!was) return;
      const now = local(e);
      const [dx, dy] = [now[0] - was[0], now[1] - was[1]];
      if (pointers.size === 2) {
        const other = [...pointers].find(([id]) => id !== e.pointerId)[1];
        const span = (p) => Math.hypot(p[0] - other[0], p[1] - other[1]);
        pointers.set(e.pointerId, now);
        this.travel += 10;
        if (span(was) > 1 && span(now) > 1) {
          this.zoom(span(now) / span(was), (now[0] + other[0]) / 2, (now[1] + other[1]) / 2);
        }
        return;
      }
      this.travel += Math.hypot(dx, dy);
      // A hand that shakes on a click does not move the drawing.
      if (this.travel < 4) return;
      if (!svg.hasPointerCapture(e.pointerId)) svg.setPointerCapture(e.pointerId);
      svg.classList.add('moving');
      pointers.set(e.pointerId, now);
      this.pan(dx, dy);
    });
    const up = (e) => {
      if (!pointers.delete(e.pointerId)) return;
      svg.classList.remove('moving');
      if (e.type === 'pointerup' && this.travel < 4) this.press(this.pressed);
    };
    svg.addEventListener('pointerup', up);
    svg.addEventListener('pointercancel', up);
    svg.addEventListener('pointerover', (e) => {
      const id = e.target.closest?.('[data-hole]')?.dataset.hole ?? null;
      if (id !== this.hover) this.say('hover', id);
    });
    svg.addEventListener('pointerleave', () => this.say('hover', null));
    svg.addEventListener('keydown', (e) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const step = e.shiftKey ? 120 : 40;
      const act = {
        ArrowLeft: () => this.pan(step, 0),
        ArrowRight: () => this.pan(-step, 0),
        ArrowUp: () => this.pan(0, step),
        ArrowDown: () => this.pan(0, -step),
        '+': () => this.zoom(1.25),
        '=': () => this.zoom(1.25),
        '-': () => this.zoom(0.8),
        0: () => this.fit(),
        Escape: () => this.say('choose', null),
      }[e.key];
      const on = e.target.closest('[data-hole], [data-finding], [data-path]');
      if (act) {
        e.preventDefault();
        act();
      } else if (on && (e.key === 'Enter' || e.key === ' ')) {
        e.preventDefault();
        this.press(on);
      }
    });
  }

  press(on) {
    if (on?.dataset.path) this.say('field', on.dataset.path);
    else this.say('choose', on?.dataset.hole ?? on?.dataset.finding ?? null);
  }

  // Drawing.

  draw() {
    if (!this.shown || !this.w) return;
    const focused = this.svg.contains(document.activeElement) ? document.activeElement.dataset.key : null;
    const { spec, holes, ghost, preview, chosen } = this.shown;
    const plate = preview?.spec.plate ?? spec.plate;
    const own = preview ? preview.spec : spec;
    const live = preview?.holes ?? holes;
    /** Where text must not go. */
    this.taken = [];
    const layers = [];
    layers.push(this.sheet(plate));
    if (ghost) layers.push(this.ghost(ghost, live, plate));
    layers.push(this.axes(plate));
    layers.push(this.outlines(own));
    if (this.h >= LOW && (!chosen || this.aim === 'all')) layers.push(this.dims(own));
    layers.push(this.holes(live, chosen));
    layers.push(preview ? this.tightest(preview) : this.gaps(chosen));
    layers.push(this.names(live));
    this.svg.replaceChildren(...layers.flat().filter(Boolean));
    this.svg.classList.toggle('previewing', Boolean(preview));
    if (focused) this.svg.querySelector(`[data-key="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
    this.say('drawn', this.view.k);
  }

  sheet(p) {
    const [x, y] = this.at(-p.width / 2, p.height / 2);
    const [w, h] = [p.width * this.view.k, p.height * this.view.k];
    this.taken.push(box(x - 2, y, x + 2, y + h), box(x + w - 2, y, x + w + 2, y + h));
    this.taken.push(box(x, y - 2, x + w, y + 2), box(x, y + h - 2, x + w, y + h + 2));
    return s('rect', { class: 'sheet', x, y, width: w, height: h });
  }

  /** The older plate: its outline if it differs, and the holes that have moved since. */
  ghost(g, live, plate) {
    const out = s('g', { class: 'ghost', 'aria-hidden': 'true' });
    if (g.plate.width !== plate.width || g.plate.height !== plate.height) {
      const [x, y] = this.at(-g.plate.width / 2, g.plate.height / 2);
      out.append(s('rect', { x, y, width: g.plate.width * this.view.k, height: g.plate.height * this.view.k }));
    }
    for (const old of g.holes) {
      const now = live.find((h) => h.id === old.id);
      if (now && now.x === old.x && now.y === old.y && now.d === old.d) continue;
      const [x, y] = this.at(old.x, old.y);
      const r = (old.d / 2) * this.view.k;
      out.append(s('circle', { cx: x, cy: y, r }));
      this.taken.push({ x, y, r });
      if (!now) continue;
      // From the old centre to the new rim, where there is room for an arrow.
      const [nx, ny] = this.at(now.x, now.y);
      const d = Math.hypot(nx - x, ny - y);
      const reach = d - (now.d / 2) * this.view.k - 3;
      if (reach > 14) out.append(this.arrow([x, y], [x + ((nx - x) / d) * reach, y + ((ny - y) / d) * reach], 'move'));
    }
    return out;
  }

  arrow([x0, y0], [x1, y1], kind, size = 6) {
    const d = Math.hypot(x1 - x0, y1 - y0) || 1;
    const [ux, uy] = [(x1 - x0) / d, (y1 - y0) / d];
    const [bx, by] = [x1 - ux * size, y1 - uy * size];
    const w = size * 0.42;
    return s(
      'g',
      { class: `arrow ${kind}` },
      s('line', { x1: x0, y1: y0, x2: bx, y2: by }),
      s('path', { d: `M${x1} ${y1}L${bx - uy * w} ${by + ux * w}L${bx + uy * w} ${by - ux * w}z` }),
    );
  }

  axes(p) {
    const [cx, cy] = this.at(0, 0);
    const [x0, y0] = this.at(-p.width / 2, p.height / 2);
    const [x1, y1] = this.at(p.width / 2, -p.height / 2);
    const arm = Math.max(18, Math.min(44, p.width * this.view.k * 0.14));
    this.taken.push(box(cx - 5, cy - arm - 16, cx + 18, cy + 5), box(cx - 5, cy - 5, cx + arm + 20, cy + 16));
    this.taken.push(box(x0, cy - 1, x1, cy + 1), box(cx - 1, y0, cx + 1, y1));
    return s(
      'g',
      { class: 'axes', 'aria-hidden': 'true' },
      s('line', { class: 'chain', x1: x0 - 8, y1: cy, x2: x1 + 8, y2: cy }),
      s('line', { class: 'chain', x1: cx, y1: y0 - 8, x2: cx, y2: y1 + 8 }),
      this.arrow([cx, cy], [cx + arm, cy], 'axis'),
      this.arrow([cx, cy], [cx, cy - arm], 'axis'),
      s('circle', { class: 'origin', cx, cy, r: 3 }),
      s('text', { x: cx + arm + 4, y: cy + 14, text: '+X' }),
      s('text', { x: cx + 6, y: cy - arm - 4, text: '+Y' }),
    );
  }

  corners(p) {
    return [
      [1, 1],
      [-1, 1],
      [-1, -1],
      [1, -1],
    ].map(([sx, sy]) => {
      const [x, y] = turned((sx * p.pitchX) / 2, (sy * p.pitchY) / 2, p.rotation);
      return this.at(x + p.centerX, y + p.centerY);
    });
  }

  /** Each pattern's centre lines, and the way device B faces. */
  outlines(spec) {
    const ring = (p, kind) => s('path', { class: `ring ${kind}`, d: `M${this.corners(p).map((c) => c.join(' ')).join('L')}z` });
    const b = spec.b;
    for (const p of [spec.a, b]) {
      const c = this.corners(p);
      c.forEach((from, i) => {
        const to = c[(i + 1) % 4];
        this.taken.push(box(from[0] - 1, from[1] - 1, to[0] + 1, to[1] + 1));
      });
    }
    const [ux, uy] = turned(1, 0, b.rotation);
    const [ex, ey] = turned(b.pitchX / 2, 0, b.rotation);
    const from = this.at(ex + b.centerX, ey + b.centerY);
    const len = 22;
    const tip = [from[0] + ux * len, from[1] - uy * len];
    const text = 'Hướng B';
    const w = width(text, LABEL, 600);
    // Beside the arrow, on the plate's inner side of it.
    const x = Math.abs(ux) > 0.5 ? (ux > 0 ? from[0] - w - 8 : from[0] + 8) : from[0] + 9;
    const y = Math.abs(ux) > 0.5 ? from[1] - 8 : from[1] + (uy > 0 ? 16 : -8);
    this.taken.push(box(x - 2, y - 11, x + w + 2, y + 3), box(from[0] - 4, from[1] - 4, tip[0] + 4, tip[1] + 4));
    return s(
      'g',
      { class: 'outlines', 'aria-hidden': 'true' },
      ring(spec.a, 'of-a'),
      ring(b, 'of-b'),
      this.arrow(from, tip, 'facing', 9),
      this.view.k * Math.min(b.pitchX, b.pitchY) > 70 && s('text', { class: 'facing', x, y, text }),
    );
  }

  /** Sizes one can press to change: overall and the two pitches of each pattern. */
  dims(spec) {
    const out = s('g', { class: 'dims' });
    const { plate, a, b } = spec;
    const [x0, y0] = this.at(-plate.width / 2, plate.height / 2);
    const [x1, y1] = this.at(plate.width / 2, -plate.height / 2);
    const add = (kind, path, value, p, q, line, label) => {
      const flat = p[1] === q[1];
      const span = Math.abs(flat ? q[0] - p[0] : q[1] - p[1]);
      const w = width(value, LABEL, 600);
      if (span < w + 26) return;
      const g = s('g', {
        class: `dim ${kind}`,
        role: 'button',
        tabindex: '0',
        'data-path': path,
        'data-key': `dim:${path}`,
        'aria-label': `${label} ${value} mm. Nhấn để sửa.`,
      });
      const mid = flat ? [(p[0] + q[0]) / 2, line] : [line, (p[1] + q[1]) / 2];
      const [m, n] = flat
        ? [[p[0], line], [q[0], line]]
        : [[line, p[1]], [line, q[1]]];
      const past = flat ? Math.sign(line - p[1]) * 4 : Math.sign(line - p[0]) * 4;
      for (const [from, to] of [[p, m], [q, n]]) {
        g.append(
          s('line', {
            class: 'reach',
            x1: from[0] + (flat ? 0 : past),
            y1: from[1] + (flat ? past : 0),
            x2: to[0] + (flat ? 0 : past),
            y2: to[1] + (flat ? past : 0),
          }),
        );
      }
      g.append(this.arrow(mid, m, 'end'), this.arrow(mid, n, 'end'));
      this.taken.push(box(m[0] - 2, m[1] - 2, n[0] + 2, n[1] + 2));
      const bw = w + 12;
      const tag = flat ? box(mid[0] - bw / 2, mid[1] - 9, mid[0] + bw / 2, mid[1] + 9) : box(mid[0] - 9, mid[1] - bw / 2, mid[0] + 9, mid[1] + bw / 2);
      g.append(
        s('rect', { class: 'tag', x: tag.x0, y: tag.y0, width: tag.x1 - tag.x0, height: tag.y1 - tag.y0, rx: 2 }),
        s('text', {
          x: mid[0],
          y: mid[1],
          'text-anchor': 'middle',
          'dominant-baseline': 'central',
          transform: flat ? null : `rotate(-90 ${mid[0]} ${mid[1]})`,
          text: value,
        }),
      );
      this.taken.push(tag);
      out.append(g);
    };
    const pitch = (n, p, name, off) => {
      const cs = this.corners(p);
      const xs = cs.map((c) => c[0]);
      const ys = cs.map((c) => c[1]);
      const [l, r, t, m] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      const across = p.rotation % 180 === 0 ? ['pitchX', 'pitchY'] : ['pitchY', 'pitchX'];
      const words = { pitchX: 'Bước X của', pitchY: 'Bước Y của' };
      add(`of-${n}`, `${n}.${across[0]}`, `${name} ${show(p[across[0]])}`, [l, t], [r, t], Math.min(y0, t) - off, `${words[across[0]]} ${name}`);
      add(`of-${n}`, `${n}.${across[1]}`, `${name} ${show(p[across[1]])}`, [l, t], [l, m], Math.min(x0, l) - off, `${words[across[1]]} ${name}`);
    };
    pitch('b', b, 'B', 14);
    pitch('a', a, 'A', 33);
    add('overall', 'plate.width', show(plate.width), [x0, y0], [x1, y0], y0 - 52, 'Chiều rộng phôi');
    add('overall', 'plate.height', show(plate.height), [x0, y0], [x0, y1], x0 - 52, 'Chiều cao phôi');
    return out;
  }

  holes(live, chosen) {
    const { pointed } = this.shown;
    return live.map((h) => {
      const [x, y] = this.at(h.x, h.y);
      const r = (h.d / 2) * this.view.k;
      const on = pointed.includes(h.id);
      const arm = r + Math.min(6, Math.max(3, r * 0.3));
      this.taken.push({ x, y, r: r + 2 });
      return s(
        'g',
        {
          class: `hole of-${h.cluster.toLowerCase()}${on ? ' on' : ''}${this.hover === h.id ? ' hover' : ''}${chosen && !on ? ' off' : ''}`,
          role: 'button',
          tabindex: '0',
          'data-hole': h.id,
          'data-key': `hole:${h.id}`,
          'aria-pressed': String(on),
          'aria-label': `Lỗ ${h.id}, X ${show(h.x)}, Y ${show(h.y)}, đường kính ${show(h.d)} mm`,
        },
        on && s('circle', { class: 'halo', cx: x, cy: y, r: r + 5 }),
        s('circle', { class: 'reach', cx: x, cy: y, r: Math.max(r, 14) }),
        s('circle', { class: 'rim', cx: x, cy: y, r }),
        // B wears a second ring, so the two are told apart without colour.
        h.cluster === 'B' && s('circle', { class: 'second', cx: x, cy: y, r: Math.max(0, r - Math.min(3.5, r * 0.3)) }),
        s('path', { class: 'cross', d: `M${x - arm} ${y}H${x + arm}M${x} ${y - arm}V${y + arm}` }),
      );
    });
  }

  /** Where a candidate has the least material over its rule. */
  tightest({ tightest: t }) {
    if (!t?.segment) return null;
    const [p, q] = t.segment.map((c) => this.at(c.x, c.y));
    const d = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
    return s(
      'g',
      { class: 'gap fits' },
      s('line', { class: 'bar', x1: p[0], y1: p[1], x2: q[0], y2: q[1] }),
      this.callout([(p[0] + q[0]) / 2, (p[1] + q[1]) / 2], [(q[1] - p[1]) / d, (p[0] - q[0]) / d], `${t.shown} mm`),
    );
  }

  /** The material left where it is too little, as the server measured it. */
  gaps(chosen) {
    const out = s('g', { class: 'gaps' });
    const { findings } = this.shown;
    for (const f of findings) {
      const mine = f.key === chosen?.key;
      if (!mine && !['geometry', 'rule'].includes(f.severity)) continue;
      if (!f.segment && !f.sameCenter) continue;
      const g = s('g', { class: `gap ${f.severity}${mine ? ' on' : ''}${chosen && !mine ? ' off' : ''}`, 'data-finding': f.key });
      if (f.sameCenter) {
        const [x, y] = this.at(f.sameCenter.x, f.sameCenter.y);
        g.append(s('path', { class: 'same', d: `M${x} ${y - 11}L${x + 11} ${y}L${x} ${y + 11}L${x - 11} ${y}z` }));
        if (mine) g.append(this.callout([x, y], [0, -1], 'Trùng tâm'));
        out.append(g);
        continue;
      }
      const [p, q] = f.segment.map((c) => this.at(c.x, c.y));
      const d = Math.hypot(q[0] - p[0], q[1] - p[1]);
      const [ux, uy] = d > 0.01 ? [(q[0] - p[0]) / d, (q[1] - p[1]) / d] : [1, 0];
      const bar = mine ? 9 : 4;
      const tick = ([x, y]) => `M${x - uy * bar} ${y + ux * bar}L${x + uy * bar} ${y - ux * bar}`;
      g.append(
        s('line', { class: 'reach', x1: p[0], y1: p[1], x2: q[0], y2: q[1] }),
        s('line', { class: 'bar', x1: p[0], y1: p[1], x2: q[0], y2: q[1] }),
        s('path', { class: 'tick', d: tick(p) + tick(q) }),
      );
      const mid = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
      this.taken.push(box(p[0] - 5, p[1] - 5, q[0] + 5, q[1] + 5));
      if (mine) g.append(this.callout(mid, [uy, -ux], `${f.shown.value} mm`));
      out.append(g);
    }
    return out;
  }

  /** The measured value on a leader, clear of what is measured. */
  callout([x, y], [dx, dy], text) {
    const w = width(text, 15, 700) + 16;
    let best = null;
    for (const away of [30, 46, 66, 90, 120, 160]) {
      for (const sign of [1, -1]) {
        const [cx, cy] = [x + dx * sign * (away + w / 3), y + dy * sign * (away + 12)];
        const b = box(cx - w / 2, cy - 13, cx + w / 2, cy + 13);
        const pad = box(b.x0 - 6, b.y0 - 6, b.x1 + 6, b.y1 + 6);
        const past = b.x0 < 4 || b.y0 < 4 || b.x1 > this.w - 4 || b.y1 > this.h - 4;
        const cost = this.taken.reduce((n, t) => n + overlap(pad, t), 0) + (past ? 1e5 : 0) + away;
        if (!best || cost < best.cost) best = { cost, cx, cy, at: b };
      }
    }
    const { cx, cy, at } = best;
    this.taken.push(at);
    return s(
      'g',
      { class: 'callout' },
      s('line', { x1: x, y1: y, x2: cx, y2: cy }),
      s('rect', { x: at.x0, y: at.y0, width: w, height: 26, rx: 3 }),
      s('text', { x: cx, y: cy, 'text-anchor': 'middle', 'dominant-baseline': 'central', text }),
    );
  }

  /** Holes' names: more is written as there is more room, and nothing is written over the rest. */
  names(live) {
    const { pointed } = this.shown;
    const out = s('g', { class: 'names', 'aria-hidden': 'true' });
    const order = [...live].sort((a, b) => pointed.includes(b.id) - pointed.includes(a.id));
    for (const h of order) {
      const [x, y] = this.at(h.x, h.y);
      if (x < -60 || y < -60 || x > this.w + 60 || y > this.h + 60) continue;
      const r = (h.d / 2) * this.view.k;
      const on = pointed.includes(h.id) || this.hover === h.id;
      const lines = [h.id];
      if (r > 26 || (on && r > 14)) lines.push(`Ø${show(h.d)}`, `${show(h.x)} ; ${show(h.y)}`);
      const w = Math.max(...lines.map((t, i) => width(t, LABEL, i ? 400 : 700))) + 6;
      const tall = lines.length * 15 + 2;
      let best = null;
      for (const reach of [5, 12, 22]) {
        for (let i = 0; i < 16; i += 1) {
          const t = (i * Math.PI) / 8;
          const [dx, dy] = [Math.cos(t), Math.sin(t)];
          const cx = x + dx * (r + reach) + (dx * w) / 2;
          const cy = y + dy * (r + reach) + (dy * tall) / 2;
          const at = box(cx - w / 2, cy - tall / 2, cx + w / 2, cy + tall / 2);
          const cover = this.taken.reduce((n, o) => n + overlap(at, o), 0);
          const past = Math.max(0, -at.x0, -at.y0, at.x1 - this.w, at.y1 - this.h);
          const cost = cover + past * 200 + reach * 0.5 + (i % 4 === 0 ? 4 : 0);
          if (!best || cost < best.cost) best = { cost, cover, at, cx };
        }
      }
      // Where there is no room a name would only hide the holes. The table has it.
      if (!on && best.cover > w * 3) continue;
      this.taken.push(best.at);
      const g = s('text', { class: `name of-${h.cluster.toLowerCase()}${on ? ' on' : ''}`, 'text-anchor': 'middle' });
      lines.forEach((t, i) => g.append(s('tspan', { x: best.cx, y: best.at.y0 + 13 + i * 15, class: i ? 'more' : 'id', text: t })));
      out.append(g);
    }
    return out;
  }
}
