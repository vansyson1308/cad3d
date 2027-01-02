// The page of models declared freely: what a model is made of at the left, the still assembly the
// kernel built of it in the middle, and what was found of it at the right. Nothing on this page is
// drawn or measured by the page itself, and what the kernel could not make is not shown as made.

import { api, models } from './api.js';
import { Bench, address, ask, drawer, here, narrow, notice, on, safely, shut } from './bench.js';
import { drawResults } from './dockpanels.js';
import { at } from './docksession.js';
import { $, download, h, kept, mark } from './dom.js';
import { packed } from './handover.js';
import { line as store, making, writes } from './line.js';
import { Live } from './live.js';
import { Milestones } from './milestones.js';
import { Approval } from './modelapprove.js';
import { APPROVAL, WHY, bill, demands, differs, meeting, outcome, rowOf, standing, stood, word } from './modelresults.js';
import { ModelSession } from './modelsession.js';
import { ModelStage, Section, around, sceneOf } from './modelstage.js';
import { called, content, figure, following, isFigure, placeName, places, plainly, uses } from './modeltext.js';
import { Tree, amount, boxed, facts, plain, volume } from './modeltree.js';
import { Motion } from './motion.js';
import { Controls, Figures, turn } from './motionpanel.js';
import { ScanPanel } from './motionscan.js';
import { along, marks, places as stand, swept } from './motionstage.js';
import { jointsOf } from './motiontree.js';
import { show } from './number.js';
import { picked } from './empty.js';
import { WayPanel, Ways, blame } from './way.js';
import { spatial } from './waydraw.js';
import { TARGET, asked, bounds, found, losing, refused } from './waymake.js';

/** The least a model can be: what the grammar looks like, and no product. */
const LEAST = {
  schema: 'hsa.parametric-model/v1',
  parameters: { a: { kind: 'length', value: 10, title: 'Cạnh' } },
  parts: {
    block: {
      profiles: { base: { loops: { edge: { polygon: [[0, 0], [{ param: 'a' }, 0], [{ param: 'a' }, { param: 'a' }], [0, { param: 'a' }]] } } } },
      features: { solid: { op: 'extrude', profile: 'base', to: { param: 'a' } } },
      body: 'solid',
    },
  },
  occurrences: { block: { part: 'block' } },
};

const session = new ModelSession();
const stage = new ModelStage($('model'));
/** The row chosen in the tree, and the finding chosen at the right. */
let chosen = null;
let finding = null;
/** The two that share the room of the finding chosen, while it is what is looked at. */
let struck = null;
/** Placed parts that are not shown, and those seen through. */
const hidden = new Set();
const thin = new Set();
/** Whether the stored model is shown while a change of it is looked at. */
let before = false;
/** Two contents held against each other, where the user asked for it. */
let versus = null;
/** Two placed parts a finding or a scan leads to, at the angle where they are looked at. */
let couple = null;
/** Whether the axes, slots and points of a mechanism are drawn, and the ways of its tool. */
let marked = true;
let traced = true;
/** The angle an address asks for, until its project is looked at. */
let wanted = null;
/** The two placed parts whose distance is asked for, and the answer. */
const measure = { a: '', b: '', of: null, pair: null, why: null };

const shapeOf = (path) => {
  if (/^parameters\.[^.]+\.value$/.test(path)) return { length: 'mm', angle: 'deg' }[session.model.parameters[path.split('.')[1]]?.kind] ?? '1';
  return null;
};
/** What stands at a place, with the unit it has there. */
const said = (v) => kept(content(v));

/** Asks for a model as it is written, or for the way of a tool that a mechanism is looked for of: the
 * project made of it, or nothing. */
function pasted() {
  return new Promise((done) => {
    const name = h('input', { type: 'text', maxlength: 80, value: 'Thiết kế mới', id: 'new-name', 'aria-label': 'Tên dự án' });
    const area = h('textarea', { class: 'written', id: 'new-model', rows: 14, spellcheck: 'false', 'aria-label': 'Mô hình hoặc đường mục tiêu, dạng JSON', placeholder: '{ "schema": "hsa.parametric-model/v1", … } hoặc { "schema": "hsa.path-target/v1", … }' });
    const why = h('div', { class: 'hint bad', role: 'alert', id: 'new-why', hidden: true });
    const within = bounds();
    const wants = h('div', { hidden: true }, h('p', { class: 'mute', id: 'new-way', text: 'Đây là một đường mục tiêu. Máy chủ sẽ tìm một cơ cấu cam đưa đầu công tác đi theo nó.' }), within.node);
    const read = () => {
      try {
        return JSON.parse(area.value);
      } catch {
        return null;
      }
    };
    /** What is pasted says itself what it is. */
    const look = () => {
      const way = read()?.schema === TARGET;
      wants.hidden = !way;
      make.textContent = way ? 'Tổng hợp cơ cấu' : 'Tạo dự án';
    };
    const make = writes(h('button', { type: 'button', class: 'primary', id: 'new-make', text: 'Tạo dự án', onclick: async () => {
      make.disabled = true;
      why.hidden = true;
      try {
        const whole = JSON.parse(area.value);
        const way = whole?.schema === TARGET;
        const limits = way ? within.read() : null;
        if (!way || limits) {
          const made = await making(models.list, () => (way ? models.synthesize({ ...asked(whole, limits), name: name.value }) : models.create(name.value, whole)));
          done(made);
          mine.close();
          if (made.synthesis) notice(`Đã xét ${made.synthesis.search.tried} phương án và chọn một cơ cấu cho đường này. Mới là bản nháp, chưa ai duyệt.`);
        }
      } catch (e) {
        why.hidden = false;
        why.replaceChildren(e instanceof SyntaxError ? `Chưa phải JSON: ${e.message}` : e.more?.problems ? refused(e) : e.message);
      }
      make.disabled = false;
    } }));
    area.addEventListener('input', look);
    const mine = ask('Dự án từ JSON',
      h('label', { class: 'label', for: 'new-name', text: 'Tên dự án' }), h('span', { class: 'box' }, name),
      h('div', { class: 'row' }, h('label', { for: 'new-model', text: 'Mô hình hoặc đường mục tiêu, dán vào đây' }), h('button', { type: 'button', class: 'link', id: 'new-least', text: 'Điền khung nhỏ nhất', onclick: () => {
        area.value = JSON.stringify(LEAST, null, 2);
        look();
      } })),
      area, wants, why, h('div', { class: 'row end' }, make));
    area.focus();
    mine.signal.addEventListener('abort', () => done(null));
  });
}

class ModelBench extends Bench {
  get drawable() {
    return Boolean(this.session.seen.meshes?.parts.length);
  }

  stageNote() {
    super.stageNote();
    const gone = missing();
    const box = $('stage-note');
    const { state, evaluation } = this.session.seen;
    if (state === 'failed' && evaluation.findings.length && !this.session.theirs) {
      box.replaceChildren(h('span', { text: `Chưa có hình để xem: ${evaluation.findings.map((f) => f.message).join(' ')}` }));
      return;
    }
    if (!box.hidden || !gone.length) return;
    box.hidden = false;
    box.className = 'stage-note is-bad';
    box.replaceChildren(h('span', { text: `Không có trên hình vì không dựng được: ${gone.join(', ')}.` }));
  }

  hear(changes) {
    const { id, stored } = this.session;
    return super.hear(changes.map((c) => ({ ...c, what: plainly(c.what, c.id === id ? stored.draft.model : null) })));
  }

  beyond() {
    const barred = way.against();
    if (barred) return `Nếu áp dụng: ${barred[0].charAt(0).toLowerCase()}${barred[0].slice(1)}.`;
    return way.waited() ? 'Các khối dựng được. Đang chấm đường của đầu công tác…' : null;
  }

  pending() {
    super.pending();
    const box = $('pending');
    const two = sides();
    if (!two) return;
    const flip = h('span', { class: 'switch', role: 'group', 'aria-label': 'Hình đang xem' }, ...two.names.map((name, k) => h('button', { type: 'button', id: `side-${k}`, 'aria-pressed': String(two.at === k), onclick: () => {
      if (versus) versus.at = k;
      else before = k === 0;
      draw();
    }, text: name })));
    if (!versus) return void box.querySelector('.row').prepend(flip);
    box.hidden = false;
    box.replaceChildren(h('div', {}, h('strong', { text: `So ${two.names[0]} với ${two.names[1].toLowerCase()}` }), h('span', { text: `Hình đang là ${two.names[two.at]}. Cây bên trái và kết quả vẫn là bản đang làm.` })),
      h('div', { class: 'row' }, flip,
        h('button', { type: 'button', class: 'plain', id: 'versus-off', onclick: () => {
          versus = null;
          draw();
        }, text: 'Thôi so' })));
  }
}

const bench = new ModelBench(session, stage, {
  routes: session.routes,
  kind: 'parametric',
  title: 'Thiết kế tự do',
  last: 'model.last',
  line: (p) => `${APPROVAL[p.approval]?.[1] ?? 'Không rõ'} • ${p.revisions} mốc • `,
  paths: () => [...new Set([...Object.keys(session.set), ...places(session.stored.draft.model, session.theirs.draft.model)])],
  label: (path) => placeName(path, session.model),
  said,
  anew: pasted,
  empty: {
    title: 'Chưa có thiết kế nào',
    about: [
      'Trang này xem và duyệt các chi tiết thiết kế tự do từ tham số, biên dạng và feature. Trang không vẽ sẵn sản phẩm nào.',
      'Cách bắt đầu thường dùng: nhờ trợ lý AI đang nối với Plate Studio qua MCP tạo một mô hình. Tạo xong thì mô hình tự hiện ở đây.',
      'Hoặc mở một tệp đã lưu, hay dán một mô hình hoặc một đường mục tiêu dạng JSON.',
    ],
    choices: [
      { id: 'begin-file', text: 'Mở tệp…', main: true, make: () => picked().then((text) => making(models.list, () => session.routes.import(text))) },
      { id: 'begin-paste', text: 'Dán JSON…', make: pasted },
    ],
  },
  turn: () => {
    chosen = null;
    finding = null;
    struck = null;
    versus = null;
    before = false;
    couple = null;
    hidden.clear();
    thin.clear();
    session.base = null;
    Object.assign(measure, { a: '', b: '', of: null, pair: null, why: null });
    section.turn('');
  },
  remember: () => ({ ...(approval.of && { approve: approval.of }), ...(motion.of && motion.exact && !motion.placed && !motion.way && { angle: String(motion.at) }) }),
});

// Approval, revisions and what is handed over.

const pack = safely(async (r) => {
  if (r.approval.state !== 'approved') return approval.open(r.id);
  notice(`Đang tạo hồ sơ mốc ${r.id}: kernel dựng, ghi STEP rồi đọc lại để đo…`);
  let f;
  try {
    f = await session.exportPackage(r);
  } catch (e) {
    if (['approval_required', 'stale_approval'].includes(e.code)) return approval.open(r.id);
    throw e;
  }
  download(f.blob, f.name);
  const [text, open] = packed(f, r, notice);
  return notice(text, false, open);
});
const approval = new Approval(session, { turned: () => session.stored && bench.remember(), keep: () => milestones.keep(), pack });
const milestones = new Milestones(session, {
  word: (status) => word(status)[0],
  good: (status) => status === 'ready',
  exports: 'Xuất hồ sơ',
  again: (r) => (r.approval.state !== 'approved' ? 'Xem để duyệt…' : session.stored.exports.some((x) => x.revision === r.id) ? 'Tải lại hồ sơ' : null),
  standing: (r) => standing(r.approval),
  pack,
  may: () => {
    if (session.stored.approval.state === 'approved') return true;
    approval.open('draft');
    return false;
  },
  waits: (r) => (r ? (r.approval.state === 'approved' ? null : `Mốc ${r.id} chưa duyệt`) : session.stored.approval.state === 'approved' ? 'Lưu mốc trước' : 'Duyệt rồi lưu mốc'),
  compared: (c, wanted) => {
    const names = [`Mốc ${wanted.from}`, wanted.to ? `Mốc ${wanted.to}` : 'Bản đang làm'];
    return [differs(c.difference, session.model, names),
      !c.difference.same && h('div', { class: 'row' }, h('button', { type: 'button', class: 'plain', id: 'versus', onclick: safely(() => beside(wanted, names)), text: 'Lật qua lại trên hình' }))];
  },
});

/** Puts two contents side by side on the stage. */
async function beside({ from, to }, names) {
  const mine = here();
  const looks = [await session.seenOf({ revision: from }, mine.signal), await session.seenOf({ revision: to }, mine.signal)];
  if (mine.gone) return;
  versus = { names, looks, at: 1, version: session.version };
  mine.close();
  draw();
}

// How it moves. The pose that is shown is the solver's, for the content that is looked at.

const motion = new Motion({ lane: session.lane, version: () => session.version, stale: () => session.refresh() });
/** The content `seen`, as a question about it names it. */
const named = (seen) => (versus ? (seen.of === 'draft' ? {} : { revision: seen.of }) : seen.proposal ? { proposal: seen.proposal.id } : {});

/** Goes to the pose at `angle`, where `pair` is what there is to see. */
function visit(angle, pair = null) {
  if (section.axis) section.turn('');
  couple = pair && { pair, angle };
  if (narrow.matches) drawer(null);
  motion.rest(angle);
  draw();
}

const controls = new Controls($('motion'), motion, {
  marked: (on) => {
    marked = on;
    moved();
  },
  traced: (on) => {
    traced = on;
    moved();
  },
});
const scan = new ScanPanel({
  id: () => session.id,
  content: () => {
    if (!motion.of) return null;
    const { contentHash } = motion.of;
    const own = contentHash === session.stored.contentHash;
    return { version: session.version, contentHash, stored: session.stored.contentHash, not: own ? null : 'Quét chạy trên bản đã lưu. Áp dụng thay đổi trước, rồi quét.' };
  },
  go: (angle, pair) => visit(angle, pair),
  changed: () => {
    figures.draw(session.model);
    // What a scan found goes into the proof of the way.
    const over = scan.over();
    if (over !== scanned && over) ways.again();
    scanned = over;
    if (Boolean(scan.against()) !== warned) draw();
  },
});
/** The content whose scan came to its end last. */
let scanned = null;
/** Whether the head of the results tells of what a scan found. */
let warned = false;
const figures = new Figures(motion, { choose: (key) => choose(key, 'results'), covered: () => scan.covered(), chosen: () => held().joints });

/** The mechanism that is looked at, or null; what is still being looked at stays as it was. */
const mechanism = (seen = viewed()) => {
  const facts = seen?.evaluation?.motion;
  return facts?.driver ? { id: session.id, contentHash: seen.contentHash, of: named(seen), facts } : null;
};

// Where its tool goes, for a content that says where it was wanted.

const ways = new Ways({ lane: session.lane, version: () => session.version, stale: () => session.refresh() });
const way = new WayPanel(ways, {
  go: (angle, pair = null) => visit(angle, pair),
  angle: () => (motion.of && motion.pose ? motion.pose.angle : null),
  beside: () => {
    const two = sides();
    return two && `${versus ? '' : 'bản '}${two.names[1 - two.at].toLowerCase()}`;
  },
  make: () => remade(),
  // Of a pattern each copy is ID.N, and has the title of the whole.
  named: (id) => called((viewed()?.model ?? session.model).occurrences?.[id.split('.')[0]], id),
});
ways.addEventListener('change', () => session.stored && draw());

/** Follows the way of what is looked at, and beside it that of the content it is held against. */
function trace() {
  const two = sides();
  const own = (seen) => (seen?.evaluation?.target ? mechanism(seen) : null);
  const [mine, other] = [own(viewed()), two && own(two.looks[1 - two.at])];
  ways.follow(motion.of && mine, mine && other && other.contentHash !== mine.contentHash ? other : null);
}

/** Has another mechanism looked for that takes the tool along the target as it stands here, shows
 * what was found, and puts it in place of the one there is only where the user says so. */
function remade() {
  const { target } = session.model;
  const others = Object.keys(session.set).filter((p) => p !== 'target' && !p.startsWith('target.'));
  // What was found, or refused, is of the limits that stood there then. Once one is typed anew
  // neither it nor a button beside it is to be acted on.
  let turns = 0;
  const within = bounds(() => {
    turns += 1;
    if (why.hidden && !answer.firstChild) return;
    why.hidden = true;
    why.replaceChildren();
    answer.replaceChildren(h('p', { class: 'hint', role: 'status', id: 'make-typed', text: 'Giới hạn vừa đổi nên kết quả trước không còn đúng với nó. Bấm “Tìm cơ cấu” để tìm lại.' }));
  });
  const why = h('div', { role: 'alert', hidden: true });
  const answer = h('div', {});
  const look = h('button', { type: 'button', class: 'primary', id: 'make-look', disabled: others.length > 0 || session.bad.size > 0, text: 'Tìm cơ cấu', onclick: async () => {
    const limits = within.read();
    if (!limits) return;
    look.disabled = true;
    why.hidden = true;
    const turn = turns;
    answer.replaceChildren(h('p', { class: 'mute', role: 'status', text: 'Đang tìm và dựng thử…' }));
    const wanted = { ...asked(target, limits), project: session.id, version: session.version };
    /** Has the new mechanism in a project of its own, since that was asked for, and opens it. */
    const beside = safely(async (branch) => {
      const made = await making(models.list, () => models.synthesize({ ...wanted, branch }));
      mine.close();
      notice(`Đã tạo “${made.name}”, bản nháp chưa ai duyệt. “${session.stored.name}” giữ nguyên.`);
      if (bench.may()) await bench.use(made);
    });
    try {
      const v = await models.synthesize(wanted, mine.signal);
      if (mine.gone) return;
      if (turn !== turns) {
        look.disabled = false;
        return;
      }
      const put = writes(h('button', { type: 'button', class: 'primary', id: 'make-put', text: 'Thay cơ cấu đang có', onclick: safely(async () => {
        mine.close();
        await session.write(() => session.take(session.applied(v.proposal.id, 'cơ cấu vừa tổng hợp')));
      }) }));
      answer.replaceChildren(found(v.synthesis), h('h3', { text: 'Đổi gì so với bản đã lưu' }), differs(v.proposal.difference, session.model, ['Đang lưu', 'Vừa tìm']),
        h('p', { class: 'mute', text: 'Thay xong vẫn hoàn tác được. Bản mới phải được xem và duyệt lại.' }), h('div', { class: 'row end' }, put));
    } catch (e) {
      if (e.name === 'AbortError' || mine.gone) return;
      if (turn !== turns) {
        look.disabled = false;
        return;
      }
      answer.replaceChildren();
      why.hidden = false;
      why.replaceChildren(e.code === 'noChange' ? h('p', { class: 'hint', id: 'make-same', text: 'Tìm lại vẫn ra đúng cơ cấu đang có, nên không có gì để thay. Đổi đường mục tiêu hoặc giới hạn rồi tìm lại.' }) : e.code === 'would_lose_work' ? losing(e, { model: session.model, name: session.stored.name, beside }) : refused(e));
    }
    look.disabled = false;
  } });
  const typed = Object.keys(session.set).length > others.length;
  const mine = ask('Tổng hợp lại cơ cấu',
    h('p', { text: `Máy chủ tìm một cơ cấu ba cam trên một trục cho ${content(target)}${typed ? ', như đang gõ và chưa áp dụng' : ''}. Chưa ghi gì cho tới khi bạn bấm thay.` }),
    others.length > 0 && h('p', { class: 'hint caution' }, mark('caution'), h('span', { text: `Đang có thay đổi khác chưa áp dụng: ${others.slice(0, 3).map((p) => placeName(p, session.model)).join('; ')}. Áp dụng hoặc bỏ chúng trước, vì cả cơ cấu sẽ được thay.` })),
    within.node, h('div', { class: 'row end' }, look), why, answer);
}

/** The joints, points and regions that go with what is chosen. */
function held() {
  const none = { joints: new Set(), all: new Set() };
  const { facts } = motion;
  if (!facts || !chosen) return none;
  const [group, kind, id] = chosen.split('.');
  if (group === 'motion') {
    if (kind === 'driver') return { joints: new Set([facts.driver.joint]), all: new Set([facts.driver.joint]) };
    if (kind === 'joints') return { joints: new Set([id]), all: new Set([id]) };
    if (kind === 'probes') return { ...none, all: new Set([`probe ${id}`]) };
    return kind === 'contacts' ? { ...none, all: new Set([`contact ${id}`]) } : none;
  }
  if (chosen.startsWith('parameters.')) return none;
  const joints = new Set(reached(chosen, viewed()?.evaluation?.occurrences ?? []).flatMap((o) => jointsOf(facts, o.id).map((j) => j.id)));
  return { joints, all: joints };
}

/** Where the parts are, and what is written over them, at the pose that is shown. */
function posed(seen, scene) {
  const { pose, facts } = motion;
  const mine = motion.of?.contentHash === seen.contentHash;
  const at = mine && pose ? stand(pose) : new Map(scene.instances.map((i) => [i.name, i.matrix]));
  const across = Math.hypot(...(scene.bounds?.size ?? [10, 10, 10]));
  const { problems = [] } = (mine && motion.tried) || {};
  const names = session.model.motion ?? {};
  return {
    places: at,
    // At another angle than they are placed at, what they share is what was tried there.
    apart: mine && pose !== null && !motion.placed,
    problems,
    marks: [
      ...(mine && traced ? lines(seen, at) : []),
      ...(mine && marked ? marks(facts, at, across, { pose, chosen: held().all, named: (kind, id) => names[kind]?.[id]?.title ?? id }) : []),
    ],
  };
}

/** Both ways of the tool as lines, where the frame stands they were told in. */
function lines(seen, at) {
  const w = ways.get(seen);
  const m = w?.rows && at.get(w.frame);
  if (!m) return [];
  w.lines ??= spatial(w);
  return w.lines.map((l) => ({ kind: 'path', id: null, look: l.look, points: l.points.map((p) => along(m, p)) }));
}

/** Brings the way of the tool so near that it is seen, at the pose that is shown. */
function closer() {
  const seen = viewed();
  const w = ways.get(seen);
  const m = w?.rows && motion.pose && stand(motion.pose).get(w.frame);
  if (!m) return;
  if (section.axis) section.turn('');
  if (narrow.matches) drawer(null);
  const all = w.rows.map((r) => r.reached);
  const ends = [Math.min, Math.max].map((f) => [0, 1, 2].map((i) => all.reduce((v, p) => f(v, p[i]), all[0][i])));
  stage.near(along(m, ends[0].map((v, i) => (v + ends[1][i]) / 2)), 1.7 * Math.hypot(...ends[1].map((v, i) => v - ends[0][i])));
}

/** The pose is another, or more is known of it: shows it, and leaves all else as it is. */
function moved() {
  controls.draw(motionless(), ways.of && { ready: Boolean(ways.get(ways.of)?.rows) });
  figures.draw(session.model);
  way.mark();
  if (stage.shown && viewed()) picture(true);
  if (!motion.way && !motion.held && motion.exact) bench.remember();
}

/** Why a model that has joints shows no motion. */
function motionless() {
  if (!session.model.motion || mechanism()) return null;
  return session.fresh || session.seen.state === 'failed' ? 'Chưa xem được chuyển động: sửa các lỗi ở mục Khớp trước.' : null;
}
motion.addEventListener('change', () => session.stored && moved());

// The tree at the left.

/** Edits the place `path` as it is written. */
function written(path, title) {
  const now = at(session.model, path);
  const area = h('textarea', { class: 'written', id: 'json-text', rows: 14, spellcheck: 'false', 'aria-label': `JSON của ${title}` });
  area.value = JSON.stringify(now, null, 2);
  const reads = h('p', { class: 'mute', id: 'json-reads' });
  const why = h('p', { class: 'hint bad', role: 'alert', hidden: true });
  const tell = () => {
    try {
      const v = JSON.parse(area.value);
      why.hidden = true;
      reads.textContent = kept(`Đọc là: ${isFigure(v) ? figure(v, shapeOf(path) ?? '') : content(v)}`);
      return v;
    } catch (e) {
      reads.textContent = '';
      why.hidden = false;
      why.textContent = `Chưa phải JSON: ${e.message}`;
      return undefined;
    }
  };
  area.addEventListener('input', tell);
  const put = (v) => {
    close();
    session.put(path, v);
  };
  const known = path.endsWith('.value') && plain(now) === null ? session.evaluation?.values?.[path.split('.')[1]] : null;
  const { close } = ask(title,
    h('p', { text: 'Sửa rồi bấm Xem thử: kernel dựng bản mới để so, chưa ghi gì cho tới khi áp dụng.' }),
    area, reads, why,
    known && h('div', { class: 'choice' }, h('button', { type: 'button', class: 'plain', id: 'json-number', onclick: () => put(known.value), text: `Thay công thức bằng số ${amount(known.value, known.unit)}` }),
      h('span', { class: 'mute', text: 'Từ đó số này đứng yên, không tính theo tham số khác nữa.' })),
    h('div', { class: 'row end' }, h('button', { type: 'button', class: 'primary', id: 'json-put', text: 'Xem thử', onclick: () => {
      const v = tell();
      if (v !== undefined) put(v);
    } })));
  tell();
  area.focus();
  area.setSelectionRange(0, 0);
  area.scrollTop = 0;
}

const tree = new Tree($('inputs'), session, {
  choose: (key) => choose(key),
  hide: (names, off) => {
    for (const n of names) if (off) hidden.add(n);
    else hidden.delete(n);
    draw();
  },
  lock: safely((path, shut) => session.lock(path, shut)),
  json: written,
  enter: () => $('apply')?.click(),
});

function choose(key, from = 'tree') {
  if (from !== 'finding') struck = null;
  couple = null;
  // One that stands alone has its row where its place is told.
  const one = key?.startsWith('placed ') && placed().find((c) => `placed ${c.id}` === key);
  if (one && one.id === one.occurrence) key = `occurrences.${one.id}`;
  chosen = key;
  const [group, id] = (key ?? '').split('.');
  if (group === 'parts') tree.folds.set(`parts.${id}`, true);
  if (one) tree.folds.set(`occurrences.${one.occurrence}`, true);
  draw();
  if (from !== 'tree' && key) document.querySelector(`#inputs [data-choose="${CSS.escape(key)}"]`)?.closest('.piece, .node').scrollIntoView({ block: 'nearest' });
}

// The picture.

const placed = () => session.evaluation?.occurrences ?? [];
/** The parts that have no solid. */
const missing = () => (session.evaluation?.parts ?? []).filter((p) => p.status === 'failed').map((p) => p.title ?? p.id);

/** The two contents that can be flipped between, and which of them is shown; nothing where there is
 * one alone. */
function sides() {
  if (versus) return versus;
  const { seen, base, stored, fresh } = session;
  if (!fresh || !seen.proposal || base?.contentHash !== stored.contentHash) return null;
  return { names: ['Trước', 'Sau'], looks: [base, seen], at: before ? 0 : 1 };
}

/** Has the stored model looked at, once, where it is wanted beside a change and was not seen yet. */
let sought = null;
function seek() {
  const { contentHash } = session.stored;
  if (!session.fresh || !session.seen.proposal || session.base?.contentHash === contentHash || sought === contentHash) return;
  sought = contentHash;
  session.before().then(draw, () => {});
}

/** What the picture is of. */
function viewed() {
  const two = sides();
  if (two) return two.looks[two.at];
  return session.fresh || session.seen.state === 'waiting' ? session.seen : null;
}

/** The placed parts that what is chosen is, or is part of, or decides on. */
function reached(key, all) {
  if (!key) return [];
  if (key.startsWith('placed ')) return all.filter((o) => o.id === key.slice(7));
  const [group, id, one] = key.split('.');
  if (group === 'target') return all.filter((o) => [session.model.target?.tool && session.model.motion?.probes?.[session.model.target.tool]?.on].includes(o.id));
  if (group === 'motion') {
    const { motion: declared } = session.model;
    const mechanism = viewed()?.evaluation?.motion;
    const joint = (name) => mechanism?.joints.find((j) => j.id === name)?.between ?? [];
    const names = { ground: () => declared?.ground, driver: () => joint(declared?.driver?.joint), joints: () => joint(one), probes: () => [declared?.probes?.[one]?.on], contacts: () => declared?.contacts?.[one]?.between }[id]?.() ?? [];
    return all.filter((o) => names.includes(o.id));
  }
  if (group === 'parts') return all.filter((o) => o.part === id);
  if (group === 'occurrences') return all.filter((o) => o.occurrence === id);
  const ids = following(session.model, id);
  const { parts, occurrences } = session.model;
  return all.filter((o) => (parts[o.part] && uses(parts[o.part], ids)) || (occurrences[o.occurrence] && uses(occurrences[o.occurrence], ids)));
}

/** What a chosen thing is painted in, so that it stands out from the ground. */
const dark = matchMedia('(prefers-color-scheme: dark)');
const PICKED = { light: [0.04, 0.36, 0.68], dark: [0.3, 0.62, 0.96] };
/** Where placed parts share room, those at one place told together, with who takes it. Of many, or on
 * a small screen, only who is there most is named: the results name them all. */
function rooms(e, problems = e.problems) {
  const out = [];
  const far = 0.06 * Math.hypot(...(e.assembly?.size ?? [0]));
  for (const { code, details } of problems) {
    if (code !== 'interference' || !details?.room || hidden.has(details.a) || hidden.has(details.b)) continue;
    if (struck && (struck.a !== details.a || struck.b !== details.b)) continue;
    const [from, to] = details.room;
    const spot = from.map((v, i) => (v + to[i]) / 2);
    const same = out.find((x) => Math.hypot(...x.at.map((v, i) => v - spot[i])) < far);
    if (same) same.pairs.push([details.a, details.b]);
    else out.push({ at: spot, pairs: [[details.a, details.b]] });
  }
  return out.map(({ at: spot, pairs }) => {
    const names = [...new Set(pairs.flat())].sort((a, b) => count(pairs, b) - count(pairs, a));
    return { at: spot, up: 22, text: struck || (out.length < 4 && !narrow.matches) ? `${names[0]} – ${names.slice(1).join(', ')}` : names[0], bad: true };
  });
}
const count = (pairs, name) => pairs.filter((p) => p.includes(name)).length;

function picture(only = false) {
  const seen = viewed();
  const scene = sceneOf(seen);
  if (!scene?.instances.length) {
    if (stage.shown) stage.clear();
    $('whole').hidden = true;
    return;
  }
  const two = sides();
  scene.own ??= scene.bounds;
  // The eye stands still while it moves: it has all the room that the solved poses take.
  if (motion.of?.contentHash === seen.contentHash && motion.grid.length && scene.over !== motion.grid) {
    scene.over = motion.grid;
    const boxes = new Map(seen.evaluation.occurrences.map((o) => [o.id, boxOf(seen, o)]));
    scene.wide = around({ bounds: scene.own }, { bounds: swept(motion.grid, (id) => boxes.get(id)) });
  }
  const room = (x) => x && { bounds: x.wide ?? x.own ?? x.bounds };
  scene.bounds = two ? around(...two.looks.map(sceneOf).map(room)) : room(scene).bounds;
  const all = seen.evaluation.occurrences;
  const now = posed(seen, scene);
  const looked = couple?.pair ?? [];
  const mine = [...reached(chosen, all), ...all.filter((o) => looked.includes(o.id))].filter((o, k, list) => o.bboxMin && !hidden.has(o.id) && list.indexOf(o) === k);
  const top = (o) => {
    const [from, to] = boxOf(seen, o);
    const m = now.places.get(o.id);
    const corners = Array.from({ length: 8 }, (_, c) => along(m, [0, 1, 2].map((i) => ((c >> i) & 1 ? to : from)[i])));
    const reach = [0, 1, 2].map((i) => corners.map((c) => c[i]));
    return [(Math.min(...reach[0]) + Math.max(...reach[0])) / 2, (Math.min(...reach[1]) + Math.max(...reach[1])) / 2, Math.max(...reach[2])];
  };
  const measured = !now.apart && measure.pair?.contact === 'apart' && measure.of === seen.contentHash && measure.pair.span;
  const clashing = now.apart ? now.problems.filter((p) => p.code === 'interference').flatMap((p) => [p.details.a, p.details.b]) : [];
  const look = {
    hidden,
    ghost: clashing.length ? new Set([...thin, ...clashing]) : thin,
    clear: scene.clashes.length > 0 && !now.apart,
    chosen: null,
    places: now.places,
    marks: now.marks,
    rooms: now.apart ? now.problems.map((p) => p.details?.room).filter(Boolean) : [],
    tint: new Map(mine.map((o) => [o.id, PICKED[dark.matches ? 'dark' : 'light']])),
    cut: null,
    segment: measured ? { ends: measured, text: kept(`${show(measure.pair.gapMm)} mm`) } : null,
    spots: [
      ...(mine.length <= 12 && !chosen?.startsWith('parameters.') ? mine.map((o) => ({ at: top(o), up: 14, text: o.id, part: true })) : []),
      ...rooms(seen.evaluation, now.apart ? now.problems : undefined).slice(0, 8),
    ],
    lit: null,
    faded: !session.fresh && !two,
    pale: dark.matches ? [0.055, 0.078, 0.102] : null,
  };
  // Of a pose alone nothing is sent to the card anew.
  if (only && stage.shown?.scene === scene) return void stage.move(look);
  stage.show(scene, look);
  const box = seen.evaluation.assembly;
  $('whole').hidden = !box?.size;
  if (box?.size) $('whole').textContent = kept(`${motion.of ? 'Cụm ở vị trí đặt' : 'Cả cụm'}: X ${box.size.map((v) => show(v, 2)).join(' × Y ').replace(/ × Y ([^×]*)$/, ' × Z $1')} mm`);
}

/** The box round a placed part, in its own axes. */
const boxOf = (seen, o) => {
  const m = seen.evaluation.parts.find((p) => p.id === o.part)?.measures;
  return m ? [m.bboxMin, m.bboxMax] : null;
};

/** What can be done with the chosen thing on the picture. */
function handles() {
  const all = viewed()?.evaluation?.occurrences ?? [];
  const there = new Set((viewed()?.meshes?.parts ?? []).map((p) => p.part));
  const mine = chosen?.startsWith('parameters.') ? [] : reached(chosen, all).filter((o) => there.has(o.part)).map((o) => o.id);
  const names = all.filter((o) => there.has(o.part)).map((o) => o.id);
  const off = names.filter((n) => hidden.has(n));
  const box = $('picked');
  box.hidden = !mine.length && !off.length && !thin.size;
  const button = (id, text, run, pressed = null) => h('button', { type: 'button', class: 'plain small', id, 'aria-pressed': pressed === null ? null : String(pressed), onclick: () => {
    run();
    draw();
  }, text });
  const seeThrough = mine.length > 0 && mine.every((n) => thin.has(n));
  const alone = mine.length > 0 && names.every((n) => mine.includes(n) !== hidden.has(n));
  box.replaceChildren(...[
    mine.length > 0 && h('strong', { text: mine.length === 1 ? mine[0] : chosen.startsWith('motion.') ? mine.slice(0, 3).join(', ') : `${chosen.replace(/^(parts|occurrences)\./, '').split('.')[0]} ×${mine.length}` }),
    mine.length > 0 && button('alone', 'Chỉ hiện nó', () => {
      hidden.clear();
      if (!alone) for (const n of names) if (!mine.includes(n)) hidden.add(n);
    }, alone),
    mine.length > 0 && button('thin', 'Nhìn xuyên', () => {
      for (const n of mine) if (seeThrough) thin.delete(n);
      else thin.add(n);
    }, seeThrough),
    mine.length > 0 && !alone && button('hide', 'Ẩn', () => {
      for (const n of mine) hidden.add(n);
    }),
    (off.length > 0 || thin.size > 0) && button('show-all', off.length ? `Hiện tất cả (${off.length} đang ẩn)` : 'Hiện đặc lại', () => {
      hidden.clear();
      thin.clear();
    }),
  ].filter(Boolean));
}

const section = new Section({
  which: () => {
    const seen = viewed();
    const scene = sceneOf(seen);
    if (!scene?.instances.length) return null;
    const names = scene.instances.map((i) => i.name);
    const of = named(seen);
    const only = names.filter((n) => !hidden.has(n));
    return only.length ? { id: session.id, contentHash: seen.contentHash, of, only: only.length < names.length ? only : null, bounds: scene.own ?? scene.bounds, where: motion.of ? 'ở vị trí đặt, ' : '' } : null;
  },
  changed: () => session.stored && draw(),
  stale: () => session.refresh(),
});

// The results at the right.

/** Which two are measured, kept as it is while the rest is drawn anew. */
const measuring = (() => {
  const pick = (id, name) => h('select', { id, 'aria-label': name, onchange: () => {
    measure[id.slice(-1)] = $(id).value;
    Object.assign(measure, { pair: null, why: null });
    draw();
  } });
  const [a, b] = [pick('measure-a', 'Khối thứ nhất'), pick('measure-b', 'Khối thứ hai')];
  const run = h('button', { type: 'button', class: 'plain small', id: 'measure', text: 'Đo', onclick: async () => {
    const { seen } = session;
    try {
      const v = await models.evaluate(session.id, { proposal: seen.proposal?.id ?? null, measure: [[measure.a, measure.b]], lane: `${session.lane} measure` });
      if (session.seen.contentHash !== v.contentHash) return;
      Object.assign(measure, { of: v.contentHash, pair: v.measured[0], why: null });
    } catch (e) {
      Object.assign(measure, { pair: null, why: e.message });
    }
    draw();
  } });
  const answer = h('div', { id: 'measured', role: 'status' });
  const node = h('section', { class: 'group', id: 'measuring' }, h('h3', { text: 'Đo giữa hai khối' }), h('div', { class: 'row measure-row' }, a, b, run), answer);
  return (e) => {
    const names = e.occurrences.filter((o) => o.bboxMin).map((o) => o.id);
    const told = names.join(' ');
    if (node.told !== told) {
      node.told = told;
      for (const [field, k] of [[a, 'a'], [b, 'b']]) {
        field.replaceChildren(h('option', { value: '', text: 'Chọn khối' }), ...names.map((n) => h('option', { value: n, text: n })));
        if (!names.includes(measure[k])) measure[k] = '';
      }
    }
    a.value = measure.a;
    b.value = measure.b;
    run.disabled = !session.fresh || !measure.a || !measure.b || measure.a === measure.b;
    const known = measure.pair && measure.of === session.seen.contentHash;
    answer.replaceChildren(...(known ? [h('ul', { class: 'span-list' }, meeting(measure.pair))] : measure.why ? [h('p', { class: 'why', text: measure.why })] : []));
    return names.length > 1 ? node : null;
  };
})();

/** How the stored draft stands with a person's yes. */
function approvalSection() {
  const { approval: now, evaluation } = session.stored;
  const barred = evaluation.blocking > 0 && now.state !== 'approved';
  return h('section', { class: 'group', id: 'standing' }, h('h3', {}, 'Duyệt nội dung', standing(now)),
    h('p', { class: 'mute', text: barred ? `Chưa duyệt được: bản đã lưu còn ${evaluation.blocking} chỗ phải sửa.` : now.state === 'approved' ? 'Bản đã lưu đúng nội dung đã duyệt.' : WHY[now.reason] ?? '' }),
    session.dirty && h('p', { class: 'mute', text: 'Những gì đang gõ chưa áp dụng nên chưa nằm trong bản cần duyệt.' }),
    h('button', { type: 'button', class: 'plain small', id: 'review', onclick: () => approval.open('draft'), text: now.state === 'approved' ? 'Xem lại nội dung đã duyệt' : 'Xem nội dung để duyệt…' }));
}

function own(e) {
  if (!e.parts) return [approvalSection()];
  // The scan says first whether it still is of this content.
  const whole = motion.of && scan.draw();
  const { proposal } = session.seen;
  const near = e.pairs?.near ?? [];
  const rank = (p) => Math.round((p.sharedMm3 ? -p.sharedMm3 : p.gapMm ?? 0) * 1e6);
  const sorted = near.toSorted((a, b) => rank(a) - rank(b));
  const gone = e.parts.filter((p) => p.status === 'failed');
  const { assembly } = e;
  return [
    gone.length > 0 && h('section', { class: 'group', id: 'missing' }, h('h3', { text: 'Thiếu trên hình' }), h('ul', { class: 'span-list' }, ...gone.map((p) => meetingless(p)))),
    proposal?.difference && h('section', { class: 'group', id: 'difference' }, h('h3', { text: 'Thay đổi đang xem thử' }), differs(proposal.difference, session.model, ['Đang lưu', 'Xem thử'])),
    ways.of && way.draw(),
    motion.of && figures.draw(session.model),
    whole,
    demands(e),
    approvalSection(),
    h('section', { class: 'group', id: 'assembly' }, h('h3', { text: 'Cụm' }),
      h('p', { id: 'still', text: motion.of ? `Các số dưới đây là ở vị trí đặt${motion.home === null ? '' : `, trục dẫn ở ${turn(motion.home)}`}.` : session.model.motion ? 'Cụm có khai khớp. Các số dưới đây là ở vị trí đặt.' : 'Cụm tĩnh: chỉ có vị trí đặt, chưa kiểm chuyển động.' }),
      facts([
        assembly?.size && ['Kích thước', boxed(assembly.bboxMin, assembly.bboxMax)],
        ['Số khối', stood(e)],
        assembly && ['Tổng thể tích', volume(assembly.volumeMm3)],
      ])),
    e.pairs?.inAll > 0 && h('section', { class: 'group', id: 'pairs' }, h('h3', { text: motion.of ? 'Các khối gần nhau ở vị trí đặt' : 'Các khối gần nhau' }),
      near.length ? h('ul', { class: 'span-list' }, ...sorted.slice(0, 4).map(meeting)) : h('p', { class: 'mute', text: `Không cặp nào cách nhau dưới ${show(e.pairs.nearMeansMm)} mm.` }),
      sorted.length > 4 && h('details', { 'data-key': 'near' }, h('summary', { text: `${sorted.length - 4} cặp gần nhau khác` }), h('ul', { class: 'span-list' }, ...sorted.slice(4).map(meeting))),
      h('p', { class: 'mute', text: `Đã soát ${e.pairs.inAll} cặp. Liệt kê các cặp cách nhau tới ${show(e.pairs.nearMeansMm)} mm.` })),
    measuring(e),
    h('section', { class: 'group', id: 'parts-list' }, h('h3', { text: 'Bảng chi tiết' }), bill(e)),
  ];
}
const meetingless = (p) => h('li', { class: 'is-bad', 'data-part': p.id }, mark('rule'), h('span', {}, p.title ?? p.id, p.title && p.title !== p.id && h('small', { text: p.id })), h('span', { class: 'num', text: `thiếu ${p.quantity} khối` }));

/** The angles a finding names, each once, with what it says of them; only those the driver gets to. */
function turns(f) {
  if (!motion.of) return [];
  const [from, to] = motion.range;
  const { lastAngle, angle, at: seenAt, witness } = f.details ?? {};
  const all = [[lastAngle, ' (góc cuối còn tư thế)'], [witness, ''], [seenAt, ''], [angle, '']];
  return all.filter(([v], k) => typeof v === 'number' && v >= from && v <= to && all.findIndex(([x]) => x === v) === k);
}
/** The two parts a finding is about: those it names, or those its joint holds. */
function between({ code, details, object }) {
  if (code === 'path_off_target') return blame(ways.get(ways.of)?.proof ?? {})?.pair ?? null;
  if (details?.a && details.b) return [details.a, details.b];
  if (Array.isArray(details?.between)) return details.between;
  const id = details?.joint ?? (object?.kind === 'joint' ? object.id : details?.joints?.[0]?.joint);
  return motion.facts?.joints.find((j) => j.id === id)?.between ?? null;
}

/** What to do about the finding `f`, and where it is. */
const more = (f) => h('div', { class: 'remedy' },
  f.remedy && h('p', { text: `Cách sửa: ${f.remedy}` }),
  h('p', { class: 'mute' }, h('code', { text: f.path }), ' ', h('code', { text: f.code })),
  ...turns(f).map(([angle, name]) => h('button', { type: 'button', class: 'plain small', 'data-go': angle, 'data-key': `go ${f.code} ${f.elements.join(' ')} ${angle}`, onclick: () => visit(angle, between(f)), text: `Tới góc ${turn(angle)}${name}` })),
  rowOf(f, session.model) && h('button', { type: 'button', class: 'link', onclick: () => {
    if (narrow.matches) drawer('inputs');
    choose(rowOf(f, session.model), 'finding');
  }, text: 'Tới chỗ này trong mô hình' }));

function draw() {
  if (!session.stored) return;
  // What a fresh answer replaces is not looked at any longer than it stands.
  if (!session.fresh) before = false;
  if (versus && (versus.version !== session.version || session.dirty)) versus = null;
  const at = document.activeElement?.id;
  seek();
  milestones.bar(bench.bar());
  motion.follow(mechanism(), wanted?.id === session.id ? wanted.angle : null);
  if (motion.of) wanted = null;
  trace();
  bench.pending();
  controls.draw(motionless(), ways.of && { ready: Boolean(ways.get(ways.of)?.rows) });
  picture();
  bench.stageNote();
  tree.draw({ chosen, hidden });
  handles();
  section.draw();
  const button = $('open-approval');
  const { state } = session.stored.approval;
  if (button.dataset.state !== state) button.replaceChildren(standing(session.stored.approval));
  button.dataset.state = state;
  // Where the parts are placed nothing may be wrong, and on the way something was found.
  const against = (motion.of && scan.against()) || null;
  warned = Boolean(against);
  const said = (session.evaluation?.status === 'ready' && (against || way.against())) || outcome(session.evaluation);
  drawResults($('results'), session, finding, {
    choose: (key) => {
      finding = key;
      const f = session.evaluation?.findings.find((x) => `${x.code} ${x.elements.join(' ')} ${x.title}` === key);
      struck = f?.code === 'interference' ? f.details : null;
      if (f) choose(rowOf(f, session.model), 'finding');
      else draw();
    },
    more,
  }, said, own);
  bench.outcome(said[0]);
  if (at && document.activeElement === document.body) $(at)?.focus({ preventScroll: true });
  if (approval.of) approval.hear().catch(() => {});
}

session.addEventListener('change', draw);
stage.addEventListener('choose', (e) => {
  choose(e.detail ? `placed ${e.detail.instance}` : null, 'stage');
});
dark.addEventListener('change', draw);
stage.addEventListener('look', (e) => section.look(e.detail));
on('motion-near', closer);
on('open-approval', () => approval.open('draft'));
/** Opens the sheet the address asks for. It shows what there is to approve, and no more. */
const summoned = (a) => {
  const of = a.get('approve');
  if (of && a.get('project') === session.id) approval.open(of);
};
/** The pose an address asks for. */
const angled = (a) => {
  const angle = Number(a.get('angle') ?? NaN);
  return Number.isFinite(angle) ? { id: a.get('project'), angle } : null;
};
addEventListener('hashchange', safely(async (e) => {
  const a = address(e.newURL);
  const to = angled(a);
  if (to && to.id !== session.id) wanted = to;
  else if (to && motion.of) motion.rest(to.angle);
  if (a.get('project') && a.get('project') !== session.id) await bench.open(a.get('project'));
  summoned(a);
}));

try {
  await api.meta();
  const asked = address();
  wanted = angled(asked);
  await bench.use(await bench.first());
  summoned(asked);
  const live = new Live();
  live.addEventListener('news', (e) => safely((all) => bench.hear(all))(e.detail));
  live.addEventListener('lost', () => safely(() => session.refresh())());
  store.addEventListener('change', () => milestones.bar(bench.bar()));
} catch (e) {
  shut(e);
}
