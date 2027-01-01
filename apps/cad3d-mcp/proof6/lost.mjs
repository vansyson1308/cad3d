// A call that makes a draft and whose answer never comes, through one way in: whether the draft is there, whether
// it can be told which one it is, and that nobody calls again or takes anything away to find out. The line
// between cad3d-mcp and the workbench is cut at a point that is named, never by a clock.
//
//   node lost.mjs --setup FILE.json --out FOLDER
//
// The setup is that of `review5/cancel.mjs`. The result is `lost.json`, exit code as for the other parts.

import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

import { Checks, exitCode } from '../connect/checks.mjs';
import { programs, trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { stopStudios, studio } from '../connect/sides.mjs';
import { changes, contents, same } from '../connect/store.mjs';
import { stillRunning } from '../connect/wire.mjs';
import { TOOL, args, halves } from '../review5/sweep.mjs';
import { direct, open, storeOf } from '../review5/way.mjs';
import { CASES } from './cases.mjs';
import { cut } from './cut.mjs';
import { IDENTIFIED, UNDETERMINED, newest, said, settle } from './settle.mjs';
import { fault } from './trouble.mjs';

const { values: given } = parseArgs({ options: { setup: { type: 'string' }, out: { type: 'string' } } });
if (!given.setup || !given.out) {
  console.error('node lost.mjs --setup FILE.json --out FOLDER');
  process.exit(2);
}
const setup = JSON.parse(readFileSync(given.setup, 'utf8'));
const { way } = setup;
const trial = trialFolder(setup.temp);
const c = new Checks('lost', redactor({ '<thử>': trial.root, '<tạm>': setup.temp, '<ứng dụng>': way.app, ...setup.named }));
const what = (id) => CASES.find((x) => x.id === id).what;
const facts = {};
const MAKES = '/api/client/models/synthesize';
const STATUS = 'studio_connection_status';
const other = direct(way.app);

const list = async (x) => (await x.w.call('cad_list_projects')).projects;
const seen = async (x, project) => {
  const o = await x.w.call('cad_open', { project });
  return { contentHash: o.contentHash, version: o.version, by: o.recentChanges.at(-1).by };
};
const opened = async (x, before, after) => Object.fromEntries(await Promise.all(after.filter((p) => !before.some((q) => q.project === p.project)).map(async (p) => [p.project, await seen(x, p.project)])));
/** What `call` makes where nothing goes wrong, in a store that nothing else was done in. */
let judge = null;
async function right(name, k) {
  judge ??= await open(other, 'đáp án', trial.at('đáp án'));
  return (await judge.w.call(TOOL, args(name, k))).contentHash;
}
/** The answer as a host has it: whether it was refused, and its words. */
const answer = async (p) => {
  const r = await p;
  const text = r.content?.find((x) => x.type === 'text')?.text ?? '';
  let error = null;
  try {
    error = JSON.parse(text).error ?? null;
  } catch {
    // Words that are no JSON are told as they are.
  }
  return { refused: Boolean(r.isError), code: error?.code ?? null, text };
};

/**
 * A store of its own with its workbench open, the cut before it, and one session of the way that is tried. The
 * session has made one draft already, so that it is known in whose name the store writes down what it does.
 */
async function scene(name, run) {
  const data = trial.at(name);
  const store = storeOf(way, data);
  const s = await studio(programs(way.app), store);
  const line = await cut(store);
  const x = await open(way, 'claude-code', data);
  try {
    const first = await x.w.call(TOOL, args('Bản nháp có trước', 1));
    const me = (await seen(x, first.project)).by;
    const from = line.seen.length;
    // What came to the workbench since: a call that makes something is told by its address.
    const makes = () => line.seen.slice(from).filter((q) => q.method === 'POST' && q.path === MAKES).length;
    return await run({ data, store, s, line, x, me, first, makes, before: await list(x) });
  } finally {
    await x.kill();
    await line.stop();
    await s.stop();
  }
}
const check = (id, run) => c.check(id, what(id), () => scene(id, run));
const call = (x, name, k) => x.w.ask('tools/call', { name: TOOL, arguments: args(name, k) });

/** That `r` is this draft and says so; and that the store has it, whole and once. */
function isIt(r, project, hash) {
  if (r.state !== IDENTIFIED || r.project !== project) throw fault('GUESSED', JSON.stringify(r));
  assert.deepEqual([r.version, r.contentHash], [1, hash]);
}
function isOpen(r, why, candidates) {
  if (r.state !== UNDETERMINED || r.why !== why || r.candidates.length !== candidates) throw fault('GUESSED', JSON.stringify(r));
  assert.match(said(r), /^Chưa xác định/);
}
/** What was told of a call whose answer was lost: neither that it was done nor that it was not. */
function unsure(a) {
  if (!a.refused || a.code !== 'unsure') throw fault('NOT_SAID', a.text.slice(0, 400));
}

try {
  await check('L01', async ({ line, x, me, before, makes, store }) => {
    const hash = await right('Mất trả lời', 2);
    const { point } = line.arm(MAKES, 'answer-lost');
    const a = await answer(call(x, 'Mất trả lời', 2));
    await point;
    unsure(a);
    const after = await list(x);
    const r = settle({ sent: { name: 'Mất trả lời', kind: 'parametric', client: me, contentHash: hash }, before, after, opened: await opened(x, before, after) });
    if (makes() !== 1 || after.length !== before.length + 1) throw fault('DONE_TWICE', `${makes()} lần gửi, ${after.length - before.length} bản nháp mới`);
    isIt(r, after.find((p) => p.name === 'Mất trả lời').project, hash);
    assert.deepEqual(halves(store), []);
    facts.toldWhenLost = a.text.slice(0, 600);
    const sent = makes();
    // The tool says that to repeat the very same call is safe. A person who then asks for that gets this draft.
    const twice = await x.w.call(TOOL, args('Mất trả lời', 2));
    if (twice.project !== r.project || twice.already !== true || (await list(x)).length !== after.length) throw fault('DONE_TWICE', JSON.stringify({ project: twice.project, already: twice.already }));
    return { sent, told: a.code, state: r.state, project: r.project, version: r.version, contentHash: r.contentHash };
  });

  await check('L02', async ({ line, x, me, before, makes, store }) => {
    const was = contents(store);
    const hash = await right('Chưa ghi', 3);
    const a = line.arm(MAKES, 'never-comes', { always: true });
    const got = await answer(call(x, 'Chưa ghi', 3));
    await a.point;
    a.rest();
    if (!got.refused) throw fault('NOT_SAID', 'a call that never came to the workbench was told of as done');
    const after = await list(x);
    const r = settle({ sent: { name: 'Chưa ghi', kind: 'parametric', client: me, contentHash: hash }, before, after, opened: {} });
    isOpen(r, 'NOTHING_NEW', 0);
    const now = changes(was, contents(store));
    assert.ok(same(now), JSON.stringify(now));
    return { triedOnTheWire: makes(), told: got.code, state: r.state, why: r.why };
  });

  await check('L03', async ({ line, x, me, before, makes, store }) => {
    const [name, hash] = ['Trùng tên', await right('Trùng tên', 4)];
    const y = await open(other, 'người khác', store);
    try {
      const { point } = line.arm(MAKES, 'answer-lost');
      const mine = answer(call(x, name, 4));
      await point;
      // Ours lies in the store and nobody has heard of it; now another session makes one of that very name. The
      // store writes the time in whole seconds: the second of ours is let go by, or neither would be newer.
      const ours = (await y.w.call('cad_list_projects')).projects.find((p) => p.name === name).savedAt;
      while (Date.now() < Date.parse(ours) + 1000) await new Promise((r) => setTimeout(r, 20));
      const trap = await y.w.call('cad_create_lightdock', { name });
      unsure(await mine);
      const after = await list(x);
      const all = await opened(x, before, after);
      // Whoever takes the newest of that name takes the other one's.
      if (newest(name, after) !== trap.project) throw new Error('the trap does not catch the hasty reader, and so shows nothing');
      const sent = { name, client: me, contentHash: hash };
      const open2 = settle({ sent, before, after, opened: all });
      isOpen(open2, 'SEVERAL_OF_THAT_NAME', 2);
      // Asked for its kind as well there is one left, and that one is ours.
      const r = settle({ sent: { ...sent, kind: 'parametric' }, before, after, opened: all });
      isIt(r, after.find((p) => p.name === name && p.project !== trap.project).project, hash);
      assert.deepEqual([all[trap.project].version, all[trap.project].contentHash], [1, trap.contentHash], 'the other one is not as it was made');
      if (makes() !== 1 || after.length !== before.length + 2) throw fault('DONE_TWICE', `${makes()} lần gửi, ${after.length - before.length} bản nháp mới`);
      return { sent: makes(), byNameOnly: [open2.state, open2.why], withKind: r.state, newestIsOf: all[trap.project].by };
    } finally {
      await y.close();
    }
  });

  await check('L04', async ({ line, x, me, before, makes, store }) => {
    const [name, hash] = ['Giành tên trước', await right('Giành tên trước', 5)];
    const y = await open(other, 'người khác', store);
    try {
      // The other session is first, with other figures. Ours is refused for the name, and that word is lost.
      const theirs = await y.w.call(TOOL, args(name, 6));
      const from = makes();
      const { point } = line.arm(MAKES, 'answer-lost');
      const got = await answer(call(x, name, 5));
      await point;
      unsure(got);
      const after = await list(x);
      if (newest(name, after) !== theirs.project) throw new Error('the trap does not catch the hasty reader, and so shows nothing');
      const r = settle({ sent: { name, kind: 'parametric', client: me, contentHash: hash }, before, after, opened: await opened(x, before, after) });
      isOpen(r, 'OTHER_CONTENT', 1);
      assert.deepEqual([r.candidates[0].project, r.candidates[0].contentHash], [theirs.project, theirs.contentHash]);
      if (makes() - from !== 1 || after.length !== before.length + 1) throw fault('DONE_TWICE', `${makes() - from} lần gửi, ${after.length - before.length} bản nháp mới`);
      return { state: r.state, why: r.why, theOnlyOneIsOf: r.candidates[0].by };
    } finally {
      await y.close();
    }
  });

  await check('L05', async ({ line, x, me, before, store }) => {
    const [name, hash] = ['Trùng cả nội dung', await right('Trùng cả nội dung', 7)];
    const y = await open(other, 'người khác', store);
    try {
      const a = line.arm(MAKES, 'never-comes', { always: true });
      const got = await answer(call(x, name, 7));
      a.rest();
      assert.ok(got.refused);
      const theirs = await y.w.call(TOOL, args(name, 7));
      const after = await list(x);
      const r = settle({ sent: { name, kind: 'parametric', client: me, contentHash: hash }, before, after, opened: await opened(x, before, after) });
      isOpen(r, 'MADE_BY_ANOTHER', 1);
      assert.deepEqual([r.candidates[0].project, r.candidates[0].contentHash], [theirs.project, hash]);
      return { state: r.state, why: r.why, by: r.candidates[0].by, me };
    } finally {
      await y.close();
    }
  });

  await check('L06', async ({ data, line, x, me, before, s, store, makes }) => {
    const [name, hash] = ['Tắt ngang sau khi ghi', await right('Tắt ngang sau khi ghi', 8)];
    const { point } = line.arm(MAKES, 'answer-held');
    const mine = answer(call(x, name, 8)).then((a) => a, (e) => ({ gone: e.code }));
    await point;
    await x.kill();
    await line.stop();
    await s.stop();
    const end = await mine;
    assert.equal(end.gone, 'SERVER_GONE', JSON.stringify(end));
    const again = await open(way, 'claude-code', data);
    try {
      const after = await list(again);
      const r = settle({ sent: { name, kind: 'parametric', client: me, contentHash: hash }, before, after, opened: await opened(again, before, after) });
      isIt(r, after.find((p) => p.name === name).project, hash);
      if (makes() !== 1 || after.length !== before.length + 1) throw fault('DONE_TWICE', `${makes()} lần gửi, ${after.length - before.length} bản nháp mới`);
      assert.deepEqual(halves(store), []);
      const ends = await again.close();
      return { sent: makes(), state: r.state, project: r.project, ends: ends.map((e) => e.code) };
    } finally {
      await again.kill();
    }
  });

  if (!setup.has.includes('mask')) c.leave('L07', what('L07'), 'NOT_RUN', 'đường này không có công cụ studio_connection_status');
  else
    await check('L07', async ({ line, x, me, before, makes }) => {
      const [name, hash] = ['Hủy khi đã ghi', await right('Hủy khi đã ghi', 9)];
      const rows = async () => (await x.w.call(STATUS)).unsettledWrites ?? [];
      assert.deepEqual(await rows(), []);
      const { point, release } = line.arm(MAKES, 'answer-held');
      const { id } = x.w.send('tools/call', { name: TOOL, arguments: args(name, 9) });
      await point;
      x.w.takeBack(id);
      // One line, one order: by the time this is answered the word before it has been read.
      const [row, ...more] = await rows();
      const words = `${row?.say}`;
      const wrong = !row || more.length || row.tool !== TOOL || row.why !== 'cancelled' || row.outcome !== 'unknown' || row.project !== undefined || !/cad_list_projects/.test(words) || !/do not repeat/i.test(words);
      if (wrong) throw fault('NOT_SAID', JSON.stringify([row, ...more]));
      const after = await list(x);
      const r = settle({ sent: { name, kind: 'parametric', client: me, contentHash: hash }, before, after, opened: await opened(x, before, after) });
      isIt(r, after.find((p) => p.name === name).project, hash);
      release();
      // Whatever is said of it once the answer is through: if a project is named, it has to be this one.
      await x.w.call('cad_capabilities');
      const [now] = await rows();
      if (now?.project !== undefined && now.project !== r.project) throw fault('NOT_SAID', JSON.stringify(now));
      if (makes() !== 1) throw fault('DONE_TWICE', `${makes()} lần gửi`);
      facts.saidByTheGateway = words;
      return { sent: makes(), row, then: now?.outcome ?? 'đã gỡ khỏi danh sách', state: r.state };
    });
} catch (e) {
  await c.check('L00', 'Bài chạy được tới cuối', () => {
    throw e;
  });
} finally {
  await judge?.close().catch(() => {});
  await stopStudios();
  for (const w of stillRunning()) await w.kill();
}
let left;
try {
  left = await trial.nothingLeft();
} catch (e) {
  left = e.message;
  await c.check('L08', 'Không tiến trình nào còn lại', () => {
    throw fault('ORPHAN', e.message);
  });
}
trial.remove();
const report = c.report({ way: way.name, runtime: setup.runtime ?? null, facts, left });
writeFileSync(join(given.out, 'lost.json'), `${JSON.stringify(report, null, 2)}\n`);
console.log(report.status);
process.exitCode = exitCode(report.status);
