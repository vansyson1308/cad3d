// A call that is taken back, through one way in: what is left of it in the store, what the others have of
// it, and what is left of the programs. The workbench is asked and the files are looked at; what a tool
// says of itself is held against both.
//
//   node cancel.mjs --setup FILE.json --out FOLDER
//
// The setup says which way (`way.mjs`), where to work, and how often each delay is tried. The result is
// `cancel.json`; exit code as for the parts of version 2: 0 all passed, 1 something failed, 3 something
// was left out.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { Checks, exitCode } from '../connect/checks.mjs';
import { programs, trialFolder } from '../connect/place.mjs';
import { leaks, redactor } from '../connect/redact.mjs';
import { stopStudios, studio } from '../connect/sides.mjs';
import { changes, contents, same } from '../connect/store.mjs';
import { stillRunning } from '../connect/wire.mjs';
import { answerOf, between } from './between.mjs';
import { AROUND, CASES, DELAYS, NEEDS } from './cases.mjs';
import { judged, judgedByArrival, notesIn, spread, untold } from './order.mjs';
import { TOOL, args, halves, hashOf, now, projectsOf, takenBack, takes } from './sweep.mjs';
import { fault } from './trouble.mjs';
import { open, storeOf } from './way.mjs';

const { values: given } = parseArgs({ options: { setup: { type: 'string' }, out: { type: 'string' } } });
if (!given.setup || !given.out) {
  console.error('node cancel.mjs --setup FILE.json --out FOLDER');
  process.exit(2);
}
const setup = JSON.parse(readFileSync(given.setup, 'utf8'));
const { way, times = 6 } = setup;
const trial = trialFolder(setup.temp);
const clean = redactor({ '<thử>': trial.root, '<tạm>': setup.temp, '<ứng dụng>': way.app, ...setup.named });
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
// Nothing is put away after a check that failed: several of them go through the same two sessions.
const c = new Checks('cancel', clean);
const what = (id) => CASES.find((x) => x.id === id).what;
const check = (id, run) => c.check(id, what(id), run);
const facts = {};

/** Runs one stretch in a process of its own: it looks at the clock without a pause, and must not hold up the rest. */
function stretch(name, letter) {
  const file = join(trial.root, `${name}.json`);
  writeFileSync(file, JSON.stringify({ way, data: trial.at(name), ...letter }));
  return new Promise((done, fail) => {
    const child = spawn(process.execPath, [fileURLToPath(new URL('sweep.mjs', import.meta.url)), file], { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    let [said, wrong] = ['', ''];
    child.stdout.setEncoding('utf8').on('data', (d) => (said += d));
    child.stderr.setEncoding('utf8').on('data', (d) => (wrong += d));
    child.once('error', fail);
    child.once('close', (code) => {
      if (code !== 0) return void fail(new Error(`a stretch ended with ${code}: ${wrong.trim().split('\n').slice(-6).join('\n')}`));
      done({ ...JSON.parse(said), data: trial.at(name) });
    });
  });
}
/** Several stretches at once, each with a store and programs of its own, so that a core is left for the rest. */
async function stretches(name, delays, rounds, letter = {}) {
  const side = Math.max(1, Math.min(3, rounds, availableParallelism() - 1));
  const share = (k) => Math.floor(rounds / side) + (k < rounds % side ? 1 : 0);
  return Promise.all([...Array(side).keys()].map((k) => stretch(`${name} ${k + 1}`, { delays, times: share(k), first: 200 * k + 1, ...letter })));
}
/** What the stretches came to, delay by delay: how many were tried, how many projects are there, and of whom nothing was said. */
function table(all, delays) {
  const key = (d) => (typeof d === 'number' ? `${d} ms` : `ghi ${d.fromTheWriting >= 0 ? '+' : ''}${d.fromTheWriting} ms`);
  const calls = all.flatMap((s) => s.calls);
  return delays.map((d) => {
    const mine = calls.filter((x) => key(x.delay) === key(d));
    return { delay: key(d), tried: mine.length, projects: mine.reduce((n, x) => n + x.drafts.length, 0), answered: mine.filter((x) => x.answered !== null).length, reallyAfterMs: spread(mine.map((x) => x.back - x.sent)), writtenAfterTheWordMs: spread(mine.flatMap((x) => x.drafts.map((p) => p.at - x.back))) };
  });
}
/** Holds what the stretches left, by the order of things and not by the clock. */
function hold(all, delays) {
  const rows = table(all, delays);
  const found = all.flatMap(judged);
  for (const s of all) for (const e of s.ends) if (e.code !== 0) found.push({ code: 'BAD_END', why: JSON.stringify(e) });
  const told = { usualMs: all.map((s) => Math.round(s.usual.ms)), usuallyWrittenAfterMs: all.map((s) => Math.round(s.usual.written)), calls: all.flatMap((s) => s.calls).length, keptWithoutAnswer: untold(all.flatMap((s) => s.calls)).length, toldToBeTooLate: all.reduce((n, s) => n + s.notes, 0), rows };
  for (const r of rows) assert.ok(r.tried > 0, `${r.delay} was not tried`);
  return { found, told };
}
/** What a word that was lost comes to, by all its names. Any other finding is another fault, and is not told as this one. */
const LOST = ['WRITTEN_UNTOLD', 'TURNED_AWAY', 'IGNORED', 'OVERTAKEN_AND_WRITTEN', 'STOPPED_AND_WRITTEN', 'NEVER_TOLD'];
const raise = (found, told) => {
  if (!found.length) return told;
  const code = found.every((f) => LOST.includes(f.code)) ? 'CANCEL_LOST' : 'NOT_WHOLE';
  const by = {};
  for (const f of found) by[f.code] = (by[f.code] ?? 0) + 1;
  throw Object.assign(fault(code, `${JSON.stringify(by)}\n${found.slice(0, 5).map((f) => JSON.stringify(f)).join('\n')}\n${JSON.stringify(told.rows?.map((r) => [r.delay, `${r.projects}/${r.tried}`]) ?? told)}`));
};

/** The project that `call` makes when nobody takes it back, in a store that nothing else was done in. */
let judge = null;
async function right(name, k) {
  judge ??= await open(way, 'đáp án', trial.at('đáp án'));
  return judge.w.call(TOOL, args(name, k));
}

let end = null;
try {
  await check('K01', async () => {
    const x = await open(way, 'không hủy', trial.at('không hủy'));
    const usual = await takes(x, 3, 1);
    const there = await projectsOf(x);
    assert.equal(there.size, 3);
    const hashes = new Set();
    for (const [name, list] of there) {
      assert.equal(list.length, 1, name);
      const hash = await hashOf(x, list[0].project);
      assert.equal(hash, (await right(name, Number(name.split(' ').at(-1)))).contentHash, name);
      hashes.add(hash);
    }
    // The code speaks of the figures: another task has another.
    assert.equal(hashes.size, 3);
    await x.close();
    facts.usual = { ms: Math.round(usual.ms), writtenAfterMs: Math.round(usual.written) };
    return facts.usual;
  });

  await check('K02', async () => {
    const all = await stretches('sớm', DELAYS, times);
    const { found, told } = hold(all, DELAYS);
    facts.early = told;
    return raise(found, told);
  });
  await check('K03', async () => {
    const all = await stretches('quanh lúc ghi', AROUND, Math.max(2, Math.ceil(times / 2)));
    const { found, told } = hold(all, AROUND);
    facts.around = told;
    // Those that are there are whole: the same figures as of a call that nobody has taken back.
    const kept = all.flatMap((s) => s.calls).filter((x) => x.drafts.length);
    for (const x of kept.slice(0, 3)) {
      const one = await right(x.name, x.k);
      if (x.drafts[0].contentHash !== one.contentHash) found.push({ code: 'OTHER_CONTENT', call: x.name, why: 'not the figures that the call has when nobody takes it back' });
    }
    return raise(found, told);
  });
  await check('K05', async () => {
    const all = await stretches('hủy lặp', [0, 24, 60], Math.max(2, Math.ceil(times / 2)), { words: 3 });
    const { found, told } = hold(all, [0, 24, 60]);
    return raise(found, told);
  });

  const one = await open(way, 'A', trial.at('chung'));
  const two = await open(way, 'B', trial.at('chung'));
  const { store } = one;
  let k = 700;
  const next = () => (k += 1);
  const named = async (name) => (await projectsOf(one)).get(name) ?? [];
  await one.w.call('cad_list_projects');
  const { ms: T } = await takes(one, 3, next() + 10);
  k += 20;
  const settled = () => pause(2 * T);
  /**
   * Waits until what was not stopped is over: a call that nobody takes back is let in again and takes no longer
   * than it does alone, and then no file comes to the store for a while. A pause would not tell: calls that
   * go on by the dozen take their time.
   */
  const drained = async () => {
    const until = performance.now() + 180000;
    const late = () => assert.ok(performance.now() < until, 'the workbench has not come to rest within three minutes');
    for (let quiet = false; !quiet; late()) {
      const { one: x, answer } = await takenBack(two.w, `Để đo ${next()}`, k, null);
      const r = await answer;
      if (r.isError) assert.equal(JSON.parse(r.content[0].text).error?.code, 'busy', r.content[0].text);
      quiet = !r.isError && x.answered - x.sent < 1.5 * T;
      if (r.isError) await pause(200);
    }
    for (let [n, since] = [-1, 0]; performance.now() - since < 2 * T; await pause(50), late()) {
      const m = contents(store).length;
      if (m !== n) [n, since] = [m, performance.now()];
    }
  };

  await check('K04', async () => {
    const name = 'Hủy muộn';
    const { id, answer } = await takenBack(one.w, name, next(), null);
    const r = await answer;
    assert.ok(!r.isError);
    for (let n = 0; n < 3; n += 1) one.w.takeBack(id);
    await settled();
    const list = await named(name);
    assert.equal(list.length, 1);
    assert.equal(await hashOf(one, list[0].project), JSON.parse(r.content[0].text).contentHash);
    // It can be worked on, and the line is as good as before.
    assert.equal((await one.w.call('cad_open', { project: list[0].project, brief: true })).version, 1);
    return { projects: 1 };
  });
  await check('K06', async () => {
    const name = 'Hủy sai mã';
    // A number that nobody has used, the right one as a word, and none at all.
    const { id, answer } = await takenBack(one.w, name, next(), null);
    for (const other of [id + 1000, String(id), -1, 'không có']) one.w.takeBack(other);
    const r = await answer;
    assert.ok(!r.isError, r.content?.[0]?.text);
    assert.equal((await named(name)).length, 1);
    // The number that was taken back before anybody had it is used now, and must do its work.
    const last = one.w.last;
    one.w.last = id + 999;
    const later = await takenBack(one.w, 'Mã đã bị hủy trước', next(), null);
    assert.equal(later.id, id + 1000);
    const s = await later.answer;
    assert.ok(!s.isError);
    assert.equal((await named('Mã đã bị hủy trước')).length, 1);
    one.w.last = Math.max(last, id + 1000);
    return { wrong: 4, projects: 2 };
  });
  await check('K07', async () => {
    const rows = [];
    for (let n = 0; n < times; n += 1) {
      const [stops, goes] = n % 2 ? [one, two] : [two, one];
      const number = 5000 + n;
      stops.w.last = goes.w.last = number - 1;
      const kept = await takenBack(goes.w, `Cùng mã, được giữ ${n}`, next(), null);
      const gone = await takenBack(stops.w, `Cùng mã, bị hủy ${n}`, next(), DELAYS[n % DELAYS.length]);
      assert.deepEqual([kept.id, gone.id], [number, number]);
      const r = await kept.answer;
      if (r.isError) throw fault('CANCEL_CROSSED', r.content[0].text);
      rows.push(gone.one);
    }
    await settled();
    const there = await projectsOf(one);
    for (let n = 0; n < times; n += 1) if ((there.get(`Cùng mã, được giữ ${n}`) ?? []).length !== 1) throw fault('CANCEL_CROSSED', `the call ${n} of the other session has left no project`);
    for (const x of rows) Object.assign(x, { delay: x.after, drafts: there.get(x.name) ?? [] });
    const notes = [one, two].reduce((n, x) => n + notesIn(x.said()), 0);
    return raise(judged({ calls: rows, notes }), { pairs: times, keptByTheOther: times, leftByTheStopped: rows.filter((x) => x.drafts.length).length });
  });
  await check('K10', async () => {
    const names = [['cad_list_projects', {}], ['cad_capabilities', {}]];
    /** How long the calls of the other client take while `busy` goes on. */
    const beside = async (busy) => {
      const all = [];
      let on = true;
      const work = busy().finally(() => (on = false));
      while (on) {
        for (const [tool, a] of names) {
          const from = performance.now();
          await two.w.call(tool, a);
          all.push(performance.now() - from);
        }
        await pause(5);
      }
      await work;
      return spread(all);
    };
    const idle = await beside(() => pause(T));
    const busy = await beside(async () => {
      for (let n = 0; n < 4; n += 1) await (await takenBack(one.w, `Cạnh nhau ${n}`, next(), null)).answer;
    });
    const gone = [];
    const noted = notesIn(one.said());
    const canceled = await beside(async () => {
      for (let n = 0; n < 4 * DELAYS.length; n += 1) {
        const { one: x, id } = await takenBack(one.w, `Hủy liên tục ${n}`, next(), null);
        x.delay = DELAYS[n % DELAYS.length];
        await pause(x.delay);
        one.w.takeBack(id);
        x.back = now();
        gone.push(x);
      }
    });
    // Work of the other client itself, begun while the first is taking back, comes to its end.
    const own = await takenBack(two.w, 'Của người khác', next(), null);
    for (let n = 0; n < 8; n += 1) gone.push(Object.assign((await takenBack(one.w, `Hủy quanh nó ${n}`, next(), 10)).one, { delay: 10 }));
    const r = await own.answer;
    const full = r.isError && JSON.parse(r.content[0].text).error?.code === 'busy';
    assert.ok(full || !r.isError, r.content?.[0]?.text);
    await drained();
    const there = await projectsOf(one);
    for (const x of gone) x.drafts = there.get(x.name) ?? [];
    const left = gone.filter((x) => x.drafts.length).length;
    facts.beside = { idleMs: idle, whileCallsRunMs: busy, whileCallsAreTakenBackMs: canceled, oneCallTakesMs: Math.round(T), takenBack: gone.length, leftByThem: left, otherClientTurnedAway: full };
    // A full queue is put down to lost words only where the calls that were taken back have gone on for all to see.
    if (full && !left) throw fault('HELD_UP', JSON.stringify(facts.beside));
    const found = judged({ calls: gone, notes: notesIn(one.said()) - noted });
    if (full) found.push({ code: 'TURNED_AWAY', why: `the other client was told that the queue is full, while ${left} of ${gone.length} calls that had been taken back went on` });
    raise(found, facts.beside);
    assert.equal((there.get('Của người khác') ?? []).length, 1);
    // A reading must never wait for the work of another client to be over.
    if (canceled.p95 > Math.max(T / 2, 4 * busy.p95, 100)) throw fault('HELD_UP', JSON.stringify(facts.beside));
    return facts.beside;
  });
  await check('K11', async () => {
    const plate = await one.w.call('cad_create_plate', { name: 'Tấm để hủy' });
    const dock = await one.w.call('cad_create_lightdock', { name: 'Hộp để hủy' });
    const depth = dock.draft.spec.shell.depth;
    const q = await one.w.call('cad_propose', { project: dock.project, version: dock.version, set: { 'shell.depth': depth + 1 }, label: 'Để hủy' });
    const rows = [];
    const tools = [
      ['cad_create_plate', { name: 'Tấm bị hủy' }],
      ['cad_create_lightdock', { name: 'Hộp bị hủy' }],
      ['cad_create_digit', { name: 'Số bị hủy' }],
      ['cad_propose', { project: dock.project, version: dock.version, set: { 'shell.depth': depth + 2 }, label: 'Đề xuất bị hủy' }],
      ['cad_apply', { project: dock.project, proposal: q.proposal, version: dock.version }],
      ['cad_save_revision', { project: plate.project, version: plate.version, name: 'R bị hủy' }],
      ['cad_undo', { project: dock.project, version: dock.version }],
    ];
    const notesNow = () => notesIn(one.said());
    for (const [tool, a] of tools) {
      const before = contents(store);
      const noted = notesNow();
      const { id, answer } = one.w.send('tools/call', { name: tool, arguments: a });
      one.w.takeBack(id);
      const r = await Promise.race([answer, pause(Math.max(1200, T))]);
      const d = changes(before, contents(store));
      rows.push({ tool, answered: Boolean(r), refused: Boolean(r?.isError), told: notesNow() > noted, changed: [...d.added, ...d.changed, ...d.removed].length });
    }
    const wrong = rows.filter((r) => r.changed && (!r.answered || r.refused) && !r.told);
    if (wrong.length) throw fault('CANCEL_LOST', JSON.stringify(wrong));
    return rows;
  });

  for (const [id, how] of [['K08', (x) => x.close()], ['K09', async (x) => [await x.kill()]]])
    await check(id, async () => {
      const rows = [];
      for (const [n, after] of [0, 5, 25, 60, Math.round(facts.usual?.writtenAfterMs ?? T), Math.round(T * 0.8)].entries()) {
        const data = trial.at(`${id} ${n}`);
        const x = await open(way, 'bỏ dở', data);
        await x.w.call('cad_list_projects');
        // Both cases ask one store for the right answer, so no name may come twice.
        const name = `Bỏ dở ${id} ${n}`;
        const number = next();
        await takenBack(x.w, name, number, null);
        await pause(after);
        const ends = await how(x);
        const again = await open(way, 'mở lại', data);
        const list = (await projectsOf(again)).get(name) ?? [];
        assert.ok(list.length <= 1, `${list.length} projects of one call`);
        if (list.length) assert.equal(await hashOf(again, list[0].project), (await right(name, number)).contentHash, 'not whole');
        const half = halves(again.store);
        if (half.length) throw fault('NOT_WHOLE', half.join('\n'));
        await again.close();
        rows.push({ after, projects: list.length, ended: ends?.[0]?.code ?? ends?.[0]?.signal ?? null });
      }
      return rows;
    });

  await check('K12', async () => {
    const p = programs(way.app);
    if (!p.studio) throw fault('PROGRAM_MISSING', 'plate-studio');
    const data = trial.at('thứ tự');
    const at = storeOf(way, data);
    mkdirSync(at, { recursive: true });
    const s = await studio(p, at);
    const b = await between(at);
    const x = await open(way, 'thứ tự', data);
    const calls = [];
    try {
      await x.w.call('cad_list_projects');
      const usual = (await takes(x, 1, next())).ms;
      for (let n = 0; n < Math.max(2, Math.ceil(times / 3)); n += 1)
        for (const delay of DELAYS) {
          const from = b.seen.length;
          const { one: y } = await takenBack(x.w, `Thứ tự ${n} ${delay}`, next(), delay);
          await pause(1.2 * usual);
          const mine = b.seen.slice(from);
          const call = mine.find((r) => r.path === '/api/client/models/synthesize');
          const back = mine.find((r) => r.path === '/api/client/cancel');
          calls.push({ ...y, delay, call, word: back });
        }
      const there = await projectsOf(x);
      const rows = calls.map(({ call, word: back, ...y }) => {
        const said = back && answerOf(back)?.body;
        // Of a build before the change there is no `state`, only whether something was found to stop.
        const state = said?.state ?? (said?.canceled === true ? 'stopped' : said?.canceled === false ? 'unknown' : null);
        return { ...y, came: call?.came ?? null, wentOn: call ? call.sent.length > 0 : null, backCame: back?.came ?? null, ended: call?.ended ?? null, backEnded: back?.ended ?? null, state, drafts: there.get(y.name) ?? [] };
      });
      const reached = rows.filter((r) => r.came !== null && r.backCame !== null);
      const told = {
        calls: rows.length,
        callCameAfterMs: spread(rows.filter((r) => r.came !== null).map((r) => r.came - r.sent)),
        wordCameAfterMs: spread(rows.filter((r) => r.backCame !== null).map((r) => r.backCame - r.back)),
        neverSent: rows.filter((r) => r.came === null).length,
        wordOvertookTheCall: reached.filter((r) => r.backCame < r.came).length,
        bodyNeverSent: rows.filter((r) => r.wentOn === false).length,
        states: rows.reduce((o, r) => ({ ...o, [r.state ?? 'không gửi']: (o[r.state ?? 'không gửi'] ?? 0) + 1 }), {}),
        projects: rows.filter((r) => r.drafts.length).length,
      };
      facts.arrival = told;
      const found = judgedByArrival(rows.filter((r) => r.came !== null));
      for (const r of rows) if (r.came === null && r.drafts.length) found.push({ code: 'OUT_OF_NOTHING', call: r.name, why: 'a project of a call that never came' });
      return raise(found, told);
    } finally {
      await x.close();
      await b.stop();
      await s.stop();
    }
  });

  if (!setup.has.includes('limit')) c.leave('K13', what('K13'), 'NOT_RUN', `cần ${NEEDS.limit}`);
  else
    await check('K13', async () => {
      // A second is the least that can be asked for: enough calls at once for one kernel keep it busy longer.
      const data = trial.at('hết giờ');
      const x = await open(way, 'hết giờ', data, { more: ['--time-limit', '1'] });
      const folders = [trial.root, setup.temp, way.app, ...(setup.folders ?? [])];
      const calls = [];
      for (let n = 0; n < 8; n += 1) calls.push(await takenBack(x.w, `Hết giờ ${n}`, next(), null));
      const rows = [];
      for (const y of calls) {
        const r = await y.answer;
        const text = r.content?.[0]?.text ?? '';
        const said = JSON.parse(text);
        // The same words where a program reads and where a person does, and no folder in either.
        if (r.isError && r.structuredContent) assert.deepEqual(r.structuredContent.error?.code, said.error?.code);
        for (const part of [text, JSON.stringify(r.structuredContent ?? null), JSON.stringify(r._meta ?? null)]) assert.deepEqual(leaks(part, { folders }), [], part.slice(0, 300));
        rows.push({ name: y.one.name, code: r.isError ? said.error.code : 'xong', recovery: said.error?.recovery?.slice(0, 160) });
      }
      await pause(2 * T);
      const there = await projectsOf(x);
      for (const r of rows) {
        r.projects = (there.get(r.name) ?? []).length;
        if (r.code === 'timeout' && r.projects) throw fault('CANCEL_LOST', `${r.name}: "timeout" says that nothing was written, and the project is there`);
        if (r.code === 'xong' && r.projects !== 1) throw fault('CANCEL_LOST', `${r.name}: done, and there are ${r.projects} projects`);
      }
      const count = (code) => rows.filter((r) => r.code === code).length;
      assert.ok(count('timeout'), `no call ran out of time: ${JSON.stringify(rows)}`);
      await x.close();
      return { calls: rows.length, done: count('xong'), timeout: count('timeout'), unsure: count('unsure'), projects: rows.reduce((n, r) => n + r.projects, 0), said: rows.find((r) => r.code === 'timeout').recovery };
    });

  if (!setup.has.includes('mask')) c.leave('K15', what('K15'), 'NOT_RUN', `cần ${NEEDS.mask}`);
  else
    await check('K15', async () => {
      // Refusals beside calls that are taken back: of a project that never came to be, and of a version that is not.
      const dock = await one.w.call('cad_create_lightdock', { name: 'Hộp cạnh lệnh hủy' });
      const codes = [];
      for (const after of [0, 24, Math.round(0.9 * T)]) {
        const name = `Không còn ${after}`;
        await takenBack(one.w, name, next(), after);
        await settled();
        codes.push((await one.w.refused('cad_open', { project: `${name} ` })).code);
        codes.push((await one.w.refused('cad_propose', { project: dock.project, version: 99, set: { 'shell.depth': 1 } })).code);
      }
      const folders = [trial.root, setup.temp, way.app, way.setup.home, way.setup.store].filter(Boolean);
      const lines = [...one.heard, ...two.heard];
      const found = [];
      let refusals = 0;
      for (const line of lines) {
        const m = JSON.parse(line);
        for (const [where, part] of [['content', m.result?.content], ['structuredContent', m.result?.structuredContent], ['_meta', m.result?._meta], ['error', m.error]])
          for (const x of part === undefined ? [] : leaks(JSON.stringify(part), { folders })) found.push(`${where}: ${x}`);
        if (!m.result?.isError) continue;
        refusals += 1;
        // A program reads the one and a person the other: both have the same code.
        const said = m.result.structuredContent;
        if (said) assert.equal(said.error?.code, JSON.parse(m.result.content.find((x) => x.type === 'text').text).error?.code);
      }
      assert.deepEqual([...new Set(found)], []);
      assert.ok(refusals >= codes.length, `${refusals} refusals`);
      return { lines: lines.length, refusals, codes: [...new Set(codes)] };
    });

  await check('K14', async () => {
    const before = await projectsOf(one);
    await settled();
    const [files, half] = [contents(store), halves(store)];
    const ends = [...(await two.close()), ...(await one.close())];
    for (const e of ends) assert.equal(e.code, 0, JSON.stringify(e));
    assert.deepEqual(half, []);
    // Nothing comes to be once nobody is there any more.
    assert.ok(same(changes(files, contents(store))));
    const marks = readdirSync(store).filter((f) => f.startsWith('app.')).sort();
    const again = await open(way, 'mở lại', trial.at('chung'));
    const after = await projectsOf(again);
    const short = (m) => [...m].flatMap(([name, l]) => l.map((p) => `${name}\0${p.project}\0${p.version}`)).sort();
    assert.deepEqual(short(after), short(before));
    // Those that a call taken back has left can be opened as any other.
    for (const p of [...after.values()].flat().slice(0, 4)) assert.match(await hashOf(again, p.project), /^[0-9a-f]{64}$/);
    // It can be written to: nobody holds it.
    await again.w.call('cad_create_plate', { name: 'Sau khi mở lại' });
    await again.close();
    for (const f of ['app.key']) assert.ok(!existsSync(join(store, f)), `${f} is still there`);
    return { projects: short(after).length, marks: marks.map((f) => f.replace(/-.*/, '-…')) };
  });
} finally {
  if (judge) await judge.close().catch(() => {});
  for (const w of stillRunning()) await w.kill();
  await stopStudios();
  try {
    end = await trial.nothingLeft();
  } catch (e) {
    await c.check('K14b', 'Không tiến trình nào còn lại', () => {
      throw fault('ORPHAN', e.message);
    });
  }
  trial.remove();
}

mkdirSync(given.out, { recursive: true });
const report = c.report({ way: way.name, runtime: setup.runtime ?? null, times, facts: clean(facts), left: end });
writeFileSync(join(given.out, 'cancel.json'), `${JSON.stringify(report, null, 2)}\n`);
console.log(report.status);
process.exitCode = exitCode(report.status);
