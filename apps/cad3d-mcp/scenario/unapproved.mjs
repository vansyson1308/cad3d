// What a plate that no person approved may do: be looked at, and nothing more. Every way in there is
// to a saved revision or to a package is tried on it, through the tools and as the page asks. It says
// which let it through, and fails if one did.
//
//   node scenario/unapproved.mjs [--programs FOLDER]
//
// It ran on the build of 51fcfc2 (round 6) before there was an approval, and failed there: see
// docs/round7-contract.json.

import { existsSync } from 'node:fs';
import { cp, mkdtemp, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Client, server as built } from './client.mjs';

const at = process.argv.indexOf('--programs');
const exe = process.platform === 'win32' ? '.exe' : '';
const server = at > 0 ? join(process.argv[at + 1], `cad3d-mcp${exe}`) : built;
const dir = await mkdtemp(join(tmpdir(), 'cad3d-unapproved-'));
const data = join(dir, 'data');
/** The figures of a plate with one left out, `a.pitchY`: the program puts its own there. */
const GIVEN = {
  'plate.width': 140, 'plate.height': 90, 'plate.thickness': 6,
  'a.pitchX': 100, 'a.diameter': 6, 'a.centerX': 0, 'a.centerY': 0,
  'b.pitchX': 64, 'b.pitchY': 36, 'b.diameter': 4, 'b.centerX': 5, 'b.centerY': 3,
};

const rows = [];
const CODES = ['approval_required', 'stale_approval'];
/** Tries `act`, which gives what it left behind, or throws the refusal. */
async function attempt(way, act) {
  let row;
  try {
    row = { way, through: true, left: await act() };
  } catch (e) {
    if (!e.code) throw e;
    row = { way, through: false, code: e.code };
  }
  rows.push(row);
  console.log(`${row.through ? 'LET THROUGH' : 'refused    '}  ${way}: ${row.through ? row.left : row.code}`);
  return row.through;
}
const packages = async () => {
  const folders = ['data', 'moved'].map((f) => join(dir, f, 'exports')).filter(existsSync);
  return (await Promise.all(folders.map((f) => readdir(f)))).flat().filter((f) => f.endsWith('.zip'));
};

let one = await Client.open(server, ['--data-dir', data], 'unapproved');
try {
  let url = (await one.call('cad_capabilities')).workbench.url;
  /** Asks as the page does. */
  const page = async (method, path, body) => {
    const r = await fetch(`${url}api/${path}`, { method, headers: { 'Content-Type': 'application/json', Origin: url.slice(0, -1) }, body: body && JSON.stringify(body) });
    if (r.headers.get('content-type') === 'application/zip') return { file: decodeURIComponent(r.headers.get('x-package-file') ?? 'a download') };
    const said = await r.json();
    if (!r.ok) throw Object.assign(new Error(said.error.message), said.error);
    return said;
  };

  const made = await one.call('cad_create_plate', { name: 'Chưa ai duyệt', set: GIVEN });
  const id = made.project;
  console.log(`left out: ${JSON.stringify(made.startingValues)}`);
  const seen = await one.call('cad_preview', { project: id, views: ['top'] });
  if (seen.images.length !== 1) throw new Error('a draft can always be looked at');

  await attempt('cad_save_revision', async () => {
    const s = await one.call('cad_save_revision', { project: id, version: made.version, contentHash: made.contentHash, name: 'Bản đầu' });
    return `${s.revision} is saved`;
  });
  const other = (await page('POST', 'projects', { kind: 'blank', name: 'Từ trang' })).id;
  await attempt('the page: save a revision', async () => {
    const s = await page('GET', `projects/${other}`);
    const e = await page('POST', 'evaluate', { requestId: 1, spec: s.project.draft.spec, locks: s.project.draft.locks, baseline: null });
    const kept = await page('POST', `projects/${other}/revisions`, { version: s.version, draft: s.project.draft, history: s.history, name: 'Bản đầu', contentHash: e.evaluation.contentHash });
    return `${kept.project.revisions[0].id} is saved`;
  });

  // A project of before, whose revisions nobody approved: the sample stands for one, and is
  // brought in as the file of a project, which must bring no approval with it.
  const sample = await page('POST', 'projects', { kind: 'sample', name: 'Có mốc sẵn' });
  const brought = await page('POST', 'projects/import', sample.project);
  const old = brought.id;
  const r = (await one.call('cad_open', { project: old })).revisions[0];
  await attempt('cad_export_verified', async () => (await one.call('cad_export_verified', { project: old, revision: r.id, contentHash: r.contentHash })).artifact.file.replace(dir, ''));
  await attempt('cad_export_verified, once more', async () => {
    const again = await one.call('cad_export_verified', { project: old, revision: r.id, contentHash: r.contentHash });
    return again.artifact.file.replace(dir, '');
  });
  await attempt('the page: export', async () => {
    const s = await page('GET', `projects/${old}`);
    return (await page('POST', `projects/${old}/export`, { version: s.version, revision: r.id, contentHash: r.contentHash })).file.replace(dir, '');
  });
  const twin = (await page('POST', `projects/${old}/duplicate`, {})).id;
  await attempt('the page: export from a copy', async () => {
    const s = await page('GET', `projects/${twin}`);
    return (await page('POST', `projects/${twin}/export`, { version: s.version, revision: r.id, contentHash: r.contentHash })).file.replace(dir, '');
  });

  // The folder is copied elsewhere, and opened by programs that have not seen it.
  await one.end();
  const moved = join(dir, 'moved');
  await cp(data, moved, { recursive: true });
  one = await Client.open(server, ['--data-dir', moved], 'unapproved');
  url = (await one.call('cad_capabilities')).workbench.url;
  await attempt('after a move: cad_export_verified', async () => (await one.call('cad_export_verified', { project: old, revision: r.id, contentHash: r.contentHash })).artifact.file.replace(dir, ''));

  const through = rows.filter((x) => x.through);
  const wrong = rows.filter((x) => !x.through && !CODES.includes(x.code));
  const files = await packages();
  console.log(`\n${through.length} of ${rows.length} ways let it through; ${files.length} packages written`);
  for (const x of wrong) console.log(`${x.way} was refused for another reason: ${x.code}`);
  if (through.length || wrong.length || files.length) process.exitCode = 1;
} finally {
  await one.end().catch(() => {});
  await rm(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
}
