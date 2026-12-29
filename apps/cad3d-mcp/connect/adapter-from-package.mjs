// Puts an unpacked installer of Hardware Studio into a profile of its own under --temp, and writes the
// file by which `--adapter` starts the extension of Claude Desktop on it. The installer's own command
// does the installing. No client is connected and nothing of the user's profile is read or changed.
//
//   node adapter-from-package.mjs --package FOLDER --extension FOLDER --temp FOLDER --out FILE.json
//
// FOLDER of --package holds `bo-cai` and `ung-dung`, that of --extension the unpacked `.mcpb` with its
// `manifest.json`. FILE.json is new, and what --adapter takes. The profile stays until whoever made it
// takes it away: it is the new folder under --temp that the last line of the output names.

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { package: text, extension: text, temp: text, out: text } }).values;
  if (!given.package || !given.extension || !given.temp || !given.out) throw new Error('--package, --extension, --temp and --out are needed');
  if (existsSync(given.out)) throw new Error(`${given.out} is there already`);
} catch (e) {
  console.error(`${e.message}\nnode adapter-from-package.mjs --package FOLDER --extension FOLDER --temp FOLDER --out FILE.json`);
  process.exit(2);
}
const windows = process.platform === 'win32';
const [kit, extension] = [resolve(given.package), resolve(given.extension)];
const node = join(kit, 'ung-dung', 'app', 'node', windows ? 'node.exe' : 'node');
const install = join(kit, 'bo-cai', 'apps', 'connect', 'installer', 'cai.mjs');
const manifest = join(extension, 'manifest.json');
for (const f of [node, install, manifest]) if (!existsSync(f)) throw new Error(`${f} is not there: give the unpacked installer and the unpacked extension`);

mkdirSync(given.temp, { recursive: true });
const profile = mkdtempSync(join(resolve(given.temp), 'Hồ sơ thử '));
const [local, roaming] = [join(profile, 'AppData', 'Local'), join(profile, 'AppData', 'Roaming')];
const temp = join(local, 'Temp');
for (const d of [temp, roaming, join(profile, '.codex')]) mkdirSync(d, { recursive: true });
// What a program needs of the system, and a home that is this profile alone.
const keep = ['SystemRoot', 'windir', 'SystemDrive', 'ComSpec', 'ProgramFiles', 'ProgramFiles(x86)', 'ProgramData', 'ProgramW6432', 'OS', 'PROCESSOR_ARCHITECTURE', 'NUMBER_OF_PROCESSORS', 'PATHEXT', 'LANG'];
const env = { ...Object.fromEntries(keep.filter((k) => process.env[k]).map((k) => [k, process.env[k]])), PATH: windows ? join(process.env.SystemRoot, 'System32') : '/usr/bin:/bin', HOME: profile, USERPROFILE: profile, LOCALAPPDATA: local, APPDATA: roaming, XDG_DATA_HOME: join(profile, '.local', 'share'), CODEX_HOME: join(profile, '.codex'), TEMP: temp, TMP: temp, TMPDIR: temp, HARDWARE_STUDIO_NO_OPEN: '1' };
const done = spawnSync(node, [install, 'install'], { env, cwd: profile, encoding: 'utf8', windowsHide: true });
console.error(`${done.stdout ?? ''}${done.stderr ?? ''}`);
if (done.status !== 0) throw new Error(`the installer ended with ${done.status ?? done.error?.message}`);
const home = windows ? join(local, 'HardwareStudioAI') : join(env.XDG_DATA_HOME, 'hardware-studio-ai');
// The installer has opened the app of this new profile, and nobody will look at it. Its own note there
// says which process it is.
const note = join(home, 'dang-chay.json');
if (existsSync(note)) {
  const { pid, port } = JSON.parse(readFileSync(note, 'utf8'));
  process.kill(pid);
  const open = () => fetch(`http://127.0.0.1:${port}/`, { signal: AbortSignal.timeout(2000) }).then(() => true, () => false);
  for (const until = Date.now() + 20_000; await open(); await new Promise((r) => setTimeout(r, 200))) if (Date.now() > until) throw new Error('the app of the new profile does not close');
}

const { args } = JSON.parse(readFileSync(manifest, 'utf8')).server.mcp_config;
// The data of each run goes elsewhere than into the profile. Where it is installed stays as it is.
writeFileSync(given.out, `${JSON.stringify({ command: node, args: args.map((x) => resolve(x.replaceAll('${__dirname}', extension))), env: { ...env, HARDWARE_STUDIO_HOME: home, HARDWARE_STUDIO_DATA: '{root}' }, store: '{root}/workspaces/v1/cad', own: ['studio_connection_status'], files: extension }, null, 2)}\n`);
console.log(profile);
