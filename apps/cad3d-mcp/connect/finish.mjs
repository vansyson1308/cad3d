// The end of every part: its report goes into the folder that was asked for, if nothing private is
// left in it, its status is the last line of the output, and the exit code says the same.

import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { exitCode } from './checks.mjs';
import { leaks } from './redact.mjs';

/** `folders` are those that must not be named in what is kept. */
export function finish(name, report, out, folders, last = report.status) {
  if (out) {
    mkdirSync(out, { recursive: true });
    const file = `${JSON.stringify(report, null, 2)}\n`;
    const found = leaks(file, { folders: folders.filter(Boolean) });
    if (found.length) {
      console.error(`nothing is written: it would hold ${found.join(', ')}`);
      process.exit(1);
    }
    writeFileSync(join(out, `${name}.json`), file);
  }
  console.log(last);
  process.exitCode = exitCode(report.status);
}
