// What a trial leaves: the programs that still run on a folder of it, found by the command line and never
// by the number of a process, since the system gives a number to the next process as soon as it is free,
// and the stores that stand in its profile.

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

/**
 * What the stores in a profile are, as paths below it: `own` is the one that is used. The installer
 * checks each build once on a store of its own, `phien-…`, and copies the store that it finds to
 * `sao-luu` before it installs. Any other store is odd: some program keeps one that nobody was told of.
 */
export function storesIn(paths, own) {
  const parts = (p) => p.split(/[\\/]/);
  const home = parts(own).slice(0, -3);
  const told = { ofTheInstallersOwnCheck: 0, backups: 0, odd: [] };
  for (const p of paths) {
    if (p === own) continue;
    const rest = parts(p);
    const below = home.every((x, i) => rest[i] === x) ? rest.slice(home.length).join('/') : '';
    if (/^phien-\d+\/cad$/.test(below)) told.ofTheInstallersOwnCheck += 1;
    else if (/^sao-luu\/\d+\/workspaces\/v\d+\/cad$/.test(below)) told.backups += 1;
    else told.odd.push(p);
  }
  return told;
}
