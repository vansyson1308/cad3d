// One project made of several solids on the page: a LightDock, a digit or a declared model. What is
// typed here is a list of changes on top of the version that was read: it is put forward to the
// server, which examines it and builds it while nothing is stored, and it is written only when the
// user says so, and only onto that very version. If the project is changed elsewhere meanwhile, what
// was typed stays, and the user says what goes on.

import { ApiError, docks } from './api.js';
import { exported, line, making, since } from './line.js';

export const at = (o, path) => path.split('.').reduce((v, k) => v?.[k], o);
export const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** Every figure of `spec` and `locks` by its path. */
export function leaves(spec, locks = {}) {
  const out = {};
  for (const [group, fields] of Object.entries({ ...spec, locks })) {
    for (const [name, v] of Object.entries(fields)) out[`${group}.${name}`] = v;
  }
  return out;
}

/** Tells of `change` whenever something of it is other than before. */
export class DockSession extends EventTarget {
  /** The project as last read. */
  stored = null;
  /** What is typed here and not stored, by path. */
  set = {};
  /** Fields that hold no number, with why. */
  bad = new Map();
  /** What is seen of the figures as they are here: `waiting`, `ok` or `failed`. */
  seen = { state: 'waiting' };
  /** The project as it is now, where it was changed elsewhere under what is typed here. */
  theirs = null;
  writing = false;
  lane = Math.random().toString(36).slice(2);
  asked = 0;

  /** `routes` are those of its kind of project. */
  constructor(routes = docks) {
    super();
    this.routes = routes;
  }

  get id() {
    return this.stored?.id ?? null;
  }
  get version() {
    return this.stored.version;
  }
  get dirty() {
    return Object.keys(this.set).length > 0 || this.bad.size > 0;
  }
  /** The figure at `path` of `project` as it is stored. */
  of(project, path) {
    return path.startsWith('locks.') ? at(project.draft, path) : at(project.draft.spec, path);
  }
  /** The figure at `path` as it is here. */
  value(path) {
    return path in this.set ? this.set[path] : this.was(path);
  }
  /** What of it is stored. */
  was(path) {
    return this.of(this.stored, path);
  }
  /** What the server found, as the panels read it. */
  found(evaluation) {
    return evaluation;
  }
  /** Whether what is seen is what is typed. */
  get fresh() {
    return this.seen.state === 'ok' && this.seen.for === this.asked;
  }
  get evaluation() {
    return this.seen.evaluation ?? null;
  }

  tell() {
    this.dispatchEvent(new Event('change'));
  }

  /** Goes on from the project `answer`; what was typed is let go, but for `typed` and `bad`. */
  load(answer, typed = {}, bad = new Map()) {
    this.stored = answer;
    this.set = {};
    for (const [path, v] of Object.entries(typed)) if (!same(v, this.was(path))) this.set[path] = v;
    this.bad = bad;
    this.theirs = null;
    this.dispatchEvent(new Event('load'));
    this.examine(0);
  }

  put(path, value) {
    this.bad.delete(path);
    if (same(value, this.was(path))) delete this.set[path];
    else this.set[path] = value;
    this.examine();
  }

  /** Marks the field at `path` as holding no number. */
  spoil(path, why) {
    this.bad.set(path, why);
    this.examine();
  }

  drop() {
    if (this.theirs) return this.load(this.theirs);
    this.set = {};
    this.bad.clear();
    this.dispatchEvent(new Event('load'));
    this.examine(0);
    return undefined;
  }

  /** Has the server look at the figures as they are here, once the typing rests. */
  examine(rest = 250) {
    clearTimeout(this.timer);
    this.asking?.abort();
    this.asked += 1;
    if (this.seen.state !== 'waiting') this.seen = { ...this.seen, state: 'waiting' };
    this.tell();
    // Nothing can be put forward onto a version that is gone, or about to be.
    if (this.theirs || this.bad.size || this.writing) return;
    this.timer = setTimeout(() => this.ask(this.asked), rest);
  }

  async ask(number) {
    const mine = new AbortController();
    this.asking = mine;
    const { id, version } = this;
    try {
      let proposal = null;
      if (Object.keys(this.set).length) {
        const body = { version, set: this.set, lane: this.lane };
        proposal = (await this.routes.propose(id, body, mine.signal)).proposal;
      }
      const seen = await this.routes.look(id, { proposal: proposal?.id ?? null, lane: this.lane }, mine.signal);
      if (number !== this.asked) return;
      // The project moved on before this page heard: what was seen is not what stands here.
      if (!proposal && seen.version !== version) {
        await this.refresh();
        if (number === this.asked) this.examine(0);
        return;
      }
      this.seen = { state: 'ok', for: number, proposal, ...seen, evaluation: this.found(seen.evaluation) };
    } catch (e) {
      if (e.name === 'AbortError' || number !== this.asked) return;
      if (e.code === 'conflict') return void this.refresh();
      if (e.code === 'noChange') {
        this.set = {};
        return void this.examine(0);
      }
      // Another request of this page came later, or the kernel was asked for something else first.
      if (e.code === 'superseded') return void this.examine();
      this.seen = { state: 'failed', for: number, message: e.message, code: e.code, evaluation: this.found({ findings: [], ...e.more, status: e.code }) };
    }
    this.tell();
  }

  /** Does `write` with the page's writes one at a time. */
  async write(work) {
    if (this.writing) throw new ApiError(409, 'busy', 'Đang lưu thay đổi trước. Thử lại sau giây lát.');
    this.writing = true;
    this.tell();
    try {
      return await work();
    } catch (e) {
      if (['conflict', 'changed_outside'].includes(e.code)) await this.refresh();
      throw e;
    } finally {
      this.writing = false;
      if (this.seen.state === 'waiting') this.examine(0);
      else this.tell();
    }
  }

  /** Goes on from what `asked` answers. What is typed while it is on its way stays typed. */
  async take(asked) {
    const [set, bad] = [{ ...this.set }, new Map(this.bad)];
    const answer = await asked;
    const typed = Object.entries(this.set).filter(([path, v]) => !(path in set) || !same(v, set[path]));
    // A figure put back to what was stored is one typed too.
    for (const path of Object.keys(set)) if (!(path in this.set) && !this.bad.has(path)) typed.push([path, this.was(path)]);
    const spoilt = [...this.bad].filter(([path, why]) => bad.get(path) !== why);
    this.load(answer, Object.fromEntries(typed), new Map(spoilt));
  }

  /** Stores what is typed, as it was examined. */
  apply() {
    return this.write(async () => {
      if (!this.fresh || !this.seen.proposal) throw new ApiError(409, 'busy', 'Chưa soát xong thay đổi này.');
      await this.take(this.applied(this.seen.proposal.id, 'thay đổi vừa áp dụng'));
    });
  }

  /** Applies the proposal `id`, which the project lists with the change it made. */
  applied(id, what) {
    const { version } = this;
    const stored = (now) => now.log.some((l) => l.version > version && l.key === id);
    return line.sure(what, since(version, stored), () => this.routes.apply(this.id, version, id));
  }

  step(forward) {
    const { version } = this;
    const [from, way] = [forward ? 'redo' : 'undo', forward ? 'bước làm lại' : 'bước hoàn tác'];
    const left = this.stored[from].length - 1;
    const stored = (now) => now.version === version + 1 && now[from].length === left;
    return this.write(() => this.take(line.sure(way, since(version, stored), () => this.routes.step(this.id, version, forward))));
  }

  rename(name) {
    const { version } = this;
    const stored = (now) => now.name === name;
    return this.write(() => this.take(line.sure(`tên “${name}”`, since(version, stored), () => this.routes.rename(this.id, version, name))));
  }

  /**
   * Freezes the stored draft, if it is still the one whose `contentHash` the user looked at: the id
   * of the revision.
   */
  keep(name, contentHash) {
    return this.write(async () => {
      const { version } = this;
      if (this.stored.contentHash !== contentHash) throw new ApiError(409, 'stale', 'Số liệu vừa được sửa ở nơi khác. Đóng hộp này và xem lại trước khi lưu mốc.');
      const had = this.stored.revisions.length;
      const stored = (now) => now.revisions.slice(had).some((r) => r.name === name && r.contentHash === contentHash);
      const asked = line.sure(`mốc “${name}”`, since(version, stored), () => this.routes.saveRevision(this.id, { version, name, contentHash }));
      await this.take(asked);
      return (await asked).saved.revision;
    });
  }

  async back(revision) {
    return this.write(async () => {
      const { version } = this;
      const back = this.routes.propose(this.id, { version, from: revision });
      await this.take(back.then(({ proposal }) => this.applied(proposal.id, `lần quay về ${revision}`)));
    });
  }

  /** The package of the revision `r`, asked for with `more` where its kind needs it. */
  async exportPackage(r, more = {}) {
    const noted = exported(this.stored.exports, r.id, (now) => now.exports);
    const f = await line.sure(`lần xuất hồ sơ mốc ${r.id}`, noted, () => this.routes.exportPackage(this.id, { revision: r.id, contentHash: r.contentHash, ...more }));
    if (!this.dirty) await this.refresh();
    return f;
  }

  /** Reads the project again: `taken`, or `apart` where something typed here is in the way. */
  async refresh() {
    const { id } = this;
    const now = await this.routes.open(id);
    return this.id === id ? this.meet(now) : null;
  }

  /** The same with the project as it is `now` at hand. */
  meet(now) {
    if (now.version <= (this.theirs ?? this.stored).version) return null;
    if (same(now.draft, this.stored.draft)) {
      // Only a revision, an export or the name: what is typed goes on from there.
      this.stored = now;
      if (this.dirty) this.examine(0);
      else this.tell();
      return 'kept';
    }
    if (this.dirty) {
      this.theirs = now;
      this.examine();
      return 'apart';
    }
    this.load(now);
    return 'taken';
  }

  /**
   * Reads the project again after the line was down, whatever its version says: another file may
   * have been put in its place. The answer is for the line: how it stood here, how it is now, and
   * what became of `lost`, a write whose answer never came.
   */
  async reread(lost) {
    const { id } = this;
    const now = await this.routes.open(id);
    if (this.id !== id) return null;
    const known = this.theirs ?? this.stored;
    const [from, to] = [known, now].map((p) => ({ id, version: p.version, code: p.contentHash }));
    const equal = same(now.draft, known.draft);
    const stored = lost ? await lost.stored(now) : null;
    let left = null;
    if (stored === true || same(now.draft, this.stored.draft) || !this.dirty) {
      // What is typed goes on from there, but for what is stored of it.
      if (stored === true || !equal) this.load(now, this.set, this.bad);
      else {
        this.stored = now;
        this.theirs = null;
      }
      if (this.dirty) left = 'Những số đang gõ còn nguyên và chưa áp dụng.';
    } else {
      this.theirs = now;
      left = 'Những số đang gõ còn nguyên và chưa áp dụng: bấm “So sánh…” để chọn bản nào đi tiếp.';
    }
    // A proposal is onto the version it was made for.
    if (this.dirty || !this.fresh) this.examine(0);
    return { from, to, same: equal && from.version === to.version && from.code === to.code, stored, left };
  }

  /** Lays what was typed here on top of the project as it now is. */
  onTop() {
    const mine = this.set;
    const now = this.theirs;
    this.stored = now;
    this.theirs = null;
    this.bad.clear();
    this.set = {};
    for (const [path, v] of Object.entries(mine)) if (!same(v, this.was(path))) this.set[path] = v;
    this.dispatchEvent(new Event('load'));
    this.examine(0);
  }

  /** A project of its own with the figures as they are here. */
  copy() {
    const all = { ...leaves(this.stored.draft.spec, this.stored.draft.locks), ...this.set };
    return making(this.routes.list, () => this.routes.create(`${this.stored.name} (bản của trang này)`.slice(0, 80), all));
  }
}
