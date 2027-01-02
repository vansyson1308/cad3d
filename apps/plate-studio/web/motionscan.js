// The scan of the whole way: begun by a person, or by the sheet on which a content is approved. It
// goes on at the server, and here is told how far it is and what it found. What it found is of one
// content, by its code; as soon as another is shown it is taken away.

import { h, kept, mark } from './dom.js';
import { scans } from './motionapi.js';
import { turn } from './motionpanel.js';
import { show } from './number.js';

/** How long one asking waits for the end before it tells how far it is, seconds. */
const WAIT = 2;
const OVER = ['done', 'canceled', 'failed'];

/** What a scan comes to, the worst last. None of it says more than what was looked at. */
const VERDICTS = {
  clear: ['ok', 'Không khối nào chạm nhau trong hành trình đã xét'],
  contact: ['ok', 'Chỉ chạm nhau ở vùng tiếp xúc đã khai'],
  touching: ['rule', 'Có chỗ chạm nhau ngoài vùng đã khai'],
  inconclusive: ['caution', 'Chưa kết luận được cho cả hành trình'],
  overlap: ['rule', 'Có khối chiếm chỗ của nhau trong hành trình'],
};
const RANK = ['overlap', 'inconclusive', 'touching', 'contact', 'clear'];
const PAIRS = { clear: 'không chạm', contact: 'chạm ở vùng đã khai', touching: 'chạm ngoài vùng đã khai', inconclusive: 'chưa kết luận', overlap: 'chiếm chỗ của nhau' };
export const LOOK = { ok: 'is-ok', rule: 'is-bad', caution: 'is-open' };
export const verdict = (v) => VERDICTS[v] ?? ['caution', 'Kết quả không rõ'];

/** How a conclusion stands, in a word. Nothing but the first is a pass. */
export const CONCLUDED = {
  PASS: ['ok', 'Đạt trên cả hành trình, trong phạm vi mô phỏng'],
  FAIL: ['rule', 'Không đạt'],
  INCONCLUSIVE: ['caution', 'Chưa kết luận được'],
  BLOCKED: ['caution', 'Chưa xét được'],
};
const LAYERS = { freedom: 'Mỗi góc đúng một tư thế', nominal: 'Đường đi giữ đúng mục tiêu', contact: 'Con lăn tựa đúng trên cam, chỗ gắn áp vào nhau', clearance: 'Không va chạm, khớp trong giới hạn' };
export const REASONS = {
  path_unchecked: 'chưa quét cả hành trình',
  path_part_only: 'mới quét một phần hành trình',
  path_unproven: 'còn khoảng chưa chứng minh được',
  bounds_unproven: 'còn khớp chưa chứng minh nằm trong giới hạn',
  pose_unproven: 'có góc chưa chứng minh được tư thế',
  solid_missing: 'có chi tiết chưa dựng được khối',
  out_of_time: 'hết thời gian quét',
  path_overlap: 'có khối chiếm chỗ của nhau',
  travel_exceeded: 'có khớp đi quá giới hạn',
  path_touching: 'có chỗ chạm nhau ngoài vùng đã khai',
  target_unchecked: 'chưa chấm đường đi với mục tiêu',
  target_unproven: 'mọi góc đã thử đều đạt, giữa các góc đó chưa chứng minh được',
  samples_missing: 'bảng đường đi thiếu góc',
  contact_unproven: 'chưa chứng minh được con lăn hoặc chỗ tựa chạm đúng ở mọi góc',
  no_drive_trace: 'chưa có lệnh điều khiển',
  path_off_target: 'đầu công tác đi lệch mục tiêu',
  pressure_angle_exceeded: 'cam đẩy con lăn xiên quá mức cho phép',
  cam_undercut: 'chỗ lõm của cam không vừa con lăn',
  cam_edge: 'con lăn đi qua cạnh nhọn của cam',
  cam_out_of_reach: 'con lăn từ ngoài vào bị cam chặn trước chỗ của nó',
  cam_roller_unfit: 'khối con lăn không tròn đúng bán kính đã khai',
  rest_apart: 'mặt tựa không chạm nhau',
  joint_apart: 'hai chi tiết gắn cứng không áp vào nhau',
  turn_not_closed: 'hết một vòng không về đúng chỗ cũ',
};

/** Whether `c` says that the whole way passes. What is not said is no pass. */
export const passes = (c) => c?.status === 'PASS';

/** A conclusion with each of its layers and why. A person's yes has no part in it. */
export function concluded(c) {
  const [shape, text] = CONCLUDED[c.status] ?? CONCLUDED.BLOCKED;
  return h('div', { class: 'concluded', id: 'conclusion', 'data-conclusion': c.status },
    h('p', { class: `verdict ${LOOK[shape]}` }, mark(shape), h('strong', { text: `Kết luận kỹ thuật: ${text.charAt(0).toLowerCase()}${text.slice(1)}` })),
    Object.keys(c.layers).length > 0 && h('ul', { class: 'plain-list' }, ...Object.entries(c.layers).map(([id, l]) => {
      const why = l.codes.map((k) => REASONS[k] ?? k).join('; ');
      return h('li', { 'data-layer': id, 'data-status': l.status }, `${LAYERS[id] ?? id}: ${(CONCLUDED[l.status] ?? CONCLUDED.BLOCKED)[1].split(' trên')[0].toLowerCase()}${why ? ` (${why})` : ''}`);
    })));
}

/** How a scan is marked: one of a part of the way, or that left something open, has no good mark. */
function marked(r, c) {
  const [shape, text] = verdict(r.verdict);
  return [shape === 'ok' && !(c ? passes(c) : r.coverage === 'continuous') ? 'caution' : shape, text];
}

/** What is not shown for the way that `r` looked at, or that it is all shown. */
export function covered(r) {
  if (r.coverage === 'continuous') return 'Đã xét liên tục cả hành trình, không chỉ ở từng góc rời.';
  if (r.proved) return 'Đã xét liên tục đoạn đã quét, chưa phải cả hành trình.';
  const { intervals = 0, degrees = 0 } = r.unproved ?? {};
  return kept(`Còn ${intervals} khoảng, tổng ${show(degrees, 4)}°, chưa chứng minh được.`);
}

/** From where to where two parts share room: each end lies within what was closed in on. */
function between({ first, last }) {
  const end = ([a, b]) => (b - a < 1e-3 ? turn((a + b) / 2) : kept(`${show(a, 3)}–${show(b, 3)}°`));
  return `từ ${end(first)} tới ${end(last)}`;
}

/** One pair of the scan, with where to look at it. `go(angle, pair)` goes there, if anything does. */
function pairRow(p, go) {
  const kind = { overlap: 'rule', touching: 'rule', inconclusive: 'caution' }[p.status] ?? 'ok';
  const to = (angle, id) => go && h('button', { type: 'button', class: 'link', 'data-go': angle, onclick: () => go(angle, [p.a, p.b]), text: `Tới góc ${turn(angle)}`, 'data-key': `go ${p.a} ${p.b} ${id}` });
  const least = p.least && typeof p.least.at === 'number' ? p.least : null;
  return h('li', { class: kind === 'ok' ? 'is-ok' : kind === 'rule' ? 'is-bad' : 'is-open', 'data-pair': `${p.a} ${p.b}` }, mark(kind),
    h('div', { class: 'scan-pair' }, h('span', { text: `${p.a} – ${p.b}` }), h('small', { text: PAIRS[p.status] ?? 'không rõ' }),
      ...(p.overlaps ?? []).map((o, k) => h('p', {}, kept(`Chiếm chỗ ${between(o)}${o.sharedMm3 ? `; ở ${show(o.witness, 4)}° chung ${show(o.sharedMm3, 4)} mm³` : ''}. `), to(o.witness, k))),
      p.touches && !p.overlaps?.length && h('p', {}, p.touches.always ? 'Chạm nhau suốt hành trình. ' : 'Có lúc chạm nhau. ', typeof p.touches.at === 'number' && to(p.touches.at, 'touch')),
      p.unproved?.intervals > 0 && h('p', { text: kept(`Còn ${p.unproved.intervals} khoảng, tổng ${show(p.unproved.degrees, 4)}°, chưa chứng minh được.`) })),
    h('span', { class: 'num' }, p.overlaps?.length || p.touches || typeof p.gapAtLeastMm !== 'number' ? '' : kept(`hở ít nhất ${show(p.gapAtLeastMm)} mm`),
      !p.overlaps?.length && !p.touches && least && h('small', { text: kept(`gần nhất ở ${show(least.at, 2)}°`) })));
}

/** What a scan comes to in a few words, for a sheet: `r` is the summary the sheet carries. */
export function brief(r, c = null) {
  const [shape, text] = marked(r, c);
  return [h('p', { class: `verdict ${LOOK[shape]}`, id: 'path-verdict', 'data-verdict': r.verdict }, mark(shape), h('strong', { text })),
    h('p', { id: 'path-coverage', 'data-coverage': r.coverage, class: r.coverage === 'continuous' ? '' : 'is-open', text: covered(r) })];
}

/** What a scan says beside its pairs: joints that go past their ends, stretches with no pose, solids
 * that are not there, and that time ran out. */
function beside(r) {
  const each = (all) => all.map(([a, b]) => `${turn(a)} – ${turn(b)}`).join(', ');
  const why = (id, text, shape = 'caution') => h('p', { class: `hint ${shape === 'rule' ? 'bad' : 'caution'}`, 'data-beside': id }, mark(shape), h('span', { text }));
  const over = (r.problems ?? []).filter((p) => p.code === 'travel_exceeded');
  const open = (r.joints ?? []).filter((j) => j.bounds === 'inconclusive');
  return [
    ...over.map((p) => why('past', p.reason, 'rule')),
    ...open.map((j) => why('bounds', `Chưa chứng minh được khớp ${j.joint} nằm trong giới hạn ở ${each(j.detail.intervals)}.`)),
    r.noPose?.length > 0 && why('no-pose', `Không có tư thế ở ${each(r.noPose)}, nên không xét được ở đó.`),
    r.withoutSolid?.length > 0 && why('no-solid', `Chưa có khối nên không xét: ${r.withoutSolid.join(', ')}.`),
    r.work?.ranOutOfTime && why('time', 'Hết thời gian quét trước khi xong. Quét từng đoạn ngắn hơn thì xét được kỹ hơn.'),
  ];
}

/** What a scan found, in words. */
export function told(r, go, c = null) {
  const [shape, text] = marked(r, c);
  const pairs = r.pairs.toSorted((a, b) => RANK.indexOf(a.status) - RANK.indexOf(b.status) || (b.depthAtMostMm ?? 0) - (a.depthAtMostMm ?? 0) || (a.gapAtLeastMm ?? 0) - (b.gapAtLeastMm ?? 0));
  const fine = pairs.filter((p) => ['clear', 'contact'].includes(p.status));
  const other = pairs.filter((p) => !fine.includes(p));
  const list = (all) => h('ul', { class: 'span-list' }, ...all.map((p) => pairRow(p, go)));
  return [
    h('p', { class: `verdict ${LOOK[shape]}`, id: 'scan-verdict', 'data-verdict': r.verdict }, mark(shape), h('strong', { text })),
    h('p', { id: 'scan-coverage', 'data-coverage': r.coverage, class: r.coverage === 'continuous' ? 'mute' : 'is-open', text: covered(r) }),
    c && concluded(c),
    ...beside(r),
    other.length > 0 && list(other),
    fine.length > 0 && (other.length || fine.length > 4 ? h('details', { 'data-key': 'scan-fine' }, h('summary', { text: `${fine.length} cặp không thấy chỗ vướng` }), list(fine)) : list(fine)),
    r.counts?.pairs > pairs.length && h('p', { class: 'mute', 'data-beside': 'more', text: `Chỉ hiện ${pairs.length} trong ${r.counts.pairs} cặp, cặp đáng xem trước.` }),
    (r.notChecked ?? []).length > 0 && h('details', { 'data-key': 'scan-unchecked' }, h('summary', { text: 'Lần quét này không xét' }), h('ul', { class: 'plain-list' }, ...r.notChecked.map((t) => h('li', { text: t })))),
  ].filter(Boolean);
}

/** How far a scan is, with a button that stops it. */
export function going(scan, stop) {
  const part = Math.min(1, Math.max(0, scan?.progress ?? 0));
  const percent = Math.floor(part * 100);
  return h('div', { class: 'scan-going' },
    h('progress', { max: 100, value: percent, 'aria-label': 'Đã quét' }),
    h('span', { class: 'num', id: 'scan-percent', text: `${percent}%` }),
    h('button', { type: 'button', class: 'plain small', id: 'scan-cancel', onclick: stop, text: 'Hủy' }),
    h('small', { text: scan?.state === 'waiting' || !scan ? 'Đang chờ tới lượt.' : kept(`Đang quét, đã chạy ${show(scan.seconds ?? 0, 0)} giây.`) }));
}

/** One scan as it goes on, for whoever began it. Tells of `change`. */
export class Scan extends EventTarget {
  scan = null;
  result = null;
  /** What may be called passed by it, see `concluded`. */
  conclusion = null;
  failed = null;
  /** The content it is of, by its code, or null where none was begun. */
  of = null;
  running = false;

  tell() {
    this.dispatchEvent(new Event('change'));
  }

  /** Begins it for the content `contentHash` of project `id`, and stays with it to its end: what
   * the server found, or null where it did not come to one. */
  async run(id, body) {
    this.leave();
    const mine = new AbortController();
    this.mine = mine;
    Object.assign(this, { id, of: body.contentHash, scan: null, result: null, conclusion: null, failed: null, running: true });
    this.tell();
    try {
      for (let v = await scans.start(id, { ...body, wait: { seconds: WAIT } }, mine.signal); ; v = await scans.wait(id, v.scan.id, WAIT, mine.signal)) {
        if (this.mine !== mine) return null;
        // One of another content is nobody's answer here.
        if (v.contentHash !== body.contentHash) throw new Error('Máy chủ trả kết quả của nội dung khác.');
        const over = OVER.includes(v.scan.state);
        Object.assign(this, { scan: v.scan, result: v.scan.state === 'done' ? v.result : null, conclusion: v.scan.state === 'done' ? v.conclusion : null, running: !over });
        this.tell();
        if (over) return this.result;
      }
    } catch (e) {
      if (this.mine !== mine) return null;
      Object.assign(this, { running: false, failed: e.message });
      this.tell();
      return null;
    }
  }

  /** Stops it at the server. How it stood then is told by the asking that waits for it. */
  async cancel() {
    const { id, scan, running, mine } = this;
    if (!running || this.stopping === mine) return;
    if (!scan) return void this.drop();
    this.stopping = mine;
    try {
      const v = await scans.cancel(id, scan.id);
      if (this.mine !== mine || !v?.scan) return;
      mine.abort();
      this.mine = null;
      Object.assign(this, { scan: v.scan, result: v.result ?? null, conclusion: v.conclusion ?? null, running: false });
    } catch (e) {
      if (this.mine !== mine) return;
      this.failed = e.message;
    }
    this.tell();
  }

  /** Waits for it no longer. */
  leave() {
    this.mine?.abort();
    this.mine = null;
    this.running = false;
  }

  /** Lets go of it and of what it found. */
  drop() {
    this.leave();
    Object.assign(this, { scan: null, result: null, conclusion: null, failed: null, of: null });
    this.tell();
  }
}

/** The scan of the model that is worked on, among the results. */
export class ScanPanel {
  /** `about` has `id()`, `content()` with the `version` and `contentHash` that is shown, that of the
   * `stored` one, and why it cannot be scanned (`not`) if so, and `go(angle, pair)`. */
  constructor(about) {
    this.about = about;
    this.scan = new Scan();
    this.host = h('div', { class: 'scan', id: 'scan-body' });
    this.node = h('section', { class: 'group', id: 'scan' }, h('h3', { text: 'Quét cả hành trình' }), this.host);
    this.scan.addEventListener('change', () => {
      this.draw();
      about.changed?.();
    });
  }

  begin() {
    const { version, contentHash } = this.about.content();
    this.scan.run(this.about.id(), { version, contentHash });
  }

  /** What is known of the whole way, for the list of what is known. */
  covered() {
    const { scan } = this;
    if (scan.of !== this.about.content()?.contentHash) return ['chưa quét', null];
    if (scan.running) return [`đang quét, ${Math.floor((scan.scan?.progress ?? 0) * 100)}%`, null];
    if (!scan.result) return ['chưa quét', null];
    const r = scan.result;
    const word = verdict(r.verdict)[1];
    const text = `${word.charAt(0).toLowerCase()}${word.slice(1)}`;
    const way = r.coverage === 'continuous' ? 'xét liên tục' : 'mới xét một phần';
    return [`${way}: ${text}`, passes(scan.conclusion)];
  }

  /** What was found against this very content on its way, as the head of the results, or null. */
  /** The content whose scan came to its end, or null. */
  over() {
    const { scan } = this;
    return scan.result && !scan.running ? scan.of : null;
  }

  against() {
    const { scan } = this;
    const r = scan.of === this.about.content()?.contentHash && !scan.running ? scan.result : null;
    if (!r) return null;
    if (r.verdict === 'overlap') return ['Có va chạm trong hành trình', 'Ở vị trí đặt thì không khối nào giao nhau. Xem từng cặp và góc ở phần Quét cả hành trình.', true];
    if ((r.problems ?? []).some((p) => p.code === 'travel_exceeded')) return ['Có khớp đi quá giới hạn trong hành trình', 'Các khối dựng được. Xem phần Quét cả hành trình.', true];
    return null;
  }

  draw() {
    const { scan, host } = this;
    const now = this.about.content();
    this.node.hidden = now === null;
    if (now === null) return this.node;
    // What was found is of the content it was found of; of another it is not shown.
    const mine = scan.of === null || scan.of === now.contentHash;
    // Nobody waits for what a content comes to that is gone.
    if (scan.running && scan.of !== now.stored) scan.cancel();
    const [result, running, failed, state] = mine ? [scan.result, scan.running, scan.failed, scan.scan?.state] : [null, false, null, null];
    const button = !running && h('button', { type: 'button', class: result ? 'plain small' : 'plain', id: 'scan-start', disabled: Boolean(now.not), onclick: () => this.begin(), text: result ? 'Quét lại' : 'Quét cả hành trình' });
    const sign = JSON.stringify([now, mine, scan.scan, failed, running]);
    if (this.sign === sign) return this.node;
    this.sign = sign;
    const opened = new Set([...host.querySelectorAll('details[open]')].map((d) => d.dataset.key));
    const at = document.activeElement?.id;
    host.replaceChildren(...[
      !mine && h('p', { class: 'hint caution', id: 'scan-old' }, mark('caution'), h('span', { text: 'Kết quả quét là của nội dung cũ, nên không còn hiện ở đây.' })),
      !running && !result && h('p', { class: 'mute', text: 'Mỗi góc ở trên chỉ nói về đúng góc đó. Quét thì xét cả các góc ở giữa, trên khối của kernel.' }),
      running && going(scan.scan, () => scan.cancel()),
      state === 'canceled' && h('p', { id: 'scan-canceled', text: 'Đã hủy lần quét. Chưa có kết quả nào để dùng.' }),
      state === 'failed' && h('p', { class: 'why', text: `Quét không xong: ${scan.scan.why ?? 'không rõ vì sao'}` }),
      failed && h('p', { class: 'why', id: 'scan-failed', text: `Chưa quét được: ${failed}` }),
      ...(result ? told(result, this.about.go, scan.conclusion) : []),
      result && scan.scan?.mesh && h('p', { class: 'mute', id: 'scan-work', text: kept(`Quét trong ${show(scan.scan.seconds, 1)} giây trên ${show(scan.scan.mesh.triangles, 0)} tam giác của ${scan.scan.mesh.solids} khối.`) }),
      now.not && h('p', { class: 'mute', text: now.not }),
      button,
    ].filter(Boolean));
    for (const d of host.querySelectorAll('details[data-key]')) d.open = opened.has(d.dataset.key);
    if (at && document.activeElement === document.body) document.getElementById(at)?.focus({ preventScroll: true });
    return this.node;
  }
}
