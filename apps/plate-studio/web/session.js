// The project on the bench: its draft, the steps back and forward, and the three things kept in
// step with it by the server: the review, the solid and the saved file. Nothing here works out
// geometry. An answer counts only if it is about the draft as it stands.

import { api, ApiError } from './api.js';
import { exported, line, since } from './line.js';

const copy = (v) => structuredClone(v);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const REVIEW_PAUSE = 60;
const BUILD_PAUSE = 260;
const SAVE_PAUSE = 450;
const HISTORY = 100;
/** What of a draft is somebody's work. The rest says which milestones it goes with. */
const work = (d) => [d.spec, d.locks, d.note];

/** Reads or writes `spec` at a path such as `b.pitchX`. */
export const at = (spec, path) => path.split('.').reduce((o, k) => o[k], spec);
export function put(spec, path, value) {
  const keys = path.split('.');
  const last = keys.pop();
  keys.reduce((o, k) => o[k], spec)[last] = value;
}

export class Session extends EventTarget {
  /** This page's lane: its newer build takes the place of its older one. */
  lane = crypto.randomUUID();
  request = 0;
  saving = Promise.resolve();

  /** Puts the server's project on the bench. */
  load(answer) {
    this.id = answer.id;
    this.take(answer);
    this.draft = copy(answer.project.draft);
    this.base = answer.project.draft;
    this.theirs = null;
    this.undo = copy(answer.history.undo);
    this.redo = copy(answer.history.redo);
    this.step = null;
    this.badInputs = new Map();
    this.evaluation = null;
    this.fresh = false;
    this.reviewError = null;
    this.solid = { state: 'waiting' };
    this.lastSolid = null;
    this.preview = null;
    this.selected = null;
    this.unsaved = false;
    this.waits = false;
    this.save = { state: 'saved', at: answer.savedAt };
    clearTimeout(this.saveTimer);
    this.changed({ quiet: true });
  }

  /** Takes over what only the server changes. */
  take(answer) {
    this.version = answer.version;
    this.project = answer.project;
    this.approval = answer.approval;
    this.states = new Map(answer.revisionStates.map((r) => [r.id, r]));
  }

  tell(what) {
    this.dispatchEvent(new CustomEvent('change', { detail: what }));
  }

  revision(id) {
    return this.project.revisions.find((r) => r.id === id) ?? null;
  }

  /** The saved revision that is exactly the draft, the newest of them. */
  get savedAs() {
    if (!this.fresh || !this.evaluation) return null;
    return this.project.revisions.findLast((r) => r.contentHash === this.evaluation.contentHash) ?? null;
  }

  get passes() {
    const e = this.evaluation;
    return this.fresh && this.badInputs.size === 0 && e !== null && e.inputOk && e.shapeOk && e.rulesOk;
  }

  /** Whether a person has said yes to the draft as it stands on this page. */
  get approved() {
    return !this.dirty && this.fresh && this.approval.state === 'approved' && this.approval.contentHash === this.evaluation?.contentHash;
  }

  /** Whether the revision `r` carries what is needed to make a package of it. */
  mayExport(r) {
    return this.states.get(r.id).approval.state === 'approved';
  }

  /** What is to be done here next on the way to a package: `keep`, `approve`, or nothing. */
  get next() {
    if (this.savedAs) return this.mayExport(this.savedAs) ? null : 'approve';
    return this.approved ? 'keep' : 'approve';
  }

  /** Why no package can go to the shop now, or null where one can. */
  get exportBlock() {
    if (this.badInputs.size > 0) return 'Có ô nhập chưa đọc được';
    if (this.reviewError) return 'Chưa soát được';
    if (!this.fresh) return 'Đang soát thay đổi';
    const n = this.evaluation.findings.filter((f) => ['input', 'geometry', 'rule'].includes(f.severity)).length;
    if (n > 0) return `Bị chặn, còn ${n} chỗ chưa đạt`;
    if (this.solid.state === 'failed') return 'Bị chặn, chưa dựng được khối';
    if (this.solid.state !== 'ok') return 'Đang dựng khối';
    if (this.next === 'keep') return 'Lưu mốc trước khi xuất';
    if (this.next === 'approve') return this.savedAs ? `Duyệt ${this.savedAs.id} trước khi xuất` : 'Duyệt số trước khi xuất';
    return null;
  }

  // Editing. A step starts at the first change and ends when the user leaves the field, so typing
  // a number is one step back, not one a key.

  begin(label) {
    this.step ??= {
      label,
      spec: copy(this.draft.spec),
      locks: copy(this.draft.locks),
      parent: this.draft.parent,
    };
  }

  /** The steps back, with the one being typed. */
  get steps() {
    const typed = this.step && !same([this.step.spec, this.step.locks], [this.draft.spec, this.draft.locks]);
    return typed ? [...this.undo, this.step] : this.undo;
  }

  commit() {
    if (!this.step) return;
    const steps = this.steps;
    if (steps !== this.undo) {
      this.undo = steps.slice(-HISTORY);
      this.redo = [];
    }
    this.step = null;
    this.tell('history');
  }

  /** One whole change: `edit` works on the draft's spec and locks. */
  change(label, edit) {
    this.commit();
    this.begin(label);
    edit(this.draft);
    this.commit();
    this.changed();
  }

  /** A change still being typed. */
  type(label, edit) {
    this.begin(label);
    edit(this.draft);
    this.changed();
  }

  badInput(path, message) {
    if (message === null) {
      if (!this.badInputs.delete(path)) return;
    } else {
      this.badInputs.set(path, message);
    }
    this.tell('inputs');
    // What was being typed is gone again, and with it all that kept the page from the latest.
    queueMicrotask(() => {
      if (this.theirs && !this.dirty) this.load(this.theirs);
    });
  }

  walk(from, to) {
    this.commit();
    const step = this[from].at(-1);
    if (!step) return;
    this[from] = this[from].slice(0, -1);
    this[to] = [
      ...this[to],
      { label: step.label, spec: copy(this.draft.spec), locks: copy(this.draft.locks), parent: this.draft.parent },
    ];
    this.draft.spec = copy(step.spec);
    this.draft.locks = copy(step.locks);
    this.draft.parent = step.parent;
    this.badInputs.clear();
    this.changed({ fields: true });
  }

  back() {
    this.walk('undo', 'redo');
  }

  forward() {
    this.walk('redo', 'undo');
  }

  setBaseline(id) {
    this.draft.baseline = id;
    this.changed();
  }

  setNote(text) {
    this.draft.note = text;
    this.scheduleSave();
  }

  /** The draft changed: what is known about it is out of date from this moment. */
  changed({ quiet = false, fields = false } = {}) {
    this.request += 1;
    this.fresh = false;
    this.reviewError = null;
    this.preview = null;
    if (this.solid.state !== 'ok' || !quiet) this.solid = { state: 'waiting' };
    clearTimeout(this.reviewTimer);
    clearTimeout(this.buildTimer);
    this.reviewTimer = setTimeout(() => this.review(this.request), quiet ? 0 : REVIEW_PAUSE);
    if (!quiet) this.scheduleSave();
    this.tell(fields || quiet ? 'fields' : 'draft');
  }

  async review(request) {
    const base = this.revision(this.draft.baseline);
    this.reviewing?.abort();
    this.reviewing = new AbortController();
    try {
      const a = await api.evaluate(
        {
          requestId: request,
          spec: this.draft.spec,
          locks: this.draft.locks,
          baseline: base && { label: base.id, spec: base.spec },
        },
        this.reviewing.signal,
      );
      if (a.requestId !== this.request) return;
      this.evaluation = a.evaluation;
      this.fresh = true;
      if (this.selected && !this.finding(this.selected) && !this.hole(this.selected)) this.selected = null;
      const { inputOk, shapeOk } = a.evaluation;
      const { contentHash } = a.evaluation;
      if (inputOk && shapeOk && this.lastSolid?.contentHash === contentHash) {
        // Only what it is compared with or what may be tried has changed: this is the solid of it.
        this.solid = this.lastSolid;
      } else if (inputOk && shapeOk) {
        this.buildTimer = setTimeout(() => this.build(request, contentHash), BUILD_PAUSE);
      } else {
        this.solid = { state: 'none' };
      }
      this.tell('review');
    } catch (e) {
      if (e.name === 'AbortError' || request !== this.request) return;
      this.reviewError = e.message;
      this.reviewCut = e.code === 'offline';
      this.tell('review');
    }
  }

  async build(request, contentHash) {
    this.building?.abort();
    this.building = new AbortController();
    this.solid = { state: 'building' };
    this.tell('solid');
    for (let tries = 0; ; tries += 1) {
      try {
        const a = await api.build({ requestId: request, lane: this.lane, spec: this.draft.spec }, this.building.signal);
        if (a.requestId !== this.request || a.contentHash !== contentHash) return;
        this.solid = { state: 'ok', ...a };
        this.lastSolid = this.solid;
        break;
      } catch (e) {
        if (e.name === 'AbortError' || request !== this.request) return;
        if (e.code === 'busy' && tries < 5) {
          await wait(300 * (tries + 1));
          if (request !== this.request) return;
          continue;
        }
        this.solid = { state: 'failed', message: e.message };
        break;
      }
    }
    this.tell('solid');
  }

  // Choosing. A finding is chosen by its key, a hole by its id.

  finding(key) {
    return this.evaluation?.findings.find((f) => f.key === key) ?? null;
  }

  hole(id) {
    return this.evaluation?.holes.find((x) => x.id === id) ?? null;
  }

  /** The holes to point out for what is chosen. */
  get pointed() {
    const f = this.selected && this.finding(this.selected);
    if (f) return f.holes;
    return this.selected ? [this.selected] : [];
  }

  select(key) {
    this.selected = key;
    this.tell('selection');
  }

  show(candidate) {
    this.preview = candidate;
    this.selected = null;
    this.tell('preview');
  }

  apply(candidate) {
    this.change(candidate.label, (d) => {
      d.spec = copy(candidate.spec);
    });
    this.tell('fields');
  }

  /** Puts a revision's plate on the bench, to go on from it. The revision stays as it is. */
  goFrom(r) {
    this.change(`Mở ${r.id} để sửa tiếp`, (d) => {
      d.spec = copy(r.spec);
      d.locks = copy(r.locks);
      d.parent = r.id;
    });
    this.tell('fields');
  }

  // Keeping. Writes go one after another, each on the version the one before it left.

  body() {
    return {
      version: this.version,
      draft: this.draft,
      history: { undo: this.steps.slice(-HISTORY), redo: this.step ? [] : this.redo },
    };
  }

  scheduleSave() {
    this.unsaved = true;
    this.waits = false;
    // At odds with what is on disk, nothing is written until the user has said which goes on.
    if (this.theirs) return this.tell('save');
    this.save = { state: 'dirty' };
    clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(() => this.flush().catch(() => {}), SAVE_PAUSE);
    return this.tell('save');
  }

  queue(work) {
    const next = this.saving.catch(() => {}).then(work);
    this.saving = next;
    return next;
  }

  /** Writes the draft if it has changed since the last write. */
  flush() {
    clearTimeout(this.saveTimer);
    return this.queue(async () => {
      if (!this.unsaved) return;
      if (this.theirs) throw this.apart();
      this.unsaved = false;
      this.waits = false;
      this.save = { state: 'saving' };
      this.tell('save');
      let sent;
      try {
        const a = await this.onLatest(() => {
          sent = copy(this.draft);
          const stored = (now) => same(work(now.project.draft), work(sent));
          return line.sure('bản nháp vừa gửi', since(this.version, stored), () => api.saveDraft(this.id, this.body()));
        }, true);
        this.version = a.version;
        this.approval = a.approval;
        this.base = sent;
        // What was typed while this write was on its way is not in it.
        this.save = this.unsaved ? { state: 'dirty' } : { state: 'saved', at: a.savedAt };
        // Whether these figures are approved came with the answer, and is shown beside them.
        this.tell(this.unsaved ? 'save' : 'project');
      } catch (e) {
        this.unsaved = true;
        // Not written for want of the program, or perhaps written: that goes out again only as the
        // user says so, or goes on.
        this.waits = ['offline', 'held', 'restarted'].includes(e.code);
        if (e.unsure) this.sent = sent;
        if (!this.theirs) this.save = { state: 'failed', message: e.message };
        this.tell('save');
        throw e;
      }
    });
  }

  // Others work on the same project: an agent, another window. Their change shows here at once
  // where nothing is lost by it. Where it would undo work done here, both are kept and the user
  // says which goes on.

  /** Whether there is something here that is not on disk. */
  get dirty() {
    return this.unsaved || this.badInputs.size > 0;
  }

  /**
   * Does `write`, once more if it was behind on something that takes nothing away from this page,
   * whose own work is `mine`.
   */
  async onLatest(write, mine = this.dirty) {
    try {
      return await write();
    } catch (e) {
      if (!['conflict', 'changed_outside'].includes(e.code)) throw e;
      if (this.meet(await api.open(this.id), mine) === 'apart') throw this.apart();
      // Another program is at the file: it is read again, and written again only as the user says so.
      if (e.code === 'changed_outside') throw e;
      return write();
    }
  }

  apart() {
    return new ApiError(409, 'conflict', 'Dự án đã được sửa ở nơi khác. Hãy chọn bản nào đi tiếp trước đã.');
  }

  /** Takes over what was changed elsewhere: `taken`, `kept` where the draft is as it was, `apart`. */
  refresh() {
    const { id } = this;
    return this.queue(async () => {
      const a = await api.open(id);
      if (this.id !== id || a.version <= (this.theirs ?? this).version) return null;
      return this.meet(a, this.dirty);
    });
  }

  /**
   * Reads the project again after the line was down, whatever its version says: another file may
   * have been put in its place. The answer is for the line: how it stood here, how it is now, and
   * what became of `lost`, a write whose answer never came.
   */
  reread(lost) {
    const { id } = this;
    return this.queue(async () => {
      const now = await api.open(id);
      if (this.id !== id) return null;
      const known = this.theirs ?? { version: this.version, approval: this.approval, project: { draft: this.base } };
      const from = { version: known.version, code: known.approval.contentHash };
      const to = { id, version: now.version, code: now.approval.contentHash };
      const equal = same(work(now.project.draft), work(known.project.draft));
      const stored = lost ? await lost.stored(now) : null;
      if (this.sent && stored) {
        // It is this page's own: what was typed since is all that is not in it.
        this.base = this.sent;
        this.unsaved = !same(work(this.draft), work(this.sent));
      }
      this.sent = null;
      const met = this.meet(now, this.dirty);
      if (met === 'apart') this.save.found = true;
      // What was said of the silence is no longer so, though neither was done yet.
      if (this.waits && this.save.state === 'failed') {
        this.save = { state: 'failed', message: 'Bản này còn ở trang, chưa ghi vào kho.' };
        this.tell('save');
      }
      if (this.reviewError && this.reviewCut) {
        this.reviewError = 'Đã nối lại. Số liệu này chưa được soát.';
        this.tell('review');
      }
      const left = {
        apart: 'Bản đang sửa ở trang này còn nguyên và chưa ghi: chọn bản nào đi tiếp ở góc trên.',
        kept: this.dirty ? 'Bản đang sửa ở trang này chưa ghi: bấm “Thử lại” ở góc trên để ghi.' : null,
        taken: 'Trang đã chuyển sang số trong kho.',
      }[met];
      return { from, to, same: equal && from.version === to.version && from.code === to.code, stored, left };
    });
  }

  /** Brings the project as it now is on disk together with the page, whose own work is `mine`. */
  meet(answer, mine) {
    const now = answer.project.draft;
    if (!same(work(now), work(this.base))) {
      if (!mine) {
        this.load(answer);
        return 'taken';
      }
      clearTimeout(this.saveTimer);
      this.theirs = answer;
      this.save = { state: 'conflict', by: answer.log.at(-1)?.by };
      this.tell('save');
      return 'apart';
    }
    if (!mine) {
      this.undo = copy(answer.history.undo);
      this.redo = copy(answer.history.redo);
      this.save = { state: 'saved', at: answer.savedAt };
    }
    this.goOn(answer);
    return 'kept';
  }

  /** Goes on with the draft here from the project as it now is on disk. */
  goOn(answer) {
    const now = answer.project.draft;
    const { parent, baseline } = this.draft;
    // The milestones the figures go with may be new.
    if (parent === this.base.parent) this.draft.parent = now.parent;
    if (baseline === this.base.baseline) this.draft.baseline = now.baseline;
    this.take(answer);
    this.base = now;
    if (this.theirs) {
      this.theirs = null;
      this.save = { state: 'dirty' };
      if (this.unsaved) this.scheduleSave();
    }
    if (this.draft.baseline !== baseline) this.reviewAgain();
    this.tell('project');
  }

  /** The same figures, compared with another milestone. */
  reviewAgain() {
    this.request += 1;
    this.fresh = false;
    clearTimeout(this.reviewTimer);
    clearTimeout(this.buildTimer);
    this.reviewTimer = setTimeout(() => this.review(this.request), 0);
  }

  /** Puts the work done here on top of what others made of the project, as one step to go back. */
  putOnTop() {
    const { project, history } = this.theirs;
    const { spec, locks, parent } = project.draft;
    this.step = null;
    this.undo = [...copy(history.undo), { label: 'Đưa bản sửa ở trang này lên trên', spec: copy(spec), locks: copy(locks), parent }].slice(-HISTORY);
    this.redo = [];
    this.unsaved = true;
    this.goOn(this.theirs);
  }

  /** The last chance to write, as the page goes away. */
  leave() {
    if (this.unsaved && !this.theirs && !this.waits && !line.held) {
      api.saveDraft(this.id, this.body(), true).catch(() => {});
    }
  }

  async saveRevision(name) {
    this.commit();
    if (!this.fresh || !this.evaluation) throw new ApiError(0, 'stale', 'Đang soát thay đổi. Thử lại sau giây lát.');
    const { contentHash } = this.evaluation;
    clearTimeout(this.saveTimer);
    await this.queue(async () => {
      if (this.theirs) throw this.apart();
      const was = this.save;
      const seen = this.request;
      this.save = { state: 'saving' };
      this.tell('save');
      let a;
      let sent;
      try {
        a = await this.onLatest(() => {
          if (this.request !== seen) throw new ApiError(409, 'stale', 'Số liệu vừa được sửa ở nơi khác và trang đã cập nhật. Xem lại rồi lưu mốc.');
          const had = this.project.revisions.length;
          const stored = (now) => now.project.revisions.slice(had).some((r) => r.name === name && r.contentHash === contentHash);
          sent = copy(this.draft);
          return line.sure(`mốc “${name}”`, since(this.version, stored), () => api.saveRevision(this.id, { ...this.body(), name, contentHash }));
        });
      } catch (e) {
        // A refused name leaves the draft as it was.
        if (this.save.state === 'saving') this.save = was;
        if (e.unsure) this.sent = sent;
        if (this.unsaved && line.held) {
          this.waits = true;
          this.save = { state: 'failed', message: e.message };
        } else if (this.unsaved) this.scheduleSave();
        this.tell('save');
        throw e;
      }
      this.unsaved = false;
      this.waits = false;
      this.take(a);
      this.draft.parent = a.project.draft.parent;
      this.draft.baseline = a.project.draft.baseline;
      this.draft.note = a.project.draft.note;
      this.base = a.project.draft;
      this.save = { state: 'saved', at: a.savedAt };
    });
    this.tell('project');
  }

  async rename(name) {
    await this.flush();
    await this.queue(async () => {
      const rename = () => line.sure(`tên “${name}”`, since(this.version, (now) => now.project.name === name), () => api.rename(this.id, this.version, name));
      this.take(await this.onLatest(rename));
    });
    this.tell('project');
  }

  /** The package of revision `r`, and whether the project could note that it was made. */
  async exportPackage(r) {
    await this.flush();
    return this.queue(async () => {
      const pack = () => api.exportPackage(this.id, { version: this.version, revision: r.id, contentHash: r.contentHash });
      const noted = exported(this.project.exports, r.id, (now) => now.project.exports);
      const made = await this.onLatest(() => line.sure(`lần xuất hồ sơ mốc ${r.id}`, noted, pack));
      const version = Number(made.headers.get('X-Project-Version'));
      if (version > 0) {
        const a = await api.open(this.id);
        this.take(a);
      }
      this.tell('project');
      return { ...made, noted: version > 0 };
    });
  }
}
