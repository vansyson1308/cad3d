// Which values of a tool's answer say something of the machine or of the person at it, and a way to
// leave them out in the layer that stands between a client and the servers. The layer is not ours, and
// nothing here runs in it: this is what is proposed for it, written so that it can be tried.

const HEX = /^[0-9a-f]{64}$/;
const ID = /^(?:[a-z]-[0-9a-f]{12,16}|[0-9a-f]{16})$/;
const ADDRESS = /https?:\/\/(?:127\.0\.0\.1|localhost|\[::1\])(?::\d+)?[^\s"'<>]*/;
const TIME = /^\d{4}-\d\d-\d\dT\d\d:\d\d/;
// A drive, a share, or a folder that people's files lie in. A path of a figure, as `shell.width`, is none.
const PATH = /(?:^|[\s"'“(=])(?:[A-Za-z]:[\\/]|\\\\[^\\\s]+\\|\/(?:home|Users|root|tmp|var|opt|usr|mnt|private)\/)/;

/** Every place in `answer` whose value is of a kind that is to be told of, a list written as `[]`. */
export function* kindsIn(answer, { folders = [], persons = [], client = null, machine = [] } = {}, at = '') {
  if (typeof answer === 'string') {
    if (PATH.test(answer) || folders.some((f) => answer.includes(f) || answer.includes(JSON.stringify(f).slice(1, -1)))) yield { kind: 'path', at };
    if (ADDRESS.test(answer)) yield { kind: 'address', at };
    if (persons.some((n) => answer.includes(n))) yield { kind: 'name', at };
    if (client && answer.includes(client)) yield { kind: 'client', at };
    if (machine.some((m) => new RegExp(`(^|[^\\w-])${m.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}([^\\w-]|$)`).test(answer))) yield { kind: 'machine', at };
    if (ID.test(answer)) yield { kind: 'id', at };
    if (HEX.test(answer)) yield { kind: 'digest', at };
    if (TIME.test(answer)) yield { kind: 'time', at };
  } else if (Array.isArray(answer)) for (const v of answer) yield* kindsIn(v, arguments[1], `${at}[]`);
  else if (answer && typeof answer === 'object') {
    if (answer.type === 'image') yield { kind: 'picture', at };
    else for (const [k, v] of Object.entries(answer)) yield* kindsIn(v, arguments[1], at ? `${at}.${k}` : k);
  }
}

/** The fields that hold a path, by tool, and what stands there instead. Nothing else is touched. */
export const FIELDS = {
  cad_capabilities: {
    'workspace.folder': '<kho>', dataFolder: '<kho>', exportsFolder: '<kho>/exports',
    'workbench.app': '<ứng dụng>', 'workbench.startCommand': 'mở Hardware AI Studio trên máy này',
  },
  cad_export_verified: { 'artifact.file': (v) => `<kho>/exports/${v.split(/[\\/]/).at(-1)}` },
};

const put = (o, path, by) => {
  const keys = path.split('.');
  const last = keys.pop();
  const into = keys.reduce((x, k) => x?.[k], o);
  if (typeof into?.[last] === 'string') into[last] = typeof by === 'function' ? by(into[last]) : by;
};

/**
 * A copy of the result of a call, `result` of `tools/call`, without the paths of this machine. The
 * shape stays as it is: no field goes and none is added, so that a client that reads an R11 answer
 * reads this one. `folders` are those of the installed app and of the store, as the layer knows them:
 * they go out of the words of errors as well, where no field could be named.
 */
export function masked(tool, result, folders = {}) {
  const r = structuredClone(result);
  const fix = (said) => {
    for (const [path, by] of Object.entries(FIELDS[tool] ?? {})) put(said, path, by);
    return said;
  };
  const words = (v) => {
    if (typeof v === 'string') return Object.entries(folders).sort((a, b) => b[1].length - a[1].length).reduce((s, [name, f]) => s.replaceAll(f, `<${name}>`), v);
    if (Array.isArray(v)) return v.map(words);
    return v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, words(x)])) : v;
  };
  if (r.structuredContent) r.structuredContent = words(fix(r.structuredContent));
  for (const c of r.content ?? []) {
    if (c.type !== 'text') continue;
    try {
      c.text = JSON.stringify(words(fix(JSON.parse(c.text))));
    } catch {
      c.text = words(c.text);
    }
  }
  return r;
}
