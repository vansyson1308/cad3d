// Where the two programs are, and a folder to try them in that nobody works in.

import { execFileSync } from 'node:child_process';
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readSync, readdirSync, rmSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, isAbsolute, join, relative, resolve } from 'node:path';

import { isWine } from './checks.mjs';
import { sha256 } from './store.mjs';

const EXE = process.platform === 'win32' ? '.exe' : '';

const fault = (code, message) => Object.assign(new Error(message), { trouble: code });

function isWindowsProgram(path) {
  const [two, fd] = [Buffer.alloc(2), openSync(path, 'r')];
  readSync(fd, two, 0, 2, 0);
  closeSync(fd);
  return two.toString('latin1') === 'MZ';
}

/**
 * The programs of `given`: cad3d-mcp itself, the folder it lies in, or an unpacked Hardware Studio.
 * A program for Windows is started through Wine where this is not Windows, and that is told.
 */
export function programs(given) {
  if (!given) throw fault('PROGRAM_MISSING', 'say where cad3d-mcp is');
  const at = resolve(given);
  const inside = ['', 'app/cad3d', 'apps/target/release'].flatMap((d) => [`cad3d-mcp${EXE}`, 'cad3d-mcp.exe'].map((n) => join(at, d, n)));
  const mcp = [at, ...inside].find((p) => existsSync(p) && statSync(p).isFile());
  if (!mcp) throw fault('PROGRAM_MISSING', `no cad3d-mcp at ${given}`);
  const windows = isWindowsProgram(mcp);
  const wine = windows && process.platform !== 'win32';
  const studio = join(dirname(mcp), `plate-studio${windows ? '.exe' : ''}`);
  /** The command that starts `program` with `args`. */
  const start = (program, args) => (wine ? ['wine', [program, ...args]] : [program, args]);
  /** A path as the program sees it. */
  const seen = (path) => (wine ? `Z:${path.replaceAll('/', '\\')}` : path);
  const say = (program, ...args) => execFileSync(...start(program, args), { encoding: 'utf8', windowsHide: true, timeout: 60_000, stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  return { mcp, studio: existsSync(studio) ? studio : null, windows, wine, start, seen, say };
}

/** A program as it lies on the disk. */
export const fileOf = (path) => ({ sha256: sha256(readFileSync(path)), bytes: statSync(path).size });

/** The folders in which people keep their work. No check writes in one, or in a folder that holds one. */
export function usersFolders(env = process.env) {
  const base = process.platform === 'win32' ? (env.LOCALAPPDATA ?? join(homedir(), 'AppData', 'Local')) : (env.XDG_DATA_HOME ?? join(homedir(), '.local', 'share'));
  return [join(base, 'HardwareStudioAI'), join(base, 'hardware-studio-ai'), join(base, 'plate-studio'), join(homedir(), 'Library', 'Application Support', 'plate-studio'), env.HARDWARE_STUDIO_DATA, env.HARDWARE_STUDIO_HOME].filter(Boolean).map((p) => resolve(p));
}
const within = (inner, outer) => {
  const r = relative(outer, inner);
  return r === '' || (!r.startsWith('..') && !isAbsolute(r));
};

/** The command line of everything that runs here, or null where the system does not tell: in Wine, or by a rule of the machine. */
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
 * Holds that nothing runs on that was started on a folder of `root`, whoever started it, in `wait` ms.
 * The number of a process would not tell: the system gives it to the next one as soon as it is free.
 */
async function nothingLeft(root, wait = 15_000) {
  // The random end of the name is plain ASCII, whatever a console makes of the rest.
  const mark = root.slice(-8);
  for (const until = Date.now() + wait; ; await new Promise((r) => setTimeout(r, 200))) {
    const left = commandLines()?.filter((l) => l.includes(mark));
    if (!left?.length) return left ? 'không còn, theo dòng lệnh của mọi tiến trình trên máy' : 'máy này không cho xem dòng lệnh; chỉ biết các tiến trình phép kiểm tự mở đều đã dừng';
    if (Date.now() > until) throw fault('ORPHAN', `${left.length} still run on a folder of this trial`);
  }
}

/** A new folder under `temp`, made for one run and named so that quoting and accents are tried too. */
export function trialFolder(temp, env = process.env) {
  if (!temp) throw new Error('say in which folder to work: a new one is made inside it');
  const at = resolve(temp);
  for (const u of usersFolders(env)) if (within(at, u)) throw new Error(`${at} is where projects are kept: give another folder for the trial`);
  mkdirSync(at, { recursive: true });
  const root = mkdtempSync(join(at, "Thử nối của 'Ân' "));
  return {
    root,
    at: (...parts) => join(root, ...parts),
    nothingLeft: (wait) => nothingLeft(root, wait),
    remove: () => rmSync(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }),
  };
}
