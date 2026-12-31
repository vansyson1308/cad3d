// The way to the CAD tools that is tried: cad3d-mcp itself, or whatever a host would start in its place,
// as `review4/launcher.mjs` has read it out of a plugin or out of settings. Both give the same thing here:
// one line on which the CAD tools are, and the folder in which the projects come to lie.
//
// A way is plain data, so that a part of the work can be given to a process of its own.

import { mkdirSync } from 'node:fs';
import { dirname } from 'node:path';

import { programs } from '../connect/place.mjs';
import { Wire } from '../connect/wire.mjs';
import { Front, storeIn } from '../review4/front.mjs';

/** The programs themselves, in the folder `app`. */
export const direct = (app) => ({ kind: 'direct', name: 'nối thẳng', app });
/** What `setup` starts, which is that of a column of version 4. */
export const through = (setup, name) => ({ kind: 'front', name, app: setup.app, setup });

/** Every whole line that comes from the server of `w` from now on, as it was sent. */
function heard(w) {
  const all = [];
  let rest = '';
  w.child.stdout.on('data', (d) => {
    const lines = (rest + d).split('\n');
    rest = lines.pop();
    all.push(...lines.filter(Boolean));
  });
  return all;
}

/** Where projects lie when `way` is opened on `data`. */
export const storeOf = (way, data) => (way.kind === 'direct' ? data : storeIn(data));

/**
 * Opens `way` as the client `name` on `data`: the line with the CAD tools, how the whole ends when its
 * input is closed, and how it is ended by force. `more` are words for the command line of cad3d-mcp,
 * which only a way that names that program can take.
 */
export async function open(way, name, data, { more = [] } = {}) {
  if (way.kind === 'direct') {
    const p = programs(way.app);
    mkdirSync(data, { recursive: true });
    const w = await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(data), ...more]), { name, cwd: dirname(p.mcp) });
    return { w, heard: heard(w), store: data, close: async () => [await w.close()], kill: () => w.kill(), said: () => w.errors };
  }
  if (more.length) throw new Error('a way through a host has no command line of cad3d-mcp to add to');
  const f = await Front.open(way.setup, name, { data });
  const w = await f.line('cad_list_projects');
  return { w, heard: heard(w), store: f.store, close: () => f.close(), kill: () => f.kill(), said: () => f.lines.map((l) => l.w.errors).join('') };
}
