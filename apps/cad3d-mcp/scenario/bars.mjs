// Which bars of a digit are seen with their light side up in a picture taken from above, told from
// its pixels and the digit's figures alone.
//
// Where each bar lies is worked out here: the figures give the outline of the tray, the picture
// shows it, and the two together give the scale and the middle. Neither the words written on the
// picture nor what the server says of it are read, and no mask is worked out from a digit.

import { decode, encode, mean, outline } from './led.mjs';

export const NAMES = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];
/** Where the ground is seen, on the page's stage and in a picture of the server's. */
export const GROUND = [2, 240];

/** Where the figures put the seven bars, from the middle of the tray, and how large that is. */
export function laid({ bar, tray }) {
  // The lines the bars lie on meet at the digit's corners, and each point stops half of `gap` short
  // of its corner. This is how far a bar's middle lies from one.
  const half = (bar.length + bar.gap) / 2;
  const middles = [[0, 2 * half], [half, half], [half, -half], [0, -2 * half], [-half, -half], [-half, half], [0, 0]];
  const side = 2 * (tray.side + tray.wall) + bar.width;
  return { middles, wide: 2 * half + side, high: 4 * half + side };
}

/** The pixels well inside each bar, clear of its edges. */
function patches(img, spec, on) {
  const box = outline(img, on);
  const { middles, wide, high } = laid(spec);
  const [kx, ky] = [(box.x1 - box.x0) / wide, (box.y1 - box.y0) / high];
  if (Math.abs(kx / ky - 1) > 0.02) throw new Error(`this is not the digit of these figures from above: ${kx.toFixed(3)} px a mm across, ${ky.toFixed(3)} up`);
  const k = (kx + ky) / 2;
  const [mx, my] = [(box.x0 + box.x1) / 2, (box.y0 + box.y1) / 2];
  return middles.map(([x, y], i) => {
    const lies = [0, 3, 6].includes(i);
    const [rx, ry] = [lies ? 0.3 * spec.bar.length : 0.3 * spec.bar.width, lies ? 0.3 * spec.bar.width : 0.3 * spec.bar.length];
    const [cx, cy] = [mx + k * x, my - k * y];
    const out = [];
    for (let py = Math.ceil(cy - k * ry); py < cy + k * ry; py += 1) for (let px = Math.ceil(cx - k * rx); px < cx + k * rx; px += 1) out.push(py * img.width + px);
    return out;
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
