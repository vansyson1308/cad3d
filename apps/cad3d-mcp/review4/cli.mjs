// What the real `claude` program makes of a plugin, with nobody logged in and no model asked. It is given
// an empty profile and an address on this machine at which nothing listens. Before it would ask a model it
// says which servers it has opened and under which names it offers their tools, and then it is stopped.
//
// So it is the program itself that has looked for the command of the plugin. It is not a session of a
// person, and what is told here is never CLIENT_VERIFIED.

import { execFile, spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { dirname } from 'node:path';

import { givenBy } from '../review/front.mjs';
import { endTree } from '../review/supervise.mjs';
import { variable } from './resolve.mjs';
import { fault } from './trouble.mjs';

const NOWHERE = 'http://127.0.0.1:9';
const SEPARATOR = process.platform === 'win32' ? ';' : ':';

/** The surroundings of the program: those of the trial, and no word of an account or of another session. */
export function around(program, env) {
  const given = givenBy(env);
  const path = Object.keys(given).find((k) => k.toUpperCase() === 'PATH') ?? 'PATH';
  return { ...given, [path]: [variable(given, 'PATH'), dirname(program)].filter(Boolean).join(SEPARATOR), TERM: 'dumb', ANTHROPIC_BASE_URL: NOWHERE, MCP_CONNECTION_NONBLOCKING: '0', CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: '1', DISABLE_AUTOUPDATER: '1', DISABLE_TELEMETRY: '1' };
}

export const versionOf = (program, env) => new Promise((done, fail) => {
  execFile(program, ['--version'], { env: around(program, env), timeout: 60_000, windowsHide: true, encoding: 'utf8' }, (e, out) => (e ? fail(e) : done(out.trim())));
});

/**
 * Opens `program` in the folder `cwd` with the plugin in `folder`, or with none, and returns what it says
 * of itself once every server has been tried: `{ servers: [{ name, status }], tools, account }`.
 */
export async function hostOpens(program, { folder = null, env, cwd, limit = 90_000 }) {
  const child = spawn(program, [...(folder ? ['--plugin-dir', folder] : []), '-p', '--output-format', 'stream-json', '--verbose', 'x'], { cwd, env: around(program, env), stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true, detached: process.platform !== 'win32' });
  const said = [];
  child.stderr.setEncoding('utf8').on('data', (d) => said.push(d));
  const gone = new Promise((done) => {
    child.once('error', (e) => done(e.message));
    child.once('close', (code) => done(`mã ${code}`));
  });
  let clock;
  try {
    const first = (async () => {
      for await (const line of createInterface({ input: child.stdout })) {
        let m;
        try {
          m = JSON.parse(line);
        } catch {
          continue;
        }
        if (m.type === 'system' && m.subtype === 'init') return m;
      }
      return null;
    })();
    const late = new Promise((done) => { clock = setTimeout(() => done('late'), limit); });
    const m = await Promise.race([first, late]);
    if (m === null || m === 'late') throw fault('NO_RESULT', `claude không nói đã mở máy chủ nào: ${m ? `quá ${limit / 1000} giây` : await gone} ${said.join('').slice(0, 400)}`);
    return { servers: (m.mcp_servers ?? []).map(({ name, status }) => ({ name, status })), tools: m.tools.filter((t) => t.startsWith('mcp__')), account: m.apiKeySource ?? null };
  } finally {
    clearTimeout(clock);
    // Its servers see their input end and stop by themselves, as they do for a person who closes it.
    endTree(child);
    await gone;
  }
}
