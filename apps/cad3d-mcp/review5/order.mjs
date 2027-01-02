// What the calls that were taken back have to have left, and by what it is told whether a word came in
// time. The order of things counts here, and never how many milliseconds went by: a project may be there although its call was taken
// back, if it was written before the word came. Then somebody must have said so, either the answer of the
// call itself or the note that cad3d-mcp writes for a word that came too late. A project of which nobody
// has said anything, and whose file is younger than the word, was written after its call was stopped.

/** The lines of a log that tell of a word too late. */
export const notesIn = (log) => log.split('\n').filter((l) => /a call was canceled (once its change was written|when it was already done)/.test(l)).length;

/** Two answers of one workbench that come within this many ms tell nothing of which was first. */
const AT_ONCE = 5;

/** The calls that were never answered and have left a project. */
export const untold = (calls) => calls.filter((c) => c.answered === null && c.drafts.length);

/**
 * The findings on `calls`, as `sweep.mjs` gives them, with `notes` lines that told of a word too late and
 * the names `half` of files that were left half way. Nothing found is an empty list.
 */
export function judged({ calls, notes, half = [] }) {
  const found = [];
  const say = (code, one, why) => found.push({ code, ...(one && { delay: one.delay, call: one.name }), why });
  const [unsaid, sooner] = [untold(calls), untold(calls).filter((c) => c.drafts[0].at < c.back)];
  for (const c of calls) {
    if (c.drafts.length > 1) say('TWICE', c, `${c.drafts.length} projects of one call`);
    if (c.answered !== null && !c.refused && c.drafts.length !== 1) say('ANSWER_WITHOUT_PROJECT', c, 'the answer tells of a project that is not there');
    if (c.refused && c.drafts.length) say('REFUSED_AND_WRITTEN', c, 'a call that was refused has left a project');
  }
  if (unsaid.length - notes > sooner.length) say('WRITTEN_UNTOLD', unsaid.find((c) => !sooner.includes(c)), `${unsaid.length} projects of calls that were taken back and never answered: ${notes} of them told of, ${sooner.length} written before the word was sent`);
  for (const f of half) say('HALF_LEFT', null, f);
  return found;
}

/**
 * The findings on what `between.mjs` has written down: here the order in which the two words came to the
 * workbench is known, and so is what it said to the cancellation. `calls` have `came`, `backCame` (null
 * where that word never came), `state` as the workbench gave it, `ended` and `backEnded` when it had
 * answered each, `wentOn` and `drafts`.
 */
export function judgedByArrival(calls) {
  const found = [];
  const say = (code, c, why) => found.push({ code, delay: c.delay, call: c.name, why });
  for (const c of calls) {
    const n = c.drafts.length;
    if (n > 1) say('TWICE', c, `${n} projects of one call`);
    if (c.state === 'stopped' && n) say('STOPPED_AND_WRITTEN', c, 'the workbench said that it was stopped, and the project is there');
    if (c.state === 'committed' && n !== 1) say('COMMITTED_AND_GONE', c, 'the workbench said that it stands, and the project is not there');
    // The word was there before the call: the call must never have been carried out, whatever was said.
    if (c.backCame !== null && c.backCame < c.came && n) say('OVERTAKEN_AND_WRITTEN', c, `the word came ${(c.came - c.backCame).toFixed(1)} ms before the call, and the project is there`);
    // The word was answered while the call was at work, and nothing says that it was too late. The two answers
    // may well come at one time, where the workbench is done with the call as the word comes.
    if (c.backCame !== null && c.backCame >= c.came && c.backEnded !== null && (c.ended === null || c.backEnded + AT_ONCE < c.ended) && c.state !== 'committed' && n) say('IGNORED', c, `the word came ${(c.backCame - c.came).toFixed(1)} ms after the call and before its end, and the project is there; the workbench said ${c.state}`);
    if (c.backCame === null && c.came !== null && c.answered === null && n) say('NEVER_TOLD', c, 'the workbench was never told that the call is taken back');
  }
  return found;
}

/** The middle and the ends of some figures. */
export function spread(all) {
  if (!all.length) return null;
  const s = [...all].sort((a, b) => a - b);
  const at = (q) => Number(s[Math.min(s.length - 1, Math.floor(q * s.length))].toFixed(1));
  return { n: s.length, least: at(0), p50: at(0.5), p95: at(0.95), most: at(1) };
}
