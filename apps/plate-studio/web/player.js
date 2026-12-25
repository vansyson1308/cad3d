// A light trace played back sample by sample: a slider, a graph, and what the LED does, all from the
// one number `sample`. The outputs are the file's own; nothing here works one out. The pace is for
// the eye alone.

import { h, icon, s } from './dom.js';
import { writes } from './line.js';

const PACE = 700;
const [H, LEFT, RIGHT, TOP, FOOT] = [128, 74, 14, 10, 18];
const on = (v) => (v ? 'BẬT' : 'TẮT');

/** The two thresholds of `t` as lines up to `end`, each named on its own side. */
function thresholds(t, y, end) {
  const line = (v, text, up) => [
    s('line', { class: 'threshold', x1: LEFT, x2: end, y1: y(v), y2: y(v) }),
    s('text', { class: 'threshold-name', x: LEFT - 6, y: y(v) + (up ? -1 : 1), 'text-anchor': 'end', 'dominant-baseline': up ? 'auto' : 'hanging', text }),
  ];
  return [...line(t.offAtOrAbove, `tắt từ ${t.offAtOrAbove}`, true), ...line(t.onBelow, `bật dưới ${t.onBelow}`, false)];
}

/** Tells of `sample` when the sample shown is another, and of `choose` when a trace is. */
export class Player extends EventTarget {
  all = [];
  after = null;
  before = null;
  sample = 1;

  constructor(host, bringIn) {
    super();
    this.host = host;
    this.pick = { after: this.select('after', 'Trace'), before: this.select('before', 'So với bản trước') };
    this.file = writes(h('input', { type: 'file', accept: '.json,application/json', class: 'sr', id: 'trace-file', onchange: () => {
      const [f] = this.file.files;
      if (f) bringIn(f);
      this.file.value = '';
    } }));
    this.badge = h('strong', { class: 'badge', id: 'trace-label' });
    this.play = h('button', { type: 'button', class: 'plain small', id: 'trace-play', onclick: () => this.toggle() });
    this.slider = h('input', { type: 'range', id: 'trace-sample', min: 1, max: 1, step: 1, 'aria-label': 'Mẫu', oninput: () => {
      this.stop();
      this.go(Number(this.slider.value));
    } });
    this.now = h('p', { class: 'now', id: 'trace-now', role: 'status' });
    this.graph = h('div', { class: 'graph' });
    this.table = h('details', { class: 'numbers' });
    this.notes = h('p', { class: 'mute small-print' });
    host.append(
      h('div', { class: 'player-row' },
        this.badge,
        h('label', { class: 'choose', for: 'trace-after' }, h('span', { text: 'Trace' }), this.pick.after),
        h('label', { class: 'choose', for: 'trace-before' }, h('span', { text: 'So với' }), this.pick.before),
        h('label', { class: 'plain small as-button', for: 'trace-file', text: 'Nạp tệp trace…' }), this.file),
      h('div', { class: 'player-row' }, this.play, this.slider, this.now),
      this.graph,
      h('div', { class: 'player-row foot' }, this.notes, this.table),
    );
    // Drawn as wide as there is room, so that its letters keep their size.
    new ResizeObserver(() => {
      if (this.after && this.graph.clientWidth !== this.wide) this.show();
    }).observe(this.graph);
    this.show();
  }

  select(id, name) {
    return h('select', { id: `trace-${id}`, 'aria-label': name, onchange: (e) => {
      this.choose({ [id]: e.target.value || null });
      this.dispatchEvent(new Event('choose'));
    } });
  }

  trace(id) {
    return this.all.find((t) => t.id === id) ?? null;
  }

  /** Whether two traces were made from the very same readings. */
  static alike(a, b) {
    return a.samples.length === b.samples.length && a.samples.every((v, i) => v === b.samples[i]);
  }

  load(all) {
    this.all = all;
    this.choose({});
  }

  /** Puts traces in their places by id. One that cannot be compared is not put beside the other. */
  choose({ after = this.after?.id, before = this.before?.id, sample = this.sample }) {
    this.after = this.trace(after);
    const b = this.trace(before);
    this.before = b && this.after && b.id !== this.after.id && Player.alike(this.after, b) ? b : null;
    const most = this.after?.samples.length ?? 1;
    // The number may come from an address someone wrote.
    this.sample = Math.min(Math.max(1, Math.round(sample) || 1), most);
    if (!this.after) this.stop();
    this.show();
  }

  go(sample) {
    if (!this.after || sample === this.sample) return;
    this.sample = Math.min(Math.max(1, sample), this.after.samples.length);
    this.show();
  }

  toggle() {
    if (this.timer) return this.stop();
    if (this.sample === this.after.samples.length) this.go(1);
    this.timer = setInterval(() => {
      if (this.sample === this.after.samples.length) this.stop();
      else this.go(this.sample + 1);
    }, PACE);
    this.show();
    return undefined;
  }

  stop() {
    clearInterval(this.timer);
    this.timer = null;
    this.button();
  }

  button() {
    this.play.replaceChildren(icon(this.timer ? 'pause' : 'play'), this.timer ? 'Dừng' : 'Phát lại');
    this.play.disabled = !this.after;
  }

  /** Whether the LED is on in the sample shown, or null without a trace. */
  get lit() {
    return this.after ? this.after.outputs[this.sample - 1] === 1 : null;
  }

  show() {
    const { after: t, before: b, sample: n } = this;
    const name = (x) => `${x.onBelow}/${x.offAtOrAbove} • đổi ${x.changes} lần • ${x.id.slice(2, 8)}`;
    this.pick.after.replaceChildren(
      h('option', { value: '', text: this.all.length ? 'Chọn trace' : 'Chưa có trace' }),
      ...this.all.map((x) => h('option', { value: x.id, text: `${name(x)}${x.source === 'fixture' ? ' (thử)' : ''}` })),
    );
    this.pick.after.value = t?.id ?? '';
    this.pick.before.replaceChildren(
      h('option', { value: '', text: 'Không so' }),
      ...this.all.filter((x) => x.id !== t?.id).map((x) => {
        const can = t !== null && Player.alike(t, x);
        return h('option', { value: x.id, disabled: !can, text: `${name(x)}${can ? '' : ' (khác chuỗi mẫu)'}` });
      }),
    );
    this.pick.before.value = b?.id ?? '';
    this.pick.before.disabled = !t;
    this.host.classList.toggle('is-empty', !t);
    this.badge.hidden = !t;
    this.badge.textContent = [t, b].some((x) => x?.source === 'fixture') ? 'Dữ liệu thử' : t?.label ?? '';
    this.badge.classList.toggle('is-test', [t, b].some((x) => x?.source === 'fixture'));
    this.slider.disabled = !t;
    this.slider.max = t?.samples.length ?? 1;
    this.slider.value = n;
    this.button();
    if (t) {
      const [i, state] = [n - 1, on(t.outputs[n - 1])];
      this.slider.setAttribute('aria-valuetext', `Mẫu ${n}, ánh sáng ${t.samples[i]}, đèn ${state}`);
      this.now.replaceChildren(
        `Mẫu ${n}/${t.samples.length} • ánh sáng ${t.samples[i]} • `,
        ...(b ? [`trước ${on(b.outputs[i])} → sau `] : ['đèn ']),
        h('strong', { class: t.outputs[i] ? 'is-lit' : '', text: state }),
      );
    } else {
      this.now.textContent = 'Nạp tệp hsa.light-trace để xem đèn phản hồi theo mô phỏng.';
    }
    this.notes.textContent = t
      ? `${t.source === 'fixture' ? 'Trace viết tay để thử, không do firmware tạo ra.' : 'Phát lại một lần mô phỏng firmware.'} Thang ánh sáng quy ước 0–100, không phải số ADC. Nhịp phát chỉ để nhìn.`
      : '';
    this.graph.replaceChildren(...(t ? [this.draw(t, b, n)] : []));
    this.numbers(t, b);
    if (this.told !== `${t?.id} ${n}`) {
      this.told = `${t?.id} ${n}`;
      this.dispatchEvent(new Event('sample'));
    }
  }

  /** The readings over the samples, the two thresholds, and below them the LED on the same steps. */
  draw(t, b, n) {
    const count = t.samples.length;
    this.wide = this.graph.clientWidth;
    const W = Math.max(300, this.wide);
    const step = (W - LEFT - RIGHT) / count;
    const x = (i) => LEFT + step * (i + 0.5);
    const y = (v) => TOP + (H - TOP - FOOT) * (1 - v / 100);
    const rows = b ? [['Trước', b], ['Sau', t]] : [['Đèn PB5', t]];
    const tall = H + rows.length * 24 + 2;
    const low = H - FOOT;
    const svg = s('svg', { viewBox: `0 0 ${W} ${tall}`, class: 'trace', role: 'img', 'aria-label': `Ánh sáng và đèn theo ${count} mẫu. Đèn đổi ${t.changes} lần.` });
    svg.append(
      s('rect', { class: 'column', x: LEFT + step * (n - 1), y: TOP, width: step, height: tall - TOP }),
      ...[0, 100].map((v) => s('line', { class: 'grid', x1: LEFT, x2: W - RIGHT, y1: y(v), y2: y(v) })),
      ...[0, 100].map((v) => s('text', { class: 'tick', x: LEFT - 6, y: y(v), 'text-anchor': 'end', 'dominant-baseline': 'central', text: v })),
      ...thresholds(t, y, W - RIGHT),
      s('polyline', { class: 'light', points: t.samples.map((v, i) => `${x(i)},${y(v)}`).join(' ') }),
      ...t.samples.map((v, i) => s('circle', { class: i === n - 1 ? 'dot on' : 'dot', cx: x(i), cy: y(v), r: i === n - 1 ? 6 : 4 })),
      ...t.samples.map((_, i) => s('text', { class: i === n - 1 ? 'tick on' : 'tick', x: x(i), y: low + 12, 'text-anchor': 'middle', text: i + 1 })),
    );
    rows.forEach(([name, one], r) => {
      const top = H + 2 + r * 24;
      svg.append(s('text', { class: 'row-name', x: LEFT - 6, y: top + 10, 'text-anchor': 'end', 'dominant-baseline': 'central', text: name }));
      one.outputs.forEach((v, i) => {
        const cell = s('g', { class: `cell${v ? ' is-lit' : ''}${i === n - 1 ? ' on' : ''}` },
          s('rect', { x: LEFT + step * i + 1, y: top, width: step - 2, height: 20, rx: 3 }),
          s('text', { x: x(i), y: top + 10.5, 'text-anchor': 'middle', 'dominant-baseline': 'central', text: v }));
        svg.append(cell);
      });
    });
    // The whole height of a sample is its target.
    t.samples.forEach((v, i) => {
      const says = [`Mẫu ${i + 1}: ánh sáng ${v}`, ...(b ? [`trước ${on(b.outputs[i])}`, `sau ${on(t.outputs[i])}`] : [`đèn ${on(t.outputs[i])}`])];
      svg.append(s('rect', { class: 'reach', 'data-sample': i + 1, x: LEFT + step * i, y: 0, width: step, height: tall, onclick: () => {
        this.stop();
        this.go(i + 1);
      } }, s('title', { text: says.join(', ') })));
    });
    return svg;
  }

  numbers(t, b) {
    this.table.hidden = !t;
    if (!t) return;
    const cell = (v) => h('td', { class: 'num', text: v });
    this.table.replaceChildren(
      h('summary', { text: 'Bảng số' }),
      h('table', {},
        h('thead', {}, h('tr', {}, ...['Mẫu', 'Ánh sáng', ...(b ? ['PB5 trước', 'PB5 sau'] : ['PB5'])].map((x) => h('th', { class: 'num', text: x })))),
        h('tbody', {}, ...t.samples.map((v, i) => h('tr', {}, cell(i + 1), cell(v), ...(b ? [cell(b.outputs[i])] : []), cell(t.outputs[i])))),
      ),
    );
  }
}
