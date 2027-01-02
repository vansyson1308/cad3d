// Plugins and parts for the tests, made here and good for nothing else. A folder that is made by this
// file is no plugin of anybody, and what passes with it says nothing of the real one.

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { crc32, deflateRawSync } from 'node:zlib';

export function temp(t) {
  const at = mkdtempSync(join(tmpdir(), 'review-'));
  t.after(() => rmSync(at, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
  return at;
}

/** Writes `files`, by path, below `at`. What is no text is written as JSON. */
export function put(at, files) {
  for (const [name, v] of Object.entries(files)) {
    const to = join(at, ...name.split('/'));
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, typeof v === 'string' || Buffer.isBuffer(v) ? v : JSON.stringify(v));
  }
  return at;
}

const NAME = 'hardware-ai-studio';
const SCRIPT = 'server/index.mjs';
/** The smallest plugin that each host would read. `one` replaces parts of what it says of its server. */
export const PLUGINS = {
  mcpb: (one = {}) => ({ 'manifest.json': { manifest_version: '0.3', name: NAME, version: '0.1.0', description: 'x', author: { name: 'x' }, server: { type: 'node', entry_point: SCRIPT, mcp_config: { command: 'node', args: [`\${__dirname}/${SCRIPT}`], env: {}, ...one } } }, [SCRIPT]: '' }),
  'claude-plugin': (one = {}) => ({ '.claude-plugin/plugin.json': { name: NAME, version: '0.1.0', description: 'x' }, '.mcp.json': { mcpServers: { [NAME]: { command: 'node', args: [`\${CLAUDE_PLUGIN_ROOT}/${SCRIPT}`], ...one } } }, [SCRIPT]: '' }),
  'codex-plugin': (one = {}) => ({ 'plugin.json': { name: NAME, version: '0.1.0', description: 'x' }, 'mcp.json': { mcpServers: { [NAME]: { type: 'stdio', command: 'node', args: [`\${PLUGIN_ROOT}/${SCRIPT}`], cwd: '${PLUGIN_ROOT}', ...one } } }, [SCRIPT]: '' }),
  antigravity: (one = {}) => ({ 'plugin.json': { name: NAME, version: '0.1.0', description: 'x' }, 'mcp_config.json': { mcpServers: { [NAME]: { command: 'node', args: [`\${PLUGIN_ROOT}/${SCRIPT}`], ...one } } }, [SCRIPT]: '' }),
};

/** A ZIP of `files`: name, bytes, and what may be wrong with the entry. */
export function zip(files) {
  const [parts, list] = [[], []];
  let at = 0;
  for (const { name, bytes = Buffer.alloc(0), mode = 0o100644, sum, size, flags = 0 } of files) {
    const [n, packed] = [Buffer.from(name), deflateRawSync(bytes)];
    const head = Buffer.alloc(30);
    head.writeUInt32LE(0x04034b50, 0);
    head.writeUInt16LE(8, 8);
    head.writeUInt16LE(n.length, 26);
    const entry = Buffer.alloc(46);
    entry.writeUInt32LE(0x02014b50, 0);
    entry[5] = 3;
    entry.writeUInt16LE(flags, 8);
    entry.writeUInt16LE(8, 10);
    entry.writeUInt32LE(sum ?? crc32(bytes), 16);
    entry.writeUInt32LE(packed.length, 20);
    entry.writeUInt32LE(size ?? bytes.length, 24);
    entry.writeUInt16LE(n.length, 28);
    entry.writeUInt32LE((mode << 16) >>> 0, 38);
    entry.writeUInt32LE(at, 42);
    parts.push(head, n, packed);
    list.push(entry, n);
    at += 30 + n.length + packed.length;
  }
  const names = Buffer.concat(list);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(names.length, 12);
  end.writeUInt32LE(at, 16);
  return Buffer.concat([...parts, names, end]);
}
