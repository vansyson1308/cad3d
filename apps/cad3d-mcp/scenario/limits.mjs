// How long a project of declared parts takes and how much is said of it, as it grows, and what is
// answered past the limits. Figures of the machine this runs on, to be told with its name.
//
//   node cad3d-mcp/scenario/limits.mjs [REPORT.json]
//
// Each size is made, examined, measured and drawn by the real server, with nothing kept from the size
// before. It ends with 1 where a size within the limits is refused, or one past them is not.

import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { cpus, platform, tmpdir } from 'node:os';
import { join } from 'node:path';

import { Client } from './client.mjs';

const schema = 'hsa.parametric-model/v1';
const row = (n, by, gap) => Array.from({ length: n }, (_, k) => [(k % by) * gap, Math.floor(k / by) * gap]);

/** A plate with `n` round holes, each a tool of one cut, and a pin in each hole. */
function drilled(n) {
  const at = row(n, 12, 20);
  const [wide, deep] = [12 * 20, Math.ceil(n / 12) * 20];
  const rim = { polygon: [[-10, -10], [wide - 10, -10], [wide - 10, deep - 10], [-10, deep - 10]] };
  const holes = at.map((p, k) => [`h${k}`, { plane: { origin: [...p, 0] }, loops: { hole: { circle: { diameter: 8 } } } }]);
  return {
    schema,
    parameters: { thick: { kind: 'length', value: 10 } },
    parts: {
      plate: {
        profiles: { rim: { loops: { rim } }, ...Object.fromEntries(holes) },
        features: {
          block: { op: 'extrude', profile: 'rim', to: { param: 'thick' } },
          ...Object.fromEntries(holes.map(([id]) => [id, { op: 'extrude', profile: id, from: -1, to: { add: [{ param: 'thick' }, { mm: 1 }] } }])),
          holed: { op: 'cut', from: 'block', tools: holes.map(([id]) => id) },
        },
        body: 'holed',
      },
      pin: { profiles: { disc: { loops: { rim: { circle: { diameter: 7.5 } } } } }, features: { rod: { op: 'extrude', profile: 'disc', to: 30 } }, body: 'rod' },
    },
    occurrences: { plate: { part: 'plate' }, ...Object.fromEntries(at.map((p, k) => [`pin${k}`, { part: 'pin', place: [{ translate: [...p, 0] }] }])) },
  };
}

/** A ring of `n` holes made by one pattern, with a sleeve in each. */
function ring(n) {
  const r = Math.max(30, (n * 12) / (2 * Math.PI));
  const axis = { direction: [0, 0, 1] };
  const step = { div: [{ deg: 360 }, { param: 'n' }] };
  return {
    schema,
    parameters: { n: { kind: 'count', value: n }, r: { kind: 'length', value: Math.ceil(r) } },
    parts: {
      disc: {
        profiles: { rim: { loops: { rim: { circle: { diameter: { mul: [2, { add: [{ param: 'r' }, { mm: 10 }] }] } } } } }, hole: { plane: { origin: [{ param: 'r' }, 0, 0] }, loops: { rim: { circle: { diameter: 8.4 } } } } },
        features: { block: { op: 'extrude', profile: 'rim', to: 8 }, hole: { op: 'extrude', profile: 'hole', from: -1, to: 9 }, holes: { op: 'circular_pattern', of: 'hole', axis, count: { param: 'n' }, step }, holed: { op: 'cut', from: 'block', tools: ['holes'] } },
        body: 'holed',
      },
      sleeve: { profiles: { rim: { loops: { out: { circle: { diameter: 8 } }, in: { circle: { diameter: 4 } } } } }, features: { tube: { op: 'extrude', profile: 'rim', to: 14 } }, body: 'tube' },
    },
    occurrences: { disc: { part: 'disc' }, sleeve: { part: 'sleeve', place: [{ translate: [{ param: 'r' }, 0, 0] }], pattern: { axis, count: { param: 'n' }, step } } },
  };
}

const data = await mkdtemp(join(tmpdir(), 'cad3d-limits-'));
const agent = await Client.start(data, 'giới hạn');
const timed = async (tool, args) => {
  const from = performance.now();
  const said = await agent.call(tool, args);
  const milliseconds = Math.round(performance.now() - from);
  const { images, ...words } = said;
  return { said, milliseconds, bytes: Buffer.byteLength(JSON.stringify(words)), pictures: images.reduce((n, p) => n + p.length, 0) };
};
try {
  const sizes = [];
  for (const [what, model] of [
    ...[8, 32, 64, 127].map((n) => [`ring of ${n}`, ring(n)]),
    ...[8, 32, 62].map((n) => [`${n} holes and pins, one by one`, drilled(n)]),
  ]) {
    const made = await timed('cad_create_model', { name: what, model });
    assert.equal(made.said.status, 'ready', `${what}: ${JSON.stringify(made.said.evaluation?.problems)}`);
    const project = made.said.project;
    const measured = await timed('cad_evaluate', { project, measure: true });
    const drawn = await timed('cad_preview', { project, views: ['iso'], width: 1200 });
    sizes.push({
      what,
      solids: made.said.evaluation.assembly.solids,
      modelBytes: Buffer.byteLength(JSON.stringify(model)),
      create: { milliseconds: made.milliseconds, answerBytes: made.bytes },
      measure: { milliseconds: measured.milliseconds, answerBytes: measured.bytes },
      picture: { milliseconds: drawn.milliseconds, pngBytes: drawn.pictures },
    });
    const s = sizes.at(-1);
    console.log(`${what.padEnd(32)} ${String(s.solids).padStart(4)} solids  model ${String(s.modelBytes).padStart(6)} B  create ${String(s.create.milliseconds).padStart(6)} ms ${String(s.create.answerBytes).padStart(6)} B  measure ${String(s.measure.milliseconds).padStart(6)} ms ${String(s.measure.answerBytes).padStart(6)} B  picture ${String(s.picture.milliseconds).padStart(5)} ms`);
  }
  const tools = await agent.ask('tools/list');
  const can = await agent.ask('tools/call', { name: 'cad_capabilities', arguments: {} });
  const fixed = { toolsListBytes: Buffer.byteLength(JSON.stringify(tools)), capabilitiesBytes: Buffer.byteLength(can.content[0].text) };
  console.log(fixed);

  const past = [];
  for (const [what, model] of [
    ['129 copies in one pattern', ring(129)],
    ['128 sleeves and the disc, 129 placed parts', ring(128)],
    ['65 occurrences', drilled(64)],
    ['a coordinate past 1000 mm', { ...ring(8), parameters: { n: { kind: 'count', value: 8 }, r: { kind: 'length', value: 1500 } } }],
  ]) {
    const e = await agent.refused('cad_create_model', { name: what, model });
    past.push({ what, code: e.code, problems: [...new Set(e.problems?.map((p) => p.code))] });
    console.log(`${what}: ${e.code} ${past.at(-1).problems}`);
  }
  if (process.argv[2]) await writeFile(process.argv[2], `${JSON.stringify({ on: platform(), processor: cpus()[0]?.model, threads: cpus().length, ...fixed, sizes, past }, null, 2)}\n`);
} finally {
  agent.child.kill('SIGKILL');
  await agent.gone;
  await rm(data, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
