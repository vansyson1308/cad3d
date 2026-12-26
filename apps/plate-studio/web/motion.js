// Which pose of a mechanism is looked at. Every pose here came from the solver, for the very content
// that is shown: a whole range of them is asked for once and gone through while it plays or is
// dragged, and wherever it comes to rest the solver is asked for that very angle, and the kernel how
// the solids meet there. Nothing is worked out in between, and nothing here changes the project.

import { solve } from './motionapi.js';

/** The most poses the solver gives at once. */
const MOST = 361;
/** How fast it is played where no speed is declared, degrees in a second. For the eye alone. */
const PACE = 30;
/** Faster than this the eye sees no turn any more, only jumps. */
const FAST = 180;
/** While it is dragged the solver is asked no more often than this, ms. */
const EASE = 60;
/** How long it has to rest before the kernel tries the solids, ms. */
const REST = 120;
const SAME = 1e-9;

/** `v` within `from` and `to`. */
const within = (v, [from, to]) => Math.min(to, Math.max(from, v));

/** The speeds to play at: the declared one first, or one for the eye where there is none. */
export function speeds({ from, to, speedDegPerS: declared }) {
  // A short way is gone slowly enough to be seen.
  const own = declared ?? Math.min(PACE, Math.max(1, Math.round((to - from) / 4)));
  const all = [[1, own], [0.5, own / 2], [2, own * 2]].map(([times, v]) => ({ id: `x${times}`, times, speed: v }));
  return own > FAST ? [...all, { id: 'slow', times: null, speed: PACE }] : all;
}

/** Tells of `change` whenever the pose, or what is known of it, is another. */
export class Motion extends EventTarget {
  /** The content that is looked at: `{ id, contentHash, of, facts }`, or null where it has no joints. */
  of = null;
  /** Its solved poses at even steps, as the solver gave them, in the order of their angles. */
  grid = [];
  /** The angle that is asked for. */
  at = null;
  /** The pose that is shown. It may be of an angle near `at`, and says which. */
  pose = null;
  /** How the solids meet in that pose, as the kernel found them, or nothing yet. */
  tried = null;
  /** Whether the kernel was asked for that and could not try: a solid is missing. */
  blind = false;
  /** Why there is no pose at `at`, as the solver says it. */
  none = null;
  /** What went wrong with the asking itself. */
  failed = null;
  /** 1 or −1 while it plays, 0 otherwise. */
  way = 0;
  /** Whether a hand has the slider. */
  held = false;
  /** What is on its way for `at`: its `pose`, or how the `solids` meet there. */
  waits = null;
  times = 'x1';
  asked = 0;
  tries = 0;
  /** Where a play broke off for want of a pose, the reason. */
  ends = null;
  known = new Map();
  /** Where the project `id` was looked at last, for when it has a mechanism again. */
  left = null;

  /** `about` has `lane`, `version()` of the project, and `stale()` for when it went on. */
  constructor(about) {
    super();
    this.about = about;
  }

  tell() {
    this.dispatchEvent(new Event('change'));
  }

  get facts() {
    return this.of?.facts ?? null;
  }
  get range() {
    const { from, to } = this.facts.driver;
    return [from, to];
  }
  /** How far apart the poses are that it plays through, degrees. */
  get step() {
    const [from, to] = this.range;
    return Math.max(1, (to - from) / (MOST - 1));
  }
  /** Where the parts are placed, if the driver gets there. */
  get home() {
    const { placedAngle: a } = this.facts;
    const [from, to] = this.range;
    // A turn off by rounding is none.
    return typeof a === 'number' && a >= from - 1e-6 && a <= to + 1e-6 ? within(a, this.range) : null;
  }
  /** Whether the pose shown is the one the parts are placed in. */
  get placed() {
    const { home, pose } = this;
    return home !== null && pose !== null && Math.abs(pose.angle - home) <= SAME;
  }
  /** Whether the pose shown is the one asked for, to the last digit. */
  get exact() {
    return this.pose !== null && Math.abs(this.pose.angle - this.at) <= SAME;
  }
  get speed() {
    const all = speeds(this.facts.driver);
    return (all.find((s) => s.id === this.times) ?? all[0]).speed;
  }

  /**
   * Goes over to the content `which`, or to none. One and the same is only taken note of; another of
   * the same project is looked at where the one before was, as far as its driver gets there.
   */
  follow(which, first = null) {
    const { of } = this;
    if (which && of && which.id === of.id && which.contentHash === of.contentHash) {
      this.of = which;
      return;
    }
    this.halt();
    if (of) this.left = { id: of.id, at: this.at };
    const stays = which && this.left?.id === which.id ? this.left.at : null;
    Object.assign(this, { of: which, grid: [], at: null, pose: null, tried: null, blind: false, none: null, failed: null, held: false, waits: null, tries: 0 });
    if (!which) return void this.tell();
    this.grid = this.known.get(which.contentHash) ?? [];
    this.at = within(first ?? stays ?? this.home ?? this.range[0], this.range);
    if (!this.grid.length) this.sweep();
    this.rest(this.at);
  }

  /** Whether the content `of` is the one that is looked at. */
  still(of) {
    return this.of?.contentHash === of.contentHash && this.of.id === of.id;
  }

  /** Whether an answer `v` is of that content too. */
  mine(v, of) {
    return this.still(of) && v.id === of.id && v.contentHash === of.contentHash;
  }

  body(more) {
    const { of, about } = this;
    return { version: about.version(), contentHash: of.contentHash, ...of.of, lane: `${about.lane} motion`, ...more };
  }

  /** Asks for the poses to play through. */
  async sweep() {
    const { of } = this;
    const [from, to] = this.range;
    this.filling?.abort();
    const mine = new AbortController();
    this.filling = mine;
    try {
      const v = await solve(of.id, { ...this.body({ range: { from, to, step: this.step } }), lane: `${this.about.lane} range` }, mine.signal);
      if (!this.mine(v, of)) return;
      this.grid = v.poses;
      this.tries = 0;
      this.known.set(of.contentHash, v.poses);
      // A few contents are gone back and forth between; no more are kept.
      if (this.known.size > 6) this.known.delete(this.known.keys().next().value);
      this.tell();
    } catch (e) {
      if (e.name === 'AbortError' || !this.still(of)) return;
      if (this.passing(e, of, () => this.sweep())) return;
      this.failed = e.message;
      this.tell();
    }
  }

  /** Whether `e` goes by itself: the project went on, which is read again, or the kernel was asked
   * for something else first. Then `again` asks anew, where the content is still the one looked at. */
  passing(e, of, again) {
    if (!['conflict', 'stale_content', 'superseded'].includes(e.code) || this.tries >= 5) return false;
    this.tries += 1;
    const read = e.code === 'superseded' ? null : this.about.stale();
    Promise.resolve(read).catch(() => {}).then(() => new Promise((r) => setTimeout(r, 150))).then(() => this.still(of) && again());
    return true;
  }

  /** Which of the poses it plays through is nearest to the angle `a`. */
  nth(a) {
    return within(Math.round((a - this.range[0]) / this.step), [0, this.grid.length - 1]);
  }

  /** The solved pose nearest to the angle `a`, with a reason in place of one where there is none. */
  near(a) {
    return this.grid[this.nth(a)] ?? null;
  }

  // A hand on the slider.

  /** Goes along with the slider: the nearest solved pose at once, and the very one as it comes. */
  drag(a) {
    this.stopped();
    this.held = true;
    this.goto(a);
    // Now and then on the way, and always for where it is by then.
    this.later ??= setTimeout(() => {
      this.later = null;
      if (this.held && !this.exact) this.ask(this.asked, false);
    }, EASE);
    this.tell();
  }

  /** Comes to rest at `a`: asks for that very pose, and how the solids meet there. */
  rest(a) {
    this.stopped();
    this.held = false;
    this.goto(a);
    this.settle();
    this.tell();
  }

  async settle() {
    const number = this.asked;
    if (this.exact && (this.tried || this.blind)) return;
    this.waits = this.exact ? 'solids' : 'pose';
    if (!this.exact && !(await this.ask(number, false))) return;
    await new Promise((r) => setTimeout(r, REST));
    if (number !== this.asked || this.none) return;
    await this.ask(number, true);
  }

  /** Looks towards `a`, and lets go of all that was asked before. */
  goto(a) {
    this.asked += 1;
    this.asking?.abort();
    this.at = within(a, this.range);
    Object.assign(this, { none: null, failed: null, waits: null });
    if (this.exact) return;
    Object.assign(this, { tried: null, blind: false });
    const p = this.near(this.at);
    // Where the nearest has none, what is shown stays until the solver has said so of this one.
    if (p?.solved) this.pose = p;
  }

  /** Asks for the pose at `at`, with the solids tried or without. Whether it came in time. */
  async ask(number, geometry) {
    const { of, at } = this;
    const mine = new AbortController();
    this.asking = mine;
    this.waits = geometry ? 'solids' : 'pose';
    try {
      const v = await solve(of.id, this.body({ angles: [at], geometry }), mine.signal);
      const [p] = v.poses;
      // An answer for another content, or for where the slider was, is let go.
      if (number !== this.asked || !this.mine(v, of) || Math.abs(p.angle - at) > SAME) return false;
      this.tries = 0;
      if (p.solved) Object.assign(this, { pose: p, none: null, tried: p.geometry ?? null, blind: geometry && !p.geometry });
      else Object.assign(this, { none: p.problem, tried: null });
      // At rest the solids are tried next.
      this.waits = p.solved && !geometry && !this.held ? 'solids' : null;
      this.tell();
      return true;
    } catch (e) {
      if (e.name === 'AbortError' || number !== this.asked || !this.still(of)) return false;
      if (this.passing(e, of, () => number === this.asked && this.settle())) return false;
      this.waits = null;
      this.failed = e.message;
      this.tell();
      return false;
    }
  }

  // Playing.

  /** Plays on in the direction `way`, from the other end where it is at one. */
  play(way) {
    if (!this.grid.length) return;
    this.stopped();
    this.asked += 1;
    this.asking?.abort();
    const [from, to] = this.range;
    const [start, end] = way > 0 ? [from, to] : [to, from];
    let place = Math.abs(this.at - end) <= SAME ? start : this.at;
    Object.assign(this, { way, held: false, waits: null, tried: null, blind: false, none: null, failed: null });
    const run = {};
    this.run = run;
    let k = this.nth(place);
    let last = performance.now();
    const step = (now) => {
      if (this.run !== run) return;
      // A page that was away does not leap on.
      const passed = Math.min(0.1, Math.max(0, now - last) / 1000);
      last = now;
      place = within(place + way * this.speed * passed, this.range);
      // A late frame goes on by several poses. None of them is passed over: one without a pose ends
      // the way, whatever there is beyond it.
      const to = this.nth(place);
      while (k !== to && this.grid[k].solved && this.grid[k + way].solved) k += way;
      const p = this.grid[k];
      const none = [p, this.grid[k + way]].find((x) => x && !x.solved);
      if (!p.solved || (k !== to && none)) {
        // The way ends here: it rests where there was a pose last, and the reason is told.
        this.rest(p.solved ? p.angle : this.pose?.angle ?? this.at);
        this.ends = none.problem;
        this.tell();
        return;
      }
      if (p !== this.pose || this.at !== p.angle) {
        this.pose = p;
        this.at = p.angle;
        this.tell();
      }
      if (place === end) this.rest(end);
      else requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
    this.tell();
  }

  /** Stops where it is, and has the solver say what is there. */
  pause() {
    if (this.way) this.rest(this.at);
  }

  toggle(way) {
    if (this.way === way) this.pause();
    else this.play(way);
  }

  /** No longer plays, and waits for nothing it asked for on the way. */
  stopped() {
    this.run = null;
    this.way = 0;
    this.ends = null;
  }

  halt() {
    this.stopped();
    this.asked += 1;
    this.asking?.abort();
    this.filling?.abort();
  }
}
