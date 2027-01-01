// Which files of this folder decide what a case comes to, and the one digest of them. What only reads the
// results afterwards is not among them, so that the readers can hold a run to this digest.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { sha256 } from '../connect/store.mjs';

export const DECIDING = ['cases.mjs', 'cut.mjs', 'evidence.mjs', 'light.mjs', 'lost.mjs', 'prove.mjs', 'runner.mjs', 'settle.mjs', 'trouble.mjs'];
export const runnerOf = (here) => sha256(DECIDING.map((f) => `${f}\0${sha256(readFileSync(join(here, f)))}\n`).join(''));
