// The parts of a model where they stand, from the meshes the kernel gave: some see-through, the
// material two of them wrongly share in red, all of it cut open where the user asks.

import { h } from './dom.js';
import { Stage3d, readGlb, strips } from './stage3d.js';

const VS = `#version 300 es
in vec3 at; in vec3 normal; in float tone;
uniform mat4 view; uniform mat3 turn; uniform mat4 place;
out vec3 n; out vec3 world; flat out float t;
void main() {
  vec4 w = place * vec4(at, 1.0);
  gl_Position = view * w; world = w.xyz; n = turn * (mat3(place) * normal); t = tone;
}`;
const FS = `#version 300 es
precision highp float;
in vec3 n; in vec3 world; flat in float t; out vec4 color;
uniform vec3 body; uniform vec3 chosen; uniform float alpha; uniform float faded; uniform vec3 pale; uniform float lit;
uniform vec4 plane; uniform bool cutting;
void main() {
  if (cutting && dot(plane.xyz, world) > plane.w) discard;
  vec3 m = normalize(n);
  float light = mix(0.66 + 0.40 * max(dot(m, normalize(vec3(-0.30, 0.60, 0.75))), 0.0), 1.0, lit);
  color = vec4(mix(mix(body, chosen, t) * light, pale, faded), alpha);
}`;
// The face a cut makes: the plane itself, hatched, wherever there is material at it.
const CAP_VS = `#version 300 es
in vec3 at; uniform mat4 view;
void main() { gl_Position = view * vec4(at, 1.0); }`;
const CAP_FS = `#version 300 es
precision highp float;
out vec4 color; uniform vec3 body; uniform float alpha; uniform float faded; uniform vec3 pale;
void main() {
  float line = step(0.84, fract((gl_FragCoord.x + gl_FragCoord.y) / 11.0));
  vec3 c = mix(mix(body, vec3(1.0), 0.62), body * 0.55, line * 0.8);
  color = vec4(mix(c, pale, faded), alpha);
}`;
const LINE_VS = `#version 300 es
in vec3 a; in vec3 b; in vec2 side;
uniform mat4 view; uniform mat4 place; uniform vec2 px; uniform float half_width; uniform float lift;
out vec3 world;
void main() {
  vec4 wa = place * vec4(a, 1.0); vec4 wb = place * vec4(b, 1.0);
  vec4 p = view * wa; vec4 q = view * wb;
  vec2 d = (q.xy - p.xy) / px; float l = length(d);
  d = l > 1e-6 ? d / l : vec2(1.0, 0.0);
  vec2 o = (vec2(-d.y, d.x) * side.y + d * (side.x * 2.0 - 1.0) * 0.5) * half_width;
  vec4 at = side.x < 0.5 ? p : q;
  gl_Position = vec4(at.xy + o * px, at.z - lift, 1.0);
  world = side.x < 0.5 ? wa.xyz : wb.xyz;
}`;
const LINE_FS = `#version 300 es
precision highp float;
in vec3 world; out vec4 color; uniform vec4 plane; uniform bool cutting; uniform float alpha; uniform float faded;
void main() {
  if (cutting && dot(plane.xyz, world) > plane.w + 1e-4) discard;
  color = vec4(mix(vec3(0.08, 0.13, 0.17), vec3(0.62, 0.67, 0.71), faded), alpha);
}`;
const CHOSEN = [0.04, 0.36, 0.68];
/** What is out of date pales towards the ground it stands on, unless another is given. */
const PALE = [0.86, 0.885, 0.90];
const CLASH = [0.84, 0.16, 0.13];
const STILL = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

const bytes = (text) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
const across = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const inner = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const minus = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
/** A point or, with `w` 0, a direction, taken along by a placement's figures. */
const placed = (m, [x, y, z], w = 1) => [0, 1, 2].map((i) => m[i] * x + m[4 + i] * y + m[8 + i] * z + m[12 + i] * w);

export class Model3d extends Stage3d {
  constructor(host) {
    super(host, 'Mô hình 3D do kernel dựng.');
  }

  start() {
    this.faces = this.program(VS, FS);
    this.edges = this.program(LINE_VS, LINE_FS);
    this.caps = this.program(CAP_VS, CAP_FS);
    this.held = null;
    const { gl } = this;
    this.sheet = gl.createVertexArray();
    gl.bindVertexArray(this.sheet);
    this.sheetAt = this.buffer(gl.ARRAY_BUFFER, new Float32Array(12));
    this.attribute(this.caps, 'at', 3);
    gl.bindVertexArray(null);
  }

  /**
   * `scene` is the server's: a mesh for each part, where each instance stands, what is shared.
   * `look` says how to show it: `hidden` and `ghost` instances, whether to `clear` a sight of what
   * is shared, a `cut` across an axis, the `chosen` faces, a `segment` and `spots` to name, and what
   * is `lit`: the instances with their colours, and where they are seen to shine from. `tint`
   * paints the instances it has in a colour of their own, and `places` has those that stand
   * elsewhere than the scene says.
   */
  show(scene, look) {
    const other = this.shown?.scene !== scene;
    this.shown = { scene, look };
    if (this.error) return;
    if (other) {
      try {
        this.load();
      } catch (e) {
        this.fail(`Không đọc được lưới hiển thị: ${e.message}`);
        return;
      }
    }
    this.paint();
    // Only another project is looked at anew. What makes no shape for a moment leaves the eye alone.
    if (this.framed !== scene.id) this.fit();
    this.framed = scene.id;
    this.draw();
  }

  load() {
    const { gl } = this;
    const { scene } = this.shown;
    const before = this.held ?? new Map();
    this.held = new Map();
    const all = [...scene.parts.map((p) => [`part ${p.name}`, p.glb, p.faces]), ...scene.clashes.map((c, i) => [`clash ${i}`, c.glb, []])];
    for (const [key, glb, names] of all) {
      const same = before.get(key);
      // A part that is as it was keeps what the card has of it.
      if (same?.glb === glb) {
        before.delete(key);
        this.held.set(key, { ...same, names });
      } else {
        this.held.set(key, { glb, names, ...this.send(readGlb(bytes(glb))) });
      }
    }
    for (const old of before.values()) {
      gl.deleteVertexArray(old.shape);
      gl.deleteVertexArray(old.rims);
      for (const b of old.buffers) gl.deleteBuffer(b);
    }
  }

  send(mesh) {
    const { gl } = this;
    const buffers = [];
    const put = (data, name, parts, p = this.faces) => {
      const b = this.buffer(gl.ARRAY_BUFFER, data);
      this.attribute(p, name, parts);
      buffers.push(b);
      return b;
    };
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    put(mesh.at, 'at', 3);
    put(mesh.normal, 'normal', 3);
    const tone = put(new Float32Array(mesh.face.length), 'tone', 1);
    buffers.push(this.buffer(gl.ELEMENT_ARRAY_BUFFER, mesh.index));
    const rims = gl.createVertexArray();
    gl.bindVertexArray(rims);
    const { a, b, side, quads } = strips(mesh.lines);
    put(new Float32Array(a), 'a', 3, this.edges);
    put(new Float32Array(b), 'b', 3, this.edges);
    put(new Float32Array(side), 'side', 2, this.edges);
    buffers.push(this.buffer(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(quads)));
    gl.bindVertexArray(null);
    return { mesh, shape, rims, tone, quads: quads.length, buffers };
  }

  /** Marks the chosen faces of a part, by what they are called. */
  paint() {
    const { gl } = this;
    const { chosen } = this.shown.look;
    for (const [key, one] of this.held) {
      const mine = chosen !== null && key === `part ${chosen.part}`;
      const on = one.names.map((n) => (mine && chosen.is(n) ? 1 : 0));
      gl.bindBuffer(gl.ARRAY_BUFFER, one.tone);
      gl.bufferData(gl.ARRAY_BUFFER, Float32Array.from(one.mesh.face, (f) => on[Math.round(f)] ?? 0), gl.DYNAMIC_DRAW);
    }
  }

  // An empty model still has a size, so that nothing is divided by nought.
  size() {
    return (this.shown.scene.bounds?.size ?? [10, 10, 10]).map((v) => Math.max(v, 1e-3));
  }

  middle() {
    const b = this.shown.scene.bounds;
    return b ? b.min.map((v, i) => (v + b.max[i]) / 2) : [0, 0, 0];
  }

  /** What is drawn: each with its mesh, its place, its colour and whether it is see-through. */
  things() {
    const { scene, look } = this.shown;
    const shared = look.clear ? scene.clashes : [];
    const colours = new Map(scene.parts.map((p) => [p.name, p.color.map((c) => c / 255)]));
    const out = [];
    for (const i of scene.instances) {
      if (look.hidden.has(i.name)) continue;
      const ghost = look.ghost.has(i.name) || shared.some((c) => c.a === i.name || c.b === i.name);
      const lit = look.lit?.get(i.name) ?? null;
      out.push({ ...this.held.get(`part ${i.part}`), instance: i.name, part: i.part, place: look.places?.get(i.name) ?? i.matrix, colour: lit ? lit.colour : (look.tint?.get(i.name) ?? colours.get(i.part)), ghost, lit });
    }
    shared.forEach((c, i) => {
      if (look.hidden.has(c.a) || look.hidden.has(c.b)) return;
      out.push({ ...this.held.get(`clash ${i}`), instance: null, place: STILL, colour: CLASH, ghost: false });
    });
    return out;
  }

  /** The plane things are cut at: its way out, always towards the eye, and how far along it lies. */
  plane(out) {
    const { cut } = this.shown.look;
    if (!cut) return null;
    const way = out[cut.axis] < 0 ? -1 : 1;
    const n = [0, 0, 0];
    n[cut.axis] = way;
    return [...n, way * cut.at];
  }

  render({ view, turn, out }) {
    const { gl } = this;
    const plane = this.plane(out);
    const faded = this.shown.look.faded ? 0.55 : 0;
    const all = this.things();
    const use = (p) => {
      gl.useProgram(p);
      const u = (name) => gl.getUniformLocation(p, name);
      gl.uniformMatrix4fv(u('view'), false, view);
      gl.uniform1i(u('cutting'), plane ? 1 : 0);
      gl.uniform4fv(u('plane'), plane ?? [0, 0, 0, 0]);
      gl.uniform1f(u('faded'), faded);
      gl.uniform3fv(u('pale'), this.shown.look.pale ?? PALE);
      return u;
    };
    const pass = (some, ghost) => {
      const surfaces = (each) => {
        const u = use(this.faces);
        gl.uniformMatrix3fv(u('turn'), false, turn);
        gl.uniform3fv(u('chosen'), CHOSEN);
        gl.uniform1f(u('alpha'), ghost ? 0.2 : 1);
        for (const x of each) {
          gl.uniformMatrix4fv(u('place'), false, x.place);
          gl.uniform3fv(u('body'), x.colour);
          gl.uniform1f(u('lit'), x.lit ? 1 : 0);
          gl.bindVertexArray(x.shape);
          gl.drawElements(gl.TRIANGLES, x.mesh.index.length, gl.UNSIGNED_INT, 0);
        }
      };
      surfaces(some);
      if (plane) {
        this.spread();
        for (const x of some) this.cap(x, ghost, use, surfaces);
      }
      const u = use(this.edges);
      gl.uniform2f(u('px'), 2 / this.w, 2 / this.h);
      gl.uniform1f(u('half_width'), 0.75);
      gl.uniform1f(u('lift'), 0.0012);
      gl.uniform1f(u('alpha'), ghost ? 0.45 : 1);
      for (const x of some) {
        gl.uniformMatrix4fv(u('place'), false, x.place);
        gl.bindVertexArray(x.rims);
        gl.drawElements(gl.TRIANGLES, x.quads, gl.UNSIGNED_INT, 0);
      }
    };
    gl.disable(gl.BLEND);
    pass(all.filter((x) => !x.ghost), false);
    const thin = all.filter((x) => x.ghost);
    if (thin.length === 0) return;
    // What is see-through hides nothing behind it.
    gl.enable(gl.BLEND);
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.depthMask(false);
    pass(thin, true);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }

  /** Lays the sheet the cut faces are drawn on into the plane, past the model on every side. */
  spread() {
    const { gl } = this;
    const { axis, at } = this.shown.look.cut;
    const mid = this.middle();
    const far = Math.hypot(...this.size());
    const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
    const corners = [[-1, -1], [1, -1], [-1, 1], [1, 1]].flatMap(([a, b]) => {
      const p = [0, 0, 0];
      p[axis] = at;
      p[u] = mid[u] + a * far;
      p[v] = mid[v] + b * far;
      return p;
    });
    gl.bindBuffer(gl.ARRAY_BUFFER, this.sheetAt);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(corners), gl.DYNAMIC_DRAW);
  }

  /**
   * The cut face of one solid. Along the way of sight, from the plane on, each back of a face leaves
   * the solid and each front enters it: where more leave than enter, the plane lies in material.
   */
  cap(x, ghost, use, surfaces) {
    const { gl } = this;
    gl.clearStencil(0);
    gl.clear(gl.STENCIL_BUFFER_BIT);
    gl.enable(gl.STENCIL_TEST);
    gl.stencilFunc(gl.ALWAYS, 0, 0xff);
    gl.stencilOpSeparate(gl.BACK, gl.KEEP, gl.KEEP, gl.INCR_WRAP);
    gl.stencilOpSeparate(gl.FRONT, gl.KEEP, gl.KEEP, gl.DECR_WRAP);
    gl.colorMask(false, false, false, false);
    gl.depthMask(false);
    gl.disable(gl.DEPTH_TEST);
    surfaces([x]);
    gl.colorMask(true, true, true, true);
    gl.depthMask(!ghost);
    gl.enable(gl.DEPTH_TEST);
    gl.stencilFunc(gl.NOTEQUAL, 0, 0xff);
    gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP);
    const u = use(this.caps);
    gl.uniform3fv(u('body'), x.colour);
    gl.uniform1f(u('alpha'), ghost ? 0.6 : 1);
    gl.bindVertexArray(this.sheet);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.disable(gl.STENCIL_TEST);
  }

  /** Writes over the picture; of the spots those that `which` takes. */
  write(which = () => true) {
    const { segment, spots, lit } = this.shown.look;
    // A shine laid over the picture, only from the side it comes out on. No light is worked out.
    for (const l of lit?.values() ?? []) {
      if (inner(this.basis().out, [0, 0, 1]) < 0.05) continue;
      const [x, y] = this.project(l.at);
      const shine = h('span', { class: 'shine' });
      shine.style.transform = `translate(-50%, -50%) translate(${x}px, ${y}px) scale(${this.scale() * l.across / 40})`;
      this.labels.append(shine);
    }
    if (segment) this.measured(segment.ends, segment.text, 22);
    for (const spot of spots.filter(which)) {
      const [x, y] = this.project(spot.at);
      // Above what it names, so that it does not lie on it.
      const high = y - (spot.up ?? 0);
      this.tag(spot.text, x, high, spot.bad ? 'value' : 'on');
    }
  }

  /** The instance and the face under (px, py), nearest the eye, or null. */
  pick(px, py) {
    if (!this.shown || this.error || !this.held) return null;
    const { out } = this.basis();
    const plane = this.plane(out);
    const from = this.under(px, py);
    let best = null;
    for (const x of this.things()) {
      if (x.ghost || !x.instance) continue;
      const { at, index, face } = x.mesh;
      const corner = (i) => placed(x.place, [at[3 * i], at[3 * i + 1], at[3 * i + 2]]);
      for (let i = 0; i < index.length; i += 3) {
        const [a, b, c] = [corner(index[i]), corner(index[i + 1]), corner(index[i + 2])];
        const [u, v] = [minus(b, a), minus(c, a)];
        // The ray against the triangle, after Möller and Trumbore (1997).
        const p = across(out, v);
        const det = inner(u, p);
        if (Math.abs(det) < 1e-12) continue;
        const s = minus(from, a);
        const g = inner(s, p) / det;
        const q = across(s, u);
        const h = inner(out, q) / det;
        if (g < 0 || h < 0 || g + h > 1) continue;
        const far = inner(v, q) / det;
        const hit = from.map((f, k) => f + out[k] * far);
        if (plane && inner(plane, hit) > plane[3]) continue;
        if (!best || far > best.far) best = { far, instance: x.instance, part: x.part, face: x.names[Math.round(face[index[i]])] ?? '', at: hit };
      }
    }
    return best;
  }
}
