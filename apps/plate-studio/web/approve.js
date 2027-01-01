// The page where a person holds the figures of a plate against its drawing and says yes. It shows
// one draft or one revision, and what it was given with that is good for a yes to exactly that. When
// the figures change elsewhere it says so and waits: nothing on it changes under a hand that is
// about to press.

import { api } from './api.js';
import { $, day, h, mark } from './dom.js';
import { line, since as moved, writes } from './line.js';
import { Live } from './live.js';
import { exact } from './number.js';
import { REASONS, STATES, approvalPage } from './standing.js';

const PARTS = [
  ['Phôi', [['plate.width', 'Rộng (X)'], ['plate.height', 'Cao (Y)'], ['plate.thickness', 'Dày (Z)']]],
  ...['a', 'b'].map((n) => [
    `Bộ lỗ ${n.toUpperCase()}, 4 lỗ`,
    [['pitchX', 'Bước X'], ['pitchY', 'Bước Y'], ['diameter', 'Đường kính lỗ'], ['centerX', 'Tâm X'], ['centerY', 'Tâm Y']].map(([f, name]) => [`${n}.${f}`, `${name} ${n.toUpperCase()}`]),
  ]),
];
const ORIGINS = {
  provided: 'được cung cấp lúc tạo',
  defaulted: 'mặc định, chưa ai nhập',
  edited: 'đã sửa sau khi tạo',
  unknown: 'chưa rõ nguồn',
};
/** What is on the page: the answer it was drawn from. */
let sheet = null;
/** Whether it still is what the workbench holds. */
let current = false;
let busy = false;
/** Whether the drawing can be seen, where there is one; nothing until that is known. */
let seen = null;

const asked = () => new URLSearchParams(location.hash.slice(1));
const name = (path) => PARTS.flatMap(([, all]) => all).find(([p]) => p === path)[1];
const mm = (v) => `${exact(v)} mm`;
const entry = (term, value) => h('div', {}, h('dt', { text: term }), h('dd', { text: value }));

function complain(node, message) {
  node.hidden = !message;
  node.replaceChildren(...(message ? [mark('rule'), h('span', { text: message })] : []));
}

function tell(state, lead, ...more) {
  const box = $('state');
  box.dataset.state = state;
  const shape = { moved: 'caution', failed: 'rule' }[state] ?? STATES[state]?.[0] ?? 'note';
  box.replaceChildren(h('p', { class: 'lead' }, mark(shape), h('span', { text: lead })), ...more.filter(Boolean));
}

function drawState() {
  const { approval, revision } = sheet;
  const what = revision ? `Mốc ${revision.id} “${revision.name}”` : 'Bản nháp';
  const when = approval.approvedAt && day(approval.approvedAt);
  const [, word] = STATES[approval.state];
  const next = revision ? 'Có thể xuất hồ sơ mốc này.' : 'Giờ có thể lưu mốc và xuất hồ sơ, ở Plate Studio hoặc qua trợ lý AI đang chờ.';
  tell(
    approval.state,
    `${what}: ${word.charAt(0).toLowerCase()}${word.slice(1)}`,
    h('p', { text: approval.state === 'approved' ? `Duyệt lúc ${when}. ${next}` : REASONS[approval.reason] }),
    approval.state === 'stale' && when && h('p', { class: 'mute', text: `Lần duyệt trước: ${when}.` }),
  );
}

function drawWhich() {
  const at = sheet.revision?.id ?? null;
  const link = (id, title, state) =>
    h('a', { href: approvalPage(sheet.project, id), 'aria-current': id === at ? 'page' : null }, h('strong', { text: title }), state && h('small', { text: STATES[state][1] }));
  $('which').hidden = sheet.revisions.length === 0;
  $('which').replaceChildren(link(null, 'Bản nháp'), ...sheet.revisions.slice(-12).map((r) => link(r.id, `${r.id} • ${r.name}`, r.state)));
}

/** What the figures are held against: for an approved one, what they were held against then. */
const source = () => (sheet.approval.state === 'approved' ? sheet.approval.source : sheet.source);

/** Whether a picture can be made of `blob`: a file can have the head of one and no more. */
const shows = (blob) => createImageBitmap(blob).then((b) => (b.close(), true), () => false);

/** Finds out whether `img` shows anything, in a tab that nobody looks at yet as well. */
async function look(img) {
  const shown = await fetch(img.src).then(async (r) => r.ok && shows(await r.blob())).catch(() => false);
  if (!img.isConnected) return;
  seen = shown;
  if (!shown) img.closest('a').replaceWith(h('p', { class: 'nothing', text: 'Không hiện được ảnh này: tệp không còn trong thư mục dữ liệu, hoặc bị hỏng. Chọn lại ảnh có cùng mã, hoặc ảnh khác.' }));
  drawButton();
}

function drawDrawing() {
  const s = source();
  seen = s.kind === 'drawing' ? null : true;
  const sealed = sheet.approval.state === 'approved' && sheet.revision !== null;
  const box = {
    drawing: () => {
      const caption = h('figcaption', { text: `Ảnh ${s.width} × ${s.height} điểm, SHA-256 ${s.sha256}` });
      const img = h('img', { src: `/api/images/${s.sha256}`, alt: 'Bản vẽ gốc để đối chiếu với các số bên cạnh' });
      look(img);
      return h('figure', {}, h('a', { href: `/api/images/${s.sha256}`, target: '_blank', rel: 'noopener', title: 'Mở ảnh cỡ thật' }, img), caption);
    },
    manual: () => h('p', { class: 'nothing', text: `Không có bản vẽ. Số được nhập tay, mã nguồn ${s.id}.` }),
    none: () => h('p', { class: 'nothing', text: 'Dự án chưa gắn bản vẽ. Chọn đúng ảnh đã dùng để đọc số, hoặc kéo thả vào đây.' }),
  }[s.kind]();
  $('drawing').replaceChildren(box);
  $('image').disabled = sealed;
  document.querySelector('label[for="image"]').hidden = sealed;
  $('by-hand').hidden = s.kind !== 'none';
  $('manual').checked = false;
}

function drawFigures() {
  const before = sheet.since?.figures ?? sheet.figures;
  const open = new Set(sheet.approval.toConfirm);
  const row = ([path, title]) => {
    const v = sheet.figures[path];
    const origin = sheet.fieldOrigins[path];
    const asks = open.has(path) && sheet.approval.state !== 'approved';
    // Nobody gave it, and whoever approved it, now or before, confirmed it by hand.
    const sure = !asks && ['defaulted', 'unknown'].includes(origin);
    const box = asks && h('label', { class: 'check' }, h('input', { type: 'checkbox', 'data-confirm': path }), h('span', { text: `Tôi xác nhận ${mm(v)}` }));
    return h(
      'tr',
      { 'data-figure': path, 'data-value': String(v), 'data-origin': origin, class: asks ? 'is-open' : null },
      h('th', { scope: 'row', text: title }),
      h('td', { class: 'num' }, mm(v), before[path] !== v && h('span', { class: 'was', text: `trước: ${mm(before[path])}` })),
      h('td', {}, h('span', { class: 'origin-of', 'data-origin': sure ? 'confirmed' : origin, text: sure ? `${origin === 'defaulted' ? 'mặc định' : ORIGINS[origin]}, đã xác nhận` : ORIGINS[origin] }), box),
    );
  };
  $('figures').replaceChildren(
    h(
      'table',
      {},
      h('thead', {}, h('tr', {}, h('th', { scope: 'col', text: 'Số' }), h('th', { scope: 'col', class: 'num', text: 'Giá trị' }), h('th', { scope: 'col', text: 'Nguồn' }))),
      PARTS.map(([title, all]) => h('tbody', {}, h('tr', { class: 'part' }, h('th', { colspan: 3, scope: 'colgroup', text: title })), all.map(row))),
    ),
  );
  const { rules, a, b } = sheet.spec;
  const { review, since } = sheet;
  const other = (since?.changes ?? []).filter((c) => !(c.path in sheet.figures));
  const changed = Object.keys(before).filter((path) => before[path] !== sheet.figures[path]).length + other.length;
  $('rest').replaceChildren(
    h('h3', { text: 'Đi kèm lần duyệt này' }),
    h(
      'dl',
      { class: 'rest' },
      entry('Hướng A, hướng B', `${exact(a.rotation)}°, ${exact(b.rotation)}°`),
      entry('Gốc tọa độ', 'Tâm tấm, X sang phải, Y lên trên'),
      entry('Tối thiểu giữa hai lỗ', mm(rules.minHoleGap)),
      entry('Tối thiểu tới mép', mm(rules.minEdgeGap)),
      entry('Nguồn của hai ngưỡng', `${rules.source.trim() || 'chưa ghi'}${rules.sample ? ' (minh họa)' : ''}`),
      entry('Soát hình học', review.passes ? 'Đạt các ngưỡng trên' : `${review.faults.length} chỗ chưa đạt: ${review.faults.map((f) => f.message).join(' ')} Duyệt được nhưng chưa xuất được.`),
      since && entry(`So với ${since.id}`, changed ? `${changed} số đổi${other.length ? `, trong đó ${other.map((c) => `${c.label.toLowerCase()} ${c.from} → ${c.to}`).join('; ')}` : ''}` : 'Không đổi số nào'),
      entry('Mã nội dung', sheet.approval.contentHash.slice(0, 16)),
    ),
  );
}

const confirmations = () => [...document.querySelectorAll('input[data-confirm]')];

/** Why it cannot be approved now, or nothing. */
function missing() {
  if (!sheet.review.inputOk) return 'Có số ngoài khoảng dùng được. Sửa số đó trước.';
  if (sheet.source.kind === 'none' && !$('manual').checked) return 'Chọn ảnh bản vẽ, hoặc đánh dấu là không có bản vẽ.';
  if (seen === false) return 'Chưa có ảnh bản vẽ xem được để đối chiếu. Chọn lại ảnh.';
  const left = confirmations().filter((c) => !c.checked);
  return left.length ? `Còn ${left.length} số chưa ai nhập, cần xác nhận: ${left.map((c) => name(c.dataset.confirm)).join(', ')}.` : null;
}

function drawButton() {
  const done = sheet.approval.state === 'approved';
  const button = $('approve');
  document.querySelector('.say-yes').hidden = done;
  button.disabled = busy || !current || done || !seen || missing() !== null;
  button.textContent = sheet.revision ? `Duyệt mốc ${sheet.revision.id}` : 'Duyệt 13 số này';
  if (!done && current) complain($('why'), missing());
}

function draw() {
  $('name').textContent = sheet.name;
  document.title = `Duyệt ${sheet.revision?.id ?? 'bản nháp'}: ${sheet.name}`;
  $('back').href = `./#${sheet.project}`;
  $('sheet').hidden = false;
  drawState();
  drawWhich();
  drawDrawing();
  drawFigures();
  drawButton();
}

const read = () => api.sheet(asked().get('project') ?? '', asked().get('revision'));

/** What a person has looked at. If only the rest of the project changed, this page still stands. */
const looked = (s) => JSON.stringify([s.project, s.revision, s.approval, s.source, s.fieldOrigins, s.spec, s.review]);

async function open() {
  try {
    sheet = await read();
    current = true;
    draw();
  } catch (e) {
    current = false;
    $('sheet').hidden = true;
    tell('failed', e.message, h('div', { class: 'row' }, h('button', { type: 'button', class: 'primary', onclick: () => location.reload(), text: 'Thử lại' })));
  }
}

/** The project changed elsewhere, or may have. */
async function again() {
  if (!sheet || busy) return;
  take(await read());
}

/** The same after the line was down, whatever the version says: for the line to tell how the project
 * stood here, how it is, and what became of `lost`, a write whose answer never came. */
async function reread(lost) {
  if (!sheet) return null;
  const now = await read();
  const [from, to] = [sheet, now].map((s) => ({ id: s.project, version: s.version, code: s.approval.contentHash }));
  const same = from.version === to.version && looked(now) === looked(sheet);
  const stored = lost ? await lost.stored(now) : null;
  if (stored) {
    // Its own doing, not somebody else's.
    sheet = now;
    current = true;
    draw();
  } else take(now);
  return { from, to, same, stored, left: null };
}

/** Goes on with the sheet `now`, if it shows what this page does. */
function take(now) {
  if (looked(now) === looked(sheet)) {
    // The same figures under a newer version: only the ticket is new.
    sheet = now;
    current = true;
    if (!seen) drawDrawing();
    drawWhich();
    drawButton();
    return;
  }
  current = false;
  $('approve').disabled = true;
  complain($('why'), null);
  tell(
    'moved',
    'Dự án vừa được sửa ở nơi khác. Trang này đang hiện số cũ.',
    h('div', { class: 'row' }, h('button', { type: 'button', class: 'primary', id: 'reread', onclick: open, text: 'Xem số mới' })),
  );
}

async function act(work, why) {
  if (busy) return;
  busy = true;
  complain(why, null);
  $('approve').disabled = true;
  let failed = null;
  try {
    await work();
  } catch (e) {
    failed = e;
  }
  busy = false;
  if (!failed) return open();
  // Whatever was refused, the ticket is spent: look at what is there now. After a silence the line
  // does so itself.
  if (!line.held) await again().catch(() => {});
  if (current) drawButton();
  if (current || failed.status === 0) complain(why, failed.message);
}

const approve = () => {
  if (!current || !seen || missing()) return drawButton();
  const confirmed = Object.fromEntries(confirmations().map((c) => [c.dataset.confirm, sheet.figures[c.dataset.confirm]]));
  const { version, approval } = sheet;
  const stored = (now) => now.approval.state === 'approved' && now.approval.contentHash === approval.contentHash;
  const yes = () => api.approve(sheet.project, { ticket: sheet.ticket, confirmed, manual: $('manual').checked });
  return act(() => line.sure('lần duyệt vừa bấm', moved(version, stored), yes), $('why'));
};

const base64 = (file) =>
  new Promise((done, failed) => {
    const r = new FileReader();
    r.onload = () => done(r.result.slice(r.result.indexOf(',') + 1));
    r.onerror = () => failed(new Error('Không đọc được tệp này.'));
    r.readAsDataURL(file);
  });

const link = (file) =>
  act(async () => {
    if (file.size > 11 * 1024 * 1024) throw new Error('Ảnh lớn quá 11 MB.');
    if (!(await shows(file))) throw new Error('Trình duyệt không mở được tệp này như một ảnh. Chọn ảnh PNG hoặc JPEG.');
    const image = await base64(file);
    const { version, source: had } = sheet;
    const stored = (now) => JSON.stringify(now.source) !== JSON.stringify(had);
    await line.sure('ảnh bản vẽ vừa chọn', moved(version, stored), () => api.linkImage(sheet.project, version, image));
  }, $('picture-why'));

$('image').addEventListener('change', () => {
  const [file] = $('image').files;
  $('image').value = '';
  if (file) link(file);
});
const drop = $('drawing');
for (const kind of ['dragover', 'dragleave', 'drop']) {
  drop.addEventListener(kind, (e) => {
    e.preventDefault();
    drop.querySelector('.nothing')?.classList.toggle('is-over', kind === 'dragover');
    const file = kind === 'drop' && !$('image').disabled && e.dataTransfer.files[0];
    if (file) link(file);
  });
}
$('sheet').addEventListener('change', (e) => {
  if (e.target.matches('#manual, input[data-confirm]') && sheet) drawButton();
});
$('approve').addEventListener('click', approve);
for (const id of ['approve', 'image']) writes($(id));
line.reads = reread;
addEventListener('hashchange', open);

const live = new Live();
const hear = () => again().catch(() => {});
live.addEventListener('news', (e) => {
  if (e.detail.some((c) => c.kind === 'project' && c.id === sheet?.project && c.version > sheet.version)) hear();
});
live.addEventListener('lost', hear);

// Which store this is, to know it again.
await api.meta().catch(() => {});
await open();
