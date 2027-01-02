// Where things are on this machine: the package just made, the folder packages are kept in, and the
// project that is open, so that a user or another program finds the same ones.

import { api } from './api.js';
import { h } from './dom.js';
import { line } from './line.js';

/** A button that shows the packages' folder in the file manager; `failed(message)` where it cannot. */
export const folderButton = (failed, look = 'plain') => h('button', { type: 'button', class: look, 'data-act': 'open-exports', text: 'Mở thư mục hồ sơ', onclick: openFolder(failed) });
const openFolder = (failed) => async () => {
  try {
    await api.openExports();
  } catch (e) {
    failed(e.message);
  }
};

/** What to say of the package `f` made of the revision `r`, and what can be done about it. */
export function packed(f, r, notice) {
  const where = f.path ? `Bản giữ trên máy: ${f.path}.` : `Chỉ có bản trình duyệt tải về, thư mục hồ sơ không ghi được (${f.notKept}).`;
  return [`Đã tạo ${f.name} từ mốc ${r.id} “${r.name}”. ${where}`, f.path ? { text: 'Mở thư mục', run: openFolder((m) => notice(m, true)) } : null];
}

/** The code of the run of the program this page works with, for as long as it does. One from before
 * tells nothing, so none is shown while the line is down. */
export function runCode(tag) {
  const at = h(tag, { class: 'num', id: 'run-code' });
  let there = false;
  const show = () => {
    // Taken off the page, it hears no more.
    if (there && !at.isConnected) return line.removeEventListener('change', show);
    there = at.isConnected;
    at.textContent = line.held ? 'chưa rõ, đang nối lại' : line.run;
  };
  line.addEventListener('change', show);
  show();
  return at;
}

/** What the two codes are for. */
export const CODES = 'Trợ lý AI làm trên đúng các dự án này khi nó báo cùng mã phiên (workbench.run) với trang, trong lúc cả hai đang mở. Mã phiên đổi mỗi lần Plate Studio mở lại, nên phải so lại. Chỉ cùng mã kho (workspace) thì chưa chắc cùng kho: mã đó tính từ đường dẫn thư mục. Hai mã này không phải mật khẩu.';

/** The folder of the projects and the address of the one called `id`, open at `path` of this page. */
export function whereabouts(meta, id, path) {
  const address = `${location.origin}/${path}`;
  const row = (name, value, attrs = {}) => h('div', {}, h('dt', { text: name }), h('dd', attrs, value));
  const field = h('input', { type: 'text', readonly: true, value: address, id: 'project-address', 'aria-label': 'Địa chỉ dự án', onfocus: (e) => e.target.select() });
  const copy = h('button', { type: 'button', class: 'plain', id: 'copy-address', text: 'Chép địa chỉ', onclick: async () => {
    try {
      await navigator.clipboard.writeText(address);
      copy.textContent = 'Đã chép';
    } catch {
      // The clipboard may be shut off: the address stands selected, ready to be copied by hand.
      field.select();
    }
  } });
  return h('section', { class: 'where', id: 'whereabouts' },
    h('h3', { text: 'Ở đâu trên máy này' }),
    h('div', { class: 'row address' }, h('span', { class: 'box' }, field), copy),
    h('dl', {},
      row('Mã dự án', id, { class: 'num', id: 'project-code' }),
      row('Thư mục dữ liệu', meta.dataFolder),
      row('Thư mục hồ sơ', meta.exportsFolder),
      row('Mã kho', meta.place, { class: 'num', id: 'workspace-code' }),
      h('div', {}, h('dt', { text: 'Mã phiên' }), runCode('dd'))),
    h('p', { class: 'mute', text: `${CODES} Đổi tên dự án không đổi mã dự án và địa chỉ.` }),
    h('p', { class: 'mute', id: 'shared-machine', text: 'Trong lúc Plate Studio hay trợ lý AI đang mở, chương trình của tài khoản khác trên máy này cũng mở, sửa và duyệt được các dự án ở đây. Dùng máy chung thì đóng cả hai khi rời máy.' }));
}
