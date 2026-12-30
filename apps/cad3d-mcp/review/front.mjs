// What a host has of Hardware Studio once it has started it: one server that passes on the tools of both
// sides, as a plugin has it, or the two servers themselves, as the installer writes them into settings.
// To a check they look alike: a tool is called by its name, whichever server has it.

import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

import { Wire } from '../connect/wire.mjs';

/** What the official SDK hands on to a server that it starts (`getDefaultEnvironment` of its STDIO
 *  client), and so the least that a host gives. What else the trial has set, a plugin must do without. */
const HOST_GIVES = process.platform === 'win32'
  ? ['APPDATA', 'HOMEDRIVE', 'HOMEPATH', 'LOCALAPPDATA', 'PATH', 'PROCESSOR_ARCHITECTURE', 'SYSTEMDRIVE', 'SYSTEMROOT', 'TEMP', 'USERNAME', 'USERPROFILE', 'PROGRAMFILES']
  : ['HOME', 'LOGNAME', 'PATH', 'SHELL', 'TERM', 'USER'];

/** Of `env` what a host hands on. Windows does not tell the case of a name, and `env` may have another. */
export const givenBy = (env) => Object.fromEntries(Object.entries(env).filter(([k]) => HOST_GIVES.includes(process.platform === 'win32' ? k.toUpperCase() : k)));

const STORE = ['workspaces', 'v1', 'cad'];
/** Where the CAD side keeps its projects when the data of the app lie in `data`. */
export const storeIn = (data) => join(data, ...STORE);

export class Front {
  /**
   * `setup.launches` have come through `launcher.mjs`. `data` puts the projects elsewhere than the
   * installed app would: a trial needs a second store, and no host has that to offer. `more` are words
   * for the command line of cad3d-mcp itself, `env` replaces what the host would give.
   */
  static async open(setup, name, { data = null, more = [], env = null, only = null } = {}) {
    const f = Object.assign(new Front(), { name, setup, lines: [], owner: new Map(), listed: null });
    if (data) mkdirSync(storeIn(data), { recursive: true });
    const base = env ?? { ...givenBy(setup.env), ...setup.hostEnv };
    try {
      f.lines = await Promise.all(setup.launches.filter((l) => !only || only.includes(l.launcher)).map(async (l) => {
        const args = l.launcher !== 'installed-cad' ? l.args : [...l.args.map((a) => (data && a === l.store ? storeIn(data) : a)), ...more];
        const w = await Wire.open(l.command, args, { name, cwd: l.cwd ?? setup.stands, env: { ...base, ...l.env, ...(data && l.launcher === 'package-node' && { HARDWARE_STUDIO_DATA: data }) } });
        return { key: l.key, launcher: l.launcher, w };
      }));
    } catch (e) {
      await f.kill();
      throw e;
    }
    f.store = data ? storeIn(data) : setup.store;
    return f;
  }

  /** All tools of all servers. The names decide which server a call goes to. */
  async tools() {
    const all = [];
    for (const l of this.lines) for (const t of (await l.w.tools()).tools) {
      if (!this.owner.has(t.name)) this.owner.set(t.name, l);
      all.push(t);
    }
    this.listed = all;
    return all;
  }

  /** The line on which `tool` is, by its list; the first where none has it, whose refusal is then the answer. */
  async line(tool) {
    if (!this.listed) await this.tools();
    return (this.owner.get(tool) ?? this.lines[0]).w;
  }

  async call(tool, args, wait) {
    return (await this.line(tool)).call(tool, args, wait);
  }

  async refused(tool, args, wait) {
    return (await this.line(tool)).refused(tool, args, wait);
  }

  /** The bare answer of a tool, with everything a host would be given of it. */
  async ask(tool, args = {}) {
    return (await this.line(tool)).ask('tools/call', { name: tool, arguments: args });
  }

  get ended() {
    return this.lines.some((l) => l.w.ended);
  }

  get foreign() {
    return this.lines.flatMap((l) => l.w.foreign);
  }

  /** Ends as a client that is closed does: how each of its servers ended. */
  async close() {
    return Promise.all(this.lines.filter((l) => !l.w.ended).map(async (l) => ({ server: l.key, ...(await l.w.close()) })));
  }

  async kill() {
    await Promise.all(this.lines.map((l) => l.w.kill()));
  }
}
