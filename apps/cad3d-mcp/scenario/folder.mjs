// Whole folders, for the scenarios. `cpSync` and `rmSync` of node:fs are not used for that: on Windows
// they may end Node without a word, or do nothing, where a name is not in the code page of the system
// (github.com/nodejs/node, issues 58768 and 59636). Those of node:fs/promises walk the folder in
// JavaScript.

import { cp, rm } from 'node:fs/promises';

/** Copies `from` to `to`, which is not there yet. Gives `to`. */
export async function copied(from, to) {
  await cp(from, to, { recursive: true, force: false, errorOnExist: true });
  return to;
}

/** Takes the folder `dir` away. A program that has just ended may hold a file of it for a while. */
export const gone = (dir) => rm(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
