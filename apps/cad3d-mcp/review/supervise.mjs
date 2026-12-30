// Runs one part of the checks as a process of its own and says what came of it, from the file it has
// left and never from its exit code alone. A part may hang, die in the middle, end with 0 without a
// word, leave a file with nothing in it, or a file that says something else than its exit code. None of
// these is a pass, and each has a name of its own in `trouble.mjs`.

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

import { FAIL, PASS, exitCode } from '../connect/checks.mjs';
import { trouble } from './trouble.mjs';

/** Ends `child` with everything that it has started, and nothing else. */
export function endTree(child) {
  if (child.exitCode !== null || child.signalCode !== null) return;
  if (process.platform === 'win32') spawnSync(join(process.env.SystemRoot, 'System32', 'taskkill.exe'), ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
  else {
    try {
      // The part leads a group of its own, see `detached` below.
      process.kill(-child.pid, 'SIGKILL');
    } catch {
      child.kill('SIGKILL');
    }
  }
}

/** What the file of a part says, or the code of what is wrong with it. `since` is when the part began. */
export function readReport(file, { since = 0, expects = [], exit = null, read = 'checks' } = {}) {
  if (!existsSync(file)) return { code: 'NO_RESULT', why: `mã thoát ${exit}` };
  // A clock of a file system may be coarser than that of the program.
  if (statSync(file).mtimeMs < since - 2000) return { code: 'NO_RESULT', why: 'tệp kết quả có từ trước lần chạy này' };
  let report;
  try {
    report = JSON.parse(readFileSync(file, 'utf8'));
  } catch {
    return { code: 'RESULT_NOT_READ', why: 'không phải JSON trọn vẹn' };
  }
  const list = report?.[read];
  if (!Array.isArray(list) || typeof report.status !== 'string') return { code: 'RESULT_NOT_READ', why: `thiếu status hoặc ${read}` };
  if (!list.length) return { code: 'RESULT_EMPTY', why: `mã thoát ${exit}`, report };
  const ids = list.map((c) => c.id);
  const twice = ids.filter((id, k) => ids.indexOf(id) !== k);
  if (twice.length) return { code: 'RESULT_NOT_READ', why: `ca nêu hai lần: ${twice.join(', ')}`, report };
  // Whoever says that all passed is held to its own list.
  const failed = list.filter((c) => c.status === FAIL).map((c) => c.id);
  if (failed.length && report.status !== FAIL) return { code: 'CODE_DIFFERS', why: `status ${report.status} mà có ca ${failed.join(', ')} hỏng`, report };
  if (exit !== null && exitCode(report.status) !== exit) return { code: 'CODE_DIFFERS', why: `mã thoát ${exit}, kết quả ghi ${report.status}`, report };
  return { code: null, report, missing: expects.filter((id) => !ids.includes(id)) };
}

/**
 * Starts `command` with `args` and waits at most `limit` ms. `file` is where it leaves its report, and
 * must not be there yet. `expects` are the cases of which the report has to speak, `read` the field in
 * which it has them.
 */
export async function supervise(name, command, args, { file, limit, expects = [], read, env = process.env, cwd, log = (d) => process.stderr.write(d) }) {
  if (existsSync(file)) throw new Error(`${file} is of another run`);
  const since = Date.now();
  const child = spawn(command, args, { cwd, env, stdio: ['ignore', 'ignore', 'pipe'], windowsHide: true, detached: process.platform !== 'win32' });
  child.stderr.setEncoding('utf8').on('data', log);
  let late = false;
  const clock = setTimeout(() => {
    late = true;
    endTree(child);
  }, limit);
  const end = await new Promise((done) => {
    child.once('error', (e) => done({ code: null, error: e.message }));
    // `exit` and not `close`: something that it left behind may hold its output open for ever.
    child.once('exit', (code, signal) => done({ code, signal }));
  });
  clearTimeout(clock);
  child.stderr.destroy();
  const seconds = Math.round((Date.now() - since) / 100) / 10;
  const base = { part: name, exit: end.code, ...(end.signal && { signal: end.signal }), seconds };
  const bad = (code, why, report) => ({ ...base, status: FAIL, trouble: trouble(code, why), report: report ?? null, missing: expects });
  if (late) return bad('TIMEOUT', `quá ${Math.round(limit / 1000)} giây`);
  if (end.error) return bad('NO_RESULT', end.error);
  // Ended from outside, or by a fault of the machine, after it may have written that all is well.
  if (end.signal) return bad('CODE_DIFFERS', `bị dừng ngang bởi ${end.signal}`);
  const r = readReport(file, { since, expects, read, exit: end.code });
  if (r.code) return bad(r.code, r.why, r.report);
  // A case that was expected and is not spoken of is told by its code, and the part is then no pass.
  return { ...base, status: r.missing.length && r.report.status === PASS ? 'PARTIAL' : r.report.status, trouble: null, report: r.report, missing: r.missing };
}
