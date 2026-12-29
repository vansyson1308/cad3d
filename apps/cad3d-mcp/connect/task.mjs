// A mechanism to be made, for the checks that need a call which takes a while: two strokes in one turn
// of one shaft. The figures are of no product.

const UP = 2.5;
const [A, B, C, D, E] = [[-4, -2], [-2, 2], [0, 1], [1, -1], [4, 1]];
const ROWS = [
  [30, [...A, 0], 'lower'],
  [60, [...B, 0], 'draw'],
  [90, [...C, 0], 'draw'],
  [120, [...C, UP], 'lift'],
  [150, [...D, UP], 'travel'],
  [180, [...D, 0], 'lower'],
  [210, [...E, 0], 'draw'],
  [240, [...E, UP], 'lift'],
  [330, [...A, UP], 'travel'],
  [360, [...A, UP], 'dwell'],
];

const round = (v) => Number(v.toFixed(3));
/**
 * A target of `hsa.path-target/v1`, the strokes `by` mm aside: the workbench remembers the solids it
 * has made, so that the very same task a second time takes no while at all.
 */
export const task = (by = 0) => ({
  schema: 'hsa.path-target/v1',
  title: 'Hai nét của phép kiểm',
  frame: 'khung',
  tool: 'dau',
  units: { length: 'mm', angle: 'deg' },
  turn: 'ccw_seen_from_plus_z',
  law: 'poly345',
  start: { angle: 0, at: [round(A[0] + by), A[1], UP] },
  segments: ROWS.map(([to, at, kind], k) => ({ id: `doan_${k + 1}`, kind, to, at: [round(at[0] + by), at[1], at[2]] })),
  levels: { drawing: 0, clear: 2 },
});
