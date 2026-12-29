// The sides that a check holds against each other: an MCP client, and Plate Studio as a person has it
// open. Both are asked in the same words here: `see()` is one live reading for `judge.mjs`, and
// `project(id)` what that side shows of a project. Nothing that a side said is kept for later.

import { spawn } from 'node:child_process';

import { baseOf, sameSession, seenAt, seenBy } from './judge.mjs';
import { get, meta } from './workbench.mjs';

const studios = new Set();
/** Ends every Plate Studio that was started here and is still open: how many there were. */
export async function stopStudios() {
  const all = [...studios];
  for (const s of all) await s.stop();
  return all.length;
}
export const openStudios = () => studios.size;

/** A project as the page at `url` gets it, or null where that store has none of this id. */
async function projectAt(url, id) {
  const { base, why } = baseOf(url);
  if (!base) throw new Error(why);
  const r = await get(new URL(`api/docks/${encodeURIComponent(id)}`, base));
  if (r.status === 404) return null;
  if (r.status !== 200) throw new Error(`the page answers ${r.status ?? r.why} for ${id}`);
  const { name, version, contentHash, draft } = JSON.parse(r.body.toString('utf8'));
  return { name, version, contentHash, spec: draft.spec };
}

/** The page at `url`, which is asked only where it can be a workbench of this machine. */
export const pageSide = (url, name = 'Studio') => ({
  name,
  see: async () => {
    const { base } = baseOf(url);
    return base ? seenAt(name, base, await meta(base)) : { ...seenAt(name, url, null), url };
  },
  project: (id) => projectAt(url, id),
});

/** A client over its line `w`. `prefix` stands before the names of the tools, where something between has put it. */
export const clientSide = (w, prefix = '') => ({
  name: w.name,
  w,
  see: async () => seenBy(w.name, await w.call(`${prefix}cad_capabilities`)),
  call: (tool, args) => w.call(prefix + tool, args),
  project: async (id) => {
    try {
      const { name, version, contentHash, draft } = await w.call(`${prefix}cad_open`, { project: id });
      return { name, version, contentHash, spec: draft.spec };
    } catch (e) {
      if (e.refused && e.code === 'notFound') return null;
      throw e;
    }
  },
});

/** The verdict on two sides from three live readings: the one, the other, and the one again. */
export async function compare(a, b, options) {
  return sameSession(await a.see(), await b.see(), await a.see(), options);
}

/** Plate Studio of `p` on `folder`, as a person opens it, without a browser: a side that can be stopped. */
export const studio = (p, folder, options = []) =>
  new Promise((done, fail) => {
    const child = spawn(...p.start(p.studio, ['--no-open', '--data-dir', p.seen(folder), ...options]), { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    const gone = new Promise((r) => child.once('close', r));
    child.once('error', fail);
    let said = '';
    const s = { child, gone, stop: async () => (studios.delete(s), child.kill(), gone) };
    studios.add(s);
    child.stdout.setEncoding('utf8').on('data', (d) => {
      said += d;
      const url = /http:\/\/127\.0\.0\.1:\d+\//.exec(said)?.[0];
      if (url && said.includes('\n')) done(Object.assign(s, pageSide(url), { url }));
    });
    gone.then((code) => (studios.delete(s), fail(new Error(`plate-studio ended with ${code}: ${said}`))));
  });
