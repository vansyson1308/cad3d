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
import { APPROVAL, WHY, bill, differs, meeting, rowOf, standing, stood, word } from './modelresults.js';
import { ModelSession } from './modelsession.js';
import { ModelStage, Section, around, sceneOf } from './modelstage.js';
import { content, figure, following, isFigure, placeName, places, plainly, uses } from './modeltext.js';
import { Tree, amount, boxed, facts, plain, volume } from './modeltree.js';
import { show } from './number.js';
import { picked } from './empty.js';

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
/** The two placed parts whose distance is asked for, and the answer. */
const measure = { a: '', b: '', of: null, pair: null, why: null };

const shapeOf = (path) => {
  if (/^parameters\.[^.]+\.value$/.test(path)) return { length: 'mm', angle: 'deg' }[session.model.parameters[path.split('.')[1]]?.kind] ?? '1';
  return null;
};
/** What stands at a place, with the unit it has there. */
const said = (v) => kept(content(v));

/** Asks for a model as it is written: the project made of it, or nothing. */
function pasted() {
  return new Promise((done) => {
    const name = h('input', { type: 'text', maxlength: 80, value: 'Thiết kế mới', id: 'new-name', 'aria-label': 'Tên dự án' });
    const area = h('textarea', { class: 'written', id: 'new-model', rows: 14, spellcheck: 'false', 'aria-label': 'Mô hình JSON', placeholder: '{ "schema": "hsa.parametric-model/v1", … }' });
    const why = h('p', { class: 'hint bad', role: 'alert', hidden: true });
    const make = writes(h('button', { type: 'button', class: 'primary', id: 'new-make', text: 'Tạo dự án', onclick: async () => {
      make.disabled = true;
      why.hidden = true;
      try {
        const whole = JSON.parse(area.value);
        done(await making(models.list, () => models.create(name.value, whole)));
        mine.close();
      } catch (e) {
        why.hidden = false;
        why.textContent = e instanceof SyntaxError ? `Chưa phải JSON: ${e.message}` : e.message;
      }
      make.disabled = false;
    } }));
    const mine = ask('Dự án từ mô hình JSON',
      h('label', { class: 'label', for: 'new-name', text: 'Tên dự án' }), h('span', { class: 'box' }, name),
      h('div', { class: 'row' }, h('label', { for: 'new-model', text: 'Mô hình, dán vào đây' }), h('button', { type: 'button', class: 'link', id: 'new-least', text: 'Điền khung nhỏ nhất', onclick: () => {
        area.value = JSON.stringify(LEAST, null, 2);
      } })),
      area, why, h('div', { class: 'row end' }, make));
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
      'Hoặc mở một tệp đã lưu, hay dán một mô hình JSON.',
    ],
    choices: [
      { id: 'begin-file', text: 'Mở tệp…', main: true, make: () => picked().then((text) => making(models.list, () => session.routes.import(text))) },
      { id: 'begin-paste', text: 'Dán mô hình JSON…', make: pasted },
    ],
  },
  turn: () => {
    chosen = null;
    finding = null;
    struck = null;
    versus = null;
    before = false;
    hidden.clear();
    thin.clear();
    session.base = null;
    Object.assign(measure, { a: '', b: '', of: null, pair: null, why: null });
    section.turn('');
  },
  remember: () => (approval.of ? { approve: approval.of } : {}),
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
  const [group, id] = key.split('.');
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
function rooms(e) {
  const out = [];
  const far = 0.06 * Math.hypot(...(e.assembly?.size ?? [0]));
  for (const { code, details } of e.problems) {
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

function picture() {
  const seen = viewed();
  const scene = sceneOf(seen);
  if (!scene?.instances.length) {
    if (stage.shown) stage.clear();
    $('whole').hidden = true;
    return;
  }
  const two = sides();
  scene.own ??= scene.bounds;
  scene.bounds = two ? around(...two.looks.map(sceneOf).map((x) => x && { bounds: x.own ?? x.bounds })) : scene.own;
  const all = seen.evaluation.occurrences;
  const mine = reached(chosen, all).filter((o) => o.bboxMin && !hidden.has(o.id));
  const top = (o) => [(o.bboxMin[0] + o.bboxMax[0]) / 2, (o.bboxMin[1] + o.bboxMax[1]) / 2, o.bboxMax[2]];
  const measured = measure.pair?.contact === 'apart' && measure.of === seen.contentHash && measure.pair.span;
  stage.show(scene, {
    hidden,
    ghost: thin,
    clear: scene.clashes.length > 0,
    chosen: null,
    tint: new Map(mine.map((o) => [o.id, PICKED[dark.matches ? 'dark' : 'light']])),
    cut: null,
    segment: measured ? { ends: measured, text: kept(`${show(measure.pair.gapMm)} mm`) } : null,
    spots: [
      ...(mine.length <= 12 && !chosen?.startsWith('parameters.') ? mine.map((o) => ({ at: top(o), up: 14, text: o.id })) : []),
      ...rooms(seen.evaluation).slice(0, 8),
    ],
    lit: null,
    faded: !session.fresh && !two,
    pale: dark.matches ? [0.055, 0.078, 0.102] : null,
  });
  const box = seen.evaluation.assembly;
  $('whole').hidden = !box?.size;
  if (box?.size) $('whole').textContent = kept(`Cả cụm: X ${box.size.map((v) => show(v, 2)).join(' × Y ').replace(/ × Y ([^×]*)$/, ' × Z $1')} mm`);
}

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
    mine.length > 0 && h('strong', { text: mine.length === 1 ? mine[0] : `${chosen.replace(/^(parts|occurrences)\./, '').split('.')[0]} ×${mine.length}` }),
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
    const of = versus ? (seen.of === 'draft' ? {} : { revision: seen.of }) : seen.proposal ? { proposal: seen.proposal.id } : {};
    const only = names.filter((n) => !hidden.has(n));
    return only.length ? { id: session.id, contentHash: seen.contentHash, of, only: only.length < names.length ? only : null, bounds: scene.own ?? scene.bounds } : null;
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
  const { proposal } = session.seen;
  const near = e.pairs?.near ?? [];
  const rank = (p) => Math.round((p.sharedMm3 ? -p.sharedMm3 : p.gapMm ?? 0) * 1e6);
  const sorted = near.toSorted((a, b) => rank(a) - rank(b));
  const gone = e.parts.filter((p) => p.status === 'failed');
  const { assembly } = e;
  return [
    gone.length > 0 && h('section', { class: 'group', id: 'missing' }, h('h3', { text: 'Thiếu trên hình' }), h('ul', { class: 'span-list' }, ...gone.map((p) => meetingless(p)))),
    proposal?.difference && h('section', { class: 'group', id: 'difference' }, h('h3', { text: 'Thay đổi đang xem thử' }), differs(proposal.difference, session.model, ['Đang lưu', 'Xem thử'])),
    approvalSection(),
    h('section', { class: 'group', id: 'assembly' }, h('h3', { text: 'Cụm' }),
      h('p', { id: 'still', text: 'Cụm tĩnh: chỉ có vị trí đặt, chưa kiểm chuyển động.' }),
      facts([
        assembly?.size && ['Kích thước', boxed(assembly.bboxMin, assembly.bboxMax)],
        ['Số khối', stood(e)],
        assembly && ['Tổng thể tích', volume(assembly.volumeMm3)],
      ])),
    e.pairs?.inAll > 0 && h('section', { class: 'group', id: 'pairs' }, h('h3', { text: 'Các khối gần nhau' }),
      near.length ? h('ul', { class: 'span-list' }, ...sorted.slice(0, 4).map(meeting)) : h('p', { class: 'mute', text: `Không cặp nào cách nhau dưới ${show(e.pairs.nearMeansMm)} mm.` }),
      sorted.length > 4 && h('details', { 'data-key': 'near' }, h('summary', { text: `${sorted.length - 4} cặp gần nhau khác` }), h('ul', { class: 'span-list' }, ...sorted.slice(4).map(meeting))),
      h('p', { class: 'mute', text: `Đã soát ${e.pairs.inAll} cặp. Liệt kê các cặp cách nhau tới ${show(e.pairs.nearMeansMm)} mm.` })),
    measuring(e),
    h('section', { class: 'group', id: 'parts-list' }, h('h3', { text: 'Bảng chi tiết' }), bill(e)),
  ];
}
const meetingless = (p) => h('li', { class: 'is-bad', 'data-part': p.id }, mark('rule'), h('span', {}, p.title ?? p.id, p.title && p.title !== p.id && h('small', { text: p.id })), h('span', { class: 'num', text: `thiếu ${p.quantity} khối` }));

/** What to do about the finding `f`, and where it is. */
const more = (f) => h('div', { class: 'remedy' },
  f.remedy && h('p', { text: `Cách sửa: ${f.remedy}` }),
  h('p', { class: 'mute' }, h('code', { text: f.path }), ' ', h('code', { text: f.code })),
  rowOf(f) && h('button', { type: 'button', class: 'link', onclick: () => {
    if (narrow.matches) drawer('inputs');
    choose(rowOf(f), 'finding');
  }, text: 'Tới chỗ này trong mô hình' }));

function draw() {
  if (!session.stored) return;
  // What a fresh answer replaces is not looked at any longer than it stands.
  if (!session.fresh) before = false;
  if (versus && (versus.version !== session.version || session.dirty)) versus = null;
  const at = document.activeElement?.id;
  seek();
  milestones.bar(bench.bar());
  bench.pending();
  picture();
  bench.stageNote();
  tree.draw({ chosen, hidden });
  handles();
  section.draw();
  const button = $('open-approval');
  const { state } = session.stored.approval;
  if (button.dataset.state !== state) button.replaceChildren(standing(session.stored.approval));
  button.dataset.state = state;
  const said = word(session.evaluation?.status);
  drawResults($('results'), session, finding, {
    choose: (key) => {
      finding = key;
      const f = session.evaluation?.findings.find((x) => `${x.code} ${x.elements.join(' ')} ${x.title}` === key);
      struck = f?.code === 'interference' ? f.details : null;
      if (f) choose(rowOf(f), 'finding');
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
on('open-approval', () => approval.open('draft'));
/** Opens the sheet the address asks for. It shows what there is to approve, and no more. */
const summoned = (a) => {
  const of = a.get('approve');
  if (of && a.get('project') === session.id) approval.open(of);
};
addEventListener('hashchange', safely(async (e) => {
  const a = address(e.newURL);
  if (a.get('project') && a.get('project') !== session.id) await bench.open(a.get('project'));
  summoned(a);
}));

try {
  await api.meta();
  const wanted = address();
  await bench.use(await bench.first());
  summoned(wanted);
  const live = new Live();
  live.addEventListener('news', (e) => safely((all) => bench.hear(all))(e.detail));
  live.addEventListener('lost', () => safely(() => session.refresh())());
  store.addEventListener('change', () => milestones.bar(bench.bar()));
} catch (e) {
  shut(e);
}
