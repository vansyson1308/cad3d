// The panels round the drawing. Each `draw…` writes one of them anew from the session, and puts
// the focus back where it was.

import { clock, day, h, icon, kept, mark, who } from './dom.js';
import { folderButton, whereabouts } from './handover.js';
import { line, writes } from './line.js';
import { format, parse, show, signed } from './number.js';
import { at, put } from './session.js';
import { REASONS, STATES } from './standing.js';

const PLATE = [
  ['plate.width', 'Rộng (X)', 'Chiều rộng phôi theo X'],
  ['plate.height', 'Cao (Y)', 'Chiều cao phôi theo Y'],
  ['plate.thickness', 'Dày (Z)', 'Chiều dày phôi theo Z'],
];
const PATTERN = [
  ['pitchX', 'Bước X', 'Bước X của'],
  ['pitchY', 'Bước Y', 'Bước Y của'],
  ['diameter', 'Ø lỗ', 'Đường kính lỗ'],
  ['centerX', 'Tâm X', 'Tâm X của'],
  ['centerY', 'Tâm Y', 'Tâm Y của'],
];
const RULES = [
  ['rules.minHoleGap', 'Giữa hai lỗ', 'Vật liệu tối thiểu giữa hai lỗ'],
  ['rules.minEdgeGap', 'Từ lỗ tới mép', 'Vật liệu tối thiểu từ lỗ tới mép'],
];
/** What a field is called, for the steps back and for the links from a finding. */
export const NAMES = {
  'plate.width': 'Chiều rộng phôi',
  'plate.height': 'Chiều cao phôi',
  'plate.thickness': 'Chiều dày phôi',
  'rules.minHoleGap': 'Ngưỡng giữa hai lỗ',
  'rules.minEdgeGap': 'Ngưỡng tới mép',
  'rules.source': 'Nguồn quy tắc',
  'a.rotation': 'Hướng A',
  'b.rotation': 'Hướng B',
  ...Object.fromEntries(['a', 'b'].flatMap((n) => PATTERN.map(([f, short]) => [`${n}.${f}`, `${short} ${n.toUpperCase()}`]))),
};
const SHORT = Object.fromEntries([
  ...['a', 'b'].flatMap((n) => [[`${n}.rotation`, 'Hướng'], ...PATTERN.map(([f, short]) => [`${n}.${f}`, short])]),
  ...[...PLATE, ...RULES].map(([p, short]) => [p, short]),
]);
const OWNERS = [['plate', 'Phôi'], ['a', 'A'], ['b', 'B'], ['rules', 'Ngưỡng']];
const BLOCKS = ['input', 'geometry', 'rule'];

/** Writes `nodes` into `host`, keeping the scroll and the focused control. */
function write(host, ...nodes) {
  const key = host.contains(document.activeElement) ? document.activeElement.dataset.key : null;
  const open = new Set([...host.querySelectorAll('details[open]')].map((d) => d.dataset.key));
  const top = host.scrollTop;
  host.replaceChildren(...nodes.flat().filter(Boolean));
  for (const d of host.querySelectorAll('details')) if (open.has(d.dataset.key)) d.open = true;
  host.scrollTop = top;
  if (key) host.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus({ preventScroll: true });
}

const head = (title, panel) =>
  h(
    'div',
    { class: 'drawer-head' },
    h('h2', { text: title }),
    h('button', { type: 'button', class: 'square', 'data-close': panel, 'data-key': `close:${panel}` }, icon('close'), h('span', { class: 'sr', text: 'Đóng' })),
  );

// The inputs. Built once: a field being typed in is never replaced.

export class Inputs {
  constructor(host, session) {
    this.session = session;
    this.fields = new Map();
    this.turns = new Map();
    host.replaceChildren(
      head('Số liệu', 'inputs'),
      this.group('Phôi', null, h('div', { class: 'grid' }, PLATE.map(([p, l, a]) => this.number(p, l, a)))),
      this.pattern('a', 'Đế máy A', 'Đế đang có, giữ nguyên'),
      this.pattern('b', 'Thiết bị B', 'Thiết bị khách gửi'),
      this.rules(),
      this.note(),
    );
  }

  group(title, sub, ...body) {
    return h(
      'section',
      { class: 'group' },
      h('h3', {}, title, sub && h('small', { text: sub })),
      ...body,
    );
  }

  pattern(n, title, sub) {
    const g = this.group(
      h('span', { class: `chip of-${n}`, 'aria-hidden': 'true' }),
      null,
      h('div', { class: 'grid' }, PATTERN.map(([f, l, a]) => this.number(`${n}.${f}`, l, `${a} ${n.toUpperCase()}`))),
      this.turn(n),
    );
    g.querySelector('h3').append(h('span', { text: title }), h('small', { text: sub }));
    return g;
  }

  /** One number: a comma or a point, arrows to step, Enter or leaving it to finish the step. */
  number(path, label, spoken) {
    const { session } = this;
    const id = `f-${path.replace('.', '-')}`;
    const input = h('input', {
      id,
      type: 'text',
      inputmode: 'decimal',
      autocomplete: 'off',
      spellcheck: 'false',
      'aria-label': `${spoken}, mm`,
      'aria-describedby': `${id}-why`,
      'data-path': path,
    });
    const why = h('p', { id: `${id}-why`, class: 'why', hidden: true });
    const set = (v) =>
      session.type(NAMES[path], (d) => {
        put(d.spec, path, v);
        if (path.startsWith('rules.')) this.ownRules(d);
      });
    input.addEventListener('focus', () => input.select());
    input.addEventListener('input', () => {
      const r = parse(input.value);
      session.badInput(path, r.ok ? null : r.message);
      if (r.ok && !Object.is(r.value, at(session.draft.spec, path))) set(r.value);
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        input.blur();
        input.focus();
      } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
        e.preventDefault();
        const step = (e.altKey ? 0.1 : e.shiftKey ? 10 : 1) * (e.key === 'ArrowUp' ? 1 : -1);
        const v = Number((at(session.draft.spec, path) + step).toFixed(9)) + 0;
        session.badInput(path, null);
        input.value = format(v);
        set(v);
      }
    });
    input.addEventListener('blur', () => {
      session.commit();
      if (!session.badInputs.has(path)) input.value = format(at(session.draft.spec, path));
    });
    this.fields.set(path, { input, why });
    return h(
      'div',
      { class: 'field' },
      h('label', { for: id, text: label }),
      h('span', { class: 'box' }, input, h('span', { class: 'unit', 'aria-hidden': 'true', text: 'mm' })),
      why,
    );
  }

  turn(n) {
    const path = `${n}.rotation`;
    const buttons = [0, 90, 180, 270].map((deg) =>
      h('button', {
        type: 'button',
        role: 'radio',
        'data-path': deg === 0 ? path : null,
        'data-deg': deg,
        text: `${deg}°`,
        onclick: () => {
          if (at(this.session.draft.spec, path) === deg) return;
          this.session.change(NAMES[path], (d) => put(d.spec, path, deg));
          this.show();
        },
      }),
    );
    const g = h('div', { class: 'turns', role: 'radiogroup', 'aria-label': `Hướng ${n.toUpperCase()}, ngược chiều kim đồng hồ` }, buttons);
    g.addEventListener('keydown', (e) => {
      const by = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
      if (!by) return;
      e.preventDefault();
      const next = buttons[(buttons.indexOf(document.activeElement) + by + 4) % 4];
      next.focus();
      next.click();
    });
    this.turns.set(path, buttons);
    return h('div', { class: 'field turn' }, h('span', { class: 'label', text: 'Hướng' }), g);
  }

  /** A figure of the user's own is no sample, and the sample's source is not where it is from. */
  ownRules(d) {
    if (!d.spec.rules.sample) return;
    d.spec.rules.sample = false;
    d.spec.rules.source = '';
    this.source.value = '';
  }

  rules() {
    const { session } = this;
    this.source = h('textarea', {
      id: 'f-rules-source',
      rows: 2,
      maxlength: 160,
      placeholder: 'Ai đưa ra, ngày nào',
      'data-path': 'rules.source',
      autocomplete: 'off',
    });
    this.source.addEventListener('input', () => {
      const text = this.source.value.replace(/\s*\n\s*/g, ' ');
      session.type(NAMES['rules.source'], (d) => {
        d.spec.rules.source = text;
        d.spec.rules.sample = false;
      });
    });
    this.source.addEventListener('blur', () => session.commit());
    this.sampleNote = h('p', { class: 'hint caution' }, mark('caution'), h('span', { text: 'Số mẫu để thử. Nhập số của xưởng để thay.' }));
    return this.group(
      'Quy tắc xưởng',
      'vật liệu ít nhất phải còn',
      h('div', { class: 'grid two' }, RULES.map(([p, l, a]) => this.number(p, l, a))),
      h('div', { class: 'field wide' }, h('label', { for: 'f-rules-source', text: 'Nguồn' }), this.source),
      this.sampleNote,
    );
  }

  note() {
    this.noteBox = h('textarea', { id: 'f-note', rows: 3, maxlength: 600 });
    this.noteBox.addEventListener('input', () => this.session.setNote(this.noteBox.value));
    return this.group('Ghi chú', 'in trong hồ sơ', h('label', { class: 'sr', for: 'f-note', text: 'Ghi chú' }), this.noteBox);
  }

  /** Writes the draft into every field. */
  show() {
    const { spec, note } = this.session.draft;
    for (const [path, { input }] of this.fields) input.value = format(at(spec, path));
    for (const [path, buttons] of this.turns) {
      const now = at(spec, path);
      for (const b of buttons) {
        const on = Number(b.dataset.deg) === now;
        b.setAttribute('aria-checked', String(on));
        b.tabIndex = on ? 0 : -1;
      }
    }
    this.source.value = spec.rules.source;
    this.noteBox.value = note;
    this.why();
  }

  /** What is wrong with a field, beside it. */
  why() {
    const { session } = this;
    const said = new Map(session.badInputs);
    if (session.fresh) {
      for (const f of session.evaluation.findings) {
        if (f.severity === 'input') for (const p of f.affects) if (!said.has(p)) said.set(p, f.message);
      }
    }
    for (const [path, { input, why }] of this.fields) {
      const text = said.get(path);
      input.setAttribute('aria-invalid', String(Boolean(text)));
      why.hidden = !text;
      why.textContent = text ?? '';
    }
    this.sampleNote.hidden = !session.draft.spec.rules.sample;
  }

  focus(path) {
    const f = this.fields.get(path)?.input ?? (path === 'rules.source' ? this.source : this.turns.get(path)?.find((b) => b.tabIndex === 0));
    f?.focus();
    f?.scrollIntoView({ block: 'center' });
  }
}

// The results.

function status(name, state, detail, extra) {
  const [kind, word] = state;
  return h(
    'li',
    { class: `status is-${kind}` },
    mark(kind === 'bad' ? 'rule' : kind === 'ok' ? 'ok' : kind === 'open' ? 'caution' : 'note'),
    h('div', {}, h('p', { class: 'status-line' }, h('strong', { text: name }), h('span', { class: 'word', text: word })), detail && h('p', { class: 'mute', text: detail }), extra),
  );
}

function shapeStatus(session) {
  const { solid, fresh, evaluation: e } = session;
  if (!fresh || !e) return [['wait', 'Đang soát'], null];
  if (!e.inputOk) return [['bad', 'Chưa xét được'], 'Sửa các số đang báo lỗi trước.'];
  if (!e.shapeOk) return [['bad', 'Không'], 'Lỗ chồng, chạm hoặc vượt mép nên không dựng khối.'];
  if (solid.state === 'ok') {
    const m = solid.solid.measured;
    return [
      ['ok', 'Đạt'],
      kept(`Kernel dựng ${m.solids} khối, ${m.throughHoles} lỗ xuyên, thể tích ${show(m.volume, 2)} mm³. Tệp STEP đọc lại khớp vị trí và đường kính lỗ.`),
    ];
  }
  if (solid.state === 'failed') return [['bad', 'Không dựng được'], solid.message];
  return [['wait', 'Đang dựng'], 'Mặt bằng đã hợp lệ. Kernel đang dựng và đọc lại STEP.'];
}

/** Whether a person has approved the figures shown, and where that is done. */
function approvalStatus(session, act) {
  const r = session.savedAs;
  // Until the draft is written, what is known of a yes is of the figures before these.
  const known = r || session.approval.contentHash === session.evaluation?.contentHash;
  if (!session.fresh || session.dirty || !known) return status('Duyệt số liệu', ['wait', 'Đang soát']);
  const { state, reason, approvedAt } = r ? session.states.get(r.id).approval : session.approval;
  if (state === 'approved') return status('Duyệt số liệu', ['ok', STATES.approved[1]], `${r ? `Mốc ${r.id}` : 'Đúng các số này'}, ${day(approvedAt)}. Đây không phải duyệt gia công.`);
  return status(
    'Duyệt số liệu',
    ['open', r ? 'Chưa có bằng chứng' : STATES[state][1]],
    `${REASONS[reason]} Lưu mốc và xuất hồ sơ cần bạn đối chiếu 13 số rồi duyệt.`,
    h('button', { type: 'button', class: 'link', 'data-key': 'approve', 'data-act': 'approve', onclick: () => act.approve(r), text: r ? `Duyệt mốc ${r.id}…` : 'Mở trang duyệt…' }),
  );
}

function findingRow(f, session, act) {
  const on = session.selected === f.key;
  const blocks = BLOCKS.includes(f.severity);
  return h(
    'li',
    { class: `finding is-${f.severity}${on ? ' on' : ''}` },
    h(
      'button',
      {
        type: 'button',
        'data-key': `finding:${f.key}`,
        'aria-expanded': String(on),
        onclick: () => session.select(on ? null : f.key),
      },
      mark(f.severity),
      h('span', { class: 'finding-title', text: kept(f.title) }),
      blocks && f.shown.short && f.severity === 'rule' && h('span', { class: 'finding-short', text: `thiếu ${f.shown.short}` }),
    ),
    on &&
      h(
        'div',
        { class: 'finding-more' },
        h('p', { text: kept(f.message) }),
        f.source !== null && f.severity === 'rule' && h('p', { class: 'mute', text: `Nguồn ngưỡng: ${f.source || 'chưa ghi'}` }),
        f.affects.length > 0 &&
          h(
            'div',
            { class: 'affects' },
            h('span', { class: 'mute', text: 'Số liệu ảnh hưởng tới chỗ này' }),
            OWNERS.map(([n, name]) => {
              const own = f.affects.filter((p) => p.startsWith(`${n}.`));
              return (
                own.length > 0 && [
                  h('strong', { text: name }),
                  h('span', {}, own.map((p) => h('button', { type: 'button', class: 'link', 'data-key': `affects:${f.key}:${p}`, 'aria-label': NAMES[p], onclick: () => act.field(p), text: SHORT[p] ?? NAMES[p] }))),
                ]
              );
            }).flat(),
          ),
      ),
  );
}

function alternatives(session, act) {
  const { evaluation: e, draft } = session;
  const { search } = e;
  if (!search && draft.locks.bRotation && draft.locks.plateSize) return null;
  if (!e.inputOk) return null;
  const allow = (key, label, step) =>
    h(
      'label',
      { class: 'check' },
      h('input', {
        type: 'checkbox',
        'data-key': `allow:${key}`,
        checked: !draft.locks[key],
        onchange: (ev) => {
          const open = ev.target.checked;
          session.change(step, (d) => {
            d.locks[key] = !open;
          });
        },
      }),
      h('span', { text: label }),
    );
  const card = (c) => {
    const on = session.preview?.id === c.id;
    return h(
      'li',
      { class: `option${on ? ' on' : ''}` },
      h('p', { class: 'option-title', text: c.label }),
      h('p', {}, c.changes.map((x) => `${x.label}: ${x.from} → ${x.to}`).join('; ')),
      c.tightest &&
        h('p', { text: `Chỗ sát nhất còn ${c.tightest.shown} mm ${c.tightest.edge ? `từ ${c.tightest.holes[0]} tới ${EDGE[c.tightest.edge]}` : `giữa ${c.tightest.holes.join(' và ')}`}, dư ${show(c.surplus, 3)} mm.` }),
      h('p', { class: 'mute', text: `Chưa kiểm: ${c.unchecked.map((t, i) => (i ? t[0].toLowerCase() + t.slice(1) : t)).join('; ')}.` }),
      h(
        'div',
        { class: 'row' },
        h('button', { type: 'button', class: 'plain', 'data-key': `preview:${c.id}`, 'aria-pressed': String(on), onclick: () => act.preview(on ? null : c), text: on ? 'Thoát xem trước' : 'Xem trước' }),
        h('button', { type: 'button', class: 'plain', 'data-key': `apply:${c.id}`, onclick: () => act.apply(c), text: 'Áp dụng…' }),
      ),
    );
  };
  return h(
    'section',
    { class: 'group' },
    h('h3', {}, 'Phương án', h('small', { text: 'ứng dụng chỉ thử những gì bạn cho phép' })),
    h('p', { class: 'locked' }, icon('lock'), h('span', { text: 'Luôn giữ: bộ lỗ A; bước, tâm và Ø lỗ B; quy tắc xưởng' })),
    allow('bRotation', 'Được phép thử xoay B 90°', 'Quyền thử xoay B'),
    allow('plateSize', 'Được phép thử mở rộng phôi', 'Quyền thử mở phôi'),
    search && h('p', { class: 'explain', text: search.explanation }),
    search && search.options.length > 0 && h('ul', { class: 'options' }, search.options.map(card)),
    search &&
      search.rejected.length > 0 &&
      h('details', { 'data-key': 'rejected' }, h('summary', { 'data-key': 'rejected-head', text: `${search.rejected.length} phương án bị loại` }), h('ul', { class: 'plain-list' }, search.rejected.map((r) => h('li', { text: `${r.label}: ${r.reason}` })))),
  );
}

const EDGE = { left: 'mép trái', right: 'mép phải', top: 'mép trên', bottom: 'mép dưới' };

function changes(session, act) {
  const { project, evaluation: e, draft } = session;
  if (project.revisions.length === 0) {
    return h('section', { class: 'group' }, h('h3', { text: 'Thay đổi' }), h('p', { class: 'mute', text: 'Chưa có mốc để so. Lưu mốc đầu tiên khi số liệu đã đúng bản khách duyệt.' }));
  }
  const pick = h(
    'select',
    { 'aria-label': 'Mốc để so sánh', 'data-key': 'baseline', onchange: (ev) => session.setBaseline(ev.target.value || null) },
    h('option', { value: '', text: 'không so', selected: draft.baseline === null }),
    project.revisions.map((r) => h('option', { value: r.id, text: `${r.id} • ${r.name}`, selected: r.id === draft.baseline })),
  );
  const d = e.diff;
  const body = !d
    ? h('p', { class: 'mute', text: 'Chọn một mốc để thấy khác biệt.' })
    : d.params.length === 0 && d.moves.length === 0
      ? h('p', { class: 'mute', text: `Bản đang mở giống hệt ${d.base}.` })
      : [
          h('h4', { text: 'Số liệu đã sửa' }),
          d.params.length
            ? h('ul', { class: 'params' }, d.params.map((p) => h('li', {}, h('button', { type: 'button', class: 'link', 'data-key': `param:${p.path}`, onclick: () => act.field(p.path), text: p.label }), h('span', { class: 'num', text: `${p.from} → ${p.to}` }))))
            : h('p', { class: 'mute', text: 'Không có số nào đổi.' }),
          h('h4', { text: 'Lỗ dịch thật trên tấm' }),
          e.inputOk
            ? h('ul', { class: 'plain-list' }, d.groups.map((g) => h('li', { class: g.moved ? '' : 'mute', text: `${g.text}.` })))
            : h('p', { class: 'mute', text: 'Chưa tính được.' }),
          d.sameLayout && h('p', { class: 'mute', text: 'Hai bản khoan ra cùng một mặt bằng lỗ.' }),
        ];
  return h('section', { class: 'group' }, h('h3', {}, 'Thay đổi so với'), pick, body);
}

export function drawResults(host, session, meta, act) {
  const { evaluation: e, fresh, project } = session;
  if (!e) {
    write(
      host,
      head('Kết quả', 'results'),
      h('section', { class: 'headline' }, h('p', { class: 'lead', text: session.reviewError ?? 'Đang soát số liệu…' }), session.reviewError && h('button', { type: 'button', class: 'plain', onclick: act.again, text: 'Soát lại' })),
    );
    return;
  }
  const bad = session.badInputs.size;
  const blocking = e.findings.filter((f) => BLOCKS.includes(f.severity));
  const cautions = e.findings.filter((f) => !BLOCKS.includes(f.severity));
  const rules = !fresh
    ? [['wait', 'Đang soát'], null]
    : !e.inputOk
      ? [['bad', 'Chưa xét được'], null]
      : e.rulesOk
        ? [['ok', 'Đạt'], kept(`Ngưỡng đã nhập${session.draft.spec.rules.sample ? ' là số mẫu' : ''}: ${show(session.draft.spec.rules.minHoleGap)} mm giữa hai lỗ, ${show(session.draft.spec.rules.minEdgeGap)} mm tới mép.`)]
        : [['bad', `${blocking.length} chỗ chưa đạt`], null];
  const r1 = project.revisions[0];
  const trial =
    project.sample && r1 && session.savedAs?.id === 'R1' && session.draft.spec.b.pitchX === 60 && project.revisions.length === 1;
  const h3 = blocking.length ? `Chưa đạt • ${blocking.length}` : null;
  write(
    host,
    head('Kết quả', 'results'),
    h(
      'section',
      { class: `headline${fresh && blocking.length ? ' is-bad' : ''}${fresh ? '' : ' stale'}`, 'aria-busy': String(!fresh) },
      bad > 0 && h('p', { class: 'hint bad' }, mark('input'), h('span', { text: 'Có ô chưa đọc được. Kết quả dưới đây là của số đọc được gần nhất.' })),
      session.reviewError && h('p', { class: 'hint bad' }, mark('input'), h('span', { text: session.reviewError }), h('button', { type: 'button', class: 'link', 'data-key': 'again', onclick: act.again, text: 'Soát lại' })),
      h('p', { class: 'lead', text: kept(e.headline.lead) }),
      e.headline.question && h('p', { class: 'question', text: kept(e.headline.question) }),
      trial && h('button', { type: 'button', class: 'try', 'data-key': 'try', onclick: act.trial, text: 'Thử thay đổi của khách: bước X của B từ 60 thành 66' }),
    ),
    h(
      'ul',
      { class: 'statuses', 'aria-label': 'Bốn việc tách riêng' },
      status('Khối hợp lệ', ...shapeStatus(session)),
      status('Quy tắc xưởng', ...rules),
      approvalStatus(session, act),
      status(
        'Lắp ráp',
        ['open', 'Chưa kiểm tra'],
        'Đây là soát hình học danh nghĩa, không phải kết luận lắp vừa, đủ bền hay gia công được.',
        h('details', { 'data-key': 'not-checked' }, h('summary', { 'data-key': 'not-checked-head', text: 'Những gì chưa kiểm' }), h('ul', { class: 'plain-list' }, meta.notChecked.map((t) => h('li', { text: t })))),
      ),
    ),
    h3 && h('section', { class: `group${fresh ? '' : ' stale'}` }, h('h3', { text: h3 }), h('ul', { class: 'findings' }, blocking.map((f) => findingRow(f, session, act)))),
    e.plateHint &&
      h(
        'section',
        { class: 'group' },
        h('p', { text: e.plateHint.text }),
        h('button', { type: 'button', class: 'plain', 'data-key': 'plate-hint', disabled: !fresh, onclick: () => act.plate(e.plateHint), text: `Đổi phôi thành ${show(e.plateHint.width)} × ${show(e.plateHint.height)} mm` }),
      ),
    alternatives(session, act),
    changes(session, act),
    cautions.length > 0 && h('section', { class: 'group' }, h('h3', { text: 'Cần để ý' }), h('ul', { class: 'findings' }, cautions.map((f) => findingRow(f, session, act)))),
  );
}

/** The three lines that stay in sight on a narrow screen. */
export function drawBrief(host, session, act) {
  const { evaluation: e, fresh } = session;
  const n = e?.findings.filter((f) => BLOCKS.includes(f.severity)).length ?? 0;
  write(
    host,
    h('p', { class: `lead${fresh && n ? ' is-bad' : ''}`, text: kept(e?.headline.lead ?? 'Đang soát số liệu…') }),
    e?.headline.question && h('button', { type: 'button', class: 'question', 'data-key': 'brief', onclick: act.results, text: kept(e.headline.question) }),
  );
}

export function drawTable(host, session, plan) {
  const shown = plan;
  if (!shown) {
    write(host, head('Bảng lỗ', 'table'));
    return;
  }
  const d = shown.evaluation.diff;
  const moves = new Map((shown.preview ? [] : (d?.moves ?? [])).map((m) => [m.id, m]));
  const old = new Map(shown.holes.map((x) => [x.id, x]));
  const rows = shown.preview?.holes ?? shown.holes;
  const from = shown.preview ? 'bản nháp' : d?.base;
  const shift = (x) => {
    if (shown.preview) {
      const o = old.get(x.id);
      return { dx: x.x - o.x, dy: x.y - o.y, dFrom: o.d, dTo: x.d, distance: Math.hypot(x.x - o.x, x.y - o.y) };
    }
    return moves.get(x.id);
  };
  const moved = (x) => {
    const m = shift(x);
    if (!m) return h('span', { class: 'mute', text: 'giữ nguyên' });
    const size = m.dFrom !== m.dTo ? `Ø ${show(m.dFrom)} → ${show(m.dTo)}` : '';
    if (m.distance === 0) return size || h('span', { class: 'mute', text: 'giữ nguyên' });
    const way = [m.dx !== 0 && `X ${signed(m.dx)}`, m.dy !== 0 && `Y ${signed(m.dy)}`].filter(Boolean).join('  ');
    return [way, size].filter(Boolean).join('  ');
  };
  const pointed = session.pointed;
  const table = h(
    'table',
    {},
    h('caption', { class: 'sr', text: 'Tọa độ tâm lỗ tính từ tâm tấm, đơn vị mm' }),
    h('thead', {}, h('tr', {}, h('th', { scope: 'col', text: 'Lỗ' }), ['X', 'Y', 'Ø'].map((t) => h('th', { scope: 'col', class: 'num', text: t })), from && h('th', { scope: 'col', text: `Dịch so với ${from}` }))),
    h(
      'tbody',
      {},
      rows.map((x) => {
        const on = pointed.includes(x.id);
        const row = h(
          'tr',
          { class: `of-${x.cluster.toLowerCase()}${on ? ' on' : ''}`, 'data-hole': x.id },
          h('th', { scope: 'row' }, h('button', { type: 'button', 'data-key': `row:${x.id}`, 'aria-pressed': String(on) }, h('span', { class: `chip of-${x.cluster.toLowerCase()}`, 'aria-hidden': 'true' }), x.id)),
          [x.x, x.y, x.d].map((v) => h('td', { class: 'num', text: show(v) })),
          from && h('td', {}, moved(x)),
        );
        row.addEventListener('click', () => session.select(session.selected === x.id ? null : x.id));
        return row;
      }),
    ),
  );
  write(host, head('Bảng lỗ', 'table'), table);
}

/** Whether the draft is on disk, said as it is. */
export function drawSave(host, session, act) {
  const { save } = session;
  const more = (text, run) => h('button', { type: 'button', class: 'link', onclick: run, text });
  const nodes = {
    saved: () => [h('span', { text: `Đã lưu ${clock(save.at)}` })],
    dirty: () => [h('span', { text: 'Có thay đổi chưa lưu' })],
    saving: () => [h('span', { text: 'Đang lưu…' })],
    failed: () => [mark('rule'), h('span', { text: `Chưa lưu được. ${save.message}` }), more('Thử lại', act.retry), more('Tải tệp dự án', act.rescue)],
    conflict: () => [
      mark('rule'),
      h('span', { text: save.found ? 'Dự án trong kho đã khác lúc trang này đọc.' : save.by?.startsWith('mcp:') ? `${who(save.by)} vừa sửa dự án này.` : 'Dự án đã được sửa ở cửa sổ khác.' }),
      more('So sánh…', act.compare),
      writes(more('Nhân bản bản đang sửa', act.copyMine)),
      more('Mở bản mới nhất', act.reopen),
      more('Tải bản đang sửa', act.rescue),
    ],
  }[save.state]();
  host.className = `save is-${save.state}`;
  host.replaceChildren(...nodes);
}

// Dialogs. Each returns what goes in the one dialog element; `close` shuts it.

export const frame = (title, close, ...body) => [
  h('div', { class: 'dialog-head' }, h('h2', { id: 'dialog-title', text: title }), h('button', { type: 'button', class: 'square', onclick: close }, icon('close'), h('span', { class: 'sr', text: 'Đóng' }))),
  h('div', { class: 'dialog-body' }, ...body),
];

const problem = () => h('p', { class: 'hint bad', role: 'alert', hidden: true });
export function complain(node, message) {
  node.hidden = !message;
  node.replaceChildren(...(message ? [mark('rule'), h('span', { text: message })] : []));
}

/** Asks for a name; `done(name)` may throw words for the user. */
export function askName({ title, label, value, button, hint, close, done }) {
  const input = h('input', { id: 'ask-name', type: 'text', maxlength: 80, value, autocomplete: 'off', autofocus: true });
  const why = problem();
  const go = writes(h('button', { type: 'submit', class: 'primary', text: button }));
  const form = h(
    'form',
    { class: 'stack' },
    hint && h('p', { text: hint }),
    h('div', { class: 'field wide' }, h('label', { for: 'ask-name', text: label }), h('span', { class: 'box' }, input)),
    why,
    h('div', { class: 'row end' }, h('button', { type: 'button', class: 'plain', onclick: close, text: 'Hủy' }), go),
  );
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (input.value.trim() === '') {
      complain(why, 'Nhập một cái tên.');
      input.focus();
      return;
    }
    go.disabled = true;
    complain(why, null);
    try {
      await done(input.value.trim());
    } catch (err) {
      complain(why, err.message);
      go.disabled = false;
    }
  });
  return frame(title, close, form);
}

export function confirmApply(candidate, base, close, done) {
  const turned = candidate.changes.some((c) => c.path === 'b.rotation');
  return frame(
    'Áp dụng phương án',
    close,
    h(
      'div',
      { class: 'stack' },
      h('p', { class: 'option-title', text: candidate.label }),
      h('ul', { class: 'params' }, candidate.changes.map((x) => h('li', {}, h('span', { text: x.label }), h('span', { class: 'num', text: `${x.from} → ${x.to}` })))),
      turned &&
        h(
          'p',
          { class: 'hint caution' },
          mark('caution'),
          h('span', { text: 'Thiết bị B sẽ quay 90°. Ứng dụng không biết cổng nối, đường dây, chiều lắp và khoảng thao tác của B. Hỏi khách trước khi dùng bản này.' }),
        ),
      h('p', { class: 'mute', text: `Bản nháp sẽ đổi${base ? `, các mốc như ${base} giữ nguyên` : ''}. Có thể hoàn tác.` }),
      h('div', { class: 'row end' }, h('button', { type: 'button', class: 'plain', onclick: close, text: 'Hủy' }), h('button', { type: 'button', class: 'primary', autofocus: true, onclick: done, text: turned ? 'Đã hiểu, áp dụng' : 'Áp dụng' })),
    ),
  );
}

/** Why nothing is kept yet: a person looks at the figures of the draft, or of `r`, first. */
export function approving(session, r, close, go) {
  const { reason } = r ? session.states.get(r.id).approval : session.approval;
  const why = problem();
  const start = h('button', { type: 'button', class: 'primary', id: 'to-approval', autofocus: true, text: 'Mở trang duyệt', onclick: async () => {
    start.disabled = true;
    try {
      await go();
    } catch (err) {
      complain(why, err.message);
      start.disabled = false;
    }
  } });
  return frame(
    r ? `Duyệt mốc ${r.id} trước đã` : 'Duyệt số trước khi lưu mốc',
    close,
    h(
      'div',
      { class: 'stack' },
      h('p', { text: `${session.dirty || !REASONS[reason] ? 'Số liệu vừa đổi và chưa được duyệt.' : REASONS[reason]} Trang duyệt để 13 số cạnh bản vẽ, nói số nào chưa ai nhập, và ghi lại lần duyệt của bạn cùng mốc.` }),
      why,
      h('div', { class: 'row end' }, h('button', { type: 'button', class: 'plain', onclick: close, text: 'Để sau' }), start),
    ),
  );
}

const HELD = { bRotation: 'Hướng B', plateSize: 'Kích thước phôi', aPattern: 'Bộ lỗ A', bPattern: 'Bộ lỗ B' };

/** Every input of a draft as it is read: its name and its value, by its path. */
function readings({ spec, locks, note }) {
  const value = (path) => {
    const v = at(spec, path);
    if (path === 'rules.source') return v.trim() || 'chưa ghi';
    return path.endsWith('.rotation') ? `${v}°` : `${format(v)} mm`;
  };
  return new Map([
    ...Object.entries(NAMES).map(([path, name]) => [path, [name, value(path)]]),
    ...Object.entries(HELD).map(([key, name]) => [`locks.${key}`, [`Thử đổi ${name.toLowerCase()}`, locks[key] ? 'không' : 'được']]),
    ['note', ['Ghi chú', note.trim() || 'trống']],
  ]);
}

/**
 * Two people, or a person and an agent, changed one project: what each made of it, beside what both
 * had. `reviews` are the reviews of the draft here and of the one on disk, null where not known.
 */
export function apart(session, reviews, close, act) {
  const { theirs, draft, badInputs, version } = session;
  const [was, mine, now] = [session.base, draft, theirs.project.draft].map(readings);
  const rows = [...was].filter(([path, [, v]]) => mine.get(path)[1] !== v || now.get(path)[1] !== v);
  const cell = (v, old, name) => h('td', { class: v === old ? 'mute' : 'changed', 'data-of': name, text: v });
  const word = (e) => {
    if (!e) return h('td', { class: 'mute', text: 'chưa soát được' });
    const n = e.findings.filter((f) => BLOCKS.includes(f.severity)).length;
    return h('td', {}, h('span', { class: 'word' }, mark(n ? 'rule' : 'ok'), n ? `${n} chỗ chưa đạt` : 'Đạt quy tắc'));
  };
  const since = theirs.log.filter((e) => e.version > version);
  const why = problem();
  const run = (work) => async () => {
    complain(why, null);
    try {
      await work();
    } catch (err) {
      complain(why, err.message);
    }
  };
  const button = (text, work, main) => h('button', { type: 'button', class: main ? 'primary' : 'plain', onclick: run(work), text });
  const choice = (made, about) => h('div', { class: 'choice' }, made, h('p', { class: 'mute', text: about }));
  return frame(
    'Hai bên cùng sửa dự án này',
    close,
    h('p', { text: 'Bản ở trang này chưa ghi vào máy và còn nguyên. Bản mới nhất do nơi khác vừa lưu.' }),
    h('ul', { class: 'log' }, since.slice(-6).map((e) => h('li', {}, h('div', { text: e.what }), h('small', { text: `${who(e.by)} • ${day(e.at)}` })))),
    h(
      'table',
      { class: 'apart' },
      h('thead', {}, h('tr', {}, ['Số liệu', 'Trước đó', 'Ở trang này', 'Mới nhất'].map((t) => h('th', { scope: 'col', text: t })))),
      h(
        'tbody',
        {},
        rows.map(([path, [name, old]]) => {
          const [m, n] = [mine.get(path)[1], now.get(path)[1]];
          const both = m !== old && n !== old && m !== n;
          return h('tr', { 'data-path': path, class: both ? 'both' : null }, h('th', { scope: 'row' }, name, both && h('small', { text: 'hai bên đổi khác nhau' })), h('td', { class: 'mute', text: old }), cell(m, old, 'mine'), cell(n, old, 'latest'));
        }),
        h('tr', {}, h('th', { scope: 'row', text: 'Kết quả soát' }), h('td'), reviews.map(word)),
      ),
    ),
    badInputs.size > 0 && h('p', { class: 'hint caution' }, mark('caution'), h('span', { text: `Ô đang nhập dở không đi theo: ${[...badInputs.keys()].map((k) => NAMES[k] ?? k).join(', ')}.` })),
    why,
    choice(writes(button('Nhân bản bản ở trang này', act.copyMine, true)), 'Thành một dự án riêng. Dự án này giữ bản mới nhất.'),
    choice(button('Đưa bản ở trang này lên trên', act.putOnTop), 'Mọi số liệu theo cột “Ở trang này”. Bản mới nhất thành một bước, hoàn tác là về lại.'),
    choice(button('Dùng bản mới nhất', act.reopen), 'Bỏ những gì chưa lưu ở trang này. Không lấy lại được.'),
  );
}

export function milestones(session, log, close, act) {
  const { project, draft, states } = session;
  const sent = (r) => project.exports.filter((x) => x.revision === r.id);
  const row = (r) => {
    const st = states.get(r.id);
    const yes = st.approval.state === 'approved';
    const out = sent(r);
    return h(
      'li',
      { class: 'milestone', 'data-revision': r.id },
      h('div', { class: 'milestone-head' }, h('strong', { class: 'num', text: r.id }), h('span', { text: r.name }), h('span', { class: `word is-${st.passes ? 'ok' : 'bad'}` }, mark(st.passes ? 'ok' : 'rule'), st.passes ? 'Đạt quy tắc' : `${st.blocking} chỗ chưa đạt`), h('span', { class: `word is-${yes ? 'ok' : 'open'}`, 'data-approval': st.approval.state }, mark(STATES[st.approval.state][0]), STATES[st.approval.state][1])),
      h('p', { class: 'mute', text: `${day(r.createdAt)}${r.parent ? ` • sửa từ ${r.parent}` : ''} • mã ${r.revisionHash.slice(0, 12)}` }),
      r.note && h('p', { text: r.note }),
      out.length > 0 && h('p', { class: 'mute', text: `Đã xuất ${out.length} lần, gần nhất ${day(out.at(-1).exportedAt)}: ${out.at(-1).fileName} • SHA-256 ${out.at(-1).packageSha256.slice(0, 12)}` }),
      h(
        'div',
        { class: 'row' },
        h('button', { type: 'button', class: 'plain small', 'aria-pressed': String(draft.baseline === r.id), onclick: () => act.compare(r), text: draft.baseline === r.id ? 'Đang so với bản này' : 'So với bản này' }),
        h('button', { type: 'button', class: 'plain small', onclick: () => act.goFrom(r), text: 'Sửa tiếp từ đây' }),
        yes || !st.passes
          ? writes(h('button', { type: 'button', class: 'plain small', disabled: !st.passes, onclick: () => act.pack(r), text: 'Xuất bộ gửi xưởng' }))
          : h('button', { type: 'button', class: 'plain small', onclick: () => act.approve(r), text: 'Duyệt để xuất…' }),
      ),
    );
  };
  const why = problem();
  return frame(
    'Các mốc đã lưu',
    close,
    h('p', { class: 'mute', text: 'Mốc đã lưu không đổi nữa. Sửa tiếp luôn làm trên bản nháp.' }),
    project.revisions.length ? h('ul', { class: 'milestones' }, [...project.revisions].reverse().map(row)) : h('p', { text: 'Chưa có mốc nào.' }),
    project.exports.length > 0 && h('div', { class: 'row' }, folderButton((m) => complain(why, m))),
    why,
    log.length > 0 && h('h3', { text: 'Ai đã sửa gì' }),
    log.length > 0 && h('ul', { class: 'log' }, [...log].reverse().slice(0, 30).map((e) => h('li', {}, h('div', { text: e.what }), h('small', { text: `${who(e.by)} • ${day(e.at)}` })))),
  );
}

export function exporting(session, meta, close, act) {
  const block = session.exportBlock;
  const saved = session.savedAs;
  const why = problem();
  const run = (work) => async (e) => {
    const b = e.currentTarget;
    b.disabled = true;
    complain(why, null);
    try {
      await work();
    } catch (err) {
      complain(why, err.message);
    }
    b.disabled = false;
  };
  const older = session.project.revisions.filter((r) => session.states.get(r.id).passes && session.mayExport(r) && r.id !== saved?.id);
  // All is right but for what the user has to do here first.
  const next = block !== null && session.passes && session.solid.state === 'ok' ? session.next : null;
  return frame(
    'Xuất hồ sơ',
    close,
    h(
      'section',
      { class: `pack${block && !next ? ' is-shut' : ''}` },
      h('h3', { text: 'Bộ gửi xưởng để hỏi giá' }),
      h('p', { text: 'Một tệp ZIP: STEP AP214, bản vẽ cắt DXF 1:1 theo mm, bản rà soát A4, bảng tọa độ CSV, tệp dự án và danh mục kèm mã kiểm.' }),
      next === 'keep'
        ? [h('p', { text: 'Bản nháp đã duyệt và đạt quy tắc nhưng chưa có mốc. Hồ sơ chỉ lấy từ mốc đã lưu, để sau này nhận ra đúng bản đã gửi.' }), h('button', { type: 'button', class: 'primary', onclick: act.keep, text: 'Lưu mốc rồi xuất' })]
        : next === 'approve'
          ? [
              h('p', { id: 'pack-approve', text: saved ? `Mốc ${saved.id} đạt quy tắc nhưng không có bằng chứng duyệt. Đối chiếu 13 số của mốc rồi duyệt, sau đó mới xuất được.` : 'Bản nháp đạt quy tắc nhưng chưa ai duyệt các số này. Đối chiếu 13 số với bản vẽ rồi duyệt, sau đó lưu mốc và xuất.' }),
              h('button', { type: 'button', class: 'primary', id: 'to-approval', onclick: run(() => act.approve(saved)), text: saved ? `Duyệt mốc ${saved.id}` : 'Mở trang duyệt' }),
            ]
        : block
          ? h('p', { class: 'hint bad', id: 'pack-block' }, mark('rule'), h('span', { text: `${block}.` }))
          : writes(h('button', { type: 'button', class: 'primary', id: 'pack', onclick: run(() => act.pack(saved)), text: `Tạo hồ sơ ${saved.id}` })),
      older.length > 0 &&
        h('p', { class: 'older' }, h('span', { class: 'mute', text: 'Mốc khác xuất được:' }), older.map((r) => writes(h('button', { type: 'button', class: 'link', onclick: run(() => act.pack(r)), text: `${r.id} • ${r.name}` })))),
      h('p', { class: 'kept' }, h('span', { class: 'mute', text: `Mỗi gói cũng được giữ trong ${meta.exportsFolder}, không ghi đè gói cũ.` }), folderButton((m) => complain(why, m), 'link')),
    ),
    h(
      'section',
      { class: 'pack' },
      h('h3', { text: 'Báo cáo lỗi' }),
      h('p', { text: 'Một trang SVG để hỏi lại khách, đóng dấu “Báo cáo lỗi”, không kèm tệp chế tạo.' }),
      h('button', { type: 'button', class: 'plain', id: 'report', disabled: session.passes || !session.fresh || !session.evaluation.inputOk, onclick: run(act.report), text: 'Tải báo cáo lỗi' }),
      session.passes && h('p', { class: 'mute', text: 'Bản này đạt các ngưỡng đã nhập nên không có lỗi để báo.' }),
    ),
    h(
      'section',
      { class: 'pack' },
      h('h3', { text: 'Tệp dự án' }),
      h('p', { text: 'JSON có đủ các mốc và bản nháp, mở lại được trên máy khác.' }),
      h('button', { type: 'button', class: 'plain', id: 'project-file', onclick: run(act.file), text: 'Tải tệp dự án' }),
    ),
    why,
  );
}

export function projects(list, session, meta, close, act) {
  const why = problem();
  const run = (work) => async () => {
    complain(why, null);
    try {
      await work();
    } catch (err) {
      complain(why, err.message);
    }
  };
  const file = writes(h('input', { type: 'file', accept: '.json,application/json', class: 'sr', id: 'import-file', tabindex: '-1' }));
  file.addEventListener('change', () => {
    const f = file.files[0];
    file.value = '';
    if (f) run(() => act.import(f))();
  });
  return frame(
    'Dự án trên máy này',
    close,
    h(
      'ul',
      { class: 'projects' },
      list.map((p) =>
        h(
          'li',
          { class: p.id === session.id ? 'on' : '' },
          h('button', { type: 'button', class: 'project-row', disabled: Boolean(p.problem) || line.state === 'other', 'aria-current': p.id === session.id ? 'true' : null, onclick: run(() => act.open(p.id)) }, h('strong', { text: p.name }), h('span', { class: 'mute', text: p.problem ?? `${p.revisions} mốc • ${day(p.savedAt)} • ${STATES[p.approval][1].toLowerCase()}` })),
        ),
      ),
    ),
    why,
    h(
      'div',
      { class: 'row' },
      writes(h('button', { type: 'button', class: 'primary', onclick: run(() => act.create('blank')), text: 'Dự án mới' })),
      writes(h('button', { type: 'button', class: 'plain', onclick: () => file.click(), text: 'Mở tệp JSON…' })),
      file,
      writes(h('button', { type: 'button', class: 'plain', onclick: run(() => act.create('sample')), text: 'Tạo dự án mẫu' })),
    ),
    h('h3', { text: `Dự án đang mở: ${session.project.name}` }),
    h('div', { class: 'row' }, writes(h('button', { type: 'button', class: 'plain', onclick: act.rename, text: 'Đổi tên…' })), writes(h('button', { type: 'button', class: 'plain', onclick: run(act.duplicate), text: 'Nhân bản' }))),
    whereabouts(meta, session.id, `#${session.id}`),
  );
}
