// The solid the kernel built, drawn with WebGL from its own mesh. Nothing here is modelled by
// hand: without a mesh from the server there is nothing to show.

import { h, s } from './dom.js';

const VS = `#version 300 es
in vec3 at; in vec3 normal; in float tone;
uniform mat4 view; uniform mat3 turn;
out vec3 n; flat out float t;
void main() { gl_Position = view * vec4(at, 1.0); n = turn * normal; t = tone; }`;
const FS = `#version 300 es
precision highp float;
in vec3 n; flat in float t; out vec4 color;
uniform vec3 tones[6]; uniform float faded;
void main() {
  vec3 m = normalize(n);
  float light = 0.66 + 0.40 * max(dot(m, normalize(vec3(-0.30, 0.60, 0.75))), 0.0);
  vec3 c = tones[int(t + 0.5)] * light;
  color = vec4(mix(c, vec3(0.86, 0.885, 0.90), faded), 1.0);
}`;
const LINE_VS = `#version 300 es
in vec3 a; in vec3 b; in vec2 side; in float tone;
uniform mat4 view; uniform vec2 px; uniform float half_width; uniform float lift;
flat out float t;
void main() {
  vec4 p = view * vec4(a, 1.0); vec4 q = view * vec4(b, 1.0);
  vec2 d = (q.xy - p.xy) / px; float l = length(d);
  d = l > 1e-6 ? d / l : vec2(1.0, 0.0);
  float w = half_width * (tone > 0.5 ? 1.9 : 1.0);
  vec2 o = (vec2(-d.y, d.x) * side.y + d * (side.x * 2.0 - 1.0) * 0.5) * w;
  vec4 at = side.x < 0.5 ? p : q;
  gl_Position = vec4(at.xy + o * px, at.z - lift, 1.0); t = tone;
}`;
const LINE_FS = `#version 300 es
precision highp float;
flat in float t; out vec4 color; uniform float faded;
void main() {
  vec3 c = t > 1.5 ? vec3(0.70, 0.15, 0.12) : t > 0.5 ? vec3(0.02, 0.22, 0.44) : vec3(0.08, 0.13, 0.17);
  color = vec4(mix(c, vec3(0.62, 0.67, 0.71), faded * 1.6), 1.0);
}`;

/** The plate, an A wall, a B wall, and the same with a chosen hole or a hole at fault. */
const TONES = [
  [0.93, 0.955, 0.97],
  [0.40, 0.47, 0.53],
  [0.24, 0.52, 0.82],
  [0.04, 0.36, 0.68],
  [0.80, 0.25, 0.20],
  [0.72, 0.76, 0.80],
];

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

const ISO = { yaw: -0.62, pitch: 0.98 };
const TOP = { yaw: 0, pitch: 0 };

export class Solid extends EventTarget {
  constructor(host) {
    super();
    this.host = host;
    this.canvas = h('canvas', {
      class: 'solid',
      tabindex: '0',
      role: 'img',
      'aria-label': 'Khối 3D do kernel dựng. Phím mũi tên để xoay, dấu cộng và trừ để phóng, số 0 để vừa khung.',
    });
    this.labels = h('div', { class: 'solid-labels', 'aria-hidden': 'true' });
    this.triad = s('svg', { class: 'triad', viewBox: '-40 -40 80 80', 'aria-hidden': 'true' });
    host.append(this.canvas, this.labels, this.triad);
    this.cam = { ...ISO, zoom: 1, x: 0, y: 0 };
    this.error = null;
    this.shown = null;
    try {
      this.start();
    } catch (e) {
      this.fail(e.message);
    }
    this.canvas.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      this.fail('Trình duyệt đã ngắt phần vẽ 3D.');
    });
    this.canvas.addEventListener('webglcontextrestored', () => {
      try {
        this.start();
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

  start() {
    const gl = this.canvas.getContext('webgl2', { antialias: true });
    if (!gl) throw new Error('Trình duyệt này không bật WebGL 2.');
    this.gl = gl;
    const program = (vs, fs) => {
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
    };
    this.faces = program(VS, FS);
    this.edges = program(LINE_VS, LINE_FS);
  }

  /** `built` is the server's answer to a build of `spec`; `faded` marks it as not the present one. */
  show({ built, spec, holes, pointed, faulty, segment, faded }) {
    const other = this.shown?.built !== built;
    const first = !this.shown;
    this.shown = { built, spec, holes, pointed, faulty, segment, faded };
    if (this.error) return;
    if (other) {
      try {
        this.mesh = readGlb(Uint8Array.from(atob(built.glb), (c) => c.charCodeAt(0)));
        this.load();
      } catch (e) {
        this.fail(`Không đọc được lưới hiển thị: ${e.message}`);
        return;
      }
    }
    this.paint();
    if (first) this.fit();
    this.draw();
  }

  clear() {
    this.shown = null;
    this.draw();
  }

  load() {
    const { gl, mesh } = this;
    const buffer = (kind, data) => {
      const b = gl.createBuffer();
      gl.bindBuffer(kind, b);
      gl.bufferData(kind, data, gl.STATIC_DRAW);
      return b;
    };
    const attribute = (p, name, parts) => {
      const at = gl.getAttribLocation(p, name);
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, parts, gl.FLOAT, false, 0, 0);
    };
    if (this.held) {
      gl.deleteVertexArray(this.held.faces);
      gl.deleteVertexArray(this.held.edges);
      for (const b of this.held.buffers) gl.deleteBuffer(b);
    }
    const faces = gl.createVertexArray();
    gl.bindVertexArray(faces);
    const at = buffer(gl.ARRAY_BUFFER, mesh.at);
    attribute(this.faces, 'at', 3);
    const normal = buffer(gl.ARRAY_BUFFER, mesh.normal);
    attribute(this.faces, 'normal', 3);
    const tone = buffer(gl.ARRAY_BUFFER, new Float32Array(mesh.face.length));
    attribute(this.faces, 'tone', 1);
    const index = buffer(gl.ELEMENT_ARRAY_BUFFER, mesh.index);

    // A segment is a thin quad, for lines of even weight on every screen.
    const [a, b, side, quads] = [[], [], [], []];
    const mids = [];
    for (const l of mesh.lines) {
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
    this.mids = mids;
    const edges = gl.createVertexArray();
    gl.bindVertexArray(edges);
    const more = [];
    for (const [name, data, parts] of [['a', a, 3], ['b', b, 3], ['side', side, 2]]) {
      more.push(buffer(gl.ARRAY_BUFFER, new Float32Array(data)));
      attribute(this.edges, name, parts);
    }
    const edgeTone = buffer(gl.ARRAY_BUFFER, new Float32Array(side.length / 2));
    attribute(this.edges, 'tone', 1);
    more.push(buffer(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(quads)));
    gl.bindVertexArray(null);
    this.held = { faces, edges, tone, edgeTone, count: mesh.index.length, quads: quads.length, buffers: [at, normal, tone, index, edgeTone, ...more] };
  }

  /** Colours the walls and rims by whose they are and by what is chosen. */
  paint() {
    const { gl, mesh, held } = this;
    const { built, holes, pointed, faulty } = this.shown;
    const kind = built.faces.map((f) => {
      if (!f.hole) return 0;
      if (pointed.includes(f.hole)) return faulty ? 4 : 3;
      return f.hole.startsWith('A') ? 1 : 2;
    });
    gl.bindBuffer(gl.ARRAY_BUFFER, held.tone);
    gl.bufferData(gl.ARRAY_BUFFER, Float32Array.from(mesh.face, (f) => kind[Math.round(f)] ?? 0), gl.DYNAMIC_DRAW);
    const near = holes.filter((x) => pointed.includes(x.id));
    const rim = this.mids.map(([x, y]) =>
      near.some((c) => Math.abs(Math.hypot(x - c.x, y - c.y) - c.d / 2) < c.d * 0.02 + 0.01) ? (faulty ? 2 : 1) : 0,
    );
    gl.bindBuffer(gl.ARRAY_BUFFER, held.edgeTone);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(rim), gl.DYNAMIC_DRAW);
  }

  // The camera: `yaw` about Z, then `pitch` away from straight above. Lengths stay true to scale
  // across the picture.

  basis() {
    const { yaw, pitch } = this.cam;
    const [c, n] = [Math.cos(yaw), Math.sin(yaw)];
    const [cp, sp] = [Math.cos(pitch), Math.sin(pitch)];
    return { right: [c, n, 0], up: [-n * cp, c * cp, sp], out: [n * sp, -c * sp, cp] };
  }

  size() {
    const { width, height, thickness } = this.shown.spec.plate;
    return [width, height, thickness];
  }

  fit() {
    if (!this.shown) return;
    Object.assign(this.cam, { zoom: 1, x: 0, y: 0 });
    this.draw();
  }

  look(name) {
    Object.assign(this.cam, name === 'top' ? TOP : ISO, { zoom: 1, x: 0, y: 0 });
    this.draw();
  }

  /** Px a mm at zoom 1: the plate as now turned just fits. */
  scale() {
    const [w, l, t] = this.size();
    const { right, up } = this.basis();
    const span = (v) => Math.abs(v[0]) * w + Math.abs(v[1]) * l + Math.abs(v[2]) * t;
    return Math.min((this.w - 72) / span(right), (this.h - 96) / span(up)) * this.cam.zoom;
  }

  /** (x, y) in px from the middle and the depth towards the eye, for a point in mm. */
  project([x, y, z]) {
    const { right, up, out } = this.basis();
    const p = [x, y, z - this.size()[2] / 2];
    const dot = (v) => v[0] * p[0] + v[1] * p[1] + v[2] * p[2];
    const k = this.scale();
    return [this.w / 2 + this.cam.x + dot(right) * k, this.h / 2 + this.cam.y - dot(up) * k, dot(out)];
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
    const [w, l, t] = this.size();
    const deep = Math.hypot(w, l, t) + 1;
    const [sx, sy, sz] = [(2 * k) / this.w, (2 * k) / this.h, -1 / deep];
    const [ox, oy] = [(2 * this.cam.x) / this.w, (-2 * this.cam.y) / this.h];
    const z0 = t / 2;
    const view = new Float32Array([
      right[0] * sx, up[0] * sy, out[0] * sz, 0,
      right[1] * sx, up[1] * sy, out[1] * sz, 0,
      right[2] * sx, up[2] * sy, out[2] * sz, 0,
      ox - right[2] * sx * z0, oy - up[2] * sy * z0, -out[2] * sz * z0, 1,
    ]);
    const turn = new Float32Array([right[0], up[0], out[0], right[1], up[1], out[1], right[2], up[2], out[2]]);
    const faded = this.shown.faded ? 0.55 : 0;
    const u = (p, name) => gl.getUniformLocation(p, name);
    gl.useProgram(this.faces);
    gl.uniformMatrix4fv(u(this.faces, 'view'), false, view);
    gl.uniformMatrix3fv(u(this.faces, 'turn'), false, turn);
    gl.uniform3fv(u(this.faces, 'tones'), TONES.flat());
    gl.uniform1f(u(this.faces, 'faded'), faded);
    gl.bindVertexArray(this.held.faces);
    gl.drawElements(gl.TRIANGLES, this.held.count, gl.UNSIGNED_INT, 0);
    gl.useProgram(this.edges);
    gl.uniformMatrix4fv(u(this.edges, 'view'), false, view);
    gl.uniform2f(u(this.edges, 'px'), 2 / this.w, 2 / this.h);
    gl.uniform1f(u(this.edges, 'half_width'), 0.75);
    gl.uniform1f(u(this.edges, 'lift'), 0.0012);
    gl.uniform1f(u(this.edges, 'faded'), faded);
    gl.bindVertexArray(this.held.edges);
    gl.drawElements(gl.TRIANGLES, this.held.quads, gl.UNSIGNED_INT, 0);
    gl.bindVertexArray(null);
    this.write();
  }

  /** The names of the holes, the measured gap and the axes, over the picture. */
  write() {
    const { holes, pointed, segment } = this.shown;
    const { out, right, up } = this.basis();
    const t = this.size()[2];
    const z = out[2] >= 0 ? t : 0;
    // From the side the holes are lines: their names would only pile up.
    if (Math.abs(out[2]) > 0.2) {
      const [mx, my] = this.project([0, 0, z]);
      const placed = [];
      // The chosen first: where names would cover each other the later ones are left out.
      const order = [...holes].sort((a, b) => pointed.includes(b.id) - pointed.includes(a.id));
      for (const c of order) {
        const [x, y] = this.project([c.x, c.y, z]);
        const d = Math.hypot(x - mx, y - my) || 1;
        // A's names go outwards and B's inwards, where neither covers the other's hole.
        const way = c.cluster === 'A' ? 1 : -1;
        const [ux, uy] = [(way * (x - mx)) / d, (way * (y - my)) / d];
        // Clear of the rim by half the name's own size along the way it goes.
        const off = (c.d / 2) * this.scale() + 6 + Math.abs(ux) * (c.id.length * 4 + 3) + Math.abs(uy) * 9;
        const [px, py] = [x + ux * off, y + uy * off];
        if (placed.some((o) => Math.abs(o[0] - px) < 40 && Math.abs(o[1] - py) < 18)) continue;
        placed.push([px, py]);
        const tag = h('span', { class: `tag of-${c.cluster.toLowerCase()}${pointed.includes(c.id) ? ' on' : ''}`, text: c.id });
        tag.style.transform = `translate(-50%, -50%) translate(${px}px, ${py}px)`;
        this.labels.append(tag);
      }
    }
    if (segment) {
      const [p, q] = segment.ends.map((e) => this.project([e.x, e.y, z]));
      const line = s('svg', { class: 'measured', width: this.w, height: this.h }, s('line', { x1: p[0], y1: p[1], x2: q[0], y2: q[1] }));
      const tag = h('span', { class: 'tag value', text: `${segment.text} mm` });
      const [mx, my] = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
      tag.style.transform = `translate(-50%, -50%) translate(${mx}px, ${my - 34}px)`;
      this.labels.append(line, tag);
    }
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

  /** The hole under (px, py): its wall, or the opening one sees through. */
  pick(px, py) {
    if (!this.shown || this.error || !this.mesh) return null;
    const { right, up, out } = this.basis();
    const k = this.scale();
    const [a, b] = [(px - this.w / 2 - this.cam.x) / k, -(py - this.h / 2 - this.cam.y) / k];
    const t = this.size()[2];
    const from = [0, 1, 2].map((i) => right[i] * a + up[i] * b + (i === 2 ? t / 2 : 0));
    for (const z of out[2] >= 0 ? [t, 0] : [0, t]) {
      if (Math.abs(out[2]) < 0.05) break;
      const g = (z - from[2]) / out[2];
      const [x, y] = [from[0] + out[0] * g, from[1] + out[1] * g];
      const hit = this.shown.holes.find((c) => Math.hypot(x - c.x, y - c.y) <= c.d / 2 + 4 / k);
      if (hit && z === (out[2] >= 0 ? t : 0)) return hit.id;
    }
    return null;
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
