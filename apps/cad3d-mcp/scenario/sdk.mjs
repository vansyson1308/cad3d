// The same client as in `client.mjs`, with the official SDK underneath in the place of a reader of
// its own: what the SDK does not take from the server is a fault here. The SDK also holds every
// answer against the shape that the tool says its answers have.
//
// It is not part of the project: npm install --no-save @modelcontextprotocol/sdk

import { Client as Official } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';

import { Client } from './client.mjs';

export class SdkClient extends Client {
  static async open(command, args, name, { cwd, env } = {}) {
    const c = new SdkClient();
    c.name = name;
    c.errors = '';
    const wire = new StdioClientTransport({ command, args, cwd, env, stderr: 'pipe' });
    wire.stderr.on('data', (d) => (c.errors += d));
    c.sdk = new Official({ name, version: '1' });
    c.gone = new Promise((r) => (c.sdk.onclose = r));
    c.sdk.onerror = (e) => (c.fault ??= e);
    await c.sdk.connect(wire);
    const { pid } = wire;
    c.child = { kill: (signal) => process.kill(pid, signal) };
    // From this list it knows the shapes.
    c.tools = (await c.sdk.listTools()).tools;
    return c;
  }

  async ask(method, params) {
    if (method !== 'tools/call') throw new Error(`${method} is not asked this way`);
    const said = await this.sdk.callTool(params);
    if (this.fault) throw this.fault;
    return said;
  }

  /** Closes its input. The SDK waits two seconds for the server to end by itself, then stops it. */
  async end() {
    const begun = performance.now();
    await this.sdk.close();
    await this.gone;
    if (performance.now() - begun > 1900) throw new Error(`the server had to be stopped: ${this.errors}`);
  }
}
