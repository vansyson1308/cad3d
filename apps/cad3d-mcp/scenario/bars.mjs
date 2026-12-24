// Which bars of a digit are seen with their light side up in a picture of it, taken from above or
// from the three quarters it is presented from, told from its pixels and the digit's figures alone.
//
// Where each bar lies is worked out here: the figures give the outline of the tray, the picture
// shows it, and the two together give the scale and the middle. Neither the words written on the
// picture nor what the server says of it are read, and no mask is worked out from a digit.

import { decode, encode, mean, outline } from './led.mjs';

export const NAMES = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];
/** Where the ground is seen, on the page's stage and in a picture of the server's. */
export const GROUND = [2, 240];

/** A way to look at the digit: turned by `yaw` about z, then tipped by `pitch` from straight above. */
const eye = (yaw, pitch) => {
  const [c, n, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
  return { right: [c, n, 0], up: [-n * cp, c * cp, sp] };
};
/** From above, as it is checked, and the three quarters it is presented from. */
export const VIEWS = { top: eye(0, 0), show: eye(-0.32, 0.7) };

/** Where the figures put the seven bars, from the middle of the tray, and how large that is. */
export function laid({ bar, tray }) {
  // The lines the bars lie on meet at the digit's corners, and each point stops half of `gap` short
  // of its corner. This is how far a bar's middle lies from one.
  const half = (bar.length + bar.gap) / 2;
  const middles = [[0, 2 * half], [half, half], [half, -half], [0, -2 * half], [-half, -half], [-half, half], [0, 0]];
  const side = 2 * (tray.side + tray.wall) + bar.width;
  // The rim is level with the sides of the bars at rest.
  return { middles, wide: 2 * half + side, high: 4 * half + side, rim: bar.thickness / 2, bottom: -tray.depth - tray.floor };
}

/** The pixels well inside each bar, clear of its edges. */
function patches(img, spec, { view = VIEWS.top, ...on }) {
  const box = outline(img, on);
  const { middles, wide, high, rim, bottom } = laid(spec);
  const [u, v] = [view.right, view.up].map((way) => (x, y, z) => way[0] * x + way[1] * y + way[2] * z);
  // How far the tray reaches across the picture and up it, as it is looked at.
  const reach = (of) => {
    const all = [-1, 1].flatMap((i) => [-1, 1].flatMap((j) => [bottom, rim].map((z) => of((i * wide) / 2, (j * high) / 2, z))));
    return [Math.min(...all), Math.max(...all)];
  };
  const [[u0, u1], [v0, v1]] = [reach(u), reach(v)];
  const [kx, ky] = [(box.x1 - box.x0) / (u1 - u0), (box.y1 - box.y0) / (v1 - v0)];
  if (Math.abs(kx / ky - 1) > 0.02) throw new Error(`this is not the digit of these figures seen that way: ${kx.toFixed(3)} px a mm across, ${ky.toFixed(3)} up`);
  const k = (kx + ky) / 2;
  const at = (x, y, z) => [(box.x0 + box.x1) / 2 + k * (u(x, y, z) - (u0 + u1) / 2), (box.y0 + box.y1) / 2 - k * (v(x, y, z) - (v0 + v1) / 2)].map(Math.floor);
  const step = 0.5 / k;
  return middles.map(([x, y], i) => {
    const lies = [0, 3, 6].includes(i);
    const [rx, ry] = [lies ? 0.3 * spec.bar.length : 0.3 * spec.bar.width, lies ? 0.3 * spec.bar.width : 0.3 * spec.bar.length];
    const out = new Set();
    for (let dy = -ry; dy <= ry; dy += step) {
      for (let dx = -rx; dx <= rx; dx += step) {
        const [px, py] = at(x + dx, y + dy, rim);
        out.add(py * img.width + px);
      }
    }
    return [...out];
  });
}

/** Amber, as the light side is painted; near black, as the dark one is; or neither. */
export function side([r, g, b]) {
  if (r > 170 && g > 110 && g < r && b < 110 && r - b > 110) return 'light';
  return Math.max(r, g, b) - Math.min(r, g, b) < 40 && r < 90 ? 'dark' : null;
}

/** The mask seen in `png`, with the colour of each bar. Thrown out where a bar is neither. */
export function seen(png, spec, on = { ground: GROUND }) {
  const img = decode(png);
  let mask = 0;
  const colours = {};
  patches(img, spec, on).forEach((pixels, i) => {
    const colour = mean(img, pixels).map(Math.round);
    const which = side(colour);
    // A bar half one and half the other has a mean between the two; one pixel over an edge has not.
    if (!which) throw new Error(`bar ${NAMES[i]} shows neither side: ${colour}`);
    if (which === 'light') mask |= 1 << i;
    colours[NAMES[i]] = colour;
  });
  return { mask, colours };
}

/** The picture with its bars painted as `mask` has them, and nothing else in it changed. */
export function repainted(png, spec, mask, on = { ground: GROUND }) {
  const img = decode(png);
  patches(img, spec, on).forEach((pixels, i) => {
    for (const p of pixels) img.rgb.set((mask >> i) & 1 ? [255, 184, 28] : [58, 66, 78], 3 * p);
  });
  return encode(img);
}
