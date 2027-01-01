// A profile of an operating system's user that is made for one trial, with the app installed in it by
// the installer of the package, and what the installer writes into the settings of a client there. The
// profile of whoever runs this is neither read nor changed.

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { get } from '../connect/workbench.mjs';
import { fault } from './trouble.mjs';

const CONNECT = fileURLToPath(new URL('../connect/', import.meta.url));

/** Runs a program to its end: its code and what it said. */
const ran = (command, args, options = {}) =>
  new Promise((done) => {
    const child = spawn(command, args, { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true, ...options });
    const said = [];
    for (const s of [child.stdout, child.stderr]) s.setEncoding('utf8').on('data', (d) => said.push(d));
    child.once('error', (e) => done({ code: null, said: e.message }));
    child.once('close', (code) => done({ code, said: said.join('') }));
  });

/** What an installer said of why it stopped, in its own words, or else the end of what it said. */
export function reason(said) {
  const lines = said.trim().split(/\r?\n/);
  const told = lines.filter((l) => /^(BLOCKED|FAIL|Error):/.test(l));
  return (told.length ? told : lines.slice(-4)).join('\n');
}

const stateIn = (home) => JSON.parse(readFileSync(join(home, 'ca-nhan.json'), 'utf8'));

/** The app that the installer has just opened in the profile, which nobody will look at. Its own note
 *  there says which process it is; that something answers at the port of the same note is seen first. */
async function shutApp(home) {
  const note = join(home, 'dang-chay.json');
  if (!existsSync(note)) return;
  const { pid, port } = JSON.parse(readFileSync(note, 'utf8'));
  const open = async () => (await get(`http://127.0.0.1:${port}/`, { wait: 2000 })).status !== null;
  if (!(await open())) return;
  process.kill(pid);
  for (const until = Date.now() + 20_000; await open(); await new Promise((r) => setTimeout(r, 200))) if (Date.now() > until) throw new Error('the app of the trial profile does not close');
}

export class Profile {
  /** Installs `kit` into a new profile below `temp`, by the script of version 2 that does just that. */
  static async make(kit, temp) {
    mkdirSync(temp, { recursive: true });
    // That script wants an extension to write a line about. Which plugin is started is not decided there.
    const none = join(temp, 'khong-tien-ich');
    mkdirSync(none, { recursive: true });
    writeFileSync(join(none, 'manifest.json'), JSON.stringify({ server: { mcp_config: { args: [] } } }));
    const file = join(temp, 'adapter.json');
    const r = await ran(process.execPath, [join(CONNECT, 'adapter-from-package.mjs'), '--package', kit.root, '--extension', none, '--temp', temp, '--out', file]);
    if (r.code !== 0 || !existsSync(file)) {
      // It may have stopped after it opened the app. Then that is still running, and nobody else will shut it.
      const homes = readdirSync(temp).flatMap((f) => [join(temp, f, 'AppData', 'Local', 'HardwareStudioAI'), join(temp, f, '.local', 'share', 'hardware-studio-ai')]);
      for (const home of homes) await shutApp(home).catch(() => {});
      throw fault('NOT_INSTALLED', reason(r.said));
    }
    const { env } = JSON.parse(readFileSync(file, 'utf8'));
    const { HARDWARE_STUDIO_HOME: home, HARDWARE_STUDIO_DATA: _, ...rest } = env;
    return Object.assign(new Profile(), { kit, home, env: rest, folder: env.HOME });
  }

  /** A job of the installer: `install`, `connect codex`, `disconnect desktop`, `rollback`. */
  async job(kit, ...args) {
    const r = await ran(kit.node, [join(kit.root, 'bo-cai', 'apps', 'connect', 'installer', 'cai.mjs'), ...args], { env: this.env, cwd: this.folder });
    await shutApp(this.home);
    return r;
  }

  /** What is installed now: its id, its folder and the two commits. */
  get current() {
    const { id, root, lab, cad } = stateIn(this.home).current;
    return { id, root, lab, cad };
  }

  /** Where the projects of this profile are kept. */
  get store() {
    return join(this.home, 'workspaces', 'v1', 'cad');
  }

  /**
   * What the installer writes for `client`, `codex` or `desktop`, as a file of its own in `to`. The
   * entries are taken out again, since a plugin beside them is a case of its own.
   */
  async settings(client, to) {
    const file = client === 'codex' ? join(this.env.CODEX_HOME, 'config.toml') : join(this.env.APPDATA, 'Claude', 'claude_desktop_config.json');
    if (client === 'desktop') {
      // Claude Desktop makes this file when it is opened for the first time, and the installer waits for it.
      mkdirSync(dirname(file), { recursive: true });
      if (!existsSync(file)) writeFileSync(file, '{}\n');
    }
    const r = await this.job(this.kit, 'connect', client, ...(client === 'codex' ? ['--dong-y'] : []));
    if (r.code !== 0) throw new Error(`connect ${client}: ${reason(r.said)}`);
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, readFileSync(file));
    const out = await this.job(this.kit, 'disconnect', client);
    if (out.code !== 0) throw new Error(`disconnect ${client}: ${reason(out.said)}`);
    return to;
  }
}
