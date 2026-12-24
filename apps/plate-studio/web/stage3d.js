// A picture of solids drawn with WebGL from the kernel's own meshes: the camera, the ways to turn it,
// and what every such picture has. What is drawn, and in which colours, is for those that build on it.
// Nothing here is modelled by hand: without a mesh from the server there is nothing to show.

import { h, s } from './dom.js';

/** The kernel's GLB: triangles that know their face, and the edges between faces. */
export function readGlb(bytes) {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (dv.getUint32(0, true) !== 0x46546c67) throw new Error('not a GLB');
  const size = dv.getUint32(12, true);
  const doc = JSON.parse(new TextDecoder().decode(bytes.subarray(20, 20 + size)));
  const bin = bytes.slice(20 + size + 8).buffer;
  const read = (i) => {
    const a = doc.accessors[i];
    const v = doc.bufferViews[a.bufferView];
    const parts = { SCALAR: 1, VEC2: 2, VEC3: 3 }[a.type];
    const Kind = { 5126: Float32Array, 5125: Uint32Array, 5123: Uint16Array }[a.componentType];
    if (v.byteStride && v.byteStride !== parts * Kind.BYTES_PER_ELEMENT) throw new Error('interleaved GLB');
    return new Kind(bin, (v.byteOffset ?? 0) + (a.byteOffset ?? 0), a.count * parts);
  };
  const out = { lines: [] };
  for (const mesh of doc.meshes) {
    for (const p of mesh.primitives) {
      if ((p.mode ?? 4) === 4) {
        out.at = read(p.attributes.POSITION);
        out.normal = read(p.attributes.NORMAL);
        out.face = read(p.attributes._FACE);
        out.index = read(p.indices);
      } else if (p.mode === 1 && p.extras?.lines !== 'seams') {
        out.lines.push({ at: read(p.attributes.POSITION), index: read(p.indices) });
      }
    }
  }
  return out;
}

/** Edges as thin quads, for lines of even weight on every screen. */
export function strips(lines) {
  const [a, b, side, quads, mids] = [[], [], [], [], []];
  for (const l of lines) {
    for (let i = 0; i < l.index.length; i += 2) {
      const p = l.at.subarray(3 * l.index[i], 3 * l.index[i] + 3);
      const q = l.at.subarray(3 * l.index[i + 1], 3 * l.index[i + 1] + 3);
      const n = side.length / 2;
      for (const [u, v] of [[0, -1], [0, 1], [1, -1], [1, 1]]) {
        a.push(...p);
        b.push(...q);
        side.push(u, v);
        mids.push([(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]);
      }
      quads.push(n, n + 1, n + 2, n + 2, n + 1, n + 3);
    }
  }
  return { a, b, side, quads, mids };
}

/** Where the eye is: `yaw` about Z, then `pitch` away from straight above. */
const LOOKS = {
  iso: { yaw: -0.62, pitch: 0.98 },
  // Three quarters from above, with what is written on the thing still upright.
  show: { yaw: -0.32, pitch: 0.7 },
  top: { yaw: 0, pitch: 0 },
  front: { yaw: 0, pitch: Math.PI / 2 },
  right: { yaw: Math.PI / 2, pitch: Math.PI / 2 },
};

/**
 * One that builds on it says how large the thing is (`size`), where its middle lies (`middle`), and
 * how to send it to the card (`load`), draw it (`render`), write over it (`write`) and tell what is
 * under a point (`pick`). `shown` is what it shows, or null.
 */
export class Stage3d extends EventTarget {
  constructor(host, label) {
    super();
    this.host = host;
    this.canvas = h('canvas', {
      class: 'solid',
      tabindex: '0',
      role: 'img',
      'aria-label': `${label} Phím mũi tên để xoay, dấu cộng và trừ để phóng, số 0 để vừa khung.`,
    });
    this.labels = h('div', { class: 'solid-labels', 'aria-hidden': 'true' });
    this.triad = s('svg', { class: 'triad', viewBox: '-40 -40 80 80', 'aria-hidden': 'true' });
    host.append(this.canvas, this.labels, this.triad);
    this.cam = { ...LOOKS.iso, zoom: 1, x: 0, y: 0 };
    this.error = null;
    this.shown = null;
    try {
      this.open();
    } catch (e) {
      this.fail(e.message);
    }
    this.canvas.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      this.fail('Trình duyệt đã ngắt phần vẽ 3D.');
    });
    this.canvas.addEventListener('webglcontextrestored', () => {
      try {
        this.open();
        this.error = null;
        if (this.shown) this.load();
        this.dispatchEvent(new Event('state'));
        this.draw();
      } catch (e) {
        this.fail(e.message);
      }
    });
    new ResizeObserver(() => this.draw()).observe(host);
    this.listen();
  }

  fail(why) {
    this.error = why;
    this.dispatchEvent(new Event('state'));
  }

  open() {
    const gl = this.canvas.getContext('webgl2', { antialias: true, stencil: true });
    if (!gl) throw new Error('Trình duyệt này không bật WebGL 2.');
    this.gl = gl;
    this.start();
  }

  program(vs, fs) {
    const { gl } = this;
    const p = gl.createProgram();
    for (const [type, text] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, text);
      gl.compileShader(sh);
      gl.attachShader(p, sh);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      throw new Error(`Trình duyệt không chạy được phần vẽ 3D: ${gl.getProgramInfoLog(p) ?? ''}`);
    }
    return p;
  }

  buffer(kind, data) {
    const { gl } = this;
    const b = gl.createBuffer();
    gl.bindBuffer(kind, b);
    gl.bufferData(kind, data, gl.STATIC_DRAW);
    return b;
  }

  /** Has the buffer now bound feed the input `name` of program `p`. */
  attribute(p, name, parts) {
    const { gl } = this;
    const at = gl.getAttribLocation(p, name);
    gl.enableVertexAttribArray(at);
    gl.vertexAttribPointer(at, parts, gl.FLOAT, false, 0, 0);
  }

  clear() {
    this.shown = null;
    this.draw();
  }

  // Lengths stay true to scale across the picture.

  basis() {
    const { yaw, pitch } = this.cam;
    const [c, n] = [Math.cos(yaw), Math.sin(yaw)];
    const [cp, sp] = [Math.cos(pitch), Math.sin(pitch)];
    return { right: [c, n, 0], up: [-n * cp, c * cp, sp], out: [n * sp, -c * sp, cp] };
  }

  fit() {
    if (!this.shown) return;
    Object.assign(this.cam, { zoom: 1, x: 0, y: 0 });
    this.draw();
  }

  look(name) {
    Object.assign(this.cam, LOOKS[name], { zoom: 1, x: 0, y: 0 });
    this.draw();
  }

  /** Puts the eye where it was: `cam` as this one's own was then. */
  see(cam) {
    Object.assign(this.cam, cam);
    this.draw();
  }

  /** Px a mm at zoom 1: the thing as now turned just fits. */
  scale() {
    const [w, l, t] = this.size();
    const { right, up } = this.basis();
    const span = (v) => Math.abs(v[0]) * w + Math.abs(v[1]) * l + Math.abs(v[2]) * t;
    return Math.min((this.w - 72) / span(right), (this.h - 96) / span(up)) * this.cam.zoom;
  }

  /** (x, y) in px from the corner and the depth towards the eye, for a point in mm. */
  project(at) {
    const { right, up, out } = this.basis();
    const mid = this.middle();
    const p = at.map((v, i) => v - mid[i]);
    const dot = (v) => v[0] * p[0] + v[1] * p[1] + v[2] * p[2];
    const k = this.scale();
    return [this.w / 2 + this.cam.x + dot(right) * k, this.h / 2 + this.cam.y - dot(up) * k, dot(out)];
  }

  /** The point in the plane through the middle that is seen at (px, py). */
  under(px, py) {
    const { right, up } = this.basis();
    const mid = this.middle();
    const k = this.scale();
    const [a, b] = [(px - this.w / 2 - this.cam.x) / k, -(py - this.h / 2 - this.cam.y) / k];
    return mid.map((m, i) => m + right[i] * a + up[i] * b);
  }

  draw() {
    const { gl, canvas, host } = this;
    if (this.error || host.clientWidth === 0) return;
    this.w = host.clientWidth;
    this.h = host.clientHeight;
    const dpr = Math.min(3, devicePixelRatio || 1);
    const [pw, ph] = [Math.round(this.w * dpr), Math.round(this.h * dpr)];
    if (canvas.width !== pw || canvas.height !== ph) {
      canvas.width = pw;
      canvas.height = ph;
    }
    gl.viewport(0, 0, pw, ph);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    this.labels.replaceChildren();
    this.triad.replaceChildren();
    if (!this.shown || !this.held) return;
    gl.enable(gl.DEPTH_TEST);
    const { right, up, out } = this.basis();
    const k = this.scale();
    const deep = Math.hypot(...this.size()) + 1;
    const [sx, sy, sz] = [(2 * k) / this.w, (2 * k) / this.h, -1 / deep];
    const mid = this.middle();
    const dot = (v) => v[0] * mid[0] + v[1] * mid[1] + v[2] * mid[2];
    const view = new Float32Array([
      right[0] * sx, up[0] * sy, out[0] * sz, 0,
      right[1] * sx, up[1] * sy, out[1] * sz, 0,
      right[2] * sx, up[2] * sy, out[2] * sz, 0,
      (2 * this.cam.x) / this.w - dot(right) * sx, (-2 * this.cam.y) / this.h - dot(up) * sy, -dot(out) * sz, 1,
    ]);
    const turn = new Float32Array([right[0], up[0], out[0], right[1], up[1], out[1], right[2], up[2], out[2]]);
    this.render({ view, turn, out });
    gl.bindVertexArray(null);
    this.write();
    this.axes();
  }

  axes() {
    const { right, up } = this.basis();
    for (const [name, v] of [['X', [1, 0, 0]], ['Y', [0, 1, 0]], ['Z', [0, 0, 1]]]) {
      const dot = (b) => b[0] * v[0] + b[1] * v[1] + b[2] * v[2];
      const [x, y] = [dot(right) * 24, -dot(up) * 24];
      if (Math.hypot(x, y) < 3) continue;
      const n = Math.hypot(x, y);
      this.triad.append(
        s('line', { x1: 0, y1: 0, x2: x, y2: y }),
        s('text', { x: x + (x / n) * 9, y: y + (y / n) * 9, 'text-anchor': 'middle', 'dominant-baseline': 'central', text: name }),
      );
    }
  }

  /** A line over the picture between two points in mm, with `text` at its middle. */
  measured(ends, text, lift = 34) {
    const [p, q] = ends.map((e) => this.project(e));
    const line = s('svg', { class: 'measured', width: this.w, height: this.h }, s('line', { x1: p[0], y1: p[1], x2: q[0], y2: q[1] }));
    this.labels.append(line);
    this.tag(text, (p[0] + q[0]) / 2, (p[1] + q[1]) / 2 - lift, 'value');
  }

  tag(text, x, y, kind = '') {
    const tag = h('span', { class: `tag ${kind}`, text });
    tag.style.transform = `translate(-50%, -50%) translate(${x}px, ${y}px)`;
    this.labels.append(tag);
  }

  listen() {
    const { canvas } = this;
    const held = new Map();
    let travel = 0;
    const local = (e) => {
      const r = canvas.getBoundingClientRect();
      return [e.clientX - r.left, e.clientY - r.top];
    };
    const zoom = (by, x = this.w / 2, y = this.h / 2) => {
      const was = this.cam.zoom;
      const z = Math.min(60, Math.max(0.2, was * by));
      const f = z / was;
      this.cam.x = x - this.w / 2 - (x - this.w / 2 - this.cam.x) * f;
      this.cam.y = y - this.h / 2 - (y - this.h / 2 - this.cam.y) * f;
      this.cam.zoom = z;
      this.draw();
    };
    this.zoom = zoom;
    const orbit = (dx, dy) => {
      this.cam.yaw -= dx * 0.008;
      this.cam.pitch = Math.min(Math.PI, Math.max(0, this.cam.pitch - dy * 0.008));
      this.draw();
    };
    canvas.addEventListener('pointerdown', (e) => {
      held.set(e.pointerId, local(e));
      canvas.setPointerCapture(e.pointerId);
      travel = 0;
    });
    canvas.addEventListener('pointermove', (e) => {
      const was = held.get(e.pointerId);
      if (!was) return;
      const now = local(e);
      const [dx, dy] = [now[0] - was[0], now[1] - was[1]];
      held.set(e.pointerId, now);
      travel += Math.hypot(dx, dy);
      if (travel < 4) return;
      if (held.size === 2) {
        const other = [...held].find(([id]) => id !== e.pointerId)[1];
        const span = (p) => Math.hypot(p[0] - other[0], p[1] - other[1]);
        this.cam.x += dx / 2;
        this.cam.y += dy / 2;
        zoom(span(now) / Math.max(1, span(was)), (now[0] + other[0]) / 2, (now[1] + other[1]) / 2);
      } else if (e.shiftKey || e.buttons === 2 || e.buttons === 4) {
        this.cam.x += dx;
        this.cam.y += dy;
        this.draw();
      } else {
        orbit(dx, dy);
      }
    });
    const up = (e) => {
      if (!held.delete(e.pointerId)) return;
      if (e.type === 'pointerup' && travel < 4) {
        this.dispatchEvent(new CustomEvent('choose', { detail: this.pick(...local(e)) }));
      }
    };
    canvas.addEventListener('pointerup', up);
    canvas.addEventListener('pointercancel', up);
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    canvas.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        zoom(Math.exp(-e.deltaY * (e.deltaMode === 1 ? 0.05 : 0.0016)), ...local(e));
      },
      { passive: false },
    );
    canvas.addEventListener('keydown', (e) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const act = {
        ArrowLeft: () => orbit(-16, 0),
        ArrowRight: () => orbit(16, 0),
        ArrowUp: () => orbit(0, -16),
        ArrowDown: () => orbit(0, 16),
        '+': () => zoom(1.25),
        '=': () => zoom(1.25),
        '-': () => zoom(0.8),
        0: () => this.fit(),
      }[e.key];
      if (!act) return;
      e.preventDefault();
      act();
    });
  }
}
