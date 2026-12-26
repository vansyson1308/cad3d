// The milestones of a project made of several solids: saved, looked through, gone back to, laid
// beside the draft or each other, and handed over.

import { ask, here, notice, on, safely, story } from './bench.js';
import { $, day, h, icon, mark, who } from './dom.js';
import { folderButton } from './handover.js';
import { writes } from './line.js';

export class Milestones {
  /**
   * `about` says what the page calls things: `word(status)` in a few words, `exports` on the button
   * that hands one over, `pack(r)` that does it, and `label(path)`, `said(value)` and `named(id)`
   * where milestones can be compared. A kind that a person has to approve first says too when a
   * `status` is `good`, how a milestone is `standing`, what the button says that hands it over
   * `again`, whether the draft `may` be kept yet, what the export `waits` for, and how two contents
   * are `compared`.
   */
  constructor(session, about) {
    Object.assign(this, { session, about: { good: (status) => status === 'meetsRules', ...about } });
    $('open-milestones').append(icon('down'));
    for (const id of ['keep', 'export']) writes($(id));
    on('open-milestones', () => this.open());
    on('keep', () => this.keep());
    on('export', () => about.pack(this.now()));
  }

  /** The milestone that is the draft as stored, if it was kept. */
  now() {
    const { stored } = this.session;
    return stored.revisions.findLast((r) => r.contentHash === stored.contentHash) ?? null;
  }

  open() {
    const { session, about } = this;
    const all = [...session.stored.revisions].reverse();
    ask('Mốc đã lưu',
      all.length ? h('ul', { class: 'milestones' }, ...all.map((r) => {
        const good = about.good(r.status);
        return h('li', { class: 'milestone', 'data-revision': r.id },
          h('div', { class: 'milestone-head' }, h('strong', { text: r.id }), h('span', { text: r.name }), h('span', { class: `word ${good ? 'is-ok' : 'is-bad'}` }, mark(good ? 'ok' : 'rule'), about.word(r.status)), about.standing?.(r)),
          h('small', { text: `${day(r.createdAt)} • ${who(r.by)} • nội dung ${r.contentHash.slice(0, 12)}` }),
          h('div', { class: 'row' },
            writes(h('button', { type: 'button', class: 'plain small', disabled: !good, onclick: () => about.pack(r), text: about.again?.(r) ?? about.exports })),
            session.routes.compare && h('button', { type: 'button', class: 'plain small', onclick: safely(() => this.beside(r.id)), text: 'So sánh…' }),
            writes(h('button', { type: 'button', class: 'plain small', disabled: session.dirty, onclick: safely(async () => {
              const from = here();
              await session.back(r.id);
              from.close();
            }), text: 'Quay về mốc này' }))));
      })) : h('p', { text: 'Chưa có mốc nào.' }),
      all.length > 0 && h('div', { class: 'row' }, folderButton((m) => notice(m, true))),
      h('h3', { text: 'Thay đổi gần đây' }),
      story(session.stored.log.slice(-8).reverse()));
  }

  keep() {
    const { session, about } = this;
    if (about.may && !about.may()) return;
    const { contentHash, evaluation } = session.stored;
    const name = h('input', { type: 'text', maxlength: 80, autofocus: true, id: 'revision-name', 'aria-label': 'Tên mốc' });
    const save = safely(async () => {
      const from = here();
      const id = await session.keep(name.value, contentHash);
      from.close();
      notice(`Đã lưu mốc ${id}. Mốc không đổi được nữa.`);
    });
    const good = about.good(evaluation.status);
    ask('Lưu mốc',
      h('p', { text: good ? 'Mốc giữ nguyên số liệu như lúc này để xuất hồ sơ.' : 'Bản này còn chỗ chưa đạt. Vẫn lưu được để so sánh, nhưng không xuất được.' }),
      h('span', { class: 'box' }, name),
      h('div', { class: 'row end' }, writes(h('button', { type: 'button', class: 'primary', onclick: save, text: 'Lưu mốc' }))));
    name.addEventListener('keydown', (e) => e.key === 'Enter' && save());
  }

  /** What is different between the milestone `from` and another, or the draft as stored. */
  async beside(from, to = null) {
    const { session, about } = this;
    const asked = here();
    const wanted = (this.wanted = { from, to });
    const c = await session.routes.compare(session.id, wanted);
    // Of two picked in a row the last is shown, whichever is answered first.
    if (asked.gone || this.wanted !== wanted) return;
    const others = session.stored.revisions.filter((r) => r.id !== from).reverse();
    // What is picked stands above at once: until its answer is there nothing of the pair before may
    // stand below it.
    const other = async () => {
      apart.replaceChildren(h('p', { class: 'mute', id: 'comparing', role: 'status', text: 'Đang so hai bên…' }));
      try {
        await this.beside(from, pick.value || null);
      } catch (e) {
        if (!shown.gone) apart.replaceChildren(h('p', { class: 'hint bad', id: 'comparing', role: 'alert' }, mark('rule'), h('span', { text: e.message })), h('div', { class: 'row' }, h('button', { type: 'button', class: 'plain', onclick: other, text: 'So lại' })));
      }
    };
    const pick = h('select', { id: 'compare-with', onchange: other },
      h('option', { value: '', text: 'Bản đang làm, đã lưu' }), ...others.map((r) => h('option', { value: r.id, text: `${r.id} • ${r.name}` })));
    pick.value = to ?? '';
    const of = to ?? 'Bản đang làm';
    const body = about.compared ? about.compared(c, wanted) : [
      c.changes.length ? h('table', { class: 'apart', id: 'compared' },
        h('thead', {}, h('tr', {}, ...['Số liệu', from, of].map((t) => h('th', { scope: 'col', text: t })))),
        h('tbody', {}, ...c.changes.map((x) => h('tr', { 'data-path': x.path },
          h('th', { scope: 'row', text: about.label(x.path) }), h('td', { text: about.said(x.from) }), h('td', { class: 'changed', text: about.said(x.to) })))))
        : h('p', { id: 'compared', text: 'Hai bên giống hệt nhau, từng số một.' }),
      c.elements.length > 0 && h('p', { class: 'mute', id: 'moved', text: `Đổi chỗ theo: ${c.elements.map((e) => about.named(e.id)).join(', ')}.` }),
    ];
    const apart = h('div', { class: 'stack' }, ...body.filter(Boolean));
    const shown = ask(`So mốc ${from}`,
      h('label', { class: 'choose', for: 'compare-with' }, h('span', { text: 'Với' }), pick),
      apart,
      session.dirty && h('p', { class: 'mute', text: 'Những số đang gõ và chưa áp dụng không nằm trong bảng này.' }),
      h('div', { class: 'row end' }, h('button', { type: 'button', class: 'plain', onclick: () => this.open(), text: 'Về danh sách mốc' })));
  }

  /** The buttons in the bar. `busy` while something is typed or written. */
  bar(busy) {
    const { session, about } = this;
    const { stored } = session;
    const kept = this.now();
    $('draft-of').textContent = stored.draft.parent ? `Từ ${stored.draft.parent}` : stored.revisions.length ? `${stored.revisions.length} mốc` : 'Mốc';
    const failing = stored.evaluation.blocking;
    // What a person has to approve is kept only where nothing of it fails.
    const shape = about.may ? failing === 0 : !['noShape', 'badFigures'].includes(stored.evaluation.status);
    $('keep').disabled = busy || !shape || kept !== null;
    $('export-state').textContent = session.dirty ? 'Áp dụng thay đổi trước' : failing ? `Còn ${failing} chỗ chưa đạt` : about.waits?.(kept) ?? (kept ? `Mốc ${kept.id}` : 'Lưu mốc trước');
    $('export').disabled = busy || failing > 0 || kept === null;
    $('export').classList.toggle('is-shut', $('export').disabled);
  }
}
