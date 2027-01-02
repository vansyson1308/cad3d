// The end of a run: nothing that it started may run on, and its folder has to go. Where either does not
// come about the run goes on to write what it found, for that is then the finding.

import { fault, trouble } from './trouble.mjs';

/** Shuts the trial. `left` says in words what still runs, `trouble` is null where all is gone. */
export async function tidied(trial, more = () => {}) {
  let left = null;
  let first = null;
  try {
    left = await trial.nothingLeft();
  } catch (e) {
    left = String(e.message);
    first = trouble('ORPHAN', left);
  }
  for (const step of [more, trial.remove]) {
    try {
      step();
    } catch (e) {
      first ??= trouble('NOT_CLEANED', String(e.message));
    }
  }
  return { left, trouble: first };
}

/** Removes the folder of a trial, or adds to the checks `c` one that says why it stays. */
export async function swept(c, trial) {
  try {
    trial.remove();
  } catch (e) {
    await c.check('Z01', 'Thư mục thử phải dọn được', () => {
      throw fault('NOT_CLEANED', String(e.message));
    });
  }
}
