// By what the calls that were taken back are judged: each finding on a call that is made up for it, and
// none on a call that has done nothing wrong. What the clock says is never enough by itself.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { judged, judgedByArrival, notesIn } from '../order.mjs';

const draft = (at) => ({ at });
/** A call that was sent at 0 and taken back at 50, and what has become of it. */
const call = (more = {}) => ({ delay: 50, name: 'một', sent: 0, back: 50, answered: null, refused: false, drafts: [], ...more });
const codes = (calls, notes = 0, half = []) => judged({ calls, notes, half }).map((f) => f.code);

test('nothing left, or a project whose call was answered, is right', () => {
  assert.deepEqual(codes([call(), call({ answered: 1100, drafts: [draft(1000)], back: 1200 })]), []);
});

test('a project that nobody tells of was written after its word, and is a fault', () => {
  assert.deepEqual(codes([call({ drafts: [draft(900)] })]), ['WRITTEN_UNTOLD']);
  assert.deepEqual(codes([call({ drafts: [draft(900)] })], 1), []);
  // One note does not speak for two.
  assert.deepEqual(codes([call({ drafts: [draft(900)] }), call({ drafts: [draft(900)] })], 1), ['WRITTEN_UNTOLD']);
});

test('a project that was there before the word is no fault of the word', () => {
  assert.deepEqual(codes([call({ back: 1001, drafts: [draft(1000)] })]), []);
});

test('two projects, an answer without one, a refusal with one, a file left half way', () => {
  assert.deepEqual(codes([call({ answered: 1100, drafts: [draft(1), draft(2)] })]), ['TWICE', 'ANSWER_WITHOUT_PROJECT']);
  assert.deepEqual(codes([call({ answered: 1100 })]), ['ANSWER_WITHOUT_PROJECT']);
  assert.deepEqual(codes([call({ answered: 1100, refused: true, drafts: [draft(1)] })]), ['REFUSED_AND_WRITTEN']);
  assert.deepEqual(codes([call()], 0, ['x.tmp']), ['HALF_LEFT']);
});

/** The same as it was seen at the workbench: the call came at 10 and was answered at 1000. */
const seen = (more = {}) => ({ delay: 5, name: 'một', came: 10, ended: 1000, backCame: 20, backEnded: 21, state: 'stopped', wentOn: 11, answered: null, drafts: [], ...more });
const at = (one) => judgedByArrival([one]).map((f) => f.code);

test('by arrival: stopped leaves nothing, committed leaves one', () => {
  assert.deepEqual(at(seen()), []);
  assert.deepEqual(at(seen({ state: 'committed', drafts: [draft(15)] })), []);
  assert.deepEqual(at(seen({ state: 'stopped', drafts: [draft(900)] })), ['STOPPED_AND_WRITTEN', 'IGNORED']);
  assert.deepEqual(at(seen({ state: 'committed' })), ['COMMITTED_AND_GONE']);
});

test('by arrival: a word before its call, a word in the middle of it, a word that never came', () => {
  assert.deepEqual(at(seen({ backCame: 2, backEnded: 3, state: 'unknown', drafts: [draft(900)] })), ['OVERTAKEN_AND_WRITTEN']);
  assert.deepEqual(at(seen({ state: 'unknown', drafts: [draft(900)] })), ['IGNORED']);
  assert.deepEqual(at(seen({ backCame: null, backEnded: null, state: null, drafts: [draft(900)] })), ['NEVER_TOLD']);
});

test('by arrival: a word as the workbench is done with the call is no fault', () => {
  assert.deepEqual(at(seen({ backCame: 999, backEnded: 1001, state: 'unknown', drafts: [draft(998)] })), []);
  assert.deepEqual(at(seen({ backCame: 1200, backEnded: 1201, state: 'unknown', drafts: [draft(998)] })), []);
});

test('both notes of cad3d-mcp are counted, and nothing else', () => {
  const log = 'cad3d-mcp: a call was canceled once its change was written, and the change stays\ncad3d-mcp: a call was canceled when it was already done, and what it wrote, if anything, stays\ncad3d-mcp: opened the workbench\n';
  assert.equal(notesIn(log), 2);
});
