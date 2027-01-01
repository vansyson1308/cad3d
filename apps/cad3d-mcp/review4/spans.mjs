// Reads JSON and keeps where in the text each value stands. An answer that goes through a layer may
// change in the values that were agreed on and in no other byte: 80.0 that comes out as 80 reads the same
// to a program and is still not what the server has said. `JSON.parse` cannot tell the two apart.

const SPACE = /[ \t\n\r]*/y;
const NUMBER = /-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/y;
const STRING = /"(?:[^"\\\u0000-\u001f]|\\(?:["\\/bfnrt]|u[0-9a-fA-F]{4}))*"/y;
const WORD = /true|false|null/y;

/**
 * `{ kind, from, to, value }`, and of a group `keys`, a Map of the names to what stands there, of a list
 * `items`. Names that are written twice are an error: which of the two counts is anybody's guess.
 */
export function spansOf(text) {
  let at = 0;
  const fail = (what) => {
    throw new SyntaxError(`${what} at ${at}`);
  };
  const eat = (re) => {
    re.lastIndex = at;
    const m = re.exec(text);
    if (!m) return null;
    at = re.lastIndex;
    return m[0];
  };
  const space = () => eat(SPACE);
  const mark = (c) => {
    space();
    if (text[at] !== c) fail(`${c} is missing`);
    at += 1;
  };
  const string = () => {
    const s = eat(STRING);
    if (s === null) fail('a string is broken');
    return JSON.parse(s);
  };
  const one = () => {
    space();
    const from = at;
    const c = text[at];
    if (c === '{') {
      at += 1;
      const keys = new Map();
      space();
      if (text[at] === '}') at += 1;
      else
        for (;;) {
          space();
          const name = string();
          if (keys.has(name)) fail(`${name} is there twice`);
          mark(':');
          keys.set(name, one());
          space();
          if (text[at] === ',') at += 1;
          else {
            mark('}');
            break;
          }
        }
      return { kind: 'group', from, to: at, keys };
    }
    if (c === '[') {
      at += 1;
      const items = [];
      space();
      if (text[at] === ']') at += 1;
      else
        for (;;) {
          items.push(one());
          space();
          if (text[at] === ',') at += 1;
          else {
            mark(']');
            break;
          }
        }
      return { kind: 'list', from, to: at, items };
    }
    if (c === '"') return { kind: 'string', value: string(), from, to: at };
    const n = eat(NUMBER);
    if (n) return { kind: 'number', value: Number(n), from, to: at };
    const w = eat(WORD);
    if (w) return { kind: w === 'null' ? 'null' : 'boolean', value: JSON.parse(w), from, to: at };
    return fail('no value');
  };
  const whole = one();
  space();
  if (at !== text.length) fail('something follows');
  return whole;
}

/** What stands at `pointer` (RFC 6901), or null. */
export function spanAt(tree, pointer) {
  let x = tree;
  for (const raw of pointer.split('/').slice(1)) {
    const k = raw.replaceAll('~1', '/').replaceAll('~0', '~');
    x = x?.kind === 'group' ? x.keys.get(k) : x?.kind === 'list' ? x.items[Number(k)] : undefined;
    if (!x) return null;
  }
  return x;
}

/** Every value that is no group and no list, with its pointer. */
export function* leaves(tree, at = '') {
  if (tree.kind === 'group') for (const [k, v] of tree.keys) yield* leaves(v, `${at}/${k.replaceAll('~', '~0').replaceAll('/', '~1')}`);
  else if (tree.kind === 'list') for (const [k, v] of tree.items.entries()) yield* leaves(v, `${at}/${k}`);
  else yield { ...tree, at };
}

/** `text` with each of `edits`, `{ from, to, by }`, put in its place. */
export function edited(text, edits) {
  let out = '';
  let at = 0;
  for (const { from, to, by } of [...edits].sort((a, b) => a.from - b.from)) {
    out += text.slice(at, from) + by;
    at = to;
  }
  return out + text.slice(at);
}
