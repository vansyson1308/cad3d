// The part of version 5 that case K14 closes, whole and over and over, as the column of a desktop client has it: two
// sessions, each with the server of CAD and that of Mạch Lab, both through Mạch Lab's relay from their source. K14
// once found there, at the end of all the other cases, a server that did not end. `ends.mjs` closes servers far more
// often, but after little; here they have gone through the whole of it. Beside it stands `witness.mjs`, which looks at
// a server that is late while it still stands there.
//
//   CAD3D_WITNESS=FOLDER node --import ./witness.mjs whole.mjs --programs FOLDER --relay RELAY.mjs --out FOLDER [--minutes 60] [--times 1]
//
// Nothing is tried again. Exit code 0: every case passed each time; 1: one did not; 3: none was tried.

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { PASS } from '../connect/checks.mjs';
import { programs } from '../connect/place.mjs';
import { supervise } from '../review/supervise.mjs';
import { CASES, required } from '../review5/cases.mjs';
import { through } from '../review5/way.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { programs: text, relay: text, out: text, minutes: { ...text, default: '60' }, times: { ...text, default: '1' } } });
if (!given.programs || !given.relay || !given.out) {
  console.error('node whole.mjs --programs FOLDER --relay RELAY.mjs --out FOLDER [--minutes N] [--times N]');
  process.exit(2);
}
const app = resolve(given.programs);
const relay = resolve(given.relay);
const out = resolve(given.out);
mkdirSync(out, { recursive: true });
const STORE = '<store>';
const has = ['lab'];
const server = { cwd: null, env: {}, form: 'relay', command: process.execPath };
const way = through({
  app, home: homedir(), env: process.env, hostEnv: {}, store: null, stands: process.platform === 'win32' ? `${process.env.SystemDrive ?? 'C:'}\\` : '/',
  launches: [
    { ...server, key: 'hardware-studio-cad', launcher: 'installed-cad', args: [relay, 'cad', '--data-dir', STORE, '--cad', programs(app).mcp], store: STORE },
    { ...server, key: 'hardware-studio-lab', launcher: 'installed-lab', args: [relay, 'lab'] },
  ],
}, 'qua lớp nối, từ mã nguồn');

const ids = CASES.filter((c) => c.part === 'cancel').map((c) => c.id);
const needed = CASES.filter((c) => c.part === 'cancel' && required(c, has)).map((c) => c.id);
const until = performance.now() + Number(given.minutes) * 60_000;
const report = { schema: 'cad3d.whole/v1', platform: process.platform, times: Number(given.times), needed, rounds: 0, passed: 0, seconds: [], k14Ms: [], faults: [] };
while (performance.now() < until) {
  const temp = mkdtempSync(join(tmpdir(), 'whole-'));
  const round = join(out, String(report.rounds));
  mkdirSync(round);
  const letter = join(temp, 'letter.json');
  writeFileSync(letter, JSON.stringify({ way, times: Number(given.times), temp, named: {}, runtime: { profile: 'after' }, has }));
  const r = await supervise('cancel', process.execPath, [join(import.meta.dirname, '..', 'review5', 'cancel.mjs'), '--setup', letter, '--out', round], { file: join(round, 'cancel.json'), limit: 1_500_000, expects: ids, log: () => {} });
  const last = r.report?.checks.find((c) => c.id === 'K14');
  const bad = needed.filter((id) => r.report?.checks.find((c) => c.id === id)?.status !== PASS);
  report.rounds += 1;
  report.seconds.push(r.seconds);
  report.k14Ms.push(last?.ms ?? null);
  if (bad.length || (r.trouble && r.trouble.code !== null)) {
    report.faults.push({ round: report.rounds - 1, bad, trouble: r.trouble, cases: r.report?.checks.filter((c) => bad.includes(c.id)) });
    console.log(`FAULT ${JSON.stringify(report.faults.at(-1), null, 1)}`);
  } else report.passed += 1;
  console.log(`${new Date().toISOString()} ${report.rounds - 1}: ${bad.length ? bad.join(', ') : 'PASS'} in ${r.seconds} s, K14 in ${last?.ms ?? '?'} ms`);
  rmSync(temp, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
writeFileSync(join(out, 'whole.json'), `${JSON.stringify(report, null, 2)}\n`);
console.log(JSON.stringify(report, null, 1));
process.exitCode = !report.rounds ? 3 : report.faults.length ? 1 : 0;
