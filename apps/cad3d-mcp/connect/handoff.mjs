// Puts together what is handed to Mạch Lab, `connect-handoff/v2`: the contract, its schema, these
// checks, the evidence and the sums of all of it. Nothing of it goes into a commit, for it speaks of
// one.
//
//   node handoff.mjs --facts FACTS.json --out FOLDER [--bundle NAME.bundle]
//
// FACTS.json holds what cannot be worked out here: the sums that were measured and where, the runs
// whose results lie in which folder, what was tried elsewhere, and what is still missing. Its commit
// of the programs is held against this repository: where a file of the programs has changed since, no
// handover is made. --bundle adds the commits since the last one as a git bundle.

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { homedir, hostname } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { CASES, PROFILES, READ_ONLY } from './cases.mjs';
import { leaks } from './redact.mjs';
import { NEEDED, PERSONS, RIGHTS } from './rights.mjs';
import { violations } from './schema.mjs';
import { sha256 } from './store.mjs';
import { TROUBLE } from './trouble.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { facts: text, out: text, bundle: text } });
if (!given.facts || !given.out || (given.bundle && !/^[\w.-]+\.bundle$/.test(given.bundle))) {
  console.error('node handoff.mjs --facts FACTS.json --out FOLDER [--bundle NAME.bundle]');
  process.exit(2);
}
const here = dirname(fileURLToPath(import.meta.url));
const out = resolve(given.out);
if (existsSync(out)) throw new Error(`${out} is there already: a handover is made anew, never written over`);
const facts = JSON.parse(readFileSync(given.facts, 'utf8'));
const git = (...args) => execFileSync('git', args, { cwd: here, encoding: 'utf8' }).trim();

/** What the programs are made of. A file elsewhere cannot change them. */
const RUNTIME = ['src', 'build.rs', 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'apps/Cargo.toml', 'apps/Cargo.lock', 'apps/.cargo', ':(glob)apps/*/src/**', ':(glob)apps/*/Cargo.toml', ':(glob)apps/*/build.rs', 'apps/plate-studio/web'];
const root = git('rev-parse', '--show-toplevel');
const between = (a, b) => execFileSync('git', ['diff', '--name-only', a, b, '--', ...RUNTIME], { cwd: root, encoding: 'utf8' }).split('\n').filter((f) => f && !f.startsWith('apps/plate-studio/web/tests/'));
if (git('status', '--porcelain')) throw new Error('there are changes that are not committed: the handover would name a commit without them');
const head = git('rev-parse', 'HEAD');
const later = between(facts.runtimeSha, 'HEAD');
if (later.length) throw new Error(`these belong to the programs and are not as in ${facts.runtimeSha}: ${later.join(', ')}`);

const read = (dir, name) => {
  const at = join(dir, `${name}.json`);
  return existsSync(at) ? JSON.parse(readFileSync(at, 'utf8')) : null;
};
const evidence = join(out, 'redacted-evidence');
mkdirSync(evidence, { recursive: true });
const testResults = [];
let sample = null;
for (const run of facts.runs) {
  const dir = resolve(dirname(given.facts), run.dir);
  const to = join(evidence, run.name);
  mkdirSync(to);
  for (const f of readdirSync(dir)) copyFileSync(join(dir, f), join(to, f));
  const r = read(dir, 'result');
  if (r?.schema !== 'hsa.cad-connect-result/v2') throw new Error(`${run.name}: no result of version 2 in ${run.dir}`);
  if (r.counts.MISSING) throw new Error(`${run.name}: ${r.counts.MISSING} cases are missing from it`);
  if (run.runtimeSha === facts.runtimeSha) sample ??= read(dir, 'probe')?.facts.capabilities;
  for (const c of r.cases)
    testResults.push({ id: c.id, os: run.os, client: run.clients?.[c.part] ?? run.client, build: run.build, test: `${c.part} ${c.id}${c.what ? `: ${c.what}` : ''}`, status: c.status, why: c.why ?? null, at: r.begun, seconds: (c.ms ?? 0) / 1000, command: run.command, evidence: `redacted-evidence/${run.name}/${read(dir, c.part) ? c.part : 'result'}.json` });
}
if (!sample) throw new Error(`no run was made with programs of ${facts.runtimeSha}`);
for (const f of facts.files ?? []) copyFileSync(resolve(dirname(given.facts), f.from), join(evidence, f.to));

const contract = {
  contractVersion: 2,
  repo: facts.repo,
  sourceSha: facts.runtimeSha,
  sourceTree: git('rev-parse', `${facts.runtimeSha}^{tree}`),
  previousSourceSha: facts.previousSha,
  runtimeChanged: facts.runtimeSha !== facts.previousSha,
  handoff: { branch: git('branch', '--show-current') || 'HEAD', commit: head, parent: facts.runtimeSha, runtimeFilesChanged: between(facts.previousSha, facts.runtimeSha), ...(given.bundle && { bundle: given.bundle, bundleNeeds: facts.previousSha }) },
  ...facts.contract,
  requiredTools: NEEDED,
  tools: RIGHTS,
  // The very answer: whoever takes the contract asks the program again and holds each name to it.
  capabilitiesSample: sample,
  workspaceChecks: { ...facts.workspaceChecks, troubles: Object.fromEntries(Object.entries(TROUBLE).map(([code, [what, todo]]) => [code, { what, todo }])) },
  reviewGates: PERSONS,
  cases: CASES.map((c) => ({ ...c, readOnly: READ_ONLY.has(c.id) })),
  profiles: PROFILES,
  mappingFromV1: facts.mappingFromV1,
  testResults: [...testResults, ...facts.otherResults.map((r) => ({ id: null, ...r }))],
  blockers: facts.blockers,
};
const wrong = violations(JSON.parse(readFileSync(join(here, 'cad-contract.schema.json'), 'utf8')), contract);
if (wrong.length) throw new Error(`the contract is not as its schema has it:\n${wrong.join('\n')}`);
writeFileSync(join(out, 'cad-contract.json'), `${JSON.stringify(contract, null, 2)}\n`);
copyFileSync(join(here, 'cad-contract.schema.json'), join(out, 'cad-contract.schema.json'));

// The checks as they are in the commit, with the files of the scenarios that they use.
const verify = join(out, 'verify');
const files = [...git('ls-files', '--', '.').split('\n').filter((f) => f !== 'handoff.mjs'), '../scenario/led.mjs', '../scenario/stage.mjs'];
for (const f of files) {
  const to = join(verify, 'connect', f);
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(join(here, f), to);
}
writeFileSync(join(verify, 'connect', 'ban.json'), `${JSON.stringify({ probeSha: head, runtimeSha: facts.runtimeSha, contractVersion: 2 }, null, 2)}\n`);
for (const f of ['LICENSE-MIT', 'LICENSE-APACHE']) copyFileSync(join(root, f), join(verify, f));
// What the programs are built with, as it stands in their commit.
const locks = join(out, 'lockfile');
mkdirSync(locks);
for (const f of ['apps/Cargo.lock', 'Cargo.lock', 'rust-toolchain.toml']) writeFileSync(join(locks, f.replace('/', '-')), execFileSync('git', ['show', `${facts.runtimeSha}:${f}`], { cwd: root }));
writeFileSync(join(out, 'DOC-TRUOC.md'), facts.readme.join('\n'));
if (given.bundle) execFileSync('git', ['bundle', 'create', join(out, given.bundle), `${facts.previousSha}..${git('branch', '--show-current')}`], { cwd: root, stdio: 'ignore' });

const all = readdirSync(out, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name)).sort();
const mine = [homedir(), hostname(), ...(facts.private ?? [])].filter((x) => x.length > 5);
for (const f of all) {
  if (/\.(bundle|png)$/.test(f)) continue;
  const said = readFileSync(f, 'utf8');
  // The checks are as they were committed, and their tests hold folders that were made up. Everything
  // else was written on this machine.
  const found = f.startsWith(verify + sep) ? mine.filter((x) => said.includes(x)) : leaks(said, { folders: mine });
  if (found.length) throw new Error(`${relative(out, f)} holds ${found.join(', ')}`);
}
writeFileSync(join(out, 'SHA256SUMS'), all.map((f) => `${sha256(readFileSync(f))}  ${relative(out, f).split(sep).join('/')}\n`).join(''));
const n = Object.groupBy(contract.testResults, (r) => r.status);
console.log(`${out}: ${all.length + 1} files, programs ${facts.runtimeSha}, checks ${head}, ${Object.entries(n).map(([s, l]) => `${s} ${l.length}`).join(', ')}`);
