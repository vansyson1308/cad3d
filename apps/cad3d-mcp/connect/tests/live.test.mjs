// The checks themselves, on the two programs: that they pass where all is well, that each finds what
// was spoilt on purpose, and that what they leave behind holds nothing private.

import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { programs } from '../place.mjs';
import { compare, clientSide, studio } from '../sides.mjs';
import { contents, sha256 } from '../store.mjs';
import { task } from '../task.mjs';
import { Wire, stillRunning } from '../wire.mjs';
import { EXE, here, mcp, of, place, read, run, temp } from './run.mjs';

test('all checks in one call: nothing fails, what was left out is named, nothing stays behind', { timeout: 420_000 }, async (t) => {
  const at = temp(t);
  const [work, out] = [join(at, 'việc'), join(at, 'kết quả')];
  const r = await run('verify', '--programs', place, '--temp', work, '--out', out, '--profile', 'programs');
  assert.deepEqual([r.code, r.out.trim()], [0, 'PASS'], r.err);
  assert.deepEqual(readdirSync(work), [], 'the trial folder is still there');
  const result = read(out, 'result');
  assert.deepEqual(result.parts.map((p) => [p.part, p.counts.FAIL]), ['probe', 'two-clients', 'trace', 'session', 'bench'].map((p) => [p, 0]), r.err);
  assert.deepEqual(Object.entries(result.levels).map(([k, v]) => [k, v.status]), [['INSTALLED', 'NOT_RUN'], ['CONFIGURED', 'NOT_RUN'], ['MCP_SMOKE', 'NOT_RUN'], ['CLIENT_VERIFIED', 'NOT_RUN']], 'a level is claimed that nothing here can prove');
  // What an integrator reads of it.
  assert.equal(result.schema, 'hsa.cad-connect-result/v2');
  assert.deepEqual(result.runtimeHash, { 'cad3d-mcp': sha256(readFileSync(mcp)), 'plate-studio': sha256(readFileSync(join(place, `plate-studio${EXE}`))) });
  assert.deepEqual([result.adapter, result.adapterHash, result.crossCheck.state, result.runtimeCommit], ['ADAPTER_NOT_RUN', null, 'SELF_TESTED', null]);
  assert.deepEqual([result.identity.state, result.mode, result.profile, result.counts.MISSING], ['SAME', 'temporary-draft', 'programs', 0]);
  assert.equal(result.required.of, result.required.passed);
  assert.ok(result.cases.some((c) => c.id === 'A01' && c.status === 'NOT_RUN' && !c.required));
  assert.equal(read(out, 'trace').evidence, 'FIXTURE_ONLY');
  for (const f of readdirSync(out)) {
    const text = readFileSync(join(out, f)).toString('utf8');
    for (const bad of [at, homedir()]) if (bad.length > 3) assert.ok(!text.includes(bad) && !text.includes(JSON.stringify(bad).slice(1, -1)), `${f} holds ${bad}`);
  }
  assert.throws(() => read(out, 'none'));
  const again = await run('verify', '--programs', place, '--temp', work, '--out', out);
  assert.equal(again.code, 1, 'an older result is written over');
});

test('looking only: no project is made, and everything that would make one is told as not run', { timeout: 60_000 }, async (t) => {
  const at = temp(t);
  const r = await run('verify', '--programs', place, '--temp', join(at, 'việc'), '--out', join(at, 'ra'), '--mode', 'read-only', '--profile', 'programs');
  assert.equal(r.code, 0, r.err);
  const { cases, parts } = read(join(at, 'ra'), 'result');
  assert.deepEqual(parts.map((p) => p.part), ['probe']);
  for (const id of ['P10', 'C01', 'T03', 'S03', 'B02']) assert.deepEqual([cases.find((c) => c.id === id).status, cases.find((c) => c.id === id).required], ['NOT_RUN', false], id);
  // Asked for everything, the same run is not enough.
  const all = await run('verify', '--programs', place, '--temp', join(at, 'việc'), '--out', join(at, 'ra 2'), '--mode', 'read-only');
  assert.deepEqual([all.code, all.out.trim()], [3, 'PARTIAL'], all.err);
});

test('a package of another version is told at once, and nothing of it is tried', { timeout: 60_000 }, async (t) => {
  const at = temp(t);
  const cad = join(at, 'gói', 'app', 'cad3d');
  mkdirSync(cad, { recursive: true });
  const sums = {};
  for (const f of ['cad3d-mcp', 'plate-studio'].map((n) => n + EXE)) {
    copyFileSync(join(place, f), join(cad, f));
    sums[`app/cad3d/${f}`] = sha256(readFileSync(join(place, f)));
  }
  writeFileSync(join(at, 'gói', 'release-manifest.json'), JSON.stringify({ cad3d: { sha: 'a'.repeat(40), clean: true }, sha256: sums }));
  const contract = join(at, 'cad-contract.json');
  writeFileSync(contract, JSON.stringify({ contractVersion: 2, sourceSha: 'b'.repeat(40) }));
  const r = await run('verify', '--programs', join(at, 'gói'), '--temp', at, '--out', join(at, 'ra'), '--contract', contract, '--profile', 'programs');
  assert.deepEqual([r.code, r.out.trim()], [1, 'FAIL'], r.err);
  const result = read(join(at, 'ra'), 'result');
  assert.deepEqual([result.stopped.code, result.parts, result.counts.PASS], ['WRONG_VERSION', [], 0]);
  assert.match(r.err, /WRONG_VERSION/);
  // A call that makes no sense is none of that.
  for (const args of [[], ['--programs', place, '--profile', 'none'], ['--programs', place, '--partner-zip', contract], ['--programs', place, '--adapter', join(at, 'mất')]]) assert.equal((await run('verify', ...args)).code, 2, args.join(' '));
});

test('a trace that is not the one its digest was taken of stops the exercise', { timeout: 60_000 }, async (t) => {
  const at = temp(t);
  const lie = JSON.parse(readFileSync(here('../fixtures/light-51-twice.json'), 'utf8'));
  const told = sha256(readFileSync(here('../fixtures/light-51-twice.json')));
  lie.outputs[1] = 1;
  const file = join(at, 'trace.json');
  writeFileSync(file, `${JSON.stringify(lie)}\n`);
  const r = await run('trace', '--programs', place, '--temp', at, '--out', join(at, 'ra'), '--trace', file, '--sha256', told);
  assert.equal(r.code, 1);
  assert.equal(of(read(join(at, 'ra'), 'trace'), 'T02').status, 'FAIL');
  assert.equal((await run('trace', '--programs', place, '--temp', at, '--trace', file)).code, 2, 'a trace without its digest is taken');
});

test('a Studio that is open already is looked at without a word written, and an old answer is no proof', { timeout: 120_000 }, async (t) => {
  const at = temp(t);
  const [store, other] = [join(at, 'Kho', 'cad'), join(at, 'Kho khác', 'cad')];
  for (const f of [store, other]) mkdirSync(f, { recursive: true });
  const p = programs(place);
  const s = await studio(p, store);
  try {
    const before = contents(store);
    const looked = await run('live', '--studio', `${s.url}dock.html#project=x`, '--data-dir', store, '--programs', place, '--temp', at, '--out', join(at, 'xem'));
    assert.equal(looked.code, 3, looked.err);
    const seen = read(join(at, 'xem'), 'live');
    assert.deepEqual(['L01', 'L02', 'L05'].map((id) => of(seen, id).status), ['PASS', 'PASS', 'PASS'], looked.err);
    assert.deepEqual(contents(store), before, 'looking wrote something');
    // The assistant answers from another store, and what it said may be old: that is told as not known.
    const w = await Wire.open(mcp, ['--data-dir', other], { name: 'trợ lý' });
    await w.call('cad_list_projects');
    writeFileSync(join(at, 'trả lời.txt'), `Đây:\n${JSON.stringify(await w.call('cad_capabilities'))}`);
    assert.equal((await compare(s, clientSide(w))).state, 'MISMATCH');
    await w.close();
    const drafted = await run('live', '--studio', s.url, '--data-dir', store, '--programs', place, '--temp', at, '--out', join(at, 'nháp'), '--mode', 'temporary-draft', '--answer', join(at, 'trả lời.txt'));
    const made = read(join(at, 'nháp'), 'live');
    assert.deepEqual([of(made, 'L04').status, of(made, 'L06').status, made.facts.identity.state], ['PASS', 'NOT_RUN', 'SAME'], drafted.err);
    // The folder of the configuration is another one than that of the Studio.
    const wrong = await run('live', '--studio', s.url, '--data-dir', other, '--programs', place, '--temp', at, '--out', join(at, 'lệch'), '--mode', 'temporary-draft');
    const lost = read(join(at, 'lệch'), 'live');
    assert.deepEqual([wrong.code, of(lost, 'L03').trouble?.code, of(lost, 'L04').status], [1, 'STORE_OTHER', 'NOT_RUN'], wrong.err);
    assert.deepEqual(contents(other).filter((f) => f.path.startsWith('docks/')), [], 'a draft was written into a store that is not that of the Studio');
    assert.equal((await run('live', '--studio', 'http://192.0.2.1:7413/', '--data-dir', store, '--programs', place, '--temp', at)).code, 1);
  } finally {
    await s.stop();
  }
});

test('a call taken back before its answer leaves nothing, and a killed server is told at once', { timeout: 60_000 }, async (t) => {
  const at = temp(t);
  const w = await Wire.open(mcp, ['--data-dir', at], { name: 'test' });
  await w.call('cad_list_projects');
  const { answer } = w.send('tools/call', { name: 'cad_path_synthesize', arguments: { name: 'x', target: task(0.41) } });
  const from = performance.now();
  const [e] = await Promise.all([answer.then(() => null, (x) => x), w.kill()]);
  assert.equal(e?.code, 'SERVER_GONE');
  assert.ok(performance.now() - from < 5000);
  assert.deepEqual(stillRunning(), []);
});

test('a server that does not start is told with the last thing it said, without its folders', async () => {
  const says = (text) => Wire.open(process.execPath, ['-e', `console.error(${JSON.stringify(text)}); process.exit(1)`]).then(() => null, (e) => e);
  const e = await says("đang mở\nENOENT: no such file, open '/srv/bộ cài/configs/a b/nano.yaml'");
  assert.deepEqual([e.code, e.message], ['SERVER_GONE', "the server ended (1): ENOENT: no such file, open '…/nano.yaml'"]);
  assert.equal((await says('không có D:\\Bộ cài\\app\\x.json')).message, 'the server ended (1): không có …/x.json');
});
