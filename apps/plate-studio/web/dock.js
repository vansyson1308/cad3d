// The LightDock page: figures at the left, the solids the kernel built in the middle with a light
// trace played on them, and what was found at the right.

import { api, docks, traces } from './api.js';
import { DockSession } from './docksession.js';
import { DockInputs, amount, drawResults, status } from './dockpanels.js';
import { $, clock, day, download, h, icon, kept, mark, who } from './dom.js';
import { Live } from './live.js';
import { Model3d } from './model3d.js';
import { show } from './number.js';
import { Player } from './player.js';

const LAST = 'lightdock.last';
const session = new DockSession();
const model = new Model3d($('model'));
let limits = null;
let inputs = null;
/** The finding chosen at the right. */
let chosen = null;
let cut = null;
/** The part clicked on, and where. */
let pointed = null;
let names = {};

const STILL = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const named = (id) => names[id] ?? id;
const label = (path) => limits.figures[path]?.label ?? { 'locks.components': 'Khóa linh kiện', 'locks.footprint': 'Khóa rộng và sâu', 'rules.sample': 'Ngưỡng minh họa' }[path] ?? (path.startsWith('measured.') ? `Đã đo ${named({ led: 'status_led', sensor: 'light_sensor' }[path.slice(9)] ?? path.slice(9))}` : path);
const said = (v) => (typeof v === 'number' ? kept(`${show(v)} mm`) : typeof v === 'boolean' ? (v ? 'Có' : 'Không') : String(v));

// Words to the user.

let hush = 0;
function notice(text, bad = false, act = null) {
  clearTimeout(hush);
  const box = $('notice');
  box.className = `notice${bad ? ' is-bad' : ''}`;
  box.replaceChildren(h('span', { text }), ...(act ? [h('button', { type: 'button', class: 'link', onclick: act.run, text: act.text })] : []),
    h('button', { type: 'button', class: 'square', onclick: () => (box.hidden = true) }, icon('close'), h('span', { class: 'sr', text: 'Đóng' })));
  box.hidden = false;
  if (!bad) hush = setTimeout(() => (box.hidden = true), 9000);
}
const safely = (work) => async (...args) => {
  try {
    return await work(...args);
  } catch (e) {
    notice(e.message, true);
    return undefined;
  }
};

const dialog = $('dialog');
const close = () => dialog.open && dialog.close();
function ask(title, ...body) {
  dialog.replaceChildren(
    h('div', { class: 'dialog-head' }, h('h2', { id: 'dialog-title', text: title }), h('button', { type: 'button', class: 'square', onclick: close }, icon('close'), h('span', { class: 'sr', text: 'Đóng' }))),
    h('div', { class: 'dialog-body' }, ...body),
  );
  dialog.setAttribute('aria-labelledby', 'dialog-title');
  if (!dialog.open) dialog.showModal();
  dialog.querySelector('[autofocus], .dialog-body button, .dialog-body input')?.focus();
}
dialog.addEventListener('click', (e) => e.target === dialog && close());

const narrow = matchMedia('(max-width: 1099px)');
function drawer(name) {
  for (const b of document.querySelectorAll('.tabs button')) {
    const on = b.dataset.panel === name;
    b.setAttribute('aria-expanded', String(on));
    $(b.dataset.panel).classList.toggle('open', on);
  }
  document.body.dataset.drawer = name ?? '';
}
const field = (path) => {
  if (narrow.matches) drawer('inputs');
  inputs.focus(path);
};

// Projects. The address says what is shown, so that it can be opened again as it was.

const address = (url = location.href) => new URLSearchParams(new URL(url).hash.slice(1));
function remember() {
  const a = new URLSearchParams({ project: session.id });
  if (player.after) {
    a.set('trace', player.after.id);
    if (player.before) a.set('before', player.before.id);
    a.set('sample', player.sample);
  }
  history.replaceState(null, '', `#${a}`);
  try {
    localStorage.setItem(LAST, session.id);
  } catch {
    // Without storage the page opens the newest project instead.
  }
}

/** Whether what is typed here may be let go. */
const may = () => !session.dirty || confirm('Thay đổi đang gõ chưa được áp dụng. Bỏ đi?');

async function use(answer) {
  chosen = null;
  pointed = null;
  names = Object.fromEntries(answer.evaluation.elements.map((e) => [e.id, e.title]));
  session.load(answer);
  remember();
  model.fit();
  close();
}
const open = safely(async (id) => {
  if (id === session.id) return close();
  if (may()) await use(await docks.open(id));
  return undefined;
});
const openProjects = safely(async () => {
  const all = await docks.list();
  const name = h('input', { type: 'text', value: session.stored.name, maxlength: 80, id: 'rename', 'aria-label': 'Tên dự án' });
  ask('Dự án LightDock',
    h('ul', { class: 'projects' }, ...all.map((p) => h('li', { class: p.id === session.id ? 'on' : '' },
      h('button', { type: 'button', class: 'project-row', disabled: p.problem !== null, onclick: () => open(p.id) },
        h('strong', { text: p.name }), h('small', { text: p.problem ?? `${p.revisions} mốc • ${day(p.savedAt)}` }))))),
    h('div', { class: 'row' }, h('button', { type: 'button', class: 'primary', onclick: safely(async () => may() && use(await docks.create('Đèn báo để bàn'))), text: 'Tạo dự án mới' })),
    h('h3', { text: 'Đổi tên dự án đang mở' }),
    h('div', { class: 'row' }, h('span', { class: 'box' }, name), h('button', { type: 'button', class: 'plain', disabled: session.dirty, onclick: safely(async () => {
      await session.rename(name.value);
      close();
    }), text: 'Đổi tên' })));
});

// Revisions and packages.

const pack = safely(async (r) => {
  const f = await session.exportPackage(r);
  download(f.blob, f.name);
  close();
  notice(`Đã tạo ${f.name} từ mốc ${r.id}. Tệp STEP trong gói đã được đọc lại và đo khớp.`);
});
function openMilestones() {
  const all = [...session.stored.revisions].reverse();
  ask('Mốc đã lưu',
    all.length ? h('ul', { class: 'milestones' }, ...all.map((r) => {
      const good = r.status === 'meetsRules';
      return h('li', { class: 'milestone' },
        h('div', { class: 'milestone-head' }, h('strong', { text: r.id }), h('span', { text: r.name }), h('span', { class: `word ${good ? 'is-ok' : 'is-bad'}` }, mark(good ? 'ok' : 'rule'), status(r)[0])),
        h('small', { text: `${day(r.createdAt)} • ${who(r.by)} • nội dung ${r.contentHash.slice(0, 12)}` }),
        h('div', { class: 'row' },
          h('button', { type: 'button', class: 'plain small', disabled: !good, onclick: () => pack(r), text: 'Xuất hồ sơ' }),
          h('button', { type: 'button', class: 'plain small', disabled: session.dirty, onclick: safely(async () => {
            await session.back(r.id);
            close();
          }), text: 'Quay về mốc này' })));
    })) : h('p', { text: 'Chưa có mốc nào.' }),
    h('h3', { text: 'Thay đổi gần đây' }),
    h('ul', { class: 'log' }, ...session.stored.log.slice(-8).reverse().map((l) => h('li', {}, l.what, h('br'), h('small', { text: `${who(l.by)} • ${clock(l.at)}` })))));
}
function keep() {
  const name = h('input', { type: 'text', maxlength: 80, autofocus: true, id: 'revision-name', 'aria-label': 'Tên mốc' });
  const save = safely(async () => {
    const id = await session.keep(name.value);
    close();
    notice(`Đã lưu mốc ${id}. Mốc không đổi được nữa.`);
  });
  const good = session.stored.evaluation.status === 'meetsRules';
  ask('Lưu mốc',
    h('p', { text: good ? 'Mốc giữ nguyên số liệu như lúc này để xuất hồ sơ.' : 'Bản này còn chỗ chưa đạt. Vẫn lưu được để so sánh, nhưng không xuất được.' }),
    h('span', { class: 'box' }, name),
    h('div', { class: 'row end' }, h('button', { type: 'button', class: 'primary', onclick: save, text: 'Lưu mốc' })));
  name.addEventListener('keydown', (e) => e.key === 'Enter' && save());
}
/** The revision that is the draft as stored, if it was kept. */
const now = () => session.stored.revisions.findLast((r) => r.contentHash === session.stored.contentHash) ?? null;

// Work done here and elsewhere at once.

function apart() {
  const { stored, theirs } = session;
  const read = (d, path) => path.split('.').reduce((v, k) => v?.[k], path.startsWith('locks.') ? d.draft : d.draft.spec);
  const paths = Object.keys(limits.figures).concat(['locks.components', 'locks.footprint', 'rules.sample', ...['board', 'plug', 'led', 'sensor'].map((p) => `measured.${p}`)]);
  const rows = paths.map((p) => [p, read(stored, p), session.value(p), read(theirs, p)]).filter(([, was, mine, other]) => was !== mine || was !== other);
  const since = theirs.log.filter((l) => l.version > stored.version).reverse();
  ask('Hai bản khác nhau',
    h('ul', { class: 'log' }, ...since.map((l) => h('li', {}, l.what, h('br'), h('small', { text: `${who(l.by)} • ${clock(l.at)}` })))),
    h('table', { class: 'apart' },
      h('thead', {}, h('tr', {}, ...['Số liệu', 'Lúc bắt đầu', 'Ở trang này', 'Trên máy chủ'].map((t) => h('th', { scope: 'col', text: t })))),
      h('tbody', {}, ...rows.map(([p, was, mine, other]) => h('tr', { 'data-path': p },
        h('th', { scope: 'row' }, label(p), was !== mine && was !== other && h('small', { text: 'Cả hai cùng sửa' })),
        h('td', { text: said(was) }), h('td', { class: mine === was ? '' : 'changed', text: said(mine) }), h('td', { class: other === was ? '' : 'changed', text: said(other) }))))),
    h('div', { class: 'choice' }, h('button', { type: 'button', class: 'primary', onclick: safely(async () => use(await session.copy())), text: 'Nhân bản bản ở trang này' }), h('span', { class: 'mute', text: 'Cả hai bản cùng còn, mỗi bản một dự án.' })),
    h('div', { class: 'choice' }, h('button', { type: 'button', class: 'plain', onclick: () => {
      session.onTop();
      close();
    }, text: 'Đặt thay đổi ở đây lên bản mới' }), h('span', { class: 'mute', text: 'Giữ số của máy chủ, chỉ thay những số đã gõ ở đây. Chưa ghi cho tới khi áp dụng.' })),
    h('div', { class: 'choice' }, h('button', { type: 'button', class: 'plain', onclick: () => {
      session.drop();
      close();
    }, text: 'Lấy bản trên máy chủ' }), h('span', { class: 'mute', text: 'Bỏ những số đã gõ ở đây.' })));
}

// The picture.

/** The scene the viewer knows, from what the server sent: made once for each answer. */
const scenes = new WeakMap();
function scene() {
  const s = session.seen;
  if (!s.meshes || !s.evaluation?.elements.length) return null;
  const made = scenes.get(s.meshes);
  if (made) return made;
  const ids = Object.keys(s.meshes);
  const boxes = s.evaluation.elements.map((e) => e.measures);
  const min = [0, 1, 2].map((i) => Math.min(...boxes.map((b) => b.bboxMin[i])));
  const max = [0, 1, 2].map((i) => Math.max(...boxes.map((b) => b.bboxMax[i])));
  const one = {
    id: session.id,
    parts: ids.map((id) => ({ name: id, glb: s.meshes[id].glb, faces: [], color: s.colours.parts[id] })),
    instances: ids.map((id) => ({ name: id, part: id, matrix: STILL })),
    clashes: s.shared,
    bounds: { min, max, size: max.map((v, i) => v - min[i]) },
    led: s.evaluation.elements.find((e) => e.id === 'status_led').measures,
  };
  scenes.set(s.meshes, one);
  return one;
}

/** A part's name and how big it is, as measured on its solid. */
function sized(id) {
  const { bboxMin: a, bboxMax: b } = session.evaluation.elements.find((e) => e.id === id).measures;
  return kept(`${named(id)} • ${b.map((v, i) => show(v - a[i], 2)).join(' × ')} mm`);
}
const finding = () => session.evaluation?.findings.find((f) => `${f.code} ${f.elements.join(' ')} ${f.title}` === chosen) ?? null;

function picture() {
  const base = session.fresh || session.seen.state === 'waiting' ? scene() : null;
  if (!base) {
    if (model.shown) model.clear();
    return;
  }
  const up = $('lid-up').checked ? base.bounds.size[2] * 0.7 : 0;
  const lift = [...STILL];
  lift[14] = up;
  const shown = up === base.up ? base : Object.assign(base, { up, instances: base.instances.map((i) => (i.name === 'lid' ? { ...i, matrix: lift } : i)) });
  const f = finding();
  const ghost = new Set();
  // The lid would hide what is shared under it.
  if ($('lid-ghost').checked || base.clashes.length) ghost.add('lid');
  if (f) for (const id of f.elements) ghost.add(id);
  const { led } = base;
  const top = [(led.bboxMin[0] + led.bboxMax[0]) / 2, (led.bboxMin[1] + led.bboxMax[1]) / 2, led.bboxMax[2]];
  model.show(shown, {
    hidden: new Set(),
    ghost,
    clear: base.clashes.length > 0,
    chosen: null,
    cut,
    segment: f?.span ? { ends: f.span, text: kept(amount(f)) } : null,
    spots: [
      ...(player.lit === null ? [] : [{ at: top, up: 34, text: `PB5 ${player.lit ? 'BẬT' : 'TẮT'}` }]),
      ...(pointed ? [{ at: pointed.at, up: 16, text: sized(pointed.instance) }] : []),
    ],
    lit: player.lit ? new Map([['status_led', { colour: session.seen.colours.lit.map((c) => c / 255), at: top, across: led.bboxMax[0] - led.bboxMin[0] }]]) : null,
    faded: !session.fresh,
  });
}

function cuts() {
  const value = (p) => session.value(p);
  const all = [
    ['', 'Không cắt', null],
    ['y', 'Dọc giữa, Y = 0', { axis: 1, at: 0 }],
    ['led', `Qua LED, X = ${show(value('mount.x') + value('led.x'))}`, { axis: 0, at: value('mount.x') + value('led.x') }],
    ['sensor', `Qua cảm biến, X = ${show(value('mount.x') + value('sensor.x'))}`, { axis: 0, at: value('mount.x') + value('sensor.x') }],
    ['plug', `Qua đầu cắm, Z = ${show(value('opening.z'))}`, { axis: 2, at: value('opening.z') }],
  ];
  const was = $('cut').value;
  $('cut').replaceChildren(...all.map(([id, text]) => h('option', { value: id, text })));
  $('cut').value = was;
  cut = all.find(([id]) => id === was)?.[2] ?? null;
}

function stageNote() {
  const box = $('stage-note');
  let [text, bad, blank] = [null, false, false];
  if (model.error) [text, bad, blank] = [`Không xem được 3D: ${model.error} Soát lỗi và xuất hồ sơ vẫn dùng bình thường.`, true, true];
  else if (session.theirs) [text, bad] = ['Hình này là trước khi dự án bị sửa ở nơi khác. So sánh hai bản để đi tiếp.', true];
  else if (session.bad.size) [text, bad] = ['Có ô chưa phải là số dùng được. Hình dưới chưa có thay đổi đó.', true];
  else if (session.seen.state === 'failed') [text, bad, blank] = [session.seen.message, true, true];
  else if (session.seen.state === 'waiting') text = 'Kernel đang dựng và soát…';
  else if (!scene()) [text, bad, blank] = [session.evaluation.findings.map((f) => f.message).join(' '), true, true];
  box.hidden = text === null;
  box.className = `stage-note${bad ? ' is-bad' : ''}${blank ? ' is-blank' : ''}`;
  box.replaceChildren(...(text ? [h('span', { text })] : []));
}

/** What is typed and not stored, with what to do about it. */
function pending() {
  const box = $('pending');
  const count = Object.keys(session.set).length;
  box.hidden = !session.dirty && !session.theirs;
  if (box.hidden) return;
  if (session.theirs) {
    const last = session.theirs.log.at(-1);
    box.replaceChildren(h('div', {}, h('strong', { text: `${who(last.by)} vừa sửa dự án này: ${last.what}` }), h('span', { text: 'Những gì đã gõ ở đây vẫn còn nguyên và chưa ghi đè lên ai.' })),
      h('div', { class: 'row' }, h('button', { type: 'button', class: 'primary', id: 'compare', onclick: apart, text: 'So sánh…' })));
    return;
  }
  const ready = session.fresh && session.seen.proposal && !session.bad.size;
  const failing = (session.evaluation?.findings ?? []).filter((f) => f.severity !== 'caution').length;
  const state = session.bad.size ? 'Có ô chưa phải là số dùng được.' : !ready ? (session.seen.state === 'failed' ? 'Không áp dụng được.' : 'Đang soát…') : failing ? `Còn ${failing} chỗ chưa đạt nếu áp dụng.` : 'Đã soát: không thấy chỗ vướng.';
  box.replaceChildren(h('div', {}, h('strong', { text: `Đang xem thử ${count} thay đổi, chưa ghi vào dự án` }), h('span', { text: state })),
    h('div', { class: 'row' },
      h('button', { type: 'button', class: 'plain', id: 'drop', onclick: () => session.drop(), text: 'Bỏ' }),
      h('button', { type: 'button', class: 'primary', id: 'apply', disabled: !ready || session.writing, onclick: safely(() => session.apply()), text: 'Áp dụng' })));
}

function bar() {
  const { stored } = session;
  $('project-name').textContent = stored.name;
  document.title = `${stored.name} • LightDock`;
  $('draft-of').textContent = stored.draft.parent ? `Từ ${stored.draft.parent}` : stored.revisions.length ? `${stored.revisions.length} mốc` : 'Mốc';
  const save = $('save');
  const lost = live?.up === false;
  save.className = `save ${session.theirs ? 'is-conflict' : lost ? 'is-failed' : 'is-saved'}`;
  save.textContent = session.theirs ? 'Có bản mới trên máy chủ' : lost ? 'Mất liên lạc với chương trình' : session.writing ? 'Đang lưu…' : session.dirty ? 'Có thay đổi chưa áp dụng' : `Đã lưu ${clock(stored.savedAt)}`;
  const busy = session.writing || session.dirty;
  $('undo').disabled = busy || !stored.undo.length;
  $('redo').disabled = busy || !stored.redo.length;
  $('undo').title = stored.undo.length ? `Hoàn tác: ${stored.undo.at(-1)}` : '';
  $('redo').title = stored.redo.length ? `Làm lại: ${stored.redo.at(-1)}` : '';
  const shape = !['noShape', 'badFigures'].includes(stored.evaluation.status);
  $('keep').disabled = busy || !shape || now() !== null;
  const failing = stored.evaluation.blocking;
  const why = session.dirty ? 'Áp dụng thay đổi trước' : failing ? `Còn ${failing} chỗ chưa đạt` : now() ? `Mốc ${now().id}` : 'Lưu mốc trước';
  $('export-state').textContent = why;
  $('export').disabled = busy || failing > 0 || now() === null;
  $('export').classList.toggle('is-shut', $('export').disabled);
}

let drawnFor = null;
function draw() {
  if (!session.stored) return;
  bar();
  inputs.mark();
  pending();
  cuts();
  picture();
  stageNote();
  drawResults($('results'), session, chosen, {
    choose: (key) => {
      chosen = key;
      if (key && narrow.matches) drawer(null);
      draw();
    },
    field,
    label,
    names: named,
  });
  const failing = (session.evaluation?.findings ?? []).filter((f) => f.severity !== 'caution').length;
  $('results-tab').textContent = session.fresh && failing ? `Kết quả (${failing} lỗi)` : 'Kết quả';
  // Told once for each answer, to those who cannot see the picture change.
  if (session.fresh && drawnFor !== session.asked) {
    drawnFor = session.asked;
    $('live').textContent = failing ? `${status(session.evaluation)[0]}: ${failing} lỗi.` : status(session.evaluation)[0];
  }
}
session.addEventListener('change', () => {
  // A part named on the picture is where it was on another shape.
  if (!session.fresh) pointed = null;
  draw();
});
session.addEventListener('load', () => inputs.fill());
model.addEventListener('state', stageNote);
model.addEventListener('choose', (e) => {
  pointed = e.detail;
  picture();
});

// Traces.

const player = new Player($('player'), safely(async (f) => {
  if (f.size > limits.lightTrace.maxBytes) throw new Error(`Tệp lớn hơn ${limits.lightTrace.maxBytes / 1024} KiB nên không phải trace đúng hợp đồng.`);
  // The file as it is: its code is taken of these very characters.
  const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(await f.arrayBuffer());
  const t = await traces.bringIn(text);
  player.load(await traces.list());
  player.choose({ after: t.id, before: player.after?.id ?? player.before?.id, sample: 1 });
  remember();
  notice(`${t.already ? 'Trace này đã có' : 'Đã nạp trace'} (${t.label}). SHA-256 ${t.sha256.slice(0, 16)}…`);
}));
player.addEventListener('sample', () => {
  if (!session.stored) return;
  picture();
  remember();
});
player.addEventListener('choose', () => remember());

// What is changed elsewhere shows here at once, unless something typed here is in its way.

let live = null;
async function hear(changes) {
  if (changes.some((c) => c.kind === 'trace')) {
    const had = player.after;
    player.load(await traces.list());
    const last = changes.findLast((c) => c.kind === 'trace');
    if (!had) player.choose({ after: last.id });
    if (last.by !== 'browser') notice(`${who(last.by)} vừa nạp trace ${last.id.slice(2, 8)}.`, false, had ? { text: 'Xem', run: () => player.choose({ after: last.id, before: had.id, sample: 1 }) } : null);
  }
  const about = changes.filter((c) => c.kind === 'lightdock');
  const own = about.findLast((c) => c.id === session.id && c.version > session.version);
  if (own) {
    const met = await session.refresh();
    if (met === 'taken' || met === 'kept') notice(`${who(own.by)}: ${own.what}.${met === 'taken' ? ' Có thể hoàn tác.' : ''}`);
    return;
  }
  const other = about.findLast((c) => c.id !== session.id && c.by.startsWith('mcp:'));
  if (other) notice(`${who(other.by)} ở dự án “${other.name}”: ${other.what}.`, false, { text: 'Mở', run: () => open(other.id) });
}
addEventListener('beforeunload', (e) => session.dirty && e.preventDefault());

// Controls.

for (const [id, name] of [['undo', 'undo'], ['redo', 'redo'], ['zoom-in', 'plus'], ['zoom-out', 'minus'], ['fit', 'fit']]) $(id).prepend(icon(name));
$('open-projects').append(icon('down'));
$('open-milestones').append(icon('down'));
for (const [panel, name] of [['inputs', 'inputs'], ['results', 'list']]) document.querySelector(`.tabs [data-panel="${panel}"]`).prepend(icon(name));
const on = (id, run) => $(id).addEventListener('click', run);
on('open-projects', openProjects);
on('open-milestones', openMilestones);
on('undo', safely(() => session.step(false)));
on('redo', safely(() => session.step(true)));
on('keep', keep);
on('export', () => pack(now()));
on('fit', () => model.fit());
on('zoom-in', () => model.zoom(1.3));
on('zoom-out', () => model.zoom(1 / 1.3));
for (const way of ['iso', 'top', 'front', 'right']) on(`look-${way}`, () => model.look(way));
for (const id of ['lid-ghost', 'lid-up']) $(id).addEventListener('change', picture);
$('cut').addEventListener('change', () => {
  cuts();
  picture();
});
document.querySelector('.tabs').addEventListener('click', (e) => {
  const name = e.target.closest('button')?.dataset.panel;
  if (name) drawer(document.body.dataset.drawer === name ? null : name);
});
document.addEventListener('click', (e) => e.target.closest?.('[data-close]') && drawer(null));
narrow.addEventListener('change', () => drawer(null));
// A link is read from the event: by now the page may have written what it showed over the address.
addEventListener('hashchange', safely(async (e) => {
  const a = address(e.newURL);
  if (a.get('project') && a.get('project') !== session.id) await open(a.get('project'));
  player.choose({ after: a.get('trace') ?? undefined, before: a.get('before') ?? undefined, sample: Number(a.get('sample')) || undefined });
}));

async function first() {
  let last = null;
  try {
    last = localStorage.getItem(LAST);
  } catch {
    // Storage may be shut off; the newest project opens then.
  }
  for (const id of [address().get('project'), last]) {
    if (!id) continue;
    try {
      return await docks.open(id);
    } catch (e) {
      if (e.code === 'offline') throw e;
    }
  }
  const newest = (await docks.list()).filter((p) => !p.problem);
  return newest.length ? docks.open(newest[0].id) : docks.create('Đèn báo để bàn');
}

try {
  await api.meta();
  limits = await docks.limits();
  inputs = new DockInputs($('inputs'), session, limits);
  inputs.enter = () => $('apply')?.click();
  const wanted = address();
  const [project, all] = [await first(), await traces.list()];
  player.load(all);
  player.choose({ after: wanted.get('trace') ?? all[0]?.id, before: wanted.get('before') ?? undefined, sample: Number(wanted.get('sample')) || 1 });
  await use(project);
  live = new Live();
  live.addEventListener('news', (e) => safely(hear)(e.detail));
  live.addEventListener('lost', () => safely(async () => {
    player.load(await traces.list());
    await session.refresh();
  })());
  live.addEventListener('state', bar);
} catch (e) {
  $('results').replaceChildren(h('section', { class: 'headline is-bad' }, h('p', { class: 'lead', text: e.message }), h('button', { type: 'button', class: 'primary', onclick: () => location.reload(), text: 'Thử lại' })));
  $('project-name').textContent = 'Chưa mở được';
}
