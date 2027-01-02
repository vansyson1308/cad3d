// Whether two sides work in one store, judged from what each of them says while both are open.
//
// `workspace.id` is made from the path of the folder. It is one and the same for two folders that are
// found under one path by programs which see the disk differently: Windows gives an application from
// its Store a private copy of AppData, and two such copies have the same path, the same id and other
// projects. An address is used again by the next workbench once the one before has closed. So neither
// proves anything alone. What does is the code of the run, `workbench.run`: the process that holds the
// lock of a store draws it at random when it opens the store, and everybody who works through that
// process is told the same one.
//
// A verdict holds for the moment it was made in. It is never kept and used again: after a workbench has
// been opened anew both sides are read anew, and the project is opened anew and compared.

import { trouble } from './trouble.mjs';

export const SAME = 'SAME';
export const MISMATCH = 'MISMATCH';
export const UNKNOWN = 'UNKNOWN';

/**
 * The base address of the workbench in `url`, written one way: `{ base }`, or `{ base: null, why }`
 * where it can be no workbench of this machine. Path, query and fragment say what is shown and not
 * who serves it, and are dropped. Nothing is asked of any address here.
 */
export function baseOf(url) {
  const none = (why) => ({ base: null, why });
  let u;
  try {
    u = new URL(url);
  } catch {
    return none('không phải một địa chỉ');
  }
  if (u.protocol !== 'http:') return none(`bàn làm việc không dùng ${u.protocol}`);
  if (u.username || u.password) return none('địa chỉ có kèm tên người dùng');
  if (u.hostname === '[::1]') return none('bàn làm việc chỉ nghe IPv4, không nghe [::1]');
  // The workbench takes both names, and listens on the one address.
  if (!['127.0.0.1', 'localhost'].includes(u.hostname)) return none('địa chỉ không ở trên máy này');
  if (!u.port) return none('địa chỉ không nêu cổng');
  return { base: `http://127.0.0.1:${u.port}/` };
}

const text = (v) => (typeof v === 'string' && v !== '' ? v : null);

/** What is needed of an answer of `cad_capabilities`. A build of round 11 or before has no `run`. */
export const seenBy = (name, c) => ({
  name,
  id: text(c.workspace?.id),
  folder: text(c.workspace?.folder ?? c.dataFolder),
  url: text(c.workbench?.url),
  run: text(c.workbench?.run),
  serves: c.workbench?.servedByThisProcess === true,
  app: c.workbench?.app ?? null,
  kernel: c.kernel?.source ?? null,
});

/**
 * The answer of `cad_capabilities` in what somebody copied out of a conversation: as it is, inside the
 * whole answer of the tool, with words or a fence around it. Null where there is none.
 */
export function answerIn(said) {
  const open = (v) => {
    if (typeof v === 'string') {
      try {
        return open(JSON.parse(v));
      } catch {
        return null;
      }
    }
    if (!v || typeof v !== 'object') return null;
    if (v.workbench && v.workspace) return v;
    return open(v.structuredContent ?? v.result ?? v.content?.find?.((x) => x.type === 'text')?.text);
  };
  return open(said.slice(said.indexOf('{'), said.lastIndexOf('}') + 1));
}

/** The same of the page at `url`, from its `GET api/meta`: nothing is open where no workbench answered. Whose process it is, a page does not say. */
export const seenAt = (name, url, meta) => {
  const m = meta?.program === 'plate-studio' ? meta : null;
  return { name, id: text(m?.place), folder: text(m?.dataFolder), url: m ? url : null, run: text(m?.run), serves: null, app: null, kernel: m?.kernel?.source ?? null };
};

/**
 * `a`, `b` and `again` are three readings, each live, in this order: the one side, the other, and the
 * one side once more. `expected` is the id of the store that both are configured for, where it is known.
 * `{ state, how, code, told }`, with what it is and what to do beside it wherever it is not `SAME`.
 *
 * `SAME` needs one run, one address and one id. `MISMATCH` needs two sides that were open at the same
 * moment and yet are two. All else is `UNKNOWN`, which is no verdict: a draft made for the purpose
 * decides it, see `draft.mjs`.
 */
export function sameSession(a, b, again, { expected = null } = {}) {
  const at = [a, b, again].map((s) => (s?.url ? baseOf(s.url) : { base: null }));
  const told = { sides: [a.name, b.name], ids: [a.id, b.id], runs: [a.run, b.run], addresses: at.slice(0, 2).map((x) => x.base), serves: [a.serves, b.serves], ...(expected && { expected }) };
  const say = (state, code, why, how = null) => ({ state, how, ...(code ? trouble(code, why) : { code: null }), told });
  const shut = [a, b].find((s) => !s.url);
  if (shut) return say(UNKNOWN, 'PAGE_CLOSED', `${shut.name} chưa mở kho`);
  const odd = at.findIndex((x, k) => k < 2 && !x.base);
  if (odd >= 0) return say(UNKNOWN, 'ADDRESS_ODD', `${told.sides[odd]}: ${at[odd].why}`);
  if (!again?.url || again.run !== a.run || at[2].base !== at[0].base || again.id !== a.id) return say(UNKNOWN, 'SESSION_CHANGED', `${a.name} không còn như lần đọc đầu`);
  const [ids, addresses] = [a.id !== null && a.id === b.id, at[0].base === at[1].base];
  const two = (how) => say(MISMATCH, ids ? 'STORE_TWIN' : 'STORE_OTHER', undefined, how);
  if (a.run && b.run) {
    if (a.run !== b.run) return two('run');
    if (!ids || !addresses || (a.serves && b.serves)) return say(UNKNOWN, 'EVIDENCE_ODDS', 'cùng mã phiên mà mã kho, địa chỉ hay bên phục vụ không khớp nhau');
    if (expected && a.id !== expected) return say(UNKNOWN, 'STORE_UNEXPECTED', `mã kho ${a.id}, cấu hình chờ ${expected}`);
    return say(SAME, null, undefined, 'run');
  }
  // One side is of round 11 or before. Two processes cannot listen at one port, nor hold one lock.
  if (!addresses) return two('ports');
  return say(UNKNOWN, ids ? 'RUN_MISSING' : 'EVIDENCE_ODDS', `${[a, b].filter((s) => !s.run).map((s) => s.name).join(' và ')} không nêu mã phiên`);
}

/** Whether a side is where its configuration says. `real` is the folder with every link followed. */
export function rightFolder(seen, folder, real = folder) {
  const plain = (p) => (process.platform === 'win32' ? p.replace(/^\\\\\?\\/, '').replaceAll('/', '\\').toLowerCase() : p);
  return [folder, real].some((f) => plain(f) === plain(seen.folder ?? ''));
}
