// As much of TOML 1.0 (https://toml.io/en/v1.0.0) as the settings of Codex need here: tables, bare and
// quoted keys, one-line strings, whole numbers, booleans and lists of these on one line. Anything else
// is refused with its line, since a file that is half understood says nothing about what would start.

const ESCAPES = { b: '\b', t: '\t', n: '\n', f: '\f', r: '\r', '"': '"', '\\': '\\' };

/** The object that `text` stands for. */
export function tomlOf(text) {
  const top = {};
  let table = top;
  const seen = new Set();
  for (const [k, raw] of text.replace(/^\ufeff/, '').split(/\r?\n/).entries()) {
    const no = (why) => {
      throw new Error(`dòng ${k + 1} không đọc được ở đây: ${why}`);
    };
    let [s, at] = [raw, 0];
    const skip = () => {
      while (s[at] === ' ' || s[at] === '\t') at += 1;
    };
    const string = () => {
      const q = s[at];
      if (s.startsWith(q.repeat(3), at)) no('chuỗi nhiều dòng');
      let out = '';
      for (at += 1; s[at] !== q; at += 1) {
        if (at >= s.length) no('chuỗi không đóng');
        if (q === '"' && s[at] === '\\') {
          at += 1;
          const wide = { u: 4, U: 8 }[s[at]];
          if (wide) {
            const hex = s.slice(at + 1, at + 1 + wide);
            if (!/^[0-9a-fA-F]+$/.test(hex) || hex.length !== wide) no('mã ký tự');
            out += String.fromCodePoint(parseInt(hex, 16));
            at += wide;
          } else out += ESCAPES[s[at]] ?? no(`\\${s[at]}`);
        } else out += s[at];
      }
      at += 1;
      return out;
    };
    const key = () => {
      const parts = [];
      do {
        if (parts.length) at += 1;
        skip();
        if (s[at] === '"' || s[at] === "'") parts.push(string());
        else {
          const bare = /^[A-Za-z0-9_-]+/.exec(s.slice(at))?.[0] ?? no('tên');
          parts.push(bare);
          at += bare.length;
        }
        skip();
      } while (s[at] === '.');
      if (parts.includes('__proto__')) no('tên');
      return parts;
    };
    const value = () => {
      skip();
      if (s[at] === '"' || s[at] === "'") return string();
      if (s[at] === '[') {
        const all = [];
        at += 1;
        for (skip(); s[at] !== ']'; skip()) {
          all.push(value());
          skip();
          if (s[at] === ',') at += 1;
          else if (s[at] !== ']') no('danh sách không đóng trên cùng dòng');
        }
        at += 1;
        return all;
      }
      const word = /^[A-Za-z0-9_+-]+/.exec(s.slice(at))?.[0] ?? no('giá trị');
      at += word.length;
      if (word === 'true' || word === 'false') return word === 'true';
      if (/^[+-]?(0|[1-9][0-9]*)$/.test(word) && s[at] !== '.') return Number(word);
      return no(word);
    };
    const end = () => {
      skip();
      if (at < s.length && s[at] !== '#') no('có chữ thừa');
    };
    const into = (from, parts) => {
      let t = from;
      for (const p of parts) {
        if (Object.hasOwn(t, p) && (typeof t[p] !== 'object' || Array.isArray(t[p]))) no(`${p} đã có giá trị`);
        t = t[p] ??= {};
      }
      return t;
    };
    skip();
    if (at === s.length || s[at] === '#') continue;
    if (s[at] === '[') {
      if (s[at + 1] === '[') no('danh sách bảng');
      at += 1;
      const parts = key();
      if (s[at] !== ']') no('tên bảng không đóng');
      at += 1;
      end();
      const name = JSON.stringify(parts);
      if (seen.has(name)) no('bảng khai hai lần');
      seen.add(name);
      table = into(top, parts);
      continue;
    }
    const parts = key();
    if (s[at] !== '=') no('thiếu dấu =');
    at += 1;
    const v = value();
    end();
    const t = into(table, parts.slice(0, -1));
    if (Object.hasOwn(t, parts.at(-1))) no(`${parts.at(-1)} khai hai lần`);
    t[parts.at(-1)] = v;
  }
  return top;
}
