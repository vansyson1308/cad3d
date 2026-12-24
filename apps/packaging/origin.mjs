// Where a build came from, as far as its checkout, its lock file, the build itself and the runner
// tell: read from them, and left out where they do not say it.

import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** The packages of a Cargo.lock that come from elsewhere: where from, and the SHA-256 cargo holds
 *  each download to. */
export function locked(text) {
  return text.split('[[package]]').slice(1).map((block) => {
    const said = (key) => new RegExp(`^${key} = "(.*)"$`, 'm').exec(block)?.[1] ?? null;
    return { name: said('name'), version: said('version'), source: said('source'), checksum: said('checksum') };
  }).filter((p) => p.source !== null);
}

/** Names and versions out of what `cargo tree --prefix none --format {p}` prints. */
const named = (tree) => new Set([...tree.matchAll(/^(\S+) v(\S+)/gm)].map((m) => `${m[1]} ${m[2]}`));

/** What of `packages`, as [`locked`] gives them, the build takes: whose code goes into the programs
 *  (`linked`), and what only runs while they are built. Each tree is one of `cargo tree`. */
export function inUse(packages, linked, all) {
  const [into, any] = [named(linked), named(all)];
  return packages.filter((p) => any.has(`${p.name} ${p.version}`)).map((p) => ({ ...p, use: into.has(`${p.name} ${p.version}`) ? 'linked' : 'whileBuilding' }));
}

/** The flags rustc was given for the program `name`, as cargo wrote them down beside what it built.
 *  Asked for later, the environment may be another. Null where cargo keeps no such note. */
export function flags(release, name) {
  const notes = join(release, '.fingerprint');
  if (!existsSync(notes)) return null;
  const last = readdirSync(notes).map((d) => join(notes, d, `bin-${name}.json`)).filter((f) => existsSync(f))
    .sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
  return last ? JSON.parse(readFileSync(last, 'utf8')).rustflags ?? null : null;
}

/** What Cargo.toml sets of the release profile, by section; for the rest cargo's own values hold. */
export function profile(text) {
  const sections = text.replaceAll('\r\n', '\n').split(/^(?=\[)/m).map((s) => s.split('\n').map((l) => l.replace(/#.*/, '').trim()).filter(Boolean));
  return Object.fromEntries(sections.filter(([head]) => /^\[profile\.release[.\]]/.test(head ?? '')).map(([head, ...lines]) => [head.slice(1, -1), lines]));
}

/** One text file of the checkout, by its SHA-256 as the repository holds it, or null where there is
 *  none: git on Windows may end the lines of a checkout in its own way. */
export function file(checkout, path) {
  const at = join(checkout, ...path.split('/'));
  return existsSync(at) ? { path, sha256: sha256(readFileSync(at, 'utf8').replaceAll('\r\n', '\n')) } : null;
}

/** The run of GitHub Actions this is part of, or null. `commit` is the one whose workflow and tools
 *  were used, which is not the one that was built where the two are checked out apart. */
export function run(env) {
  if (!env.GITHUB_RUN_ID) return null;
  const all = {
    repository: env.GITHUB_REPOSITORY, workflow: env.GITHUB_WORKFLOW, job: env.GITHUB_JOB, id: env.GITHUB_RUN_ID, attempt: env.GITHUB_RUN_ATTEMPT,
    ref: env.GITHUB_REF, commit: env.GITHUB_SHA, event: env.GITHUB_EVENT_NAME,
    page: env.GITHUB_SERVER_URL && env.GITHUB_REPOSITORY ? `${env.GITHUB_SERVER_URL}/${env.GITHUB_REPOSITORY}/actions/runs/${env.GITHUB_RUN_ID}` : undefined,
    image: env.ImageOS || env.ImageVersion ? { name: env.ImageOS, version: env.ImageVersion } : undefined,
  };
  return Object.fromEntries(Object.entries(all).filter(([, v]) => v !== undefined && v !== ''));
}
