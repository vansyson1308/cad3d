// A browser for the one check that looks at the page as a person has it. Nothing is installed for it:
// Playwright is taken from the folder that is named, and the browser of the machine can be used.

import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';

import { CannotRun } from './checks.mjs';

/** Playwright, or its core alone, in `folder`: a node_modules, or the folder that holds one. */
export function playwrightIn(folder) {
  for (const at of [folder, join(folder, 'node_modules')])
    for (const name of ['playwright', 'playwright-core']) {
      const from = join(resolve(at), name);
      if (existsSync(join(from, 'package.json'))) return createRequire(join(from, 'package.json'))('.');
    }
  throw new CannotRun(`không có playwright trong ${folder}`);
}

/** Opened without a window. `browser` is a channel of Playwright's, as `msedge`, or the path of a program. */
export async function browserOf(folder, browser) {
  const { chromium } = playwrightIn(folder);
  const how = !browser ? {} : existsSync(browser) ? { executablePath: browser } : { channel: browser };
  try {
    return await chromium.launch(how);
  } catch (e) {
    throw new CannotRun(`trình duyệt không mở được: ${String(e.message).split('\n')[0]}`);
  }
}
