// How long the program and its page take from nothing: each time a new process on a new folder and a
// new browser, as on the first start after the files were unpacked.
//
//   node e2e/cold.mjs [TIMES] [PAGE] [OUT]
//
// 30 times the MORPH ONE page without any. A start is late when its page is not ready within ten
// seconds, the wait the browser tests give it; that is counted, never waited longer for. Of every
// start OUT, a JSON file, has when the address was told, every request with its answer and its
// times, what the console said, and what the program wrote. It ends with another code than 0 if any
// start was late.

import { spawn } from 'node:child_process';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { cpus, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { program } from './app.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const LIMIT = 10_000;
const [times = '30', page = 'digit.html', out = null] = process.argv.slice(2);
const starts = [];

async function once(k) {
  const dir = await mkdtemp(join(tmpdir(), 'cold-'));
  const began = performance.now();
  const at = () => Math.round(performance.now() - began);
  const one = { start: k, address: null, browser: null, opened: null, ready: null, late: false, requests: [], console: [], program: '' };
  starts.push(one);
  const child = spawn(program, ['--no-open', '--port', '0', '--data-dir', join(dir, 'data')], { stdio: ['ignore', 'pipe', 'pipe'] });
  const gone = new Promise((r) => child.once('close', (code) => r(code)));
  let browser;
  try {
    const url = await new Promise((done, fail) => {
      const hear = (b) => {
        one.program += b;
        const told = /http:\/\/127\.0\.0\.1:\d+\//.exec(one.program);
        if (told) done(told[0]);
      };
      child.stdout.on('data', hear);
      child.stderr.on('data', hear);
      gone.then((code) => fail(new Error(`the program ended (${code}): ${one.program}`)));
    });
    one.address = at();
    browser = await chromium.launch();
    one.browser = at();
    const p = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    const asked = new Map();
    p.on('request', (r) => {
      const q = { ask: `${r.method()} ${new URL(r.url()).pathname}`, from: at(), to: null, status: null };
      asked.set(r, q);
      one.requests.push(q);
    });
    p.on('response', (r) => (asked.get(r.request()).status = r.status()));
    p.on('requestfinished', (r) => (asked.get(r).to = at()));
    p.on('requestfailed', (r) => Object.assign(asked.get(r), { to: at(), failed: r.failure()?.errorText }));
    p.on('console', (m) => one.console.push(`${at()} ${m.type()}: ${m.text()}`));
    p.on('pageerror', (e) => one.console.push(`${at()} thrown: ${e.stack}`));
    const from = at();
    await p.goto(url + page);
    one.opened = at() - from;
    try {
      // In a new folder the page asks what to begin with; a build from before made something itself.
      await p.locator('.headline[aria-busy="false"], #empty').first().waitFor({ state: 'attached', timeout: LIMIT });
      const first = p.locator('#begin-sample, #begin-new');
      if (await first.isVisible()) await first.click();
      await p.locator('.headline[aria-busy="false"]').waitFor({ state: 'attached', timeout: LIMIT - (at() - from) });
      one.ready = at() - from;
    } catch (e) {
      one.late = true;
      one.says = await p.evaluate(() => document.body.innerText).catch((x) => x.message);
      one.why = e.message;
    }
  } finally {
    await browser?.close();
    child.kill();
    await gone;
    await rm(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  }
  // The page itself gives up waiting for news of an empty folder once it has a project.
  const left = (r) => r.failed === 'net::ERR_ABORTED' && r.ask.startsWith('GET /api/changes/');
  const wrong = one.requests.filter((r) => (r.failed && !left(r)) || r.status >= 400);
  one.faults = wrong.length;
  const slow = one.requests.filter((r) => r.to !== null).toSorted((a, b) => b.to - b.from - (a.to - a.from))[0];
  console.log(`${String(k).padStart(3)}  address ${one.address} ms, ready ${one.ready ?? 'LATE'} ms, faults ${one.faults}, slowest ${slow?.ask} ${slow ? slow.to - slow.from : ''} ms`);
  for (const r of wrong) console.log(`     ${r.ask}: ${r.failed ?? r.status} after ${r.to - r.from} ms, asked at ${r.from} ms`);
}

for (let k = 1; k <= Number(times); k += 1) await once(k);
const of = (name) => {
  const all = starts.map((s) => s[name]).filter((v) => v !== null).sort((a, b) => a - b);
  const pick = (q) => all[Math.min(all.length - 1, Math.floor(q * all.length))];
  return { least: all[0], middle: pick(0.5), p95: pick(0.95), most: all.at(-1) };
};
const late = starts.filter((s) => s.late).length;
const report = { schema: 'plate-studio/cold-starts', version: 1, page, on: { platform: `${process.platform} ${process.arch}`, cpus: `${cpus().length} × ${cpus()[0]?.model.trim()}`, node: process.version }, date: new Date().toISOString(), limitMs: LIMIT, times: starts.length, late, withFaults: starts.filter((s) => s.faults).length, addressMs: of('address'), readyMs: of('ready'), starts };
if (out) {
  await mkdir(dirname(out), { recursive: true });
  await writeFile(out, `${JSON.stringify(report, null, 2)}\n`);
}
console.log(`late ${late} of ${starts.length}; ready in ${JSON.stringify(report.readyMs)} ms; address in ${JSON.stringify(report.addressMs)} ms`);
if (late) process.exitCode = 1;
