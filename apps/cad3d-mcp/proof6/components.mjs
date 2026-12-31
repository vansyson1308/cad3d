// Reads the four components that A hands over, three plugins and one extension, as they come out of a
// build from A's own source, and holds them against what has been written down of them in
// `verdict/components.json`. It counts every digest anew and takes none from the package that it looks at.
//
//   node components.mjs --built FOLDER [--list FILE.json] [--archive FILE.mcpb]
//
// FOLDER has `plugin/{claude,antigravity,openai}/hardware-ai-studio` and `mcpb/`, as the two commands of
// `verdict/KET-LUAN.md` leave them. FILE.json is A's own list, `apps/connect/phat-hanh/can-duyet.json`: with
// it the source that it names is held to that of the verdict as well. Nothing of a component is started.
//
// Exit code 0: all four are what was read, and keep to the rules. 1: something differs. 2: a call that
// made no sense.

import { existsSync, lstatSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, posix } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

import { leaks } from '../connect/redact.mjs';
import { sha256 } from '../connect/store.mjs';
import { filesIn } from '../review/zip.mjs';

export const WHERE = {
  'claude-plugin': { folder: 'plugin/claude/hardware-ai-studio', manifest: '.claude-plugin/plugin.json', servers: '.mcp.json', from: 'claude' },
  antigravity: { folder: 'plugin/antigravity/hardware-ai-studio', manifest: 'plugin.json', servers: 'mcp_config.json', from: 'antigravity' },
  'codex-plugin': { folder: 'plugin/openai/hardware-ai-studio', manifest: '.codex-plugin/plugin.json', servers: '.mcp.json', from: 'openai' },
  mcpb: { folder: 'mcpb', manifest: 'manifest.json' },
};
const COMMAND = 'hardware-ai-studio-mcp';
/** What the scripts of the extension may be made of: parts of Node that open no line to anywhere. */
const BUILTIN = ['child_process', 'crypto', 'fs', 'os', 'path', 'stream/promises'].map((n) => `node:${n}`);
/** The scripts that start other programs. Each was read for what it starts; a further one has to be read first. */
const STARTS = ['apps/connect/mcpb/index.mjs', 'apps/hardware-demo/clients.mjs', 'apps/hardware-demo/personal/app.mjs', 'apps/hardware-demo/personal/place.mjs'];
/** The one script that speaks over a line, and the only place that it speaks to. */
const LINES = 'apps/hardware-demo/personal/app.mjs';
const LOOPBACK = 'http://127.0.0.1:${note.port}';

/** Every file of `folder` with its bytes, in the order in which the digest takes them. Nothing but plain files. */
export function read(folder) {
  const out = [];
  const walk = (at) => {
    for (const name of readdirSync(join(folder, at))) {
      const path = at ? posix.join(at, name) : name;
      const s = lstatSync(join(folder, path));
      if (s.isDirectory()) walk(path);
      else if (s.isFile()) out.push({ path, bytes: readFileSync(join(folder, path)), runs: process.platform !== 'win32' && Boolean(s.mode & 0o111) });
      else throw new Error(`${path} is neither a file nor a folder`);
    }
  };
  walk('');
  return out.sort((a, b) => (a.path < b.path ? -1 : 1));
}
/** The digest of a tree: of `path NUL sha256 LF` for each file, sorted by path. */
export const digest = (files) => sha256(files.map((f) => `${f.path}\0${sha256(f.bytes)}\n`).join(''));

const text = (f) => f.bytes.toString('utf8');
/** `s` without its comments, near enough to look for calls: a line that has a string with `//` in it keeps its string. */
const code = (s) => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '').replace(/\s\/\/ .*$/gm, '');

/** The modules that a script asks for by name, one statement a line. */
const asks = (s) => [...s.matchAll(/^\s*(?:import\s+(?:[^'";]*?\sfrom\s+)?|export\s+[^'";=(]*?\sfrom\s+)['"]([^'"\n]+)['"]/gm)].map((m) => m[1]);

/** What a script asks for that it must not: an empty list for one that keeps to the rules. */
export function scriptFaults(path, source, all) {
  const no = [];
  const s = code(source);
  const asked = asks(s);
  if (asked.length < [...s.matchAll(/^\s*import\b(?!\s*[.(])/gm)].length) no.push(`${path}: an import that is written in a way this does not read`);
  for (const from of asked) {
    if (from.startsWith('.')) {
      if (!all.includes(posix.normalize(posix.join(dirname(path), from)))) no.push(`${path}: ${from} is not in the component`);
    } else if (!BUILTIN.includes(from)) no.push(`${path}: asks for ${from}`);
  }
  // Asked of the whole text, comments and all: what looks like a comment may stand inside a string.
  for (const [what, seen] of [
    ['import()', /\bimport\s*\(/], ['require()', /\brequire\s*\(/], ['eval', /\beval\s*\(/], ['new Function', /\bnew\s+Function\b/],
    ['WebSocket', /\bWebSocket\b/], ['a server', /\bcreateServer\s*\(/], ['a shell', /\bshell\s*:\s*(?!false)/], ['process.binding', /\bprocess\s*\.\s*(?:binding|dlopen)\b/],
  ]) if (seen.test(source)) no.push(`${path}: ${what}`);
  if (/node:child_process/.test(s) && !STARTS.includes(path)) no.push(`${path}: starts programs, and was not read for that`);
  if (/\bfetch\s*\(/.test(s)) {
    if (path !== LINES) no.push(`${path}: fetch`);
    for (const [, first] of s.matchAll(/\bfetch\s*\(\s*([^,)]+)/g)) if (!['url + path', '`${app.url}/api/quit`'].includes(first.trim())) no.push(`${path}: fetch(${first.trim()})`);
    if (!s.includes(`const url = \`${LOOPBACK}\``)) no.push(`${path}: the address is not the one of this machine`);
  }
  return no;
}

/** What is wrong with one component by the rules, whoever has read it. `files` as `read` gives them. */
export function faults(id, files) {
  const no = [];
  const { manifest, servers, from } = WHERE[id];
  const names = files.map((f) => f.path);
  const json = (path) => {
    const f = files.find((x) => x.path === path);
    if (!f) throw new Error(`${id}: no ${path}`);
    return JSON.parse(text(f));
  };
  const told = json(manifest);
  // A name on Windows and on macOS does not tell the case of its letters.
  if (new Set(names.map((n) => n.toLowerCase())).size !== names.length) no.push('two files of one name');
  for (const f of files) {
    if (f.runs) no.push(`${f.path}: may be run`);
    if (/^(?:MZ|\x7fELF|\xca\xfe\xba\xbe|\xcf\xfa\xed\xfe|PK\x03\x04|#!)/.test(f.bytes.subarray(0, 4).toString('latin1'))) no.push(`${f.path}: a program or an archive`);
    if (/\.(?:json|md|mjs)$/.test(f.path) || f.path === 'LICENSE') {
      // The one path that is written there is an example of what a user may type: `C:\\Users\\x`.
      for (const x of leaks(text(f).replaceAll('C:\\\\Users\\\\x or', ''))) no.push(`${f.path}: ${x}`);
      if (/\b(?:gh[pousr]_[A-Za-z0-9]{20,}|sk-[A-Za-z0-9_-]{20,}|AKIA[0-9A-Z]{16}|xox[abpr]-)|-----BEGIN [A-Z ]*PRIVATE KEY/.test(text(f))) no.push(`${f.path}: a key`);
    }
  }
  if (id === 'mcpb') {
    for (const n of names) if (!/\.mjs$/.test(n) && !['manifest.json', 'LICENSE'].includes(n)) no.push(`${n}: no such kind of file is looked for here`);
    const { mcp_config: c, entry_point: entry, type } = told.server;
    if (type !== 'node' || c.command !== 'node' || JSON.stringify(c.args) !== JSON.stringify([`\${__dirname}/${entry}`]) || !names.includes(entry)) no.push(`the launch: ${JSON.stringify(told.server)}`);
    if (Object.keys(c.env ?? {}).length) no.push('the launch sets variables');
    for (const k of Object.keys(told.server)) if (!['type', 'entry_point', 'mcp_config'].includes(k)) no.push(`the launch: ${k}`);
    for (const k of ['user_config', 'dependencies']) if (told[k]) no.push(`manifest: ${k}`);
    const scripts = files.filter((f) => f.path.endsWith('.mjs'));
    for (const f of scripts) no.push(...scriptFaults(f.path, text(f), names));
    // Nothing lies in it that is not asked for: what nobody reads nobody would miss, or notice.
    const reached = new Set([entry]);
    for (const at of reached) for (const to of asks(code(text(files.find((f) => f.path === at) ?? { bytes: '' })))) if (to.startsWith('.')) reached.add(posix.normalize(posix.join(dirname(at), to)));
    for (const f of scripts) if (!reached.has(f.path)) no.push(`${f.path}: nothing asks for it`);
    return no;
  }
  for (const n of names) if (!/\.(?:json|md|png)$/.test(n) && n !== 'LICENSE') no.push(`${n}: a plugin of text has no such file`);
  for (const k of ['hooks', 'commands', 'agents', 'lspServers', 'monitors', 'outputStyles', 'settings', 'userConfig']) {
    if (told[k] !== undefined) no.push(`manifest: ${k}`);
    if (names.some((n) => n.split('/')[0] === k)) no.push(`a folder ${k}`);
  }
  if (typeof told.mcpServers === 'object') no.push('manifest: servers beside those of the file');
  if (names.filter((n) => ['.mcp.json', 'mcp.json', 'mcp_config.json'].includes(n)).join() !== servers) no.push('more than one list of servers');
  const all = json(servers);
  const want = { mcpServers: { studio: { command: COMMAND, args: ['--from', from] } } };
  if (JSON.stringify(all) !== JSON.stringify(want)) no.push(`the launch: ${JSON.stringify(all)}`);
  return no;
}

/** What of `built` is not what `verdict` was given for. */
export function against(verdict, id, files, archive = null) {
  const no = [];
  const v = verdict.components.find((c) => c.id === id);
  if (!v) return [`${id}: nobody has read it`];
  if (v.verdict !== 'ACCEPTED') no.push(`${id}: ${v.verdict}`);
  const is = digest(files);
  if (is !== v.contentSha256) {
    const was = new Map(v.files.map((f) => [f.path, f.sha256]));
    const now = new Map(files.map((f) => [f.path, sha256(f.bytes)]));
    const other = [...new Set([...was.keys(), ...now.keys()])].filter((p) => was.get(p) !== now.get(p));
    no.push(`${id}: ${is} was not read; differs in ${other.join(', ')}`);
  }
  // What was written down has to agree with itself: the digest is that of the files that it names.
  if (sha256(v.files.map((f) => `${f.path}\0${f.sha256}\n`).join('')) !== v.contentSha256) no.push(`${id}: the digest that was read is not that of the files named beside it`);
  if (archive) {
    if (sha256(archive) !== v.archiveSha256) no.push(`${id}: the archive ${sha256(archive)} was not read`);
    const inside = filesIn(archive).map((f) => ({ path: f.name, bytes: f.bytes })).sort((a, b) => (a.path < b.path ? -1 : 1));
    if (digest(inside) !== is) no.push(`${id}: the archive holds other files than the folder`);
  }
  return no;
}

/** What A's own list names, against the verdict: the same four, the same digests, the same source. */
export function againstList(verdict, list) {
  const no = [];
  const ids = list.components.map((c) => c.id).sort();
  if (JSON.stringify(ids) !== JSON.stringify(Object.keys(WHERE).sort())) no.push(`the list names ${ids.join(', ')}`);
  for (const c of list.components) {
    const v = verdict.components.find((x) => x.id === c.id);
    if (v?.contentSha256 !== c.contentSha256) no.push(`${c.id}: the list says ${c.contentSha256}`);
    if ((v?.archiveSha256 ?? null) !== (c.archiveSha256 ?? null)) no.push(`${c.id}: the list says ${c.archiveSha256} of the archive`);
    const [was, now] = [v?.source ?? [], c.source].map((l) => JSON.stringify(l.map((f) => [f.path, f.sha256]).sort()));
    if (was !== now) no.push(`${c.id}: the source in the list is not the one that was read`);
  }
  return no;
}

export const VERDICT = new URL('./verdict/components.json', import.meta.url);

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let v;
  try {
    v = parseArgs({ options: { built: { type: 'string' }, list: { type: 'string' }, archive: { type: 'string' } } }).values;
    if (!v.built) throw new Error('--built is needed');
  } catch (e) {
    console.error(`${e.message}\nnode components.mjs --built FOLDER [--list FILE.json] [--archive FILE.mcpb]`);
    process.exit(2);
  }
  const verdict = JSON.parse(readFileSync(VERDICT, 'utf8'));
  let bad = 0;
  for (const [id, { folder }] of Object.entries(WHERE)) {
    const at = join(v.built, folder);
    const zip = v.archive ?? join(v.built, 'Hardware-AI-Studio.mcpb');
    let no;
    let is = '-';
    try {
      const files = read(at);
      is = digest(files);
      no = [...faults(id, files), ...against(verdict, id, files, id === 'mcpb' && existsSync(zip) ? readFileSync(zip) : null)];
    } catch (e) {
      no = [e.message];
    }
    console.log(`${no.length ? 'FAIL' : 'PASS'}  ${id.padEnd(14)} ${is}`);
    for (const x of no) console.log(`      ${x}`);
    bad += no.length;
  }
  if (v.list) {
    const no = againstList(verdict, JSON.parse(readFileSync(v.list, 'utf8')));
    console.log(`${no.length ? 'FAIL' : 'PASS'}  the list`);
    for (const x of no) console.log(`      ${x}`);
    bad += no.length;
  }
  process.exitCode = bad ? 1 : 0;
}
