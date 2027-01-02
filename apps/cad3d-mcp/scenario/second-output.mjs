// A second thing driven by the shaft that already draws a way: under the base an eccentric disc on the
// same shaft pushes a roller, and with it a slide in a guide of its own. Drawn and declared by hand,
// as whoever asks for such a thing has to; no program works it out. What is told here of where the
// slide has to be comes from the eccentric alone: one of throw e and radius R under a roller of radius
// r stands at s = e cos(a) + sqrt((R + r)^2 - e^2 sin(a)^2) from the shaft.

export const [THROW, DISC, ROLLER] = [5, 15, 4];
/** Where the slide has to be at `deg` of the shaft, mm from its axis. */
export const due = (deg) => {
  const a = (deg * Math.PI) / 180;
  return THROW * Math.cos(a) + Math.sqrt((DISC + ROLLER) ** 2 - (THROW * Math.sin(a)) ** 2);
};
/** How low the second layer lies under the axis' origin, mm. */
const LOW = -20;

/** All that is put into the mechanism, by its place in the model, and what of it there was before. */
export const ADDED = [
  'motion.contacts.axle_aux', 'motion.contacts.key_aux',
  'motion.joints.axle_aux', 'motion.joints.guide_aux', 'motion.joints.key_aux', 'motion.joints.push_aux',
  'motion.probes.phu',
  'occurrences.aux_cam', 'occurrences.aux_roller', 'occurrences.aux_slide',
  'parts.aux_cam', 'parts.aux_slide',
  'parts.frame.features.aux_block', 'parts.frame.features.way_aux',
  'parts.frame.profiles.aux_block', 'parts.frame.profiles.way_aux',
];
export const ALTERED = ['parts.frame.features.all.of', 'parts.frame.features.made.tools', 'parts.shaft.features.bar.from'];

/** `model` with that second output. */
export function withAux(model) {
  const made = structuredClone(model);
  const { parts, occurrences: placed, motion } = made;
  const [x, y] = placed.shaft.place[0].translate;
  // The shaft goes on through the disc under the base.
  parts.shaft.features.bar.from = -35;
  const box = (a, b, c, d) => ({ loops: { edge: { polygon: [[a, b], [c, b], [c, d], [a, d]] } } });
  const round = (cx, diameter) => ({ circle: { center: [cx, 0], diameter } });
  parts.aux_cam = { title: 'Đĩa lệch tâm phụ', body: 'disc', profiles: { disc: { loops: { wall: round(THROW, 2 * DISC), bore: round(0, 10) } } }, features: { disc: { op: 'extrude', profile: 'disc', to: 6 } } };
  const s0 = due(0);
  parts.aux_slide = {
    title: 'Con trượt phụ',
    body: 'made',
    profiles: { bar: box(s0 - 5, -5, 75, 5), pin: { loops: { edge: round(s0, 4) } } },
    features: { bar: { op: 'extrude', profile: 'bar', from: 7.5, to: 15.5 }, pin: { op: 'extrude', profile: 'pin', from: 0.5, to: 8.5 }, made: { op: 'union', of: ['bar', 'pin'] } },
  };
  const { frame } = parts;
  Object.assign(frame.profiles, { aux_block: box(x + 40, -12, x + 53, 12), way_aux: box(x + 39, -5.1, x + 54, 5.1) });
  Object.assign(frame.features, { aux_block: { op: 'extrude', profile: 'aux_block', from: -15, to: 1 }, way_aux: { op: 'extrude', profile: 'way_aux', from: LOW + 7.4, to: LOW + 15.6 } });
  frame.features.all.of.push('aux_block');
  frame.features.made.tools.push('way_aux');
  const stands = (part, dx, title) => ({ part, title, place: [{ translate: [x + dx, y, LOW] }] });
  Object.assign(placed, { aux_cam: stands('aux_cam', 0, 'Đĩa lệch tâm phụ'), aux_roller: stands('roller', s0, 'Con lăn phụ'), aux_slide: stands('aux_slide', 0, 'Con trượt phụ') });
  const along = { axis: [1, 0, 0], x: [0, 1, 0] };
  Object.assign(motion.joints, {
    key_aux: { type: 'fixed', title: 'Đĩa phụ gắn cứng trên trục', base: { on: 'shaft' }, moving: { on: 'aux_cam' } },
    axle_aux: { type: 'fixed', title: 'Con lăn phụ gắn cứng trên chốt', base: { on: 'aux_slide' }, moving: { on: 'aux_roller' } },
    guide_aux: { type: 'prismatic', title: 'Con trượt phụ chạy trong khối dẫn', base: { on: 'khung', origin: [x, y, LOW], ...along }, moving: { on: 'aux_slide', ...along } },
    push_aux: { type: 'cam_roller', title: 'Đĩa phụ đẩy con lăn; có gì đó luôn ép chúng vào nhau', kept: 'ideal_return', cam: { on: 'aux_cam', origin: [0, 0, 3] }, roller: { on: 'aux_roller', origin: [0, 0, 3] }, radius: { param: 'roller_r' }, maxPressureAngle: { param: 'pressure_max' } },
  });
  const hold = (between, on, radius, title) => ({ between, depth: 0.001, region: { on, radius, from: -0.5, to: 6.5 }, title });
  Object.assign(motion.contacts, { key_aux: hold(['aux_cam', 'shaft'], 'aux_cam', 5.5, 'Lỗ đĩa phụ ôm trục'), axle_aux: hold(['aux_roller', 'aux_slide'], 'aux_roller', 2.5, 'Lỗ con lăn phụ ôm chốt') });
  motion.probes.phu = { title: 'Đầu ra phụ', on: 'aux_slide', in: 'khung', point: [s0, 0, 0] };
  return made;
}
