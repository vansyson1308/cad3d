// The sheet on which a person looks at one content of a declared model and says yes to it: the draft
// as it is stored, or one revision. The server gives it with a ticket that is good for that content
// and no other. Nothing here is pressed by itself, and where the project goes on under the open
// sheet, it says so and has the person look again before the button works.

import { models } from './api.js';
import { ask, here } from './bench.js';
import { day, h, kept, mark } from './dom.js';
import { writes } from './line.js';
import { APPROVAL, WHY, bill, demands, differs, outcome, stood, titled } from './modelresults.js';
import { JOINTS, called, figure, shown, written } from './modeltext.js';
import { amount, boxed, facts, rounds, volume } from './modeltree.js';
import { turn } from './motionpanel.js';
import { Scan, brief, concluded, going, passes, told } from './motionscan.js';
import { Ways, bySegment, checks, openly } from './way.js';
import { legend, plan } from './waydraw.js';
import { tables, told as given } from './waysource.js';

/** What a person has looked at. If only the rest of the project changed, the sheet still stands. */
const looked = (s) => JSON.stringify([s.project, s.of, s.name, s.contentHash, s.designVersion, s.approval, s.since?.id ?? null, s.evaluation.status, s.valueOrigins, s.path?.why ?? null, s.path?.result?.coverage ?? null, s.path?.result?.verdict ?? null, s.path?.conclusion ?? null, s.assumptions ?? null]);
const draft = 'draft';

/** Every figure with how it is written and who gave it. One of which nobody knows that is marked, so
 * that whoever says yes sees which ones they answer for unseen. */
function figures({ evaluation: { values }, model, valueOrigins: origins }) {
  const of = (id) => origins?.[`parameters.${id}`] ?? {};
  const all = Object.entries(values);
  const unknown = all.filter(([id]) => (of(id).source?.by ?? 'unknown') === 'unknown').length;
  const told = all.some(([id]) => of(id).source?.evidence?.kind === 'told');
  return h('section', { id: 'approval-values' }, h('h3', { text: 'Tham số' }),
    unknown > 0 && h('p', { class: 'hint caution', id: 'approval-unknown' }, mark('caution'), h('span', { text: `${unknown} trong ${all.length} giá trị chưa rõ ai đưa ra. Hãy tự xem các số đó có đúng ý không.` })),
    told && h('p', { class: 'mute', text: 'Chỗ ghi “theo lời chương trình” là chương trình tự khai. Bàn làm việc chép lại chứ không kiểm được.' }),
    h('dl', { class: 'values' }, ...all.map(([id, v]) => {
      const { how, uses, source } = of(id);
      const by = source?.by ?? 'unknown';
      return h('div', { 'data-value': id, 'data-by': by }, h('dt', { text: called(model.parameters[id], id) }), h('dd', { class: 'num', text: amount(v.value, v.unit) }),
        h('dd', { class: 'origin' }, by === 'unknown' && mark('caution'), h('span', { text: `${how ? `${written({ how, uses })}; ` : ''}${shown(source)}` })));
    })));
}

/** What is taken for granted in all that is worked out of the content. It goes with the yes. */
function granted(all) {
  if (!all?.length) return null;
  const seen = new Map();
  for (const a of all) seen.set(a.says, [...(seen.get(a.says) ?? []), a]);
  return h('section', { id: 'approval-assumptions' }, h('h3', { text: 'Giả định' }),
    h('ul', { class: 'plain-list' }, ...[...seen].map(([says, of]) => h('li', { 'data-assumption': of[0].code }, `${says}${of[0].between ? ` (${of.map((a) => `${a.between.join(' – ')}${a.depthMm === undefined ? '' : `: ${a.depthMm} mm`}`).join('; ')})` : ''}`))));
}

/** Which end is judged and what is not, all of it in the open: a yes makes none of it pass. */
function outside(scope, model) {
  if (!scope) return null;
  const { says, notJudged, support } = scope;
  // Of a pattern each copy is ID.N, and has the title of the whole.
  const named = (id) => called(model.occurrences[id.split('.')[0]], id);
  return h('section', { id: 'approval-scope', 'data-not-judged': notJudged.map((n) => n.part).join(' '), 'data-unverified': support.map((s) => s.joint).join(' ') }, h('h3', { text: 'Phạm vi được chấm' }),
    notJudged.length > 0 && h('p', { class: 'hint caution' }, mark('caution'), h('span', { text: `${notJudged.length} chi tiết chuyển động chưa được chấm: ${notJudged.map((n) => named(n.part)).join(', ')}. Bấm duyệt không làm chúng thành đạt.` })),
    h('ul', { class: 'plain-list' }, ...says.map((t) => h('li', { text: t }))));
}

export class Approval {
  /** Which content is on the sheet: `draft`, a revision, or nothing where it is shut. */
  of = null;
  sheet = null;
  /** Whether what is shown still is what the workbench holds. */
  current = false;
  busy = false;
  /** What was refused last, and why. */
  refused = null;
  /** The scan the sheet is about to be read after: until then nothing is said of how it ended. */
  reading = null;

  /** `about` has `turned()` for whenever the sheet is opened or shut, and what goes on from a yes:
   * `keep()` and `pack(revision)`. */
  constructor(session, about) {
    Object.assign(this, { session, about });
    /** The scan of the whole way of the content on the sheet, where it has joints and none yet. */
    this.scan = new Scan();
    this.scan.addEventListener('change', () => this.of && this.sheet && this.draw());
    /** Where the tool of the content on the sheet goes, where it says where that was wanted. */
    this.ways = new Ways({ lane: `${session.lane} sheet`, version: () => this.sheet.version, stale: () => this.hear() });
    this.ways.addEventListener('change', () => this.of && this.sheet && this.draw());
  }

  async open(of = draft) {
    const { id } = this.session;
    const host = h('div', { class: 'stack approval', id: 'approval' }, h('p', { text: 'Đang đọc nội dung cần duyệt…' }));
    const shown = ask('Duyệt nội dung', host);
    this.scan.leave();
    Object.assign(this, { of, host, shown, sheet: null, current: false, refused: null, picture: null, heard: 0 });
    this.about.turned();
    shown.signal.addEventListener('abort', () => {
      if (this.shown !== shown) return;
      this.scan.leave();
      this.of = null;
      this.about.turned();
    });
    try {
      const sheet = await models.sheet(id, of === draft ? null : of);
      if (shown.gone) return;
      this.show(sheet);
    } catch (e) {
      if (!shown.gone) host.replaceChildren(h('p', { class: 'hint bad', role: 'alert' }, mark('rule'), h('span', { text: e.message })), h('div', { class: 'row end' }, h('button', { type: 'button', class: 'plain', onclick: () => this.open(of), text: 'Đọc lại' })));
    }
  }

  show(sheet) {
    Object.assign(this, { sheet, current: true });
    this.follow();
    this.draw();
    this.paint();
    if (this.unswept) this.sweep();
  }

  /** Has the way of the tool worked out for what is on the sheet, and again once it was scanned. */
  follow() {
    const { sheet, session, ways } = this;
    if (!sheet.model.target || !sheet.evaluation.motion) return void ways.follow(null);
    const which = sheet.of === draft || sheet.contentHash === session.stored.contentHash ? {} : { revision: sheet.of };
    const had = ways.of?.contentHash === sheet.contentHash && ways.get(ways.of);
    ways.follow({ id: session.id, contentHash: sheet.contentHash, of: which });
    if (had) ways.again();
  }

  /** Whether the content has joints and nobody has looked at its whole way yet. */
  get unswept() {
    const { sheet } = this;
    return sheet.path?.why === 'path_unchecked' && sheet.approval.state !== 'approved' && !sheet.evaluation.problems.some((p) => p.severity !== 'caution');
  }

  /** Whether a yes holds for the content. One given on another scan than there is now is asked for anew. */
  get approved() {
    return this.sheet.approval.state === 'approved' && this.sheet.path?.why !== 'path_changed';
  }

  /** Has the whole way looked at, and reads the sheet again: with a ticket, if there is to be one. */
  async sweep() {
    const { sheet, shown, session } = this;
    const { version, contentHash } = sheet;
    // Only what is not the draft has to be named.
    const which = sheet.of === draft || contentHash === session.stored.contentHash ? {} : { revision: sheet.of };
    const mine = (this.reading = {});
    try {
      const found = await this.scan.run(session.id, { version, contentHash, ...which });
      if (!found || shown.gone || this.sheet?.contentHash !== contentHash) return;
      const now = await models.sheet(session.id, this.of === draft ? null : this.of);
      if (shown.gone) return;
      if (now.contentHash !== contentHash) this.current = false;
      else if (now.path?.why === 'path_unchecked') this.scan.failed = 'máy chủ chưa ghi nhận lần quét này.';
      else {
        Object.assign(this, { sheet: now, current: true });
        this.follow();
      }
    } catch (e) {
      this.scan.failed = e.message;
    } finally {
      if (this.reading === mine) {
        this.reading = null;
        if (this.of && this.sheet) this.draw();
      }
    }
  }

  /** The project may have gone on: goes on with the sheet as it is now, if it shows the same. */
  async hear() {
    const { of, shown, sheet, session } = this;
    const { version } = session.theirs ?? session.stored;
    // What was refused is looked at again by hand.
    if (!of || !sheet || this.busy || this.refused || version <= Math.max(sheet.version, this.heard)) return;
    this.heard = version;
    const now = await models.sheet(session.id, of === draft ? null : of);
    if (shown.gone || this.sheet !== sheet) return;
    if (looked(now) === looked(sheet)) {
      // The same content under a newer version: only the ticket is new.
      Object.assign(this, { sheet: now, current: true });
    } else this.current = false;
    this.draw();
  }

  async yes() {
    const { sheet, shown, session } = this;
    if (!this.current || !sheet.ticket || this.busy) return;
    this.busy = true;
    this.refused = null;
    this.draw();
    let failed = null;
    try {
      await session.approve(sheet);
    } catch (e) {
      failed = e;
    }
    this.busy = false;
    if (shown.gone) return;
    if (failed) {
      // Whatever was refused, the ticket is spent, and what is there now has to be looked at.
      Object.assign(this, { refused: failed, current: false });
      return void this.draw();
    }
    try {
      this.show(await models.sheet(session.id, this.of === draft ? null : this.of));
    } catch (e) {
      this.refused = e;
      this.draw();
    }
  }

  /** The picture the kernel draws of this very content. It bears the version, so that is new with it. */
  async paint() {
    const { sheet, shown, session } = this;
    const revision = sheet.of === draft ? {} : { revision: sheet.of };
    try {
      const v = await models.preview(session.id, { ...revision, look: { views: ['iso'] }, width: 560, height: 400 }, shown.signal);
      if (this.sheet?.contentHash !== v.contentHash) return;
      this.picture = { of: v.contentHash, png: v.pictures[0].png, missing: v.notDrawn };
      this.draw();
    } catch {
      // A content of which nothing can be made has no picture, and its problems are on the sheet.
    }
  }

  state() {
    const { sheet, current, refused } = this;
    const { approval, evaluation } = sheet;
    const box = (state, shape, lead, ...more) => h('section', { class: 'standing', id: 'approval-state', 'data-state': state, role: 'status' }, h('p', { class: 'lead' }, mark(shape), h('span', { text: lead })), ...more.filter(Boolean));
    if (!current) {
      return box('moved', 'caution', refused?.status === 0 ? 'Chưa rõ lần bấm vừa rồi đã được ghi hay chưa. Hãy xem lại.' : refused && refused.code !== 'conflict' ? 'Lần bấm vừa rồi không được nhận. Hãy xem lại nội dung.' : 'Dự án vừa được sửa. Bảng này đang hiện nội dung cũ.',
        refused && h('p', { text: refused.message }),
        h('div', { class: 'row' }, h('button', { type: 'button', class: 'primary', id: 'reread', onclick: () => this.open(this.of), text: 'Xem lại nội dung' })));
    }
    const faults = evaluation.problems.filter((p) => p.severity !== 'caution');
    if (approval.state !== 'approved' && faults.length) return box('barred', 'rule', `Chưa duyệt được: còn ${faults.length} chỗ phải sửa`, h('p', { text: 'Sửa xong các chỗ dưới đây thì mở lại bảng này.' }));
    if (this.unswept) return this.sweeping(box);
    if (approval.state !== 'approved' && sheet.path?.why === 'path_barred') {
      return box('barred', 'rule', 'Chưa duyệt được: hành trình của cơ cấu còn chỗ chưa ổn', h('p', { text: 'Xem kết quả quét ở phần Chuyển động dưới đây.' }));
    }
    if (sheet.path?.why === 'path_changed') {
      return box('stale', 'caution', 'Cần duyệt lại: kết quả quét đã khác', h('p', { text: 'Nội dung vẫn đúng như lần duyệt trước, nhưng lần quét bây giờ cho kết quả khác lần quét đã xem khi duyệt. Xem lại phần Chuyển động dưới đây.' }));
    }
    const [shape, text] = APPROVAL[approval.state];
    const when = approval.approvedAt && day(approval.approvedAt);
    return box(approval.state, shape, `${sheet.of === draft ? 'Bản nháp' : `Mốc ${sheet.of}`}: ${text.charAt(0).toLowerCase()}${text.slice(1)}`,
      h('p', { text: approval.state === 'approved' ? `Duyệt lúc ${when}, đúng nội dung này.` : WHY[approval.reason] ?? '' }),
      sheet.path && approval.state === 'approved' && !passes(this.concluded) && h('p', { class: 'hint caution', id: 'approved-open' }, mark('caution'), h('span', { text: 'Duyệt là đồng ý lưu nội dung này. Cả hành trình chưa được kết luận là đạt.' })),
      approval.state === 'stale' && when && h('p', { class: 'mute', text: `Lần duyệt trước: ${when}.` }));
  }

  /** How far the scan is that a yes waits for. */
  sweeping(box) {
    const { scan } = this;
    const again = h('div', { class: 'row' }, h('button', { type: 'button', class: 'plain', id: 'sweep', onclick: () => this.sweep(), text: 'Quét cả hành trình' }));
    if (scan.running || this.reading || (!scan.failed && !scan.scan)) return box('sweeping', 'note', 'Đang quét cả hành trình trước khi duyệt được', h('p', { text: 'Nút Duyệt chỉ có khi đã quét xong đúng nội dung này. Trang không tự duyệt.' }), going(scan.scan, () => scan.cancel()));
    const why = scan.failed ?? (scan.scan.state === 'canceled' ? 'đã hủy lần quét.' : scan.scan.why ?? 'lần quét không cho kết quả.');
    return box('unswept', 'caution', 'Chưa duyệt được: chưa quét cả hành trình', h('p', { text: `${why.charAt(0).toUpperCase()}${why.slice(1)}` }), again);
  }

  /** What is concluded of the way of what is on the sheet: by the scan there is, or else as it was
   * when the yes was given. */
  get concluded() {
    const { path, approval } = this.sheet;
    const then = approval.state === 'approved' && approval.path?.conclusion;
    return !path?.result && then ? { status: then, layers: {} } : path?.conclusion ?? null;
  }

  /** What the content says of how it moves, and what was found of the whole way. */
  moving() {
    const { sheet } = this;
    const { motion: m } = sheet.evaluation;
    if (!m) return null;
    const named = (id) => called(sheet.model.motion?.joints?.[id], id);
    const { freedom, driver, reach } = m;
    const mine = sheet.path?.result;
    // What a yes was given on is kept with it, though the scan itself is gone with the program.
    const { state, path: then } = sheet.approval;
    const of = mine ?? (state === 'approved' && then ? { ...then, unproved: { intervals: then.unprovedIntervals, degrees: then.unprovedDegrees } } : null);
    return h('section', { id: 'approval-motion' }, h('h3', { text: 'Chuyển động' }),
      ...(of ? brief(of, mine ? sheet.path.conclusion : null) : [h('p', { id: 'path-none', class: 'is-open', text: 'Chưa quét cả hành trình: mới biết các khối ở vị trí đặt.' })]),
      this.concluded && concluded(this.concluded),
      facts([
        ['Khớp dẫn', `${named(driver.joint)}, từ ${turn(driver.from)} tới ${turn(driver.to)}${driver.speedDegPerS === null ? '' : `, ${turn(driver.speedDegPerS)}/s đã khai`}`],
        freedom && ['Bậc tự do', `${freedom.withoutDriver} khi trục còn tự do, ${freedom.withDriver} khi trục đứng ở một góc`],
        ['Đứng yên', m.ground.join(', ')],
        ['Giải được', m.kinematicSolved ? 'ở mọi góc của khoảng này' : reach ? `chỉ từ ${turn(reach[0])} tới ${turn(reach[1])}` : 'chưa'],
        ['Khớp', m.joints.map((j) => `${named(j.id)}: ${JOINTS[j.type]} ${j.between.join(' – ')}`)],
      ]),
      mine && h('details', { 'data-key': 'path-pairs' }, h('summary', { text: `Từng cặp trong lần quét (${mine.counts.pairs})` }), h('div', { class: 'scan' }, ...told(mine, null).slice(2))),
      h('p', { class: 'mute', text: 'Tất cả là tính trên hình học danh nghĩa. Chưa đo vật thật.' }));
  }

  /** The way that was asked for: its segments and who gave it, what it is held to, and beside it
   * where the tool goes. */
  wanted() {
    const { model: { target }, valueOrigins: origins } = this.sheet;
    if (!target) return null;
    const w = this.ways.get(this.ways.of);
    const failed = this.ways.failed.get(this.sheet.contentHash);
    const drawn = w?.rows ? plan(w, {}) : null;
    drawn?.mark(null);
    const place = (p) => `(${p.map((v) => figure(v, 'mm').replace(/\s*mm$/, '')).join('; ')})`;
    return h('section', { id: 'approval-target' }, h('h3', { text: 'Đường mục tiêu' }),
      ...given(origins),
      drawn && h('div', {}, drawn.node, legend(w, null)),
      h('p', { class: 'mute', text: `Đầu “${target.tool}” theo trục của ${target.frame}, mm và độ, góc tăng ngược chiều kim đồng hồ nhìn từ +Z. Bắt đầu ở góc ${figure(target.start.angle, 'deg')}, tại ${kept(place(target.start.at))}.` }),
      ...tables(target, origins),
      w ? [h('h4', { text: 'Đầu công tác đi được tới đâu' }), checks(w.proof, null), openly(w.summary), bySegment(w.summary, null)] : h('p', { class: failed ? 'why' : 'mute', text: failed ? `Chưa giải được đường đi: ${failed}` : 'Đang giải đường đi trên cả vòng…' }));
  }

  draw() {
    const { sheet, current, busy, session } = this;
    const { evaluation: e, model } = sheet;
    const done = this.approved;
    const revision = sheet.revisions.find((r) => r.id === sheet.of);
    const faults = e.problems.filter((p) => p.severity !== 'caution');
    const mind = e.problems.filter((p) => p.severity === 'caution');
    const listed = (all) => h('ul', { class: 'faults' }, ...all.map((p) => h('li', { class: `fault is-${p.severity}`, 'data-code': p.code }, mark(p.severity === 'caution' ? 'caution' : 'rule'),
      h('span', {}, h('strong', { text: `${titled(p, model)}.` }), ` ${p.reason} ${p.remedy ?? ''}`))));
    const button = sheet.ticket && !done && writes(h('button', { type: 'button', class: 'primary', id: 'approve', disabled: !current || busy, onclick: () => this.yes(), text: busy ? 'Đang ghi…' : 'Duyệt nội dung này' }));
    const which = [draft, ...sheet.revisions.slice(-8).map((r) => r.id)];
    const at = document.activeElement?.id;
    const opened = new Set([...this.host.querySelectorAll('details[open]')].map((d) => d.dataset.key));
    this.host.replaceChildren(...[
      which.length > 1 && h('nav', { class: 'which', 'aria-label': 'Nội dung cần duyệt' }, ...which.map((id) => {
        const state = id === draft ? session.stored.approval : sheet.revisions.find((r) => r.id === id).approval;
        return h('button', { type: 'button', class: 'plain small', 'aria-pressed': String(id === sheet.of), 'data-of': id, onclick: () => id !== sheet.of && this.open(id) }, h('strong', { text: id === draft ? 'Bản nháp' : id }), h('small', { text: APPROVAL[state.state][1] }));
      })),
      this.state(),
      session.dirty && sheet.of === draft && h('p', { class: 'hint caution' }, mark('caution'), h('span', { text: 'Những gì đang gõ và chưa áp dụng không nằm trong nội dung này.' })),
      h('div', { class: `looked${current ? '' : ' stale'}` },
        h('div', { class: 'content-of' },
          h('h3', { text: sheet.name }),
          facts([
            ['Nội dung', revision ? `Mốc ${revision.id} “${revision.name}”` : 'Bản nháp đã lưu'],
            ['Phiên bản dự án', String(sheet.version)],
            ['Soát hình học', outcome(e)[0]],
            e.assembly && ['Kích thước cụm', boxed(e.assembly.bboxMin, e.assembly.bboxMax)],
            ['Số khối', stood(e)],
            e.assembly && ['Tổng thể tích', volume(e.assembly.volumeMm3)],
          ]),
          h('p', { class: 'code-of' }, h('span', { class: 'mute', text: 'Mã nội dung ' }), h('code', { id: 'approval-hash', text: sheet.contentHash }))),
        this.picture?.of === sheet.contentHash && h('figure', {}, h('img', { src: `data:image/png;base64,${this.picture.png}`, width: 560, height: 400, alt: 'Hình phối cảnh của đúng nội dung này' }),
          this.picture.missing.length > 0 && h('figcaption', { class: 'is-bad', text: `Không có trên hình: ${this.picture.missing.join(', ')}` }))),
      faults.length > 0 && h('section', { id: 'approval-faults' }, h('h3', { text: 'Phải sửa trước khi duyệt' }), listed(faults)),
      this.wanted(),
      this.moving(),
      outside(sheet.scope, model),
      h('section', {}, h('h3', { text: 'Các chi tiết' }), bill(e), h('ul', { class: 'part-lines' }, ...e.parts.filter((p) => p.measures).map((p) => h('li', {}, h('strong', { text: p.title ?? p.id }), ` ${boxed(p.measures.bboxMin, p.measures.bboxMax)}${p.measures.rounds.length ? `. ${rounds(p.measures.rounds).join('; ')}` : ''}.`)))),
      demands(e),
      Object.keys(e.values).length > 0 && figures(sheet),
      granted(sheet.assumptions),
      h('section', { id: 'approval-since' }, h('h3', { text: sheet.since ? `Đổi gì so với mốc ${sheet.since.id} “${sheet.since.name}”` : 'So với mốc trước' }),
        sheet.since ? differs(sheet.since.difference, model, [sheet.since.id, revision ? revision.id : 'Bản này']) : h('p', { class: 'mute', text: 'Chưa có mốc nào trước nội dung này để so.' })),
      mind.length > 0 && h('section', {}, h('h3', { text: 'Cần nhớ' }), listed(mind)),
      h('section', {}, h('h3', { text: 'Lần duyệt này không nói gì về' }), h('ul', { class: 'plain-list' }, ...e.notChecked.map((t) => h('li', { text: t })))),
      h('div', { class: 'say-yes' }, ...[
        button && h('p', { class: 'mute', text: 'Chỉ bấm khi đã xem hết phần trên. Lần duyệt chỉ có giá trị cho đúng mã nội dung này: đổi một số là phải duyệt lại.' }),
        button,
        done && h('div', { class: 'row' }, ...this.after(revision)),
      ].filter(Boolean)),
    ].filter(Boolean));
    for (const d of this.host.querySelectorAll('details[data-key]')) if (opened.has(d.dataset.key)) d.open = true;
    // Drawn anew it leaves the keyboard where it was, but never puts it on the button.
    if (at && at !== 'approve') document.getElementById(at)?.focus({ preventScroll: true });
  }

  /** What may be done with a content once it is approved. */
  after(revision) {
    const act = (id, text, run) => writes(h('button', { type: 'button', class: 'primary', id, onclick: () => {
      here().close();
      run();
    }, text }));
    if (revision) return [act('go-export', `Xuất hồ sơ ${revision.id}`, () => this.about.pack(this.session.stored.revisions.find((r) => r.id === revision.id)))];
    const same = this.sheet.revisions.findLast((r) => r.contentHash === this.sheet.contentHash);
    return same ? [h('p', { class: 'mute', text: `Nội dung này đã lưu thành mốc ${same.id}.` })] : [act('go-keep', 'Lưu thành mốc…', () => this.about.keep())];
  }
}
