// The LightDock page: figures at the left, the solids the kernel built in the middle with a light
// trace played on them, and what was found at the right.

import { api, docks, traces } from './api.js';
import { Bench, address, ask, close, drawer, narrow, notice, on, safely, shut, story } from './bench.js';
import { DOCK, Inputs, amount, drawResults, parted, status } from './dockpanels.js';
import { DockSession } from './docksession.js';
import { $, day, download, h, icon, kept, mark, who } from './dom.js';
import { Live } from './live.js';
import { Model3d } from './model3d.js';
import { show } from './number.js';
import { Player } from './player.js';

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

const field = (path) => {
  if (narrow.matches) drawer('inputs');
  inputs.focus(path);
};

const bench = new Bench(session, model, {
  routes: docks,
  kind: 'lightdock',
  title: 'LightDock',
  starts: 'Đèn báo để bàn',
  last: 'lightdock.last',
  line: (p) => `${p.revisions} mốc • `,
  paths: () => Object.keys(limits.figures).concat(['locks.components', 'locks.footprint', 'rules.sample', ...['board', 'plug', 'led', 'sensor'].map((p) => `measured.${p}`)]),
  label,
  said,
  turn: (answer) => {
    chosen = null;
    pointed = null;
    names = Object.fromEntries(answer.evaluation.elements.map((e) => [e.id, e.title]));
  },
  remember: () => (player.after ? { trace: player.after.id, ...(player.before && { before: player.before.id }), sample: player.sample } : {}),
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
    story(session.stored.log.slice(-8).reverse()));
}
function keep() {
  const { contentHash } = session.stored;
  const name = h('input', { type: 'text', maxlength: 80, autofocus: true, id: 'revision-name', 'aria-label': 'Tên mốc' });
  const save = safely(async () => {
    const id = await session.keep(name.value, contentHash);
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

// The picture.

/** The scene the viewer knows, from what the server sent: made once for each answer. */
const scenes = new WeakMap();
function scene() {
  const s = session.seen;
  if (!bench.drawable) return null;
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

function bar() {
  const { stored } = session;
  const busy = bench.bar();
  $('draft-of').textContent = stored.draft.parent ? `Từ ${stored.draft.parent}` : stored.revisions.length ? `${stored.revisions.length} mốc` : 'Mốc';
  const shape = !['noShape', 'badFigures'].includes(stored.evaluation.status);
  $('keep').disabled = busy || !shape || now() !== null;
  const failing = stored.evaluation.blocking;
  const why = session.dirty ? 'Áp dụng thay đổi trước' : failing ? `Còn ${failing} chỗ chưa đạt` : now() ? `Mốc ${now().id}` : 'Lưu mốc trước';
  $('export-state').textContent = why;
  $('export').disabled = busy || failing > 0 || now() === null;
  $('export').classList.toggle('is-shut', $('export').disabled);
}

function draw() {
  if (!session.stored) return;
  bar();
  inputs.mark();
  bench.pending();
  cuts();
  picture();
  bench.stageNote();
  drawResults($('results'), session, chosen, {
    choose: (key) => {
      chosen = key;
      if (key && narrow.matches) drawer(null);
      draw();
    },
    field,
    label,
    names: named,
  }, status(session.evaluation), parted);
  bench.outcome(status(session.evaluation)[0]);
}
session.addEventListener('change', () => {
  // A part named on the picture is where it was on another shape.
  if (!session.fresh) pointed = null;
  draw();
});
session.addEventListener('load', () => inputs.fill());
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
  bench.remember();
  notice(`${t.already ? 'Trace này đã có' : 'Đã nạp trace'} (${t.label}). SHA-256 ${t.sha256.slice(0, 16)}…`);
}));
player.addEventListener('sample', () => {
  if (!session.stored) return;
  picture();
  bench.remember();
});
player.addEventListener('choose', () => bench.remember());

// What is changed elsewhere shows here at once, unless something typed here is in its way.

async function hear(changes) {
  if (changes.some((c) => c.kind === 'trace')) {
    const had = player.after;
    player.load(await traces.list());
    const last = changes.findLast((c) => c.kind === 'trace');
    if (!had) player.choose({ after: last.id });
    if (last.by !== 'browser') notice(`${who(last.by)} vừa nạp trace ${last.id.slice(2, 8)}.`, false, had ? { text: 'Xem', run: () => player.choose({ after: last.id, before: had.id, sample: 1 }) } : null);
  }
  await bench.hear(changes);
}

// Controls.

$('open-milestones').append(icon('down'));
on('open-milestones', openMilestones);
on('keep', keep);
on('export', () => pack(now()));
for (const id of ['lid-ghost', 'lid-up']) $(id).addEventListener('change', picture);
$('cut').addEventListener('change', () => {
  cuts();
  picture();
});
addEventListener('hashchange', safely(async (e) => {
  const a = address(e.newURL);
  if (a.get('project') && a.get('project') !== session.id) await bench.open(a.get('project'));
  player.choose({ after: a.get('trace') ?? undefined, before: a.get('before') ?? undefined, sample: Number(a.get('sample')) || undefined });
}));

try {
  await api.meta();
  limits = await docks.limits();
  inputs = new Inputs($('inputs'), session, limits, DOCK);
  inputs.enter = () => $('apply')?.click();
  const wanted = address();
  const [project, all] = [await bench.first(), await traces.list()];
  player.load(all);
  player.choose({ after: wanted.get('trace') ?? all[0]?.id, before: wanted.get('before') ?? undefined, sample: Number(wanted.get('sample')) || 1 });
  await bench.use(project);
  const live = new Live();
  bench.live = live;
  live.addEventListener('news', (e) => safely(hear)(e.detail));
  live.addEventListener('lost', () => safely(async () => {
    player.load(await traces.list());
    await session.refresh();
  })());
  live.addEventListener('state', bar);
} catch (e) {
  shut(e);
}
