// The MORPH ONE page: figures at the left, the seven bars the kernel built in the middle, turned by
// the masks of a segment trace, and what was found of their turning at the right.

import { api, digits, segmentTraces } from './api.js';
import { place } from './bars.js';
import { Bench, address, ask, close, drawer, narrow, notice, safely, shut } from './bench.js';
import { Board, pins } from './board.js';
import { Inputs, drawResults, line } from './dockpanels.js';
import { DockSession } from './docksession.js';
import { $, download, h, kept, who } from './dom.js';
import { compared } from './gaps.js';
import { Live } from './live.js';
import { Milestones } from './milestones.js';
import { Model3d } from './model3d.js';
import { show } from './number.js';
import { Present } from './present.js';
import { SegmentPlayer } from './segplayer.js';

const DIGIT = [
  { id: 'bar', title: 'Thanh', of: ['bar.length', 'bar.width', 'bar.thickness', 'bar.gap'], names: ['Dài', 'Rộng', 'Dày', 'Cách góc'], two: true },
  { id: 'tray', title: 'Khung', of: ['tray.side', 'tray.depth', 'tray.wall', 'tray.floor'], names: ['Khe thành', 'Sâu', 'Thành', 'Đáy'], two: true },
  { id: 'rules', title: 'Khe yêu cầu khi lật', of: ['rules.minGap'], names: ['Khe tối thiểu'], checks: [['rules.sample', 'Đây là ngưỡng minh họa']] },
];
const WORDS = {
  meetsRules: ['Không thấy va chạm ở các góc đã thử', 'Khe nhỏ nhất đạt mức đã nhập. Đây là kiểm chứng hình học danh nghĩa, không phải cam kết chế tạo.'],
  breaksRules: ['Có chỗ chưa đạt', ''],
  noShape: ['Số liệu chưa tạo thành khối', ''],
  badFigures: ['Có số ngoài miền', ''],
};
const WAYS = { alike: 'lật cùng chiều', opposite: 'lật ngược chiều', first: 'chỉ thanh đầu lật', second: 'chỉ thanh sau lật' };

const session = new DockSession(digits);
const model = new Model3d($('model'));
let limits = null;
let inputs = null;
let chosen = null;
/** The bar clicked on, and where. */
let pointed = null;
/** What the bars run into as they stand, as the kernel found it: `for` which stand, and `met`,
 * null where it could not say. */
let here = { for: null, met: null };

const label = (path) => limits.figures[path]?.label ?? { 'rules.sample': 'Ngưỡng minh họa' }[path] ?? path;
const said = (v) => (typeof v === 'number' ? kept(`${show(v)} mm`) : typeof v === 'boolean' ? (v ? 'Có' : 'Không') : String(v));
const named = (id) => session.evaluation?.elements.find((e) => e.id === id)?.title ?? id;
const worded = (status) => WORDS[status] ?? ['Không soát được', ''];
const word = () => worded(session.evaluation?.status);
const field = (path) => {
  if (narrow.matches) drawer('inputs');
  inputs.focus(path);
};

const bench = new Bench(session, model, {
  routes: digits,
  kind: 'digit',
  title: 'MORPH ONE',
  starts: 'MORPH ONE',
  last: 'digit.last',
  line: (p) => `${p.revisions} mốc • `,
  paths: () => Object.keys(limits.figures).concat(['rules.sample']),
  label,
  said,
  turn: () => {
    chosen = null;
    pointed = null;
  },
  remember: () => (player.trace ? { trace: player.trace.id, sample: player.sample, ...(player.turn < 180 && { turn: player.turn }), ...(present.on && { show: 1 }) } : {}),
});

// Milestones, and the files a milestone is handed over in.

/** What parts share, in words. */
const sharing = (all) => `${all.map((x) => `${named(x.a).toLowerCase()} và ${named(x.b).toLowerCase()} chiếm chung ${show(x.sharedMm3, 2)} mm³`).join('; ')}.`;

/** Asks for the files of the milestone `r`, its bars standing as they stand on the page. */
const pack = safely(async (r) => {
  player.stop(true);
  const { trace, sample, turn } = player;
  const stand = trace ? { trace: trace.id, sample, turn } : { mask: 127 };
  const mine = new AbortController();
  const told = h('p', { id: 'pack-met', class: 'pose-now', role: 'status', text: trace ? 'Kernel đang soát tư thế này…' : 'Chưa có trace: cả bảy thanh đứng yên, mặt sáng ở trên.' });
  const say = (text, bad) => {
    told.classList.toggle('is-bad', bad);
    told.textContent = kept(text);
  };
  const make = h('button', { type: 'button', class: 'primary', id: 'pack', disabled: trace !== null, text: 'Tạo gói ZIP', onclick: async () => {
    make.disabled = true;
    say('Kernel đang dựng, ghi STEP rồi đọc lại để đo…', false);
    try {
      const f = await session.exportPackage(r, { stand });
      download(f.blob, f.name);
      close();
      notice(`Đã tạo ${f.name} từ mốc ${r.id}. ${limits.handedOverAs}; STEP trong gói đã được đọc lại và đo khớp.`);
    } catch (e) {
      say(e.message, true);
      make.disabled = false;
    }
  } });
  const { before, mask } = player.masks ?? {};
  const way = trace && (player.turning.length ? (turn < 180 ? `đang lật ${show(turn, 3)}° từ mặt nạ ${before}` : `đã lật xong từ mặt nạ ${before}`) : 'không thanh nào phải lật');
  ask('Xuất STEP tham khảo',
    h('p', { id: 'reference' }, h('strong', { text: limits.handedOverAs }), '. Chưa thiết kế cơ cấu truyền động, chưa xác nhận in được.'),
    h('p', { id: 'pack-of', text: kept(`Mốc ${r.id} “${r.name}”${trace ? `, mẫu ${sample}/${trace.masks.length} của trace ${trace.id.slice(2, 8)} (${trace.label}): mặt nạ ${mask}, ${way}.` : '.'}`) }),
    trace && pins(player, player.angles, 'pack-pins'),
    told,
    h('p', { class: 'mute', text: 'Gói có ba tệp STEP: một thanh, khung, và cả cụm tám khối ở đúng tư thế này. Manifest ghi đơn vị, mã, góc, trạng thái từng thanh và phép kiểm nào phủ tới đâu. Muốn tư thế khác thì đóng lại, chọn mẫu hoặc kéo góc lật rồi xuất.' }),
    h('div', { class: 'row end' }, make));
  if (!trace) return;
  $('dialog').addEventListener('close', () => mine.abort(), { once: true });
  try {
    const f = await digits.frame(session.id, { ...stand, revision: r.id }, mine.signal);
    if (f.met?.length) return void say(`Không xuất được ở tư thế này: ${sharing(f.met)}`, true);
    say('Ở đúng tư thế này không khối nào chiếm chỗ của khối khác.', false);
    make.disabled = false;
  } catch (e) {
    if (e.name !== 'AbortError') say(e.message, true);
  }
});
const milestones = new Milestones(session, { word: (status) => worded(status)[0], exports: 'Xuất STEP…', pack, label, said, named });

// The picture.

/** What of the scene stays while the bars turn, made once for each answer. */
const scenes = new WeakMap();
function base() {
  const s = session.seen;
  if (!bench.drawable) return null;
  const made = scenes.get(s.meshes);
  if (made) return made;
  const boxes = s.evaluation.elements.map((e) => e.measures);
  const min = [0, 1, 2].map((i) => Math.min(...boxes.map((b) => b.bboxMin[i])));
  const max = [0, 1, 2].map((i) => Math.max(...boxes.map((b) => b.bboxMax[i])));
  const one = {
    id: session.id,
    parts: ['light', 'dark', 'swept', 'tray'].map((id) => ({ name: id, glb: s.meshes[id].glb, faces: [], color: s.colours[id] })),
    bars: s.evaluation.elements.filter((e) => e.axis),
    bounds: { min, max, size: max.map((v, i) => v - min[i]) },
    clashes: [],
    instances: [],
  };
  scenes.set(s.meshes, one);
  return one;
}

/** Which stand of which digit is shown: what the kernel says of another says nothing of this. */
const stand = () => (player.trace && session.fresh && bench.drawable ? [session.seen.contentHash, player.trace.id, player.sample, player.turn].join(' ') : null);

const NONE = [];
let shown = null;
function picture() {
  const b = session.fresh || session.seen.state === 'waiting' ? base() : null;
  if (!b) {
    if (model.shown) model.clear();
    return;
  }
  const { angles } = player;
  const at = b.bars.map((e, k) => place(e.axis, angles[k]));
  const instances = [
    { name: 'tray', part: 'tray', matrix: place({ through: [0, 0, 0], along: 'x' }, 0) },
    ...b.bars.flatMap((e, k) => [{ name: `${e.id} light`, part: 'light', matrix: at[k] }, { name: `${e.id} dark`, part: 'dark', matrix: at[k] }]),
    ...($('swept').checked ? b.bars.map((e) => ({ name: `${e.id} swept`, part: 'swept', matrix: place(e.axis, 0) })) : []),
  ];
  const met = (here.for !== null && here.for === stand() && here.met) || NONE;
  // The solids go to the card anew only when there are others, so a turn moves what is there.
  if (shown?.base !== b || shown.met !== met) shown = { base: b, met, scene: { ...b, clashes: met.map((m) => ({ a: m.a, b: m.b, glb: m.mesh.glb })) } };
  shown.scene.instances = instances;
  const f = finding();
  const seeThrough = new Set(b.bars.map((e) => `${e.id} swept`));
  for (const id of [...met.flatMap((m) => [m.a, m.b]), ...(f?.elements ?? [])]) for (const side of [id, `${id} light`, `${id} dark`]) seeThrough.add(side);
  model.show(shown.scene, {
    hidden: new Set($('tray').checked ? [] : ['tray']),
    ghost: seeThrough,
    clear: met.length > 0,
    chosen: null,
    cut: null,
    segment: null,
    spots: [
      ...($('letters').checked ? b.bars.map((e) => ({ at: e.axis.through, text: e.id })) : []),
      ...(pointed ? [{ at: pointed.at, up: 16, text: sized(pointed.instance.split(' ')[0]) }] : []),
    ],
    lit: null,
    faded: !session.fresh,
  });
}

/** A part's name and how big it is, as measured on its solid. */
function sized(id) {
  const { bboxMin: a, bboxMax: b } = session.evaluation.elements.find((e) => e.id === id).measures;
  return kept(`${named(id)} • ${b.map((v, i) => show(v - a[i], 2)).join(' × ')} mm`);
}
const finding = () => session.evaluation?.findings.find((f) => `${f.code} ${f.elements.join(' ')} ${f.title}` === chosen) ?? null;

// What the bars run into where they have come to a stand, asked of the kernel once they rest.

let asking = null;
let soon = 0;
function meet() {
  clearTimeout(soon);
  asking?.abort();
  const key = stand();
  if (key === null || (here.for === key && here.met)) return;
  soon = setTimeout(async () => {
    const mine = new AbortController();
    asking = mine;
    const body = { trace: player.trace.id, sample: player.sample, turn: player.turn, rooms: true, proposal: session.seen.proposal?.id ?? null, lane: session.lane };
    try {
      const f = await digits.frame(session.id, body, mine.signal);
      if (stand() !== key || f.contentHash !== session.seen.contentHash) return;
      here = { for: key, met: f.met, angles: f.angles };
      draw();
    } catch (e) {
      if (e.name === 'AbortError' || e.code === 'superseded') return;
      // The bars are still where the trace has them; only what they run into is not known.
      if (stand() !== key) return;
      here = { for: key, met: null };
      draw();
      notice(e.message, true);
    }
  }, 120);
}

/** What the bars run into as they stand, in words, and whether that is a fault. */
function met() {
  const known = here.for !== null && here.for === stand();
  const say = (text, bad = false) => ({ text, bad });
  if ((session.fresh || session.seen.state === 'failed') && !bench.drawable) return say('chưa có khối để soát góc này.');
  if (!known) return say(player.playing ? 'đang chạy, dừng lại để soát góc này.' : 'đang soát…');
  if (!here.met) return say('chưa soát được góc này.');
  if (!here.met.length) return say('không thanh nào chiếm chỗ của thanh khác hay của khung.');
  return say(sharing(here.met), true);
}

/** The gaps side by side, for as long as the dialog is open. */
const weigh = safely(async () => {
  const host = h('div', { class: 'stack' });
  const mine = new AbortController();
  ask('So khe cách góc', host);
  $('dialog').addEventListener('close', () => mine.abort(), { once: true });
  try {
    await compared(host, session, mine.signal);
  } catch (e) {
    if (e.name !== 'AbortError') throw e;
  }
});

/** Of a digit: what the bars run into as they stand, and how close they come when they turn. */
function turned(e) {
  const m = e.motion;
  const at = player.trace ? `Mẫu ${player.sample}${player.turning.length ? `, lật ${show(player.turn, 3)}°` : ''}` : 'Chưa có trace';
  const now = met();
  // Of each pair the way of turning that went worst, but the angles of every way that collides.
  const where = (r) => {
    const [from, to] = r.everyWay.fromToDegrees ?? [];
    const worst = `ở ${show(r.atDegrees, 0)}°`;
    return r.sharedMm3 > 0 ? `đụng từ ${show(from, 0)}° tới ${show(to, 0)}°, nhiều nhất ${worst} khi ${WAYS[r.way]}` : `${worst}, ${WAYS[r.way]}`;
  };
  const rows = (m?.worst ?? []).map((r) => ({ ok: r.ok, gap: r.sharedMm3 > 0 ? -r.sharedMm3 : r.gapMm,
    row: () => line(r.ok, `${r.a} – ${r.b}`, where(r), kept(r.sharedMm3 > 0 ? `giao ${show(r.sharedMm3, 2)} mm³` : `${show(r.gapMm, 2)} mm`)) }))
    .sort((a, b) => a.gap - b.gap);
  // The closest at once; the others for who asks. What fails is told of above, as a finding.
  const [closest, ...others] = rows;
  const failing = others.filter((r) => !r.ok).length;
  const tray = (m?.tray ?? []).toSorted((a, b) => a.gapMm - b.gapMm)[0];
  return [
    player.trace && h('section', { class: 'group', id: 'pose' }, h('h3', { text: 'Tư thế đang xem' }),
      h('p', { class: `pose-now${now.bad ? ' is-bad' : ''}`, id: 'pose-now', role: 'status', text: kept(`${at}: ${now.text}`) }),
      h('details', { 'data-key': 'pins' }, h('summary', { text: 'Bảy chân ở mẫu này' }), pins(player))),
    m && h('section', { class: 'group', id: 'motion' }, h('h3', { text: 'Khe nhỏ nhất khi lật' }),
      h('ul', { class: 'span-list' },
        closest?.row(),
        tray && line(m.tray.every((r) => r.ok), 'Thanh – khung', '', kept(tray.sharedMm3 > 0 ? `giao ${show(tray.sharedMm3, 2)} mm³` : `${show(tray.gapMm, 2)} mm`))),
      others.length > 0 && h('details', { 'data-key': 'pairs' }, h('summary', { text: failing ? `${others.length} cặp kề khác, ${failing} cặp chưa đạt` : `${others.length} cặp kề khác đều đạt` }), h('ul', { class: 'span-list' }, ...others.map((r) => r.row()))),
      h('h4', { text: 'Quét từng 5°' }),
      h('p', { class: 'mute', id: 'sampling', text: `Đã thử cách nhau ${show(m.stepDegrees)}°, ${m.positions} góc mỗi lượt lật, ${m.tried} tư thế tất cả. Thử từng góc chưa chứng minh toàn hành trình.` }),
      h('h4', { text: 'Bao quét' }),
      h('p', { class: 'mute', id: 'swept-word', text: e.sweptApart ? 'Vùng quét của các thanh tách rời nhau và tách khỏi khung, nên với hình danh nghĩa các góc ở giữa cũng không vướng.' : 'Vùng quét của các thanh có chỗ chạm nhau, nên các góc ở giữa chưa được loại trừ.' }),
      h('button', { type: 'button', class: 'plain small', id: 'weigh', disabled: !session.fresh, onclick: weigh, text: 'So khe 2, 3,5 và 3,6 mm…' })),
  ];
}

function draw() {
  if (!session.stored) return;
  board.draw(player, met());
  milestones.bar(bench.bar());
  inputs.mark();
  bench.pending();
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
  }, word(), turned);
  bench.outcome(word()[0]);
}
session.addEventListener('change', () => {
  // A bar named on the picture is where it was on another shape.
  if (!session.fresh) pointed = null;
  draw();
  if (session.fresh) meet();
});
session.addEventListener('load', () => inputs.fill());
model.addEventListener('choose', (e) => {
  pointed = e.detail;
  picture();
});

// Traces.

const player = new SegmentPlayer($('player'), safely(async (f) => {
  if (f.size > limits.segmentTrace.maxBytes) throw new Error(`Tệp lớn hơn ${limits.segmentTrace.maxBytes / 1024} KiB nên không phải trace đúng hợp đồng.`);
  // The file as it is: its code is taken of these very characters.
  const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(await f.arrayBuffer());
  const t = await segmentTraces.bringIn(text);
  player.load(await segmentTraces.list());
  player.choose({ trace: t.id, sample: 1 });
  notice(`${t.already ? 'Trace này đã có' : 'Đã nạp trace'} (${t.label}). SHA-256 ${t.sha256.slice(0, 16)}…`);
}));
player.addEventListener('pose', () => {
  if (!session.stored) return;
  pointed = null;
  picture();
  board.draw(player, met());
  // The words at the right change with the sample, and again when the bars rest.
  const told = `${player.trace?.id} ${player.sample} ${player.playing}`;
  if (player.told !== told) {
    player.told = told;
    draw();
  }
});
player.addEventListener('rest', () => {
  if (!session.stored) return;
  draw();
  meet();
  bench.remember();
});

const board = new Board($('board'), $('player'));
const present = new Present(player, model);
present.addEventListener('change', () => bench.remember());

// What is changed elsewhere shows here at once, unless something typed here is in its way.

async function hear(changes) {
  const last = changes.findLast((c) => c.kind === 'segmentTrace');
  if (last) {
    const had = player.trace;
    player.load(await segmentTraces.list());
    if (!had) player.choose({ trace: last.id, sample: 1 });
    if (last.by !== 'browser') notice(`${who(last.by)} vừa nạp trace ${last.id.slice(2, 8)}.`, false, had ? { text: 'Xem', run: () => player.choose({ trace: last.id, sample: 1 }) } : null);
  }
  await bench.hear(changes);
}

for (const id of ['swept', 'tray', 'letters']) $(id).addEventListener('change', picture);
const asked = (a) => ({ trace: a.get('trace') ?? undefined, sample: Number(a.get('sample')) || 1, turn: a.has('turn') ? Number(a.get('turn')) : 180, show: a.get('show') === '1' });
addEventListener('hashchange', safely(async (e) => {
  const a = address(e.newURL);
  if (a.get('project') && a.get('project') !== session.id) await bench.open(a.get('project'));
  const to = asked(a);
  player.choose(to);
  present.turn(to.show);
}));

try {
  await api.meta();
  limits = await digits.limits();
  inputs = new Inputs($('inputs'), session, limits, DIGIT);
  inputs.enter = () => $('apply')?.click();
  const wanted = asked(address());
  const [project, all] = [await bench.first(), await segmentTraces.list()];
  player.load(all);
  player.choose({ ...wanted, trace: wanted.trace ?? all[0]?.id });
  await bench.use(project);
  // A digit is read from above.
  model.look('top');
  if (wanted.show) present.turn(true);
  const live = new Live();
  bench.live = live;
  live.addEventListener('news', (e) => safely(hear)(e.detail));
  live.addEventListener('lost', () => safely(async () => {
    player.load(await segmentTraces.list());
    await session.refresh();
  })());
  live.addEventListener('state', () => milestones.bar(bench.bar()));
} catch (e) {
  shut(e);
}
