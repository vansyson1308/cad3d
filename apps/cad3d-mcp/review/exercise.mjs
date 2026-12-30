// One project of each kind, and a call for every tool of the CAD side on them: what each has to be given
// to do its work, and what makes it refuse. The checks of what a tool does, and the table of what it
// sends, both go through these, so that no tool is spoken of that was not called.

import { sha256 } from '../connect/store.mjs';
import { task } from '../connect/task.mjs';

const block = (title, x, y, z) => ({ title, profiles: { p: { loops: { edge: { polygon: [[0, 0], [x, 0], [x, y], [0, y]] } } } }, features: { p: { op: 'extrude', profile: 'p', from: 0, to: z } }, body: 'p' });
/** Two blocks, the one on the other: the smallest model with more than one part. The figures are of no product. */
export const MODEL = {
  schema: 'hsa.parametric-model/v1',
  parameters: { L: { kind: 'length', value: 40, title: 'Dài đế' } },
  parts: { base: block('Đế', { param: 'L' }, 20, 5), cap: block('Nắp', 20, 20, 5) },
  occurrences: { base: { part: 'base' }, cap: { part: 'cap', place: [{ translate: [0, 0, 5] }] } },
};

/** What the tools of Mạch Lab make for the CAD side to read. `call` is any side that has them. */
export async function tracesOf(call, samples = [80, 51, 20, 51, 80]) {
  const { presets } = await call('lab_list_presets', {});
  const preset = presets.find((p) => p.onBelow === 40 && p.offAtOrAbove === 60);
  if (!preset) throw new Error('Mạch Lab has no preset 40/60');
  const light = await call('lab_export_trace', { preset: preset.id, samples });
  const segment = await call('lab_export_segment_trace', { digits: [8, 0] });
  for (const t of [light, segment]) if (sha256(Buffer.from(t.text)) !== t.sha256) throw new Error('Mạch Lab gives a digest that is not of its text');
  return { light: { text: light.text, sha256: light.sha256 }, segment: { text: segment.text, sha256: segment.sha256 } };
}

/** The calls that make: one project of each kind and the two traces. `named(kind)` gives the names. */
export const MAKERS = (traces, named) => [
  ['cad_create_plate', { name: named('plate') }],
  ['cad_create_lightdock', { name: named('lightdock') }],
  ['cad_create_digit', { name: named('digit') }],
  ['cad_create_model', { name: named('model'), model: MODEL }],
  ['cad_path_synthesize', { name: named('path'), target: task() }],
  ['cad_import_light_trace', { json: traces.light.text, sha256: traces.light.sha256 }],
  ['cad_import_segment_trace', { json: traces.segment.text, sha256: traces.segment.sha256 }],
];

/** Runs `MAKERS` and tells what came of each, by the name of its tool. */
export async function makeAll(call, traces, named = (kind) => `Thử ${kind}`) {
  const made = {};
  for (const [tool, args] of MAKERS(traces, named)) made[tool] = await call(tool, args);
  return made;
}

/** A call for each tool that is told to read only, on what `makeAll` has made. */
export const READ_CALLS = (made) => {
  const [plate, dock, digit, model, path] = ['cad_create_plate', 'cad_create_lightdock', 'cad_create_digit', 'cad_create_model', 'cad_path_synthesize'].map((t) => made[t].project);
  return [
    ['cad_capabilities', {}],
    ['cad_list_projects', {}],
    ...[plate, dock, digit, model, path].flatMap((project) => [['cad_open', { project }], ['cad_open', { project, brief: true }], ['cad_evaluate', { project }], ['cad_preview', { project }]]),
    ['cad_search', { project: plate }],
    ['cad_light_frame', { project: dock, trace: made.cad_import_light_trace.trace, sample: 4 }],
    ['cad_digit_frame', { project: digit, trace: made.cad_import_segment_trace.trace, sample: 1 }],
    ['cad_motion_solve', { project: path, angles: [0, 90] }],
    ['cad_motion_scan', { project: path, from: 0, to: 10, waitSeconds: 20 }],
    ['cad_path_check', { project: path, brief: true }],
  ];
};
