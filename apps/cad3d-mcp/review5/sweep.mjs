// One stretch of calls that are taken back, each a while after it was sent, against a store of its own.
//
//   node sweep.mjs LETTER.json
//
// The letter says which way, which delays in ms, how often each, and where to work. What comes back on
// standard output is a line for every call: when it was sent and taken back by the clock of this process,
// whether it was answered, and what stands in the store of it in the end. Nothing is judged here.
//
// The delay is kept by looking at the clock until it is up, not by a timer: a timer is late by a
// millisecond or more, on Windows by up to sixteen. And no call is tried a second time.

import { readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { contents } from '../connect/store.mjs';
import { task } from '../connect/task.mjs';
import { notesIn } from './order.mjs';
import { open } from './way.mjs';

export const TOOL = 'cad_path_synthesize';
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
/** Milliseconds since 1970 with their fractions, the clock that the times of files are told by. */
export const now = () => performance.timeOrigin + performance.now();

/**
 * What makes the `k`-th call one of its own: the workbench keeps the solids it has made, and the same task
 * again would be over in no time.
 */
export const args = (name, k) => ({ name, target: task(0.01 + k / 1000) });

/** Sends a call, and takes it back `after` ms later as often as `words` says: with the first word in the same breath where that is 0. */
export async function takenBack(w, name, k, after, { words = 1, id: other } = {}) {
  const one = { name, k, after, sent: now(), answered: null, refused: null };
  const { id, answer } = w.send('tools/call', { name: TOOL, arguments: args(name, k) });
  answer.then((r) => Object.assign(one, { answered: now(), refused: r.isError ? r.content?.[0]?.text?.slice(0, 200) : null }), () => {});
  if (after !== null) {
    if (after > 30) await pause(after - 25);
    while (now() - one.sent < after);
    for (let n = 0; n < words; n += 1) w.takeBack(other ?? id);
    one.back = now();
  }
  return { one, id, answer };
}

/** How long a call takes that nobody takes back: the middle one of `n`, and when its file had its name. */
export async function takes(c, n, from) {
  const all = [];
  for (let k = 0; k < n; k += 1) {
    const { one, answer } = await takenBack(c.w, `Để đo ${from + k}`, from + k, null);
    const r = await answer;
    if (r.isError) throw new Error(r.content[0].text);
    const { project } = JSON.parse(r.content[0].text);
    all.push({ ms: one.answered - one.sent, written: written(c.store, project) - one.sent });
  }
  const middle = (key) => all.map((x) => x[key]).sort((a, b) => a - b)[all.length >> 1];
  return { ms: middle('ms'), written: middle('written') };
}

const SHELVES = { p: 'projects', d: 'docks', m: 'digits', a: 'models' };
/** When the file of a new project got its name, by the file system. */
export const written = (store, project) => statSync(join(store, SHELVES[project[0]], `${project}.json`)).ctimeMs;

/** All projects of the store by their names, with what the file system knows of them. */
export async function projectsOf(c) {
  const { projects } = await c.w.call('cad_list_projects');
  const by = new Map();
  for (const p of projects) by.set(p.name, [...(by.get(p.name) ?? []), { project: p.project, version: p.version, at: written(c.store, p.project) }]);
  return by;
}

/** What the figures of a project come to: the list does not tell, so the project is opened. */
export const hashOf = async (c, project) => (await c.w.call('cad_open', { project, brief: true })).contentHash;

/** Files that a writing has left beside the one that it was for. */
export const halves = (store) => contents(store).filter((f) => /\.tmp/.test(f.path)).map((f) => f.path);

async function run({ way, data, delays, times, first = 0, settle = 1.3, words = 1 }) {
  const c = await open(way, 'hủy', data);
  try {
    const usual = await takes(c, 3, first);
    const calls = [];
    let k = first + 3;
    // Delay after delay and round after round, so that whatever changes in the machine meets them all.
    for (let n = 0; n < times; n += 1) {
      for (const d of delays) {
        const after = typeof d === 'number' ? d : Math.max(0, usual.written + d.fromTheWriting);
        const { one } = await takenBack(c.w, `Hủy ${k}`, k, after, { words });
        one.delay = d;
        calls.push(one);
        k += 1;
        // The next one begins with nothing of this one at work, whether or not it was stopped.
        await pause(Math.max(0, settle * usual.ms - after));
      }
    }
    await pause(2 * usual.ms);
    const there = await projectsOf(c);
    for (const one of calls) one.drafts = there.get(one.name) ?? [];
    for (const one of calls.filter((x) => x.drafts.length)) for (const d of one.drafts) d.contentHash = await hashOf(c, d.project);
    const notes = notesIn(c.said());
    const half = halves(c.store);
    const ends = await c.close();
    return { usual, calls, notes, half, ends, projects: [...there.values()].flat().length };
  } catch (e) {
    await c.kill();
    throw e;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log(JSON.stringify(await run(JSON.parse(readFileSync(process.argv[2], 'utf8')))));
}
