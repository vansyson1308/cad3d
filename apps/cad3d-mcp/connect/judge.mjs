// Whether two sides work in one store, judged from what `cad_capabilities` told each of them.
//
// `workspace.id` is made from the path of the folder, so that a page and a client can be compared by
// eye. It is one and the same for two folders that are found under the same path by programs which
// see the disk differently: Windows gives an application from its Store a private copy of AppData, and
// two such copies have the same path, the same id and other projects. One thing cannot be the same
// there: a store is served by one process at a time, so two sides that are open at the same moment and
// work in one store name the same address, and at most one of them serves it.

import { trouble } from './trouble.mjs';

/** What is needed of an answer of `cad_capabilities`. */
export const seenBy = (name, c) => ({
  name,
  id: c.workspace?.id ?? null,
  folder: c.workspace?.folder ?? c.dataFolder ?? null,
  url: c.workbench?.url ?? null,
  serves: c.workbench?.servedByThisProcess === true,
  app: c.workbench?.app ?? null,
  kernel: c.kernel?.source ?? null,
});

/**
 * `a` and `b` are what `seenBy` took from two sides that were both open while both were asked, the
 * later one asked last. `{ same, code, … }`: `same` is true only where one address proves it, and null
 * where a side has nothing open, so that nothing can be said.
 */
export function sameStore(a, b) {
  const told = { ids: [a.id, b.id], urls: [a.url, b.url], serves: [a.serves, b.serves] };
  if (!a.url || !b.url) return { same: null, ...trouble('PAGE_CLOSED', `${a.url ? b.name : a.name} chưa mở kho`), told };
  if (a.id !== b.id) return { same: false, ...trouble('STORE_OTHER'), told };
  if (a.url !== b.url || (a.serves && b.serves)) return { same: false, ...trouble('STORE_TWIN'), told };
  return { same: true, code: null, told };
}

/** Whether a side is where its configuration says. `real` is the folder with every link followed. */
export function rightFolder(seen, folder, real = folder) {
  const plain = (p) => (process.platform === 'win32' ? p.replace(/^\\\\\?\\/, '').replaceAll('/', '\\').toLowerCase() : p);
  return [folder, real].some((f) => plain(f) === plain(seen.folder ?? ''));
}
