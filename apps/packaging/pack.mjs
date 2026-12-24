// Puts the two programs, as `cargo build --release` left them, into one folder to hand over.
//
//   node apps/packaging/pack.mjs CHECKOUT FOLDER
//
// CHECKOUT is a clean checkout of this repository in which `cargo build --release --locked
// -p cad3d-mcp -p plate-studio` was run in `apps`; FOLDER is made anew. Everything told of the
// programs is read from them or from the checkout: which commit, which tools, which libraries they
// ask of Windows, which flags they take, and under whose licences their parts come. It writes
// nothing if a part has no licence to go with it, or if a program needs more than Windows brings,
// holds more than its header tells of, or can change its own code. It runs both programs for what
// they say of themselves: whoever wants them scanned first does so before this (scan.mjs).

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

import * as origin from './origin.mjs';
import { facts, faults, imports, mentions } from './pe.mjs';

const [from, to] = process.argv.slice(2);
if (!from || !to) {
  console.error('node apps/packaging/pack.mjs CHECKOUT FOLDER');
  process.exit(2);
}
const checkout = resolve(from);
const folder = resolve(to);
const apps = join(checkout, 'apps');
const fail = (why) => {
  console.error(why);
  process.exit(1);
};
if (existsSync(folder)) fail(`${folder} is there already`);

const run = (command, args, cwd = apps) => execFileSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 1 << 28 }).replaceAll('\r\n', '\n');
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const windows = process.platform === 'win32';
const exe = windows ? '.exe' : '';
const PROGRAMS = ['cad3d-mcp', 'plate-studio'];

const commit = run('git', ['rev-parse', 'HEAD']).trim();
const tree = run('git', ['rev-parse', 'HEAD^{tree}']).trim();
const changed = run('git', ['status', '--porcelain']).trim();
if (changed) fail(`the checkout is not as committed:\n${changed}`);

const rustc = Object.fromEntries(run('rustc', ['-vV']).split('\n').filter((l) => l.includes(': ')).map((l) => l.split(': ')));
const built = join(apps, 'target', 'release');
// Neither is run before both are looked at.
const looked = PROGRAMS.map((name) => {
  const path = join(built, name + exe);
  if (!existsSync(path)) fail(`${path} is not built`);
  const bytes = readFileSync(path);
  // How often, not which: a folder of whoever built it may hold their name.
  const about = { bytes: bytes.length, beforeSigning: sha256(bytes), builtFrom: { home: mentions(bytes, homedir()), checkout: mentions(bytes, checkout) } };
  // By what the file is: a program for Windows is held to the same wherever this runs.
  if (!windows && bytes.toString('latin1', 0, 2) !== 'MZ') return { name, path, about };
  const needs = imports(bytes);
  if (needs.machine !== 'x64' || needs.foreign.length) {
    fail(`${name} is for ${needs.machine} and asks for ${needs.foreign.join(', ')}, which a new Windows does not have. Build with RUSTFLAGS="-C target-feature=+crt-static".`);
  }
  const file = facts(bytes);
  const signed = file.signature.present;
  const wrong = [...faults(file), ...(signed ? ['it is signed, which no build does'] : [])];
  if (wrong.length) fail(`${name} is not as a build leaves it: ${wrong.join('; ')}`);
  return { name, path, needs, about: { ...about, signed, file } };
});
const programs = looked.map((p) => ({ ...p, version: run(p.path, ['--version']).trim(), help: run(p.path, ['--help']) }));

/** Every library cargo names for the two programs and their tests, with the licence texts that came
 *  with it: more than has its code in them, never less. */
function parts() {
  const meta = JSON.parse(run('cargo', ['metadata', '--locked', '--format-version', '1', '--filter-platform', rustc.host]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  const seen = new Set();
  const walk = (id) => {
    if (seen.has(id)) return;
    seen.add(id);
    for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) walk(d.pkg);
  };
  for (const p of meta.packages) if (p.source === null && PROGRAMS.includes(p.name)) walk(p.id);
  return [...seen].map((id) => packages.get(id)).filter((p) => p.source !== null).map((p) => {
    const at = dirname(p.manifest_path);
    const texts = readdirSync(at).filter((f) => /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f) && statSync(join(at, f)).isFile());
    return { name: p.name, version: p.version, license: p.license, repository: p.repository, texts: texts.map((f) => ({ file: f, text: readFileSync(join(at, f), 'utf8').replaceAll('\r\n', '\n').trim() })) };
  }).sort((a, b) => (a.name < b.name ? -1 : 1));
}
const used = parts();
const bare = used.filter((p) => !p.license || p.texts.length === 0);
if (bare.length) fail(`no licence text goes with ${bare.map((p) => `${p.name} ${p.version}`).join(', ')}`);
const tells = (edges) => run('cargo', ['tree', '--locked', '--target', rustc.host, '--edges', edges, ...PROGRAMS.flatMap((p) => ['-p', p]), '--prefix', 'none', '--no-dedupe', '--format', '{p}']);
const crates = origin.inUse(origin.locked(readFileSync(join(apps, 'Cargo.lock'), 'utf8').replaceAll('\r\n', '\n')), tells('normal,no-proc-macro'), tells('normal,build'));
const loose = crates.filter((c) => !c.checksum);
if (loose.length) fail(`apps/Cargo.lock holds no checksum of ${loose.map((c) => `${c.name} ${c.version}`).join(', ')}`);
const library = join(run('rustc', ['--print', 'sysroot']).trim(), 'share', 'doc', 'rust', 'COPYRIGHT-library.html');
if (!existsSync(library)) fail(`${library}, the notice of Rust's own library, is not there`);

mkdirSync(join(folder, 'giay-phep'), { recursive: true });
const put = (name, text) => writeFileSync(join(folder, ...name.split('/')), windows && name.endsWith('.txt') ? text.replaceAll('\n', '\r\n') : text);
for (const p of programs) copyFileSync(p.path, join(folder, p.name + exe));
for (const f of ['LICENSE-MIT', 'LICENSE-APACHE']) put(`giay-phep/springrep-${f}.txt`, readFileSync(join(checkout, f), 'utf8').replaceAll('\r\n', '\n'));
copyFileSync(library, join(folder, 'giay-phep', 'rust-library.html'));
const rule = '='.repeat(100);
put('giay-phep/thu-vien.txt', [
  `Các thư viện của hai chương trình, lấy từ apps/Cargo.lock của commit ${commit}.`,
  'Danh sách rộng hơn phần nằm trong chương trình: có cả macro chỉ chạy lúc dựng và thứ chỉ các bài thử cần.',
  'Thư viện nào có mã trong chương trình: manifest.json, mục origin.crates, dòng "use": "linked".',
  'Kernel springrep và các ứng dụng của kho này: MIT hoặc Apache-2.0, xem hai tệp springrep-LICENSE-*.',
  'Thư viện chuẩn của Rust: xem rust-library.html.', '',
  ...used.map((p) => `${p.name} ${p.version}: ${p.license}${p.repository ? ` (${p.repository})` : ''}`), '',
  ...used.flatMap((p) => p.texts.flatMap((t) => [rule, `${p.name} ${p.version} – ${t.file}`, rule, '', t.text, ''])),
].join('\n'));
put('CO-LENH.txt', `Đây là lời của chính hai chương trình trong thư mục này khi gọi với --version và --help.\n\n${programs.map((p) => `${rule}\n${p.version}\n${rule}\n\n${p.help}`).join('\n')}`);
put('HUONG-DAN.txt', guide());

// Every file but the two that tell of the others.
const files = [];
const list = (at, name = '') => {
  for (const e of readdirSync(at, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
    if (e.isDirectory()) list(join(at, e.name), `${name}${e.name}/`);
    else files.push({ path: name + e.name, bytes: statSync(join(at, e.name)).size, sha256: sha256(readFileSync(join(at, e.name))) });
  }
};
list(folder);
put('manifest.json', `${JSON.stringify({
  schema: 'cad3d/win-x64', version: 1, commit, tree, packedAt: new Date().toISOString(),
  what: 'Hai chương trình CAD chạy trên máy này. Hình học danh nghĩa để tham khảo, không phải chứng nhận gia công. Chưa ký số.',
  toolchain: { rustc: rustc.release, commit: rustc['commit-hash'], host: rustc.host, llvm: rustc['LLVM version'], cargo: run('cargo', ['--version']).trim(), profile: 'release', locked: true, crt: windows ? 'tĩnh' : null },
  web: 'Mọi tệp giao diện nằm trong plate-studio và cad3d-mcp, không cần chép kèm.',
  origin: {
    lockfile: origin.file(checkout, 'apps/Cargo.lock'), toolchainFile: origin.file(checkout, 'rust-toolchain.toml'), cargoConfig: origin.file(checkout, 'apps/.cargo/config.toml'),
    rustflags: Object.fromEntries(PROGRAMS.map((name) => [name, origin.flags(built, name)])),
    profile: origin.profile(readFileSync(join(apps, 'Cargo.toml'), 'utf8')),
    run: origin.run(process.env),
    crates,
  },
  programs: programs.map((p) => ({ name: p.name + exe, version: p.version, ...p.needs, ...p.about })),
  libraries: used.map(({ name, version, license }) => ({ name, version, license })),
  files,
}, null, 2)}\n`);
files.push({ path: 'manifest.json', sha256: sha256(readFileSync(join(folder, 'manifest.json'))) });
writeFileSync(join(folder, 'SHA256SUMS'), files.map((f) => `${f.sha256}  ${f.path}\n`).join(''));
console.log(`${folder}\n${commit}\n${programs.map((p) => p.version).join('\n')}\n${files.length + 1} files, ${used.length} libraries`);

function guide() {
  return `CAD3D cho Windows x64
=====================

Hai chương trình chạy trên máy này, không cần mạng, không cần cài gì thêm, không cần quyền quản trị.
Chúng chưa được ký số. Trước khi mở, đối chiếu tệp với SHA256SUMS bằng PowerShell, ngay trong
thư mục này:

  Get-Content .\\SHA256SUMS | ForEach-Object {
    $ma, $tep = $_ -split '  ', 2
    if ((Get-FileHash -LiteralPath $tep).Hash -ne $ma) { "KHÁC: $tep" }
  }

Không in ra gì là đúng cả. Nếu có tệp khác, hay trình duyệt hoặc Windows cảnh báo tệp nào thì đừng
mở: để nguyên nó và báo cho người giao.

1. Mở bàn làm việc

  .\\plate-studio.exe

Trình duyệt mở trang ở địa chỉ 127.0.0.1, cổng 7413, hoặc cổng trống kế tiếp nếu 7413 đã có chương
trình khác dùng. Địa chỉ thật luôn được in ra cửa sổ. Trang MORPH ONE: thêm digit.html vào địa chỉ.
Nhấn Ctrl+C để dừng. Mở lần nữa khi đang chạy thì chỉ mở lại trang của lần trước.

Dữ liệu nằm ở %LOCALAPPDATA%\\plate-studio. Chọn nơi khác: --data-dir "D:\\Dự án của tôi".
Không chương trình nào ghi vào thư mục đang chứa chúng, nên thư mục này để chỉ đọc cũng được.

2. Nối với một ứng dụng AI qua MCP

cad3d-mcp.exe nói giao thức MCP qua đầu vào và đầu ra chuẩn. Ứng dụng gọi nó; tự mở thì nó chỉ
đứng chờ. Khai báo mẫu, dùng dấu gạch chéo xuôi để khỏi phải viết đôi:

  { "mcpServers": { "cad3d": { "command": "C:/Hardware Studio/cad3d-mcp.exe" } } }

Nó dùng chung thư mục dữ liệu với bàn làm việc, kể cả khi bàn làm việc đang mở.

3. Mọi cờ

Xem CO-LENH.txt. Mã commit, công cụ dựng và checksum: manifest.json. Giấy phép: thư mục giay-phep.

Kết quả soát là hình học danh nghĩa để tham khảo. Nó không kết luận in được, lắp vừa hay đủ bền.
`;
}
