// A declared model on the page: its figures are places in the model itself, and besides what every
// project has it can be locked against programs and has to be approved by a person before it is kept.

import { models } from './api.js';
import { DockSession, at } from './docksession.js';
import { line, making, since } from './line.js';
import { titled } from './modelresults.js';
import { content, edited, placeName, plainly } from './modeltext.js';

const SCHEMA = 'hsa.parametric-model/v1';

/** What `text` is: a project that was saved to a file, or a model alone, which begins a new one. */
async function brought(text) {
  let v;
  try {
    v = JSON.parse(text);
  } catch (e) {
    throw new Error(`Không đọc được JSON: ${e.message}`);
  }
  return v?.schema === SCHEMA ? models.create('Mô hình từ tệp', v) : models.import(text);
}

export class ModelSession extends DockSession {
  /** What was seen of the stored model last, to be held against what is typed. */
  base = null;

  constructor() {
    super({ ...models, import: brought, propose: (id, body, signal) => models.propose(id, { ...body, label: this.told(body.set) }, signal) });
  }

  /** What a change of the places in `set` is called in the project's history. */
  told(set) {
    const all = Object.entries(set ?? {}).map(([path, v]) => `${placeName(path, this.stored.draft.model)}: ${content(this.was(path))} → ${content(v)}`);
    return all.length > 3 ? `${all.slice(0, 2).join('; ')}; ${all.length - 2} chỗ khác` : all.join('; ');
  }

  /** The project `p` with the places its history names called as the tree calls them. */
  worded(p) {
    const say = (text) => plainly(text, p.draft.model);
    return { ...p, log: p.log.map((l) => ({ ...l, what: say(l.what) })), undo: p.undo.map(say), redo: p.redo.map(say) };
  }

  load(answer, typed, bad) {
    super.load(this.worded(answer), typed, bad);
  }

  meet(now) {
    return super.meet(this.worded(now));
  }

  of(project, path) {
    return at(project.draft.model, path);
  }
  /** The model as it is here. */
  get model() {
    const key = JSON.stringify([this.stored.contentHash, this.set]);
    if (this.made?.key !== key) this.made = { key, model: edited(this.stored.draft.model, this.set) };
    return this.made.model;
  }

  /** What stands at `path` as it is here. */
  now(path) {
    return at(this.model, path);
  }

  /** Puts `value` at `path`. Of a place and one within it only one is listed: the wider one has what
   * is typed in it, and takes the place of what was typed there before. */
  put(path, value) {
    const wide = Object.keys(this.set).find((p) => path.startsWith(`${p}.`) && this.set[p] !== null);
    if (wide) {
      const whole = edited(this.set[wide], { [path.slice(wide.length + 1)]: value ?? null });
      this.bad.delete(path);
      return super.put(wide, whole);
    }
    for (const p of [...Object.keys(this.set), ...this.bad.keys()]) {
      if (!p.startsWith(`${path}.`)) continue;
      delete this.set[p];
      this.bad.delete(p);
    }
    return super.put(path, value);
  }

  /** The problems as the panels read findings, beside what the server said. */
  found(e) {
    const findings = (e.problems ?? []).map((p) => ({ ...p, title: titled(p, this.model), message: p.reason, elements: [p.path], severity: p.severity === 'caution' ? 'caution' : 'rule' }));
    return { ...e, findings, status: e.status === 'invalid_model' ? 'invalid' : e.status };
  }

  tell() {
    if (this.fresh && !this.seen.proposal) this.base = this.seen;
    super.tell();
  }

  /** Looks at the stored model, where a change of it was looked at first. */
  async before() {
    const { id, stored: { contentHash } } = this;
    const seen = await this.seenOf({ proposal: null });
    if (this.id === id && seen.contentHash === contentHash && this.stored.contentHash === contentHash) this.base = seen;
  }

  /** What there is to see of `which`: `{ revision }`, `{ proposal }`, or neither for the draft. */
  async seenOf(which, signal) {
    const seen = await this.routes.look(this.id, { ...which, lane: `${this.lane} before` }, signal);
    return { ...seen, evaluation: this.found(seen.evaluation) };
  }

  /** Lets only this page change the place `path`, or lets programs do so again. */
  lock(path, on) {
    const { version, stored: { locks } } = this;
    const stored = (now) => now.locks.includes(path) === on;
    const all = on ? [...locks, path] : locks.filter((l) => l !== path);
    return this.write(async () => this.meet(await line.sure(on ? `khóa ${path}` : `mở khóa ${path}`, since(version, stored), () => this.routes.locks(this.id, version, all))));
  }

  /** Says yes to what `sheet` showed, and to nothing else. */
  approve(sheet) {
    const told = (now) => (sheet.of === 'draft' ? now : now.revisions.find((r) => r.id === sheet.of))?.approval;
    const stored = (now) => told(now)?.state === 'approved' && told(now).contentHash === sheet.contentHash;
    return this.write(async () => this.meet(await line.sure('lần duyệt vừa bấm', since(sheet.version, stored), () => this.routes.approve(this.id, sheet.ticket))));
  }

  copy() {
    return making(this.routes.list, () => this.routes.create(`${this.stored.name} (bản của trang này)`.slice(0, 80), this.model));
  }
}
