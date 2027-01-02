// What a host would read of a plugin before it starts anything: its manifest, and the servers that it
// declares. Each host has files of its own; all of them come out in one form, for `launcher.mjs`. No
// file of the plugin is run here, and what is not understood is said to be so and never guessed.
//
// The forms are those of the documentation as it stood on 2026-12-30:
//   mcpb           https://github.com/modelcontextprotocol/mcpb/blob/main/MANIFEST.md
//   claude-plugin  https://code.claude.com/docs/en/plugins/manifest-reference
//   codex-plugin   https://developers.openai.com/plugins/build/plugins
//   antigravity    https://antigravity.google/docs/build-plugins
//   codex, stdio   the file that the installer of Hardware Studio wrote into the settings of a client

import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { tomlOf } from './toml.mjs';
import { fault } from './trouble.mjs';

/** The hosts, each with the column of the report that it fills. No column speaks for another. */
export const HOSTS = {
  stdio: { column: 'STDIO trực tiếp', takes: 'cấu hình của Claude Desktop do bộ cài ghi' },
  mcpb: { column: 'MCPB, tab Chat', takes: 'tệp .mcpb hoặc thư mục đã giải nén', roots: ['__dirname'] },
  'claude-plugin': { column: 'Claude plugin', takes: 'thư mục có .claude-plugin/plugin.json', roots: ['CLAUDE_PLUGIN_ROOT'], data: ['CLAUDE_PLUGIN_DATA'] },
  codex: { column: 'Codex, STDIO', takes: 'config.toml của Codex do bộ cài ghi' },
  'codex-plugin': { column: 'Codex, plugin', takes: 'thư mục có plugin.json và mcp.json', roots: ['PLUGIN_ROOT'], data: ['PLUGIN_DATA'] },
  antigravity: { column: 'Antigravity', takes: 'thư mục có plugin.json và mcp_config.json', roots: ['PLUGIN_ROOT'], data: ['PLUGIN_DATA'] },
};
export const PLUGINS = Object.keys(HOSTS).filter((h) => HOSTS[h].roots);

const group = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
function json(file, what) {
  let v;
  try {
    v = JSON.parse(readFileSync(file, 'utf8').replace(/^\ufeff/, ''));
  } catch (e) {
    throw fault('PLUGIN_NOT_READ', `${what}: ${e.code === 'ENOENT' ? 'không có tệp này' : 'không phải JSON'}`);
  }
  if (!group(v)) throw fault('PLUGIN_NOT_READ', `${what}: không phải một nhóm trường`);
  return v;
}

const KNOWN = new Set(['type', 'command', 'args', 'cwd', 'env', 'url', 'headers']);
/** The entries of `mcpServers`. A field that is not known here is kept by its name, for the rule to refuse. */
function servers(all, what) {
  if (!group(all) || !Object.keys(all).length) throw fault('PLUGIN_NOT_READ', `${what}: không khai máy chủ nào`);
  return Object.entries(all).map(([key, s]) => {
    if (!group(s)) throw fault('PLUGIN_NOT_READ', `${what}: ${key} không phải một nhóm trường`);
    const { type = 'stdio', command = null, args = [], cwd = null, env = {}, url = null } = s;
    if (!Array.isArray(args) || args.some((a) => typeof a !== 'string') || !group(env) || Object.values(env).some((v) => typeof v !== 'string')) throw fault('PLUGIN_NOT_READ', `${what}: args và env của ${key} phải là chữ`);
    return { key, type, command, args, cwd, env, url, unknown: Object.keys(s).filter((k) => !KNOWN.has(k)) };
  });
}

const first = (folder, names) => names.find((n) => existsSync(join(folder, n)));

/** Which hosts the files of `folder` are for. */
export function hostsOf(folder) {
  const has = (...names) => Boolean(first(folder, names));
  const found = [];
  if (has('manifest.json') && json(join(folder, 'manifest.json'), 'manifest.json').server) found.push('mcpb');
  if (has('.claude-plugin/plugin.json')) found.push('claude-plugin');
  if (has('.antigravity-plugin/plugin.json') || (has('plugin.json') && has('mcp_config.json'))) found.push('antigravity');
  if (has('.codex-plugin/plugin.json') || (has('plugin.json') && has('mcp.json'))) found.push('codex-plugin');
  return found;
}

const READ = {
  mcpb(folder) {
    const m = json(join(folder, 'manifest.json'), 'manifest.json');
    if (!group(m.server) || !group(m.server.mcp_config)) throw fault('PLUGIN_NOT_READ', 'manifest.json: thiếu server.mcp_config');
    const { platform_overrides: over, ...base } = m.server.mcp_config;
    const here = over?.[process.platform] ?? {};
    const [one] = servers({ [m.name]: { ...base, ...here, env: { ...base.env, ...here.env } } }, 'manifest.json');
    const platforms = m.compatibility?.platforms ?? null;
    const lacks = ['manifest_version', 'name', 'version', 'description', 'author', 'server'].filter((k) => !m[k]);
    return { manifest: 'manifest.json', config: 'manifest.json', about: m, name: m.name, version: m.version, servers: [one], lacks, platforms, declared: (m.tools ?? []).map((t) => t.name), kind: m.server.type };
  },
  'claude-plugin'(folder) {
    const at = '.claude-plugin/plugin.json';
    const m = json(join(folder, at), at);
    let [config, all] = ['.mcp.json', null];
    if (group(m.mcpServers)) [config, all] = [at, m.mcpServers];
    else if (typeof m.mcpServers === 'string') config = m.mcpServers.replace(/^\.\//, '');
    if (!all) {
      if (!resolve(folder, config).startsWith(resolve(folder))) throw fault('PLUGIN_NOT_READ', `${at}: mcpServers trỏ ra ngoài plugin`);
      const c = json(join(folder, config), config);
      all = c.mcpServers ?? c;
    }
    return { manifest: at, config, about: m, name: m.name, version: m.version, servers: servers(all, config), lacks: ['name'].filter((k) => !m[k]) };
  },
  'codex-plugin'(folder) {
    const at = first(folder, ['plugin.json', '.codex-plugin/plugin.json']);
    const m = json(join(folder, at ?? 'plugin.json'), at ?? 'plugin.json');
    return { manifest: at, config: 'mcp.json', about: m, name: m.name, version: m.version, servers: servers(json(join(folder, 'mcp.json'), 'mcp.json').mcpServers, 'mcp.json'), lacks: ['name', 'version', 'description'].filter((k) => !m[k]) };
  },
  antigravity(folder) {
    // Where both are there, the documentation has the second of them count.
    const at = first(folder, ['.antigravity-plugin/plugin.json', 'plugin.json']);
    const m = json(join(folder, at ?? 'plugin.json'), at ?? 'plugin.json');
    return { manifest: at, config: 'mcp_config.json', about: m, name: m.name, version: m.version, servers: servers(json(join(folder, 'mcp_config.json'), 'mcp_config.json').mcpServers, 'mcp_config.json'), lacks: ['name'].filter((k) => !m[k]) };
  },
};

/** The plugin in `folder`, as `host` reads it. */
export function pluginOf(folder, host = null) {
  const found = host ? [host] : hostsOf(folder);
  if (found.length !== 1) throw fault('HOST_UNCLEAR', found.length ? `hợp với ${found.join(', ')}` : 'không thấy manifest của host nào');
  if (!READ[found[0]]) throw fault('HOST_UNCLEAR', `${found[0]} không phải một host có plugin`);
  const p = READ[found[0]](folder);
  if (p.lacks.length) throw fault('PLUGIN_NOT_READ', `${p.manifest}: thiếu ${p.lacks.join(', ')}`);
  return { host: found[0], ...p };
}

/** The entries of Hardware Studio in the settings of a client, as its installer has written them. */
export function configOf(host, file) {
  const what = host === 'codex' ? 'config.toml' : 'claude_desktop_config.json';
  let all;
  if (host === 'codex') {
    try {
      all = tomlOf(readFileSync(file, 'utf8')).mcp_servers;
    } catch (e) {
      throw fault('PLUGIN_NOT_READ', `${what}: ${e.message}`);
    }
  } else all = json(file, what).mcpServers;
  const ours = Object.fromEntries(Object.entries(all ?? {}).filter(([k]) => k.startsWith('hardware-studio-')));
  // What Codex waits for a tool says nothing about what is started.
  const waits = Object.fromEntries(Object.entries(ours).map(([k, v]) => [k, v.tool_timeout_sec ?? null]));
  for (const v of Object.values(ours)) delete v.tool_timeout_sec;
  return { host, manifest: what, config: what, about: {}, name: null, version: null, servers: servers(ours, what), waits };
}
