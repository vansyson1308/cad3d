// What the pages of projects made of several solids have in common: words to the user, dialogs, the
// list of projects, what is typed and not stored, and what happens when a project is changed
// elsewhere meanwhile.

import { api } from './api.js';
import { $, clock, day, download, h, icon, who } from './dom.js';
import { same } from './docksession.js';
import { MOST, begin, picked } from './empty.js';
import { whereabouts } from './handover.js';
import { line, making, writes } from './line.js';

const [dialog, box] = [$('dialog'), $('notice')];
const home = box.parentElement;
let hush = 0;
export function notice(text, bad = false, act = null) {
  clearTimeout(hush);
  // What is under a dialog can be neither read well nor clicked.
  if (dialog.open) dialog.append(box);
  box.className = `notice${bad ? ' is-bad' : ''}`;
  box.replaceChildren(h('span', { text }), ...(act ? [h('button', { type: 'button', class: 'link', onclick: act.run, text: act.text })] : []),
    h('button', { type: 'button', class: 'square', onclick: () => (box.hidden = true) }, icon('close'), h('span', { class: 'sr', text: 'Đóng' })));
  box.hidden = false;
  if (!bad && !act) hush = setTimeout(() => (box.hidden = true), 9000);
}
/** `work`, with what goes wrong in it told to the user. */
export const safely = (work) => async (...args) => {
  try {
    return await work(...args);
  } catch (e) {
    // What the page called off itself, as its dialog was shut or gave way to another, is no fault.
    if (e.name !== 'AbortError') notice(e.message, true);
    return undefined;
  }
};

/** Lives as long as the dialog that is open now, and not into the next one. */
let shown = new AbortController();
const left = () => {
  shown.abort();
  if (box.parentElement !== home) home.append(box);
};
export const close = () => {
  left();
  dialog.close();
};
/**
 * The dialog as it is open now, for work that takes a while: whether it is `gone`, a `signal` that
 * says so, and to `close` it, but no other that was opened since.
 */
export const here = () => {
  const { signal } = shown;
  return {
    signal,
    get gone() {
      return signal.aborted;
    },
    close: () => signal.aborted || close(),
  };
};
export function ask(title, ...body) {
  left();
  shown = new AbortController();
  dialog.replaceChildren(
    h('div', { class: 'dialog-head' }, h('h2', { id: 'dialog-title', text: title }), h('button', { type: 'button', class: 'square', onclick: close }, icon('close'), h('span', { class: 'sr', text: 'Đóng' }))),
    h('div', { class: 'dialog-body' }, ...body),
  );
  dialog.setAttribute('aria-labelledby', 'dialog-title');
  if (!dialog.open) dialog.showModal();
  dialog.querySelector('[autofocus], .dialog-body button, .dialog-body input')?.focus();
  return here();
}
// Shut with Esc it says so before; of its end it tells a moment later, when another may be open.
dialog.addEventListener('cancel', left);
dialog.addEventListener('close', () => dialog.open || left());
dialog.addEventListener('click', (e) => e.target === dialog && close());

export const narrow = matchMedia('(max-width: 1099px)');
export function drawer(name) {
  for (const b of document.querySelectorAll('.tabs button')) {
    const on = b.dataset.panel === name;
    b.setAttribute('aria-expanded', String(on));
    $(b.dataset.panel).classList.toggle('open', on);
  }
  document.body.dataset.drawer = name ?? '';
}

/** What an address asks for. A link followed is read from its event: by the time the page hears of
 * it, the page may have written what it showed over the address. */
export const address = (url = location.href) => new URLSearchParams(new URL(url).hash.slice(1));
export const on = (id, run) => $(id).addEventListener('click', run);
/** The latest changes in words, the last one first. */
export const story = (log) => h('ul', { class: 'log' }, ...log.map((l) => h('li', {}, l.what, h('br'), h('small', { text: `${who(l.by)} • ${clock(l.at)}` }))));
const failing = (e) => (e?.findings ?? []).filter((f) => f.severity !== 'caution').length;

export class Bench {
  /**
   * `about` says which kind of project this is: its `routes`, the `kind` changes are told under, a
   * `title`, the name a new one `starts` with, a `line` on a listed one, where the `last` one is
   * remembered, every `paths()` of its figures, a `label(path)` and the words `said(value)` for
   * them, and what to do before another project is shown (`turn`) and to `remember` it. A kind that
   * does not start from figures of its own says how it does: what an `empty` folder shows, and what
   * makes a project `anew`, or none where the user thinks better of it.
   */
  constructor(session, model, about) {
    Object.assign(this, { session, model, about });
    this.open = safely(async (id) => {
      const from = here();
      if (id === session.id) return close();
      if (this.may()) await this.use(await about.routes.open(id), from);
      return undefined;
    });
    for (const id of ['undo', 'redo']) writes($(id));
    on('open-projects', safely(() => this.projects()));
    on('undo', safely(() => session.step(false)));
    on('redo', safely(() => session.step(true)));
    on('fit', () => model.fit());
    on('zoom-in', () => model.zoom(1.3));
    on('zoom-out', () => model.zoom(1 / 1.3));
    for (const b of document.querySelectorAll('[id^="look-"]')) b.addEventListener('click', () => model.look(b.id.slice(5)));
    for (const [id, name] of [['undo', 'undo'], ['redo', 'redo'], ['zoom-in', 'plus'], ['zoom-out', 'minus'], ['fit', 'fit']]) $(id).prepend(icon(name));
    $('open-projects').append(icon('down'));
    for (const [panel, name] of [['inputs', 'inputs'], ['results', 'list']]) document.querySelector(`.tabs [data-panel="${panel}"]`).prepend(icon(name));
    document.querySelector('.tabs').addEventListener('click', (e) => {
      const name = e.target.closest('button')?.dataset.panel;
      if (name) drawer(document.body.dataset.drawer === name ? null : name);
    });
    document.addEventListener('click', (e) => e.target.closest?.('[data-close]') && drawer(null));
    narrow.addEventListener('change', () => drawer(null));
    addEventListener('beforeunload', (e) => session.dirty && e.preventDefault());
    model.addEventListener('state', () => this.stageNote());
    let held = line.held;
    line.addEventListener('change', () => {
      // What could not be put forward meanwhile is looked at now.
      if (held && !line.held && session.stored && !session.fresh) session.examine(0);
      held = line.held;
    });
  }

  /** Whether what is typed here may be let go. */
  may() {
    return !this.session.dirty || confirm('Thay đổi đang gõ chưa được áp dụng. Bỏ đi?');
  }

  async use(answer, from = here()) {
    this.about.turn(answer);
    this.session.load(answer);
    line.reads = (lost) => this.session.reread(lost);
    // Another project may be there where the one before is gone.
    if (line.state === 'gone') line.check();
    this.remember();
    this.model.fit();
    from.close();
  }

  /** Puts what is shown into the address, so that it can be opened again as it was: at once, or
   * under a slider that moves on and on, twice a second and once more where it stops. Browsers
   * refuse an address that changes more often. */
  remember() {
    clearTimeout(this.later);
    const wait = (this.wrote ?? -Infinity) + 500 - performance.now();
    if (wait > 0) this.later = setTimeout(() => this.write(), wait);
    else this.write();
  }

  write() {
    this.wrote = performance.now();
    const a = new URLSearchParams({ project: this.session.id, ...this.about.remember() });
    try {
      history.replaceState(null, '', `#${a}`);
    } catch {
      // The address stays behind; what is shown does not depend on it.
    }
    try {
      localStorage.setItem(this.about.last, this.session.id);
    } catch {
      // Without storage the page opens the newest project instead.
    }
  }

  /** The project the page opens with. */
  async first() {
    const { routes, last, starts, title } = this.about;
    let before = null;
    try {
      before = localStorage.getItem(last);
    } catch {
      // Storage may be shut off; the newest project opens then.
    }
    for (const id of [address().get('project'), before]) {
      if (!id) continue;
      try {
        return await routes.open(id);
      } catch (e) {
        if (e.code === 'offline') throw e;
      }
    }
    const newest = async () => {
      const [latest] = (await routes.list()).filter((p) => !p.problem);
      return latest ? routes.open(latest.id) : null;
    };
    return (await newest()) ?? begin({
      title: `Chưa có dự án ${title} nào`,
      about: ['Chương trình không tự tạo gì trong thư mục dữ liệu. Tạo một dự án với số liệu khởi đầu rồi sửa ở cột bên trái, hoặc mở tệp dự án đã tải về trước đó.'],
      choices: [
        { id: 'begin-new', text: `Tạo dự án ${title}`, main: true, make: () => making(routes.list, () => routes.create(starts)) },
        { id: 'begin-file', text: 'Mở tệp JSON…', make: () => picked().then((text) => making(routes.list, () => routes.import(text))) },
      ],
      look: newest,
      ...this.about.empty,
    });
  }

  async projects() {
    const { session, about } = this;
    const [all, meta] = await Promise.all([about.routes.list(), api.meta()]);
    const name = h('input', { type: 'text', value: session.stored.name, maxlength: 80, id: 'rename', 'aria-label': 'Tên dự án' });
    const file = writes(h('input', { type: 'file', accept: '.json,application/json', class: 'sr', id: 'import-file', tabindex: '-1' }));
    file.addEventListener('change', safely(async () => {
      const [f] = file.files;
      file.value = '';
      if (f && this.may()) await this.bringIn(f);
    }));
    ask(`Dự án ${about.title}`,
      h('ul', { class: 'projects' }, ...all.map((p) => h('li', { class: p.id === session.id ? 'on' : '' },
        h('button', { type: 'button', class: 'project-row', disabled: p.problem !== null || line.state === 'other', onclick: () => this.open(p.id) },
          h('strong', { text: p.name }), h('small', { text: p.problem ?? `${about.line(p)}${day(p.savedAt)}` }))))),
      h('div', { class: 'row' }, writes(h('button', { type: 'button', class: 'primary', onclick: safely(async () => {
        const from = here();
        if (!this.may()) return;
        if (!about.anew) return void (await this.use(await making(about.routes.list, () => about.routes.create(about.starts)), from));
        const made = await about.anew();
        if (made) await this.use(made);
      }), text: 'Tạo dự án mới' })),
      writes(h('button', { type: 'button', class: 'plain', onclick: () => file.click(), text: 'Mở tệp JSON…' })), file),
      h('h3', { text: 'Dự án đang mở' }),
      h('div', { class: 'row' }, h('span', { class: 'box' }, name), writes(h('button', { type: 'button', class: 'plain', disabled: session.dirty, onclick: safely(async () => {
        const from = here();
        await session.rename(name.value);
        from.close();
      }), text: 'Đổi tên' }))),
      h('div', { class: 'choice' },
        h('button', { type: 'button', class: 'plain', id: 'project-file', disabled: session.dirty, onclick: safely(async () => {
          const f = await about.routes.projectFile(session.id);
          download(f.blob, f.name);
          notice(`Đã tải ${f.name}.`);
        }), text: 'Tải tệp dự án' }),
        h('span', { class: 'mute', text: session.dirty ? 'Áp dụng hoặc bỏ những số đang gõ rồi mới tải được.' : 'JSON có đủ các mốc và bản nháp, mở lại được trên máy khác.' })),
      whereabouts(meta, session.id, `${location.pathname.slice(1)}#project=${session.id}`));
  }

  /** Opens the project in the file `f` as one more. The file itself is only read. */
  async bringIn(f) {
    const from = here();
    if (f.size > MOST) throw new Error('Tệp quá lớn để là một dự án.');
    const text = await f.text();
    const made = await making(this.about.routes.list, () => this.about.routes.import(text));
    await this.use(made, from);
    notice(`Đã mở “${made.name}” thành dự án riêng, ${made.revisions.length} mốc.`);
  }

  /** The two states of a project changed here and elsewhere at once, and the ways on from there. */
  apart() {
    const { session, about } = this;
    const { stored, theirs } = session;
    const rows = about.paths().map((p) => [p, session.of(stored, p), session.value(p), session.of(theirs, p)]).filter(([, was, mine, other]) => !same(was, mine) || !same(was, other));
    const since = theirs.log.filter((l) => l.version > stored.version).reverse();
    const choice = (act, text, more, primary = false) => {
      const button = h('button', { type: 'button', class: primary ? 'primary' : 'plain', onclick: act, text });
      return h('div', { class: 'choice' }, primary ? writes(button) : button, h('span', { class: 'mute', text: more }));
    };
    ask('Hai bản khác nhau',
      story(since),
      h('table', { class: 'apart' },
        h('thead', {}, h('tr', {}, ...['Số liệu', 'Lúc bắt đầu', 'Ở trang này', 'Trên máy chủ'].map((t) => h('th', { scope: 'col', text: t })))),
        h('tbody', {}, ...rows.map(([p, was, mine, other]) => h('tr', { 'data-path': p },
          h('th', { scope: 'row' }, about.label(p), !same(was, mine) && !same(was, other) && h('small', { text: 'Cả hai cùng sửa' })),
          h('td', { text: about.said(was) }), h('td', { class: same(mine, was) ? '' : 'changed', text: about.said(mine) }), h('td', { class: same(other, was) ? '' : 'changed', text: about.said(other) }))))),
      choice(safely(async () => {
        const from = here();
        await this.use(await session.copy(), from);
      }), 'Nhân bản bản ở trang này', 'Cả hai bản cùng còn, mỗi bản một dự án.', true),
      choice(() => {
        session.onTop();
        close();
      }, 'Đặt thay đổi ở đây lên bản mới', 'Giữ số của máy chủ, chỉ thay những số đã gõ ở đây. Chưa ghi cho tới khi áp dụng.'),
      choice(() => {
        session.drop();
        close();
      }, 'Lấy bản trên máy chủ', 'Bỏ những số đã gõ ở đây.'));
  }

  /** What stands over the picture: why there is none, or why it is not of what is typed. */
  stageNote() {
    const { session, model } = this;
    if (!session.stored) return;
    const box = $('stage-note');
    let [text, bad, blank] = [null, false, false];
    if (model.error) [text, bad, blank] = [`Không xem được 3D: ${model.error} Các phép kiểm vẫn chạy bình thường.`, true, true];
    else if (session.theirs) [text, bad] = ['Hình này là trước khi dự án bị sửa ở nơi khác. So sánh hai bản để đi tiếp.', true];
    else if (session.bad.size) [text, bad] = ['Có ô chưa phải là số dùng được. Hình dưới chưa có thay đổi đó.', true];
    else if (session.seen.state === 'failed') [text, bad, blank] = [session.seen.message, true, true];
    else if (session.seen.state === 'waiting') text = 'Kernel đang dựng và soát…';
    else if (!this.drawable) [text, bad, blank] = [session.evaluation.findings.map((f) => f.message).join(' '), true, true];
    box.hidden = text === null;
    box.className = `stage-note${bad ? ' is-bad' : ''}${blank ? ' is-blank' : ''}`;
    box.replaceChildren(...(text ? [h('span', { text })] : []));
  }

  /** Whether what was found has solids to show. */
  get drawable() {
    const { meshes, evaluation } = this.session.seen;
    return Boolean(meshes && evaluation?.elements.length);
  }

  /** What the review of what is typed does not say yet, or null. */
  beyond() {
    return null;
  }

  /** What is typed and not stored, with what to do about it. */
  pending() {
    const { session } = this;
    const box = $('pending');
    const count = new Set([...Object.keys(session.set), ...session.bad.keys()]).size;
    box.hidden = !session.dirty && !session.theirs;
    if (box.hidden) return;
    if (session.theirs) {
      const last = session.theirs.log.at(-1);
      box.replaceChildren(h('div', {}, h('strong', { text: `${who(last.by)} vừa sửa dự án này: ${last.what}` }), h('span', { text: 'Những gì đã gõ ở đây vẫn còn nguyên và chưa ghi đè lên ai.' })),
        h('div', { class: 'row' }, h('button', { type: 'button', class: 'primary', id: 'compare', onclick: () => this.apart(), text: 'So sánh…' })));
      return;
    }
    const ready = session.fresh && session.seen.proposal && !session.bad.size;
    const faults = failing(session.evaluation);
    const state = session.bad.size ? 'Có ô chưa phải là số dùng được.' : !ready ? (session.seen.state === 'failed' ? 'Không áp dụng được.' : 'Đang soát…') : faults ? `Còn ${faults} chỗ chưa đạt nếu áp dụng.` : this.beyond() ?? 'Đã soát: không thấy chỗ vướng.';
    box.replaceChildren(h('div', {}, h('strong', { text: `Đang xem thử ${count} thay đổi, chưa ghi vào dự án` }), h('span', { text: state })),
      h('div', { class: 'row' },
        h('button', { type: 'button', class: 'plain', id: 'drop', onclick: () => session.drop(), text: 'Bỏ' }),
        writes(h('button', { type: 'button', class: 'primary', id: 'apply', disabled: !ready || session.writing, onclick: safely(() => session.apply()), text: 'Áp dụng' }))));
  }

  /** The name, how it is stored, and the steps back and forward. Whether something is under way. */
  bar() {
    const { session } = this;
    const { stored } = session;
    $('project-name').textContent = stored.name;
    document.title = `${stored.name} • ${this.about.title}`;
    const save = $('save');
    const lost = line.held;
    save.className = `save ${session.theirs ? 'is-conflict' : lost ? 'is-failed' : 'is-saved'}`;
    save.textContent = session.theirs ? 'Có bản mới trên máy chủ' : lost ? { other: 'Đang mở kho khác', gone: 'Không mở lại được dự án' }[line.state] ?? 'Mất liên lạc với chương trình' : session.writing ? 'Đang lưu…' : session.dirty ? 'Có thay đổi chưa áp dụng' : `Đã lưu ${clock(stored.savedAt)}`;
    const busy = session.writing || session.dirty;
    $('undo').disabled = busy || !stored.undo.length;
    $('redo').disabled = busy || !stored.redo.length;
    $('undo').title = stored.undo.length ? `Hoàn tác: ${stored.undo.at(-1)}` : '';
    $('redo').title = stored.redo.length ? `Làm lại: ${stored.redo.at(-1)}` : '';
    return busy;
  }

  /** The tab of the results, and the outcome in words once for each answer, for those who cannot see
   * the picture change. */
  outcome(word) {
    const { session } = this;
    const faults = failing(session.evaluation);
    $('results-tab').textContent = session.fresh && faults ? `Kết quả (${faults} lỗi)` : 'Kết quả';
    if (session.fresh && this.told !== session.asked) {
      this.told = session.asked;
      $('live').textContent = faults ? `${word}: ${faults} lỗi.` : word;
    }
  }

  /** Takes in what was changed elsewhere, unless something typed here is in its way. */
  async hear(changes) {
    const { session, about } = this;
    const mine = changes.filter((c) => c.kind === about.kind);
    const own = mine.findLast((c) => c.id === session.id && c.version > session.version);
    if (own) {
      const met = await session.refresh();
      if (met === 'taken' || met === 'kept') notice(`${who(own.by)}: ${own.what}.${met === 'taken' && own.by.startsWith('mcp:') ? ' Có thể hoàn tác.' : ''}`);
      return;
    }
    const other = mine.findLast((c) => c.id !== session.id && c.by.startsWith('mcp:'));
    if (other) notice(`${who(other.by)} ở dự án “${other.name}”: ${other.what}.`, false, { text: 'Mở', run: () => this.open(other.id) });
  }
}

/** Says that the page could not begin, and why. */
export function shut(e) {
  $('results').replaceChildren(h('section', { class: 'headline is-bad' }, h('p', { class: 'lead', text: e.message }), h('button', { type: 'button', class: 'primary', onclick: () => location.reload(), text: 'Thử lại' })));
  $('project-name').textContent = 'Chưa mở được';
}
