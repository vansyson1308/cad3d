// Takes out of what is kept whatever is somebody's own, as `connect/redact.mjs` does, and leaves standing
// the words that this folder itself puts at fixed places in its files. An account may be called `runner`,
// `codex` or `linux`: a result in which that word is gone from a field of its own is no result, and to
// leave it there tells of nobody, for it is there on every machine.
//
// Only a name or a value that is such a word from end to end is left. The same word inside a sentence, a
// path or a command is taken out as ever.

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { redactor } from '../connect/redact.mjs';
import { CASES, DRAWING } from './cases.mjs';
import { HOSTS } from './hosts.mjs';

const here = dirname(fileURLToPath(import.meta.url));

/** Every name of a field, and every value that is one of a fixed few, that a schema speaks of. */
function wordsOf(schema, into) {
  if (Array.isArray(schema)) for (const x of schema) wordsOf(x, into);
  else if (schema && typeof schema === 'object') {
    for (const k of Object.keys(schema.properties ?? {})) into.add(k);
    for (const v of [schema.const, ...(schema.enum ?? [])]) if (typeof v === 'string') into.add(v);
    for (const v of Object.values(schema)) wordsOf(v, into);
  }
  return into;
}

export const OWN = new Set([
  ...['review-result.schema.json', 'review-summary.schema.json'].reduce((all, f) => wordsOf(JSON.parse(readFileSync(join(here, f), 'utf8')), all), new Set()),
  ...Object.keys(HOSTS),
  ...CASES.flatMap((c) => [c.id, c.part]),
  ...DRAWING,
  // What the parts write of themselves without a schema, and what Node calls the system and the processor.
  'suite', 'checks', 'found', 'facts', 'begun', 'seconds', 'exit', 'studio', 'direct', 'companion', 'relay', 'installed', 'neighbour', 'runless',
  'platform', 'arch', 'release', 'wine', 'node', 'linux', 'darwin', 'win32', 'arm64', 'linux-x64', 'win32-x64',
  'channel', 'internal-qa', 'signed', 'approvedBy', 'alsoFor', 'readOn', 'rule', 'detail', 'hardware-ai-studio',
  'stateNote', 'readAs', 'realProgram', 'sameFiles', 'unseen', 'MISSING', 'probeFilesSha256', 'Antigravity',
]);

/** As `redactor`, with the words of this folder left where they stand by themselves. */
export function cleaner(named = {}) {
  const clean = redactor(named);
  const any = (v) => {
    if (typeof v === 'string') return OWN.has(v) ? v : clean(v);
    if (Array.isArray(v)) return v.map(any);
    if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [any(k), any(x)]));
    return v;
  };
  return Object.assign(any, { secret: clean.secret, secrets: clean.secrets });
}
