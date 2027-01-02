// How a run of these checks is kept: one line for each, what came of it, how long it took, and why
// not where it did not pass. Nothing that was left out counts as passed.

import { existsSync } from 'node:fs';
import { platform, release, arch, version } from 'node:os';
import { join } from 'node:path';

import { codeOf, trouble } from './trouble.mjs';

export const PASS = 'PASS';
export const FAIL = 'FAIL';
export const BLOCKED = 'BLOCKED';
export const NOT_RUN = 'NOT_RUN';

/** Thrown inside a check that finds out it cannot be made here. */
export class CannotRun extends Error {}

export class Checks {
  /** `clean` takes private things out of what is kept; `tidy` is run after a check that did not pass. */
  constructor(suite, clean = (v) => v, tidy = async () => {}) {
    Object.assign(this, { suite, clean, tidy, list: [], begun: new Date() });
  }

  /** Runs one check. What it returns is kept as `found`; what it throws makes it fail. */
  async check(id, what, run) {
    const from = performance.now();
    const one = { id, what, status: PASS };
    try {
      const found = await run();
      if (found !== undefined) one.found = found;
    } catch (e) {
      if (e instanceof CannotRun) Object.assign(one, { status: NOT_RUN, why: e.message });
      else {
        one.status = FAIL;
        one.trouble = trouble(e.trouble ?? codeOf(e), String(e.message ?? e).split('\n').slice(0, 12).join('\n'));
      }
      await this.tidy();
    }
    one.ms = Math.round(performance.now() - from);
    this.#keep(one);
    return one.status === PASS;
  }

  leave(id, what, status, why) {
    this.#keep({ id, what, status, why, ms: 0 });
  }

  #keep(one) {
    const clean = this.clean(one);
    this.list.push(clean);
    console.error(`${clean.status.padEnd(8)} ${clean.id.padEnd(6)} ${clean.what}${clean.why ? `: ${clean.why}` : ''}${clean.trouble ? `\n         ${clean.trouble.code}: ${clean.trouble.what}\n         Cách xử lý: ${clean.trouble.todo}\n         ${clean.trouble.why ?? ''}` : ''}`);
  }

  get counts() {
    return Object.fromEntries([PASS, FAIL, BLOCKED, NOT_RUN].map((s) => [s, this.list.filter((c) => c.status === s).length]));
  }

  /** PASS only where all passed. */
  get status() {
    const n = this.counts;
    return n.FAIL ? FAIL : n.BLOCKED ? BLOCKED : n.NOT_RUN || !n.PASS ? 'PARTIAL' : PASS;
  }

  report(more = {}) {
    return this.clean({ suite: this.suite, status: this.status, counts: this.counts, begun: this.begun.toISOString(), seconds: Math.round((Date.now() - this.begun) / 100) / 10, on: machine(), ...more, checks: this.list });
  }
}

/** What did not pass in the report of a part, as version 1 named it: whoever read that finds it here too. */
export const leftOf = (r) => r.checks.filter((c) => c.status !== PASS).map(({ id, what, status, why, trouble: t }) => ({ id, what, status, why: why ?? `${t?.code}: ${t?.why}` }));

/** The exit code of a run: 0 all passed, 1 something failed, 3 something was left out. 2 is for a call
 *  that made no sense. */
export const exitCode = (status) => ({ PASS: 0, FAIL: 1 })[status] ?? 3;

/** Wine tells a program that it is on Windows. What passes there has not passed on Windows. */
export const isWine = (env = process.env) => existsSync(join(env.SystemRoot ?? 'C:\\windows', 'system32', 'winecfg.exe'));

/** Where a run was made. */
export function machine() {
  const wine = process.platform === 'win32' && isWine();
  return { platform: platform(), arch: arch(), release: release(), os: wine ? `Wine, KHÔNG phải Windows; tự xưng ${version()}` : version(), wine, node: process.version, ci: process.env.GITHUB_RUN_ID ? `${process.env.GITHUB_WORKFLOW} ${process.env.GITHUB_RUN_ID}/${process.env.GITHUB_RUN_ATTEMPT}` : null };
}
