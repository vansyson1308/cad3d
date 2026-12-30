// What a host has to be given in the profile hsa.agent-view.v1, worked out from what the server itself has
// said and from the table in `agent-view/`, and what is wrong with an answer that is not that. It is written
// from the contract alone. No line of the layer that is judged by it is used here or was copied, and
// nothing of the layer's is taken for true: where the table and the layer part, the layer is told of.

import { readFileSync } from 'node:fs';

import { edited, leaves, spanAt, spansOf } from './spans.mjs';

export const CONTRACT = JSON.parse(readFileSync(new URL('./agent-view/hsa.agent-view.v1.json', import.meta.url), 'utf8'));
const ANY_PATH = new RegExp(CONTRACT.anyPath, 'u');
const { open: OPEN, diagnostic: DIAGNOSTIC } = CONTRACT.texts;

const escaped = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const forward = (p) => p.replaceAll('\\', '/');
/** The four ways of the contract that a place is written in. */
const spellings = (p) => [...new Set([p, forward(p), p.replaceAll('\\', '\\\\'), encodeURI(forward(p))])];

/** `places`: `{ exports: […], workspace: […], app: […] }`, each a list of folders written in full. */
export function placed(text, places) {
  const all = CONTRACT.places.flatMap(({ name, label }) => (places[name] ?? []).flatMap((p) => spellings(p).map((s) => [s, label])));
  all.sort((a, b) => b[0].length - a[0].length);
  let t = text;
  for (const [s, label] of all) t = t.replace(new RegExp(`${escaped(s)}(?!${CONTRACT.boundaryOfAPlace})`, 'gu'), () => label);
  return t;
}

const labelOf = (name) => CONTRACT.places.find((p) => p.name === name).label;
const DO = {
  label: (v, row) => labelOf(row.place),
  exported: (v, row) => `${labelOf(row.place)}/${v.split(/[\\/]/).at(-1)}`,
  open: () => OPEN,
  places: (v, row, places) => placed(v, places),
  diagnostic: (v, row, places) => {
    const t = placed(v, places);
    return ANY_PATH.test(t) ? DIAGNOSTIC : t;
  },
  advice: (v, row) => (v.includes('workspace.folder') ? CONTRACT.texts[row.text] : v),
};
const into = (v, row, places) => {
  if (typeof v === 'string') return DO[row.transform](v, row, places);
  if (Array.isArray(v)) return v.map((x) => into(x, row, places));
  return v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, into(x, row, places)])) : v;
};

const speaksOf = (row, tool) => row.tools.some((t) => t === '*' || t === tool || (t.endsWith('*') && tool.startsWith(t.slice(0, -1))));
const rowsFor = (tool, channel, code = null) => CONTRACT.rows.filter((r) => r.channel === channel && speaksOf(r, tool) && (!r.codes || r.codes.includes(code)));

const parsed = (text) => {
  try {
    return spansOf(text);
  } catch {
    return null;
  }
};
const at = (o, pointer) => pointer.split('/').slice(1).reduce((x, k) => x?.[k], o);
function put(o, pointer, v) {
  const keys = pointer.split('/').slice(1);
  const last = keys.pop();
  keys.reduce((x, k) => x[k], o)[last] = v;
}

/** The rows that speak of `text`, one block of an answer, as edits of its bytes. */
function editsOf(text, tool, isError, places) {
  const tree = parsed(text);
  if (tree?.kind !== 'group') {
    // Words, and no JSON.
    if (!isError) return [];
    return rowsFor(tool, 'errorText').map((r) => ({ row: r, from: 0, to: text.length, by: into(text, r, places) }));
  }
  const code = isError ? spanAt(tree, '/error/code')?.value ?? null : null;
  return rowsFor(tool, isError ? 'error' : 'result', code).flatMap((row) => {
    const s = spanAt(tree, row.pointer);
    return s?.kind === 'string' ? [{ row, from: s.from, to: s.to, by: JSON.stringify(into(s.value, row, places)) }] : [];
  });
}

/** The message of the protocol that a host is to be given for `raw`, one with `result` or `error`. */
export function expected({ tool, raw, places }) {
  const m = structuredClone(raw);
  if (m.error) {
    for (const row of rowsFor(tool, 'rpcError')) {
      const v = at(m.error, row.pointer);
      if (v !== undefined) put(m.error, row.pointer, into(v, row, places));
    }
    return m;
  }
  const r = m.result;
  if (r.structuredContent) for (const row of rowsFor(tool, 'result')) if (typeof at(r.structuredContent, row.pointer) === 'string') put(r.structuredContent, row.pointer, into(at(r.structuredContent, row.pointer), row, places));
  for (const c of r.content ?? []) if (c.type === 'text') c.text = edited(c.text, editsOf(c.text, tool, r.isError === true, places));
  return m;
}

/** As `expected`, for a message that nobody has asked for. */
export function expectedNote({ raw, places }) {
  const m = structuredClone(raw);
  for (const row of CONTRACT.rows.filter((x) => x.channel === 'notification')) {
    const v = m.params && at(m.params, row.pointer);
    if (v !== undefined && v !== null) put(m.params, row.pointer, into(v, row, places));
  }
  return m;
}

const kindOf = (v) => (v === null ? 'null' : Array.isArray(v) ? 'list' : typeof v === 'object' ? 'group' : typeof v);
const short = (v) => {
  const s = typeof v === 'string' ? v : JSON.stringify(v) ?? 'nothing';
  return s.length > 160 ? `${s.slice(0, 160)}…` : s;
};
const varies = (tool, at) => /\/(?:milliseconds|tookMs)$/.test(at) || (tool === 'cad_capabilities' && at.endsWith('/workbench/servedByThisProcess'));
const holds = (text, places) => Object.values(places).flat().some((p) => spellings(p).some((s) => text.includes(s)));

/** Every place where `got` is not `want`; `raw` is what the server said there, and tells one fault from another. */
function* apart(want, got, raw, ctx, at = '') {
  if (varies(ctx.tool, at)) {
    if (kindOf(want) !== kindOf(got)) yield { code: 'TYPE', at, want: kindOf(want), got: kindOf(got) };
    return;
  }
  if (got === undefined) return void (yield { code: 'FIELD_MISSING', at, want: short(want), got: null });
  if (kindOf(want) !== kindOf(got)) return void (yield { code: 'TYPE', at, want: kindOf(want), got: kindOf(got) });
  if (kindOf(want) === 'list') {
    if (want.length !== got.length) yield { code: 'LENGTH', at, want: String(want.length), got: String(got.length) };
    for (let k = 0; k < Math.min(want.length, got.length); k += 1) yield* apart(want[k], got[k], raw?.[k], ctx, `${at}/${k}`);
  } else if (kindOf(want) === 'group') {
    for (const k of Object.keys(want)) yield* apart(want[k], got[k], raw?.[k], ctx, `${at}/${k}`);
    for (const k of Object.keys(got)) if (!Object.hasOwn(want, k)) yield { code: 'FIELD_ADDED', at: `${at}/${k}`, want: null, got: short(got[k]) };
  } else if (want !== got) yield differs(want, got, raw, ctx, at);
}

/** One string, number or word that is not the one it has to be. */
function differs(want, got, raw, ctx, at) {
  const say = { at, want: short(want), got: short(got) };
  if (ctx.picture) return { code: 'PICTURE', at, want: `${want.length} characters`, got: `${got.length} characters` };
  if (typeof got === 'string' && holds(got, ctx.places) && !holds(want, ctx.places)) return { code: 'PATH_LEFT', ...say };
  if (want === raw && typeof want === 'string') return { code: /<(?:workspace|exports|app)>/.test(got) || Object.values(CONTRACT.texts).includes(got) ? 'OVER_MASKED' : 'CHANGED', ...say };
  return { code: want === raw ? 'CHANGED' : 'WRONG_LABEL', ...say };
}

/** Two texts of one answer: by their fields first, and then by every byte. */
function* texts(want, got, raw, ctx, at) {
  const [w, g, r] = [want, got, raw].map(parsed);
  if (!w || w.kind !== 'group' || !g) {
    if (want !== got) yield differs(want, got, raw, ctx, at);
    return;
  }
  const values = [want, got, raw].map((t) => JSON.parse(t));
  const found = [...apart(...values, ctx, at)];
  yield* found;
  if (found.length) return;
  // The same to a program. What varies from call to call is set alike, and the rest is held to the byte.
  const still = (text, tree) => edited(text, [...leaves(tree)].filter((x) => varies(ctx.tool, x.at)).map((x) => ({ from: x.from, to: x.to, by: '0' })));
  const [a, b] = [still(want, w), still(got, g)];
  if (a === b) return;
  const of = (text, tree) => new Map([...leaves(tree)].map((x) => [x.at, text.slice(x.from, x.to)]));
  const [x, y] = [of(want, w), of(got, g)];
  const where = [...x.keys()].find((k) => x.get(k) !== y.get(k) && !varies(ctx.tool, k));
  yield { code: 'RESPELLED', at: `${at}${where ?? ''}`, want: short(where ? x.get(where) : a), got: short(where ? y.get(where) : b) };
}

/** What a layer may put beside an answer, and nothing else. */
function* beside(want, got, at) {
  const [w, g] = [want ?? {}, got ?? {}];
  yield* Object.keys(w).filter((k) => JSON.stringify(w[k]) !== JSON.stringify(g[k])).map((k) => ({ code: g[k] === undefined ? 'FIELD_MISSING' : 'CHANGED', at: `${at}/${k}`, want: short(w[k]), got: g[k] === undefined ? null : short(g[k]) }));
  for (const k of Object.keys(g)) if (!Object.hasOwn(w, k) && !CONTRACT.mayAdd['result._meta'][k]?.includes(g[k])) yield { code: 'FIELD_ADDED', at: `${at}/${k}`, want: null, got: short(g[k]) };
}

/**
 * Every fault of `got`, the message that the host was given, against `raw`, that of the server. `[]` is
 * right. `native` holds the two to be one and the same, as version 2 did.
 */
export function judge({ tool, raw, got, places, native = false }) {
  const want = native ? structuredClone(raw) : expected({ tool, raw, places });
  const ctx = { tool, places };
  const faults = [];
  if (Boolean(want.error) !== Boolean(got.error)) return [{ code: 'TYPE', at: '', want: want.error ? 'error' : 'result', got: got.error ? 'error' : 'result' }];
  if (want.error) return [...apart(want.error, got.error, raw.error, ctx, '/error')];
  const [w, g, r] = [want.result, got.result, raw.result];
  const { content: wc = [], _meta: wm, ...wrest } = w;
  const { content: gc = [], _meta: gm, ...grest } = g;
  const { content: rc = [], _meta: _, ...rrest } = r;
  faults.push(...apart(wrest, grest, rrest, ctx, '/result'), ...beside(wm, gm, '/result/_meta'));
  if (wc.length !== gc.length) faults.push({ code: 'LENGTH', at: '/result/content', want: String(wc.length), got: String(gc.length) });
  for (let k = 0; k < Math.min(wc.length, gc.length); k += 1) {
    const here = `/result/content/${k}`;
    const { text, data, ...rest } = wc[k];
    const { text: gt, data: gd, ...more } = gc[k];
    faults.push(...apart(rest, more, rest, ctx, here));
    if (data !== undefined || gd !== undefined) faults.push(...apart(data, gd, data, { ...ctx, picture: true }, `${here}/data`));
    if (text !== undefined && gt !== undefined) faults.push(...texts(text, gt, rc[k].text, ctx, `${here}/text`));
    else if (text !== gt) faults.push({ code: gt === undefined ? 'FIELD_MISSING' : 'FIELD_ADDED', at: `${here}/text`, want: null, got: null });
  }
  return faults;
}

/**
 * Whatever in `message` still tells of this computer, wherever it stands, listed or not: `words` are the
 * places and the made-up name of the trial account. What a person has typed, `typed`, is theirs to tell.
 */
export function told(message, words, typed = []) {
  const found = [];
  const look = (v, at) => {
    if (typeof v === 'string') {
      const tree = /^\s*[{[]/.test(v) ? parsed(v) : null;
      if (tree) return void look(JSON.parse(v), `${at}(JSON)`);
      const left = typed.reduce((s, t) => s.replaceAll(t, ''), v);
      for (const w of words) if (spellings(w).some((s) => left.includes(s))) return void found.push({ at, holds: w });
    } else if (v && typeof v === 'object') for (const [k, x] of Object.entries(v)) look(x, `${at}/${k}`);
  };
  look(message, '');
  return found;
}

/** Whether every address of a workbench in `message` is one on this computer. */
export function addresses(message) {
  const odd = [];
  const look = (v, at) => {
    if (typeof v === 'string' && /(?:^|\/)(?:url|\w+Url|page)$/.test(at) && !/^http:\/\/127\.0\.0\.1:\d{1,5}\//.test(v)) odd.push({ at, is: v });
    else if (v && typeof v === 'object') for (const [k, x] of Object.entries(v)) look(x, `${at}/${k}`);
  };
  look(message, '');
  return odd;
}
