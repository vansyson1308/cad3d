// How long a client waits, and whether anything goes wrong when it is done many times over: a start,
// the list of tools, the first answer with the store open, and a project opened again. The numbers are
// told and judged by nobody; what has to hold is that no call fails and that every start finds the same
// project. No check is left out for the sake of a shorter time.
//
//   node bench.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--old PLACE] [--times N]
//
// PLACE, FOLDER and the exit code are as for probe.mjs, the result is `bench.json`.

import assert from 'node:assert/strict';
import { chmodSync, copyFileSync, mkdirSync } from 'node:fs';
import { basename, join } from 'node:path';
import { parseArgs } from 'node:util';

import { Checks, NOT_RUN } from './checks.mjs';
import { finish } from './finish.mjs';
import { fileOf, programs, trialFolder } from './place.mjs';
import { redactor } from './redact.mjs';
import { stopStudios, studio } from './sides.mjs';
import { Wire, stillRunning } from './wire.mjs';
import { build } from './workbench.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { programs: text, temp: text, out: text, old: text, times: { type: 'string', default: '10' } } }).values;
  if (!given.programs || !given.temp) throw new Error('--programs and --temp are needed');
  if (!/^[1-9]\d{0,2}$/.test(given.times)) throw new Error('--times is a number from 1 to 999');
} catch (e) {
  console.error(`${e.message}\nnode bench.mjs --programs PLACE --temp FOLDER [--out FOLDER] [--old PLACE] [--times N]`);
  process.exit(2);
}

const round = (v) => Math.round(v * 10) / 10;
/** The least, the middle and the most of `list`, in milliseconds, and how many there were. */
function spread(list) {
  const s = [...list].sort((a, b) => a - b);
  const mid = s.length >> 1;
  return { min: round(s[0]), median: round(s.length % 2 ? s[mid] : (s[mid - 1] + s[mid]) / 2), max: round(s.at(-1)), of: s.length };
}

async function bench() {
  const trial = trialFolder(given.temp);
  const clean = redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, ...(given.old && { '<bản cũ>': given.old }) });
  const facts = { calls: 0, failed: 0 };
  const c = new Checks('bench', clean, async () => {
    for (const w of stillRunning()) await w.kill();
    await stopStudios();
  });
  const times = Number(given.times);
  let p = programs(given.programs);
  facts.programs = { 'cad3d-mcp': fileOf(p.mcp), ...(p.studio && { 'plate-studio': fileOf(p.studio) }) };
  /** One client from its start to the end: when each answer came, counted from before the process was started. */
  const once = async (store, { project, from = p, stay = false } = {}) => {
    const at = {};
    const t = performance.now();
    const did = async (name, run) => {
      facts.calls += 1;
      try {
        const r = await run();
        at[name] = performance.now() - t;
        return r;
      } catch (e) {
        facts.failed += 1;
        throw e;
      }
    };
    const w = await did('initialize', () => Wire.open(...from.start(from.mcp, ['--data-dir', from.seen(store)]), { name: 'đo' }));
    const { tools } = await did('tools/list', () => w.tools());
    const can = await did('cad_capabilities', () => w.call('cad_capabilities'));
    const seen = project && (await did('cad_open', () => w.call('cad_open', { project })));
    if (!stay) await w.close();
    return { w, at, tools: tools.length, can, seen };
  };
  const table = (runs) => Object.fromEntries(Object.keys(runs[0].at).map((k) => [k, spread(runs.map((r) => r.at[k]))]));

  const store = trial.at('Kho đo', 'cad');
  mkdirSync(store, { recursive: true });
  let dock;
  try {
    await c.check('B01', `Mở lần đầu từ một bản sao mới của chương trình, rồi ${times} lần nữa: tới tools/list và cad_capabilities`, async () => {
      // The first start of files that nobody has run: what a person meets after an installation. The
      // disk may still have them in its memory, which nothing here empties.
      const to = trial.at('Vừa cài');
      mkdirSync(to);
      for (const f of [p.mcp, p.studio].filter(Boolean)) {
        copyFileSync(f, join(to, basename(f)));
        if (process.platform !== 'win32') chmodSync(join(to, basename(f)), 0o755);
      }
      p = { ...p, mcp: join(to, basename(p.mcp)), studio: p.studio && join(to, basename(p.studio)) };
      const first = await once(store);
      const runs = [];
      for (let k = 0; k < times; k += 1) runs.push(await once(store));
      assert.equal(new Set([first, ...runs].map((r) => `${r.tools} ${r.can.workspace.id}`)).size, 1);
      facts.start = { first: Object.fromEntries(Object.entries(first.at).map(([k, v]) => [k, round(v)])), again: table(runs) };
      return facts.start;
    });
    await c.check('B02', `Đóng rồi mở lại đúng dự án, ${times} lần: luôn cùng phiên bản và contentHash`, async () => {
      const w = await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(store)]), { name: 'đo' });
      dock = await w.call('cad_create_lightdock', { name: 'Vỏ để đo' });
      await w.close();
      const runs = [];
      for (let k = 0; k < times; k += 1) runs.push(await once(store, { project: dock.project }));
      for (const r of runs) assert.deepEqual([r.seen.version, r.seen.contentHash], [dock.version, dock.contentHash]);
      facts.reopen = table(runs);
      return facts.reopen;
    });
    await c.check('B03', `Studio đang mở, client nối vào ${times} lần: luôn cùng phiên, cùng địa chỉ`, async () => {
      const s = await studio(p, store);
      const kept = await s.see();
      const runs = [];
      for (let k = 0; k < times; k += 1) runs.push(await once(store, { project: dock.project }));
      const still = await s.see();
      await s.stop();
      assert.equal(still.run, kept.run);
      for (const r of runs) {
        assert.deepEqual([r.can.workbench.url, r.can.workbench.servedByThisProcess, r.seen.contentHash], [s.url, false, dock.contentHash]);
        if (r.can.workbench.run !== undefined) assert.equal(r.can.workbench.run, kept.run);
      }
      facts.beside = table(runs);
      return facts.beside;
    });
    const what = 'Phát hiện ứng dụng cũ còn mở bằng dấu vân tay trang';
    if (!given.old) c.leave('B04', what, NOT_RUN, 'không nêu --old');
    else
      await c.check('B04', what, async () => {
        const old = programs(given.old);
        const own = await studio(p, trial.at('Kho của bản mới'));
        const mine = await build(own.url);
        await own.stop();
        const s = await studio(old, trial.at('Kho của bản cũ'));
        const took = [];
        for (let k = 0; k < times; k += 1) {
          const from = performance.now();
          const theirs = await build(s.url);
          took.push(performance.now() - from);
          assert.notEqual(theirs.sha256, mine.sha256, 'the old application is taken for the new one');
        }
        await s.stop();
        facts.oldApp = { files: mine.files, ms: spread(took) };
        return facts.oldApp;
      });
    await c.check('B05', 'Tỷ lệ lỗi của mọi lời gọi ở trên là 0', () => {
      assert.equal(facts.failed, 0, `${facts.failed} of ${facts.calls}`);
      assert.deepEqual(stillRunning(), []);
      return { calls: facts.calls, failed: facts.failed, rate: 0 };
    });
  } finally {
    for (const w of stillRunning()) await w.kill();
    await stopStudios();
    trial.remove();
  }
  return c.report({ unit: 'mili giây, đếm từ trước khi mở tiến trình', facts });
}

finish('bench', await bench(), given.out, [given.temp, given.programs, given.old]);
