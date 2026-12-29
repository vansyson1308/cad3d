// The parts of the checks that need no program: what they take for one store and for two, what they
// take out of a report, what they hold tools to. Each has a case that must be caught.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { BLOCKED, CannotRun, Checks, FAIL, NOT_RUN, PASS, exitCode, isWine, machine } from '../checks.mjs';
import { rightFolder, sameStore, seenBy } from '../judge.mjs';
import { installed, labIn } from '../package.mjs';
import { programs, trialFolder } from '../place.mjs';
import { leaks, redactor } from '../redact.mjs';
import { RIGHTS, difference, holdRights, reachesOut } from '../rights.mjs';
import { violations } from '../schema.mjs';
import { beforeOpening, changes, contents, copyTree, same, sha256, storeCode } from '../store.mjs';
import { TROUBLE, codeOf, trouble } from '../trouble.mjs';

const temp = (t) => {
  const at = mkdtempSync(join(tmpdir(), 'connect-test-'));
  t.after(() => rmSync(at, { recursive: true, force: true }));
  return at;
};
const side = (name, id, url, serves) => seenBy(name, { workspace: { id, folder: '/k' }, workbench: { url, servedByThisProcess: serves } });

test('one store is proved by one address, and never by the code of the store alone', () => {
  const [a, b] = ['http://127.0.0.1:7413/', 'http://127.0.0.1:9000/'];
  assert.equal(sameStore(side('C1', 'x', a, true), side('C2', 'x', a, false)).same, true);
  assert.equal(sameStore(side('C1', 'x', a, false), side('C2', 'x', a, false)).same, true, 'the application serves both');
  const other = sameStore(side('C1', 'x', a, true), side('C2', 'y', b, true));
  assert.deepEqual([other.same, other.code], [false, 'STORE_OTHER']);
  // Two folders of one path, as two applications with a private AppData have them.
  const twin = sameStore(side('C1', 'x', a, true), side('C2', 'x', b, true));
  assert.deepEqual([twin.same, twin.code], [false, 'STORE_TWIN']);
  assert.equal(sameStore(side('C1', 'x', a, true), side('C2', 'x', a, true)).code, 'STORE_TWIN', 'two cannot serve one store');
  const shut = sameStore(side('C1', 'x', null, false), side('C2', 'x', b, true));
  assert.deepEqual([shut.same, shut.code], [null, 'PAGE_CLOSED'], 'nothing is said where one side is not open');
});

test('the folder a side works in is held against its configuration', () => {
  assert.ok(rightFolder({ folder: '/k/a' }, '/k/a'));
  assert.ok(rightFolder({ folder: '/real/a' }, '/link/a', '/real/a'));
  assert.ok(!rightFolder({ folder: '/k/b' }, '/k/a'));
  assert.ok(!rightFolder({ folder: null }, '/k/a'));
});

test('a folder is judged before any server is started on it, and is not touched', (t) => {
  const at = temp(t);
  assert.equal(beforeOpening('workspaces/v1/cad').trouble.code, 'PATH_NOT_ABSOLUTE');
  assert.equal(beforeOpening(join(at, 'mất')).trouble.code, 'STORE_MISSING');
  writeFileSync(join(at, 'tệp'), 'x');
  assert.equal(beforeOpening(join(at, 'tệp')).trouble.code, 'STORE_NOT_A_FOLDER');
  mkdirSync(join(at, 'kho', 'docks'), { recursive: true });
  assert.equal(beforeOpening(join(at, 'kho')).trouble.code, 'STORE_EMPTY');
  writeFileSync(join(at, 'kho', 'docks', 'd-0.json'), '{}');
  const used = beforeOpening(join(at, 'kho'));
  assert.deepEqual([used.state, used.count.lightdock, used.trouble], ['used', 1, null]);
  assert.deepEqual(contents(join(at, 'kho')).map((f) => f.path), ['docks/d-0.json']);
});

test('files of a run are left out of a store, files of a project never', (t) => {
  const at = temp(t);
  mkdirSync(join(at, 'docks'));
  writeFileSync(join(at, 'docks', 'd-1.json'), '1');
  const before = [contents(at), storeCode(at)];
  for (const f of ['app.lock', 'app.port', 'app.key', 'app.run-0123abcd']) writeFileSync(join(at, f), 'x');
  assert.deepEqual([contents(at), storeCode(at)], before);
  // The same names deeper down, and names that only begin alike, are somebody's data.
  writeFileSync(join(at, 'docks', 'app.lock'), 'x');
  writeFileSync(join(at, 'app.lock.bak'), 'x');
  const d = changes(before[0], contents(at));
  assert.deepEqual(d, { added: ['app.lock.bak', 'docks/app.lock'], removed: [], changed: [] });
  assert.ok(!same(d));
  writeFileSync(join(at, 'docks', 'd-1.json'), '2');
  assert.deepEqual(changes(before[0], contents(at)).changed, ['docks/d-1.json']);
});

test('a store is copied with all in it, whatever letters its path holds', (t) => {
  const at = temp(t);
  const [from, to] = [join(at, "Kho thử của 'Ân'"), join(at, 'Bản sao')];
  mkdirSync(join(from, 'ồ', 'rỗng'), { recursive: true });
  writeFileSync(join(from, 'ồ', 'tệp.json'), 'x');
  writeFileSync(join(from, 'a'), 'y');
  copyTree(from, to);
  assert.deepEqual(contents(to), contents(from));
  assert.equal(contents(to).length, 2);
  // A recursive cpSync ends Node 22 on Windows at such a path, with no word of why.
  for (const f of readdirSync(new URL('../', import.meta.url)).filter((n) => n.endsWith('.mjs'))) assert.doesNotMatch(readFileSync(new URL(`../${f}`, import.meta.url), 'utf8'), /cpSync\(/, f);
});

test('programs are taken as installed only where a package or a handover names these very files', (t) => {
  const at = join(temp(t), "Gói 'thử'");
  const cad = join(at, 'app', 'cad3d');
  mkdirSync(cad, { recursive: true });
  const exe = process.platform === 'win32' ? '.exe' : '';
  const sums = {};
  for (const n of ['cad3d-mcp', 'plate-studio']) {
    // A program for Windows is known by its first two letters.
    const bytes = exe ? `MZ${n}` : n;
    writeFileSync(join(cad, n + exe), bytes);
    sums[n] = sha256(Buffer.from(bytes));
  }
  assert.equal(installed(at).status, NOT_RUN, 'nobody says what these files are');
  const says = (of, commit = 'a'.repeat(40)) => writeFileSync(join(at, 'release-manifest.json'), JSON.stringify({ cad3d: { sha: commit, clean: true }, sha256: { 'app/cad3d/cad3d-mcp.exe': of['cad3d-mcp'], 'app/cad3d/plate-studio.exe': of['plate-studio'] } }));
  says(sums);
  assert.deepEqual([installed(at).status, installed(at).known[0].cadCommit], [PASS, 'a'.repeat(40)]);
  says({ ...sums, 'plate-studio': 'b'.repeat(64) });
  assert.deepEqual([installed(at).status, installed(at).wrong], [FAIL, ['plate-studio is not the file that the package names']]);
  // The package is whole, and yet built from another commit than the one that was handed over.
  says(sums);
  const contract = join(at, 'cad-contract.json');
  writeFileSync(contract, JSON.stringify({ sourceSha: 'c'.repeat(40) }));
  const other = installed(at, contract);
  assert.equal(other.status, FAIL);
  assert.ok(other.wrong.some((w) => w.startsWith('the package was built from aaaa')));
  assert.ok(other.wrong.some((w) => w.includes('$.launch is missing')), 'a contract that is not whole is taken');
  assert.equal(installed(join(at, 'mất')).status, FAIL);
  assert.equal(labIn(at), null);
  mkdirSync(join(at, 'app', 'labwired', 'apps', 'machlab', 'mcp'), { recursive: true });
  writeFileSync(join(at, 'app', 'labwired', 'apps', 'machlab', 'mcp', 'server.mjs'), '');
  assert.ok(labIn(at).endsWith('server.mjs'));
});

test('no check works in a folder where people keep projects', (t) => {
  const at = temp(t);
  const env = { ...process.env, HARDWARE_STUDIO_DATA: join(at, 'HardwareStudioAI') };
  assert.throws(() => trialFolder(join(at, 'HardwareStudioAI', 'workspaces'), env), /is where projects are kept/);
  assert.throws(() => trialFolder(join(at, 'HardwareStudioAI'), env), /is where projects are kept/);
  const trial = trialFolder(join(at, 'thử'), env);
  assert.match(trial.root, /Thử nối của 'Ân' /);
  trial.remove();
  assert.deepEqual(contents(join(at, 'thử')), []);
  assert.throws(() => programs(join(at, 'không có')), (e) => e.trouble === 'PROGRAM_MISSING');
});

test('folders, names and keys go out of a report, however they are written', () => {
  const key = 'ab'.repeat(32);
  const clean = redactor({ '<kho>': 'C:\\Users\\Nguyễn Ân\\AppData\\Local\\HardwareStudioAI', '<gói>': '/srv/goi cai' });
  clean.secret(key);
  const said = clean({
    folder: 'C:\\Users\\Nguyễn Ân\\AppData\\Local\\HardwareStudioAI\\workspaces',
    json: JSON.stringify({ at: 'C:\\Users\\Nguyễn Ân\\AppData\\Local\\HardwareStudioAI' }),
    slashes: 'C:/Users/Nguyễn Ân/AppData/Local/HardwareStudioAI/x',
    url: 'file:///srv/goi%20cai/x',
    home: join(homedir(), 'x'),
    list: [`Authorization: Bearer ${key}`, key],
    somebody: '/home/an/kho',
    sum: 'c'.repeat(64),
  });
  const text = JSON.stringify(said);
  for (const bad of ['Nguyễn', 'goi%20cai', homedir(), key, '/home/an']) assert.ok(!text.includes(bad), `${bad} is still in ${text}`);
  assert.equal(said.sum, 'c'.repeat(64), 'a sum is no key');
  assert.match(said.folder, /^<kho>/);
  assert.deepEqual(leaks(text, { secrets: [key], folders: ['/srv/goi cai'] }), []);
  assert.ok(leaks('at /srv/goi cai/x', { folders: ['/srv/goi cai'] }).length, 'a folder that was left in is found');
  assert.ok(leaks(`x ${key}`, { secrets: [key] }).length, 'a key that was left in is found');
  // Given with one slash and answered with the other, as a program on Windows answers.
  const other = redactor({ '<chương trình>': "D:/Gói 'thử' cai" });
  const answer = { app: "D:\\Gói 'thử' cai\\app\\cad3d\\plate-studio.exe" };
  assert.equal(other(answer).app, '<chương trình>\\app\\cad3d\\plate-studio.exe');
  assert.ok(leaks(JSON.stringify(answer), { folders: ["D:/Gói 'thử' cai"] }).length, 'and it is found when it was left in');
  // A folder that is not on a drive has one way of writing its slashes.
  assert.equal(redactor({ '<gói>': '/srv/goi cai' })('\\srv\\goi cai'), '\\srv\\goi cai');
});

const toolsOf = () => Object.entries(RIGHTS).map(([name, r]) => ({ name, inputSchema: { type: 'object', properties: { project: { type: 'string' } } }, annotations: { readOnlyHint: !['draft', 'keep'].includes(r.does), openWorldHint: false, destructiveHint: false } }));

test('a tool that writes more than it says, reaches out, or is not known is found', () => {
  assert.deepEqual(holdRights(toolsOf()), []);
  const wide = toolsOf();
  wide.find((t) => t.name === 'cad_open').annotations.readOnlyHint = false;
  wide.push({ name: 'cad_shell', annotations: {} });
  assert.deepEqual(holdRights(wide), ['cad_open is told to write', 'cad_shell is not known here']);
  assert.ok(holdRights(toolsOf().slice(1)).includes(`${Object.keys(RIGHTS)[0]} is missing`));
  assert.deepEqual(reachesOut(toolsOf()), []);
  const out = toolsOf();
  out[0].inputSchema.properties.output_path = { type: 'string' };
  out[1].inputSchema.properties.more = { type: 'array', items: { type: 'object', properties: { command: { type: 'string' } } } };
  assert.equal(reachesOut(out).length, 2);
});

test('what stands between a client and the server may rename a tool, and nothing else goes unseen', () => {
  assert.deepEqual(difference(toolsOf(), toolsOf()), []);
  assert.deepEqual(difference(toolsOf(), toolsOf().map((t) => ({ ...t, name: `x_${t.name}` })), (n) => `x_${n}`), []);
  const changed = toolsOf();
  changed[0] = { ...changed[0], inputSchema: { type: 'object' } };
  changed[1] = { ...changed[1], annotations: undefined };
  changed.pop();
  changed.push({ name: 'run_command' });
  const rows = difference(toolsOf(), changed);
  const fields = rows.map((r) => `${r.tool}.${r.field}`);
  for (const f of [`${changed[0].name}.inputSchema`, `${changed[1].name}.annotations`]) assert.ok(fields.includes(f), fields.join(' '));
  assert.ok(rows.some((r) => r.tool === Object.keys(RIGHTS).at(-1)), 'a tool that is gone');
  assert.ok(rows.some((r) => r.tool === 'run_command'), 'a tool that came with it');
});

test('a result is PASS only where everything passed, and says what was left out', async () => {
  const quiet = console.error;
  console.error = () => {};
  try {
    const run = async (...parts) => {
      const c = new Checks('x');
      for (const [k, p] of parts.entries()) await (p === BLOCKED ? c.leave(`K${k}`, 'k', BLOCKED, 'y') : c.check(`K${k}`, 'k', p));
      return c.status;
    };
    const [ok, bad, not] = [() => {}, () => assert.fail('x'), () => { throw new CannotRun('y'); }];
    assert.deepEqual([await run(ok), await run(ok, not), await run(ok, BLOCKED), await run(ok, not, bad), await run(not), await run()], [PASS, 'PARTIAL', BLOCKED, FAIL, 'PARTIAL', 'PARTIAL']);
    assert.deepEqual([PASS, FAIL, 'PARTIAL', BLOCKED, NOT_RUN].map(exitCode), [0, 1, 3, 3, 3]);
  } finally {
    console.error = quiet;
  }
});

test('a run in Wine does not call itself a run on Windows', (t) => {
  const at = temp(t);
  mkdirSync(join(at, 'system32'));
  assert.equal(isWine({ SystemRoot: at }), false);
  writeFileSync(join(at, 'system32', 'winecfg.exe'), '');
  assert.equal(isWine({ SystemRoot: at }), true);
  assert.equal(/^Wine/.test(machine().os), machine().wine);
});

test('every trouble has what it is and what to do in Vietnamese, and no advice to delete a lock', () => {
  for (const code of Object.keys(TROUBLE)) {
    const t = trouble(code);
    assert.ok(t.what.length > 10 && t.todo.length > 10, code);
    assert.match(t.what + t.todo, /[ăâđêôơưàáảãạèéẻẽẹìíỉĩịòóỏõọùúủũụỳýỷỹỵ]/i, code);
    assert.doesNotMatch(t.todo, /(?<!Đừng |đừng |không )xóa app\.lock/i, code);
  }
  assert.equal(codeOf(new Error('anything')), 'UNKNOWN');
});

test('a file handed over is held to its schema', () => {
  const schema = JSON.parse(readFileSync(new URL('../cad-contract.schema.json', import.meta.url), 'utf8'));
  const all = violations(schema, {});
  for (const k of schema.required) assert.ok(all.includes(`$.${k} is missing`), k);
  const small = { type: 'object', additionalProperties: false, required: ['a'], properties: { a: { $ref: '#/$defs/n' }, p: { $ref: 'x' } }, $defs: { n: { type: ['integer', 'null'], minimum: 1 } } };
  assert.deepEqual(violations(small, { a: 2 }), []);
  assert.deepEqual(violations(small, { a: null }), []);
  assert.deepEqual(violations(small, { a: 0, b: 1 }), ['$.a is below 1', '$.b is not known']);
  assert.deepEqual(violations(small, { a: 1.5 }), ['$.a is number, not integer or null']);
  assert.throws(() => violations({ maxItems: 1 }, []), /maxItems/, 'what is not checked is not passed over');
  const path = schema.$defs.relative;
  assert.deepEqual(violations(path, 'app/cad3d/cad3d-mcp.exe'), []);
  for (const bad of ['/app/x', '\\app', 'C:\\app', 'a/../../x', '..']) assert.equal(violations(path, bad).length, 1, bad);
});

test('the trace beside the checks is what the exercise says, and calls itself test data', () => {
  const bytes = readFileSync(new URL('../fixtures/light-51-twice.json', import.meta.url));
  const t = JSON.parse(bytes);
  assert.deepEqual([t.samples, t.outputs, t.source], [[80, 51, 20, 51, 80], [0, 0, 1, 1, 0], 'fixture']);
  assert.equal(bytes.toString('utf8'), `${JSON.stringify(t)}\n`);
  assert.equal(sha256(bytes).length, 64);
});
