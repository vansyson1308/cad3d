// The parts of the checks that need no program: what they take for one store and for two, what they
// take out of a report, what they hold tools to. Each has a case that must be caught.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { deflateRawSync } from 'node:zlib';

import { drawsWith, pictureNote, whileDrawn } from '../browser.mjs';
import { BLOCKED, CannotRun, Checks, FAIL, NOT_RUN, PASS, exitCode, isWine, leftOf, machine } from '../checks.mjs';
import { CASES, GREW, NEEDS, PROFILES, READ_ONLY, required, table, verdict } from '../cases.mjs';
import { answerIn, baseOf, rightFolder, sameSession, seenAt, seenBy } from '../judge.mjs';
import { SERIES, agrees, byRule } from '../light.mjs';
import { installed, labIn, sumsInZip } from '../package.mjs';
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
const [X, Y] = ['http://127.0.0.1:7413/', 'http://127.0.0.1:9000/'];
const [R, Q] = ['ab470c20fe87e5a5', '0123456789abcdef'];
/** A client that answers so. A build of round 11 leaves `run` out altogether. */
const side = (name, id, url, run, serves = false) => seenBy(name, { workspace: { id, folder: '/k' }, workbench: { url, servedByThisProcess: serves, ...(run !== undefined && { run }) } });
/** Plate Studio, open at `url`. */
const page = (id, url, run) => seenAt('Studio', url, { program: 'plate-studio', place: id, dataFolder: '/k', run });
const say = (a, b, again = a, o) => {
  const v = sameSession(a, b, again, o);
  return `${v.state} ${v.code ?? v.how}`;
};

test('one session is proved by one run, one address and one code of the store, read live', () => {
  const studio = page('x', X, R);
  assert.equal(say(studio, side('C1', 'x', X, R)), 'SAME run');
  assert.equal(say(studio, side('C1', 'x', X, R), studio, { expected: 'x' }), 'SAME run');
  assert.equal(say(studio, side('C1', 'x', X, R), studio, { expected: 'z' }), 'UNKNOWN STORE_UNEXPECTED');
  assert.equal(say(studio, side('C1', 'y', Y, Q)), 'MISMATCH STORE_OTHER');
  // Two folders of one path, as two applications with a private AppData have them.
  assert.equal(say(studio, side('C1', 'x', Y, Q)), 'MISMATCH STORE_TWIN', 'one code of the store is taken for one store');
  // And one after the other at one address: what was read of the first is no evidence for the second.
  assert.equal(say(studio, side('C1', 'x', X, Q), page('x', X, Q)), 'UNKNOWN SESSION_CHANGED', 'one address is taken for one store');
  assert.equal(say(studio, side('C1', 'x', X, Q)), 'MISMATCH STORE_TWIN');
  assert.equal(say(studio, side('C1', 'x', X, R), seenAt('Studio', X, null)), 'UNKNOWN SESSION_CHANGED');
  assert.equal(say(studio, side('C1', 'x', null, null)), 'UNKNOWN PAGE_CLOSED', 'something is said where one side is not open');
  // Evidence that contradicts itself is none.
  assert.equal(say(studio, side('C1', 'y', X, R)), 'UNKNOWN EVIDENCE_ODDS');
  assert.equal(say(studio, side('C1', 'x', Y, R)), 'UNKNOWN EVIDENCE_ODDS');
  assert.equal(say(side('C1', 'x', X, R, true), side('C2', 'x', X, R, true)), 'UNKNOWN EVIDENCE_ODDS', 'two cannot serve one store');
});

test('a build that does not tell its run is never called the same, and two ports are two', () => {
  const [studio, old] = [page('x', X, '0a1b2c3d4e5f'), side('C1', 'x', X)];
  assert.equal(old.run, null);
  assert.equal(say(studio, old), 'UNKNOWN RUN_MISSING');
  assert.equal(say(studio, side('C1', 'x', Y)), 'MISMATCH STORE_TWIN');
  assert.equal(say(studio, side('C1', 'y', X)), 'UNKNOWN EVIDENCE_ODDS');
  for (const odd of [12, '', true, {}, null]) assert.equal(side('C1', 'x', X, odd).run, null, `${JSON.stringify(odd)} is taken for a run`);
});

test('an address is told by its base, and only one of this machine is one', () => {
  for (const url of [X, 'http://127.0.0.1:7413', `${X}dock.html#project=d-1&sample=3`, `${X}?x=1`, 'http://localhost:7413/#a', 'HTTP://LOCALHOST:7413/']) assert.deepEqual(baseOf(url), { base: X }, url);
  assert.deepEqual(baseOf(Y), { base: Y });
  for (const url of ['http://[::1]:7413/', 'https://127.0.0.1:7413/', 'http://an@127.0.0.1:7413/', 'http://127.0.0.1/', 'http://192.168.1.5:7413/', 'http://localhost.example.com:7413/', 'http://127.0.0.1.example.com:7413/', 'file:///etc/passwd', 'javascript:1', '7413', '', null]) {
    const { base, why } = baseOf(url);
    assert.ok(base === null && why, String(url));
  }
  const studio = page('x', X, R);
  assert.equal(say(studio, side('C1', 'x', 'http://localhost:7413/dock.html#project=d-1', R)), 'SAME run', 'a fragment makes two of one');
  assert.equal(say(studio, side('C1', 'x', 'http://[::1]:7413/', R)), 'UNKNOWN ADDRESS_ODD');
  // Another program that listens there is no workbench, whatever it calls its store.
  assert.equal(seenAt('Studio', X, { program: 'x', place: 'x', run: R }).url, null);
});

test('the answer of an assistant is found in what was copied from the conversation', () => {
  const can = { workspace: { id: 'x', folder: 'C:\\k' }, workbench: { url: X, run: R } };
  const text = JSON.stringify(can);
  for (const said of [text, `Kết quả:\n\`\`\`json\n${text}\n\`\`\`\nXong.`, JSON.stringify({ content: [{ type: 'text', text }] }), JSON.stringify({ jsonrpc: '2.0', id: 1, result: { content: [], structuredContent: can } })]) assert.deepEqual(answerIn(said), can, said);
  for (const said of ['', 'không có gì', '{', '{"a":1}', '[]', '{"content":[]}']) assert.equal(answerIn(said), null, said);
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

test('every case is spoken of by its part, and none is there twice', () => {
  const ids = CASES.map((c) => c.id);
  assert.equal(new Set(ids).size, ids.length);
  for (const part of new Set(CASES.map((c) => c.part))) {
    const source = readFileSync(new URL(`../${part}.mjs`, import.meta.url), 'utf8');
    const spoken = new Set([...source.matchAll(/'([PCTSABL]\d\d[b]?)'/g)].map((m) => m[1]));
    assert.deepEqual([...spoken].filter((id) => !id.endsWith('00')).sort(), CASES.filter((c) => c.part === part).map((c) => c.id).sort(), part);
  }
  for (const c of CASES) for (const n of c.needs) assert.ok(NEEDS[n], `${c.id} needs ${n}`);
  for (const list of [...Object.values(PROFILES), [...READ_ONLY]]) for (const x of list) assert.ok(NEEDS[x] || ids.includes(x), x);
  // Those of version 1 are all still here, or have become others.
  const first = 'P01 P02 P03 P04 P05 P06 P07 P08 P09 P10 P11 P12 P13 P14 P14b P15 P15b P16 P17 P18 P19 P20 P21 P22 C01 C02 C03 C04 C05 C06 C07 C07b C08 C09 C10 C11 C12 C13 C14 C15 C16 C17 C18 C19 C20 C21 C22 C23 T01 T02 T03 T04 T05 T06 T07 T08 T09 T10 T11'.split(' ');
  for (const id of first) for (const now of GREW[id] ?? [id]) assert.ok(ids.includes(now), `${id} was dropped`);
});

test('a run passes only where all that its profile asks for passed, and a case left unsaid is found', () => {
  const how = { profile: 'programs', mode: 'temporary-draft' };
  const reports = () => Object.fromEntries(['probe', 'two-clients', 'trace', 'session', 'bench'].map((part) => [part, { checks: CASES.filter((c) => c.part === part).map((c) => ({ id: c.id, what: 'x', status: c.needs.length ? NOT_RUN : PASS, ms: 1, why: c.needs.length ? 'y' : undefined })) }]));
  const of = (r, more = {}) => verdict(table(r, { ...how, ...more }));
  assert.equal(of(reports()).status, PASS);
  for (const profile of ['all', 'package', 'pilot']) assert.equal(of(reports(), { profile }).status, 'PARTIAL', profile);
  assert.ok(of(reports(), { profile: 'pilot' }).unmet.some((c) => c.id === 'A01'));
  const lost = reports();
  lost['two-clients'].checks.pop();
  assert.deepEqual([of(lost).status, of(lost).counts.MISSING, exitCode(of(lost).status)], ['PARTIAL', 1, 3]);
  // What is not required is held to be there all the same.
  const quiet = reports();
  quiet.trace.checks = quiet.trace.checks.filter((c) => c.id !== 'T01');
  assert.equal(of(quiet).status, 'PARTIAL');
  const bad = reports();
  bad['two-clients'].checks.find((c) => c.id === 'C22').status = FAIL;
  assert.equal(of(bad).status, FAIL, 'a case that failed and was not asked for is passed over');
  assert.equal(of({ ...reports(), session: null }).counts.MISSING, 12, 'a part that left no report');
  assert.equal(of({}, { stopped: 'WRONG_VERSION' }).status, 'PARTIAL');
  assert.equal(verdict([]).status, 'PARTIAL', 'nothing at all is passed');
  assert.equal(verdict(table(reports(), how), [FAIL]).status, FAIL);
  const p10 = CASES.find((c) => c.id === 'P10');
  assert.deepEqual([required(p10, how), required(p10, { ...how, mode: 'read-only' })], [true, false]);
  const l04 = CASES.find((c) => c.id === 'L04');
  assert.deepEqual([undefined, 'temporary-draft'].map((studioMode) => required(l04, { ...how, has: ['studio'], studioMode })), [false, true], 'a draft is asked for in a Studio that may only be looked at');
  assert.equal(of(reports(), { has: ['old'] }).status, 'PARTIAL', 'what was brought is not asked for');
  assert.equal(required(CASES.find((c) => c.id === 'C22'), { profile: 'all', mode: 'temporary-draft' }), true);
});

test('the table of the light exercise follows its rule, and sees a list that ends early', () => {
  assert.deepEqual(SERIES.map((s) => s.samples.length), [5, 7, 7]);
  for (const { samples, outputs } of SERIES) {
    assert.deepEqual(byRule(samples), outputs);
    agrees({ samples, outputs });
    assert.throws(() => agrees({ samples, outputs: outputs.slice(0, -1) }), /samples and/);
    assert.throws(() => agrees({ samples, outputs: [...outputs, 0] }), /samples and/);
    for (const k of outputs.keys()) assert.throws(() => agrees({ samples, outputs: outputs.with(k, 1 - outputs[k]) }), new RegExp(`sample ${k + 1}:`));
    assert.throws(() => agrees({ samples: samples.toReversed(), outputs: outputs.toReversed() }));
  }
  assert.throws(() => agrees({ samples: [80], outputs: [0] }), /no series/);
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
  const says = (of, commit = 'a'.repeat(40)) => writeFileSync(join(at, 'release-manifest.json'), JSON.stringify({ cad3d: { sha: commit, clean: true }, sha256: Object.fromEntries(Object.entries(of).map(([n, sum]) => [`app/cad3d/${n}${exe}`, sum])) }));
  says(sums);
  assert.deepEqual([installed(at).status, installed(at).known[0].cadCommit], [PASS, 'a'.repeat(40)]);
  says({ ...sums, 'plate-studio': 'b'.repeat(64) });
  assert.deepEqual([installed(at).status, installed(at).trouble, installed(at).wrong], [FAIL, 'PACKAGE_ODD', ['plate-studio is not the file that the package names']]);
  // The package is whole, and yet built from another commit than the one that was handed over.
  says(sums);
  const contract = join(at, 'cad-contract.json');
  writeFileSync(contract, JSON.stringify({ sourceSha: 'c'.repeat(40) }));
  const other = installed(at, contract);
  assert.deepEqual([other.status, other.trouble], [FAIL, 'WRONG_VERSION']);
  assert.ok(other.wrong.some((w) => w.startsWith('the package was built from aaaa')));
  assert.ok(other.wrong.some((w) => w.includes('$.launch is missing')), 'a contract that is not whole is taken');
  assert.equal(installed(join(at, 'mất')).status, FAIL);
  assert.equal(labIn(at), null);
  mkdirSync(join(at, 'app', 'labwired', 'apps', 'machlab', 'mcp'), { recursive: true });
  writeFileSync(join(at, 'app', 'labwired', 'apps', 'machlab', 'mcp', 'server.mjs'), '');
  assert.ok(labIn(at).endsWith('server.mjs'));
});

test('what lies in a ZIP is told by its bytes, stored or deflated', () => {
  const files = [['goi/app/cad3d-mcp.exe', 'một', 8], ['goi/khác/cad3d-mcp.exe', 'hai', 0], ['goi/cad3d-mcp.exe.txt', 'ba', 0]];
  const [parts, list] = [[], []];
  let at = 0;
  for (const [name, text, how] of files) {
    const [n, plain] = [Buffer.from(name), Buffer.from(text)];
    const packed = how ? deflateRawSync(plain) : plain;
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(n.length, 26);
    const entry = Buffer.alloc(46);
    entry.writeUInt32LE(0x02014b50, 0);
    entry.writeUInt16LE(how, 10);
    entry.writeUInt32LE(packed.length, 20);
    entry.writeUInt16LE(n.length, 28);
    entry.writeUInt32LE(at, 42);
    parts.push(local, n, packed);
    list.push(entry, n);
    at += 30 + n.length + packed.length;
  }
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(at, 16);
  const zip = Buffer.concat([...parts, ...list, end]);
  assert.deepEqual(sumsInZip(zip, ['cad3d-mcp.exe', 'mất']), { 'cad3d-mcp.exe': ['một', 'hai'].map((x) => sha256(Buffer.from(x))), mất: [] });
  assert.throws(() => sumsInZip(Buffer.from('không phải ZIP'), []), /no ZIP/);
  assert.throws(() => sumsInZip(Buffer.concat([Buffer.from('x'), zip]), []), /not whole/);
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

test('what runs on for a trial is found by its folder, not by its number', { timeout: 60_000 }, async (t) => {
  const trial = trialFolder(temp(t));
  assert.match(await trial.nothingLeft(), /^không còn/);
  const child = spawn(process.execPath, ['-e', 'setTimeout(() => {}, 50_000)', trial.at('kho')], { stdio: 'ignore', windowsHide: true });
  t.after(() => child.kill());
  await assert.rejects(trial.nothingLeft(1000), (e) => e.trouble === 'ORPHAN' && !e.message.includes(trial.root));
  child.kill();
  assert.match(await trial.nothingLeft(), /^không còn/);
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
    // As version 1 told it: whoever reads `parts[].left` of a result finds a list in each.
    const all = new Checks('x');
    for (const [k, p] of [ok, bad, not].entries()) await all.check(`K${k}`, 'k', p);
    assert.deepEqual(leftOf(all.report()), [{ id: 'K1', what: 'k', status: FAIL, why: 'UNKNOWN: x' }, { id: 'K2', what: 'k', status: NOT_RUN, why: 'y' }]);
    assert.deepEqual(leftOf({ checks: [{ id: 'K0', status: PASS }] }), []);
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
  const v1 = JSON.stringify(violations(schema, { contractVersion: 1 }));
  assert.ok(v1.includes('$.contractVersion is not 2'), 'a contract of version 1 is taken for one of version 2');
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

/** Waits as a page of Playwright's does, for a page that is only made up here. */
const waiting = async (f, x, { timeout }) => {
  for (const end = Date.now() + timeout; ; ) {
    const found = f(x);
    if (found) return { jsonValue: async () => found };
    if (Date.now() > end) throw new Error('Timeout');
    await new Promise((r) => setTimeout(r, 5));
  }
};

test('a browser that draws no solid is why a check cannot run, not a fault of the program', async (t) => {
  t.after(() => delete globalThis.document);
  const page = { evaluate: async (f) => f(), waitForFunction: waiting };
  const having = (gl, note) => {
    globalThis.document = { createElement: () => ({ getContext: (kind) => (kind === 'webgl2' ? gl : null) }), getElementById: () => note };
    return page;
  };
  await assert.rejects(drawsWith(having(null), 20), (e) => e instanceof CannotRun && /WebGL 2/.test(e.message));
  const gl = { RENDERER: 1, getParameter: (k) => (k === 2 ? 'a card' : 'masked'), getExtension: () => ({ UNMASKED_RENDERER_WEBGL: 2 }) };
  assert.equal(await drawsWith(having(gl)), 'a card');
  assert.equal(await drawsWith(having({ ...gl, getExtension: () => null })), 'masked');
  assert.equal(await pictureNote(having(gl, { hidden: true, innerText: 'cũ' })), '');
  assert.equal(await pictureNote(having(gl, { hidden: false, innerText: 'Không xem được 3D' })), 'Không xem được 3D');
});

test('a picture is judged only while the page has its drawing, and a page that does not get it back fails', async (t) => {
  // The page as far as the check asks it: its note, and what the browser said of the drawing.
  const page = () => {
    const note = { hidden: true, innerText: '' };
    globalThis.window = { drawingSaid: [] };
    globalThis.document = { getElementById: () => note, querySelector: () => null };
    const p = {
      evaluate: async (f, x) => f(x),
      waitForFunction: waiting,
      lose: () => { window.drawingSaid.push('lost 1 ms'); Object.assign(note, { hidden: false, innerText: 'Không xem được 3D' }); },
      restore: () => { window.drawingSaid.push('restored 2 ms'); note.hidden = true; },
    };
    return p;
  };
  t.after(() => { delete globalThis.window; delete globalThis.document; });
  const fast = { back: 60, word: 30 };
  const blank = () => { throw new Error('no solid is drawn on this picture'); };

  let p = page();
  let taken = [];
  assert.equal(await whileDrawn(p, taken, async () => true, fast), true);
  assert.deepEqual(taken, []);

  // Nothing drawn and nothing said of it: that is the page's fault, and is not tried again.
  let looks = 0;
  await assert.rejects(whileDrawn(p, taken, async () => { looks += 1; blank(); }, fast), /no solid is drawn.*"said":\[\]/);
  assert.equal(looks, 1);

  // Taken away while it is looked at, with the word of it late, and given back.
  p = page();
  let first = true;
  const once = async () => {
    if (!first) return false;
    first = false;
    setTimeout(p.lose, 10);
    setTimeout(p.restore, 40);
    blank();
  };
  assert.equal(await whileDrawn(p, taken, once, fast), false);
  assert.equal(taken.length, 1);
  assert.ok(taken[0].back >= 0);

  // A picture that was taken as the drawing went is none, even if something could be read from it.
  [p, taken, first] = [page(), [], true];
  assert.equal(await whileDrawn(p, taken, async () => { if (!first) return 'after'; first = false; p.lose(); setTimeout(p.restore, 10); return 'before'; }, fast), 'after');

  // Not given back, and taken away again and again.
  [p, taken] = [page(), []];
  p.lose();
  await assert.rejects(whileDrawn(p, taken, async () => true, fast), /did not get its drawing back in 60 ms/);
  assert.equal(taken[0].back, null);
  [p, taken] = [page(), []];
  await assert.rejects(whileDrawn(p, taken, async () => { p.lose(); p.restore(); return true; }, fast), /keeps taking the drawing away/);
});
