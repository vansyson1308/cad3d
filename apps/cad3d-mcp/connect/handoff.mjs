// Puts together what is handed to Mạch Lab, `connect-handoff/v1`: the contract, its schema, these
// checks, the evidence and the sums of all of it. Nothing of it goes into a commit, for it speaks of
// one.
//
//   node handoff.mjs --facts FACTS.json --out FOLDER [--bundle]
//
// FACTS.json holds what cannot be worked out here: the sums that were measured and where, the runs
// whose results lie in which folder, what was tried elsewhere, and what is still missing. Its commit
// of the programs is held against this repository: a file of the programs that differs is named, and
// `runtimeChanged` is what comes of it. --bundle adds the commits since then as a git bundle.

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { homedir, hostname } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { leaks } from './redact.mjs';
import { NEEDED, PERSONS, RIGHTS } from './rights.mjs';
import { violations } from './schema.mjs';
import { sha256 } from './store.mjs';
import { TROUBLE } from './trouble.mjs';

const text = { type: 'string' };
const { values: given } = parseArgs({ options: { facts: text, out: text, bundle: { type: 'boolean' } } });
if (!given.facts || !given.out) {
  console.error('node handoff.mjs --facts FACTS.json --out FOLDER [--bundle]');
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
const changed = execFileSync('git', ['diff', '--name-only', facts.pinnedSha, 'HEAD', '--', ...RUNTIME], { cwd: root, encoding: 'utf8' }).split('\n').filter((f) => f && !f.startsWith('apps/plate-studio/web/tests/'));
if (git('status', '--porcelain')) throw new Error('there are changes that are not committed: the handover would name a commit without them');
const head = git('rev-parse', 'HEAD');
const sourceSha = changed.length ? head : facts.pinnedSha;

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
  for (const suite of ['probe', 'two-clients', 'trace']) {
    const r = read(dir, suite);
    if (!r) continue;
    if (suite === 'probe') sample ??= { build: run.build, ...r.facts };
    for (const c of r.checks)
      testResults.push({ os: run.os, client: run.client[suite] ?? run.client, build: run.build, test: `${suite} ${c.id}: ${c.what}`, status: c.status, why: c.why ?? (c.trouble ? `${c.trouble.code}: ${c.trouble.why ?? c.trouble.what}` : null), at: r.begun, seconds: c.ms / 1000, command: run.command, evidence: `redacted-evidence/${run.name}/${suite}.json` });
  }
}
for (const f of facts.files ?? []) copyFileSync(resolve(dirname(given.facts), f.from), join(evidence, f.to));

const contract = {
  contractVersion: 1,
  repo: facts.repo,
  sourceSha,
  sourceTree: git('rev-parse', `${sourceSha}^{tree}`),
  runtimeChanged: sourceSha !== facts.pinnedSha,
  handoff: { branch: git('branch', '--show-current') || 'HEAD', commit: head, parent: facts.pinnedSha, runtimeFilesChanged: changed, ...(given.bundle && { bundle: 'cad-connect-01.bundle' }) },
  ...facts.contract,
  requiredTools: NEEDED,
  tools: RIGHTS,
  capabilitiesSample: sample,
  workspaceChecks: { ...facts.workspaceChecks, troubles: Object.fromEntries(Object.entries(TROUBLE).map(([code, [what, todo]]) => [code, { what, todo }])) },
  reviewGates: PERSONS,
  testResults: [...testResults, ...facts.otherResults],
  blockers: facts.blockers,
};
const wrong = violations(JSON.parse(readFileSync(join(here, 'cad-contract.schema.json'), 'utf8')), contract);
if (wrong.length) throw new Error(`the contract is not as its schema has it:\n${wrong.join('\n')}`);
writeFileSync(join(out, 'cad-contract.json'), `${JSON.stringify(contract, null, 2)}\n`);
copyFileSync(join(here, 'cad-contract.schema.json'), join(out, 'cad-contract.schema.json'));

// The checks as they are in the commit, with the one file of the scenarios that they use.
const verify = join(out, 'verify');
const files = [...git('ls-files', '--', '.').split('\n').filter((f) => f !== 'handoff.mjs'), '../scenario/led.mjs'];
for (const f of files) {
  const to = join(verify, 'connect', f);
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(join(here, f), to);
}
for (const f of ['LICENSE-MIT', 'LICENSE-APACHE']) copyFileSync(join(root, f), join(verify, f));
writeFileSync(join(out, 'DOC-TRUOC.md'), facts.readme.join('\n'));
if (given.bundle) execFileSync('git', ['bundle', 'create', join(out, 'cad-connect-01.bundle'), `${facts.pinnedSha}..${git('branch', '--show-current')}`], { cwd: root, stdio: 'ignore' });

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
console.log(`${out}: ${all.length + 1} files, source ${sourceSha}, ${Object.entries(n).map(([s, l]) => `${s} ${l.length}`).join(', ')}`);
