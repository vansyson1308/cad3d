// What a declared model is made of, at the left: its parameters, its parts with the profiles and
// features they are built from, and where the parts stand. Whatever is chosen shows its details at
// its own row; what the kernel could not make says so there, with the reason and what to do.

import { $, h, icon, kept, mark, s } from './dom.js';
import { writes } from './line.js';
import { called, deed, figure, following, formula, giver, isFigure, loopsOf, ordered, placing, shown, sizesOf, uses, written } from './modeltext.js';
import { jointsOf, rows, wanted } from './motiontree.js';
import { format, parse, show } from './number.js';

/** The number of a plain figure, however its unit is written. */
export const plain = (v) => (typeof v === 'number' ? v : isFigure(v) && typeof (v.mm ?? v.deg) === 'number' ? (v.mm ?? v.deg) : null);
/** The figure `v` with another number in it. */
const renewed = (v, n) => (typeof v === 'number' ? n : 'mm' in v ? { mm: n } : { deg: n });
const UNITS = { length: 'mm', angle: '°' };
const SYMBOLS = { mm: ' mm', deg: '°', 1: '' };
/** A figure the kernel worked out, with its unit. */
export const amount = (v, unit, places = 3) => kept(`${show(v, places)}${SYMBOLS[unit] ?? ''}`);
const triple = (p) => `(${p.map((v) => show(v)).join('; ')})`;
export const boxed = (a, b) => kept(`${b.map((v, i) => show(v - a[i], 2)).join(' × ')} mm`);
export const volume = (v) => kept(`${show(v, 1)} mm³`);

const AXES = { '0,0,1': 'dọc Z', '0,1,0': 'dọc Y', '1,0,0': 'dọc X' };
const along = (d) => AXES[d.map((v) => Math.abs(Math.round(v * 1e6) / 1e6)).join(',')] ?? `theo hướng ${triple(d)}`;
/** The round faces of a part, alike ones together. */
export function rounds(all) {
  const out = new Map();
  for (const r of all) {
    const text = `${r.side === 'hole' ? 'Lỗ' : 'Trụ'} Ø${show(r.diameterMm)}, ${along(r.direction)}`;
    out.set(text, (out.get(text) ?? 0) + 1);
  }
  return [...out].map(([text, n]) => `${text}${n > 1 ? `: ${n}` : ''}`);
}

const eye = (off) => s('svg', { viewBox: '0 0 20 20', class: 'icon', 'aria-hidden': 'true' },
  s('path', { d: 'M2 10s3-5 8-5 8 5 8 5-3 5-8 5-8-5-8-5z' }), s('circle', { cx: 10, cy: 10, r: 2.2 }), off && s('path', { d: 'M3.500 16.500 16.500 3.500' }));
export const facts = (rows) => h('dl', { class: 'facts' }, ...rows.filter(Boolean).map(([name, value]) => h('div', {}, h('dt', { text: name }), h('dd', {}, ...[value].flat().map((v) => h('span', { text: v }))))));

/** Puts `rows`, `[key, sign, make]`, into `list`. One that reads as it did stays the very node. */
function fill(list, rows) {
  const had = new Map([...list.children].map((n) => [n.dataset.key, n]));
  rows.forEach(([key, sign, make], k) => {
    let node = had.get(key);
    had.delete(key);
    if (node?.sign !== sign) {
      const now = make();
      now.dataset.key = key;
      now.sign = sign;
      node?.replaceWith(now);
      node = now;
    }
    if (list.children[k] !== node) list.insertBefore(node, list.children[k] ?? null);
    node.renew?.();
  });
  for (const n of had.values()) n.remove();
}

export class Tree {
  /** Parts the user folded or unfolded. */
  folds = new Map();
  view = { chosen: null, hidden: new Set() };

  /**
   * `act` is what a row does: `choose(key)`, `hide(names, on)` for placed parts, `json(path, title)`
   * to edit a place as it is written, and `enter()` from a field.
   */
  constructor(host, session, act) {
    Object.assign(this, { session, act });
    const group = (id, title) => h('section', { class: 'group', 'data-group': id }, h('h3', {}, title, h('small', { id: `count-${id}` })), h('ul', { class: 'tree', id: `tree-${id}` }));
    host.replaceChildren(
      h('div', { class: 'drawer-head' }, h('h2', { text: 'Mô hình' }), h('button', { type: 'button', class: 'square', 'data-close': 'inputs' }, icon('close'), h('span', { class: 'sr', text: 'Đóng' }))),
      h('div', { id: 'strays' }),
      group('parameters', 'Tham số'), group('parts', 'Chi tiết'), group('occurrences', 'Chỗ đặt trong cụm'), group('motion', 'Khớp'), group('target', 'Đường mục tiêu'));
  }

  /** What is wrong at `path`, or within it where that has no row of its own. */
  faults(path) {
    return (this.session.evaluation?.problems ?? []).filter((p) => p.path === path || p.path.startsWith(`${path}.`));
  }

  /** `view` is what is chosen and which placed parts are hidden. */
  draw(view) {
    this.view = view;
    const { session } = this;
    const { model, evaluation } = session;
    // What is drawn anew keeps the keyboard where it was.
    const at = document.activeElement?.dataset?.at;
    const parts = Object.entries(model.parts);
    const many = parts.reduce((n, [, p]) => n + Object.keys(p.features).length, 0) > 40;
    fill($('tree-parameters'), Object.entries(model.parameters).map(([id, p]) => [`parameters.${id}`, JSON.stringify([session.id, id, p.title, p.kind, plain(p.value) === null]), () => this.parameter(id)]));
    fill($('tree-parts'), parts.map(([id, p]) => {
      const key = `parts.${id}`;
      const found = evaluation?.parts?.find((x) => x.id === id);
      const copies = this.copies((o) => o.part === id);
      const open = this.folds.get(key) ?? (!many || found?.status === 'failed');
      const chosen = view.chosen === key || view.chosen?.startsWith(`${key}.`) ? view.chosen : null;
      const one = { id, p, key, found, copies, open, chosen, locked: session.stored.locks.includes(key), off: copies.length > 0 && copies.every((c) => view.hidden.has(c.id)), colour: session.seen.meshes?.parts.find((m) => m.part === id)?.color };
      return [key, JSON.stringify([session.id, one, this.faults(key), session.writing]), () => this.part(one)];
    }));
    fill($('tree-occurrences'), Object.entries(model.occurrences).map(([id, o]) => {
      const key = `occurrences.${id}`;
      const copies = this.copies((c) => c.occurrence === id);
      const chosen = view.chosen === key || copies.some((c) => view.chosen === `placed ${c.id}`) ? view.chosen : null;
      const one = { id, o, key, copies: copies.map((c) => ({ ...c, off: view.hidden.has(c.id) })), chosen, open: this.folds.get(key) ?? chosen !== null, title: called(model.parts[o.part], o.part), failed: evaluation?.parts?.find((x) => x.id === o.part)?.status === 'failed' };
      return [key, JSON.stringify([session.id, one, this.faults(key)]), () => this.occurrence(one)];
    }));
    for (const group of ['parameters', 'parts', 'occurrences']) $(`count-${group}`).textContent = String(Object.keys(model[group]).length);
    // A model that stands still has no such branch.
    const joints = rows(this);
    fill($('tree-motion'), joints);
    $('tree-motion').parentElement.hidden = !joints.length;
    $('count-motion').textContent = joints.length ? String(Object.keys(model.motion.joints ?? {}).length) : '';
    const way = wanted(this);
    fill($('tree-target'), way);
    $('tree-target').parentElement.hidden = !way.length;
    $('count-target').textContent = way.length ? String(way.length - 1) : '';
    // Of a locked place that is gone since nothing is left to unlock it at.
    const strays = session.stored.locks.filter((l) => !/^(parameters|parts)\.[^.]+$/.test(l) || !this.there(l));
    $('strays').replaceChildren(...strays.map((l) => h('p', { class: 'stray' }, icon('lock'), h('span', { text: `Còn khóa ${l}` }), this.locker(l, l))));
    if (at && document.activeElement === document.body) document.querySelector(`#inputs [data-at="${CSS.escape(at)}"]`)?.focus({ preventScroll: true });
  }

  there(path) {
    return path.split('.').reduce((v, k) => v?.[k], this.session.model) !== undefined;
  }

  copies(mine) {
    return (this.session.evaluation?.occurrences ?? []).filter(mine);
  }

  /** The button that locks `path` against programs, or opens it to them. */
  locker(path, name) {
    const { session } = this;
    const button = writes(h('button', { type: 'button', class: 'square lock', 'data-lock': path, 'data-at': `lock ${path}`, onclick: () => this.act.lock(path, !session.stored.locks.includes(path)) }));
    button.renew = () => {
      const on = session.stored.locks.includes(path);
      button.setAttribute('aria-pressed', String(on));
      button.title = on ? 'Đang khóa: trợ lý AI không đổi được. Bấm để mở khóa.' : 'Khóa để trợ lý AI không đổi được';
      button.disabled = session.writing;
      if (button.on !== on) button.replaceChildren(icon(on ? 'lock' : 'open'), h('span', { class: 'sr', text: `Khóa ${name}` }));
      button.on = on;
    };
    button.renew();
    return button;
  }

  name(key, title, id, ...before) {
    const on = this.view.chosen === key;
    return h('button', { type: 'button', class: 'name-of', 'data-at': key, 'data-choose': key, 'aria-expanded': String(on), onclick: () => this.act.choose(on ? null : key) },
      ...before, h('span', { class: 'node-title', text: title ?? id }), title && h('code', { text: id }));
  }

  /** What is wrong, with the reason and the remedy. */
  why(all) {
    return all.map((p) => h('p', { class: `fault is-${p.severity}`, 'data-code': p.code }, mark(p.severity === 'caution' ? 'caution' : 'rule'),
      h('span', {}, h('strong', { text: p.reason }), ` ${p.remedy ?? ''}`)));
  }

  json(path, title) {
    return h('div', { class: 'row' }, h('button', { type: 'button', class: 'link', 'data-at': `json ${path}`, 'data-json': path, onclick: () => this.act.json(path, title), text: 'Sửa dạng JSON…' }));
  }

  // Parameters.

  parameter(id) {
    const { session } = this;
    const path = `parameters.${id}.value`;
    const key = `parameters.${id}`;
    const now = () => session.model.parameters[id];
    const { title, kind } = now();
    const node = h('li', { class: 'node param' });
    const lock = this.locker(key, called(now(), id));
    const [formulaText, value] = [h('span', { class: 'formula' }), h('output', { class: 'num' })];
    const was = h('small', { class: 'was', hidden: true });
    const from = h('small', { class: 'origin' });
    const why = h('div', { class: 'faults', id: `why-${id}` });
    const more = h('div', { class: 'more', hidden: true });
    const about = h('div', {});
    let field = null;
    if (plain(now().value) !== null) {
      const input = h('input', { id: `p-${id}`, type: 'text', inputmode: 'decimal', autocomplete: 'off', 'data-path': path, 'aria-describedby': why.id, 'aria-label': `${title ?? id}${UNITS[kind] ? `, ${kind === 'angle' ? 'độ' : 'mm'}` : ''}` });
      input.addEventListener('input', () => {
        const n = parse(input.value.replace(/\s*°\s*$/, ''));
        const { min, max } = now();
        if (!n.ok) session.spoil(path, n.message);
        else if (kind === 'count' && !Number.isInteger(n.value)) session.spoil(path, 'Số lượng là một số nguyên.');
        else if (n.value < (min ?? -Infinity) || n.value > (max ?? Infinity)) session.spoil(path, bounds(now(), kind));
        else session.put(path, renewed(session.was(path) !== undefined && plain(session.was(path)) !== null ? session.was(path) : now().value, n.value));
      });
      input.addEventListener('blur', () => {
        if (!session.bad.has(path)) input.value = format(plain(now()?.value ?? 0) ?? 0);
      });
      input.addEventListener('keydown', (e) => e.key === 'Enter' && this.act.enter());
      field = h('span', { class: 'box' }, input, UNITS[kind] && h('span', { class: 'unit', text: UNITS[kind] }));
      field.input = input;
    }
    const nameHost = h('span', { class: 'name-host' });
    node.append(h('div', { class: 'node-row' }, nameHost, field ?? value, lock), ...[field ? null : formulaText, from, was, why, more].filter(Boolean));
    more.append(about, this.json(path, called(now(), id)));
    node.renew = () => {
      const p = now();
      const on = this.view.chosen === key;
      const bad = session.bad.get(path) ?? null;
      const other = path in session.set;
      const known = session.evaluation?.values?.[id];
      if (nameHost.on !== on) nameHost.replaceChildren(this.name(key, title, id));
      nameHost.on = on;
      node.classList.toggle('on', on);
      lock.renew();
      if (field) {
        const { input } = field;
        const n = parse(input.value);
        const typing = input === document.activeElement && n.ok && n.value === plain(p.value);
        if (!bad && !typing) input.value = format(plain(p.value));
        field.classList.toggle('is-new', other);
        input.setAttribute('aria-invalid', String(bad !== null));
      } else {
        formulaText.textContent = kept(`= ${formula(p.value)}`);
        value.textContent = known ? amount(known.value, known.unit) : '…';
        value.classList.toggle('stale', !session.fresh);
      }
      // What is typed and not applied yet is of nobody yet: who gives it is taken down as it is applied.
      const origin = session.stored.valueOrigins?.[key] ?? {};
      from.dataset.by = other ? 'new' : origin.source?.by ?? 'unknown';
      from.textContent = other ? 'Nguồn: ghi khi áp dụng' : `Nguồn: ${giver(origin.source)}`;
      was.hidden = !other;
      was.textContent = other ? kept(`đang lưu ${figure(session.was(path), { length: 'mm', angle: 'deg' }[kind] ?? '1')}`) : '';
      why.replaceChildren(...(bad ? [h('p', { class: 'why', text: bad })] : this.why(this.faults(key))));
      more.hidden = !on;
      if (!on) return;
      const reach = following(session.model, id);
      const used = (group, one) => Object.entries(session.model[group]).filter(([, v]) => uses(v, reach)).map(([k, v]) => one(v, k));
      const others = [...reach].filter((x) => x !== id);
      const list = [...others.map((x) => `tham số ${x}`), ...used('parts', (v, k) => called(v, k)), ...used('occurrences', (v, k) => `chỗ đặt ${k}`)];
      about.replaceChildren(facts([
        ['Loại', { length: 'Chiều dài, mm', angle: 'Góc, độ', count: 'Số lượng', number: 'Số' }[kind] ?? kind],
        (p.min !== undefined || p.max !== undefined) && ['Khoảng cho phép', bounds(p, kind)],
        !other && ['Cách khai', written(origin)],
        !other && ['Nguồn', shown(origin.source)],
        ['Dùng ở', list.length ? list.join(', ') : 'chưa chỗ nào'],
      ]));
    };
    return node;
  }

  // Parts, and what they are made of.

  part({ id, p, key, found, copies, open, locked, off, colour }) {
    const { view } = this;
    const failed = found?.status === 'failed';
    const chip = h('span', { class: `swatch${failed ? ' is-none' : ''}` });
    if (colour && !failed) chip.style.background = `rgb(${colour.join(' ')})`;
    const inside = new Set([...Object.keys(p.features).map((f) => `${key}.features.${f}`), ...Object.keys(p.profiles).map((f) => `${key}.profiles.${f}`)]);
    const own = this.faults(key).filter((f) => ![...inside].some((x) => f.path === x || f.path.startsWith(`${x}.`)));
    const quantity = found?.quantity ?? null;
    const m = found?.measures;
    const node = h('li', { class: `node part${view.chosen === key ? ' on' : ''}${failed ? ' is-failed' : ''}`, 'data-part': id },
      h('div', { class: 'node-row' },
        this.fold(key, open, called(p, id)),
        this.name(key, p.title, id, chip),
        quantity !== null && h('span', { class: 'num quantity', title: 'Số khối trong cụm', text: `×${quantity}` }),
        copies.length > 0 && !failed && this.eye(`chi tiết ${called(p, id)}`, copies.map((c) => c.id), off, key),
        this.locker(key, called(p, id))),
      failed && h('p', { class: 'fault is-error none' }, mark('rule'), h('strong', { text: 'Không dựng được nên không có khối nào để hiện.' })),
      ...this.why(own),
      view.chosen === key && h('div', { class: 'more' }, facts([
        m && ['Kích thước', boxed(m.bboxMin, m.bboxMax)],
        m && ['Hộp bao', `${triple(m.bboxMin)} tới ${triple(m.bboxMax)}`],
        m && ['Thể tích', volume(m.volumeMm3)],
        m?.massGrams !== undefined && ['Khối lượng', kept(`${show(m.massGrams, 2)} g`)],
        m && ['Lỗ xuyên', String(m.throughHoles)],
        m?.rounds.length > 0 && ['Mặt trụ', rounds(m.rounds)],
        m && ['Số mặt', String(m.faces)],
        p.density !== undefined && ['Khối lượng riêng', kept(`${show(p.density)} g/cm³`)],
        quantity !== null && ['Số khối', String(quantity)],
      ])),
      open && h('ul', { class: 'tree inner' },
        ...Object.entries(p.profiles).map(([f, profile]) => this.piece({ key: `${key}.profiles.${f}`, id: f, word: 'biên dạng', text: Object.keys(profile.loops).length > 1 ? `${Object.keys(profile.loops).length} vòng` : loopsOf(profile).at(-1)[1], more: loopsOf(profile), title: `${called(p, id)}: biên dạng ${f}` })),
        ...ordered(p).map(({ id: f, needed }, k) => {
          const made = found?.features?.find((x) => x.id === f);
          const state = failed && f === p.body && made?.status === 'built' ? 'failed' : (made?.status ?? null);
          return this.piece({ key: `${key}.features.${f}`, id: f, word: `bước ${k + 1}`, body: f === p.body, needed, state, text: deed(p.features[f]), title: `${called(p, id)}: feature ${f}`, more: [
            ...sizesOf(p.features[f]),
            made?.volumeMm3 !== undefined && ['Thể tích', volume(made.volumeMm3)],
            made?.bodies > 1 && ['Số khối', String(made.bodies)],
          ] });
        })));
    if (locked) node.classList.add('is-locked');
    return node;
  }

  /** One profile or feature of a part. */
  piece({ key, id, word, text, more, title, body = false, state = null, needed = true }) {
    const on = this.view.chosen === key;
    const faults = this.faults(key);
    const bad = state === 'failed' || faults.some((f) => f.severity !== 'caution');
    const said = bad ? 'chưa được' : { notBuilt: 'chưa dựng, chờ bước trước', unused: 'không dùng' }[state] ?? (needed ? null : 'không dùng');
    return h('li', { class: `piece${on ? ' on' : ''}${bad ? ' is-failed' : ''}`, 'data-key': key },
      h('div', { class: 'node-row' }, this.name(key, null, id), body && h('span', { class: 'body-of', text: 'thân' }), h('small', { text: word }), said && h('small', { class: `state-of${bad ? ' is-bad' : ''}`, text: said })),
      h('p', { class: 'deed', text: kept(text) }),
      ...this.why(faults),
      on && h('div', { class: 'more' }, more.filter(Boolean).length > 0 && facts(more.filter(Boolean).map(([n, v]) => [n, kept(v)])), this.json(key, title)));
  }

  fold(key, open, name) {
    return h('button', { type: 'button', class: 'fold', 'data-at': `fold ${key}`, 'data-fold': key, 'aria-expanded': String(open), onclick: () => {
      this.folds.set(key, !open);
      this.draw(this.view);
    } }, icon('down'), h('span', { class: 'sr', text: `${open ? 'Thu gọn' : 'Mở'} ${name}` }));
  }

  eye(name, names, off, key) {
    return h('button', { type: 'button', class: 'square', 'data-at': `eye ${key}`, 'data-eye': key, 'aria-pressed': String(off), title: off ? 'Hiện lại' : 'Ẩn khỏi hình', onclick: () => this.act.hide(names, !off) }, eye(off), h('span', { class: 'sr', text: `Ẩn ${name}` }));
  }

  // Where the parts stand.

  occurrence({ id, o, key, copies, open, title, failed }) {
    const { view } = this;
    const single = copies.length === 1 && copies[0].id === id;
    const off = copies.length > 0 && copies.every((c) => c.off);
    const names = copies.map((c) => c.id);
    return h('li', { class: `node place${view.chosen === key ? ' on' : ''}${failed ? ' is-failed' : ''}` },
      h('div', { class: 'node-row' },
        single || !copies.length ? h('span', { class: 'fold' }) : this.fold(key, open, id),
        this.name(key, null, id),
        h('small', { class: 'of-part', text: title }),
        copies.length > 1 && h('span', { class: 'num quantity', text: `×${copies.length}` }),
        copies.length > 0 && !failed && this.eye(`chỗ đặt ${id}`, names, off, key)),
      ...this.why(this.faults(key)),
      view.chosen === key && h('div', { class: 'more' }, facts([...placing(o).map(([n, v]) => [n, kept(v)]), !placing(o).length && ['Cách đặt', 'Đúng tại gốc của cụm'], ...(single && !failed ? stands(copies[0]) : [])]), single && this.held(copies[0].id), this.json(key, `Chỗ đặt ${id}`)),
      open && !single && h('ul', { class: 'tree inner' }, ...copies.map((c) => {
        const mine = `placed ${c.id}`;
        return h('li', { class: `piece${view.chosen === mine ? ' on' : ''}`, 'data-key': mine },
          h('div', { class: 'node-row' }, this.name(mine, null, c.id), !failed && this.eye(`bản ${c.id}`, [c.id], c.off, mine)),
          view.chosen === mine && h('div', { class: 'more' }, facts(stands(c)), this.held(c.id)));
      })));
  }

  /** The joints that hold the placed part `id`, each with the way to its row. */
  held(id) {
    const all = jointsOf(this.session.evaluation?.motion, id);
    return all.length > 0 && h('p', { class: 'held', 'data-held': id }, 'Khớp ở đây: ', ...all.flatMap((j, k) => [k ? ', ' : '', h('button', { type: 'button', class: 'link', 'data-joint': j.id, onclick: () => this.act.choose(`motion.joints.${j.id}`), text: j.id })]));
  }
}

const bounds = ({ min, max }, kind) => {
  const unit = { length: ' mm', angle: '°' }[kind] ?? '';
  const say = (v) => kept(`${show(v)}${unit}`);
  if (min === undefined) return `Tới ${say(max)}.`;
  return max === undefined ? `Từ ${say(min)} trở lên.` : `Từ ${say(min)} tới ${say(max)}.`;
};

/** Where one placed part stands. */
export const stands = (c) => [
  ['Gốc', triple(c.origin)],
  ['Trục X, Z của nó', [0, 2].map((k) => triple(c.rotation.map((row) => row[k])))],
  ...(c.bboxMin ? [['Kích thước', boxed(c.bboxMin, c.bboxMax)], ['Hộp bao', `${triple(c.bboxMin)} tới ${triple(c.bboxMax)}`]] : []),
];
