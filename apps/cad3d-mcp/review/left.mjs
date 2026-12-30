// What still runs on a folder of a trial, found by the command line and never by the number of a
// process: the system gives a number to the next process as soon as it is free.

import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { isWine } from '../connect/checks.mjs';

/** The command line of everything that runs here but of these checks, or null where the system does not tell. */
function commandLines() {
  const said = (command, args) => execFileSync(command, args, { encoding: 'utf8', windowsHide: true, timeout: 60_000, maxBuffer: 1 << 26, stdio: ['ignore', 'pipe', 'ignore'] }).split(/\r?\n/);
  try {
    if (process.platform === 'win32') return isWine() ? null : said(join(process.env.SystemRoot, 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe'), ['-NoProfile', '-NonInteractive', '-Command', '(Get-CimInstance Win32_Process).CommandLine']);
    if (process.platform !== 'linux') return said('/bin/ps', ['-axww', '-o', 'command=']);
  } catch {
    return null;
  }
  return readdirSync('/proc').filter((n) => /^\d+$/.test(n)).map((n) => {
    try {
      return readFileSync(`/proc/${n}/cmdline`, 'utf8');
    } catch {
      return ''; // It has ended meanwhile.
    }
  });
}

/**
 * How many processes were started on a folder whose path has `mark` in it, after waiting for them to
 * end for at most `wait` ms: null where this machine does not tell.
 */
export async function leftOn(mark, wait = 15_000) {
  for (const until = Date.now() + wait; ; await new Promise((r) => setTimeout(r, 200))) {
    const lines = commandLines();
    if (!lines) return null;
    const left = lines.filter((l) => l.includes(mark) && !/[\\/]review[\\/][a-z]+\.mjs/.test(l));
    if (!left.length || Date.now() > until) return left.length;
  }
}
