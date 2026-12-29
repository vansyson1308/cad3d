// What each tool may do, by the kind of project, as this version of the CAD side has it. The checks
// hold it against the server: against what each tool is told to be, and against what it does.
//
//   read      tells something, and changes nothing in the store
//   preview   draws or works out something from what is there, and changes nothing
//   propose   puts a proposal beside the project: the draft, its version and its code stay
//   draft     writes: a new project, the draft of one, or a trace that was handed over
//   keep      makes a revision or a package. For the kinds in `approved` a person approves first, on
//             the page, and no tool can

const ALL = ['plate', 'lightdock', 'digit', 'parametric'];
const MOVING = ['parametric'];

export const RIGHTS = {
  cad_capabilities: { does: 'read', kinds: ALL },
  cad_list_projects: { does: 'read', kinds: ALL },
  cad_open: { does: 'read', kinds: ALL },
  cad_compare: { does: 'read', kinds: ALL },
  cad_evaluate: { does: 'preview', kinds: ALL },
  cad_preview: { does: 'preview', kinds: ALL },
  cad_search: { does: 'preview', kinds: ['plate'] },
  cad_light_frame: { does: 'preview', kinds: ['lightdock'] },
  cad_digit_frame: { does: 'preview', kinds: ['digit'] },
  cad_motion_solve: { does: 'preview', kinds: MOVING },
  cad_motion_scan: { does: 'preview', kinds: MOVING },
  cad_path_check: { does: 'preview', kinds: MOVING },
  cad_propose: { does: 'propose', kinds: ALL },
  cad_create_plate: { does: 'draft', kinds: ['plate'] },
  cad_create_lightdock: { does: 'draft', kinds: ['lightdock'] },
  cad_create_digit: { does: 'draft', kinds: ['digit'] },
  cad_create_model: { does: 'draft', kinds: MOVING },
  cad_path_synthesize: { does: 'draft', kinds: MOVING },
  cad_import_light_trace: { does: 'draft', kinds: ['lightdock'] },
  cad_import_segment_trace: { does: 'draft', kinds: ['digit'] },
  cad_apply: { does: 'draft', kinds: ALL },
  cad_undo: { does: 'draft', kinds: ALL },
  cad_save_revision: { does: 'keep', kinds: ALL, approved: ['plate', 'parametric'] },
  cad_export_verified: { does: 'keep', kinds: ALL, approved: ['plate', 'parametric'] },
  cad_motion_export: { does: 'keep', kinds: MOVING, approved: MOVING },
};

const WRITES = new Set(['draft', 'keep']);

/** Those the exercise with Mạch Lab needs. A server without one of them cannot do it. */
export const NEEDED = ['cad_capabilities', 'cad_list_projects', 'cad_open', 'cad_create_lightdock', 'cad_propose', 'cad_preview', 'cad_apply', 'cad_import_light_trace', 'cad_light_frame'];

/** Those the check that only reads may call. */
export const READERS = Object.keys(RIGHTS).filter((t) => RIGHTS[t].does === 'read');

/** What only a person can do, where, and what a tool that tries is told. */
export const PERSONS = [
  { what: 'Duyệt bản nháp của tấm hoặc của mô hình tham số', kinds: ['plate', 'parametric'], where: 'trang duyệt', codes: ['approval_required', 'stale_approval'] },
  { what: 'Đánh dấu một linh kiện là đã đo trên đồ thật', kinds: ['lightdock', 'digit'], where: 'trang của dự án', codes: ['measuredIsTheUsers'] },
  { what: 'Khóa hoặc mở khóa một phần của thiết kế', kinds: ALL, where: 'trang của dự án', codes: ['locksAreTheUsers', 'locked', 'stepLocked'] },
];

/** Where the tools of a server are not as `RIGHTS` has them: one line for each place. */
export function holdRights(tools, told = null) {
  const wrong = [];
  const have = new Map(tools.map((t) => [t.name, t]));
  if (have.size !== tools.length) wrong.push('a tool is listed twice');
  for (const name of Object.keys(RIGHTS)) if (!have.has(name)) wrong.push(`${name} is missing`);
  for (const t of tools) {
    const r = RIGHTS[t.name];
    if (!r) {
      wrong.push(`${t.name} is not known here`);
      continue;
    }
    const reads = !WRITES.has(r.does);
    if ((t.annotations?.readOnlyHint === true) !== reads) wrong.push(`${t.name} is told to ${reads ? 'write' : 'read only'}`);
    if (t.annotations?.openWorldHint !== false) wrong.push(`${t.name} does not say that it stays on this machine`);
    if (!reads && t.annotations?.destructiveHint !== false) wrong.push(`${t.name} does not say that it destroys nothing`);
    const says = told?.find((x) => x.name === t.name);
    if (told && says?.writes !== !reads) wrong.push(`cad_capabilities says of ${t.name} that it ${says?.writes ? 'writes' : 'does not write'}`);
  }
  return wrong;
}

// A name of an argument by which a tool would take a command, a file to read or a place to write.
const REACHES = /(^|_)(path|file|filename|dir|directory|folder|url|uri|command|cmd|shell|exec|script|code|env|argv?)s?$/i;

// `unlockPaths` names places inside a model, such as `motion.driver`, and nothing on a disk.
const INSIDE = new Set(['unlockPaths']);

/** Every argument of `tools`, however deep, whose name says that it reaches out of the store. */
export function reachesOut(tools) {
  const found = [];
  const look = (tool, schema, at) => {
    if (!schema || typeof schema !== 'object') return;
    for (const [k, v] of Object.entries(schema.properties ?? {})) {
      const here = [...at, k];
      if (!INSIDE.has(k) && REACHES.test(k.replace(/([a-z])([A-Z])/g, '$1_$2'))) found.push(`${tool}: ${here.join('.')}`);
      look(tool, v, here);
    }
    for (const k of ['items', 'additionalProperties']) look(tool, schema[k], [...at, k]);
    for (const k of ['anyOf', 'oneOf', 'allOf']) for (const s of schema[k] ?? []) look(tool, s, at);
    for (const k of ['$defs', 'definitions']) for (const [n, s] of Object.entries(schema[k] ?? {})) look(tool, s, [...at, n]);
  };
  for (const t of tools) look(t.name, t.inputSchema, []);
  return found;
}

const sorted = (v) => (Array.isArray(v) ? v.map(sorted) : v && typeof v === 'object' ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k])])) : v);
/** JSON in which the order of the keys says nothing. */
export const canonical = (v) => JSON.stringify(sorted(v));

const FIELDS = ['title', 'description', 'inputSchema', 'outputSchema', 'annotations'];

/**
 * The tools of a server asked directly beside those that came through a layer in between: a row for
 * each difference. `rename` is how the layer names a tool, where it puts something before the name.
 */
export function difference(direct, through, rename = (n) => n) {
  const rows = [];
  const got = new Map(through.map((t) => [t.name, t]));
  for (const t of direct) {
    const other = got.get(rename(t.name));
    got.delete(rename(t.name));
    if (!other) {
      rows.push({ tool: t.name, field: 'tool', direct: 'có', through: 'thiếu' });
      continue;
    }
    for (const f of FIELDS) {
      const [a, b] = [t[f], other[f]].map((v) => (v === undefined ? undefined : canonical(v)));
      if (a !== b) rows.push({ tool: t.name, field: f, direct: a ?? 'không có', through: b ?? 'không có' });
    }
  }
  for (const name of got.keys()) rows.push({ tool: name, field: 'tool', direct: 'không có', through: 'thêm' });
  return rows;
}
