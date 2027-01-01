// The plate the kernel built, with its holes known by name.

import { Stage3d, readGlb, strips } from './stage3d.js';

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

export class Solid extends Stage3d {
  constructor(host) {
    super(host, 'Khối 3D do kernel dựng.');
  }

  start() {
    this.faces = this.program(VS, FS);
    this.edges = this.program(LINE_VS, LINE_FS);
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

  load() {
    const { gl, mesh } = this;
    if (this.held) {
      gl.deleteVertexArray(this.held.faces);
      gl.deleteVertexArray(this.held.edges);
      for (const b of this.held.buffers) gl.deleteBuffer(b);
    }
    const faces = gl.createVertexArray();
    gl.bindVertexArray(faces);
    const at = this.buffer(gl.ARRAY_BUFFER, mesh.at);
    this.attribute(this.faces, 'at', 3);
    const normal = this.buffer(gl.ARRAY_BUFFER, mesh.normal);
    this.attribute(this.faces, 'normal', 3);
    const tone = this.buffer(gl.ARRAY_BUFFER, new Float32Array(mesh.face.length));
    this.attribute(this.faces, 'tone', 1);
    const index = this.buffer(gl.ELEMENT_ARRAY_BUFFER, mesh.index);

    const { a, b, side, quads, mids } = strips(mesh.lines);
    this.mids = mids;
    const edges = gl.createVertexArray();
    gl.bindVertexArray(edges);
    const more = [];
    for (const [name, data, parts] of [['a', a, 3], ['b', b, 3], ['side', side, 2]]) {
      more.push(this.buffer(gl.ARRAY_BUFFER, new Float32Array(data)));
      this.attribute(this.edges, name, parts);
    }
    const edgeTone = this.buffer(gl.ARRAY_BUFFER, new Float32Array(side.length / 2));
    this.attribute(this.edges, 'tone', 1);
    more.push(this.buffer(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(quads)));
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

  size() {
    const { width, height, thickness } = this.shown.spec.plate;
    return [width, height, thickness];
  }

  /** The plate lies on z = 0 with its middle over the origin. */
  middle() {
    return [0, 0, this.size()[2] / 2];
  }

  render({ view, turn }) {
    const { gl } = this;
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
  }

  /** The names of the holes, and the measured gap, over the picture. */
  write() {
    const { holes, pointed, segment } = this.shown;
    const { out } = this.basis();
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
        this.tag(c.id, px, py, `of-${c.cluster.toLowerCase()}${pointed.includes(c.id) ? ' on' : ''}`);
      }
    }
    if (segment) this.measured(segment.ends.map((e) => [e.x, e.y, z]), `${segment.text} mm`);
  }

  /** The hole under (px, py): its wall, or the opening one sees through. */
  pick(px, py) {
    if (!this.shown || this.error || !this.mesh) return null;
    const { out } = this.basis();
    const k = this.scale();
    const t = this.size()[2];
    const from = this.under(px, py);
    for (const z of out[2] >= 0 ? [t, 0] : [0, t]) {
      if (Math.abs(out[2]) < 0.05) break;
      const g = (z - from[2]) / out[2];
      const [x, y] = [from[0] + out[0] * g, from[1] + out[1] * g];
      const hit = this.shown.holes.find((c) => Math.hypot(x - c.x, y - c.y) <= c.d / 2 + 4 / k);
      if (hit && z === (out[2] >= 0 ? t : 0)) return hit.id;
    }
    return null;
  }
}
