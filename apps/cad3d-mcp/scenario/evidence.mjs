#!/usr/bin/env node
// Holds a package to `plate-studio verify`, and a digit also to the very trace its stand was taken
// from, and says in JSON what that proves and what it does not.
//
//   node evidence.mjs PLATE_STUDIO PACKAGE.zip [TRACE.json] [--link LINK.json]
//   node evidence.mjs PLATE_STUDIO PACKAGE.zip TRACE.json --make-link
//
// Exit codes: 0 all that the package claims was held to its source; 1 something was refused; 2 the
// check itself could not be made; 3 the package names a trace and nobody gave it, or one was given that
// this kind of package cannot be held to, neither of which is a pass.
//
// The caller goes by the exit code of `plate-studio verify` and never by its words. The geometry and the
// trace are asked for in two calls, so that a trace that is refused does not read as wrong geometry.
// A trace is the file as it was exported, byte for byte: the same figures written anew are another file.
//
// A package has no signature. None of this tells who made it.

import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { basename, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';

export const CHECK = 'cad3d.evidence-check';
/** A file of its own beside a package: which trace it goes with. Neither file is changed for it. */
export const LINK = 'hsa.trace-link';
const KINDS = { 'morph-one/package': 'digit', 'lightdock/package': 'lightdock', 'cad3d-parametric/package': 'parametric' };

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** The manifest of a package, only to know what it claims. Whether that holds is for the verifier. */
function manifestOf(zip) {
  const end = zip.lastIndexOf(Buffer.from('PK\x05\x06', 'latin1'));
  if (end < 0) throw new Error('not a ZIP file');
  let at = zip.readUInt32LE(end + 16);
  for (let n = zip.readUInt16LE(end + 10); n > 0; n--) {
    const [method, size, name, extra, note, from] = [zip.readUInt16LE(at + 10), zip.readUInt32LE(at + 20), zip.readUInt16LE(at + 28), zip.readUInt16LE(at + 30), zip.readUInt16LE(at + 32), zip.readUInt32LE(at + 42)];
    if (zip.toString('utf8', at + 46, at + 46 + name) === 'manifest.json') {
      const start = from + 30 + zip.readUInt16LE(from + 26) + zip.readUInt16LE(from + 28);
      const body = zip.subarray(start, start + size);
      return JSON.parse((method === 0 ? body : inflateRawSync(body, { maxOutputLength: 1 << 24 })).toString('utf8'));
    }
    at += 46 + name + extra + note;
  }
  throw new Error('no manifest.json in it');
}

/** What a package says it is: its kind, project and revision, and the sample its digit stands as. */
export function claims(zip) {
  const m = manifestOf(zip);
  const kind = KINDS[m.format] ?? 'plate';
  const of = kind === 'digit' ? (m.stand?.of ?? null) : null;
  return { kind, project: m.project, revision: kind === 'plate' ? m.revision?.id : m.revision, sample: of?.sample ?? null, digit: of?.digit ?? null, traceSha256: of?.sha256 ?? null };
}

/** The link between a digit's package and the trace it was taken from. */
export function linkOf(zip, trace) {
  const c = claims(zip);
  const { schema, version } = JSON.parse(trace.toString('utf8'));
  return {
    schema: LINK, version: 1,
    kind: c.kind, project: c.project, revision: c.revision, sample: c.sample,
    package: { sha256: sha256(zip), bytes: zip.length },
    trace: { schema, version, sha256: sha256(trace), bytes: trace.length },
  };
}

/** Where a link and the two files do not agree. */
function against(link, zip, trace, claimed) {
  if (link?.schema !== LINK || link.version !== 1) return ['link.schema'];
  const due = {
    'link.kind': [link.kind, claimed.kind], 'link.project': [link.project, claimed.project], 'link.revision': [link.revision, claimed.revision], 'link.sample': [link.sample, claimed.sample],
    'link.package.sha256': [link.package?.sha256, sha256(zip)],
    ...(trace && { 'link.trace.sha256': [link.trace?.sha256, sha256(trace)] }),
  };
  return Object.entries(due).filter(([, [is, want]]) => is !== want).map(([field]) => field);
}

/** One call of the verifier. No shell: a name with blanks or accents is one argument. */
function call(program, args) {
  return new Promise((done, fail) => {
    execFile(program, args, { encoding: 'utf8', timeout: 60000, windowsHide: true, maxBuffer: 1 << 24 }, (error, stdout, stderr) => {
      // No exit code: it could not be started, or was ended. That is no answer about the package.
      if (error && typeof error.code !== 'number') fail(new Error(`${basename(program)} gave no answer: ${error.code ?? error.signal ?? error.message}`));
      else done({ argv: [basename(program), ...args], exitCode: error ? error.code : 0, stdout, stderr });
    });
  });
}

/**
 * What can be said of the package `file`, given the original `trace` of a digit and the `link` between
 * them, if there are any. `traceVerified` is null where no trace was held against it.
 */
export async function evidence(program, file, { trace = null, link = null } = {}) {
  const zip = await readFile(file);
  const given = trace && (await readFile(trace));
  let claimed = null;
  try { claimed = claims(zip); } catch { /* The verifier says what is wrong with it. */ }
  const calls = [await call(program, ['verify', file])];
  const geometryVerified = calls[0].exitCode === 0;
  const wrongLink = link ? against(link, zip, given, claimed ?? {}) : [];

  let traceVerified = null;
  let traceState;
  if (!geometryVerified) traceState = 'not-checked';
  else if (claimed?.kind !== 'digit') traceState = 'not-supported';
  else if (!given) traceState = claimed.traceSha256 === null ? 'none-named' : 'missing';
  else {
    calls.push(await call(program, ['verify', file, trace]));
    traceVerified = calls[1].exitCode === 0;
    traceState = traceVerified ? 'verified' : 'refused';
  }
  const refused = !geometryVerified || traceVerified === false || wrongLink.length > 0;
  // A trace that nobody could hold against anything is as open as one that is not there.
  const open = traceState === 'missing' || (given && traceVerified === null);
  const verdict = refused ? 'FAIL' : open ? 'INCOMPLETE' : 'PASS';
  return {
    schema: CHECK, version: 1,
    verdict,
    geometryVerified,
    traceVerified,
    traceState,
    linkVerified: link ? wrongLink.length === 0 : null,
    ...(wrongLink.length > 0 && { linkDiffers: wrongLink }),
    // Neither the verifier nor this looks at them, whatever the verdict.
    notChecked: ['mechanism', 'observed-faces', 'author'],
    package: { file: basename(file), bytes: zip.length, sha256: sha256(zip), claims: claimed },
    trace: given && { file: basename(trace), bytes: given.length, sha256: sha256(given) },
    calls,
  };
}

export const EXIT = { PASS: 0, FAIL: 1, INCOMPLETE: 3 };

async function main(argv) {
  const make = argv.includes('--make-link');
  const at = argv.indexOf('--link');
  const linkFile = at < 0 ? null : argv[at + 1];
  const [program, file, trace, ...more] = argv.filter((a, k) => a !== '--make-link' && (at < 0 || (k !== at && k !== at + 1)));
  if (!program || !file || more.length || (at >= 0 && !linkFile) || (make && !trace)) throw new Error('usage: node evidence.mjs PLATE_STUDIO PACKAGE.zip [TRACE.json] [--link LINK.json | --make-link]');
  if (make) {
    // A link is only made of what was found to hold.
    const found = await evidence(resolve(program), file, { trace });
    if (found.traceVerified !== true) throw new Error(`no link is made: the trace is ${found.traceState}`);
    console.log(JSON.stringify(linkOf(await readFile(file), await readFile(trace)), null, 2));
    return 0;
  }
  const link = linkFile && JSON.parse(await readFile(linkFile, 'utf8'));
  const found = await evidence(resolve(program), file, { trace, link });
  console.log(JSON.stringify(found, null, 2));
  return EXIT[found.verdict];
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = await main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 2;
  }
}
