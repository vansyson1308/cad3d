// The gate of version 5 and the matrix, on runs that are made up here to the letter: each fault is put in
// by itself, and each has to be seen.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { CASES, required } from '../cases.mjs';
import { FIXED, gathered, table, told } from '../gather.mjs';
import { gate } from '../gate.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const json = (...p) => JSON.parse(readFileSync(join(here, '..', ...p), 'utf8'));
const profiles = json('profiles.json');
const v4 = json('..', 'review4', 'profiles.json');
const { runtimes } = json('runtimes.json');
const OLD = 'de5f00f595e10316ffdb23b2a177d6b7601e3614';
const root = mkdtempSync(join(tmpdir(), 'review5-gate-'));
after(() => rmSync(root, { recursive: true, force: true }));
let last = 0;
const put = (file, value) => (mkdirSync(dirname(file), { recursive: true }), writeFileSync(file, typeof value === 'string' ? value : JSON.stringify(value)));
const hex = (c) => c.repeat(64);

/** A run of version 5 on `columns` where all went well. `change` may spoil any of its files. */
function run5(columns, change = () => {}, { sha = 'f'.repeat(40), profile = 'after' } = {}) {
  const folder = join(root, `run ${(last += 1)}`);
  const runtime = { sha, profile, files: { 'cad3d-mcp': { sha256: hex('1') }, 'plate-studio': { sha256: hex('2') } } };
  const pack = { id: '0.1.0-a-b', platform: 'win32-x64', listSha256: hex('a'), zipSha256: hex('b'), lab: 'lab', cad: sha, signed: 'chưa ký' };
  const files = { 'summary.json': { schema: 'hsa.cad-connect-review-summary/v5', on: { platform: 'win32', os: 'Windows', arch: 'x64', wine: false, ci: null }, runtime, package: pack, parts: ['cancel', 'firmware'], left: 'không còn' } };
  for (const column of columns) {
    const must = profiles.columns[column].required;
    const cases = profiles.ids.map((id) => ({ id, status: must.includes(id) ? 'PASS' : 'NOT_RUN', required: must.includes(id), ...(!must.includes(id) && { why: 'không thuộc cột này' }) }));
    const n = must.length;
    files[`${column}/result.json`] = { column, runtime, package: pack, times: 6, clientVerified: { status: 'NOT_RUN' }, launch: [{ form: 'companion', launcher: 'companion', target: { sha256: hex('3'), signer: { state: 'NotSigned' } } }], counts: { PASS: n, FAIL: 0, BLOCKED: 0, NOT_RUN: profiles.ids.length - n }, cases };
    for (const [part, letter] of [['cancel', 'K'], ['firmware', 'E']]) if (must.some((id) => id[0] === letter)) files[`${column}/${part}.json`] = { checks: cases.filter((c) => c.id[0] === letter).map((c) => ({ ...c })) };
  }
  change(files);
  for (const [name, value] of Object.entries(files)) if (value !== null) put(join(folder, name), value);
  return folder;
}
const asked = (folder, columns, more = {}) => gate(folder, { profiles, runtimes, asked: columns, ...more });
/** Sets a case both where the runner and where its part has written it. */
const set = (files, column, id, to) => {
  for (const f of ['result', 'cancel', 'firmware']) for (const c of files[`${column}/${f}.json`]?.cases ?? files[`${column}/${f}.json`]?.checks ?? []) if (c.id === id) Object.assign(c, to);
  const { counts, cases } = files[`${column}/result.json`];
  for (const s of Object.keys(counts)) counts[s] = cases.filter((c) => c.status === s).length;
};

test('the fixed table is that of the cases, column by column', () => {
  assert.deepEqual(profiles.ids, CASES.map((c) => c.id));
  const has = { direct: ['limit'], stdio: ['lab', 'page'], codex: ['lab', 'page'] };
  for (const [name, c] of Object.entries(profiles.columns)) {
    const own = CASES.filter((x) => (name !== 'direct' || x.part === 'cancel') && required(x, has[name] ?? ['lab', 'mask', 'page'])).map((x) => x.id);
    assert.deepEqual(c.required, own, name);
    assert.deepEqual([...c.required, ...Object.keys(c.notRequired)].sort(), [...profiles.ids].sort(), name);
  }
  assert.equal(Object.values(FIXED).reduce((n, x) => n + x, 0), profiles.v4.required);
});

test('a whole run passes, and only the columns that ran', () => {
  const folder = run5(['direct', 'claude-plugin']);
  assert.equal(asked(folder, ['direct', 'claude-plugin']).status, 'PASS');
  const all = asked(folder, undefined);
  assert.equal(all.status, 'OPEN');
  assert.equal(all.columns.codex.status, 'NOT_RUN');
});

const spoiled = {
  'an empty result': (f) => (f['stdio/result.json'] = ''),
  'half a result': (f) => (f['stdio/result.json'] = '{"cases": ['),
  'a part that left nothing': (f) => (f['stdio/cancel.json'] = null),
  'a part with an empty file': (f) => (f['stdio/firmware.json'] = ''),
  'a case left out': (f) => f['stdio/result.json'].cases.pop(),
  'a case twice': (f) => f['stdio/result.json'].cases.push({ ...f['stdio/result.json'].cases[0] }),
  'a case that is no case': (f) => f['stdio/result.json'].cases.push({ id: 'K99', status: 'PASS' }),
  'a verdict turned round': (f) => (f['stdio/cancel.json'].checks[0].status = 'FAIL'),
  'a count of its own': (f) => (f['stdio/result.json'].counts.PASS += 1),
  'a case that is skipped': (f) => (f['stdio/result.json'].cases[0].status = 'SKIPPED'),
  'other programs than the run': (f) => (f['stdio/result.json'].runtime = { ...f['stdio/result.json'].runtime, files: { 'cad3d-mcp': { sha256: hex('9') }, 'plate-studio': { sha256: hex('2') } } }),
  'another package than the run': (f) => (f['stdio/result.json'].package = { ...f['stdio/result.json'].package, listSha256: hex('9') }),
  'a run that was stopped': (f) => (f['summary.json'].stopped = { code: 'ORPHAN' }),
  'a client that nobody has seen': (f) => (f['stdio/result.json'].clientVerified = { status: 'PASS' }),
  'a failure': (f) => set(f, 'stdio', 'K02', { status: 'FAIL', trouble: { code: 'CANCEL_LOST' } }),
};
for (const [name, change] of Object.entries(spoiled))
  test(`${name} fails`, () => {
    assert.equal(asked(run5(['stdio'], change), ['stdio']).status, 'FAIL');
  });

test('what was not run is no pass, and no failure either', () => {
  const g = asked(run5(['stdio'], (f) => set(f, 'stdio', 'E05', { status: 'NOT_RUN', why: 'không có trình duyệt' })), ['stdio']);
  assert.equal(g.status, 'OPEN');
  assert.deepEqual(g.columns.stdio.unmet, [{ id: 'E05', status: 'NOT_RUN' }]);
});

test('the build with the fault never passes by it, and fails for any other', () => {
  const lost = (f) => set(f, 'stdio', 'K02', { status: 'FAIL', trouble: { code: 'CANCEL_LOST' } });
  const old = { sha: OLD, profile: 'before' };
  assert.equal(asked(run5(['stdio'], lost, old), ['stdio']).status, 'KNOWN_FAULT');
  const other = (f) => set(f, 'stdio', 'K02', { status: 'FAIL', trouble: { code: 'NOT_WHOLE' } });
  assert.equal(asked(run5(['stdio'], other, old), ['stdio']).status, 'FAIL');
  // Whoever runs it cannot say that it is another build than it is, in either direction.
  assert.equal(asked(run5(['stdio'], () => {}, { sha: OLD, profile: 'after' }), ['stdio']).status, 'FAIL');
  assert.equal(asked(run5(['stdio'], lost, { profile: 'before' }), ['stdio']).status, 'FAIL');
});

test('the package that was asked for is the one that ran', () => {
  const folder = run5(['stdio']);
  assert.equal(asked(folder, ['stdio'], { zip: hex('b') }).status, 'PASS');
  assert.equal(asked(folder, ['stdio'], { zip: hex('c') }).status, 'FAIL');
});

/** A run of version 4 on `columns` of the package with the list `list`. */
function run4(columns, list, { extra = [], change = () => {} } = {}) {
  const folder = join(root, `run ${(last += 1)}`);
  const pack = { id: '0.1.0-a-b', platform: 'win32-x64', listSha256: hex(list), zipSha256: hex(list), lab: 'lab', cad: OLD, signed: 'chưa ký', programs: { 'cad3d-mcp': hex(list) } };
  const files = { 'summary.json': { schema: 'hsa.cad-connect-review-summary/v4', runner: profiles.v4.runner, on: { platform: 'win32', os: 'Windows', arch: 'x64', wine: false, ci: 'x 1/1' }, package: pack, outputs: { found: [] } } };
  for (const column of columns) {
    if (column === 'v2' || column === 'trang') {
      const [ids, must] = column === 'v2' ? [v4.v2.ids, v4.v2.required] : [v4.page, v4.page];
      const cases = ids.map((id) => ({ id, status: must.includes(id) ? 'PASS' : 'NOT_RUN', why: 'x' }));
      files[column === 'v2' ? 'v2/result.json' : 'trang/drawing.json'] = column === 'v2' ? { probeFilesSha256: v4.v2.probeFilesSha256, cases } : { checks: cases };
      continue;
    }
    const must = [...v4.columns[column].required, ...extra];
    const cases = Object.entries(v4.cases).map(([id, c]) => ({ id, part: c.part, status: must.includes(id) ? 'PASS' : 'NOT_RUN', required: must.includes(id), why: 'x' }));
    files[`${column}/result.json`] = { host: column, total: cases.length, package: pack, clientVerified: { status: 'NOT_RUN' }, launch: [], cases, counts: { PASS: must.length, NOT_RUN: cases.length - must.length } };
    for (const part of ['host', 'layer', 'reach']) files[`${column}/${part}.json`] = { checks: cases.filter((c) => c.part === part) };
  }
  change(files);
  for (const [name, value] of Object.entries(files)) put(join(folder, name), value);
  return told(folder);
}
const every = Object.keys(FIXED);

test('one build with all its columns is 408, and what a run asked beyond stands beside it', () => {
  const m = gathered([run4(['claude-plugin', 'antigravity', 'codex-plugin'], 'a', { extra: ['X08'] }), run4(['mcpb', 'codex', 'stdio', 'trang', 'v2'], 'a')]);
  const s = m.builds[0].systems.Windows;
  assert.deepEqual(m.trouble, []);
  assert.deepEqual([m.builds.length, s.v4.passed, s.v4.of, s.v4.status], [1, 408, 408, 'PASS']);
  assert.deepEqual(s.v4.extra, ['claude-plugin', 'antigravity', 'codex-plugin'].map((column) => ({ column, id: 'X08', status: 'PASS' })));
  // Version 5 did not run on it, and the matrix does not pass without it.
  assert.equal(m.status, 'OPEN');
  assert.match(table(m), /408\/408/);
});

test('packages of one label with other bytes are never put together', () => {
  const runs = [run4(['claude-plugin', 'antigravity'], 'a'), run4(['codex-plugin', 'mcpb'], 'c'), run4(['codex', 'stdio', 'trang', 'v2'], 'd')];
  const m = gathered(runs);
  assert.equal(m.status, 'FAIL');
  assert.deepEqual(m.trouble.map((t) => t.code), ['SAME_LABEL']);
  assert.equal(m.builds.length, 3);
  for (const b of m.builds) assert.ok(b.systems.Windows.v4.passed < 408);
  assert.doesNotMatch(table(m), /408\/408/);
  assert.equal(gathered(runs, [], { separate: true }).status, 'OPEN');
});

test('a column that failed once is not mended by another run of it', () => {
  const bad = run4(['stdio'], 'a', { change: (f) => {
    const id = v4.columns.stdio.required.find((x) => v4.cases[x].part === 'host');
    for (const c of [...f['stdio/result.json'].cases, ...f['stdio/host.json'].checks]) if (c.id === id) c.status = 'FAIL';
    f['stdio/result.json'].counts.PASS -= 1;
    f['stdio/result.json'].counts.FAIL = 1;
  } });
  const m = gathered([run4(every, 'a'), bad]);
  assert.deepEqual([m.status, m.builds[0].systems.Windows.v4.passed], ['FAIL', 407]);
});

test('a changed runner of version 4 is told', () => {
  assert.deepEqual(gathered([run4(every, 'a', { change: (f) => (f['summary.json'].runner = hex('0')) })]).trouble.map((t) => t.code), ['RUN_NOT_WHOLE']);
});

const parts = (list, shells) => ({ schema: 'hsa.package-components/v1', label: '0.1.0-a-b', platform: 'win32-x64', sources: { lab: 'lab', cad: OLD }, toolchain: { missing: 'x' }, payload: { listSha256: hex(list) }, signed: 'chưa ký', shells });

test('an EXE stands for a package only where that was proved, and for one only', () => {
  const run = run4(every, 'a');
  const proved = gathered([run], [parts('a', [{ file: 'a.exe', kind: 'exe', sha256: hex('e'), payload: hex('a'), provedBy: 'cài rồi so' }])]);
  assert.deepEqual([proved.trouble, proved.builds[0].exes.length], [[], 1]);
  const unknown = gathered([run], [parts('a', [{ file: 'a.exe', kind: 'exe', sha256: hex('e'), payload: null, provedBy: null }])]);
  assert.deepEqual(unknown.trouble.map((t) => t.code), ['NOT_THE_PACKAGE']);
  const exe = (list) => parts(list, [{ file: 'a.exe', kind: 'exe', sha256: hex('e'), payload: hex(list), provedBy: 'x' }]);
  assert.ok(gathered([run], [exe('a'), exe('c')], { separate: true }).trouble.some((t) => t.why.includes('hai gói')));
  const zip = gathered([run], [parts('a', [{ file: 'a.zip', kind: 'zip', sha256: hex('7'), payload: hex('a'), provedBy: 'x' }])]);
  assert.deepEqual(zip.trouble.map((t) => t.code), ['NOT_THE_PACKAGE']);
});

test('a package that nothing ran on is told with its commands, and is no pass', () => {
  const m = gathered([], [parts('a', [])]);
  assert.equal(m.status, 'OPEN');
  assert.equal(m.builds[0].notRun.status, 'NOT_RUN');
  assert.equal(m.builds[0].notRun.commands.length, 2);
});

test('an empty folder of a run is a fault, not nothing', () => {
  const folder = join(root, 'empty');
  mkdirSync(folder);
  assert.equal(gathered([told(folder)]).status, 'FAIL');
});

test('the command takes one folder after another, and no folder that is not there', () => {
  const said = (...args) => spawnSync(process.execPath, [join(here, '..', 'gather.mjs'), ...args], { encoding: 'utf8' });
  const [a, b] = ['one', 'two'].map((n) => (mkdirSync(join(root, n)), join(root, n)));
  for (const args of [['--run', a, b], ['--run', a, '--run', b]]) {
    const r = said(...args);
    assert.equal(r.status, 1, r.stderr);
    assert.ok(['one', 'two'].every((n) => r.stdout.includes(n)), r.stdout);
  }
  assert.equal(said('--run', a, join(root, 'nowhere')).status, 2);
  assert.equal(said(a).status, 2);
});
