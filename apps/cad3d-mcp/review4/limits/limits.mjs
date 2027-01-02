// What the check of clearance and motion says of a mechanism whose way of force is broken: measured, on
// the programs that are handed over, with a mechanism made up for this folder (four.mjs). It is a trial of
// the same kind as the one that was written down in an earlier project, and not that one: the files of
// that project are not here.
//
//   node limits.mjs --cad cad3d-mcp --temp FOLDER [--out FILE.json]
//
// Every figure that is expected is a closed form or follows from what was drawn. Exit code: 0 the programs
// do as KNOWN-LIMITS.md says, 1 they do not, 2 for a call that made no sense. A 1 may be good news: then the
// limit is gone, and the words about it have to be changed.

import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { machine } from '../../connect/checks.mjs';
import { trialFolder } from '../../connect/place.mjs';
import { redactor } from '../../connect/redact.mjs';
import { sha256 } from '../../connect/store.mjs';
import { Wire } from '../../connect/wire.mjs';
import { AIR, FEELER, NAMES, R, VARIANTS, bottomOf, four } from './four.mjs';

const ANGLES = [0, 30, 60, 90, 135, 180, 270, 360];
/** What the programs say of each, and what a person sees in it. `carried` is whether the disc can move the slide. */
export const SAID = {
  full: { carried: true, status: 'ready', solved: true, scan: 'PASS' },
  'pin-left-out': { carried: false, status: 'ready', solved: true, scan: 'PASS' },
  'pin-and-joint-left-out': { carried: false, status: 'unmet', solved: false, scan: 'motion_unsolved' },
  'pin-in-the-air': { carried: false, status: 'ready', solved: true, scan: 'PASS' },
};
const pair = (e, a, b) => e.pairs.near.find((p) => [p.a, p.b].sort().join() === [a, b].sort().join());

/** One variant under one set of names, through the tools that an assistant has. */
async function look(cad, variant, n, k) {
  const model = four(variant, n);
  const made = await cad.call('cad_create_model', { name: `Bốn vật ${k}`, model });
  const solved = await cad.call('cad_motion_solve', { project: made.project, angles: ANGLES, geometry: true });
  // Where it is solved, the slide stands where the closed form has it.
  let off = null;
  if (solved.states.kinematicSolved) off = Math.max(...solved.poses.map((p) => Math.abs(p.probes.find((q) => q.id === n.probe).at[0] - R * Math.cos((p.angle * Math.PI) / 180))));
  let scan;
  try {
    let s = await cad.call('cad_motion_scan', { project: made.project, limit: 100 });
    while (['waiting', 'running'].includes(s.scan.state)) s = await cad.call('cad_motion_scan', { project: made.project, scan: s.scan.id, limit: 100 });
    scan = { said: s.conclusion.status, clearance: s.conclusion.layers.clearance.status, freedom: s.conclusion.layers.freedom.status, coverage: s.result.coverage, counts: s.result.counts, notChecked: s.result.notChecked };
  } catch (e) {
    if (!e.refused) throw e;
    scan = { said: e.code, problems: e.problems?.map((p) => p.code) ?? null };
  }
  // The two questions that the check does not ask. Is there material on the axis of the pin, as high as the slot?
  const probe = await cad.call('cad_create_model', { name: `Bốn vật ${k}, que dò`, model: four(variant, n, { feeler: true }) });
  const shared = probe.evaluation.pairs.near.filter((p) => [p.a, p.b].includes('feeler')).reduce((m, p) => m + (p.sharedMm3 ?? 0), 0);
  // And does the pin touch the disc that it is said to be fixed to?
  const seat = n.pin in model.occurrences ? pair(made.evaluation, n.disc, n.pin) : null;
  return {
    bodies: Object.keys(model.occurrences).length, contentHash: made.contentHash ?? null, status: made.status, freedom: solved.mechanism.freedom.withDriver, solved: solved.states.kinematicSolved, wayOffMm: off, scan,
    ownQuestions: { materialOnPinAxisMm3: shared, pinToDisc: seat && { contact: seat.contact, gapMm: seat.gapMm ?? null } },
  };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  let given;
  try {
    const text = { type: 'string' };
    given = parseArgs({ options: { cad: text, temp: text, out: text } }).values;
    if (!given.cad || !given.temp) throw new Error('--cad and --temp are needed');
  } catch (e) {
    console.error(`${e.message}\nnode limits.mjs --cad cad3d-mcp --temp FOLDER [--out FILE.json]`);
    process.exit(2);
  }
  const trial = trialFolder(given.temp);
  const wrong = [];
  const found = {};
  const cad = await Wire.open(resolve(given.cad), ['--data-dir', trial.at('kho')], { name: 'connect-review limits' });
  try {
    for (const [variant, what] of Object.entries(VARIANTS)) {
      const seen = [];
      for (const [k, n] of Object.entries(NAMES)) seen.push(await look(cad, variant, n, `${variant} ${k}`));
      const [a, b] = seen;
      const want = SAID[variant];
      const hold = (words, act) => {
        try {
          act();
        } catch (e) {
          wrong.push(`${variant}: ${words}: ${e.message.split('\n')[0]}`);
        }
      };
      hold('câu trả lời của chương trình', () => assert.deepEqual([a.status, a.solved, a.scan.said], [want.status, want.solved, want.scan]));
      if (want.solved) hold('đường đi của con trượt', () => assert.ok(a.wayOffMm <= 1e-9, `${a.wayOffMm} mm`));
      if (want.scan === 'PASS') hold('quét cả vòng', () => assert.deepEqual([a.scan.clearance, a.scan.freedom, a.scan.coverage], ['PASS', 'PASS', 'continuous']));
      // The rod is π·d²/4·h as far as the pin goes round it, and nothing where there is none.
      const pinned = bottomOf(variant) !== null;
      const rod = pinned ? (Math.PI * FEELER.diameter ** 2 * (FEELER.to - Math.max(FEELER.from, bottomOf(variant)))) / 4 : 0;
      hold('que dò', () => assert.ok(Math.abs(a.ownQuestions.materialOnPinAxisMm3 - rod) <= 1e-6, String(a.ownQuestions.materialOnPinAxisMm3)));
      hold('chốt và đĩa', () => assert.deepEqual(a.ownQuestions.pinToDisc?.contact ?? null, { full: 'touching', 'pin-in-the-air': 'apart' }[variant] ?? null));
      if (variant === 'pin-in-the-air') hold('khe dưới chốt', () => assert.ok(Math.abs(a.ownQuestions.pinToDisc.gapMm - AIR) <= 1e-9));
      const questions = pinned && a.ownQuestions.pinToDisc?.contact === 'touching';
      hold('hai câu hỏi thêm', () => assert.equal(questions, want.carried));
      // Other names, another model: and the very same answers.
      hold('đổi tên mọi vật và mọi khớp', () => assert.deepEqual([{ ...b, contentHash: 0 }, a.contentHash === null || a.contentHash !== b.contentHash], [{ ...a, contentHash: 0 }, true]));
      found[variant] = { what, carriesForce: want.carried, programSays: a, sameUnderOtherNames: !wrong.some((w) => w.startsWith(`${variant}: đổi tên`)) };
    }
  } finally {
    await cad.close();
    trial.remove();
  }
  const report = redactor({ '<thử>': trial.root })({
    schema: 'hsa.cad-known-limits/v1', status: wrong.length ? 'FAIL' : 'PASS', on: machine(), program: sha256(readFileSync(given.cad)),
    label: 'thử tương tự, không phải mô hình gốc của dự án trước',
    words: 'Kiểm tra khe hở và chuyển động không tự chứng minh đủ liên kết truyền lực.', found, wrong,
  });
  if (given.out) writeFileSync(given.out, `${JSON.stringify(report, null, 2)}\n`);
  for (const [v, f] of Object.entries(found)) console.log(`${v.padEnd(24)} truyền được: ${f.carriesForce ? 'có' : 'không'}  quét nói: ${f.programSays.scan.said}  vật liệu trên trục chốt: ${f.programSays.ownQuestions.materialOnPinAxisMm3.toFixed(3)} mm³  chốt với đĩa: ${f.programSays.ownQuestions.pinToDisc?.contact ?? 'không có chốt'}  đổi tên vẫn vậy: ${f.sameUnderOtherNames ? 'có' : 'KHÔNG'}`);
  for (const w of wrong) console.log(`KHÁC  ${w}`);
  console.log(report.status);
  process.exitCode = wrong.length ? 1 : 0;
}
