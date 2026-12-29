// Takes out of what is kept whatever is somebody's own: the folders they work in, their name, the
// name of their machine, the key of a workbench. What is left is fit to be shared.

import { homedir, hostname, tmpdir, userInfo } from 'node:os';

const escaped = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Every way a path is written: as it is, inside JSON, twice inside JSON, with the other slash, in a URL. */
function spellings(path) {
  const json = (s) => JSON.stringify(s).slice(1, -1);
  const forward = path.replaceAll('\\', '/');
  // Windows takes either slash and answers with its own, whichever it was given.
  const own = /^[A-Za-z]:/.test(path) ? [path, path.replaceAll('/', '\\')] : [path];
  const all = [...own.flatMap((s) => [s, json(s), json(json(s))]), forward, encodeURI(forward)];
  return [...new Set(all)].sort((a, b) => b.length - a.length);
}

/**
 * A function that takes private things out of a text or of anything JSON can hold. `named` says what
 * to put in the place of which folder: `{ '<tạm>': '/tmp/x' }`. Longer paths go first, so that a
 * folder inside another keeps its own name.
 */
export function redactor(named = {}) {
  let user = '';
  try {
    user = userInfo().username;
  } catch {
    // An account without a name has none to hide.
  }
  const folders = [...Object.entries(named), ['<nhà>', homedir()], ['<tạm hệ thống>', tmpdir()]].filter(([, p]) => p && p.length > 3);
  const rules = folders.flatMap(([word, p]) => spellings(p).map((s) => [s, word])).sort((a, b) => b[0].length - a[0].length);
  const insensitive = process.platform === 'win32' ? 'gi' : 'g';
  const text = (s) => {
    let t = s;
    for (const [path, word] of rules) t = t.replace(new RegExp(escaped(path), insensitive), word);
    // The home of somebody else, or one that was written another way.
    t = t.replace(/([A-Za-z]:(?:\\\\|\\|\/)Users(?:\\\\|\\|\/)|\/home\/|\/Users\/)[^\\/"'\s<>]+/g, '$1<người dùng>');
    // Keys of a workbench are 64 hex digits, and so is every SHA-256. They are told apart by what
    // stands before them, and by the list of `secrets`.
    t = t.replace(/(Bearer\s+|app\.key["']?\s*[:=]\s*["']?)[0-9a-f]{16,}/gi, '$1<khóa>');
    for (const k of secrets) t = t.replaceAll(k, '<khóa>');
    if (user.length > 3) t = t.replace(new RegExp(`(?<![\\w-])${escaped(user)}(?![\\w-])`, 'g'), '<người dùng>');
    const host = hostname();
    if (host.length > 3) t = t.replace(new RegExp(`(?<![\\w-])${escaped(host)}(?![\\w-])`, 'g'), '<máy>');
    return t;
  };
  const secrets = new Set();
  const any = (v) => {
    if (typeof v === 'string') return text(v);
    if (Array.isArray(v)) return v.map(any);
    if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [text(k), any(x)]));
    return v;
  };
  return Object.assign(any, { secret: (k) => k && secrets.add(k), secrets });
}

/** What of `text` still looks like somebody's own: for a last look before a file is handed over. */
export function leaks(text, { secrets = [], folders = [] } = {}) {
  const found = [];
  for (const k of secrets) if (k && text.includes(k)) found.push('a key of a workbench');
  for (const f of folders) for (const s of spellings(f)) if (s.length > 3 && text.includes(s)) found.push(`the folder ${f}`);
  if (/[A-Za-z]:(?:\\\\|\\|\/)Users(?:\\\\|\\|\/)(?!<)[^\\/"'\s]/.test(text)) found.push('a folder under Users');
  if (/(?:\/home\/|\/Users\/)(?!<|ban\/|user\/repo)[^\\/"'\s]/.test(text)) found.push('a home folder');
  if (/Bearer\s+[0-9a-f]{16,}/i.test(text)) found.push('a bearer key');
  return [...new Set(found)];
}
