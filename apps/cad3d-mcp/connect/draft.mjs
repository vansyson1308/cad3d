// The proof by a draft, where the codes of the runs cannot decide: one side makes a new project under a
// name that nobody can have used, and the others open it by its id. A store that was copied before
// holds all that was there before, and not this one. Then one figure is changed and taken back, and
// every side has to see both. No project but that one is opened, and it stays in the store as a draft:
// no tool deletes, and nobody approves or exports anything here.

import { randomBytes } from 'node:crypto';

import { MISMATCH, SAME } from './judge.mjs';
import { trouble } from './trouble.mjs';

/** A name for a trial that says what it is, and that no project had before. */
export const trialName = () => `Nháp thử kết nối ${randomBytes(8).toString('hex')}`;

const short = (p) => p && { version: p.version, contentHash: p.contentHash };

/**
 * `maker` and `changer` are clients that may write, and may be one; `others` are any sides. The verdict
 * is as of `sameSession`: `SAME` where all saw all, `MISMATCH` where one did not have the draft. That
 * one side has it and shows something else is a fault, and is thrown.
 */
export async function byDraft(maker, others, changer = maker, name = trialName()) {
  const made = await maker.call('cad_create_lightdock', { name });
  const id = made.project;
  const told = { sides: [maker.name, ...others.map((o) => o.name)], project: id, name, made: short(made) };
  /** What every side shows of it, which has to be `want`. */
  const allSee = async (want) => {
    for (const o of [maker, ...others]) {
      const seen = await o.project(id);
      if (!seen) return o.name;
      if (seen.name !== name || seen.version !== want.version || seen.contentHash !== want.contentHash) throw new Error(`${o.name} shows ${JSON.stringify(short(seen))} of ${id}, and ${JSON.stringify(short(want))} was written`);
    }
    return null;
  };
  const without = await allSee(made);
  if (without) return { state: MISMATCH, how: 'draft', ...trouble('DRAFT_UNSEEN', `${without} không có ${id}`), told };
  const depth = made.draft.spec.shell.depth;
  const q = await changer.call('cad_propose', { project: id, version: made.version, set: { 'shell.depth': depth + 1 }, label: 'Thử kết nối: đổi một số rồi trả lại' });
  const changed = await changer.call('cad_apply', { project: id, proposal: q.proposal, version: q.baseVersion });
  if (changed.contentHash === made.contentHash) throw new Error('a changed figure leaves the code of the content as it was');
  const lost = await allSee(changed);
  if (lost) throw new Error(`${lost} lost ${id} after it was changed`);
  const back = await changer.call('cad_undo', { project: id, version: changed.version });
  if (back.contentHash !== made.contentHash) throw new Error('taking the change back does not give the figures that were there');
  await allSee(back);
  return { state: SAME, how: 'draft', code: null, told: { ...told, changedBy: changer.name, 'shell.depth': [depth, depth + 1, depth], changed: short(changed), takenBack: short(back) } };
}
