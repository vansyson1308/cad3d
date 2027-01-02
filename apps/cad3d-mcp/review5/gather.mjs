// Puts the results of many runs into one matrix: which system, which way in, which source, which bytes.
// What ran is known by its bytes and never by its label. Runs of one build are put together; runs of
// packages that bear one label and are not one package stand apart, and that is an error unless
// --separate says that they are only to be listed. No count is ever made across two builds.
//
//   node gather.mjs --run FOLDER [FOLDER…] [--components components.json]… [--separate] [--out FILE.json] [--table FILE.md]
//
// `--run` is a folder that `review.mjs` of version 4 or 5 has written into, or one that holds such folders.
// Each is held to its gate again: a verdict that lies beside it is not read. `--components` is what `pin.mjs`
// has written of a package. It ties the bytes of an EXE or a ZIP to what is in them, and a package that
// nothing ran on is told with the commands for it.
//
// Exit code: 0 every build has all its columns, 1 something failed or cannot be put together, 3 something
// was not run, 2 for a call that made no sense.

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { gate as gate4, read } from '../review4/gate.mjs';
import { gate as gate5 } from './gate.mjs';
import { SCHEMA as COMPONENTS } from './pin.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const json = (...path) => JSON.parse(readFileSync(join(here, ...path), 'utf8'));
const V4 = json('..', 'review4', 'profiles.json');
const V5 = json('profiles.json');
const RUNTIMES = json('runtimes.json').runtimes;

/** The columns of version 4 with how many cases must pass in each, whatever a run had at hand: 408 together. */
export const FIXED = Object.fromEntries([...Object.entries(V4.columns).map(([k, c]) => [k, c.required.length]), ['trang', V4.page.length], ['v2', V4.v2.required.length]]);

/** The folders with a `summary.json` in or right below `folder`. */
const runsIn = (folder) => (existsSync(join(folder, 'summary.json')) ? [folder] : readdirSync(folder, { withFileTypes: true }).filter((d) => d.isDirectory() && existsSync(join(folder, d.name, 'summary.json'))).map((d) => join(folder, d.name)).sort());

const worst = (all) => ['FAIL', 'KNOWN_FAULT', 'OPEN', 'NOT_RUN', 'PASS'].find((s) => all.includes(s)) ?? 'NOT_RUN';

/** What one run says, column by column, with what it ran on. */
export function told(folder) {
  const { value: s, wrong: none } = read(join(folder, 'summary.json'));
  if (none) return { folder, wrong: [`summary.json: ${none}`], rows: [] };
  const set = { 'hsa.cad-connect-review-summary/v4': 'v4', 'hsa.cad-connect-review-summary/v5': 'v5' }[s.schema];
  if (!set) return { folder, wrong: [`summary.json là ${s.schema}`], rows: [] };
  const names = [...Object.keys(set === 'v4' ? V4.columns : V5.columns), ...(set === 'v4' ? ['trang', 'v2'] : [])];
  const asked = names.filter((n) => existsSync(join(folder, n)));
  const parts = set === 'v5' ? (s.parts ?? ['cancel', 'firmware']) : null;
  const g = set === 'v4' ? gate4(folder, { profiles: V4, asked }) : gate5(folder, { profiles: V5, runtimes: RUNTIMES, asked, parts });
  const wrong = [...g.wrong];
  if (!asked.length) wrong.push('không có cột nào');
  if (set === 'v4' && s.runner !== V5.v4.runner) wrong.push(`bộ kiểm v4 có mã ${s.runner}, bản đã giao là ${V5.v4.runner}`);
  if (!s.package?.listSha256 && set === 'v4') wrong.push('không nói đã chạy trên gói nào');
  const rows = asked.map((column) => {
    const c = g.columns[column];
    const file = { trang: 'drawing.json' }[column] ?? 'result.json';
    const r = read(join(folder, column, file)).value ?? {};
    const fixed = set === 'v4' ? (V4.columns[column]?.required ?? (column === 'v2' ? V4.v2.required : V4.page)) : V5.columns[column].required;
    const cases = r.cases ?? r.checks ?? [];
    return {
      set, column, status: c.status, required: c.required, wrong: c.wrong, unmet: c.unmet.map((u) => u.id), failed: c.failed,
      // Asked for in this run beyond the table, for what the run had at hand. Never added to the table.
      extra: set === 'v4' && V4.columns[column] ? cases.filter((x) => x.required && !fixed.includes(x.id)).map((x) => ({ id: x.id, status: x.status })) : [],
      launch: (r.launch ?? []).map((l) => ({ form: l.form, launcher: l.launcher ?? null, sha256: l.target?.sha256 ?? null, signer: l.target?.signer?.state ?? null })),
      plugin: r.plugin?.sha256 ?? null,
      loggedIn: r.clientVerified?.status === 'NOT_RUN' ? 'không' : column in { trang: 1, v2: 1 } ? 'không' : 'không rõ',
      ...(set === 'v5' && { runtime: c.profile ?? null, times: r.times ?? null, parts }),
    };
  });
  return {
    folder, set, wrong, rows, begun: s.begun ?? null, runner: s.runner ?? null,
    on: { platform: s.on?.platform ?? null, os: s.on?.os ?? s.on?.release ?? null, arch: s.on?.arch ?? null, wine: s.on?.wine ?? null, ci: s.on?.ci ?? null },
    package: s.package ? { label: s.package.id, platform: s.package.platform ?? null, listSha256: s.package.listSha256, zipSha256: s.package.zipSha256 ?? null, lab: s.package.lab, cad: s.package.cad, signed: s.package.signed ?? null, programs: s.package.programs ?? null } : null,
    programs: s.package ? null : { cad: s.runtime?.sha ?? null, files: Object.fromEntries(Object.entries(s.runtime?.files ?? {}).map(([k, f]) => [k, f.sha256])) },
  };
}

const commands = (label) => [
  `node review4/review.mjs --package ${label} --package-sha256 SHA256_CỦA_ZIP --approved review4/approved.json --plugin PLUGIN… --temp TẠM --out KQ4`,
  `node review5/review.mjs --package ${label} --package-sha256 SHA256_CỦA_ZIP --approved review4/approved.json --plugin PLUGIN… --temp TẠM --out KQ5`,
];

/** Everything that was told, build by build. `components` are what `pin.mjs` has written. */
export function gathered(runs, components = [], { separate = false } = {}) {
  const trouble = [];
  const say = (code, why) => trouble.push({ code, why });
  for (const c of components) if (c.schema !== COMPONENTS) say('NOT_THE_PACKAGE', `thành phần theo ${c.schema}`);
  const builds = new Map();
  const at = (key, one) => builds.get(key) ?? builds.set(key, { ...one, zips: [], exes: [], runs: [], systems: {} }).get(key);
  for (const r of runs) {
    for (const w of r.wrong) say('RUN_NOT_WHOLE', `${r.folder}: ${w}`);
    if (!r.rows.length) continue;
    const p = r.package;
    const b = p
      ? at(p.listSha256, { label: p.label, platform: p.platform, payload: p.listSha256, lab: p.lab, cad: p.cad, signed: p.signed, programs: p.programs })
      : at(`programs ${JSON.stringify(r.programs.files)}`, { label: null, platform: r.on.platform, payload: null, lab: null, cad: r.programs.cad, signed: null, programs: r.programs.files });
    if (p && (b.label !== p.label || b.cad !== p.cad || b.lab !== p.lab)) say('NOT_THE_PACKAGE', `${r.folder}: cùng SHA256SUMS ${p.listSha256} mà khác nhãn hay nguồn`);
    if (p?.zipSha256 && !b.zips.some((z) => z.sha256 === p.zipSha256)) b.zips.push({ sha256: p.zipSha256, provedBy: 'người chạy lệnh nêu; bộ kiểm chỉ so với ZIP nằm cạnh thư mục, nếu có' });
    b.runs.push(r.folder);
    const system = b.systems[`${r.on.os ?? r.on.platform}${r.on.wine ? ' (Wine)' : ''}`] ??= { on: { platform: r.on.platform, os: r.on.os, arch: r.on.arch, wine: r.on.wine }, rows: [] };
    system.rows.push(...r.rows.map((x) => ({ ...x, ci: r.on.ci, begun: r.begun })));
  }
  for (const c of components) {
    if (c.schema !== COMPONENTS) continue;
    const b = at(c.payload.listSha256, { label: c.label, platform: c.platform, payload: c.payload.listSha256, lab: c.sources.lab, cad: c.sources.cad, signed: c.signed, programs: null });
    b.toolchain = c.toolchain;
    b.components = true;
    for (const s of c.shells) {
      // Only a shell that somebody has looked into stands for what is in it.
      if (s.payload !== c.payload.listSha256) say('NOT_THE_PACKAGE', `${s.file}: chưa chứng minh được là mang gói ${c.payload.listSha256}`);
      const list = s.kind === 'exe' ? b.exes : b.zips;
      const known = list.find((x) => x.sha256 === s.sha256);
      if (known) known.provedBy = s.provedBy;
      else if (s.kind === 'zip' && list.length) say('NOT_THE_PACKAGE', `${s.file}: ${s.sha256}, lượt chạy nêu ${list[0].sha256}`);
      else list.push({ sha256: s.sha256, provedBy: s.provedBy });
    }
  }
  const all = [...builds.values()];
  // One EXE cannot carry two payloads: then one of the two mappings is wrong.
  const shells = all.flatMap((b) => [...b.exes, ...b.zips].map((s) => ({ ...s, payload: b.payload })));
  for (const s of shells) if (shells.some((x) => x.sha256 === s.sha256 && x.payload !== s.payload)) say('NOT_THE_PACKAGE', `một tệp ${s.sha256} được nêu cho hai gói`);
  const twins = [];
  for (const [k, b] of all.entries()) {
    const same = all.slice(k + 1).filter((x) => b.label && x.label === b.label && x.platform === b.platform);
    if (same.length && !twins.some((t) => t.label === b.label && t.platform === b.platform)) twins.push({ label: b.label, platform: b.platform, payloads: [b, ...same].map((x) => x.payload) });
  }
  if (!separate) for (const t of twins) say('SAME_LABEL', `${t.label} (${t.platform}) là ${t.payloads.length} gói khác nhau: ${t.payloads.map((x) => x.slice(0, 12)).join(', ')}. Không cộng kết quả của chúng. --separate chỉ để liệt kê riêng từng gói`);
  for (const b of all) {
    for (const s of Object.values(b.systems)) {
      // A column that ran more than once is as good as the worst of its runs.
      const of = (set, column) => s.rows.filter((r) => r.set === set && r.column === column);
      const v4 = Object.keys(FIXED).map((column) => ({ column, status: worst(of('v4', column).map((r) => r.status)), passed: of('v4', column).length ? Math.min(...of('v4', column).map((r) => r.required.passed)) : 0, of: FIXED[column] }));
      const extra = s.rows.filter((r) => r.set === 'v4').flatMap((r) => r.extra.map((x) => ({ column: r.column, ...x })));
      s.v4 = { status: worst(v4.map((x) => x.status)), passed: v4.reduce((n, x) => n + x.passed, 0), of: V5.v4.required, missing: v4.filter((x) => x.status === 'NOT_RUN').map((x) => x.column), extra };
      const v5 = Object.keys(V5.columns).map((column) => ({ column, status: worst(of('v5', column).map((r) => r.status)) }));
      s.v5 = { status: worst(v5.map((x) => x.status)), missing: v5.filter((x) => x.status === 'NOT_RUN').map((x) => x.column) };
    }
    if (!b.runs.length) b.notRun = { status: 'NOT_RUN', why: 'chưa có lượt chạy nào trên đúng gói này', commands: commands(b.label) };
  }
  const states = all.flatMap((b) => (b.runs.length ? Object.values(b.systems).flatMap((s) => [...(b.payload ? [s.v4.status] : []), s.v5.status]) : ['NOT_RUN']));
  const status = trouble.length || states.includes('FAIL') ? 'FAIL' : states.length && states.every((x) => x === 'PASS') ? 'PASS' : 'OPEN';
  return {
    schema: 'hsa.connect-matrix/v1', status, trouble, sameLabel: twins, builds: all,
    note: 'Mỗi gói một khối, nhận ra bằng SHA-256 của SHA256SUMS trong gói. 408 là bảng cố định của v4; ca thêm theo lượt chạy ghi riêng ở extra và không cộng vào. Không dòng nào là phiên có người đăng nhập, là chữ ký hay là duyệt phát hành.',
  };
}

const short = (x) => (x ? `\`${x.slice(0, 12)}\`` : 'không có');

/** The matrix for people. */
export function table(m) {
  const lines = [`# Ma trận kết quả: ${m.status}`, '', m.note, ''];
  for (const t of m.trouble) lines.push(`- **${t.code}**: ${t.why}`);
  if (m.trouble.length) lines.push('');
  for (const b of m.builds) {
    lines.push(`## ${b.label ?? 'Chương trình rời'} (${b.platform}), gói ${short(b.payload)}`, '');
    lines.push(`- Nguồn: Lab ${short(b.lab)}, CAD ${short(b.cad)}`);
    if (b.programs) lines.push(`- Chương trình: ${Object.entries(b.programs).map(([k, x]) => `${k} ${short(x)}`).join(', ')}`);
    lines.push(`- ZIP: ${b.zips.map((z) => `${short(z.sha256)} (${z.provedBy})`).join('; ') || 'chưa nêu'}`);
    lines.push(`- EXE vỏ ngoài: ${b.exes.map((z) => `${short(z.sha256)} (${z.provedBy})`).join('; ') || 'chưa có ánh xạ nào được chứng minh'}`);
    lines.push(`- Chữ ký: ${b.signed ?? 'không nói'}`);
    if (b.components) lines.push(`- Bộ công cụ dựng: ${b.toolchain?.missing ?? JSON.stringify(b.toolchain)}`);
    if (b.notRun) lines.push(`- **NOT_RUN**: ${b.notRun.why}`, '', '```', ...b.notRun.commands, '```');
    for (const [name, s] of Object.entries(b.systems)) {
      lines.push('', `### ${name}`, '');
      if (b.payload) lines.push(`Bảng cố định v4: ${s.v4.passed}/${s.v4.of}, ${s.v4.status}${s.v4.missing.length ? `; chưa chạy trên gói này: ${s.v4.missing.join(', ')}` : ''}. Ca thêm theo lượt chạy: ${s.v4.extra.map((x) => `${x.id} ở ${x.column} ${x.status}`).join('; ') || 'không'}.`, '');
      lines.push('| Bộ | Cột | Cách gọi | Đăng nhập | Bắt buộc | Thêm | Kết quả | CI |', '|---|---|---|---|---|---|---|---|');
      for (const r of s.rows) lines.push(`| ${r.set} | ${r.column} | ${r.launch.map((l) => `${l.launcher ?? l.form}${l.signer ? `, ${l.signer}` : ''}`).join('; ') || '-'} | ${r.loggedIn} | ${r.required.passed}/${r.required.of} | ${r.extra.map((x) => x.id).join(' ') || '-'} | ${r.status}${r.failed.length ? ` (${r.failed.join(' ')})` : ''} | ${r.ci ?? '-'} |`);
    }
    lines.push('');
  }
  return `${lines.join('\n').trimEnd()}\n`;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const text = { type: 'string' };
  const many = { type: 'string', multiple: true, default: [] };
  let v;
  try {
    const said = parseArgs({ allowPositionals: true, options: { run: many, components: many, separate: { type: 'boolean', default: false }, out: text, table: text } });
    v = said.values;
    if (said.positionals.length && !v.run.length) throw new Error('--run is needed before the folders');
    v.run.push(...said.positionals);
    if (!v.run.length && !v.components.length) throw new Error('--run or --components is needed');
    for (const f of [...v.run, ...v.components]) if (!existsSync(f)) throw new Error(`${f}: there is nothing`);
  } catch (e) {
    console.error(`${e.message}\nnode gather.mjs --run FOLDER [FOLDER…] [--components components.json]… [--separate] [--out FILE.json] [--table FILE.md]`);
    process.exit(2);
  }
  // A folder without a run in it was meant to have one.
  const runs = v.run.flatMap((f) => (runsIn(f).length ? runsIn(f) : [f])).map(told);
  // Where the folders lie on this machine is nobody's business.
  for (const r of runs) r.folder = resolve(r.folder).split(/[\\/]/).slice(-2).join('/');
  const m = gathered(runs, v.components.map((f) => JSON.parse(readFileSync(f, 'utf8'))), { separate: v.separate });
  if (v.out) writeFileSync(v.out, `${JSON.stringify(m, null, 2)}\n`);
  if (v.table) writeFileSync(v.table, table(m));
  process.stdout.write(table(m));
  process.exitCode = { PASS: 0, FAIL: 1 }[m.status] ?? 3;
}
