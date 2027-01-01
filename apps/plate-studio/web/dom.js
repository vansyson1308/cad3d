// Small helpers over the DOM. Text always goes in as text, so nothing a user typed is markup.

const SVG = 'http://www.w3.org/2000/svg';

function fill(node, attrs, children) {
  for (const [k, v] of Object.entries(attrs ?? {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else if (k === 'text') node.textContent = v;
    else node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

export const h = (tag, attrs, ...children) => fill(document.createElement(tag), attrs, children);
export const s = (tag, attrs, ...children) => fill(document.createElementNS(SVG, tag), attrs, children);
/** `text` with each figure kept on one line with its unit. */
export const kept = (text) => text.replace(/(\d) (mm|°)/g, '$1\u00a0$2');
export const $ = (id) => document.getElementById(id);

const ICONS = {
  undo: 'M7 4 3 8l4 4M3.5 8H12a5 5 0 0 1 0 10H8',
  redo: 'm13 4 4 4-4 4M16.500 8H8a5 5 0 0 0 0 10h4',
  lock: 'M5 9h10v8H5zM7 9V6.500a3 3 0 0 1 6 0V9',
  open: 'M5 9h10v8H5zM7 9V6.500a3 3 0 0 1 5.800-1',
  export: 'M10 12V3M6.500 6.500 10 3l3.500 3.500M4 11v6h12v-6',
  close: 'm5 5 10 10M15 5 5 15',
  down: 'm5 8 5 5 5-5',
  fit: 'M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4',
  plus: 'M10 4v12M4 10h12',
  minus: 'M4 10h12',
  play: 'M6 4v12l10-6z',
  pause: 'M7 4v12M13 4v12',
  back: 'M14 4v12L4 10z',
  stop: 'M5.500 5.500h9v9h-9z',
  home: 'M4 9.500 10 4l6 5.500M6 8.500V16h8V8.500',
  folder: 'M3 5h5l2 2h7v9H3z',
  inputs: 'M3 6h14M3 10h14M3 14h14M7 4.500v3M13 8.500v3M9 12.500v3',
  list: 'M7 5h10M7 10h10M7 15h10M3.500 5h.01M3.500 10h.01M3.500 15h.01',
  table: 'M3 4h14v12H3zM3 8h14M8 4v12',
};

/** A line icon, hidden from readers: the button beside it always has words. */
export function icon(name) {
  return s('svg', { viewBox: '0 0 20 20', class: 'icon', 'aria-hidden': 'true' }, s('path', { d: ICONS[name] }));
}

/** The mark of a finding's weight: its shape alone tells it, colour only helps. */
export function mark(severity) {
  const shape = {
    input: s('path', { d: 'M8 1.500 14.500 8 8 14.500 1.500 8z' }),
    geometry: s('rect', { x: 2, y: 2, width: 12, height: 12, rx: 1 }),
    rule: s('path', { d: 'M8 1.500 15 14H1z' }),
    caution: s('circle', { cx: 8, cy: 8, r: 6 }),
    note: s('circle', { cx: 8, cy: 8, r: 3 }),
    ok: s('path', { d: 'm2.500 8.500 3.500 3.500 7.500-8' }),
  }[severity];
  return s('svg', { viewBox: '0 0 16 16', class: `mark mark-${severity}`, 'aria-hidden': 'true' }, shape);
}

/** Saves `blob` as a file called `name`. */
export function download(blob, name) {
  const url = URL.createObjectURL(blob);
  const a = h('a', { href: url, download: name });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

export function clock(iso) {
  return new Intl.DateTimeFormat('vi-VN', { hour: '2-digit', minute: '2-digit', second: '2-digit' }).format(new Date(iso));
}

export function day(iso) {
  return new Intl.DateTimeFormat('vi-VN', { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' }).format(new Date(iso));
}

/** Who made a change, as the user would say it. */
export function who(by) {
  if (by?.startsWith('mcp:')) return `AI (${by.slice(4)})`;
  return { browser: 'Trình duyệt', 'plate-studio': 'Chương trình', outside: 'Chương trình khác' }[by] ?? by ?? 'Không rõ ai';
}
