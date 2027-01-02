// Tries a packed folder as someone does who was just handed it: on a machine where nothing of this
// project is, from a folder with spaces and Vietnamese letters in its name that cannot be written
// to, with a user folder that is new.
//
//   node apps/packaging/check.mjs FOLDER OUT [CHECKOUT]
//
// Each check says what it saw; the report goes into OUT. The first that fails ends it with another
// code than 0. With CHECKOUT, every page file that comes out of the program is held against the one
// it was built from. Only the pages need Playwright; without it that check fails, it is not left out.

import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { rm } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { createServer, connect } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

const [given, out, checkout] = process.argv.slice(2).map((p) => resolve(p));
if (!given || !out) {
  console.error('node apps/packaging/check.mjs FOLDER OUT [CHECKOUT]');
  process.exit(2);
}
const windows = process.platform === 'win32';
const exe = windows ? '.exe' : '';
const USUAL = 7413;
const work = mkdtempSync(join(tmpdir(), 'cad3d-win-'));
const app = join(work, 'Thư mục của bạn', 'Bản dùng thử số 1');
const elsewhere = join(work, 'chỗ đứng');
const home = join(work, 'Người dùng mới');
mkdirSync(out, { recursive: true });
mkdirSync(elsewhere);

console.log(`node ${process.version}, ${given}`);
const report = { schema: 'cad3d/win-x64-check', version: 1, status: 'failed', on: { platform: `${process.platform} ${process.arch}`, os: windows ? execFileSync('cmd', ['/c', 'ver'], { encoding: 'utf8' }).trim() : null, node: process.version }, date: new Date().toISOString(), checks: [] };
const began = performance.now();
const saw = (check, detail) => {
  report.checks.push({ check, ...detail });
  console.log(`${((performance.now() - began) / 1000).toFixed(1).padStart(5)} s  ${check}: ${JSON.stringify(detail)}`);
};
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const listing = (at, name = '') => readdirSync(at, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? listing(join(at, e.name), `${name}${e.name}/`) : [`${name}${e.name}`]));
const all = (at) => listing(at).sort().map((f) => `${f} ${statSync(join(at, f)).size} ${sha256(readFileSync(join(at, f)))}`);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** What a program is given of this machine: Windows itself, and a user folder that is new. */
const env = windows
  ? { SystemRoot: process.env.SystemRoot, SystemDrive: process.env.SystemDrive, PATH: `${process.env.SystemRoot}\\System32`, USERPROFILE: home, LOCALAPPDATA: join(home, 'AppData', 'Local'), APPDATA: join(home, 'AppData', 'Roaming'), TEMP: join(home, 'AppData', 'Local', 'Temp'), TMP: join(home, 'AppData', 'Local', 'Temp') }
  : { PATH: '/usr/bin:/bin', HOME: home };
const kept = windows ? join(env.LOCALAPPDATA, 'plate-studio') : join(home, '.local', 'share', 'plate-studio');
const program = (name) => join(app, name + exe);

const running = new Set();
const start = (name, args, options = {}) => {
  const child = spawn(program(name), args, { env, cwd: elsewhere, stdio: ['pipe', 'pipe', 'pipe'], ...options });
  running.add(child);
  child.gone = new Promise((r) => child.once('close', (code) => {
    running.delete(child);
    r(code);
  }));
  child.said = '';
  child.stderr.setEncoding('utf8').on('data', (t) => (child.said += t));
  return child;
};
/** Opens the workbench: its address, once it has said it, and how long that took. */
async function open(args = []) {
  const at = performance.now();
  const child = start('plate-studio', ['--no-open', ...args]);
  child.stdout.setEncoding('utf8').on('data', (t) => (child.said += t));
  for (;;) {
    const url = /http:\/\/127\.0\.0\.1:(\d+)\//.exec(child.said);
    if (url) return { child, url: url[0], port: Number(url[1]), ms: Math.round(performance.now() - at) };
    assert.ok(performance.now() - at < 30_000 && running.has(child), `the workbench did not open: ${child.said}`);
    await wait(10);
  }
}
const close = async (child) => {
  child.kill();
  await child.gone;
};
const ask = async (url, body) => {
  const r = await fetch(url, body ? { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: new URL(url).origin }, body: JSON.stringify(body) } : {});
  assert.ok(r.ok, `${url}: ${r.status} ${await r.clone().text()}`);
  return r.json();
};

/** Speaks MCP with the packed server over its standard streams. */
async function mcp(args = []) {
  const child = start('cad3d-mcp', args);
  const waiting = new Map();
  let last = 0;
  // Anything on standard output that is not the protocol is a fault, and is thrown here.
  createInterface({ input: child.stdout }).on('line', (l) => {
    const m = JSON.parse(l);
    waiting.get(m.id)?.(m);
  });
  const say = (m) => child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...m })}\n`);
  const request = async (method, params = {}) => {
    const id = ++last;
    const m = await new Promise((done, fail) => {
      waiting.set(id, done);
      child.gone.then((code) => fail(new Error(`cad3d-mcp ended (${code}): ${child.said}`)));
      say({ id, method, params });
    });
    assert.ok(!m.error, JSON.stringify(m.error));
    return m.result;
  };
  const about = await request('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'check', version: '1' } });
  say({ method: 'notifications/initialized' });
  const call = async (name, args = {}) => {
    const r = await request('tools/call', { name, arguments: args });
    const said = JSON.parse(r.content[0].text);
    assert.ok(!r.isError, `${name}: ${JSON.stringify(said)}`);
    return { ...said, images: r.content.filter((c) => c.type === 'image').length };
  };
  const end = async () => {
    child.stdin.end();
    assert.equal(await child.gone, 0, child.said);
  };
  return { about, request, call, end };
}

let taker;
let browser;
try {
  // File by file: on Windows `cpSync` ends Node without a word where a name is not in the code page.
  for (const f of listing(given)) {
    mkdirSync(join(app, f, '..'), { recursive: true });
    copyFileSync(join(given, f), join(app, f));
  }
  const sums = readFileSync(join(app, 'SHA256SUMS'), 'utf8').trim().split('\n').map((l) => l.split('  '));
  for (const [sum, name] of sums) assert.equal(sha256(readFileSync(join(app, name))), sum, name);
  assert.deepEqual(sums.map((s) => s[1]).concat('SHA256SUMS').sort(), listing(app).sort(), 'files no checksum tells of');
  const manifest = JSON.parse(readFileSync(join(app, 'manifest.json'), 'utf8'));
  report.commit = manifest.commit;
  saw('mọi tệp khớp SHA256SUMS', { files: sums.length, commit: manifest.commit });

  // From here on nobody may write there, not even an administrator.
  const before = all(app);
  if (windows) execFileSync('icacls', [app, '/deny', '*S-1-1-0:(OI)(CI)(WD,AD,WEA,WA,DC,DE)', '/T', '/C', '/Q'], { stdio: 'ignore' });
  else for (const d of [app, join(app, 'giay-phep')]) chmodSync(d, 0o555);
  let refused = false;
  try {
    writeFileSync(join(app, 'thử ghi'), '');
  } catch {
    refused = true;
  }
  if (!refused) await rm(join(app, 'thử ghi'));
  assert.ok(refused || (!windows && process.getuid() === 0), 'the folder can still be written to');
  saw('thư mục ứng dụng chỉ đọc', { app: app.slice(work.length + 1), refused });

  for (const name of ['cad3d-mcp', 'plate-studio']) {
    const r = spawnSync(program(name), ['--version'], { env, cwd: elsewhere, encoding: 'utf8' });
    assert.equal(r.status, 0, `${name} does not start: ${r.status} ${r.error ?? ''} ${r.stderr}`);
    assert.ok(readFileSync(join(app, 'CO-LENH.txt'), 'utf8').includes(r.stdout.trim()));
  }
  saw('cả hai chạy được khi PATH chỉ có System32', { programs: manifest.programs.map(({ name, version, machine, dlls, foreign }) => ({ name, version, machine, dlls, foreign })) });

  assert.ok(!existsSync(home));
  taker = createServer(() => {});
  const free = await new Promise((r) => taker.once('error', () => r(false)).listen(USUAL, '127.0.0.1', () => r(true)));
  const first = await open();
  assert.notEqual(first.port, USUAL);
  assert.ok(existsSync(kept), `no data folder at ${kept}`);
  assert.equal((await ask(`${first.url}api/meta`)).program, 'plate-studio');
  saw(`người dùng mới, cổng ${USUAL} đã bị chiếm`, { by: free ? 'phép thử này' : 'chương trình khác', port: first.port, ms: first.ms, data: kept.slice(home.length + 1) });

  // Whoever listens here is asked from outside as well: only this machine is answered.
  if (windows) {
    const said = execFileSync('powershell', ['-NoProfile', '-Command', `(Get-NetTCPConnection -OwningProcess ${first.child.pid}).LocalAddress | Sort-Object -Unique`], { encoding: 'utf8' }).trim().split(/\s+/);
    assert.deepEqual(said, ['127.0.0.1']);
    saw('chỉ nghe ở máy này', { addresses: said });
  } else {
    saw('chỉ nghe ở máy này', { addresses: 'chỉ xem trên Windows' });
  }

  const second = await open();
  assert.equal(await second.child.gone, 0);
  assert.equal(second.port, first.port);
  assert.match(second.child.said, /đã chạy sẵn/);
  saw('mở lần hai thì gặp lại lần đầu', { port: second.port });

  const digit = await ask(`${first.url}api/digits`, { name: 'Chữ số ở máy mới' });
  const text = JSON.stringify({ schema: 'hsa.segment-trace', version: 1 });
  const bad = await fetch(`${first.url}api/segment-traces`, { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: first.url.slice(0, -1) }, body: JSON.stringify({ text }) });
  assert.equal(bad.status, 422, 'a trace that breaks its contract was taken');

  const beside = await mcp();
  const tools = (await beside.request('tools/list')).tools.map((t) => t.name).sort();
  const seen = await beside.call('cad_open', { project: digit.id });
  assert.deepEqual([seen.version, seen.contentHash], [digit.version, digit.contentHash]);
  await beside.end();
  saw('cad3d-mcp thấy đúng dự án đang mở trên trang', { tools: tools.length, project: digit.id, contentHash: digit.contentHash });

  await close(first.child);
  const again = await open();
  const same = await ask(`${again.url}api/digits/${digit.id}`);
  assert.deepEqual([same.version, same.contentHash, same.name], [digit.version, digit.contentHash, digit.name]);
  assert.equal(again.port, first.port, 'a page still open would not find it again');
  saw('tắt rồi mở lại, dự án còn nguyên ở cùng địa chỉ', { version: same.version, port: again.port, ms: again.ms });

  const web = checkout && join(checkout, 'apps', 'plate-studio', 'web');
  const names = web ? readdirSync(web).filter((f) => statSync(join(web, f)).isFile()) : ['index.html', 'dock.html', 'digit.html', 'model.html'];
  for (const name of names) {
    const r = await fetch(again.url + name);
    assert.equal(r.status, 200, `${name} is not in the program`);
    const got = Buffer.from(await r.arrayBuffer());
    if (web) assert.equal(sha256(got), sha256(readFileSync(join(web, name))), `${name} is not the one of the checkout`);
  }
  saw('mọi tệp giao diện nằm trong chương trình', { files: names.length, comparedWithSource: Boolean(web) });

  const { chromium } = createRequire(import.meta.url)('playwright');
  browser = await chromium.launch();
  const p = await browser.newPage({ viewport: { width: 1366, height: 768 } });
  const outside = [];
  p.on('request', (r) => !r.url().startsWith(again.url) && !/^(blob|data):/.test(r.url()) && outside.push(r.url()));
  const faults = [];
  p.on('pageerror', (e) => faults.push(e.message));
  const asked = new Map();
  p.on('request', (r) => asked.set(r, performance.now()));
  for (const over of ['requestfinished', 'requestfailed']) p.on(over, (r) => asked.delete(r));
  /** Waits for what the page should show. Where it does not come, says what the page was at. */
  const shows = async (page, selector) => {
    try {
      await p.locator(selector).first().waitFor({ state: 'attached', timeout: 30_000 });
    } catch (e) {
      const headline = await p.locator('.headline').first().evaluate((x) => [x.getAttribute('aria-busy'), x.textContent.trim()], null, { timeout: 1000 }).catch(() => 'none');
      const waiting = [...asked].map(([r, from]) => `${r.method()} ${r.url().slice(again.url.length - 1)} for ${Math.round(performance.now() - from)} ms`);
      throw new Error(`${page || 'index.html'} does not come to rest: ${JSON.stringify({ headline, waiting, faults })}`, { cause: e });
    }
  };
  const begun = {};
  for (const page of ['', 'dock.html', 'digit.html']) {
    await p.goto(again.url + page);
    // Where there is no project of its kind, the page asks what to begin with and makes nothing.
    const first = p.locator('#begin-sample, #begin-new');
    await shows(page, '.headline[aria-busy="false"], #empty');
    begun[page || 'index.html'] = await first.isVisible() ? await first.innerText() : 'dự án đã có';
    if (await first.isVisible()) await first.click();
    await shows(page, '.headline[aria-busy="false"]');
    await p.screenshot({ path: join(out, `trang-${page.replace('.html', '') || 'tam-khoan'}.png`) });
  }
  // The page of declared models has no sample: what is empty says how to begin, and stays empty.
  // Programs from before it are tried too, and the files of their own checkout say so.
  if (names.includes('model.html')) {
    await p.goto(`${again.url}model.html`);
    await p.locator('#begin-paste').waitFor({ timeout: 30_000 });
    begun['model.html'] = await p.locator('#empty h1, #empty h2').first().innerText();
    await p.screenshot({ path: join(out, 'trang-model.png') });
  }
  assert.deepEqual([outside, faults], [[], []]);
  await browser.close();
  browser = null;
  saw('mọi trang mở được, không hỏi gì ngoài máy này', { requestsElsewhere: 0, begun });
  await close(again.child);

  const alone = await mcp(['--data-dir', join(home, 'Dự án riêng')]);
  const made = await alone.call('cad_create_digit', { name: 'Không cần bàn làm việc' });
  assert.equal(made.status, 'meetsRules');
  const looked = await alone.call('cad_open', { project: made.project });
  assert.equal(looked.contentHash, made.contentHash);
  await alone.end();
  saw('cad3d-mcp tự chạy khi không có bàn làm việc nào', { project: made.project, status: made.status });

  // A client that is gone takes the server with it: none is left that holds the port or the folder.
  assert.equal(running.size, 0);
  const shut = await new Promise((r) => connect(again.port, '127.0.0.1').once('connect', () => r(false)).once('error', () => r(true)));
  assert.ok(shut, 'something still answers');
  assert.deepEqual(all(app), before, 'something was written beside the programs');
  assert.deepEqual(readdirSync(elsewhere), [], 'something was written where they were started');
  saw('không còn tiến trình nào, thư mục ứng dụng không đổi', { files: before.length });
  report.status = 'passed';
} catch (e) {
  report.error = e.stack;
  console.error(e.stack);
  process.exitCode = 1;
} finally {
  await browser?.close();
  for (const child of running) child.kill('SIGKILL');
  await Promise.all([...running].map((c) => c.gone));
  taker?.close();
  writeFileSync(join(out, 'kiem-tra.json'), `${JSON.stringify(report, null, 2)}\n`);
  if (windows) spawnSync('icacls', [app, '/remove:d', '*S-1-1-0', '/T', '/C', '/Q'], { stdio: 'ignore' });
  else for (const d of [app, join(app, 'giay-phep')]) if (existsSync(d)) chmodSync(d, 0o755);
  await rm(work, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
}
console.log(report.status);
