// The light exercise that Mạch Lab and CAD share, at the thresholds 40 and 60: on below the one, off at
// the other or above it, and in between as it was, from dark. What is expected is written down here, on
// the side of the checks, and never told to the programs. A trace that agrees with this table was not
// thereby made by any firmware: only one that Mạch Lab's own server ran is that.

import assert from 'node:assert/strict';

export const [ON_BELOW, OFF_AT] = [40, 60];

export const SERIES = [
  { samples: [80, 51, 20, 51, 80], outputs: [0, 0, 1, 1, 0] },
  { samples: [80, 40, 39, 40, 59, 60, 59], outputs: [0, 0, 1, 1, 1, 0, 0] },
  { samples: [60, 39, 59, 60, 40, 39, 60], outputs: [0, 1, 1, 0, 0, 1, 0] },
];

/** The rule itself, worked out anew: what the table has to agree with. */
export function byRule(samples) {
  let on = 0;
  return samples.map((v) => (on = v < ON_BELOW ? 1 : v >= OFF_AT ? 0 : on));
}

/**
 * That `outputs` are those of the table for `samples`. How many there are is held first, on both sides:
 * a list that ends early agrees with every element of it that is there.
 */
export function agrees({ samples, outputs }) {
  const row = SERIES.find((s) => s.samples.length === samples.length && s.samples.every((v, k) => v === samples[k]));
  assert.ok(row, `the table has no series ${JSON.stringify(samples)}`);
  assert.equal(outputs.length, samples.length, `${samples.length} samples and ${outputs.length} outputs`);
  assert.equal(row.outputs.length, outputs.length);
  for (const [k, on] of row.outputs.entries()) assert.equal(outputs[k], on, `sample ${k + 1}: light ${samples[k]}`);
  return row;
}
