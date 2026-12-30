// What the tables, the masks and the one command make of input that is wrong: each of these has to be
// told, and none may come out as passed.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import * as v2 from '../../connect/cases.mjs';
import { Checks } from '../../connect/checks.mjs';
import { violations } from '../../connect/schema.mjs';
import { sha256 } from '../../connect/store.mjs';
import { CASES, DRAWING, MISSING, table, verdict } from '../cases.mjs';
import { pluginOf } from '../hosts.mjs';
import { storesIn } from '../left.mjs';
import { kindsIn, masked } from '../mask.mjs';
import { ASKED, heldTo, matrix } from '../matrix.mjs';
import { reason } from '../profile.mjs';
import { rulesFor } from '../rules.mjs';
import { readReport } from '../supervise.mjs';
import { swept, tidied } from '../tidy.mjs';
import { PLUGINS, put, temp } from './standins.mjs';

const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url));
const schema = (name) => JSON.parse(readFileSync(file(`${name}.schema.json`), 'utf8'));
const passed = (ids) => ({ status: 'PASS', checks: ids.map((id) => ({ id, status: 'PASS', what: id, ms: 1 })) });
const ids = CASES.map((c) => c.id);

test('a case that is missing, left out or never asked for does not become passed', () => {
  const has = ['plugin', 'old'];
  const must = CASES.filter((c) => c.needs.every((n) => has.includes(n))).map((c) => c.id);
  const all = verdict(table(passed(must), has));
  // What only a machine can bring is not spoken of here, and that alone keeps it from being whole.
  assert.deepEqual([all.status, all.unmet, all.counts.MISSING], ['PARTIAL', [], ids.length - must.length]);
  const told = passed(must);
  for (const id of ids.filter((x) => !must.includes(x))) told.checks.push({ id, status: 'NOT_RUN', why: 'x' });
  assert.equal(verdict(table(told, has)).status, 'PASS');
  for (const id of must) {
    const gone = verdict(table({ ...told, checks: told.checks.filter((c) => c.id !== id) }, has));
    assert.deepEqual([gone.status, gone.unmet, gone.counts.MISSING], ['PARTIAL', [id], 1], id);
    const left = verdict(table({ ...told, checks: told.checks.map((c) => (c.id === id ? { id, status: 'NOT_RUN', why: 'x' } : c)) }, has));
    assert.deepEqual([left.status, left.unmet], ['PARTIAL', [id]], id);
    const bad = verdict(table({ ...told, checks: told.checks.map((c) => (c.id === id ? { id, status: 'FAIL', trouble: { code: 'X', why: 'x' } } : c)) }, has));
    assert.equal(bad.status, 'FAIL', id);
  }
  const none = table(null, has);
  assert.ok(none.every((c) => c.status === MISSING));
  assert.equal(verdict(none).status, 'PARTIAL');
  assert.equal(verdict([]).status, 'PARTIAL');
});

test('76, 81 and 84 are three lists, and each is told by its codes', () => {
  const [alone, page, layer, both] = [[], ['old', 'browser'], ['adapter'], ['adapter', 'old']].map(heldTo);
  assert.deepEqual([alone, page, layer, both].map((l) => l.length), [71, 76, 81, 84]);
  const less = (a, b) => a.filter((id) => !b.includes(id)).sort();
  assert.deepEqual(less(page, layer), ['B04', 'C21', 'S11', 'T14', 'T15']);
  assert.deepEqual(less(layer, page), ['A01', 'A02', 'A03', 'A04', 'A05', 'A06', 'A07', 'A08', 'A09', 'A10']);
  assert.deepEqual(less(both, layer), ['B04', 'C21', 'S11']);
  assert.deepEqual(less(page, both), ['T14', 'T15']);
  const known = { v2: v2.CASES.map((c) => c.id), v3: [...ids, ...DRAWING] };
  for (const a of ASKED) for (const k of ['v2', 'v3']) for (const id of a[k].split(' ').filter(Boolean)) assert.ok(known[k].includes(id), `${a.what}: ${k} has no ${id}`);
  const named = ASKED.flatMap((a) => a.v3.split(' '));
  // These two look after the runner itself: that nothing was changed, and that nothing runs on.
  assert.deepEqual(known.v3.filter((id) => !named.includes(id)), ['H06', 'H07']);
});

test('a result of version 2 that contradicts itself gets no line in the matrix', () => {
  const must = heldTo(['adapter']);
  const good = () => ({
    schema: 'hsa.cad-connect-result/v2', status: 'PASS', on: { os: 'x' }, counts: {}, required: { of: 81, passed: 81, unmet: [] },
    cases: v2.CASES.map((c) => ({ id: c.id, required: must.includes(c.id), status: must.includes(c.id) ? 'PASS' : 'NOT_RUN', why: 'x' })),
  });
  assert.equal(matrix([['a', good()]]).runs[0].required.length, 81);
  const one = (r, id) => r.cases.find((c) => c.id === id);
  for (const [what, spoil] of Object.entries({
    'a case is gone': (r) => r.cases.pop(),
    'a case stands twice': (r) => r.cases.push(r.cases[0]),
    'passed over one that was left out': (r) => { one(r, 'A05').status = 'NOT_RUN'; },
    'passed over one that is missing': (r) => { one(r, 'A05').status = 'MISSING'; },
    'passed over one that failed and was not asked for': (r) => { one(r, 'L01').status = 'FAIL'; },
    'nothing was asked for': (r) => { r.cases.forEach((c) => { c.required = false; }); r.required = { of: 0, passed: 0 }; },
    'another total': (r) => { r.required.of = 84; },
    'of another suite': (r) => { r.schema = 'x'; },
  })) {
    const r = good();
    spoil(r);
    assert.throws(() => matrix([['a', r]]), /^Error: a: /, what);
  }
});

test('paths of a machine are found in every spelling, and words that only look like one are not', () => {
  const kinds = (v, known) => [...kindsIn(v, known)].map((k) => `${k.kind} ${k.at}`);
  for (const p of ['C:\\Users\\Ân\\AppData\\Local\\x', 'd:/work/x', '\\\\server\\share\\x', '/home/an/x', 'mở "/Users/an/x"', 'plate-studio --data-dir "C:\\x y"']) assert.deepEqual(kinds({ a: [p] }), ['path a[]'], p);
  for (const p of ['shell.width', '14 / 2', 'mm/s', 'projects/docks', '1:1', 'cos(a)/root', 'A:B']) assert.deepEqual(kinds({ a: p }), [], p);
  assert.deepEqual(kinds({ a: 'nằm ở <Kho của Ân>/x' }, { folders: ['<Kho của Ân>'] }), ['path a']);
  assert.deepEqual(kinds({ id: 's-0123456789abcdef', x: `${'a'.repeat(64)}`, u: 'http://127.0.0.1:7413/x', image: { type: 'image', data: 'C:\\x' } }), ['id id', 'digest x', 'address u', 'picture image']);
});

test('the proposed mask takes the paths out, of errors too, and leaves every field in its place', () => {
  const [app, store] = ['C:\\Users\\Ân\\AppData\\Local\\HardwareStudioAI\\app', 'C:\\Users\\Ân\\AppData\\Local\\HardwareStudioAI\\cad'];
  const folders = { 'ứng dụng': app, kho: store };
  const answer = (o, isError = false) => ({ content: [{ type: 'text', text: JSON.stringify(o) }, { type: 'image', data: 'AAAA', mimeType: 'image/png' }], structuredContent: o, isError });
  // As R11 has it, without `workbench.run`: the mask may not put it there.
  const said = { dataFolder: store, exportsFolder: `${store}\\exports`, workspace: { id: '0123456789abcdef', folder: store }, workbench: { url: 'http://127.0.0.1:7413/', app: `${app}\\plate-studio.exe`, startCommand: `"${app}\\plate-studio.exe" --data-dir "${store}"` }, units: 'mm' };
  const before = structuredClone(said);
  const m = masked('cad_capabilities', answer(said), folders);
  assert.deepEqual(said, before, 'the answer itself was changed');
  assert.deepEqual([...kindsIn(m)].filter((k) => k.kind === 'path'), []);
  assert.deepEqual(Object.keys(m.structuredContent.workbench), ['url', 'app', 'startCommand']);
  assert.deepEqual([m.structuredContent.workspace.id, m.structuredContent.workbench.url, m.structuredContent.units, m.content[1].data], [said.workspace.id, said.workbench.url, 'mm', 'AAAA']);
  assert.deepEqual(JSON.parse(m.content[0].text), m.structuredContent, 'the words and the figures say two things');
  const file = masked('cad_export_verified', answer({ artifact: { file: `${store}\\exports\\DEN_R1.zip`, sha256: 'x' } }), folders);
  assert.equal(file.structuredContent.artifact.file, '<kho>/exports/DEN_R1.zip');
  const error = masked('cad_open', answer({ error: { code: 'notFound', message: `Không có trong ${store}.` } }, true), folders);
  assert.deepEqual([error.structuredContent.error, error.isError], [{ code: 'notFound', message: 'Không có trong <kho>.' }, true]);
});

test('what a directory asks for is told as lacking where it lacks, and never as passed or failed', (t) => {
  const at = put(temp(t), { ...PLUGINS['claude-plugin'](), '.npmrc': 'x', 'old.mcpb': 'x', 'README.md': 'quá ngắn' });
  const rows = rulesFor(pluginOf(at), at);
  assert.ok(rows.every((r) => ['MEETS', 'LACKS', 'PERSON'].includes(r.state) && r.source.startsWith('https://')));
  for (const re of [/README ít nhất/, /LICENSE/, /\.npmrc/, /\.mcpb/, /privacyPolicyUrl/]) assert.equal(rows.find((r) => re.test(r.rule)).state, 'LACKS', String(re));
});

test('a file that lists what was approved holds nothing that is not known, and no digest that is none', () => {
  const s = schema('approved-launchers');
  const good = { schema: 'hsa.approved-launchers/v1', plugins: [{ sha256: 'a'.repeat(64), path: 'claude-plugin', host: 'claude-plugin' }] };
  assert.deepEqual(violations(s, good), []);
  for (const bad of [{ ...good, plugins: [] }, { ...good, command: 'x' }, { ...good, plugins: [{ sha256: 'a' }] }, { ...good, plugins: [{ ...good.plugins[0], host: 'x' }] }]) assert.notDeepEqual(violations(s, bad), []);
});

test('no result can say that a client was verified, or that somebody else than the runner started it', () => {
  const s = schema('review-result');
  const good = {
    schema: 'hsa.cad-connect-review-result/v3', host: 'mcpb', column: 'x', status: 'PASS', startedBy: 'runner', clientVerified: { status: 'NOT_RUN', why: 'x' }, standIn: false,
    begun: 'x', on: { platform: 'x', arch: 'x', os: 'x', wine: false, node: 'x', ci: null }, package: null, plugin: null, manifest: {},
    launch: [{ server: 'x', launcher: 'package-node', declared: {} }], counts: { PASS: 1, FAIL: 0, BLOCKED: 0, NOT_RUN: 0, MISSING: 0 }, required: { of: 1, passed: 1 }, parts: [],
    cases: [{ id: 'H01', needs: ['plugin'], required: true, status: 'PASS' }],
  };
  assert.deepEqual(violations(s, good), []);
  for (const bad of [{ startedBy: 'client' }, { clientVerified: { status: 'PASS', why: 'x' } }, { cases: [] }, { launch: [] }, { host: 'all' }, { status: 'CLIENT_VERIFIED' }, { launch: [{ server: 'x', launcher: null, declared: {} }] }]) assert.notDeepEqual(violations(s, { ...good, ...bad }), [], JSON.stringify(bad));
});

test('the one command: a call that makes no sense, a package that is none and a file that was changed', (t) => {
  const at = temp(t);
  const run = (...args) => {
    const r = spawnSync(process.execPath, [file('review.mjs'), ...args], { encoding: 'utf8', timeout: 60_000 });
    return { code: r.status, out: r.stdout.trim(), err: r.stderr };
  };
  assert.equal(run().code, 2);
  assert.equal(run('--package', at, '--temp', at, '--out', join(at, 'a'), '--only', 'x').code, 2);
  put(join(at, 'full'), { 'x.json': '{}' });
  put(at, { 'approved.json': JSON.stringify({ schema: 'hsa.approved-launchers/v1', plugins: [{ sha256: 'a'.repeat(64), command: 'x' }] }) });
  const listed = run('--package', at, '--temp', at, '--out', join(at, 'b'), '--approved', join(at, 'approved.json'));
  assert.deepEqual([listed.code, /command/.test(listed.err)], [2, true], listed.err);
  assert.equal(run('--package', at, '--temp', at, '--out', join(at, 'full')).code, 2);
  const parts = { 'phat-hanh.json': '{}', 'bo-cai/a.mjs': 'x' };
  const list = Object.entries(parts).map(([f, v]) => `${sha256(v)}  ${f}\n`).join('');
  for (const [what, files] of Object.entries({
    'no installer': { 'x.txt': 'x' },
    'a file was changed': { ...parts, 'bo-cai/a.mjs': 'y', SHA256SUMS: list },
    'a file was put in': { ...parts, 'bo-cai/b.mjs': 'y', SHA256SUMS: list },
    'a file is gone': { 'phat-hanh.json': '{}', SHA256SUMS: list },
  })) {
    const out = join(at, 'ra', what);
    const r = run('--package', put(join(at, what), files), '--temp', at, '--out', out);
    assert.deepEqual([r.code, r.out], [1, 'FAIL'], `${what}\n${r.err}`);
    const s = JSON.parse(readFileSync(join(out, 'summary.json'), 'utf8'));
    assert.deepEqual([s.stopped.code, s.overall, violations(schema('review-summary'), s)], ['PACKAGE_CHANGED', null, []], what);
    assert.ok(Object.values(s.columns).every((c) => c.status === 'NOT_RUN'), what);
  }
});

test('where the installer stops, its own reason is told and not the end of its log', () => {
  assert.equal(reason('Install.\r\n\r\nBLOCKED: thiếu chỗ trên đĩa.\r\n\r\nKẾT QUẢ: BLOCKED\r\n\r\nError: the installer ended with 3\r\n    at x\r\n\r\nNode.js v22'), 'BLOCKED: thiếu chỗ trên đĩa.\nError: the installer ended with 3');
  assert.equal(reason('a\nb\nc\nd\ne'), 'b\nc\nd\ne');
});

test('a folder that cannot be removed, or a program that runs on, is told and does not end the run', async () => {
  const busy = () => { throw Object.assign(new Error('EBUSY: resource busy or locked'), { code: 'EBUSY' }); };
  const quiet = { nothingLeft: async () => 'không còn', remove() {} };
  assert.deepEqual(await tidied(quiet), { left: 'không còn', trouble: null });
  assert.equal((await tidied({ ...quiet, remove: busy })).trouble.code, 'NOT_CLEANED');
  assert.equal((await tidied(quiet, busy)).trouble.code, 'NOT_CLEANED');
  let removed = false;
  const last = await tidied({ nothingLeft: async () => { throw new Error('1 still run'); }, remove() { removed = true; } }, busy);
  assert.deepEqual([last.trouble.code, last.left, removed], ['ORPHAN', '1 still run', true]);
  // A part that writes its own report has a failed check for it, and none where the folder went.
  const c = new Checks('x');
  await swept(c, quiet);
  assert.equal(c.list.length, 0);
  await swept(c, { ...quiet, remove: busy });
  assert.deepEqual([c.status, c.list[0].status, c.list[0].trouble.code], ['FAIL', 'FAIL', 'NOT_CLEANED']);
});

test('the stores in a trial profile: its own, those that the installer makes, and any other', () => {
  const home = 'AppData\\Local\\HardwareStudioAI';
  const own = `${home}\\workspaces\\v1\\cad`;
  const [check, copy] = [`${home}\\phien-20261230100629812\\cad`, `${home}\\sao-luu\\20261230101349072\\workspaces\\v1\\cad`];
  assert.deepEqual(storesIn([own, check, copy], own), { ofTheInstallersOwnCheck: 1, backups: 1, odd: [] });
  const unix = (p) => p.replaceAll('\\', '/');
  assert.deepEqual(storesIn([own, check, copy].map(unix), unix(own)), { ofTheInstallersOwnCheck: 1, backups: 1, odd: [] });
  // A store that a packaged app keeps to itself is what this looks for, also where its name is close to a known one.
  for (const p of [`AppData\\Local\\Packages\\X_1\\LocalCache\\Local\\HardwareStudioAI\\workspaces\\v1\\cad`, `${home}\\workspaces\\v1\\cad 2`, `${home}\\sao-luu\\cad`, `AppData\\Local\\Packages\\X_1\\${copy}`, `AppData\\Roaming\\phien-1\\cad`])
    assert.deepEqual(storesIn([own, p], own).odd, [p]);
});

test('a report of version 2 is read by its own field, and a list under another name is no list', (t) => {
  const at = put(temp(t), { 'a.json': { status: 'PASS', cases: [{ id: 'P01', status: 'PASS' }] } });
  assert.equal(readReport(join(at, 'a.json'), { read: 'cases', exit: 0 }).code, null);
  assert.equal(readReport(join(at, 'a.json'), { exit: 0 }).code, 'RESULT_NOT_READ');
});
