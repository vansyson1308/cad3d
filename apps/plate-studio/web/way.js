// Where the tool of a mechanism really goes, beside where it was wanted. The server gives both whole
// for one content: the wanted way from its target, the other solved from the solids and the joints.
// They are held against each other at the same angle of the shaft and never at the nearest point.

import { h, kept, mark } from './dom.js';
import { writes } from './line.js';
import { way as ask } from './motionapi.js';
import { off, turn } from './motionpanel.js';
import { CONCLUDED, LOOK, REASONS } from './motionscan.js';
import { show } from './number.js';
import { between, graph, legend, plan, read, SORTS, standing } from './waydraw.js';

/** How long a content has to be looked at before its way is worked out, ms: it takes the kernel some
 * seconds, and what is still being typed goes first. */
const REST = 350;
/** How many ways are kept to go back and forth between. */
const KEPT = 6;

/** The ways of the contents that are looked at, each by the code of its content. Tells of `change`. */
export class Ways extends EventTarget {
  known = new Map();
  failed = new Map();
  asking = new Map();
  /** The content that is shown, and one that it is held beside, or null. */
  of = null;
  beside = null;

  /** `about` has `lane`, `version()` and `stale()`, as for the motion. */
  constructor(about) {
    super();
    this.about = about;
  }

  tell() {
    this.dispatchEvent(new Event('change'));
  }

  /** Goes over to the content `which`, `{ id, contentHash, of }`, with `beside` next to it. */
  follow(which, beside = null) {
    const now = [which, beside].filter(Boolean);
    Object.assign(this, { of: which, beside });
    for (const [key, mine] of this.asking) if (!now.some((w) => w.contentHash === key)) mine.abort();
    for (const w of now) if (!this.known.has(w.contentHash) && !this.failed.has(w.contentHash)) this.ask(w);
  }

  get(which) {
    return which ? this.known.get(which.contentHash) ?? null : null;
  }

  /** Asks anew for what is shown: a scan came to its end, or the asking had failed. */
  again() {
    if (!this.of) return;
    this.failed.delete(this.of.contentHash);
    this.ask(this.of, 0);
  }

  async ask(w, rest = REST, tries = 0) {
    const key = w.contentHash;
    this.asking.get(key)?.abort();
    const mine = new AbortController();
    this.asking.set(key, mine);
    const over = () => mine.signal.aborted || this.asking.get(key) !== mine;
    try {
      await new Promise((r) => setTimeout(r, rest));
      if (over()) return;
      const v = await ask(w.id, { version: this.about.version(), contentHash: key, ...w.of, drawn: true, lane: `${this.about.lane} way ${w === this.beside ? 'beside' : ''}` }, mine.signal);
      if (over() || v.contentHash !== key) return;
      this.known.set(key, { ...(v.way && read(v.way)), proof: v.proof, summary: v.summary ?? null, target: v.targetSha256, scope: v.scope ?? null, setting: v.setting ?? null });
      while (this.known.size > KEPT) this.known.delete(this.known.keys().next().value);
    } catch (e) {
      if (e.name === 'AbortError' || over()) return;
      if (['conflict', 'stale_content', 'superseded'].includes(e.code) && tries < 5) {
        if (e.code !== 'superseded') await Promise.resolve(this.about.stale()).catch(() => {});
        if (!over()) await this.ask(w, 200, tries + 1);
        return;
      }
      this.failed.set(key, e.message);
    } finally {
      if (this.asking.get(key) === mine) this.asking.delete(key);
    }
    this.tell();
  }
}

/** What is held against the target, each in a few words. */
export const CHECKS = {
  xyMax: 'Lệch XY lớn nhất',
  xyRms: 'Lệch XY trung bình bình phương',
  zMax: 'Lệch Z lớn nhất',
  zDrawing: 'Lệch khỏi mức vẽ khi đi nét',
  zClear: 'Độ cao thấp nhất khi chuyển',
  xyLifting: 'Lệch XY khi nhấc hoặc hạ',
  closing: 'Hở khi hết một vòng',
  turns: 'Khác nhau giữa ba vòng',
};
const NAMES = { nominal: 'Đường danh nghĩa so với mục tiêu', contact: 'Con lăn tựa đúng trên cam, chỗ gắn áp vào nhau' };
const lower = (t) => `${t.charAt(0).toLowerCase()}${t.slice(1)}`;
const word = (status) => (CONCLUDED[status] ?? CONCLUDED.BLOCKED)[1].split(' trên')[0].toLowerCase();

/** Of what a word on the way is one and of what it is none, as the server says it: the parts that move
 * and that nobody has held to anything, and each joint that nothing shows to be held. */
export function unjudged(scope, setting, named) {
  if (!scope) return null;
  const { says, notJudged, support } = scope;
  return h('section', { 'data-scope': scope.contentHash, 'data-not-judged': notJudged.map((n) => n.part).join(' '), 'data-unverified': support.map((s) => s.joint).join(' ') },
    notJudged.length > 0 && h('p', { class: 'hint caution', 'data-aside': '' }, mark('caution'), h('span', { text: `Còn ${notJudged.length} chi tiết chuyển động không được chấm: ${notJudged.map((n) => named(n.part)).join(', ')}.` })),
    h('details', { 'data-key': 'scope', open: false }, h('summary', { text: kept(`Đạt là nói về gì; ${support.length} khớp chưa kiểm chứng có gì giữ`) }),
      h('ul', { class: 'plain-list' }, ...[...says, ...(setting?.says ?? [])].map((t) => h('li', { text: t })))));
}

/** One layer of the proof, and why it stands so. */
function layer(id, l) {
  const [shape] = CONCLUDED[l.status] ?? CONCLUDED.BLOCKED;
  const why = l.codes.map((k) => REASONS[k] ?? k).join('; ');
  return h('p', { class: `verdict ${LOOK[shape]}`, 'data-layer': id, 'data-status': l.status }, mark(shape), h('span', {}, h('strong', { text: `${NAMES[id]}: ` }), `${word(l.status)}${why ? ` (${why})` : ''}`));
}

/** The table of what was held against the target. `go(angle, pair)` leads to where it is worst. */
export function checks(proof, go, pair = null) {
  const rows = Object.entries(CHECKS).filter(([id]) => proof.checks[id]).map(([id, name]) => {
    const c = proof.checks[id];
    const [shape] = CONCLUDED[c.status] ?? CONCLUDED.BLOCKED;
    const { at } = c;
    return h('tr', { 'data-check': id, 'data-status': c.status },
      h('th', { scope: 'row' }, h('span', { class: 'way-check' }, h('span', { class: LOOK[shape] }, mark(shape)), h('span', {}, name, typeof c.atMostMm === 'number' && h('small', { text: kept(`mọi góc: ${id === 'zClear' ? '≥' : '≤'} ${show(c.atMostMm, 4)}`) })))),
      h('td', { class: 'num', text: typeof c.worstMm === 'number' ? off(c.worstMm) : 'chưa có' }),
      h('td', { class: 'num', text: `${id === 'zClear' ? '≥' : '≤'} ${show(c.limitMm, 4)}` }),
      h('td', { class: 'num' }, at && go ? h('button', { type: 'button', class: 'link', 'data-go': at.angle, 'data-key': `go way ${id}`, onclick: () => go(at.angle, pair), 'aria-label': `Tới góc ${turn(at.angle)}, chỗ tệ nhất của: ${name}`, text: turn(at.angle) }) : at ? turn(at.angle) : ''));
  });
  return h('table', { class: 'motion-table way-checks', id: 'way-checks' }, h('thead', {}, h('tr', {}, ...['Điều được chấm, mm', 'Tệ nhất', 'Giới hạn', 'Ở góc'].map((t, k) => h('th', { scope: 'col', class: k ? 'num' : '', text: t })))), h('tbody', {}, ...rows));
}

/** What the server says of the checks that do not hold: which an angle breaks, and which only the
 * proof has no room for. Its words keep the figure and the limit apart however near they are. */
export function openly(summary) {
  const all = (summary?.checks ?? []).filter((c) => ['broken', 'unproved'].includes(c.stands));
  return all.length ? h('ul', { class: 'faults', id: 'way-open' }, ...all.map((c) => h('li', { class: `fault ${c.stands === 'broken' ? 'is-error' : 'is-caution'}`, 'data-check': c.check, 'data-stands': c.stands }, mark(c.stands === 'broken' ? 'rule' : 'caution'),
    h('span', {}, h('strong', { text: c.stands === 'broken' ? 'Vi phạm: ' : 'Chưa chứng minh được: ' }), kept(c.says))))) : null;
}

/** Each segment with its own figures. */
export function bySegment(summary, go) {
  const { columns, rows } = summary?.segments ?? { rows: [] };
  if (!rows.length || !rows.some((r) => typeof r[columns.indexOf('zLeastMm')] === 'number')) return null;
  const line = (row) => {
    const r = Object.fromEntries(columns.map((c, k) => [c, row[k]]));
    const [shape] = CONCLUDED[{ held: 'PASS', broken: 'FAIL', unproved: 'INCONCLUSIVE' }[r.stands] ?? 'BLOCKED'];
    const far = (mm, at, name) => h('td', { class: 'num' }, off(mm), h('small', {}, go ? h('button', { type: 'button', class: 'link', 'data-go': at, 'data-key': `go segment ${r.id} ${name}`, onclick: () => go(at, null), 'aria-label': `Tới góc ${turn(at)}, nơi đoạn ${r.id} lệch ${name} nhiều nhất`, text: turn(at) }) : turn(at)));
    return h('tr', { 'data-segment': r.id, 'data-stands': r.stands },
      h('th', { scope: 'row' }, h('span', { class: 'way-check' }, h('span', { class: LOOK[shape] }, mark(shape)), h('span', {}, r.id, h('small', { text: kept(`${SORTS[r.kind] ?? r.kind}, ${show(r.from, 4)}–${turn(r.to)}`) })))),
      far(r.xyOffMm, r.xyOffAt, 'XY'), far(r.zOffMm, r.zOffAt, 'Z'),
      h('td', { class: 'num' }, show(r.zLeastMm, 4), h('small', { text: kept(`tới ${show(r.zMostMm, 4)}`) })));
  };
  return h('details', { 'data-key': 'way-segments', id: 'way-segments' }, h('summary', { text: `Từng đoạn (${rows.length})` }),
    h('table', { class: 'motion-table way-checks' }, h('thead', {}, h('tr', {}, ...['Đoạn', 'Lệch XY, mm', 'Lệch Z, mm', 'Độ cao Z, mm'].map((t, k) => h('th', { scope: 'col', class: k ? 'num' : '', text: t })))), h('tbody', {}, ...rows.map(line))));
}

/** What was found of each cam: how aslant it pushes, and whether the roller fits into its hollows. */
function cams(proof, go) {
  const all = (proof.cams ?? []).filter((c) => c.cam);
  if (!all.length) return null;
  const row = (c) => {
    const { worstDeg, atMostDeg, limitDeg, at } = c.pressureAngle ?? {};
    const hollow = c.wall?.leastHollowRadiusMm;
    return h('tr', { 'data-cam': c.cam }, h('th', { scope: 'row' }, c.cam, h('small', { text: `đẩy ${c.roller}` })),
      h('td', { class: 'num' }, typeof worstDeg === 'number' ? kept(`${show(worstDeg, 2)}°`) : 'chưa có', h('small', { text: kept(`${typeof atMostDeg === 'number' ? `≤ ${show(atMostDeg, 2)}°, ` : ''}giới hạn ${show(limitDeg, 2)}°`) })),
      h('td', { class: 'num' }, typeof hollow === 'number' ? kept(`${show(hollow, 2)} mm`) : 'không lõm', h('small', { text: kept(`con lăn ${show(c.rollerRadiusMm, 2)} mm`) })),
      h('td', { class: 'num' }, at && go ? h('button', { type: 'button', class: 'link', 'data-go': at.angle, 'data-key': `go cam ${c.cam}`, onclick: () => go(at.angle, [c.cam, c.roller]), 'aria-label': `Tới góc ${turn(at.angle)}, nơi ${c.cam} đẩy xiên nhất`, text: turn(at.angle) }) : ''));
  };
  // A roller of this workbench is held to its pin: nothing here turns it, and the word alone would say so.
  const ideal = h('p', { class: 'hint', id: 'way-rollers', text: 'Con lăn được tính như vật tì tròn lý tưởng, trượt không ma sát. Chưa mô phỏng nó quay tự do trên chốt, ma sát hay ổ lăn.' });
  return h('div', {}, h('table', { class: 'motion-table way-checks', id: 'way-cams' }, h('thead', {}, h('tr', {}, ...['Cam', 'Góc áp lực', 'Chỗ lõm hẹp nhất', 'Ở góc'].map((t, k) => h('th', { scope: 'col', class: k ? 'num' : '', text: t })))), h('tbody', {}, ...all.map(row))), ideal);
}

/** The cam that most of the error of the way comes from, with the roller it pushes, and by how much. */
export function blame(proof) {
  const p = (proof.problems ?? []).find((x) => x.code === 'path_off_target' && x.details?.cams?.length);
  const first = p?.details.cams[0];
  if (!first) return null;
  const roller = (proof.cams ?? []).find((c) => c.cam === first.cam)?.roller;
  return { cam: first.cam, mm: first.offMm, pair: roller ? [first.cam, roller] : null, problem: p };
}

/** The way of the tool among the results. */
export class WayPanel {
  /** `about` has `go(angle, pair)`, `angle()` that is shown, or null, `beside()`, the name of what is
   * held beside, `make()`, which looks for another mechanism for the target there is, and
   * `named(id)`, what a placed part is called. */
  constructor(ways, about) {
    Object.assign(this, { ways, about });
    this.host = h('div', { class: 'way' });
    this.make = writes(h('button', { type: 'button', class: 'plain small', id: 'way-make', onclick: () => about.make(), text: 'Tổng hợp lại cơ cấu…' }));
    this.node = h('section', { class: 'group', id: 'way' }, h('h3', { text: 'Đường của đầu công tác' }), this.host, this.make);
    this.parts = [];
  }

  draw() {
    const { ways, host } = this;
    this.node.hidden = !ways.of;
    if (!ways.of) return this.node;
    const w = ways.get(ways.of);
    const other = ways.get(ways.beside);
    const failed = ways.failed.get(ways.of.contentHash) ?? null;
    const name = this.about.beside();
    if (this.shown?.w !== w || this.shown.other !== other || this.shown.failed !== failed || this.shown.name !== name || this.shown.of !== ways.of.contentHash) {
      this.shown = { w, other, failed, name, of: ways.of.contentHash };
      const opened = new Set([...host.querySelectorAll('details[open]')].map((d) => d.dataset.key));
      host.replaceChildren(...this.told(w, other, failed, name).filter(Boolean));
      for (const d of host.querySelectorAll('details[data-key]')) d.open = opened.has(d.dataset.key);
    }
    this.mark();
    return this.node;
  }

  told(w, other, failed, name) {
    this.parts = [];
    this.now = null;
    if (!w) return [failed ? h('p', { class: 'why', id: 'way-failed', text: `Chưa giải được đường đi: ${failed}` }) : h('p', { class: 'mute', id: 'way-waits', text: 'Đang giải đường đi trên cả vòng…' }),
      failed && h('button', { type: 'button', class: 'plain small', onclick: () => this.ways.again(), text: 'Giải lại' })];
    const { proof } = w;
    const { go } = this.about;
    const worse = blame(proof);
    const state = h('div', { id: 'way-state', 'data-status': proof.layers.nominal.status }, layer('nominal', proof.layers.nominal), layer('contact', proof.layers.contact));
    if (!w.rows) return [state, ...(proof.problems ?? []).slice(0, 6).map((p) => h('p', { class: 'hint bad', 'data-code': p.code }, mark('rule'), h('span', { text: `${p.reason} ${p.remedy ?? ''}` }))), unjudged(w.scope, w.setting, this.about.named), this.beyond(proof)];
    this.parts = [
      plan(w, { other, go }),
      graph(w, { id: 'way-height', title: 'Cao độ Z, mm', lines: [['wanted is-any', (r) => r.wanted[2]], ['solved is-any', (r) => r.reached[2]]], go }),
      graph(w, { id: 'way-off-xy', title: 'Lệch XY, mm', lines: [['solved is-any', (r) => r.xy]], limit: w.limits.xyMax, zero: true, go }),
      graph(w, { id: 'way-off-z', title: 'Lệch Z, mm', lines: [['solved is-any', (r) => r.z]], limit: w.limits.zMax, zero: true, go }),
    ];
    this.now = h('p', { class: 'way-now', id: 'way-now' });
    const { worst, problems = [] } = proof;
    const apart = other?.rows && between(w, other);
    return [
      state,
      unjudged(w.scope, w.setting, this.about.named),
      worst && h('div', { class: 'way-worst' }, h('p', {}, 'Chỗ sát giới hạn nhất: ', h('span', { text: kept(`${lower(CHECKS[worst.check] ?? worst.check)} ${off(worst.mm)} mm, đoạn ${worst.at.segment.id}`) }),
        '.'),
      h('button', { type: 'button', class: 'plain small', id: 'way-worst', 'data-go': worst.at.angle, onclick: () => go(worst.at.angle, worse?.pair ?? null), text: `Tới góc ${turn(worst.at.angle)}` })),
      problems.length > 0 && h('ul', { class: 'faults', id: 'way-problems' }, ...problems.slice(0, 6).map((p) => h('li', { class: 'fault is-error', 'data-code': p.code }, mark('rule'), h('span', {}, `${p.reason} `, h('small', { text: p.remedy ?? '' }))))),
      this.parts[0].node,
      legend(w, other && name),
      apart && h('p', { id: 'way-apart' }, kept(`Hai đường giải ra xa nhau nhất ${off(apart.mm)} mm, cùng ở `), h('button', { type: 'button', class: 'link', 'data-go': apart.angle, onclick: () => go(apart.angle), text: turn(apart.angle) }), `. ${w.target === other.target ? 'Cùng một mục tiêu.' : 'Hai mục tiêu khác nhau.'}`),
      this.now,
      ...this.parts.slice(1).map((p) => p.node),
      checks(proof, go, worse?.pair ?? null),
      openly(w.summary),
      bySegment(w.summary, go),
      cams(proof, go),
      this.beyond(proof),
    ];
  }

  /** Whether the way of what is shown is still being worked out. */
  waited() {
    return Boolean(this.ways.of && this.ways.asking.has(this.ways.of.contentHash));
  }

  /** What stands against the way of what is shown, for the head of the results, or null. */
  against() {
    const { nominal, contact } = this.ways.get(this.ways.of)?.proof.layers ?? {};
    if (nominal?.status === 'FAIL') return ['Đầu công tác không đi đúng mục tiêu', 'Các khối dựng được. Xem chỗ lệch và cam gây ra ở phần Đường của đầu công tác.', true];
    if (contact?.status === 'FAIL') return ['Con lăn không tựa đúng trên cam hoặc có chỗ gắn hở', 'Các khối dựng được. Xem phần Đường của đầu công tác.', true];
    return null;
  }

  /** What none of this says. */
  beyond(proof) {
    const { intervals: open = [], degrees = 0 } = proof.unproved ?? {};
    return h('details', { 'data-key': 'way-beyond' }, h('summary', { text: open.length ? kept(`Còn ${open.length} khoảng, tổng ${show(degrees, 4)}°, chưa chứng minh được; và những gì chưa xét`) : 'Phần này chưa nói gì về' }),
      h('ul', { class: 'plain-list' },
        ...open.slice(0, 12).map(([a, b]) => h('li', { text: `Từ ${turn(a)} tới ${turn(b)}` })),
        h('li', { text: 'Lượng tử hóa của động cơ, sai lệch thời gian và mất bước: chưa có lệnh điều khiển nên chưa xét.' }),
        ...(proof.notChecked ?? []).map((t) => h('li', { text: t }))));
  }

  /** Puts the marks where the angle that is shown is. */
  mark() {
    const w = this.ways.get(this.ways.of);
    if (!w?.rows || !this.parts.length) return;
    const a = this.about.angle();
    const r = a === null ? null : w.near(a);
    if (this.row === r && this.marked === this.shown) return;
    [this.row, this.marked] = [r, this.shown];
    for (const p of this.parts) p.mark(r);
    this.now.replaceChildren(...(r ? standing(w, r).map((t) => h('span', { text: t })) : []));
  }
}
