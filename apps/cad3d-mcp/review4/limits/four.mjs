// A made-up mechanism of four bodies: a bed, a disc that turns in it, a pin on the disc, and a slide with a
// slot that the pin moves to and fro. It is nobody's product and was drawn for this folder. From it come
// the same mechanism with the pin left out, once with its joint kept and once without, and one whose pin
// hangs in the air above the disc. Each is there under two sets of names, so that nothing can hang on them.
//
// The way of the slide is a closed form: x = R·cos(angle), R being where the pin stands on the disc.

export const R = 12;
export const AIR = 1; // mm between the disc and the pin that hangs
const [PIN, PLAY, SLOT, HALF, REACH, SIDE] = [6, 0.2, 15, 7, 28, 0.1];
const Z = { bed: 5, disc: [5.2, 8.2], slide: [8.4, 12.4], pin: 12.6 };
/** Where the pin of a variant begins, seen from below: on the disc, or above it. Null where there is none. */
export const bottomOf = (variant) => ({ full: Z.disc[1], 'pin-in-the-air': Z.disc[1] + AIR })[variant] ?? null;
/** A thin rod on the axis of the pin, as high as the slide: what it shares with a body tells whether there is material. */
export const FEELER = { diameter: 1, from: Z.slide[0], to: Z.slide[1] };

export const NAMES = {
  first: { bed: 'de', disc: 'dia', pin: 'chot', slide: 'truot', bearing: 'o_truc', guide: 'ray', seat: 'gan_chot', drive: 'chot_trong_ranh', probe: 'giua_ranh' },
  second: { bed: 'k7', disc: 'm2', pin: 'x9', slide: 'b4', bearing: 'j1', guide: 'j2', seat: 'j3', drive: 'j4', probe: 'p1' },
};
export const VARIANTS = {
  full: 'đủ bốn vật, chốt gắn trên đĩa và nằm trong rãnh',
  'pin-left-out': 'bỏ hẳn chốt, khớp chốt trong rãnh vẫn khai, nay đứng trên đĩa',
  'pin-and-joint-left-out': 'bỏ chốt và bỏ luôn khớp của nó',
  'pin-in-the-air': `chốt còn đó nhưng cách mặt đĩa ${AIR} mm, vẫn khai là gắn cứng`,
};

const box = (x0, y0, x1, y1) => ({ loops: { edge: { polygon: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] } } });
const round = (diameter, center = [0, 0]) => ({ loops: { edge: { circle: { center, diameter } } } });
const up = (profile, from, to) => ({ op: 'extrude', profile, from, to });

/** The model of `variant` under the names `names`, with a feeler on the axis of the pin where `feeler`. */
export function four(variant, names = NAMES.first, { feeler = false } = {}) {
  const n = names;
  const bottom = bottomOf(variant);
  const pinned = bottom !== null;
  const wide = PIN + PLAY;
  const rail = HALF + SIDE;
  const parts = {
    [n.bed]: {
      title: n.bed,
      profiles: { plate: box(-50, -40, 50, 40), bore: round(10.2), high: box(-50, REACH + SIDE, 50, 36), low: box(-50, -36, 50, -REACH - SIDE) },
      features: { plate: up('plate', 0, Z.bed), high: up('high', 0, Z.slide[1]), low: up('low', 0, Z.slide[1]), all: { op: 'union', of: ['plate', 'high', 'low'] }, bore: up('bore', -1, Z.bed + 1), bored: { op: 'cut', from: 'all', tools: ['bore'] } },
      body: 'bored',
    },
    [n.disc]: {
      title: n.disc,
      profiles: { journal: round(10), disc: round(34) },
      features: { journal: up('journal', 0, Z.disc[0]), disc: up('disc', ...Z.disc), all: { op: 'union', of: ['journal', 'disc'] } },
      body: 'all',
    },
    [n.slide]: {
      title: n.slide,
      profiles: { plate: box(-rail + SIDE, -REACH, rail - SIDE, REACH), middle: box(-wide / 2, -SLOT, wide / 2, SLOT), low: round(wide, [0, -SLOT]), high: round(wide, [0, SLOT]) },
      features: { plate: up('plate', 0, Z.slide[1] - Z.slide[0]), middle: up('middle', -1, 5), low: up('low', -1, 5), high: up('high', -1, 5), slotted: { op: 'cut', from: 'plate', tools: ['middle', 'low', 'high'] } },
      body: 'slotted',
    },
    ...(pinned && { [n.pin]: { title: n.pin, profiles: { round: round(PIN) }, features: { rod: up('round', bottom, Z.pin) }, body: 'rod' } }),
    ...(feeler && { feeler: { title: 'que dò', profiles: { round: round(FEELER.diameter) }, features: { rod: up('round', FEELER.from, FEELER.to) }, body: 'rod' } }),
  };
  const occurrences = {
    [n.bed]: { part: n.bed },
    [n.disc]: { part: n.disc },
    ...(pinned && { [n.pin]: { part: n.pin, place: [{ translate: [R, 0, 0] }] } }),
    [n.slide]: { part: n.slide, place: [{ translate: [R, 0, Z.slide[0]] }] },
    ...(feeler && { feeler: { part: 'feeler', place: [{ translate: [R, 0, 0] }] } }),
  };
  // Without joints the feeler is all that is asked for.
  if (feeler) return { schema: 'hsa.parametric-model/v1', parameters: {}, parts, occurrences };
  const joints = {
    [n.bearing]: { type: 'revolute', base: { on: n.bed }, moving: { on: n.disc } },
    [n.guide]: { type: 'prismatic', min: -14.5, max: 14.5, base: { on: n.bed, origin: [0, 0, Z.slide[0]], axis: [1, 0, 0], x: [0, 1, 0] }, moving: { on: n.slide, axis: [1, 0, 0], x: [0, 1, 0] } },
    ...(pinned && { [n.seat]: { type: 'fixed', base: { on: n.disc }, moving: { on: n.pin } } }),
    ...(variant !== 'pin-and-joint-left-out' && { [n.drive]: { type: 'pin_in_slot', min: -SLOT, max: SLOT, pin: pinned ? { on: n.pin } : { on: n.disc, origin: [R, 0, 0] }, slot: { on: n.slide, x: [0, 1, 0] } } }),
  };
  return { schema: 'hsa.parametric-model/v1', parameters: {}, parts, occurrences, motion: { schema: 'hsa.motion/v1', title: 'Một vòng', ground: [n.bed], joints, driver: { joint: n.bearing, from: 0, to: 360 }, probes: { [n.probe]: { on: n.slide, in: n.bed } } } };
}
