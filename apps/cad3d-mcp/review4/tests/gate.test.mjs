// The gate against results that lie, that lack something, or that are not there. A run that is right is made
// up here, and one thing after another is done to it: none of them may get through.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { codeOf, gate } from '../gate.mjs';

const profiles = JSON.parse(readFileSync(new URL('../profiles.json', import.meta.url), 'utf8'));
const root = mkdtempSync(join(tmpdir(), 'hsa-gate-'));
after(() => rmSync(root, { recursive: true, force: true }));
const ZIP = 'a'.repeat(64);
const STATUSES = ['PASS', 'FAIL', 'BLOCKED', 'NOT_RUN'];
const countsOf = (cases) => Object.fromEntries(STATUSES.map((s) => [s, cases.filter((c) => c.status === s).length]));

/** The files of a run in which everything passed that has to, by their paths. */
function good() {
  const files = { 'summary.json': { schema: 'hsa.cad-connect-review-summary/v4', on: { platform: 'x', wine: false, ci: null }, package: { id: 'x', zipSha256: ZIP, listSha256: 'b'.repeat(64) }, clients: [{ id: 'x', clientVerified: { status: 'NOT_RUN' } }], outputs: { files: 1, pictures: 0, found: [] } } };
  for (const [host, p] of Object.entries(profiles.columns)) {
    const cases = Object.entries(profiles.cases).map(([id, { part }]) => (p.required.includes(id) ? { id, part, required: true, status: 'PASS' } : { id, part, required: false, status: 'NOT_RUN', why: p.notRequired[id] }));
    files[`${host}/result.json`] = { host, standIn: false, clientVerified: { status: 'NOT_RUN' }, package: { listSha256: 'b'.repeat(64) }, launch: [{ form: 'companion' }], layer: { legacy: false }, total: cases.length, counts: countsOf(cases), cases };
    for (const part of ['host', 'layer', 'reach']) files[`${host}/${part}.json`] = { status: 'PASS', checks: cases.filter((c) => c.part === part).map(({ id, status, why }) => ({ id, status, why })) };
  }
  files['trang/drawing.json'] = { status: 'PASS', checks: profiles.page.map((id) => ({ id, status: 'PASS' })) };
  const cases = profiles.v2.ids.map((id) => (profiles.v2.required.includes(id) ? { id, status: 'PASS' } : { id, status: 'NOT_RUN', why: 'x' }));
  files['v2/result.json'] = { probeFilesSha256: profiles.v2.probeFilesSha256, counts: { ...countsOf(cases), MISSING: 0 }, cases };
  return files;
}
let n = 0;
/** Writes `files` and holds the gate to them. A value that is a string is written as it is, null not at all. */
function put(files) {
  const run = join(root, String((n += 1)));
  for (const [name, v] of Object.entries(files)) {
    if (v === null) continue;
    mkdirSync(dirname(join(run, name)), { recursive: true });
    writeFileSync(join(run, name), typeof v === 'string' ? v : JSON.stringify(v));
  }
  return run;
}
const held = (files, how = {}) => gate(put(files), { profiles, zip: ZIP, ...how });
const HOST = 'claude-plugin';
const R = `${HOST}/result.json`;

test('a run that has everything passes, and every column says how many cases it has', () => {
  const g = held(good());
  assert.equal(g.status, 'PASS', JSON.stringify(g, null, 1).slice(0, 2000));
  for (const [host, p] of Object.entries(profiles.columns)) {
    assert.deepEqual(g.columns[host].required, { of: p.required.length, passed: p.required.length });
    assert.equal(Object.values(g.columns[host].counts).reduce((a, b) => a + b), Object.keys(profiles.cases).length);
  }
  assert.deepEqual(g.columns.v2.required, { of: 76, passed: 76 });
});

/** One case in the result and in the file of its part, both changed alike. */
const both = (files, id, how) => {
  how(files[R].cases.find((c) => c.id === id));
  how(files[`${HOST}/${profiles.cases[id].part}.json`].checks.find((c) => c.id === id));
  files[R].counts = countsOf(files[R].cases);
};
const WRONG = {
  'summary.json is not there': (f) => { f['summary.json'] = null; },
  'the run was stopped': (f) => { f['summary.json'].stopped = { code: 'ORPHAN' }; },
  'a file that was left behind tells of the machine': (f) => { f['summary.json'].outputs.found = ['x']; },
  'the package is another one': (f) => { f['summary.json'].package.zipSha256 = 'c'.repeat(64); },
  'the result is empty': (f) => { f[R] = ''; },
  'the result is an empty object': (f) => { f[R] = {}; },
  'the result breaks off': (f) => { f[R] = JSON.stringify(f[R]).slice(0, 500); },
  'the result is not there though its folder is': (f) => { f[R] = null; },
  'the file of a part is not there': (f) => { f[`${HOST}/layer.json`] = null; },
  'the file of a part is empty': (f) => { f[`${HOST}/reach.json`] = ''; },
  'a case is gone': (f) => { f[R].cases.pop(); f[R].counts = countsOf(f[R].cases); },
  'a case stands twice': (f) => { f[R].cases.push(f[R].cases[0]); f[R].counts = countsOf(f[R].cases); },
  'a case is renamed': (f) => { f[R].cases[0].id = 'H99'; },
  'a count is another one': (f) => { f[R].counts.PASS += 1; f[R].counts.NOT_RUN -= 1; },
  'a status is none of the four': (f) => { f[R].cases[0].status = 'SKIPPED'; },
  'a case says that no part has spoken of it': (f) => both(f, 'X10', (c) => { c.missing = true; }),
  'a case was not run and nobody says why': (f) => both(f, 'X10', (c) => { delete c.why; }),
  'the result says more than its part': (f) => { f[`${HOST}/layer.json`].checks.find((c) => c.id === 'A03-agent').status = 'NOT_RUN'; },
  'the part has no such case': (f) => { f[`${HOST}/layer.json`].checks = f[`${HOST}/layer.json`].checks.filter((c) => c.id !== 'V01'); },
  'a case that need not pass has failed': (f) => both(f, 'X10', (c) => { c.status = 'FAIL'; }),
  'a case that must pass has failed': (f) => both(f, 'A03-agent', (c) => { c.status = 'FAIL'; }),
  'it ran with a stand-in': (f) => { f[R].standIn = true; },
  'the runner says that a client was verified': (f) => { f[R].clientVerified.status = 'PASS'; },
  'the summary says that a client was verified': (f) => { f['summary.json'].clients[0].clientVerified.status = 'PASS'; },
  'the column is that of another package': (f) => { f[R].package.listSha256 = 'd'.repeat(64); },
  'the result is that of another host': (f) => { f[R].host = 'antigravity'; },
  'the suite of version 2 was changed': (f) => { f['v2/result.json'].probeFilesSha256 = 'e'.repeat(64); },
  'version 2 lacks a case': (f) => { f['v2/result.json'].cases.pop(); },
  'version 2 tells of a case that is missing': (f) => { f['v2/result.json'].counts.MISSING = 1; },
  'the page has one case less': (f) => { f['trang/drawing.json'].checks.pop(); },
};
for (const [what, spoil] of Object.entries(WRONG))
  test(`fails: ${what}`, () => {
    const files = good();
    spoil(files);
    const g = held(files);
    assert.equal(g.status, 'FAIL', what);
    assert.equal(codeOf(g.status), 1);
  });

test('a case that must pass and was not run leaves the column open, whatever the run asked of itself', () => {
  for (const id of ['C01', 'X13', 'X16', 'X17', 'A03-agent', 'R01']) {
    const files = good();
    // As a run without --claude or --old-package would write it: not required, not run, and all is well.
    both(files, id, (c) => Object.assign(c, { status: 'NOT_RUN', why: 'x', ...(c.part && { required: false }) }));
    const g = held(files);
    assert.deepEqual([g.status, codeOf(g.status), g.columns[HOST].status, g.columns[HOST].unmet], ['OPEN', 3, 'OPEN', [{ id, status: 'NOT_RUN' }]], id);
    assert.deepEqual(g.columns[HOST].notAskedForInThisRun, [id]);
  }
});

test('a column that was not run is open, unless it was not asked for', () => {
  const files = Object.fromEntries(Object.entries(good()).filter(([name]) => !name.startsWith('antigravity/')));
  const g = held(files);
  assert.deepEqual([g.status, g.columns.antigravity.status], ['OPEN', 'NOT_RUN']);
  assert.equal(held(files, { asked: Object.keys(profiles.columns).filter((h) => h !== 'antigravity') }).status, 'PASS');
});

test('the command ends with the code of what it found', () => {
  const run = (files, ...more) => spawnSync(process.execPath, [fileURLToPath(new URL('../gate.mjs', import.meta.url)), '--run', put(files), ...more], { encoding: 'utf8' });
  assert.equal(run(good()).status, 0);
  const bad = good();
  both(bad, 'V01', (c) => { c.status = 'FAIL'; });
  const r = run(bad);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /hỏng: V01/);
  assert.equal(run(good(), '--package-sha256', 'f'.repeat(64)).status, 1);
  assert.equal(run(good(), '--columns', 'nobody').status, 2);
  assert.equal(spawnSync(process.execPath, [fileURLToPath(new URL('../gate.mjs', import.meta.url)), '--run', join(root, 'none')]).status, 2);
});
