// Whether the LED is seen lit in a picture, told from its pixels and the dock's figures alone.
//
// Where the LED lies is worked out here: the figures give the outline of the whole dock from the way
// it is looked at, the picture shows that outline, and the two together give the scale and the
// middle. Neither the words written on the picture nor what the server says of it are read. The
// patch of the LED seen through the lid's window is then held against two pictures of reference,
// taken from the same place at the same size, and against what amber and grey are.

import { readFile } from 'node:fs/promises';
import { deflateSync, inflateSync } from 'node:zlib';

// A picture as rows of red, green and blue.

const SIGNATURE = Buffer.from('89504e470d0a1a0a', 'hex');

/** A PNG file of 8 bits a sample, not interlaced (PNG 9, 12). */
export function decode(png) {
  if (!png?.subarray(0, 8).equals(SIGNATURE)) throw new Error('not a PNG file');
  let head = null;
  let palette = null;
  const packed = [];
  for (let at = 8; at < png.length; ) {
    const size = png.readUInt32BE(at);
    const kind = png.toString('latin1', at + 4, at + 8);
    const data = png.subarray(at + 8, at + 8 + size);
    if (kind === 'IHDR') head = data;
    if (kind === 'PLTE') palette = data;
    if (kind === 'IDAT') packed.push(data);
    at += 12 + size;
  }
  const [width, height] = [head.readUInt32BE(0), head.readUInt32BE(4)];
  const [depth, colour, , , interlaced] = head.subarray(8);
  const parts = { 0: 1, 2: 3, 3: 1, 6: 4 }[colour];
  if (depth !== 8 || interlaced || !parts) throw new Error(`a PNG file of a kind not read here: ${depth} bits, colour ${colour}`);
  const raw = inflateSync(Buffer.concat(packed));
  const wide = width * parts;
  const rgb = Buffer.alloc(width * height * 3);
  let above = Buffer.alloc(wide);
  for (let y = 0; y < height; y += 1) {
    const from = y * (wide + 1);
    const filter = raw[from];
    const row = Buffer.from(raw.subarray(from + 1, from + 1 + wide));
    for (let i = 0; i < wide; i += 1) {
      const a = i < parts ? 0 : row[i - parts];
      const b = above[i];
      const c = i < parts ? 0 : above[i - parts];
      row[i] += [0, a, b, (a + b) >> 1, filter === 4 ? paeth(a, b, c) : 0][filter];
    }
    for (let x = 0; x < width; x += 1) {
      const p = colour === 3 ? 3 * row[x] : x * parts;
      const of = colour === 3 ? palette : row;
      for (let k = 0; k < 3; k += 1) rgb[3 * (y * width + x) + k] = of[parts === 1 && colour === 0 ? p : p + k];
    }
    above = row;
  }
  return { width, height, rgb };
}

function paeth(a, b, c) {
  const [p, q, r] = [Math.abs(b - c), Math.abs(a - c), Math.abs(a + b - 2 * c)];
  if (p <= q && p <= r) return a;
  return q <= r ? b : c;
}

/** A picture as a PNG file. */
export function encode({ width, height, rgb }) {
  const chunk = (kind, data) => {
    const body = Buffer.concat([Buffer.from(kind, 'latin1'), data]);
    const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    size.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([size, body, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 2, 0, 0, 0], 8);
  const rows = [];
  for (let y = 0; y < height; y += 1) rows.push(Buffer.from([0]), rgb.subarray(3 * width * y, 3 * width * (y + 1)));
  return Buffer.concat([SIGNATURE, chunk('IHDR', head), chunk('IDAT', deflateSync(Buffer.concat(rows))), chunk('IEND', Buffer.alloc(0))]);
}

/** The checksum of a chunk (PNG 5.5, annex D). */
function crc(bytes) {
  let c = 0xffffffff;
  for (const b of bytes) {
    c ^= b;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  return (c ^ 0xffffffff) >>> 0;
}

// The ways the dock is looked at: what runs right, what runs up, and the way to the eye.

/** The server's `iso`: from the front right, above, the same angle to all three axes. */
export const ISO = {
  right: [1, 1, 0].map((v) => v / Math.sqrt(2)),
  up: [-1, 1, 2].map((v) => v / Math.sqrt(6)),
  out: [1, -1, 1].map((v) => v / Math.sqrt(3)),
};
/** The page as it opens: turned by -0.62 about Z, tipped by 0.98 from straight above. */
export const PAGE = (() => {
  const [c, n, cp, sp] = [Math.cos(-0.62), Math.sin(-0.62), Math.cos(0.98), Math.sin(0.98)];
  return { right: [c, n, 0], up: [-n * cp, c * cp, sp], out: [n * sp, -c * sp, cp] };
})();

/** Where the ground is seen in a picture of the server's, and where its legend begins, at 1000 wide. */
export const SERVER = { ground: [2, 400], below: 770 };
/** The same on the page's stage. */
export const STAGE = { ground: [2, 240] };

const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** Where the figures put the LED, the window over it and the top of the lid. */
export function led({ shell, lid, mount, board, led: one }) {
  const foot = shell.floor + mount.standoff + board.height;
  return { x: mount.x + one.x, y: mount.y + one.y, z: foot + one.height, r: one.diameter / 2, window: lid.ledWindow / 2, top: shell.height + lid.thickness };
}

/** How far the dock reaches along `way`: its case with round corners, its plug, and what stands on the board. */
function reach(spec, way) {
  const { shell, lid, mount, board, plug } = spec;
  const [flat, up] = [Math.hypot(way[0], way[1]), (lo, hi) => Math.max(way[2] * lo, way[2] * hi)];
  const [w, d] = [shell.width / 2 - shell.corner, shell.depth / 2 - shell.corner];
  const whole = Math.abs(way[0]) * w + Math.abs(way[1]) * d + flat * shell.corner + up(0, shell.height + lid.thickness);
  const deck = shell.floor + mount.standoff;
  const [x, y, z] = [mount.x + board.length / 2 + plug.reach, mount.y + plug.y, deck + plug.z];
  const cable = way[0] * x + way[1] * y + (Math.abs(way[1]) * plug.width) / 2 + up(z - plug.height / 2, z + plug.height / 2);
  const stands = (o) => way[0] * (mount.x + o.x) + way[1] * (mount.y + o.y) + (flat * o.diameter) / 2 + up(deck, deck + board.height + o.height);
  return Math.max(whole, cable, stands(spec.led), stands(spec.sensor));
}

/** The box of the largest thing drawn on the ground, whose colour is that of `ground`'s pixel. */
export function outline(img, { ground, below = img.height }) {
  const { width, rgb } = img;
  const g = 3 * (ground[1] * width + ground[0]);
  const drawn = (i) => Math.max(...[0, 1, 2].map((k) => Math.abs(rgb[3 * i + k] - rgb[g + k]))) > 20;
  const seen = new Uint8Array(width * below);
  let best = null;
  for (let first = 0; first < seen.length; first += 1) {
    if (seen[first] || !drawn(first)) continue;
    seen[first] = 1;
    const todo = [first];
    const box = { n: 0, x0: width, x1: 0, y0: below, y1: 0 };
    while (todo.length) {
      const i = todo.pop();
      const [x, y] = [i % width, Math.floor(i / width)];
      box.n += 1;
      [box.x0, box.x1] = [Math.min(box.x0, x), Math.max(box.x1, x + 1)];
      [box.y0, box.y1] = [Math.min(box.y0, y), Math.max(box.y1, y + 1)];
      for (const [j, ok] of [[i - 1, x > 0], [i + 1, x < width - 1], [i - width, y > 0], [i + width, y < below - 1]]) {
        if (ok && !seen[j] && drawn(j)) {
          seen[j] = 1;
          todo.push(j);
        }
      }
    }
    if (!best || box.n > best.n) best = box;
  }
  if (!best || best.n < 0.02 * seen.length) throw new Error('no solid is drawn on this picture');
  return best;
}

/** The pixels in which the LED is seen through the lid's window, clear of every line round it. */
export function patch(img, spec, view, on) {
  const box = outline(img, on);
  const span = (way) => [-reach(spec, way.map((v) => -v)), reach(spec, way)];
  const [[u0, u1], [v0, v1]] = [span(view.right), span(view.up)];
  const [kx, ky] = [(box.x1 - box.x0) / (u1 - u0), (box.y1 - box.y0) / (v1 - v0)];
  // Lengths are true to scale both ways: another view, or another dock, would not be.
  if (Math.abs(kx / ky - 1) > 0.015) throw new Error(`this is not the dock of these figures seen that way: ${kx.toFixed(3)} px a mm across, ${ky.toFixed(3)} up`);
  const k = (kx + ky) / 2;
  const at = led(spec);
  const { right, up, out } = view;
  const middle = [at.x, at.y, at.z];
  const [cx, cy] = [(box.x0 + box.x1) / 2 + k * (dot(right, middle) - (u0 + u1) / 2), (box.y0 + box.y1) / 2 - k * (dot(up, middle) - (v0 + v1) / 2)];
  const edge = 2.5 / k;
  const det = right[0] * up[1] - right[1] * up[0];
  const lift = Math.max(0, at.top - at.z) / out[2];
  const pixels = [];
  for (let y = Math.floor(cy - k * at.r); y <= cy + k * at.r; y += 1) {
    for (let x = Math.floor(cx - k * at.r); x <= cx + k * at.r; x += 1) {
      const [u, v] = [(x + 0.5 - cx) / k, -(y + 0.5 - cy) / k];
      // The point of the LED's top seen there, and where that sight leaves through the window.
      const [a, b] = [(u * up[1] - v * right[1]) / det, (v * right[0] - u * up[0]) / det];
      if (Math.hypot(a, b) > at.r - edge) continue;
      if (Math.hypot(a + out[0] * lift, b + out[1] * lift) > at.window - edge) continue;
      pixels.push(y * img.width + x);
    }
  }
  if (pixels.length < 12) throw new Error(`only ${pixels.length} pixels of the LED are seen`);
  return pixels;
}

export function mean(img, pixels) {
  const sum = [0, 0, 0];
  for (const i of pixels) for (let k = 0; k < 3; k += 1) sum[k] += img.rgb[3 * i + k];
  return sum.map((v) => v / pixels.length);
}

/** Amber, as the lit LED is painted; grey, as the unlit one is; or neither. */
export function hue([r, g, b]) {
  if (r > 200 && g > 120 && g < r && b < 90 && r - b > 150) return 'lit';
  return Math.max(r, g, b) - Math.min(r, g, b) < 40 && r < 170 ? 'dark' : null;
}

/** Whether the LED is lit in `png`, by its colour alone: for a dock there is no reference of. */
export function look(png, spec, view, on) {
  const img = decode(png);
  const colour = mean(img, patch(img, spec, view, on));
  const seen = hue(colour);
  if (!seen) throw new Error(`the LED is neither amber nor grey: ${colour.map(Math.round)}`);
  return seen === 'lit';
}

/** How far the patch is from the same patch of another picture: 0 to 255, over its pixels. */
const apart = (a, b, pixels) => pixels.reduce((s, i) => s + Math.max(...[0, 1, 2].map((k) => Math.abs(a.rgb[3 * i + k] - b.rgb[3 * i + k]))), 0) / pixels.length;

/** Two pictures of reference, one lit and one dark, taken from one place of one dock. */
export class Reference {
  /** Those kept beside the scenarios, of a dock as it is made: `mcp` from the server, `page` from the page. */
  static async kept(which, spec) {
    const file = (state) => readFile(new URL(`../fixtures/lightdock/led/${which}-${state}.png`, import.meta.url));
    const where = { mcp: [ISO, SERVER], page: [PAGE, STAGE] }[which];
    return new Reference(await file('lit'), await file('dark'), spec, ...where);
  }

  constructor(lit, dark, spec, view, on) {
    Object.assign(this, { lit: decode(lit), dark: decode(dark), spec, view, on });
    this.pixels = patch(this.lit, spec, view, on);
    const same = patch(this.dark, spec, view, on);
    if (String(same) !== String(this.pixels)) throw new Error('the two pictures of reference are not of one view');
    for (const which of ['lit', 'dark']) {
      if (hue(mean(this[which], this.pixels)) !== which) throw new Error(`the ${which} picture of reference is not ${which}`);
    }
  }

  /**
   * Whether the LED is lit in `png`. Thrown out where the picture is of another size or view, or
   * where the patch is neither the one nor the other.
   */
  read(png) {
    const img = decode(png);
    if (img.width !== this.lit.width || img.height !== this.lit.height) throw new Error(`the picture is ${img.width} × ${img.height}, not as the reference`);
    const here = new Set(patch(img, this.spec, this.view, this.on));
    const pixels = this.pixels.filter((i) => here.has(i));
    // Another machine may draw an edge a pixel over, and no more.
    if (pixels.length < 0.75 * Math.max(here.size, this.pixels.length)) throw new Error('the dock stands elsewhere than in the reference');
    const colour = mean(img, pixels);
    const [toLit, toDark] = [apart(img, this.lit, pixels), apart(img, this.dark, pixels)];
    const seen = toLit < 12 && toDark > 60 ? 'lit' : toDark < 12 && toLit > 60 ? 'dark' : null;
    const round = (v) => Math.round(v * 10) / 10;
    const told = { colour: colour.map(round), toLit: round(toLit), toDark: round(toDark), pixels: pixels.length };
    if (!seen || hue(colour) !== seen) throw new Error(`the LED is neither lit nor dark: ${JSON.stringify(told)}`);
    return { lit: seen === 'lit', ...told };
  }

  /** The picture with its LED painted as that of the lit or the dark reference. */
  repainted(png, which) {
    const img = decode(png);
    for (const i of this.pixels) this[which].rgb.copy(img.rgb, 3 * i, 3 * i, 3 * i + 3);
    return encode(img);
  }
}
