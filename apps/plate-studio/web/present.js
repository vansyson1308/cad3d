// The digit presented on a whole screen: the picture, what the trace says beside it and the player
// below, in a frame of 16:9, with keys of its own. The page is the same one, so whatever plays or is
// typed stays as it is.

import { $ } from './dom.js';

/** Where a key belongs to what has the keyboard, and not to the presentation. */
function own({ key, target }) {
  const at = target.closest?.('input, select, textarea, dialog, summary, button, a');
  if (!at) return false;
  if (at.matches('button, a')) return [' ', 'Enter'].includes(key);
  // A box is ticked with the space bar, and a slider moved along its line; no more is theirs.
  if (at.matches('[type="checkbox"]')) return key === ' ';
  if (at.matches('[type="range"]')) return ['ArrowLeft', 'ArrowRight', 'Home', 'End', 'PageUp', 'PageDown'].includes(key);
  return true;
}

/** Tells of `change` when it begins or ends. */
export class Present extends EventTarget {
  on = false;
  dark = true;

  constructor(player, model) {
    super();
    Object.assign(this, { player, model });
    $('present').addEventListener('click', () => this.turn(true));
    $('leave').addEventListener('click', () => this.turn(false));
    $('ground').addEventListener('click', () => this.shade(!this.dark));
    this.keys = {
      ' ': () => player.trace && player.toggle(),
      ArrowLeft: () => this.step(-1),
      ArrowRight: () => this.step(1),
      ArrowUp: () => this.tilt(5),
      ArrowDown: () => this.tilt(-5),
      Home: () => this.step(-Infinity),
      End: () => this.step(Infinity),
      1: () => model.look('top'),
      2: () => model.look('show'),
      n: () => this.shade(!this.dark),
      Escape: () => this.turn(false),
    };
    // Before the picture hears of them: there the arrows turn the eye.
    addEventListener('keydown', (e) => {
      if (!this.on || e.ctrlKey || e.metaKey || e.altKey || document.querySelector('dialog[open]')) return;
      const act = this.keys[e.key.length === 1 ? e.key.toLowerCase() : e.key];
      if (!act || (e.key !== 'Escape' && own(e))) return;
      e.preventDefault();
      e.stopPropagation();
      act();
    }, true);
  }

  step(by) {
    const { player } = this;
    if (!player.trace) return;
    player.stop();
    player.go(player.sample + by);
  }

  tilt(by) {
    const { player } = this;
    if (!player.turning.length) return;
    player.stop(true);
    player.go(player.sample, Math.min(180, Math.max(0, player.turn + by)));
  }

  shade(dark) {
    this.dark = dark;
    this.draw();
  }

  turn(on) {
    if (on === this.on) return;
    this.on = on;
    const { model } = this;
    if (on) this.eye = { ...model.cam };
    this.draw();
    if (on) model.look('show');
    // Back on the page the eye is where the user had left it.
    else model.see(this.eye);
    $(on ? 'trace-play' : 'present').focus({ preventScroll: true });
    $('live').textContent = on ? 'Đang trình chiếu. Phím Esc để thoát.' : 'Đã thoát trình chiếu.';
    this.dispatchEvent(new Event('change'));
  }

  draw() {
    const { on, dark } = this;
    document.body.classList.toggle('presenting', on);
    document.body.classList.toggle('on-dark', on && dark);
    $('board').hidden = !on;
    for (const id of ['leave', 'ground']) $(id).hidden = !on;
    $('ground').textContent = dark ? 'Nền sáng' : 'Nền tối';
  }
}
