// An MCP client of its own, without any SDK: it starts the server as a child process and speaks one
// JSON message a line over its standard streams. It keeps what was said, without what is private.

import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

const exe = process.platform === 'win32' ? '.exe' : '';
const target = fileURLToPath(new URL('../../target/', import.meta.url));

/** The server that was built last by hand: `CAD3D_MCP`, or the release build, or the debug one. */
export const server =
  process.env.CAD3D_MCP ??
  ['release', 'debug'].map((p) => join(target, p, `cad3d-mcp${exe}`)).find(existsSync);

/** The Plate Studio program built beside it. */
export const studio = server && join(dirname(server), `plate-studio${exe}`);

export class Client {
  /** Starts the server on the folder `dir` and agrees on a protocol with it. */
  static async start(dir, name, options = []) {
    if (!server) throw new Error('no cad3d-mcp is built: cargo build --release --locked -p cad3d-mcp -p plate-studio');
    return Client.open(server, ['--data-dir', dir, ...options], name);
  }

  /** Starts any server that speaks over its standard streams, and agrees on a protocol with it. */
  static async open(command, args, name, options = {}) {
    const c = new Client();
    c.name = name;
    c.said = [];
    c.waiting = new Map();
    c.last = 0;
    c.errors = '';
    c.child = spawn(command, args, { ...options, stdio: ['pipe', 'pipe', 'pipe'] });
    c.child.stderr.on('data', (d) => (c.errors += d));
    c.gone = new Promise((r) => c.child.once('close', r));
    c.child.once('error', (e) => (c.errors += e.message));
    c.gone.then((code) => {
      for (const { fail } of c.waiting.values()) fail(new Error(`the server ended (${code}): ${c.errors}`));
    });
    createInterface({ input: c.child.stdout }).on('line', (line) => {
      // Anything that is not the protocol on standard output is a fault: let it be thrown.
      const m = JSON.parse(line);
      const w = c.waiting.get(m.id);
      c.waiting.delete(m.id);
      w?.done(m);
    });
    c.about = await c.ask('initialize', {
      protocolVersion: '2025-06-18',
      capabilities: {},
      clientInfo: { name, version: '1' },
    });
    c.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`);
    return c;
  }

  /** Sends one request: its result. */
  async ask(method, params = {}) {
    const id = ++this.last;
    const m = await new Promise((done, fail) => {
      this.waiting.set(id, { done, fail });
      this.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
    });
    this.said.push({ client: this.name, method, params, ...(m.error ? { error: m.error } : { result: m.result }) });
    if (m.error) throw Object.assign(new Error(m.error.message), { code: m.error.code });
    return m.result;
  }

  /** Calls a tool: what it says, and its pictures as PNG files. A refusal is thrown. */
  async call(tool, args = {}) {
    const r = await this.ask('tools/call', { name: tool, arguments: args });
    const said = JSON.parse(r.content[0].text);
    if (r.isError) throw Object.assign(new Error(`${tool}: ${said.error.message}`), said.error);
    const images = r.content.filter((c) => c.type === 'image').map((c) => Buffer.from(c.data, 'base64'));
    return { ...said, images };
  }

  /** Calls a tool that is to refuse: its error. */
  async refused(tool, args) {
    try {
      await this.call(tool, args);
    } catch (e) {
      if (e.recovery) return e;
      throw e;
    }
    throw new Error(`${tool} did what it should have refused`);
  }

  /** Closes its input, as a client that ends does. */
  async end() {
    this.child.stdin.end();
    const code = await this.gone;
    if (code !== 0) throw new Error(`the server ended with ${code}: ${this.errors}`);
  }
}
