// Puts the page together: one session, two views of it, the panels round them.

import { api } from './api.js';
import { $, download, h, icon, who } from './dom.js';
import { MOST, begin, picked } from './empty.js';
import { packed } from './handover.js';
import { line, making, writes } from './line.js';
import { Live } from './live.js';
import {
  Inputs,
  apart,
  approving,
  askName,
  confirmApply,
  drawBrief,
  drawResults,
  drawSave,
  drawTable,
  exporting,
  milestones,
  projects,
} from './panels.js';
import { Plan } from './plan.js';
import { Session } from './session.js';
import { Solid } from './solid.js';
import { approvalPage } from './standing.js';

const LAST = 'plate-studio.last';
const session = new Session();
let meta;
let inputs;
let solid = null;
let mode = '2d';
let ghost = true;

const plan = new Plan($('plan'));

// Small things.

/** Says `text`, with one thing to do about it where `more` gives one: that stays until it is shut. */
function notice(text, bad = false, more = null) {
  const box = $('notice');
  clearTimeout(notice.timer);
  box.hidden = false;
  box.className = `notice${bad ? ' is-bad' : ''}`;
  const act = more && h('button', { type: 'button', class: 'link', onclick: () => ((box.hidden = true), more.run()), text: more.text });
  box.replaceChildren(h('span', { text }), ...(act ? [act] : []), h('button', { type: 'button', class: 'square', onclick: () => (box.hidden = true) }, icon('close'), h('span', { class: 'sr', text: 'Đóng thông báo' })));
  if (!bad && !more) notice.timer = setTimeout(() => (box.hidden = true), 8000);
}

const dialog = $('dialog');
const close = () => dialog.close();
function ask(nodes) {
  dialog.replaceChildren(...nodes);
  dialog.setAttribute('aria-labelledby', 'dialog-title');
  if (!dialog.open) dialog.showModal();
  (dialog.querySelector('[autofocus]') ?? dialog.querySelector('.dialog-body button, .dialog-body input'))?.focus();
}
dialog.addEventListener('click', (e) => {
  if (e.target === dialog) close();
});

// On a narrow screen the panels are drawers over the foot of the drawing.

const narrow = matchMedia('(max-width: 1099px)');
function drawer(name) {
  for (const b of document.querySelectorAll('.tabs button')) {
    const on = b.dataset.panel === name;
    b.setAttribute('aria-expanded', String(on));
    $(b.dataset.panel).classList.toggle('open', on);
  }
  document.body.dataset.drawer = name ?? '';
  if (name) $(name).scrollTop = 0;
}
const opened = () => document.body.dataset.drawer || null;

function field(path) {
  if (narrow.matches) drawer('inputs');
  inputs.focus(path);
}

// Downloads.

const report = async () => {
  const f = await api.report(session.id, session.draft);
  download(f.blob, f.name);
  notice(`Đã tải ${f.name}. Báo cáo này chỉ để trao đổi, không kèm tệp chế tạo.`);
};
const projectFile = async () => {
  session.commit();
  const f = await api.projectFile(session.id, session.draft);
  download(f.blob, f.name);
  notice(`Đã tải ${f.name}.`);
};
const pack = async (r) => {
  const f = await session.exportPackage(r);
  download(f.blob, f.name);
  if (dialog.open) close();
  const [text, open] = packed(f, r, notice);
  notice(`${text}${f.noted ? '' : ' Chưa ghi được lần xuất này vào dự án.'}`, false, open);
};
const safely = (work) => async (...args) => {
  try {
    await work(...args);
  } catch (e) {
    notice(e.message, true);
  }
};

// Projects.

async function use(answer) {
  try {
    localStorage.setItem(LAST, answer.id);
  } catch {
    // Without storage the page opens the newest project instead.
  }
  history.replaceState(null, '', `#${answer.id}`);
  session.load(answer);
  line.reads = (lost) => session.reread(lost);
  // Another project may be there where the one before is gone.
  if (line.state === 'gone') line.check();
  if (dialog.open) close();
}

/** Leaves the open project only once its draft is on disk. */
async function leave() {
  session.commit();
  if (session.id && session.unsaved) await session.flush();
}

const projectActs = {
  open: async (id) => {
    if (id === session.id) return close();
    await leave();
    return use(await api.open(id));
  },
  create: async (kind) => {
    await leave();
    await use(await making(api.list, () => api.create(kind)));
  },
  import: async (file) => {
    if (file.size > MOST) throw new Error('Tệp quá lớn để là một dự án.');
    await leave();
    const text = await file.text();
    const a = await making(api.list, () => api.import(text));
    await use(a);
    notice(`Đã mở “${a.project.name}” thành dự án riêng, ${a.project.revisions.length} mốc.`);
  },
  duplicate: async () => {
    await leave();
    await use(await making(api.list, () => api.duplicate(session.id)));
    notice(`Đang làm trên bản nhân: ${session.project.name}.`);
  },
  rename: () =>
    ask(
      askName({
        title: 'Đổi tên dự án',
        label: 'Tên dự án',
        value: session.project.name,
        button: 'Đổi tên',
        close,
        done: async (name) => {
          await session.rename(name);
          close();
        },
      }),
    ),
};
const openProjects = safely(async () => ask(projects(await api.list(), session, meta, close, projectActs)));

// Approval, milestones and packages.

/** Goes to the page where a person approves the draft, or the milestone `r`, once all is on disk. */
const toApproval = async (r = null) => {
  await leave();
  location.href = approvalPage(session.id, r?.id);
};
/** The yes comes first, on a page of its own. Nothing can be kept or exported without it. */
const askApproval = (r = null) => ask(approving(session, r, close, () => toApproval(r)));

function keep(then) {
  session.commit();
  if (!session.approved) return askApproval();
  const next = `R${session.project.revisions.length + 1}`;
  const bad = !session.passes;
  const seen = session.request;
  ask(
    askName({
      title: `Lưu mốc ${next}`,
      label: 'Tên mốc',
      value: '',
      button: then ? 'Lưu rồi xuất' : 'Lưu mốc',
      hint: bad ? 'Bản này chưa đạt quy tắc. Vẫn lưu được làm mốc, nhưng không xuất được bộ gửi xưởng.' : 'Đặt tên để một tuần sau vẫn nhận ra, ví dụ “B xoay 90°, chờ khách xác nhận”.',
      close,
      done: async (name) => {
        if (session.request !== seen) throw new Error('Bản nháp vừa được sửa ở nơi khác. Đóng hộp này và xem lại trước khi lưu mốc.');
        await session.saveRevision(name);
        close();
        const r = session.project.revisions.at(-1);
        if (then) await safely(pack)(r);
        else notice(`Đã lưu mốc ${r.id} “${r.name}”.`);
      },
    }),
  );
  return undefined;
}
const openExport = () => {
  session.commit();
  ask(exporting(session, meta, close, { pack, report, file: projectFile, keep: () => keep(true), approve: toApproval }));
};
const openMilestones = safely(async () => {
  session.commit();
  // The list of who changed what grows with every write, this page's own among them.
  const log = await api.open(session.id).then((a) => a.log, () => []);
  ask(
    milestones(session, log, close, {
      compare: (r) => {
        session.setBaseline(r.id);
        close();
      },
      goFrom: (r) => {
        session.goFrom(r);
        close();
        notice(`Bản nháp giờ là số liệu của ${r.id}. Mốc ${r.id} giữ nguyên, có thể hoàn tác.`);
      },
      pack: safely(pack),
      approve: safely(toApproval),
    }),
  );
});

// Work here and work elsewhere on the same project, where one would undo the other.

const copyMine = async () => {
  session.commit();
  const from = session.project.name;
  await use(await making(api.list, () => api.duplicate(session.id, session.draft)));
  notice(`Bản đang sửa giờ là dự án riêng “${session.project.name}”. “${from}” giữ bản mới nhất.`);
};
const reopen = async () => use(await api.open(session.id));
const openApart = async () => {
  session.commit();
  const review = ({ spec, locks }) => api.evaluate({ requestId: 0, spec, locks, baseline: null }).then((a) => a.evaluation, () => null);
  const reviews = await Promise.all([session.draft, session.theirs.project.draft].map(review));
  if (!session.theirs) return;
  ask(
    apart(session, reviews, close, {
      copyMine,
      reopen,
      putOnTop: () => {
        session.putOnTop();
        close();
        notice('Bản ở trang này đã lên trên. Hoàn tác là về lại bản của nơi khác.');
      },
    }),
  );
};

// What the panels may ask for.

const acts = {
  field,
  results: () => drawer('results'),
  approve: safely(toApproval),
  again: () => session.changed(),
  trial: () => {
    session.change('Bước X B', (d) => {
      d.spec.b.pitchX = 66;
    });
    inputs.show();
  },
  plate: (hint) => {
    session.change('Kích thước phôi', (d) => {
      d.spec.plate.width = hint.width;
      d.spec.plate.height = hint.height;
    });
    inputs.show();
  },
  preview: (c) => {
    if (c) {
      look('2d');
      if (narrow.matches) drawer(null);
    }
    session.show(c);
  },
  apply: (c) => {
    const seen = session.request;
    ask(
      confirmApply(c, session.draft.baseline, close, () => {
        close();
        // It was worked out for the figures as they were.
        if (session.request !== seen) return notice('Bản nháp vừa được sửa ở nơi khác. Xem lại các phương án trước khi áp dụng.', true);
        session.apply(c);
        $('results').scrollTop = 0;
        return undefined;
      }),
    );
  },
  // While the line is down this looks whether it is up again, and what is there now, before anything.
  retry: async () => {
    if (!line.held || (await line.check())) await session.flush().catch(() => {});
  },
  rescue: safely(projectFile),
  reopen: safely(reopen),
  copyMine: safely(copyMine),
  compare: safely(openApart),
};

// What is changed elsewhere shows here at once, unless there is work here that it would undo.

const live = new Live();
async function hear(changes) {
  const about = changes.filter((c) => c.kind === 'project');
  const own = about.findLast((c) => c.id === session.id && c.version > session.version);
  if (own) {
    const met = await session.refresh();
    if (met === 'taken') notice(`${who(own.by)}: ${own.what}.${own.by.startsWith('mcp:') ? ' Có thể hoàn tác.' : ''}`);
    else if (met === 'kept') notice(`${who(own.by)}: ${own.what}.`);
    return;
  }
  const other = about.findLast((c) => c.id !== session.id && c.by.startsWith('mcp:'));
  if (other) notice(`${who(other.by)} ở dự án “${other.name}”: ${other.what}.`, false, { text: 'Mở', run: safely(() => projectActs.open(other.id)) });
}
live.addEventListener('news', (e) => session.id && safely(hear)(e.detail));
live.addEventListener('lost', safely(async () => {
  if (session.id) await session.refresh();
  // It may be another program that answers now, with a folder of its own for packages.
  meta = await api.meta();
}));
// Closing the page would lose what only it has.
addEventListener('beforeunload', (e) => {
  if ((session.theirs && session.dirty) || (session.unsaved && (session.waits || line.held))) e.preventDefault();
});

// The drawing.

/** The last review the drawing can show: of the draft, or of the last draft with usable figures. */
let drawn = null;

function views() {
  const e = session.evaluation;
  if (session.fresh && e?.inputOk) {
    drawn = { id: session.id, spec: structuredClone(session.draft.spec), holes: e.holes, evaluation: e };
  }
  if (!drawn || drawn.id !== session.id) return;
  const chosen = session.selected ? session.finding(session.selected) : null;
  const d = drawn.evaluation.diff;
  const what = {
    ...drawn,
    preview: session.preview,
    findings: drawn.evaluation.findings,
    chosen: session.preview ? null : chosen,
    pointed: session.pointed,
  };
  // In a preview the older plate is the draft itself.
  what.ghost = session.preview
    ? { plate: drawn.spec.plate, holes: drawn.holes }
    : ghost && d
      ? { plate: d.basePlate, holes: d.baseHoles }
      : null;
  plan.show(what);
  drawTable($('table'), session, what);
  drawSolid(chosen);
}

/** The solid of the draft, or the last one there was, marked as such. */
function drawSolid(chosen) {
  if (mode !== '3d' || !solid) return;
  const now = session.solid.state === 'ok' ? session.solid : null;
  const built = now ?? session.lastSolid;
  if (!built) {
    solid.clear();
    return;
  }
  const holes = built.solid.measured.holes
    .map((m, i) => ({ id: m.id ?? `?${i}`, cluster: m.id?.[0] ?? 'A', x: m.x, y: m.y, d: m.d }));
  const f = now ? chosen : null;
  const faulty = f !== null && ['geometry', 'rule'].includes(f.severity);
  const max = built.solid.measured.bboxMax;
  const min = built.solid.measured.bboxMin;
  solid.show({
    built,
    spec: { plate: { width: max[0] - min[0], height: max[1] - min[1], thickness: max[2] - min[2] } },
    holes,
    pointed: session.pointed,
    faulty,
    segment: f?.segment ? { ends: f.segment, text: f.shown.value } : null,
    faded: !now,
  });
}

function look(to) {
  mode = to;
  if (to === '3d' && !solid) {
    solid = new Solid($('solid'));
    solid.addEventListener('choose', (e) => session.select(e.detail));
    solid.addEventListener('state', stageNote);
  }
  $('plan').hidden = to !== '2d';
  $('solid').hidden = to !== '3d';
  $('to-2d').setAttribute('aria-pressed', String(to === '2d'));
  $('to-3d').setAttribute('aria-pressed', String(to === '3d'));
  $('looks').hidden = to !== '3d';
  if (to === '3d' && session.preview) session.show(null);
  views();
  stageNote();
  tools();
}

/** What the picture is, wherever it is not simply the draft as it stands. */
function stageNote() {
  const box = $('stage-note');
  const { solid: s, lastSolid, evaluation: e, fresh } = session;
  let text = null;
  let bad = false;
  let blank = false;
  if (mode === '3d') {
    if (solid?.error) {
      text = `Không xem được 3D: ${solid.error} Mặt bằng 2D, soát lỗi và xuất hồ sơ vẫn dùng bình thường.`;
      bad = true;
      blank = true;
    } else if (s.state !== 'ok') {
      const why = {
        waiting: 'Đang soát thay đổi.',
        building: 'Kernel đang dựng bản mới.',
        none: 'Bố trí lỗ hiện tại không dựng thành khối được.',
        failed: `Không dựng được khối: ${s.message}`,
      }[s.state];
      bad = s.state === 'none' || s.state === 'failed';
      blank = !lastSolid;
      text = lastSolid ? `${why} Hình dưới là khối hợp lệ gần nhất, không phải bản đang sửa.` : `${why}${bad ? ' Xem lỗi ở mặt bằng 2D.' : ''}`;
    }
  } else if (fresh && e && !e.inputOk) {
    text = 'Có số chưa dùng được. Hình dưới là bản đọc được gần nhất.';
    bad = true;
  }
  box.hidden = text === null;
  box.className = `stage-note${bad ? ' is-bad' : ''}${blank ? ' is-blank' : ''}`;
  box.replaceChildren(...(text ? [h('span', { text }), mode === '3d' && bad && h('button', { type: 'button', class: 'plain small', onclick: () => look('2d'), text: 'Về mặt bằng 2D' })].filter(Boolean) : []));
}

function previewBar() {
  const box = $('preview-bar');
  const c = session.preview;
  box.hidden = !c;
  if (!c) return;
  const t = c.tightest;
  box.replaceChildren(
    h('div', {}, h('strong', { text: `Xem trước: ${c.label}` }), h('span', { text: `Bản nháp chưa đổi. Chỗ sát nhất còn ${t.shown} mm.${c.changes.some((x) => x.path === 'b.rotation') ? ' Cần hỏi khách về hướng thiết bị B.' : ''}` })),
    h('div', { class: 'row' }, h('button', { type: 'button', class: 'plain', onclick: () => acts.preview(null), text: 'Thoát' }), h('button', { type: 'button', class: 'primary', onclick: () => acts.apply(c), text: 'Áp dụng…' })),
  );
}

function tools() {
  const base = session.draft?.baseline;
  $('ghost-toggle').hidden = mode !== '2d' || !base || Boolean(session.preview);
  $('ghost-label').textContent = `${base ?? ''} nét đứt`;
}

// The bar.

function bar() {
  const { project, draft, steps, redo, savedAs } = session;
  $('project-name').textContent = project.name;
  document.title = `${project.name} | Plate Studio`;
  $('draft-of').textContent = savedAs ? `Đang ở ${savedAs.id}` : draft.parent ? `Nháp từ ${draft.parent}` : 'Bản nháp';
  $('undo').disabled = steps.length === 0;
  $('redo').disabled = redo.length === 0;
  $('undo').title = steps.length ? `Hoàn tác: ${steps.at(-1).label} (Ctrl+Z)` : 'Không có gì để hoàn tác';
  $('redo').title = redo.length ? `Làm lại: ${redo.at(-1).label} (Ctrl+Shift+Z)` : 'Không có gì để làm lại';
  const block = session.exportBlock;
  const next = block !== null && session.passes && session.solid.state === 'ok';
  $('export').classList.toggle('is-shut', block !== null && !next);
  $('export').classList.toggle('is-next', next);
  $('export-state').textContent = block ?? `${savedAs.id} sẵn sàng`;
  $('keep').disabled = Boolean(savedAs) || !session.fresh;
  $('keep').title = savedAs ? `Bản này đã lưu là ${savedAs.id}` : '';
  const n = session.evaluation?.findings.filter((f) => ['input', 'geometry', 'rule'].includes(f.severity)).length ?? 0;
  $('results-tab').textContent = n ? `Kết quả • ${n} lỗi` : 'Kết quả';
}

let said = '';
function speak() {
  if (!session.fresh) return;
  const { lead, question } = session.evaluation.headline;
  const text = [lead, question].filter(Boolean).join(' ');
  if (text !== said) $('live').textContent = said = text;
}

function redraw(kind) {
  if (kind === 'fields') {
    inputs.show();
    if (!session.fresh && session.id !== drawn?.id) drawn = null;
  }
  if (kind !== 'save') {
    drawResults($('results'), session, meta, acts);
    drawBrief($('brief'), session, acts);
    if (kind === 'review' || kind === 'inputs' || kind === 'fields') inputs.why();
    views();
    stageNote();
    previewBar();
    tools();
    speak();
  }
  drawSave($('save'), session, acts);
  bar();
}

// Changes that come together are drawn once.
let due = null;
session.addEventListener('change', (e) => {
  const kind = e.detail;
  if (kind === 'fields') inputs.show();
  if (due) {
    due.add(kind);
    return;
  }
  due = new Set([kind]);
  queueMicrotask(paint);
});

/** Draws what has changed, once, unless a button is being pressed. */
function paint() {
  if (!due || pressing) return;
  const kinds = due;
  due = null;
  const first = ['fields', 'review', 'inputs'].find((k) => kinds.has(k));
  redraw(first ?? ([...kinds].every((k) => k === 'save') ? 'save' : [...kinds].at(-1)));
}

// Pressing a button ends the typing in a field, which draws the page again. Were that done between
// the press and the release, the button pressed would be gone and its click with it.
let pressing = false;
const released = () => {
  pressing = false;
  paint();
};
addEventListener('mousedown', (e) => {
  pressing = e.target.closest?.('button, a, label, select, summary') !== null;
}, true);
// The click comes right after the release and has done its work by the time it gets here. A press
// let go elsewhere gives no click.
addEventListener('click', released);
addEventListener('mouseup', () => setTimeout(released), true);

plan.addEventListener('choose', (e) => {
  session.select(e.detail === session.selected ? null : e.detail);
});
plan.addEventListener('field', (e) => field(e.detail));
function hover(id) {
  if (plan.hover === id) return;
  plan.hover = id;
  plan.draw();
  for (const r of $('table').querySelectorAll('tr[data-hole]')) r.classList.toggle('hover', r.dataset.hole === id);
}
plan.addEventListener('hover', (e) => hover(e.detail));
$('table').addEventListener('pointerover', (e) => hover(e.target.closest('tr[data-hole]')?.dataset.hole ?? null));
$('table').addEventListener('pointerleave', () => hover(null));

for (const [id, name] of [['undo', 'undo'], ['redo', 'redo'], ['zoom-in', 'plus'], ['zoom-out', 'minus'], ['fit', 'fit']]) $(id).prepend(icon(name));
$('open-projects').append(icon('down'));
$('open-milestones').append(icon('down'));
for (const [panel, name] of [['inputs', 'inputs'], ['results', 'list'], ['table', 'table']]) document.querySelector(`.tabs [data-panel="${panel}"]`).prepend(icon(name));

const on = (id, run) => $(id).addEventListener('click', run);
for (const id of ['keep', 'export']) writes($(id));
on('open-projects', openProjects);
on('open-milestones', openMilestones);
on('undo', () => session.back());
on('redo', () => session.forward());
on('keep', () => keep(false));
on('export', openExport);
on('to-2d', () => look('2d'));
on('to-3d', () => look('3d'));
on('fit', () => (mode === '2d' ? plan.fit() : solid.fit()));
on('zoom-in', () => (mode === '2d' ? plan.zoom(1.3) : solid.zoom(1.3)));
on('zoom-out', () => (mode === '2d' ? plan.zoom(1 / 1.3) : solid.zoom(1 / 1.3)));
on('look-top', () => solid.look('top'));
on('look-iso', () => solid.look('iso'));
$('ghost').addEventListener('change', (e) => {
  ghost = e.target.checked;
  views();
});
document.querySelector('.tabs').addEventListener('click', (e) => {
  const name = e.target.closest('button')?.dataset.panel;
  if (name) drawer(opened() === name ? null : name);
});
document.addEventListener('click', (e) => {
  const name = e.target.closest?.('[data-close]')?.dataset.close;
  if (!name) return;
  drawer(null);
  document.querySelector(`.tabs [data-panel="${name}"]`).focus();
});
// Choosing in a drawer shows the choice on the drawing behind it.
narrow.addEventListener('change', () => drawer(null));

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !dialog.open && opened()) {
    const name = opened();
    drawer(null);
    document.querySelector(`.tabs [data-panel="${name}"]`).focus();
    return;
  }
  if (!(e.ctrlKey || e.metaKey) || dialog.open || !session.id) return;
  // Free text keeps the browser's own undo.
  if (e.target.matches?.('textarea, #f-rules-source')) return;
  const key = e.key.toLowerCase();
  if (key === 'z' && !e.shiftKey) session.back();
  else if ((key === 'z' && e.shiftKey) || key === 'y') session.forward();
  else return;
  e.preventDefault();
});
addEventListener('pagehide', () => session.id && session.leave());
// A link is read from the event: by now the page may have written what it showed over the address.
addEventListener('hashchange', safely(async (e) => {
  const id = new URL(e.newURL).hash.slice(1);
  if (id && id !== session.id) await projectActs.open(id);
}));

async function first() {
  let last = null;
  try {
    last = localStorage.getItem(LAST);
  } catch {
    // Storage may be shut off; the newest project opens then.
  }
  for (const id of [location.hash.slice(1), last]) {
    if (!id) continue;
    try {
      return await api.open(id);
    } catch (e) {
      if (e.code === 'offline') throw e;
    }
  }
  return (await newest()) ?? begin({
    title: 'Chưa có dự án nào',
    about: ['Thư mục dữ liệu đang trống. Bắt đầu bằng một tấm của bạn, mở tệp dự án, hoặc xem thử dự án mẫu.', 'Trợ lý AI đang nối với cùng thư mục tạo dự án thì trang này mở dự án đó.'],
    choices: [
      { id: 'begin-blank', text: 'Tạo dự án mới', main: true, make: () => making(api.list, () => api.create('blank')) },
      { id: 'begin-file', text: 'Mở tệp JSON…', make: () => picked().then((text) => making(api.list, () => api.import(text))) },
      { id: 'begin-sample', text: 'Mở dự án mẫu', make: () => making(api.list, () => api.create('sample')) },
    ],
    look: newest,
  });
}
const newest = async () => {
  const [latest] = (await api.list()).filter((p) => !p.problem);
  return latest ? api.open(latest.id) : null;
};

try {
  meta = await api.meta();
  inputs = new Inputs($('inputs'), session);
  await use(await first());
} catch (e) {
  const again = h('button', { type: 'button', class: 'primary', onclick: () => location.reload(), text: 'Thử lại' });
  $('results').replaceChildren(h('section', { class: 'headline is-bad' }, h('p', { class: 'lead', text: e.message }), again));
  $('project-name').textContent = 'Chưa mở được';
}
