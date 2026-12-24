// Writes down which two checkouts were tried together and what came of it: `release-candidate.json`
// in FOLDER, which lies outside both of them.
//
//   node apps/packaging/candidate.mjs CAD LAB FOLDER [PACKED]
//
// FOLDER holds what the runs with both real servers left, each in a folder of its own:
// `cad-labwired`, `cad-morph` and, with digits typed by hand, `cad-morph-tu-nhap` of this project,
// `lab-real` and `lab-digit` of the other. PACKED is the folder that is handed over, where there is
// one. Which commits they are is asked of the checkouts, and every checksum is taken from the file
// itself: nothing is copied from what a run says of itself, but held against it. A run that is not
// there, did not pass, or was of other files ends this with another code than 0. It never calls a
// run passed that was left out.

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { release, version } from 'node:os';
import { join, resolve } from 'node:path';

const [cad, lab, folder, packed] = process.argv.slice(2).map((p) => resolve(p));
if (!folder) {
  console.error('node apps/packaging/candidate.mjs CAD LAB FOLDER [PACKED]');
  process.exit(2);
}
const exe = process.platform === 'win32' ? '.exe' : '';
const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');
const run = (command, args, cwd) => execFileSync(command, args, { cwd, encoding: 'utf8' }).trim();
const json = (path) => JSON.parse(readFileSync(path, 'utf8'));
const problems = [];
const must = (ok, why) => {
  if (!ok) problems.push(why);
};

const standing = (at, repository) => {
  const git = (...args) => run('git', args, at);
  const one = { repository, sha: git('rev-parse', 'HEAD'), tree: git('rev-parse', 'HEAD^{tree}'), clean: git('status', '--porcelain') === '' };
  must(one.clean, `${repository} is not as committed`);
  return one;
};
const pair = { cad3d: standing(cad, 'vansyson1308/cad3d'), labwired: standing(lab, 'vansyson1308/labwired-core') };

const machlab = join(lab, 'apps', 'machlab');
const programs = (at) => Object.fromEntries(['cad3d-mcp', 'plate-studio'].map((n) => [n + exe, sha256(join(at, n + exe))]));
const files = {
  built: programs(join(cad, 'apps', 'target', 'release')),
  packed: packed ? programs(packed) : null,
  engine: { ...json(join(machlab, 'engine', 'engine.json')), sha256: sha256(join(machlab, 'engine', 'labwired_wasm_bg.wasm')) },
  elf: Object.fromEntries([['firmware/prebuilt', /^bat(40-tat60|50-tat50)\.elf$/], ['morph-one/firmware/prebuilt', /\.elf$/]].flatMap(([at, which]) =>
    readdirSync(join(machlab, at)).filter((f) => which.test(f)).map((f) => [`${at}/${f}`, sha256(join(machlab, at, f))]))),
};
const known = new Set([...Object.values(files.built), ...Object.values(files.packed ?? {})]);
const firmware = new Set(Object.values(files.elf));

/** What a run left: how it ended, and the traces in it, by their bytes and by what they say. */
function told(name) {
  const at = join(folder, name);
  if (!existsSync(join(at, 'report.json'))) return { run: name, status: 'missing', reason: 'the run left no report', traces: [] };
  const r = json(join(at, 'report.json'));
  const traces = readdirSync(at).filter((f) => /^(light|segment)-.*\.json$/.test(f)).map((f) => {
    const t = json(join(at, f));
    return { file: f, sha256: sha256(join(at, f)), schema: t.schema, engineSha256: t.engineSha256, elfSha256: t.elfSha256, source: t.source, ...(t.masks ? { digits: t.digits, masks: t.masks } : {}) };
  });
  for (const t of traces) {
    must(t.engineSha256 === files.engine.sha256, `${name}/${t.file} is of another engine`);
    must(firmware.has(t.elfSha256), `${name}/${t.file} is of a firmware that is not among the files`);
    must(t.source === 'labwired-wasm', `${name}/${t.file} is not of the simulation`);
  }
  must(traces.length > 0, `${name} left no trace`);
  // The one reports a pair of its own, the other a checkout each for `lab` and `cad`.
  const [c, l] = r.pair ? [r.pair.cad3d, r.pair.labwired] : [r.cad, r.lab];
  must((c?.sha ?? c?.commit) === pair.cad3d.sha && (l?.sha ?? l?.commit) === pair.labwired.sha, `${name} was of other commits`);
  const used = r.pair ? [c?.['cad3d-mcp']?.sha256, c?.['plate-studio']?.sha256] : Object.values(c?.binaries ?? {});
  must(used.length === 2 && used.every((s) => known.has(s)), `${name} was run with other programs`);
  return { run: name, status: r.status, reason: r.reason ?? r.error ?? null, programs: used, traces };
}
const WANTED = ['cad-labwired', 'cad-morph', 'cad-morph-tu-nhap', 'lab-real', 'lab-digit', ...(packed ? ['goi-labwired', 'goi-morph'] : [])];
const runs = WANTED.map(told);
for (const r of runs) must(r.status === 'passed', `${r.run}: ${r.status}${r.reason ? ` (${String(r.reason).split('\n')[0]})` : ''}`);

const rust = run('rustc', ['-vV'], join(cad, 'apps')).split('\n');
const line = (name) => rust.find((l) => l.startsWith(`${name}: `))?.slice(name.length + 2);
const { GITHUB_RUN_ID: id, GITHUB_RUN_ATTEMPT: attempt, GITHUB_JOB: job, GITHUB_REPOSITORY: repo } = process.env;
const out = {
  schema: 'hardware-studio/release-candidate', version: 1, status: problems.length ? 'failed' : 'passed', problems,
  pair,
  build: { id: id ? `${repo} run ${id}, attempt ${attempt}, ${job}` : 'local', at: new Date().toISOString() },
  on: { platform: `${process.platform} ${process.arch}`, os: `${version()} ${release()}`, node: process.version },
  toolchain: { cad3d: { rustc: line('release'), host: line('host') }, engine: { rustc: readFileSync(join(lab, 'rust-toolchain.toml'), 'utf8').match(/^channel = "(.+)"/m)?.[1] ?? null, note: 'the engine may have been built on another machine: its checksum above says which one was used' } },
  files, runs,
  skipped: packed ? [] : [{ what: 'the folder that is handed over', why: process.platform === 'win32' ? 'none was given to this run' : 'it is for Windows and cannot run here' }],
  scope: 'Simulated firmware and nominal solids. No board, no mechanism that was made, no real time.',
};
writeFileSync(join(folder, 'release-candidate.json'), `${JSON.stringify(out, null, 2)}\n`);
for (const r of runs) console.log(`${r.status.padEnd(8)} ${r.run}  ${r.traces.length} traces`);
console.log(problems.length ? `failed:\n  ${problems.join('\n  ')}` : `passed: ${pair.cad3d.sha} + ${pair.labwired.sha}`);
if (problems.length) process.exitCode = 1;
