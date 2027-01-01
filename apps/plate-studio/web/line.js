// The line to the program that keeps the store. That program can end under an open page, and what
// answers there next may be another run of it, on files that were changed meanwhile, or another
// store. So nothing is written while the line is down, nor after it until the store, the open
// project, its version and its content have been read again; and a write whose answer never came is
// looked up, not sent again.

import { h, mark } from './dom.js';

const code = (hash) => hash.slice(0, 12);
/** How long the page says that all is as it was. */
const LONG = 9000;

/**
 * Whether a write onto `version` is in `now`, the project read again: where it moved on, `yes` tells
 * by what the write makes. It is true, false, or nothing where it cannot be told.
 */
export const since = (version, yes) => (now) => (now.version <= version ? false : yes(now) || null);

/** The same of an export of the revision `id`: `had` lists those there were, `of(now)` those there
 * are. One made again is the package it was, and is not listed anew. */
export function exported(had, id, of) {
  const count = (all) => all.filter((x) => x.revision === id).length;
  const before = count(had);
  return (now) => count(of(now)) > before || (before ? null : false);
}

/** Makes a project by `write`. Where its answer is lost, `list()` tells by what name it is there. */
export async function making(list, write) {
  const had = new Set((await list()).map((p) => p.id));
  const stored = async () => {
    const more = (await list()).filter((p) => !had.has(p.id));
    return more.length > 1 ? null : (more[0]?.name ?? false);
  };
  return line.sure('dự án vừa tạo', stored, write);
}

class Line extends EventTarget {
  /** `up`, `down`, `checking` what is there now, `other` where that is another store, or `gone`
   * where it is this one without the project. */
  state = 'up';
  /** What the page works with: the run of the program and the store. */
  run = null;
  place = null;
  folder = null;
  /** A write whose answer never came: `what` it was, and `stored(now)`, which tells whether it is in
   * the project read again, or by what name. */
  lost = null;
  /** Reads what the page shows again, given `lost`: how it was and is, where there is something. */
  reads = null;
  /** What there is to say, once all was read again. */
  news = null;

  /** Whether nothing may be written now. */
  get held() {
    return this.state !== 'up';
  }

  /** Why nothing is written now, in words. */
  get why() {
    if (this.state === 'other') return 'Địa chỉ này đang mở kho khác, không ghi vào đó.';
    if (this.state === 'gone') return 'Không mở lại được dự án này trong kho.';
    return 'Đang mất liên lạc với Plate Studio, chưa ghi được.';
  }

  turn(state, news = null) {
    clearTimeout(this.timer);
    this.state = state;
    this.news = news;
    if (news && !news.stays) this.timer = setTimeout(() => this.turn('up'), LONG);
    draw(this);
    this.dispatchEvent(new Event('change'));
  }

  /** A request was cut off. That alone says nothing of the program: the browser cuts them too, as a
   * page goes away, whose last edit is then still to be sent. So it is asked once more. */
  async fell() {
    if (this.state === 'down') return;
    if (this.state !== 'up') return this.turn('down');
    try {
      this.heard(await this.ask());
    } catch {
      if (this.state === 'up') this.turn('down');
    }
  }

  /** A write went out and no answer came: `what` it was, and what tells whether it was stored. */
  broke(what = 'thay đổi vừa gửi', stored = () => null) {
    this.lost = { what, stored };
    this.turn('down');
    // Told to whoever sent it first.
    setTimeout(() => this.check());
  }

  /** Does `write`, which is known as `what` if its answer never comes. */
  async sure(what, stored, write) {
    try {
      return await write();
    } catch (e) {
      if (e.unsure) this.broke(what, stored);
      throw e;
    }
  }

  /** The program says who it is: the first time it is taken at its word. */
  heard(meta) {
    if (this.place === null) [this.run, this.place, this.folder] = [meta.run, meta.place, meta.dataFolder];
    else if (meta.run !== this.run || meta.place !== this.place) this.check();
    return meta;
  }

  /** The program answers with the mark `told`, which names its run. Whether the page may go on. */
  async reached(told) {
    const same = this.run === null || told.split('-')[0] === this.run;
    return (same && !this.held) || this.check();
  }

  /** Reads again all that writing depends on. Whether the page may write. */
  check() {
    this.checking ??= this.look().finally(() => (this.checking = null));
    return this.checking;
  }

  async look() {
    if (['up', 'down'].includes(this.state)) this.turn('checking');
    let meta;
    try {
      meta = await this.ask();
    } catch {
      this.turn('down');
      return false;
    }
    if (this.place !== null && meta.place !== this.place) {
      this.found = meta;
      if (this.state !== 'other') this.turn('other');
      return false;
    }
    if (this.state === 'other') this.turn('checking');
    const { lost } = this;
    let read;
    try {
      read = (await this.reads?.(lost)) ?? null;
    } catch (e) {
      if (e.code === 'offline') this.turn('down');
      else this.turn('gone', { stays: true, text: e.message });
      return false;
    }
    // The answer to a write under way may have been lost only now: that is to be looked up too.
    if (this.lost !== lost) return this.look();
    // Whatever is written from here on says that it goes to this run: another refuses it.
    [this.run, this.place, this.folder] = [meta.run, meta.place, meta.dataFolder];
    this.lost = null;
    this.turn('up', said(read, lost));
    return true;
  }

  /** Waits for `ms`, or until the line is up. */
  pause(ms) {
    return new Promise((done) => {
      const end = () => {
        if (this.held) return;
        this.removeEventListener('change', end);
        clearTimeout(late);
        done();
      };
      const late = setTimeout(() => {
        this.removeEventListener('change', end);
        done();
      }, ms);
      this.addEventListener('change', end);
    });
  }
}

/**
 * What was found, in words: `read` is `{ from, to, same, stored, left }`, the version and content
 * the page showed and those there are, whether nothing differs, what became of `lost`, and what is
 * still on the page alone.
 */
function said(read, lost) {
  const words = ['Đã nối lại với Plate Studio, đúng kho cũ.'];
  const stored = read?.stored ?? null;
  if (lost) {
    const what = typeof stored === 'string' ? `“${stored}”` : lost.what.charAt(0).toUpperCase() + lost.what.slice(1);
    if (stored) words.push(`${what} đã vào máy trước khi mất liên lạc.`);
    else words.push(stored === false ? `${what} chưa vào máy lúc đọc lại. Trang không tự gửi lại.` : `Không rõ ${lost.what} đã vào máy hay chưa. Trang không tự gửi lại, hãy xem lại dự án.`);
  }
  if (read?.to) {
    const { from, to, same } = read;
    if (same) words.push(`Đã đọc lại dự án ${to.id}: phiên bản ${to.version}, mã nội dung ${code(to.code)}, không đổi.`);
    else if (stored === true && to.version === from.version + 1) words.push(`Dự án giờ ở phiên bản ${to.version}, mã nội dung ${code(to.code)}.`);
    else {
      const both = (name, a, b) => (a === b ? `${name} ${a}` : `${name} ${a} → ${b}`);
      words.push(`Dự án ${to.id} đã khác lúc trang này đọc lần cuối: ${both('phiên bản', from.version, to.version)}, ${both('mã nội dung', code(from.code), code(to.code))}.`);
    }
    if (read.left) words.push(read.left);
  }
  return { text: words.join(' '), stays: Boolean(lost || read?.left || (read?.to && !read.same)) };
}

export const line = new Line();

// What the page says of it, under its bar, or in the dialog that lies over that.

let box = null;

function words(l) {
  const lost = l.lost ? ` Không rõ ${l.lost.what} đã vào máy hay chưa: trang sẽ đọc lại để xem, không tự gửi lại.` : '';
  return {
    down: ['Mất liên lạc với Plate Studio.', `Chưa ghi được gì cho tới khi nối lại và đọc lại dự án.${lost} Những gì đang gõ vẫn ở trang này. Mở lại Plate Studio thì trang tự nối lại.`],
    checking: ['Đang đọc lại kho và dự án.', `Chưa ghi được gì.${lost}`],
    other: ['Địa chỉ này giờ mở kho khác.', `Trang này làm việc với kho ${l.place} ở ${l.folder}, còn Plate Studio đang mở kho ${l.found?.place} ở ${l.found?.dataFolder}. Không ghi gì vào kho khác.${lost} Những gì đang gõ vẫn ở trang này. Mở Plate Studio trên đúng thư mục cũ, hoặc tải lại trang để làm với kho đang mở.`],
    gone: ['Đã nối lại, nhưng không mở lại được dự án này.', `${l.news?.text ?? ''} Chưa ghi gì.${lost} Những gì đang gõ vẫn ở trang này.`],
    up: ['', l.news?.text ?? ''],
  }[l.state];
}

function draw(l) {
  if (typeof document === 'undefined') return;
  const shown = l.held || l.news !== null;
  if (!box) {
    if (!shown) return;
    box = h('section', { id: 'line', class: 'line', role: 'status' });
    // A dialog lies over the page, so it says there what its buttons are shut for.
    const dialog = document.getElementById('dialog');
    if (dialog) new MutationObserver(lay).observe(dialog, { attributes: true, attributeFilter: ['open'], childList: true });
  }
  box.hidden = !shown;
  if (!shown) return;
  box.dataset.line = l.state === 'up' ? 'back' : l.state;
  const [lead, text] = words(l);
  const button = (name, onclick, look = 'plain small') => h('button', { type: 'button', class: look, onclick, text: name });
  box.replaceChildren(
    mark(l.state === 'up' ? 'ok' : l.state === 'checking' ? 'caution' : 'rule'),
    h('p', {}, lead && h('strong', { text: `${lead} ` }), text),
    ...{
      down: [button('Thử nối lại ngay', () => l.check())],
      checking: [],
      other: [button('Thử nối lại ngay', () => l.check()), button('Tải lại trang', () => location.reload())],
      gone: [button('Đọc lại', () => l.check()), button('Tải lại trang', () => location.reload())],
      up: [button('Đóng', () => l.turn('up'))],
    }[l.state],
  );
  lay();
}

/** Puts the words where they can be seen. */
function lay() {
  const dialog = document.getElementById('dialog');
  const over = dialog?.open ? dialog : null;
  if (over ? over.firstChild === box : box.previousElementSibling?.matches('header')) return;
  if (over) over.prepend(box);
  else document.querySelector('header.bar').after(box);
}

// The controls that write. Each may be shut for a reason of its own as well.

const shut = new WeakMap();
const controls = new Set();
const native = (node) => Object.getOwnPropertyDescriptor(Object.getPrototypeOf(node), 'disabled');
const press = (node) => native(node).set.call(node, shut.get(node) || line.held);
line.addEventListener('change', () => {
  for (const one of controls) {
    const node = one.deref();
    if (node) press(node);
    else controls.delete(one);
  }
});

/** Lets the button or field `node` be used only while the line is up, whatever else shuts it. */
export function writes(node) {
  shut.set(node, node.disabled);
  controls.add(new WeakRef(node));
  Object.defineProperty(node, 'disabled', {
    get: native(node).get,
    set(off) {
      shut.set(this, Boolean(off));
      press(this);
    },
  });
  press(node);
  return node;
}
