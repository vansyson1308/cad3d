// Whether a server that a manifest or a client's settings declare may be started here, and how. The
// command is never run as it is written there. It has to be one of three things:
//
//   package-node   `node` with one script that lies in the plugin itself. The Node of the package runs it
//   installed-cad  the cad3d-mcp of the app that was installed from the package, on a store of the trial
//   installed-lab  the Node of that app with the server of Mạch Lab in it
//
// So there is no shell, no launcher that fetches a package, no address on a network, no flag of Node and
// no program of the plugin's own. All that is wrong is told at once, and then nothing is started.

import { existsSync, readFileSync, realpathSync, statSync } from 'node:fs';
import { extname, isAbsolute, join, relative, resolve, sep } from 'node:path';

import { sha256 } from '../connect/store.mjs';
import { HOSTS } from './hosts.mjs';
import { fault } from './trouble.mjs';

const plain = (p) => (process.platform === 'win32' ? p.toLowerCase() : p);
/** Whether `path` lies in `folder`, every link on the way followed. */
export function inside(path, folder) {
  const real = (p) => (existsSync(p) ? realpathSync(p) : resolve(p));
  const way = relative(plain(real(folder)), plain(real(path)));
  return way !== '' && way !== '..' && !way.startsWith(`..${sep}`) && !isAbsolute(way);
}

const SCRIPT = new Set(['.mjs', '.js', '.cjs']);
const SHELLS = /^(cmd|powershell|pwsh|bash|sh|zsh|wscript|cscript|wsl)(\.exe)?$/i;
const FETCHES = /^(npx|npm|pnpm|yarn|bunx?|uvx?|pipx|deno|docker|curl|python3?)(\.exe|\.cmd)?$/i;

/** The options of cad3d-mcp that a client's settings may give, with how many words follow each. */
const CAD = { '--data-dir': 1, '--read-only': 0, '--port': 1 };

/**
 * `root` is the copy of the plugin, `data` a folder that stands for what its host keeps for it, `app` the
 * installed app with `sums` of its files by their path in it, `profile` the profile of the trial.
 * What comes back is ready to be started; `why` has the reasons, in words, where it may not.
 */
export function launchOf(server, { host, root = null, data = null, app = null, sums = new Map(), profile = null, node }) {
  const why = [];
  const { roots = [], data: kept = [] } = HOSTS[host];
  const put = (text, what) => {
    const out = text.replaceAll(/\$\{([^}]*)\}/g, (all, name) => (roots.includes(name) && root ? root : kept.includes(name) && data ? data : name === '/' || name === 'pathSeparator' ? sep : all));
    if (out.includes('${')) why.push(`${what}: ${/\$\{[^}]*\}?/.exec(out)[0]} không có giá trị ở đây`);
    return out;
  };
  if (server.url !== null || server.type !== 'stdio') why.push(`máy chủ ở một địa chỉ mạng (${server.type}), không phải STDIO`);
  for (const k of server.unknown) why.push(`trường lạ: ${k}`);
  const command = typeof server.command === 'string' ? put(server.command, 'command') : '';
  const args = server.args.map((a, k) => put(a, `args[${k}]`));
  const env = Object.fromEntries(Object.entries(server.env).map(([k, v]) => [k, put(v, `env.${k}`)]));
  // What a plugin says of its surroundings may name a thing of the app, and no place on the disk but its own.
  for (const [k, v] of Object.entries(env)) {
    if (!/^HARDWARE_STUDIO_[A-Z_]+$/.test(k)) why.push(`env.${k}: chỉ nhận biến HARDWARE_STUDIO_*, để plugin không đổi được cách node hay hệ thống chạy`);
    else if (isAbsolute(v) && ![root, data].some((f) => f && inside(v, f))) why.push(`env.${k}: trỏ ra ngoài plugin`);
  }
  let cwd = null;
  if (server.cwd !== null) {
    cwd = put(String(server.cwd), 'cwd');
    if (!isAbsolute(cwd) || ![root, data].some((f) => f && (resolve(cwd) === resolve(f) || inside(cwd, f)))) why.push('cwd: không phải thư mục của plugin, nêu bằng đường dẫn đầy đủ');
  }
  /** Whether `file` is, to the byte, the file of the installed app that the package names. */
  const ofApp = (file) => app && isAbsolute(file) && existsSync(file) && statSync(file).isFile() && inside(file, app) && sums.get(relative(realpathSync(app), realpathSync(file)).split(sep).join('/')) === sha256(readFileSync(file));
  const name = command.split(/[\\/]/).at(-1);
  const says = { command: server.command, args: server.args, cwd: server.cwd, env: server.env };
  let launcher = null;
  let [run, how] = [null, {}];
  if (!command) why.push('không có lệnh');
  else if (SHELLS.test(name)) why.push(`${name} là một shell`);
  else if (FETCHES.test(name)) why.push(`${name} có thể tải hoặc chạy mã từ nơi khác`);
  else if (/^node(\.exe)?$/i.test(command) || (/^node(\.exe)?$/i.test(name) && ofApp(command))) {
    const own = !/[\\/]/.test(command);
    const [script, ...rest] = args;
    if (!script) why.push('node không có tệp để chạy');
    else if (script.startsWith('-')) why.push(`${script}: không nhận cờ của node`);
    else {
      const at = isAbsolute(script) ? script : root && server.cwd !== null ? resolve(cwd, script) : null;
      if (!at) why.push(`${script}: đường dẫn không đầy đủ, sẽ đổi theo chỗ host đứng`);
      else if (!SCRIPT.has(extname(at))) why.push(`${script}: không phải tệp .mjs, .js hay .cjs`);
      else if (!existsSync(at) || !statSync(at).isFile()) why.push(`${script}: không có tệp này`);
      else if (root && inside(at, root)) launcher = 'package-node';
      else if (ofApp(at)) launcher = 'installed-lab';
      else why.push(`${script}: nằm ngoài plugin và ngoài ứng dụng đã cài`);
      run = at;
    }
    if (launcher === 'installed-lab' && rest.length) why.push('máy chủ của Mạch Lab không nhận tham số nào');
    for (const x of rest) if (isAbsolute(x) && ![root, data].some((f) => f && inside(x, f))) why.push(`${x}: tham số trỏ ra ngoài plugin`);
    // A bare name is looked for on the PATH of the host. Here the Node of the package takes its place.
    how = { command: own ? node : command, args: [run ?? script, ...rest], hostLooksForNode: own };
  } else if (ofApp(command) && /^cad3d-mcp(\.exe)?$/i.test(name)) {
    let store = null;
    for (let k = 0; k < args.length; k += 1) {
      const more = Object.hasOwn(CAD, args[k]) ? CAD[args[k]] : null;
      if (more === null) why.push(`cad3d-mcp ${args[k]}: tham số không có trong danh sách đã duyệt`);
      if (args[k] === '--data-dir') store = args[k + 1] ?? null;
      k += more ?? 0;
    }
    if (!store) why.push('cad3d-mcp không nêu --data-dir');
    else if (!isAbsolute(store)) why.push('--data-dir không phải đường dẫn đầy đủ');
    else if (!profile || !inside(store, profile)) throw fault('STORE_OUTSIDE', store);
    launcher = 'installed-cad';
    how = { command, args, store };
  } else why.push(isAbsolute(command) ? `${command}: không phải tệp của ứng dụng đã cài, hoặc đã khác từng byte` : `${command}: lệnh không thuộc loại đã duyệt`);
  return { key: server.key, launcher: why.length ? null : launcher, says, cwd, env, ...how, why };
}

/** The same, or a fault that has every reason. */
export function approvedLaunch(server, how) {
  const l = launchOf(server, how);
  if (!l.launcher) throw fault('LAUNCHER_NOT_APPROVED', l.why.join('\n'));
  return l;
}
