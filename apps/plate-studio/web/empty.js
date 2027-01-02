// A folder with no project in it. Nothing is made there by itself: this asks what to begin with and
// waits, and goes on with the first project made elsewhere meanwhile, by an agent or in another
// window.

import { api } from './api.js';
import { $, h, mark } from './dom.js';
import { CODES, runCode } from './handover.js';
import { line, writes } from './line.js';
import { Live } from './live.js';

/** The largest project file that is read. */
export const MOST = 16 * 1024 * 1024;
/** The text of the project file the user picks. */
export const picked = () =>
  new Promise((done, failed) => {
    const file = h('input', { type: 'file', accept: '.json,application/json' });
    file.addEventListener('cancel', () => failed(new Error('Chưa chọn tệp nào.')));
    file.addEventListener('change', () => (file.files[0].size > MOST ? failed(new Error('Tệp quá lớn để là một dự án.')) : done(file.files[0].text())));
    file.click();
  });
/** What stands round the drawing and means nothing without a project. */
const REST = '#open-projects, .bar-end, .tools, .tabs, .side, .table, .brief, .player';

/**
 * Shows `title`, `about` and a button for each of `choices`: `{ id, text, main, make }`, where
 * `make` gives the project to open. The answer is that project, or the first that `look` finds.
 */
export function begin({ title, about, choices, look }) {
  const rest = [...document.querySelectorAll(REST)];
  const why = h('p', { class: 'hint bad', role: 'alert', hidden: true });
  const live = new Live();
  return new Promise((done) => {
    let over = false;
    const end = (project) => {
      if (!project || over) return;
      over = true;
      live.stop();
      line.reads = null;
      box.remove();
      for (const e of rest) e.inert = false;
      delete document.body.dataset.empty;
      done(project);
    };
    const press = (make) => async () => {
      for (const b of buttons) b.disabled = true;
      try {
        end(await make());
      } catch (e) {
        why.hidden = false;
        why.replaceChildren(mark('rule'), h('span', { text: e.message }));
      }
      for (const b of buttons) b.disabled = false;
    };
    const buttons = choices.map(({ id, text, main, make }) => writes(h('button', { type: 'button', id, class: main ? 'primary' : 'plain', onclick: press(make), text })));
    // Whoever is about to set an agent to work here can tell that it is the folder they mean.
    const code = h('span', { class: 'num', id: 'workspace-code' });
    const place = h('p', { class: 'mute', hidden: true });
    api.meta().then((m) => {
      code.textContent = m.place;
      place.replaceChildren('Mã kho ', code, ', mã phiên ', runCode('span'), `. ${CODES}`);
      place.hidden = false;
    }, () => {});
    const box = h('section', { id: 'empty', class: 'empty' }, h('h2', { text: title }), about.map((text) => h('p', { text })), h('div', { class: 'row' }, buttons), why, place);
    const hear = () => look().then(end, () => {});
    // One made here without the page hearing of it is there now, and is opened.
    line.reads = async (lost) => {
      const stored = lost ? await lost.stored() : null;
      await hear();
      return { stored };
    };
    live.addEventListener('news', hear);
    live.addEventListener('lost', hear);
    // One may have been made between the look at the list and the first answer here.
    live.addEventListener('state', () => live.up && hear());
    for (const e of rest) e.inert = true;
    $('project-name').textContent = 'Chưa có dự án';
    document.body.dataset.empty = '';
    document.querySelector('.stage').append(box);
  });
}
