// What a program that should have ended does instead, looked at while it still stands there: which of the programs
// that it has started are left, what each of their threads waits for, which connections they have, and on Windows,
// where a debugger is told, where each thread stands in the code. The debugger only reads. It stops the program for
// that moment and lets it go on. Everything that is looked with is found without PATH, which the runners cut short.

import { execFile } from 'node:child_process';
import { readFileSync, readdirSync, readlinkSync } from 'node:fs';
import { join } from 'node:path';

const windows = process.platform === 'win32';

/** What a program of the system says, or why it says nothing: a look must not end what it is beside. */
const say = (command, args, env = process.env) => new Promise((done) => execFile(command, args, { encoding: 'utf8', env, timeout: 60_000, maxBuffer: 1 << 26, windowsHide: true }, (e, out, wrong) => done(out || `${e?.message ?? ''} ${wrong}`.trim())));
/** The PowerShell that every Windows has, with its own modules and not those of the one that started Node. */
const shell = (script) => say(join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe'), ['-NoProfile', '-NonInteractive', '-Command', script], Object.fromEntries(Object.entries(process.env).filter(([k]) => k.toLowerCase() !== 'psmodulepath')));

/** The process `pid`, whether it still runs or not, and all that it has started, with their names. */
export async function family(pid) {
  let all;
  if (windows) {
    const said = JSON.parse(await shell('ConvertTo-Json -Compress @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name)'));
    all = said.map((p) => ({ pid: p.ProcessId, by: p.ParentProcessId, name: p.Name }));
  } else {
    all = readdirSync('/proc').filter((n) => /^\d+$/.test(n)).flatMap((n) => {
      try {
        const [, name, rest] = readFileSync(`/proc/${n}/stat`, 'utf8').match(/^\d+ \((.*)\) (.*)$/s);
        return [{ pid: Number(n), by: Number(rest.split(' ')[1]), name }];
      } catch {
        return [];
      }
    });
  }
  // One that has ended already may have left behind what it had started, and Windows still says by whom that was.
  const mine = [all.find((p) => p.pid === pid) ?? { pid, by: null, name: '(ended)' }];
  for (let n = 0; n < mine.length; n += 1) mine.push(...all.filter((p) => p.by === mine[n].pid && !mine.includes(p)));
  return mine;
}

/** The program at whose end `port` of this machine is, with those that have started it: whoever has connected from there. */
export async function ownerOf(port) {
  if (windows) {
    const pid = Number(await shell(`(Get-NetTCPConnection -LocalPort ${port} -ErrorAction SilentlyContinue | Where-Object OwningProcess | Select-Object -First 1).OwningProcess`));
    if (!pid) return 'not told';
    return shell(`$p = ${pid}; $w = @(); while ($p -and $w.Count -lt 6) { $q = Get-CimInstance Win32_Process -Filter "ProcessId = $p"; if (-not $q) { break }; $w += $q.Name; $p = $q.ParentProcessId }; $w -join ' < '`).then((s) => s.trim());
  }
  const here = `:${port.toString(16).toUpperCase().padStart(4, '0')}`;
  const line = readFileSync('/proc/net/tcp', 'utf8').split('\n').map((l) => l.trim().split(/\s+/)).find((l) => l[1]?.endsWith(here));
  if (!line) return 'not told';
  for (const n of readdirSync('/proc').filter((f) => /^\d+$/.test(f)))
    try {
      if (readdirSync(`/proc/${n}/fd`).some((f) => { try { return readlinkSync(`/proc/${n}/fd/${f}`) === `socket:[${line[9]}]`; } catch { return false; } })) return readFileSync(`/proc/${n}/comm`, 'utf8').trim();
    } catch { /* ended, or another's */ }
  return 'not told';
}

/**
 * What the debugger says of the threads of `pid`. It takes the names that the programs bring with them and no others:
 * by itself it fetches those of Windows from the network, and the first look on a machine then took seventeen seconds.
 */
const threadsOf = (cdb, pid) => say(cdb, ['-sins', '-y', join(process.env.SystemRoot ?? 'C:\\Windows', 'Symbols'), '-pv', '-p', String(pid), '-c', '~*k 40; qd']);

/** How many connections of the whole machine are in which state. */
export const states = async () => (windows ? shell('(Get-NetTCPConnection | Group-Object State | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ", "') : say('/bin/sh', ['-c', "awk 'NR>1{print $4}' /proc/net/tcp | sort | uniq -c"]));

/**
 * What the process `pid` and all that it has started do at this moment. All of it is asked for at once, as whoever
 * waits for the end may put an end to it meanwhile. What is not told for that reason says so.
 */
export async function looked(pid, { debugger: cdb } = {}) {
  const from = performance.now();
  const one = { at: new Date().toISOString(), programs: [], partsMs: {} };
  const told = (part) => (one.partsMs[part] = Math.round(performance.now() - from));
  // The one that is waited for is known at once, and the others when the system has told who they are.
  const own = windows && cdb ? threadsOf(cdb, pid).finally(() => told('threads')) : null;
  try {
    one.programs = (await family(pid)).map(({ pid: p, by, name }) => ({ pid: p, by, name }));
  } catch (e) {
    one.why = String(e);
  }
  told('programs');
  const pids = one.programs.map((p) => p.pid).join(',');
  await Promise.all([
    states().then((s) => (one.states = s)).finally(() => told('states')),
    ...(windows && pids ? [
      shell(`Get-NetTCPConnection -OwningProcess ${pids} -ErrorAction SilentlyContinue | ForEach-Object { "$($_.OwningProcess) $($_.LocalPort) $($_.RemotePort) $($_.State)" }`).then((s) => (one.connections = s)).finally(() => told('connections')),
      shell(`Get-Process -Id ${pids} -ErrorAction SilentlyContinue | ForEach-Object { $i = $_.Id; $_.Threads | ForEach-Object { "$i $($_.Id) $($_.ThreadState) $($_.WaitReason) $([int]$_.TotalProcessorTime.TotalMilliseconds) ms" } }`).then((s) => (one.waits = s)).finally(() => told('waits')),
    ] : []),
    ...one.programs.filter((p) => p.by !== null).map(async (p) => {
      if (windows) {
        if (cdb) p.threads = await (p.pid === pid ? own : threadsOf(cdb, p.pid).finally(() => told(`threads of ${p.pid}`)));
        return;
      }
      try {
        p.threads = readdirSync(`/proc/${p.pid}/task`).map((t) => ['comm', 'wchan', 'syscall'].map((f) => { try { return readFileSync(`/proc/${p.pid}/task/${t}/${f}`, 'utf8').trim(); } catch { return '?'; } }).join(' ')).join('\n');
      } catch (e) {
        p.threads = String(e);
      }
    }),
  ]);
  one.tookMs = Math.round(performance.now() - from);
  return one;
}
