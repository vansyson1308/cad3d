// Which file the bare name of a command leads to. A manifest may say `hardware-ai-studio-mcp` and no
// more, and what is then started is up to the folders of PATH, to where the host stands, and to the way
// its runtime looks. A runner that puts the full path in its place has tried another thing than the host
// will do. So here the name is looked up as programs do it, and the process that was started is asked
// afterwards which file it is of.
//
// The ways, each a list of files in the order in which they are tried:
//   execvp    POSIX: every folder of PATH, an empty one being the folder the program stands in
//   start     Windows, a runtime that looks by itself, as libuv does: where the program stands, then PATH;
//             a name without an extension is tried with .com and .exe alone
//   pathext   Windows, a search that follows PATHEXT, as the packages `which` and `cross-spawn` do it, the
//             second of which the JavaScript SDK of MCP starts its servers with: .cmd and .bat count too
//   lookpath  Windows, as `exec.LookPath` of Go does it: PATHEXT as well, but never where the program stands
//
// No host is said to use one of them. Where they do not all come to one file, the name is not safe.

import { execFileSync } from 'node:child_process';
import { accessSync, constants, readFileSync, readdirSync, readlinkSync, realpathSync, statSync } from 'node:fs';
import { join, posix, win32 } from 'node:path';

const WAYS = {
  posix: {
    execvp: ({ name, folders, cwd }) => folders.map((f) => posix.join(f || cwd, name)),
  },
  win32: {
    start: ({ name, folders, cwd }) => [cwd, ...folders].filter(Boolean).flatMap((f) => (win32.extname(name) ? [name] : [`${name}.com`, `${name}.exe`]).map((n) => win32.join(f, n))),
    pathext: ({ name, folders, cwd, endings }) => [cwd, ...folders].filter(Boolean).flatMap((f) => withEndings(name, endings).map((n) => win32.join(f, n))),
    lookpath: ({ name, folders, endings }) => folders.filter(Boolean).flatMap((f) => withEndings(name, endings).map((n) => win32.join(f, n))),
  },
};
const withEndings = (name, endings) => (endings.some((e) => name.toLowerCase().endsWith(e.toLowerCase())) ? [name, ...endings.map((e) => name + e)] : endings.map((e) => name + e));

/** Whether `file` is there and may be started. */
export function starts(file) {
  try {
    if (!statSync(file).isFile()) return false;
    if (process.platform !== 'win32') accessSync(file, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

/** A variable of `env` whatever the case of its name, which Windows does not tell. */
export const variable = (env, name, platform = process.platform) => (platform === 'win32' ? Object.entries(env).find(([k]) => k.toUpperCase() === name)?.[1] : env[name]);

/**
 * What `name` leads to for a program that stands in `cwd` and has `env`, by every way of `platform`:
 * `{ ways: { way: [files that are there, the first is taken] }, one, agreed }`. `one` is null where
 * nothing is found, or where two ways find two files.
 */
export function lookedUp(name, { env, cwd, platform = process.platform, there = starts }) {
  const windows = platform === 'win32';
  const folders = (variable(env, 'PATH', platform) ?? '').split(windows ? ';' : ':').map((f) => (windows ? f.trim().replace(/^"(.*)"$/, '$1') : f));
  const endings = (variable(env, 'PATHEXT', platform) || '.COM;.EXE;.BAT;.CMD').split(';').filter(Boolean);
  const alike = (f) => (windows ? f.toLowerCase() : f);
  const ways = {};
  for (const [way, files] of Object.entries(WAYS[windows ? 'win32' : 'posix'])) {
    const seen = new Set();
    ways[way] = files({ name, folders, cwd, endings }).filter((f) => !seen.has(alike(f)) && seen.add(alike(f)) && there(f));
  }
  const firsts = [...new Set(Object.values(ways).map((l) => (l[0] === undefined ? null : alike(l[0]))))];
  const agreed = firsts.length === 1;
  return { ways, agreed, one: agreed ? Object.values(ways)[0][0] ?? null : null };
}

/** A path in full with every link and short name followed, in one case where the system tells none apart. */
export function plainly(file) {
  try {
    const real = realpathSync.native(file);
    return process.platform === 'win32' ? real.toLowerCase() : real;
  } catch {
    return null;
  }
}

/** Runs one line of Windows PowerShell on `values`, which reach it as variables and never as words of the line. */
// The folders of modules are left out: from PowerShell 7 they lead this older one to modules it cannot load,
// and then it knows of no signature. Without them it takes its own.
const powershell = (line, values) =>
  JSON.parse(execFileSync(join(process.env.SystemRoot, 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe'), ['-NoProfile', '-NonInteractive', '-Command', `[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); ${line} | ConvertTo-Json -Compress`], {
    encoding: 'utf8', windowsHide: true, timeout: 60_000, maxBuffer: 1 << 26, stdio: ['ignore', 'pipe', 'ignore'], env: { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => k.toLowerCase() !== 'psmodulepath')), ...values },
  }) || 'null');

/**
 * Of the processes `all`, `[{ pid, parent, begun }]`, the one called `pid` and all that come of it, itself
 * first. The number of a parent may have been given out again: what is older than its parent is no child.
 */
export function comeOf(pid, all) {
  const out = all.filter((p) => p.pid === pid);
  for (const from of out) for (const p of all) if (p.parent === from.pid && p.begun >= from.begun && !out.includes(p)) out.push(p);
  return out;
}

/**
 * Whether Windows itself has put `p` there. A console program that is given no window of its own gets a
 * `conhost.exe` beside it, which the system starts in its name and which it has not asked for. It is that one
 * only where it is the system's own file, was called with nothing but the number of its connection, and has
 * started nothing: `conhost.exe` can be told to run another program, and that is something else.
 */
export function consoleOfSystem(p, all, systemRoot = process.env.SystemRoot) {
  if (!systemRoot || !p.file || !p.line) return false;
  const own = win32.join(systemRoot, 'System32', 'conhost.exe').toLowerCase();
  const said = /^(?:\\\?\?\\|\\\\\?\\)?"?([^"]+?)"? 0x[0-9a-f]+(?: -forcev1)?$/.exec(p.line.trim().toLowerCase());
  return p.file.toLowerCase() === own && said?.[1] === own && !all.some((x) => x.parent === p.pid);
}

/**
 * The process `pid` and those that come of it, as the system tells them: `[{ pid, file, line, system }]`,
 * the process itself first. `system` marks what Windows has added by itself. On Linux a launcher may have put
 * another program in its own place. Null where this machine does not tell.
 */
export function imagesOf(pid) {
  try {
    if (process.platform === 'linux') {
      const all = readdirSync('/proc').filter((p) => /^\d+$/.test(p)).map((p) => ({ pid: Number(p), ...stat(p) })).filter((p) => p.parent !== undefined);
      return comeOf(pid, all).map((p) => ({ pid: p.pid, file: readlinkSync(`/proc/${p.pid}/exe`), line: readFileSync(`/proc/${p.pid}/cmdline`, 'utf8').split('\0').slice(1, -1).join('\0'), system: false }));
    }
    if (process.platform !== 'win32') return null;
    const all = [powershell('@(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, ExecutablePath, CommandLine, @{ n = \'Begun\'; e = { $_.CreationDate.ToFileTimeUtc() / 1e4 } })', {})].flat().filter(Boolean)
      .map((p) => ({ pid: p.ProcessId, parent: p.ParentProcessId, begun: p.Begun ?? 0, file: p.ExecutablePath, line: p.CommandLine }));
    return comeOf(pid, all).map((p) => ({ pid: p.pid, file: p.file, line: p.line, system: consoleOfSystem(p, all) }));
  } catch {
    return null;
  }
}
function stat(p) {
  try {
    const rest = readFileSync(`/proc/${p}/stat`, 'utf8').split(') ').at(-1).split(' ');
    return { parent: Number(rest[1]), begun: Number(rest[19]) };
  } catch {
    return {}; // It has ended meanwhile.
  }
}

/** Who signed `file`, as Windows sees it: `{ state, subject, thumbprint }`. Null where there is no such thing. */
export function signerOf(file) {
  if (process.platform !== 'win32') return null;
  try {
    const s = powershell('Get-AuthenticodeSignature -LiteralPath $env:HSA_FILE | ForEach-Object { [pscustomobject]@{ state = "$($_.Status)"; subject = $_.SignerCertificate.Subject; thumbprint = $_.SignerCertificate.Thumbprint } }', { HSA_FILE: file });
    return s ?? { state: 'Unknown', subject: null, thumbprint: null };
  } catch {
    return { state: 'Unknown', subject: null, thumbprint: null };
  }
}

/**
 * What is wrong with what `signerOf` tells of a file, beside what its package says of it: `signed`, "có chữ ký
 * nhúng" or not, and `publisher`, the one who is said to have signed. `NOT_READ` where Windows did not say;
 * `SIGNATURE_NOT_GOOD` for a file changed after it was signed, or signed by someone whom this machine does
 * not trust; `SIGNATURE_NOT_AS_TOLD` where the two do not say the same. Null for a good signature of the one
 * who is named, and for no signature where none is spoken of: both are told as they are.
 */
export function wrongWith(signer, { signed, publisher }) {
  if (!signer) return null;
  if (signer.state === 'Unknown') return 'NOT_READ';
  if (signer.state !== 'Valid' && signer.state !== 'NotSigned') return 'SIGNATURE_NOT_GOOD';
  const same = signer.state === 'Valid' ? signed === SIGNED && signer.subject === publisher : signed !== SIGNED && publisher === null;
  return same ? null : 'SIGNATURE_NOT_AS_TOLD';
}
const SIGNED = 'có chữ ký nhúng';
