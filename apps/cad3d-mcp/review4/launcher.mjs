// The launch rule of version 4: three forms, and four kinds of trouble that must not be taken for each other.
//
//   in the plugin   `node` with a script of the plugin's own, and the two programs that the installer
//                   writes into settings. The rule of version 3 holds them, unchanged
//   companion       the bare name `hardware-ai-studio-mcp`, a command that the installer of the app puts
//                   beside it. The plugin then has no code in it at all
//   relay           what the installer writes into settings since the build that has hsa.agent-view.v1: the
//                   Node of the installed app with its `relay.mjs`, which is told which of the two servers
//                   to open. Both files are held to the sums of the app, and it takes no other word
//
// A companion is no command that a manifest may choose. It has one name, it lies in one folder of the
// installed app, it takes `--from` with the word of that one host and nothing else, and its bytes are those
// that the verified package lists. Which Node and which script it goes on to is held to the same list.

import { existsSync, readFileSync, statSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';

import { sha256 } from '../connect/store.mjs';
import { inside, launchOf } from '../review/launcher.mjs';
import { plainly, signerOf } from './resolve.mjs';
import { fault } from './trouble.mjs';

const EXE = process.platform === 'win32' ? '.exe' : '';

/** The kinds of trouble. Only the first two are faults of what was handed over. */
export const KINDS = {
  CONTRACT: 'lỗi hợp đồng thực thi: manifest gọi thứ không được phép, sai tham số hoặc sai dạng',
  CONFIG: 'lỗi cấu hình: lệnh đúng nhưng trên máy này thiếu tệp, sai bản, hoặc PATH chưa có thư mục của lệnh',
  HOST: 'host chưa có ở đây: chưa kết luận gì về plugin',
  REVIEW: 'nguy cơ bị danh mục giữ lại để xem: không phải lỗi chạy',
};
const say = (kind, words) => ({ kind, say: words });

/** What the companion is, by the package that carries it. `words` are what it may be told after `--from`. */
export const COMPANION = {
  name: 'hardware-ai-studio-mcp',
  carried: `bo-cai/bin/hardware-ai-studio-mcp${EXE}`,
  script: 'apps/connect/mcpb/index.mjs',
  words: { 'claude-plugin': 'claude', antigravity: 'antigravity', 'codex-plugin': 'openai' },
};
const isCompanion = (command) => typeof command === 'string' && command.split(/[\\/]/).at(-1).toLowerCase().replace(/\.(exe|cmd|bat|com|ps1|sh)$/, '') === COMPANION.name;

/** The companion as the verified package `kit` lists it, or null where the package carries none. */
export function carriedBy(kit) {
  const sum = kit.sums.get(COMPANION.carried);
  if (!sum) return null;
  const about = JSON.parse(readFileSync(join(kit.root, 'phat-hanh.json'), 'utf8'));
  const signed = (path) => (about.programs ?? []).find((p) => p.path === path)?.authenticode ?? null;
  return { sha256: sum, bytes: statSync(join(kit.root, ...COMPANION.carried.split('/'))).size, toldBy: 'SHA256SUMS của gói', signed: signed(COMPANION.carried), nodeSigned: signed(`ung-dung/app/node/node${EXE}`), publisher: / ký bởi (.+)$/.exec(about.authenticode ?? '')?.[1] ?? null };
}

/** What the command holds the files against before it runs them, where the installed build has such a list. */
export function receiptIn(home) {
  const at = join(home, 'bin', 'bien-nhan.txt');
  if (!existsSync(at)) return null;
  const [build, ...lines] = readFileSync(at, 'utf8').split(/\r?\n/).filter(Boolean);
  return { build, files: new Map(lines.map((l) => [l.slice(66), l.slice(0, 64)])) };
}

/** The relay of the installed app: `null` where `server` declares none, else how it is started or why not. */
function relayOf(server, { app, sums, profile }) {
  const [script, what, ...rest] = server.args;
  if (typeof script !== 'string' || !/(^|[\\/])relay\.mjs$/.test(script)) return null;
  const found = [];
  const known = (path, at, name) => {
    const sum = sums.get(at);
    if (!app || !isAbsolute(path) || plainly(path) !== plainly(join(app, ...at.split('/')))) found.push(say('CONTRACT', `${name}: không phải ${at} của ứng dụng đã cài`));
    else if (!sum || sha256(readFileSync(path)) !== sum) found.push(say('CONFIG', `${name}: ${at} đã khác từng byte với ứng dụng trong gói`));
  };
  known(server.command, `app/node/node${EXE}`, 'lệnh');
  known(script, 'app/lab/apps/hardware-demo/relay.mjs', 'args[0]');
  if (server.url !== null || server.type !== 'stdio') found.push(say('CONTRACT', `máy chủ ở một địa chỉ mạng (${server.type}), không phải STDIO`));
  for (const k of server.unknown) found.push(say('CONTRACT', `trường lạ: ${k}`));
  if (Object.keys(server.env).length) found.push(say('CONTRACT', `env: đường này không nhận biến nào (${Object.keys(server.env).join(', ')})`));
  if (server.cwd !== null) found.push(say('CONTRACT', 'cwd: đường này không cần đứng ở đâu'));
  let store = null;
  if (what === 'cad' && rest.length === 2 && rest[0] === '--data-dir') {
    store = rest[1];
    if (!isAbsolute(store)) found.push(say('CONTRACT', '--data-dir không phải đường dẫn đầy đủ'));
    else if (!profile || !inside(store, profile)) throw fault('STORE_OUTSIDE', store);
  } else if (what !== 'lab' || rest.length) found.push(say('CONTRACT', `tham số phải là "cad --data-dir THƯ_MỤC" hoặc "lab", cấu hình khai: ${[what, ...rest].join(' ')}`));
  const launcher = what === 'lab' ? 'installed-lab' : 'installed-cad';
  return { key: server.key, form: 'relay', launcher: found.length ? null : launcher, says: { command: server.command, args: server.args, cwd: server.cwd, env: server.env }, cwd: null, env: {}, command: server.command, args: server.args, ...(store && { store }), findings: found, why: found.map((f) => f.say) };
}

/**
 * The companion of the installed app in `home`, held part by part to the verified package `kit`: where it
 * lies, which build it is told to open, and the bytes of itself, of that Node and of that script.
 * `faults` is empty where all of it is right.
 */
export function companionIn(home, kit) {
  const faults = [];
  const carried = carriedBy(kit);
  const file = join(home, 'bin', `${COMPANION.name}${EXE}`);
  if (!carried) return { file, carried, faults: [say('CONFIG', 'gói này không kèm lệnh hardware-ai-studio-mcp')] };
  const holds = (path, sum, what) => {
    if (!existsSync(path) || !statSync(path).isFile()) faults.push(say('CONFIG', `${what}: không có tệp`));
    else if (sha256(readFileSync(path)) !== sum) faults.push(say('CONFIG', `${what}: khác từng byte với tệp trong gói`));
  };
  holds(file, carried.sha256, 'lệnh hardware-ai-studio-mcp');
  let build = null;
  try {
    build = readFileSync(join(home, 'bin', 'ban.txt'), 'utf8').trim();
  } catch {
    faults.push(say('CONFIG', 'bin/ban.txt: không có tệp'));
  }
  let [node, script] = [null, null];
  if (build !== null && build !== kit.told.id) faults.push(say('CONFIG', `bin/ban.txt mở bản ${build}, gói đang kiểm là ${kit.told.id}`));
  else if (build !== null) {
    const tools = join(home, 'cong-cu', build);
    [node, script] = [join(tools, `node${EXE}`), join(tools, 'bo-cai', ...COMPANION.script.split('/'))];
    holds(node, kit.told.programs.node, 'Node đi kèm lệnh');
    holds(script, kit.sums.get(`bo-cai/${COMPANION.script}`), 'tệp máy chủ mà lệnh mở');
    // The script brings more files of the same tools with it: every one of them is of the package.
    for (const [path, sum] of kit.sums) if (path.startsWith('bo-cai/apps/')) holds(join(tools, ...path.split('/')), sum, path);
  }
  const receipt = receiptIn(home);
  if (receipt) {
    if (receipt.build !== build) faults.push(say('CONFIG', `bin/bien-nhan.txt là của bản ${receipt.build}, bin/ban.txt mở bản ${build}`));
    for (const [path, sum] of receipt.files) if (sum !== (path === `node${EXE}` ? kit.told.programs.node : kit.sums.get(path))) faults.push(say('CONFIG', `bin/bien-nhan.txt: ${path} khác với gói`));
    if (!receipt.files.has(`node${EXE}`) || !receipt.files.has(`bo-cai/${COMPANION.script}`)) faults.push(say('CONFIG', 'bin/bien-nhan.txt không nêu Node hoặc tệp máy chủ mà lệnh sẽ chạy'));
  }
  return { file, real: plainly(file), carried, build, node, script, receipt: receipt && { build: receipt.build, files: receipt.files.size }, signer: existsSync(file) ? signerOf(file) : null, faults };
}

/**
 * Whether `server` may be started, how, and what is wrong with it, kind by kind. `how` is that of version 3
 * with `home`, the folder of the installed app, and `kit`, the verified package. The command of a companion
 * comes back bare, just as it is declared: finding it is the business of whoever starts it.
 */
export function launchFor(server, how) {
  const relay = relayOf(server, how);
  if (relay) return relay;
  if (!isCompanion(server.command)) {
    const l = launchOf(server, how);
    // What only this machine lacks is no fault of the manifest.
    const kind = (w) => (/không có tệp này|không có giá trị ở đây|đã khác từng byte/.test(w) ? 'CONFIG' : 'CONTRACT');
    return { ...l, form: l.launcher === 'package-node' ? 'in-plugin' : 'installed', findings: l.why.map((w) => say(kind(w), w)) };
  }
  const found = [];
  const { host, home, kit } = how;
  if (server.url !== null || server.type !== 'stdio') found.push(say('CONTRACT', `máy chủ ở một địa chỉ mạng (${server.type}), không phải STDIO`));
  for (const k of server.unknown) found.push(say('CONTRACT', `trường lạ: ${k}`));
  if (server.command !== COMPANION.name) found.push(say('CONTRACT', isAbsolute(server.command) || /[\\/]/.test(server.command) ? 'lệnh nêu kèm đường dẫn: plugin đi tới máy khác thì đường dẫn đó sai, và tên lệnh trỏ được sang tệp khác' : `${server.command}: tên lệnh phải đúng từng chữ là ${COMPANION.name}`));
  const word = COMPANION.words[host];
  if (!word) found.push(say('CONTRACT', `${host}: không phải một host có plugin gọi lệnh này`));
  else if (JSON.stringify(server.args) !== JSON.stringify(['--from', word])) found.push(say('CONTRACT', `tham số phải đúng là --from ${word}, manifest khai: ${server.args.join(' ') || 'không có gì'}`));
  if (Object.keys(server.env).length) found.push(say('CONTRACT', `env: lệnh này không nhận biến nào từ manifest (${Object.keys(server.env).join(', ')})`));
  if (server.cwd !== null) found.push(say('CONTRACT', 'cwd: lệnh này không cần đứng ở đâu, manifest không được nêu'));
  const target = home && kit ? companionIn(home, kit) : null;
  const says = { command: server.command, args: server.args, cwd: server.cwd, env: server.env };
  const all = [...found, ...(target?.faults ?? [])];
  return { key: server.key, form: 'companion', launcher: all.length ? null : 'companion', says, cwd: null, env: {}, command: server.command, args: server.args, looksFor: server.command, target, findings: all, why: all.map((f) => f.say) };
}
