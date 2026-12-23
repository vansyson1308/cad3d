// A segment trace played back sample by sample: which bars show their light side, and how far the
// ones that change have turned. The masks are the file's own; the digit that was sent is shown
// beside them and never stands in for them. The pace is for the eye alone.

import { NAMES, eased, into, letters, lit, pose } from './bars.js';
import { h, icon, s } from './dom.js';
import { show } from './number.js';

/** How long a turn takes, and how long the digit then stands, in ms. */
const [TURN, REST] = [700, 500];
const still = matchMedia('(prefers-reduced-motion: reduce)');

/** A digit as its mask draws it, small. */
function glyph(mask) {
  const [w, tall] = [18, 32];
  const at = [[4, 1, 10, 3], [15, 4, 3, 10], [15, 18, 3, 10], [4, 28, 10, 3], [0, 18, 3, 10], [0, 4, 3, 10], [4, 14.5, 10, 3]];
  return s('svg', { viewBox: `0 0 ${w} ${tall}`, class: 'glyph', 'aria-hidden': 'true' },
    ...at.map(([x, y, width, height], k) => s('rect', { x, y, width, height, rx: 1.2, class: lit(mask, k) ? 'is-lit' : '' })));
}

/** Tells of `pose` when a bar stands otherwise, `rest` when the bars have come to a stand, and
 * `choose` when another trace is shown. */
export class SegmentPlayer extends EventTarget {
  all = [];
  trace = null;
  sample = 1;
  turn = 180;

  constructor(host, bringIn) {
    super();
    this.host = host;
    this.pick = h('select', { id: 'trace-after', 'aria-label': 'Trace', onchange: () => {
      this.choose({ trace: this.pick.value || null, sample: 1 });
      this.dispatchEvent(new Event('choose'));
    } });
    this.file = h('input', { type: 'file', accept: '.json,application/json', class: 'sr', id: 'trace-file', onchange: () => {
      const [f] = this.file.files;
      if (f) bringIn(f);
      this.file.value = '';
    } });
    this.badge = h('strong', { class: 'badge', id: 'trace-label' });
    this.play = h('button', { type: 'button', class: 'plain small', id: 'trace-play', onclick: () => this.toggle() });
    this.slider = h('input', { type: 'range', id: 'trace-sample', min: 1, max: 1, step: 1, 'aria-label': 'Mẫu', oninput: () => {
      this.stop();
      this.go(Number(this.slider.value));
    } });
    this.now = h('p', { class: 'now', id: 'trace-now', role: 'status' });
    this.way = h('input', { type: 'range', id: 'turn', min: 0, max: 180, step: 1, 'aria-label': 'Góc lật', oninput: () => {
      this.stop();
      this.go(this.sample, Number(this.way.value));
    } });
    this.angle = h('output', { id: 'turn-now', for: 'turn' });
    this.who = h('span', { class: 'mute', id: 'turn-who' });
    this.warning = h('p', { class: 'odd', id: 'odd', role: 'status', hidden: true });
    this.strip = h('ol', { class: 'strip', id: 'strip', 'aria-label': 'Các mẫu' });
    this.notes = h('p', { class: 'mute small-print' });
    host.append(
      h('div', { class: 'player-row' },
        this.badge,
        h('label', { class: 'choose', for: 'trace-after' }, h('span', { text: 'Trace' }), this.pick),
        h('label', { class: 'plain small as-button', for: 'trace-file', text: 'Nạp tệp trace…' }), this.file),
      h('div', { class: 'player-row' }, this.play, this.slider, this.now),
      h('div', { class: 'player-row' }, h('label', { class: 'turn-name', for: 'turn', text: 'Góc lật' }), this.way, this.angle, this.who),
      this.warning,
      this.strip,
      h('div', { class: 'player-row foot' }, this.notes),
    );
    this.show();
  }

  /** The masks before and in the sample shown. */
  get masks() {
    const { trace: t, sample: n } = this;
    return t ? { before: t.masks[n - 2] ?? null, mask: t.masks[n - 1] } : null;
  }

  get angles() {
    const m = this.masks;
    // Without a trace every bar shows its light side, as an eight.
    return m ? pose(m.before, m.mask, this.turn) : NAMES.map(() => 0);
  }

  /** The bars that turn on the way to the sample shown. */
  get turning() {
    const m = this.masks;
    return m && m.before !== null ? NAMES.filter((_, k) => lit(m.before, k) !== lit(m.mask, k)) : [];
  }

  /** Takes in the traces there are now. What is shown of one that is still there stays as it is. */
  load(all) {
    this.all = all;
    if (this.trace && !all.some((t) => t.id === this.trace.id)) this.choose({ trace: null, sample: 1 });
    else this.show();
  }

  choose({ trace = this.trace?.id, sample = this.sample, turn = 180 }) {
    this.stop();
    this.trace = this.all.find((t) => t.id === trace) ?? null;
    const most = this.trace?.masks.length ?? 1;
    // The numbers may come from an address someone wrote.
    this.sample = Math.min(Math.max(1, Math.round(sample) || 1), most);
    this.turn = Math.min(Math.max(0, Number.isFinite(turn) ? turn : 180), 180);
    this.show(true);
  }

  /** Shows `sample` with the bars that change turned by `turn`. */
  go(sample, turn = 180, rest = true) {
    if (!this.trace) return;
    const next = Math.min(Math.max(1, sample), this.trace.masks.length);
    if (next === this.sample && turn === this.turn) {
      if (rest) this.dispatchEvent(new Event('rest'));
      return;
    }
    this.sample = next;
    this.turn = turn;
    this.show(rest);
  }

  toggle() {
    if (this.playing) return this.stop(true);
    this.playing = true;
    // From the end it begins anew; from anywhere else it goes on.
    if (this.sample === this.trace.masks.length && this.turn === 180) this.go(1, 180, false);
    let since = performance.now() - TURN * (this.turn < 180 ? into(this.turn / 180) : 1);
    const step = (at) => {
      if (!this.playing) return;
      const passed = at - since;
      if (passed < TURN) {
        this.go(this.sample, still.matches ? 180 : 180 * eased(Math.max(0, passed / TURN)), false);
      } else if (passed < TURN + REST) {
        this.go(this.sample, 180, false);
      } else if (this.sample === this.trace.masks.length) {
        this.stop(true);
        return;
      } else {
        since = at;
        this.go(this.sample + 1, still.matches ? 180 : 0, false);
      }
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
    this.button();
    return undefined;
  }

  stop(tell = false) {
    const was = this.playing;
    this.playing = false;
    this.button();
    if (!tell || !was) return;
    // Paused between two degrees the bars settle on the nearer one, the angle that is then said,
    // tried and put into the address.
    if (this.turn !== Math.round(this.turn)) {
      this.turn = Math.round(this.turn);
      this.show();
    }
    this.dispatchEvent(new Event('rest'));
  }

  button() {
    this.play.replaceChildren(icon(this.playing ? 'pause' : 'play'), this.playing ? 'Dừng' : 'Phát lại');
    this.play.disabled = !this.trace;
  }

  show(rest = false) {
    const { trace: t, sample: n, turning } = this;
    const key = `${t?.id} ${n} ${this.all.length}`;
    if (this.shown !== key) {
      this.shown = key;
      this.whole();
    }
    this.way.disabled = turning.length === 0;
    this.way.value = this.turn;
    // On the way only whole degrees can be read; an angle someone asked for is said as it is.
    const said = show(this.turn, this.playing ? 0 : 3);
    this.angle.textContent = `${said}°`;
    this.way.setAttribute('aria-valuetext', `${said} độ`);
    this.dispatchEvent(new Event('pose'));
    if (rest) this.dispatchEvent(new Event('rest'));
  }

  /** All that depends on the trace and the sample, but not on the angle. */
  whole() {
    const { trace: t, sample: n, turning } = this;
    const name = (x) => `${x.digits.join('')} • ${x.id.slice(2, 8)}${x.source === 'fixture' ? ' (thử)' : ''}`;
    this.pick.replaceChildren(h('option', { value: '', text: this.all.length ? 'Chọn trace' : 'Chưa có trace' }), ...this.all.map((x) => h('option', { value: x.id, text: name(x) })));
    this.pick.value = t?.id ?? '';
    this.host.classList.toggle('is-empty', !t);
    this.badge.hidden = !t;
    this.badge.textContent = t?.label ?? '';
    this.badge.classList.toggle('is-test', t?.source === 'fixture');
    this.slider.disabled = !t;
    this.slider.max = t?.masks.length ?? 1;
    this.slider.value = n;
    this.button();
    this.who.textContent = !t ? '' : n === 1 ? 'mẫu đầu, chưa thanh nào lật' : turning.length ? `đang lật: ${turning.join(', ')}` : 'mặt nạ như mẫu trước, không lật';
    if (!t) {
      this.now.textContent = 'Nạp tệp hsa.segment-trace để xem các thanh lật theo mô phỏng.';
      this.warning.hidden = true;
      this.drawn = null;
      this.strip.replaceChildren();
      this.notes.textContent = '';
      return;
    }
    const [digit, mask] = [t.digits[n - 1], t.masks[n - 1]];
    this.slider.setAttribute('aria-valuetext', `Mẫu ${n}, gửi số ${digit}, sáng ${letters(mask)}`);
    this.now.replaceChildren(`Mẫu ${n}/${t.masks.length} • gửi số ${digit} • mặt nạ ${mask} • sáng `, h('strong', { class: mask ? 'is-lit' : '', text: letters(mask) }));
    const odd = t.unlikeDigits.includes(n);
    this.warning.hidden = !odd;
    this.warning.textContent = odd ? `Mặt nạ ${mask} khác hình quen thuộc của số ${digit}. Đang hiện đúng mặt nạ quan sát được.` : '';
    if (this.drawn !== t) this.lay(t);
    const cells = [...this.strip.querySelectorAll('button')];
    cells.forEach((b, i) => (i === n - 1 ? b.setAttribute('aria-current', 'true') : b.removeAttribute('aria-current')));
    const { offsetLeft: at, offsetWidth: wide } = cells[n - 1].parentElement;
    const { scrollLeft: from, clientWidth: seen } = this.strip;
    if (at < from) this.strip.scrollLeft = at;
    else if (at + wide > from + seen) this.strip.scrollLeft = at + wide - seen;
    this.notes.textContent = `${t.source === 'fixture' ? 'Trace viết tay để thử, không do firmware tạo ra.' : 'Phát lại một lần mô phỏng firmware.'} Hình nhỏ vẽ theo mặt nạ trong tệp, số bên dưới là chữ số đã gửi. Nhịp phát chỉ để nhìn.`;
  }
  /** A cell for every sample: the shape of its mask over the digit that was sent. */
  lay(t) {
    this.drawn = t;
    this.strip.replaceChildren(...t.masks.map((m, i) => {
      const strange = t.unlikeDigits.includes(i + 1);
      return h('li', {}, h('button', { type: 'button', 'data-sample': i + 1, class: strange ? 'is-odd' : '',
        'aria-label': `Mẫu ${i + 1}: gửi số ${t.digits[i]}, mặt nạ ${m}, sáng ${letters(m)}${strange ? ', khác hình quen thuộc' : ''}`,
        onclick: () => {
          this.stop();
          this.go(i + 1);
        } }, h('small', { text: i + 1 }), glyph(m), h('span', { text: `${t.digits[i]}${strange ? ' !' : ''}` })));
    }));
  }
}
