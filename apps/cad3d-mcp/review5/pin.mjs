// What a package is made of, byte for byte, written down once and held against whatever is handed on.
// A label with a version and two commits in it names what a package was built from. It does not name the
// package: three builds in CONNECT-04 bore one label and were three, down to the programs in them.
//
//   node pin.mjs make  --package FOLDER [--zip FILE] [--plugin FOLDER|FILE.mcpb]… [--toolchain FILE.json] --out components.json
//   node pin.mjs check --components components.json [--package FOLDER] [--zip FILE] [--exe FILE] [--home FOLDER] [--out FILE.json]
//
// `--home` is the folder that the app was installed into (HardwareStudioAI), so that what an EXE has put
// there is held against the package that it should have carried. Only with it is an EXE known to carry
// this payload: from the outside its bytes tell nothing of what is in it.
//
// Exit code: 0 all of it is the same, 1 something is not, 2 for a call that made no sense.

import { createHash } from 'node:crypto';
import { createReadStream, existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { sha256, storeCode } from '../connect/store.mjs';
import { changed, sumsOf } from '../review/kit.mjs';
import { filesIn } from '../review/zip.mjs';
import { fault } from './trouble.mjs';

export const SCHEMA = 'hsa.package-components/v1';
const NODE = process.platform === 'win32' ? 'node.exe' : 'node';

export const digestOf = (path) =>
  new Promise((done, fail) => {
    const h = createHash('sha256');
    createReadStream(path).on('data', (d) => h.update(d)).on('error', fail).on('end', () => done(h.digest('hex')));
  });

/** The list and the note in an unpacked package, once every file in it was found to be as the list says. */
export async function payloadIn(folder) {
  const root = resolve(folder);
  for (const f of ['SHA256SUMS', 'phat-hanh.json']) if (!existsSync(join(root, f))) throw fault('NOT_THE_PACKAGE', `${f}: không có trong ${root}`);
  const text = readFileSync(join(root, 'SHA256SUMS'));
  const sums = sumsOf(text.toString('utf8'));
  const wrong = await changed(root, sums);
  if (wrong.length) throw fault('NOT_THE_PACKAGE', wrong.slice(0, 8).join('\n'));
  return { root, sums, listSha256: sha256(text), about: JSON.parse(readFileSync(join(root, 'phat-hanh.json'), 'utf8')) };
}

export async function made({ folder, zip = null, plugins = [], toolchain = null }) {
  const p = await payloadIn(folder);
  const { about: a } = p;
  const c = {
    schema: SCHEMA, label: a.id, build: a.build ?? null, channel: a.channel ?? null, platform: a.platform,
    sources: { lab: a.lab?.sha ?? null, cad: a.cad?.sha ?? null, installer: a.installer?.sha ?? null },
    toolchain: toolchain ?? a.toolchain ?? { missing: 'gói không ghi bộ công cụ dựng; nêu bằng --toolchain' },
    payload: { listSha256: p.listSha256, files: p.sums.size, appListSha256: p.sums.get('ung-dung/SHA256SUMS') ?? null },
    // By the list, and the list is by the bytes.
    programs: [...p.sums].filter(([f]) => /(^|\/)(cad3d-mcp|plate-studio|node|hardware-ai-studio-mcp)(\.exe)?$/.test(f) || /labwired_wasm_bg\.wasm$/.test(f)).map(([path, sum]) => ({ path, bytes: statSync(join(p.root, ...path.split('/'))).size, sha256: sum })),
    signed: a.authenticode ?? null,
    shells: [],
    plugins: plugins.map((x) => {
      const file = statSync(x).isFile();
      return { name: basename(x), kind: file ? 'mcpb' : 'folder', sha256: file ? sha256(readFileSync(x)) : storeCode(resolve(x)) };
    }),
    list: Object.fromEntries(p.sums),
  };
  if (zip) c.shells.push({ file: basename(zip), kind: 'zip', ...(await zipHolds(zip, p)) });
  return c;
}

/** That the ZIP holds the very files of the payload `p`, all of them and no other. */
async function zipHolds(zip, p) {
  const bytes = readFileSync(zip);
  const there = new Map(filesIn(bytes).filter((f) => !f.name.endsWith('/')).map((f) => [f.name, sha256(f.bytes)]));
  // A ZIP may have all of it below one folder of its own.
  const top = there.has('SHA256SUMS') ? 'SHA256SUMS' : [...there.keys()].find((n) => /^[^/]+\/SHA256SUMS$/.test(n));
  if (!top) throw fault('NOT_THE_PACKAGE', `${basename(zip)}: không có SHA256SUMS`);
  const before = top.slice(0, -'SHA256SUMS'.length);
  const wrong = [];
  for (const [f, sum] of p.sums) if (there.get(before + f) !== sum) wrong.push(`${there.has(before + f) ? 'khác' : 'thiếu'}: ${f}`);
  if (there.get(top) !== p.listSha256) wrong.push('khác: SHA256SUMS');
  for (const f of there.keys()) if (f !== top && !p.sums.has(f.slice(before.length))) wrong.push(`thừa: ${f}`);
  if (wrong.length) throw fault('NOT_THE_PACKAGE', `${basename(zip)}: ${wrong.slice(0, 5).join(', ')}`);
  return { bytes: bytes.length, sha256: sha256(bytes), payload: p.listSha256, provedBy: `mở ZIP, so ${p.sums.size} tệp` };
}

/**
 * What an installation in `home` has of the package that `c` tells of. The files of the app and the tools
 * have to be the same to the byte; what the installer writes for this machine is named, and is no part of
 * the payload.
 */
export async function installedAs(c, home) {
  const note = join(resolve(home), 'ca-nhan.json');
  if (!existsSync(note)) throw fault('NOT_THE_PACKAGE', 'ca-nhan.json: không có, chưa có bản nào được cài ở đó');
  const { id, root } = JSON.parse(readFileSync(note, 'utf8')).current ?? {};
  const wrong = [];
  if (id !== c.label) wrong.push(`bản đang cài là ${id}, cần ${c.label}`);
  const under = (prefix) => new Map(Object.entries(c.list).filter(([f]) => f.startsWith(prefix)).map(([f, sum]) => [f.slice(prefix.length), sum]));
  const app = under('ung-dung/');
  const listed = existsSync(join(root, 'SHA256SUMS')) ? sha256(readFileSync(join(root, 'SHA256SUMS'))) : null;
  if (listed !== c.payload.appListSha256) wrong.push(`danh sách tệp của ứng dụng: ${listed}, gói có ${c.payload.appListSha256}`);
  wrong.push(...(await changed(root, app, [])).map((x) => `ứng dụng, ${x}`));
  const tools = join(resolve(home), 'cong-cu', c.label);
  const kit = new Map([...under('bo-cai/')].map(([f, sum]) => [`bo-cai/${f}`, sum]));
  kit.set(NODE, c.list[`ung-dung/app/node/${NODE}`]);
  const carried = ['phat-hanh.json', 'SHA256SUMS', 'Cai-dat.cmd'];
  const extra = [];
  if (!existsSync(tools)) wrong.push('công cụ: không có thư mục');
  else for (const x of await changed(tools, kit, carried)) (x.startsWith('thừa') ? extra : wrong).push(`công cụ, ${x}`);
  // Beside the two: written on this machine, for this machine.
  const own = readdirSync(resolve(home), { withFileTypes: true }).filter((f) => f.isFile()).map((f) => f.name);
  const bin = existsSync(join(home, 'bin')) ? readdirSync(join(home, 'bin')) : [];
  return { id, files: app.size + kit.size, wrong, metadata: [...own, ...bin.filter((f) => /\.txt$/.test(f)).map((f) => `bin/${f}`), ...extra].sort() };
}

/** Holds what is given against `c`. Gives one line for each thing, and never says of one what holds for another. */
export async function checked(c, { folder = null, zip = null, exe = null, home = null }) {
  if (c.schema !== SCHEMA) throw new Error(`the components are of ${c.schema}`);
  const rows = [];
  const row = async (what, run) => {
    try {
      rows.push({ what, same: true, ...(await run()) });
    } catch (e) {
      if (!e.trouble) throw e;
      rows.push({ what, same: false, code: e.trouble, why: e.message });
    }
  };
  if (folder)
    await row('gói đã giải nén', async () => {
      const p = await payloadIn(folder);
      if (p.listSha256 !== c.payload.listSha256) throw fault(p.about.id === c.label ? 'SAME_LABEL' : 'NOT_THE_PACKAGE', `nhãn ${p.about.id}, SHA256SUMS ${p.listSha256}; cần ${c.label}, ${c.payload.listSha256}`);
      return { listSha256: p.listSha256, files: p.sums.size };
    });
  if (zip)
    await row('ZIP', async () => {
      const known = c.shells.find((s) => s.kind === 'zip');
      const sum = await digestOf(zip);
      if (known && sum !== known.sha256) throw fault('NOT_THE_PACKAGE', `${basename(zip)}: ${sum}, cần ${known.sha256}`);
      if (known) return { sha256: sum, payload: known.payload };
      return zipHolds(zip, { sums: new Map(Object.entries(c.list)), listSha256: c.payload.listSha256 });
    });
  let installed = null;
  if (home)
    await row('bản đã cài', async () => {
      installed = await installedAs(c, home);
      if (installed.wrong.length) throw fault('NOT_THE_PACKAGE', installed.wrong.slice(0, 8).join('\n'));
      return { files: installed.files, metadata: installed.metadata };
    });
  if (exe)
    await row('EXE', async () => {
      const known = c.shells.find((s) => s.kind === 'exe');
      const sum = await digestOf(exe);
      if (known && sum !== known.sha256) throw fault('NOT_THE_PACKAGE', `${basename(exe)}: ${sum}, cần ${known.sha256}`);
      const shell = { file: basename(exe), kind: 'exe', bytes: statSync(exe).size, sha256: sum };
      return installed && !installed.wrong.length
        ? { ...shell, payload: c.payload.listSha256, provedBy: `cài bằng chính EXE này rồi so ${installed.files} tệp với gói; người chạy nêu rằng bản cài là của EXE này` }
        : { ...shell, payload: null, provedBy: null, note: 'chưa biết ruột: cài bằng EXE này vào một hồ sơ thử rồi thêm --home' };
    });
  return { schema: 'hsa.package-check/v1', label: c.label, payload: c.payload.listSha256, same: rows.length > 0 && rows.every((r) => r.same), rows };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const text = { type: 'string' };
  try {
    const { values: v, positionals: [job] } = parseArgs({ allowPositionals: true, options: { package: text, zip: text, exe: text, home: text, plugin: { ...text, multiple: true, default: [] }, toolchain: text, components: text, out: text } });
    if (job === 'make' && v.package && v.out) {
      const c = await made({ folder: v.package, zip: v.zip ?? null, plugins: v.plugin, toolchain: v.toolchain ? JSON.parse(readFileSync(v.toolchain, 'utf8')) : null });
      writeFileSync(v.out, `${JSON.stringify(c, null, 2)}\n`);
      console.log(`${c.label} ${c.platform}: ${c.payload.files} tệp, SHA256SUMS ${c.payload.listSha256}${c.shells.length ? `, ZIP ${c.shells[0].sha256}` : ''}`);
    } else if (job === 'check' && v.components && (v.package || v.zip || v.exe || v.home)) {
      const r = await checked(JSON.parse(readFileSync(v.components, 'utf8')), { folder: v.package ?? null, zip: v.zip ?? null, exe: v.exe ?? null, home: v.home ?? null });
      if (v.out) writeFileSync(v.out, `${JSON.stringify(r, null, 2)}\n`);
      for (const x of r.rows) console.log(`${x.same ? 'ĐÚNG' : 'KHÁC'}  ${x.what}${x.same ? '' : `: ${x.code}\n${x.why}`}`);
      process.exitCode = r.same ? 0 : 1;
    } else throw new Error('make or check, and what for');
  } catch (e) {
    if (e.trouble) {
      console.error(`${e.trouble}: ${e.message}`);
      process.exitCode = 1;
    } else {
      console.error(`${e.message}\nnode pin.mjs make --package FOLDER [--zip FILE] [--plugin FOLDER|FILE.mcpb]… [--toolchain FILE.json] --out components.json\nnode pin.mjs check --components components.json [--package FOLDER] [--zip FILE] [--exe FILE] [--home FOLDER] [--out FILE.json]`);
      process.exitCode = 2;
    }
  }
}
