// The figures of a project made of several solids and what is found of them, as the panels at its
// sides show them; and what of it only a LightDock has.

import { h, icon, kept, mark } from './dom.js';
import { format, parse, show } from './number.js';

const MEASURED = 'Đã đo trên linh kiện thật';

/**
 * The figures of a LightDock, group by group: `of` which paths, by which `names`, and the `checks`
 * under them. A `part` is an illustration until it is marked as measured.
 */
export const DOCK = [
  { id: 'shell', title: 'Vỏ', of: ['shell.width', 'shell.depth', 'shell.height', 'shell.corner', 'shell.wall', 'shell.floor'], names: ['Rộng', 'Sâu', 'Cao', 'Góc', 'Thành', 'Đáy'], checks: [['locks.footprint', 'Khóa rộng và sâu với AI']] },
  { id: 'opening', title: 'Lỗ đầu cắm', of: ['opening.width', 'opening.height', 'opening.y', 'opening.z'], names: ['Rộng', 'Cao', 'Tâm Y', 'Tâm Z'], two: true },
  { id: 'lid', title: 'Nắp', of: ['lid.thickness', 'lid.lipDepth', 'lid.lipWidth', 'lid.gap', 'lid.ledWindow', 'lid.sensorHole'], names: ['Dày', 'Gờ sâu', 'Gờ dày', 'Khe gờ', 'Cửa sổ LED Ø', 'Lỗ cảm biến Ø'] },
  { id: 'mount', title: 'Đặt bo mạch', of: ['mount.x', 'mount.y', 'mount.standoff', 'mount.post'], names: ['Tâm X', 'Tâm Y', 'Trụ cao', 'Trụ Ø'], two: true },
  { id: 'board', title: 'Bao hình bo mạch', part: true, of: ['board.length', 'board.width', 'board.height'], names: ['Dài', 'Rộng', 'Cao'], checks: [['measured.board', MEASURED]] },
  { id: 'plug', title: 'Bao hình đầu cắm', part: true, of: ['plug.width', 'plug.height', 'plug.reach', 'plug.y', 'plug.z'], names: ['Rộng', 'Cao', 'Dài', 'Y trên bo', 'Z trên bo'], checks: [['measured.plug', MEASURED]] },
  { id: 'led', title: 'LED • status_led • PB5', part: true, of: ['led.diameter', 'led.height', 'led.x', 'led.y'], names: ['Ø', 'Cao', 'X trên bo', 'Y trên bo'], two: true, checks: [['measured.led', MEASURED]] },
  { id: 'sensor', title: 'Cảm biến • ADC0', part: true, of: ['sensor.diameter', 'sensor.height', 'sensor.x', 'sensor.y'], names: ['Ø', 'Cao', 'X trên bo', 'Y trên bo'], two: true, checks: [['measured.sensor', MEASURED]] },
  { id: 'rules', title: 'Khoảng cách yêu cầu', of: ['rules.minClearance', 'rules.minLidGap', 'rules.minWall'], names: ['Khe chi tiết', 'Khe nắp', 'Thành'], checks: [['rules.sample', 'Đây là ngưỡng minh họa']] },
  { id: 'ai', title: 'Quyền của AI', of: [], names: [], checks: [['locks.components', 'Khóa kích thước và chỗ của linh kiện']] },
];

/** The fields. They keep what is typed while it is typed; the session has what it means. */
export class Inputs {
  constructor(host, session, limits, groups) {
    this.session = session;
    this.limits = limits.figures;
    this.fields = new Map();
    this.checks = new Map();
    const check = (path, text) => {
      const box = h('input', { type: 'checkbox', 'data-path': path, onchange: () => session.put(path, box.checked) });
      this.checks.set(path, box);
      return h('label', { class: 'check' }, box, h('span', { text }));
    };
    host.replaceChildren(
      h('div', { class: 'drawer-head' }, h('h2', { text: 'Số liệu' }), h('button', { type: 'button', class: 'square', 'data-close': 'inputs' }, icon('close'), h('span', { class: 'sr', text: 'Đóng' }))),
      ...groups.map((g) => {
        const soft = g.part && h('span', { class: 'tag-soft', text: 'Số minh họa, chưa đo' });
        if (g.part) this.checks.set(`soft ${g.id}`, soft);
        return h('section', { class: 'group', 'data-group': g.id },
          h('h3', {}, g.title, soft),
          g.of.length > 0 && h('div', { class: `grid${g.two ? ' two' : ''}` }, ...g.of.map((path, i) => this.field(path, g.names[i]))),
          ...(g.checks ?? []).map(([path, text]) => check(path, text)));
      }),
    );
  }

  field(path, name) {
    const [lo, hi] = this.limits[path].range;
    const id = `f-${path.replace('.', '-')}`;
    const input = h('input', { id, type: 'text', inputmode: 'decimal', autocomplete: 'off', 'data-path': path, 'aria-describedby': `${id}-why`, title: `${this.limits[path].label}: từ ${show(lo)} tới ${show(hi)} mm` });
    const box = h('span', { class: 'box' }, input, h('span', { class: 'unit', text: 'mm' }));
    const why = h('p', { class: 'why', id: `${id}-why`, hidden: true });
    const was = h('small', { class: 'was', hidden: true });
    input.addEventListener('input', () => {
      const n = parse(input.value);
      if (!n.ok) this.session.spoil(path, n.message);
      else if (n.value < lo || n.value > hi) this.session.spoil(path, `Từ ${show(lo)} tới ${show(hi)} mm.`);
      else this.session.put(path, n.value);
    });
    input.addEventListener('blur', () => {
      if (!this.session.bad.has(path)) input.value = format(this.session.value(path));
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') this.enter?.();
    });
    this.fields.set(path, { input, box, why, was });
    return h('div', { class: 'field' }, h('label', { for: id, text: name }), box, was, why);
  }

  /** Puts the figures as they are into the fields. */
  fill() {
    for (const [path, f] of this.fields) {
      // What is no figure is still being typed; so is one that reads as it is.
      const now = parse(f.input.value);
      const typing = f.input === document.activeElement && now.ok && now.value === this.session.value(path);
      if (!this.session.bad.has(path) && !typing) f.input.value = format(this.session.value(path));
    }
    this.mark();
  }

  /** Says which figures are new, and which are no figures. */
  mark() {
    const { session } = this;
    for (const [path, { input, box, why, was }] of this.fields) {
      const bad = session.bad.get(path) ?? null;
      const other = path in session.set;
      box.classList.toggle('is-new', other);
      input.setAttribute('aria-invalid', String(bad !== null));
      why.hidden = bad === null;
      why.textContent = bad ?? '';
      was.hidden = !other;
      was.textContent = other ? `đang lưu ${show(session.was(path))}` : '';
    }
    for (const [path, box] of this.checks) {
      if (path.startsWith('soft ')) box.hidden = session.value(`measured.${path.slice(5)}`);
      else box.checked = session.value(path);
    }
  }

  focus(path) {
    const input = this.fields.get(path)?.input;
    input?.focus();
    input?.select();
    input?.scrollIntoView({ block: 'center' });
  }
}

const WORDS = {
  meetsRules: ['Không thấy chỗ vướng', 'Các khối danh nghĩa không giao nhau và đạt khoảng cách đã nhập.'],
  breaksRules: ['Có chỗ chưa đạt', ''],
  noShape: ['Số liệu chưa tạo thành khối', ''],
  badFigures: ['Có số ngoài miền', ''],
};

/** What was measured, with its unit. */
export const amount = (f) => (f.unit === 'mm3' ? `${show(f.value, 2)} mm³` : `${show(f.value)} ${f.unit}`);

export const status = (e) => WORDS[e?.status] ?? ['Không soát được', ''];

/** One line of a list of things measured: whether it is `ok`, what it is and how much. */
export const line = (ok, text, small, value) => h('li', { class: ok ? 'is-ok' : 'is-bad' }, mark(ok ? 'ok' : 'rule'), h('span', {}, text, small && h('small', { text: small })), h('span', { class: 'num', text: value }));

/** Of a LightDock: the gaps, and the ways its parts come out. */
export function parted(e, { names: parts }) {
  const pairs = (e.pairs ?? []).filter((p) => p.limitMm !== undefined || !p.ok).map((p) => ({ ok: p.ok, row: line(p.ok, `${parts(p.a)} – ${parts(p.b)}`, p.limitMm === undefined ? '' : `cần ${show(p.limitMm)} mm`,
    kept(p.contact === 'overlapping' ? `giao ${show(p.sharedMm3, 2)} mm³` : `${show(p.gapMm)} mm`)) }));
  const fine = pairs.filter((p) => p.ok).map((p) => p.row);
  return [
    e.gaps && h('section', { class: 'group', id: 'gaps' }, h('h3', { text: 'Khe hở đo trên khối' }),
      h('ul', { class: 'span-list' },
        ...e.gaps.map((g) => line(g.ok, g.title, `cần ${show(g.limitMm)} mm`, kept(`${show(g.gapMm)} mm`))),
        ...pairs.filter((p) => !p.ok).map((p) => p.row)),
      fine.length > 0 && h('details', { 'data-key': 'pairs' }, h('summary', { text: `${fine.length} cặp chi tiết khác đều đạt` }), h('ul', { class: 'span-list' }, ...fine))),
    e.ways && h('section', { class: 'group', id: 'ways' }, h('h3', { text: 'Đường tháo thẳng' }),
      h('ul', { class: 'span-list' }, ...e.ways.map((w) => line(w.clear, w.title, '', w.clear ? 'thông' : `vướng ${w.hits.map((x) => `${parts(x.element)} sau ${show(x.afterMm, 1)} mm`).join(', ')}`)))),
  ];
}

/**
 * What is found: `word`, a heading and what it means, then what fails, the sections that `own` makes
 * for this kind of project, what to mind, and what nobody checked.
 */
export function drawResults(host, session, chosen, act, word, own) {
  const e = session.evaluation;
  const head = h('div', { class: 'drawer-head' }, h('h2', { text: 'Kết quả soát' }), h('button', { type: 'button', class: 'square', 'data-close': 'results' }, icon('close'), h('span', { class: 'sr', text: 'Đóng' })));
  if (!e) {
    host.replaceChildren(head, h('section', { class: 'headline stale', 'aria-busy': 'true' }, h('p', { class: 'lead', text: 'Kernel đang dựng và soát…' })));
    return;
  }
  const stale = !session.fresh && session.seen.state !== 'failed';
  const failing = e.findings.filter((f) => f.severity !== 'caution');
  const minding = e.findings.filter((f) => f.severity === 'caution');
  // `word` is what is told, more of it, and whether it is bad although nothing stands under "Phải sửa".
  const [title, more, bad] = session.seen.state === 'failed' && !e.findings.length ? ['Không soát được', session.seen.message] : word;
  const items = (all) => h('ul', { class: 'findings' }, ...all.map((f) => {
    const key = `${f.code} ${f.elements.join(' ')} ${f.title}`;
    const on = key === chosen;
    const value = f.value === undefined ? null : amount(f);
    return h('li', { class: `finding is-${f.severity}${on ? ' on' : ''}`, 'data-code': f.code, 'data-key': key },
      h('button', { type: 'button', 'aria-expanded': String(on), onclick: () => act.choose(on ? null : key) },
        mark(f.severity), h('span', { class: 'finding-title', text: f.title }), value && h('span', { class: 'finding-short', text: kept(value) })),
      on && h('div', { class: 'finding-more' }, h('p', { text: kept(f.message) }),
        act.more?.(f),
        (f.figures ?? []).length > 0 && h('p', { class: 'row' }, ...f.figures.map((p) => h('button', { type: 'button', class: 'link', onclick: () => act.field(p), text: act.label(p) })))));
  }));
  // Drawn anew, it keeps what the reader has opened in it, and where the keyboard is.
  const opened = new Set([...host.querySelectorAll('details[open]')].map((d) => d.dataset.key));
  const at = host.contains(document.activeElement) ? document.activeElement.closest('[data-key]')?.dataset.key : undefined;
  host.replaceChildren(...[
    head,
    h('section', { class: `headline${failing.length || bad || session.seen.state === 'failed' ? ' is-bad' : ''}${stale ? ' stale' : ''}`, 'aria-busy': String(stale) },
      h('p', { class: 'lead', text: failing.length ? `${title}: ${failing.length} lỗi` : title }),
      more && h('p', { class: 'mute', text: more })),
    failing.length > 0 && h('section', { class: 'group' }, h('h3', { text: 'Phải sửa' }), items(failing)),
    ...own(e, act),
    minding.length > 0 && h('section', { class: 'group' }, h('h3', { text: 'Cần nhớ' }), items(minding)),
    (e.notChecked ?? []).length > 0 && h('section', { class: 'group' }, h('details', { 'data-key': 'unchecked' }, h('summary', { text: 'Những gì chưa kiểm' }), h('ul', { class: 'plain-list' }, ...e.notChecked.map((t) => h('li', { text: t }))))),
  ].filter(Boolean));
  for (const d of host.querySelectorAll('[data-key]')) {
    if (d.matches('details')) d.open = opened.has(d.dataset.key);
    if (d.dataset.key === at) (d.matches('button') ? d : d.querySelector('button, summary')).focus({ preventScroll: true });
  }
}
