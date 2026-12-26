// The parts of a declared model where they stand, from the kernel's meshes and nothing else, and the
// sections the kernel draws of them. A part that could not be made has no mesh and is not there.

import { models } from './api.js';
import { $, h, kept } from './dom.js';
import { Model3d } from './model3d.js';
import { edges, overlay } from './motionstage.js';
import { format, parse, show } from './number.js';

/** Tells of `look` besides, with the name of the side it is looked at from. */
export class ModelStage extends Model3d {
  look(name) {
    super.look(name);
    this.dispatchEvent(new CustomEvent('look', { detail: name }));
  }

  /** Shows the same scene with what `more` says of how: where parts have gone, and what to mark. */
  move(more) {
    if (!this.shown) return;
    Object.assign(this.shown.look, more);
    this.draw();
  }

  /** Puts the point `at` in the middle, so near that `across` mm fill the picture. */
  near(at, across) {
    const room = Math.min(this.w, this.h);
    this.zoom((room / across) / this.scale());
    const [x, y] = this.project(at);
    this.cam.x += this.w / 2 - x;
    this.cam.y += this.h / 2 - y;
    this.draw();
  }

  write() {
    const { marks = [], rooms = [], spots } = this.shown.look;
    // Among the names of joints those of parts give way as they do.
    const among = marks.some((m) => m.kind !== 'path');
    if (marks.length || rooms.length) overlay(this, [...marks, ...rooms.map(edges)], spots);
    super.write(among ? (spot) => !spot.part : undefined);
  }
}

const made = new WeakMap();
/** What `seen`, the server's answer to a look, holds for the picture. The same one is made once. */
export function sceneOf(seen) {
  if (!seen?.meshes) return null;
  if (!made.has(seen)) {
    const there = new Set(seen.meshes.parts.map((p) => p.part));
    const { assembly, occurrences = [] } = seen.evaluation;
    made.set(seen, {
      id: seen.id,
      parts: seen.meshes.parts.map((p) => ({ name: p.part, glb: p.glb, faces: [], color: p.color })),
      instances: occurrences.filter((o) => there.has(o.part)).map(({ id, part, rotation: r, origin: t }) => (
        { name: id, part, matrix: [r[0][0], r[1][0], r[2][0], 0, r[0][1], r[1][1], r[2][1], 0, r[0][2], r[1][2], r[2][2], 0, ...t, 1] })),
      clashes: seen.meshes.shared.map(({ a, b, glb }) => ({ a, b, glb })),
      bounds: assembly?.size ? { min: assembly.bboxMin, max: assembly.bboxMax, size: assembly.size } : null,
    });
  }
  return made.get(seen);
}

/** The room round both of two scenes, so that the eye stands still between them. */
export function around(a, b) {
  if (!a?.bounds || !b?.bounds) return (a ?? b)?.bounds ?? null;
  const min = a.bounds.min.map((v, i) => Math.min(v, b.bounds.min[i]));
  const max = a.bounds.max.map((v, i) => Math.max(v, b.bounds.max[i]));
  return { min, max, size: max.map((v, i) => v - min[i]) };
}

/** From where a cut across an axis is seen straight on. */
const FACING = { x: 'right', y: 'front', z: 'top' };
const SIDES = { iso: 'phối cảnh', top: 'nhìn từ trên', front: 'nhìn từ trước', right: 'nhìn từ phải' };

/**
 * A section, drawn by the kernel on a plane across an axis, in place of the picture that turns.
 * `about.which()` says what is cut: the content, the names shown, and the room it takes.
 */
export class Section {
  axis = '';
  at = 0;
  view = 'front';
  shown = null;

  constructor(about) {
    this.about = about;
    this.slider = $('cut-at');
    this.field = $('cut-mm');
    $('cut-axis').addEventListener('change', () => this.turn($('cut-axis').value));
    this.slider.addEventListener('input', () => this.move(Number(this.slider.value)));
    this.field.addEventListener('change', () => {
      const n = parse(this.field.value);
      if (n.ok) this.move(n.value);
      else this.field.value = format(this.at);
    });
    new ResizeObserver(() => this.axis && this.shown && this.draw()).observe($('model'));
  }

  /** Cuts across `axis`, through the middle, or not at all. */
  turn(axis) {
    this.axis = axis;
    $('cut-axis').value = axis;
    this.shown = null;
    if (axis) {
      this.view = FACING[axis];
      const [from, to] = this.reach();
      this.at = Math.round((from + to) * 5) / 10;
    }
    this.draw();
    this.about.changed();
  }

  /** Looks at the cut from another side. */
  look(name) {
    if (!this.axis || !(name in SIDES)) return;
    this.view = name;
    this.draw();
  }

  move(at) {
    const [from, to] = this.reach();
    this.at = Math.min(to, Math.max(from, at));
    this.draw();
  }

  reach() {
    const b = this.about.which()?.bounds;
    const k = 'xyz'.indexOf(this.axis);
    return b ? [b.min[k], b.max[k]] : [0, 0];
  }

  /** Draws it as things now are; what is on its way already is let go. */
  draw() {
    const box = $('section');
    const which = this.axis ? this.about.which() : null;
    $('cut-place').hidden = !this.axis;
    box.hidden = !which;
    if (!which) {
      this.shown = null;
      return void this.rest();
    }
    const [from, to] = this.reach();
    this.at = Math.min(to, Math.max(from, this.at));
    Object.assign(this.slider, { min: from, max: to, step: 0.1, value: this.at });
    this.slider.setAttribute('aria-valuetext', `${this.axis.toUpperCase()} = ${show(this.at)} mm`);
    if (this.field !== document.activeElement) this.field.value = format(Math.round(this.at * 1000) / 1000);
    const { clientWidth: w, clientHeight: tall } = $('model');
    const side = (v) => Math.min(2000, Math.max(240, Math.round(v)));
    const body = { ...which.of, look: { views: [this.view], cut: { axis: this.axis, at: this.at }, ...(which.only && { only: which.only }) }, width: side(w), height: side(tall - 34) };
    const key = JSON.stringify([which.id, which.contentHash, body]);
    if (key === this.wanted) return;
    this.rest();
    if (key === this.shown?.key) return;
    this.wanted = key;
    box.setAttribute('aria-busy', 'true');
    this.soon = setTimeout(() => this.ask(which, body, key), 140);
  }

  /** Lets go of what was asked for and has not come. */
  rest() {
    clearTimeout(this.soon);
    this.asking?.abort();
    this.wanted = null;
    $('section').removeAttribute('aria-busy');
  }

  async ask(which, body, key) {
    const mine = new AbortController();
    this.asking = mine;
    const box = $('section');
    const [axis, at, view] = [this.axis, this.at, this.view];
    try {
      const v = await models.preview(which.id, body, mine.signal);
      if (this.wanted !== key) return;
      // The project may have gone on: a cut through something else is not shown for this one.
      if (v.contentHash !== which.contentHash) return void this.about.stale();
      const [p] = v.pictures;
      const where = `${axis.toUpperCase()} = ${show(at)} mm`;
      this.shown = { key };
      box.replaceChildren(
        h('img', { src: `data:image/png;base64,${p.png}`, width: p.width, height: p.height, alt: `Mặt cắt ${where}, ${SIDES[view]}` }),
        h('figcaption', {}, h('strong', { text: `Mặt cắt ${where}` }), h('span', { text: kept(`${SIDES[view]}, ${which.where ?? ''}kernel cắt thật trên nội dung ${v.contentHash.slice(0, 12)}${v.notDrawn.length ? `, thiếu ${v.notDrawn.join(', ')}` : ''}`) }),
          h('button', { type: 'button', class: 'plain small', id: 'cut-off', onclick: () => this.turn(''), text: 'Về hình 3D' })));
    } catch (e) {
      if (e.name === 'AbortError' || this.wanted !== key || e.code === 'superseded') return;
      this.shown = { key };
      box.replaceChildren(h('p', { class: 'stage-note is-bad', text: `Chưa cắt được: ${e.message}` }));
    } finally {
      if (this.wanted === key) {
        this.wanted = null;
        box.removeAttribute('aria-busy');
      }
    }
  }
}
