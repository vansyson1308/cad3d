// The line to an MCP server over its standard streams, for the checks in this folder: no library, no
// model, no account. Unlike the client of the scenarios it never waits for ever, it keeps apart what
// the server says as protocol and what it says as diagnosis, and it can take a call back, close the
// line or kill the server at any moment, and say how that ended.
//
// `Wire.open` starts the server by itself. `sdkWire` has the official SDK do the same, where a folder
// is told in which it lies: what the SDK does not take from the server is a fault there.

import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const PROTOCOL = '2025-06-18';
const WAIT = 60_000;

/** The last thing a server said of itself, short enough for a report and without the folders it names. */
const lastWord = (said) => said.trim().split('\n').at(-1).replace(/(?:[A-Za-z]:)?[\\/](?:[^\\/'":\n]+[\\/])+/g, '…/').slice(0, 200);

/** A fault of the line itself, by a code of `trouble.mjs`. A refusal of a tool is a `Refusal`. */
export class LineFault extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

/** What a tool says when it refuses: its code, its words and how to put it right. */
export class Refusal extends Error {
  constructor(tool, error) {
    super(`${tool}: ${error?.message ?? 'refused without a word'}`);
    Object.assign(this, error, { tool, refused: true });
  }
}

const running = new Set();
/** Every server that was started here and has not ended, for whoever has to clean up. */
export const stillRunning = () => [...running];

/** `p`, or a fault after `ms`. The clock does not hold the program open. */
export function within(p, ms, what) {
  let clock;
  const late = new Promise((_, fail) => {
    clock = setTimeout(() => fail(new LineFault('NO_ANSWER', `${what}: no answer within ${ms} ms`)), ms);
  });
  return Promise.race([p, late]).finally(() => clearTimeout(clock));
}

/** The first text of a tool's answer as JSON, with its pictures: the answer, or a `Refusal`. */
export function opened(tool, r) {
  const text = r.content?.find((c) => c.type === 'text')?.text ?? '';
  let said;
  try {
    said = JSON.parse(text);
  } catch {
    said = { error: { code: 'words', message: text } };
  }
  if (r.isError) throw new Refusal(tool, said.error ?? { code: 'words', message: text });
  const images = (r.content ?? []).filter((c) => c.type === 'image').map((c) => Buffer.from(c.data, 'base64'));
  return { ...(r.structuredContent && !said.error ? r.structuredContent : said), images };
}

/** Calls and refusals, whatever the line under them. */
class Talk {
  async call(tool, args = {}, wait) {
    return opened(tool, await this.ask('tools/call', { name: tool, arguments: args }, wait));
  }

  /** Calls a tool that has to refuse: what it says then. That it did not refuse is thrown. */
  async refused(tool, args = {}, wait) {
    try {
      await this.call(tool, args, wait);
    } catch (e) {
      if (e.refused) return e;
      throw e;
    }
    throw new Error(`${tool} did what it should have refused`);
  }

  /** All tools, page by page, as they were sent. */
  async tools() {
    const all = [];
    const seen = new Set();
    let cursor;
    let pages = 0;
    do {
      const page = await this.ask('tools/list', cursor === undefined ? {} : { cursor });
      all.push(...page.tools);
      pages += 1;
      cursor = page.nextCursor;
      if (cursor !== undefined && seen.has(cursor)) throw new LineFault('TOOLS_LOOP', 'tools/list gave the same cursor twice');
      seen.add(cursor);
    } while (cursor !== undefined);
    return { tools: all, pages };
  }
}

export class Wire extends Talk {
  static async open(command, args, { name = 'cad3d-connect', cwd, env, protocol = PROTOCOL, wait = WAIT } = {}) {
    const c = new Wire();
    Object.assign(c, { name, waiting: new Map(), last: 0, errors: '', foreign: [], notes: [], wait, ended: null });
    c.child = spawn(command, args, { cwd, env, stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    running.add(c);
    c.child.stderr.setEncoding('utf8').on('data', (d) => (c.errors += d));
    // Writing to a server that is gone is told by the answer that does not come.
    c.child.stdin.on('error', () => {});
    c.gone = new Promise((done) => {
      c.child.once('close', (code, signal) => done({ code, signal }));
      c.child.once('error', (e) => done({ code: null, signal: null, error: e.message }));
    });
    c.gone.then((end) => {
      c.ended = end;
      running.delete(c);
      const why = new LineFault('SERVER_GONE', `the server ended (${end.error ?? end.signal ?? end.code})${c.errors.trim() && `: ${lastWord(c.errors)}`}`);
      for (const { fail } of c.waiting.values()) fail(why);
      c.waiting.clear();
    });
    let rest = '';
    c.child.stdout.setEncoding('utf8').on('data', (d) => {
      const lines = (rest + d).split('\n');
      rest = lines.pop();
      for (const line of lines) c.#heard(line);
    });
    c.child.stdout.on('end', () => rest && c.foreign.push(rest));
    try {
      c.about = await c.ask('initialize', { protocolVersion: protocol, capabilities: {}, clientInfo: { name, version: '1' } });
    } catch (e) {
      await c.kill();
      throw e;
    }
    c.tell('notifications/initialized');
    return c;
  }

  #heard(line) {
    let m = null;
    try {
      m = JSON.parse(line);
    } catch {
      // Told below.
    }
    if (m?.jsonrpc !== '2.0') return void this.foreign.push(line);
    if (m.id === undefined || m.method) return void this.notes.push(m);
    const w = this.waiting.get(m.id);
    this.waiting.delete(m.id);
    if (m.error) w?.fail(Object.assign(new Error(m.error.message), { code: m.error.code, protocol: true }));
    else w?.done(m.result);
  }

  get pid() {
    return this.child.pid;
  }

  tell(method, params) {
    this.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', method, ...(params && { params }) })}\n`);
  }

  /** Sends one request without waiting: its number, and its answer to be. */
  send(method, params = {}) {
    const id = ++this.last;
    const answer = new Promise((done, fail) => {
      if (this.ended) return void fail(new LineFault('SERVER_GONE', 'the server has ended'));
      this.waiting.set(id, { done, fail });
      this.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
    });
    answer.catch(() => {});
    return { id, answer };
  }

  ask(method, params, wait = this.wait) {
    return within(this.send(method, params).answer, wait, params?.name ?? method);
  }

  /** Takes back the call `id`, as a client does whose user has pressed stop. */
  takeBack(id, reason = 'the user stopped it') {
    this.tell('notifications/cancelled', { requestId: id, reason });
  }

  /** Closes the server's input, as a client that ends does: how it ended and how long that took. */
  async close(wait = 15_000) {
    const from = performance.now();
    this.child.stdin.end();
    try {
      const end = await within(this.gone, wait, 'the end after its input was closed');
      return { ...end, ms: Math.round(performance.now() - from) };
    } catch {
      await this.kill();
      throw new LineFault('ORPHAN', `the server did not end within ${wait} ms after its input was closed, and was killed`);
    }
  }

  async kill() {
    this.child.kill('SIGKILL');
    return this.gone;
  }
}

/** Where the official SDK lies under `folder`: a node_modules, or the folder that holds one. */
function sdkIn(folder) {
  const found = [folder, join(folder, 'node_modules')].map((at) => join(resolve(at), '@modelcontextprotocol', 'sdk')).find((at) => existsSync(join(at, 'package.json')));
  return found ? { at: found, ...JSON.parse(readFileSync(join(found, 'package.json'), 'utf8')) } : null;
}

/** The same line by the official SDK in `folder`, or null where there is none. */
export async function sdkWire(folder, command, args, { name = 'cad3d-connect', cwd, env } = {}) {
  const from = sdkIn(folder);
  if (!from) return null;
  // As the SDK says where its modules are for `import`: a package may leave out those for `require`.
  const bring = async (what) => import(pathToFileURL(join(from.at, from.exports['./*'].import.replace('*', what))).href);
  const [{ Client }, { StdioClientTransport }] = await Promise.all([bring('client/index.js'), bring('client/stdio.js')]);
  const wire = new StdioClientTransport({ command, args, cwd, env, stderr: 'pipe' });
  const c = new (class extends Talk {
    errors = '';
    ask(method, params) {
      if (method === 'tools/list') return sdk.listTools(params);
      if (method === 'tools/call') return sdk.callTool(params);
      throw new Error(`${method} is not asked this way`);
    }
    async close() {
      const from = performance.now();
      await sdk.close();
      const ms = Math.round(performance.now() - from);
      // The SDK gives a server two seconds to end by itself, and stops it then.
      if (ms > 1900) throw new LineFault('ORPHAN', 'the SDK had to stop the server');
      return { ms };
    }
  })();
  const sdk = new Client({ name, version: '1' });
  sdk.onerror = (e) => (c.fault ??= e);
  wire.stderr.on('data', (d) => (c.errors += d));
  await sdk.connect(wire);
  c.about = { protocolVersion: sdk.transport?.protocolVersion ?? wire._protocolVersion ?? null, serverInfo: sdk.getServerVersion() };
  c.sdkVersion = from.version;
  return c;
}
