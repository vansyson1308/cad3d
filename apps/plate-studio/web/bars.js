// How the seven bars of a digit stand: which way each has turned by its bit, and where that puts it.

export const NAMES = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];

/** Whether bar `k` shows its light side under `mask`. */
export const lit = (mask, k) => (mask >> k) % 2 === 1;
export const letters = (mask) => NAMES.filter((_, k) => lit(mask, k)).join('') || 'không thanh nào';

/**
 * How far each bar has turned from its light side, in degrees, `turn` of 180 on its way from the
 * mask `before` to `mask`: a bar that goes dark goes over, and one that lights comes back the way
 * it went. With nothing before, every bar stands as `mask` has it.
 */
export function pose(before, mask, turn) {
  return NAMES.map((_, k) => {
    const [was, is] = [lit(before ?? mask, k), lit(mask, k)];
    if (was === is) return is ? 0 : 180;
    return is ? 180 - turn : turn;
  });
}

/**
 * The placement of a bar whose own length runs along x, as a viewer takes it, column by column:
 * turned right-handed by `degrees` about its axis `through` a point `along` x or y.
 */
export function place({ through: [x, y, z], along }, degrees) {
  const right = { 0: [0, 1], 90: [1, 0], 180: [0, -1] }[degrees];
  const [s, c] = right ?? [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)];
  const turned = along === 'x' ? [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0] : [0, 1, 0, 0, -c, 0, s, 0, s, 0, c, 0];
  return [...turned, x, y, z, 1];
}

/** How far into a turn of slow ends it has got that has gone `part` of the way, both 0 to 1. */
export const eased = (x) => x * x * (3 - 2 * x);
export const into = (part) => 0.5 - Math.sin(Math.asin(1 - 2 * part) / 3);
