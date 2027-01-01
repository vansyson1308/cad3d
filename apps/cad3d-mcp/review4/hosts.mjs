// The hosts as version 3 reads them, with the one that its documentation has two names for, and the
// clients, which are more than the hosts: two of them may read the very same plugin and yet start it in
// two different places. Each client has a code of its own and none is spoken for by another.

import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { isAbsolute, join } from 'node:path';

import { HOSTS, PLUGINS, configOf, hostsOf as hostsOf3, pluginOf as pluginOf3 } from '../review/hosts.mjs';
import { fault } from './trouble.mjs';

export { HOSTS, PLUGINS, configOf };

/**
 * The files that the servers of a Codex plugin may stand in: the one that its manifest names, or else the
 * two names that are looked for. Codex 0.180 opens `.mcp.json` as well as `mcp.json`.
 */
const CODEX = ['.mcp.json', 'mcp.json'];
function codexConfig(folder) {
  let named = null;
  for (const at of ['.codex-plugin/plugin.json', 'plugin.json']) if (named === null && existsSync(join(folder, at))) named = JSON.parse(readFileSync(join(folder, at), 'utf8')).mcpServers ?? null;
  if (typeof named !== 'string') return CODEX.filter((f) => existsSync(join(folder, f)));
  const at = named.replace(/^\.\//, '');
  if (isAbsolute(at) || at.split(/[\\/]/).includes('..')) throw fault('PLUGIN_NOT_READ', `mcpServers: ${named} trỏ ra ngoài plugin`);
  return existsSync(join(folder, at)) ? [at] : [];
}

export function hostsOf(folder) {
  const found = hostsOf3(folder);
  if (!found.includes('codex-plugin') && existsSync(join(folder, 'plugin.json')) && codexConfig(folder).length) found.push('codex-plugin');
  return found;
}

/**
 * A Codex plugin whose servers do not stand in `mcp.json`. Version 3 looks for `mcp.json` alone and is kept as it
 * was handed over, so its reader is given what it knows: a folder of ours with copies of the two files, the
 * one under the name it looks for. The plugin is not touched, and which name was found is told.
 */
function codexPlugin(folder, found) {
  const own = mkdtempSync(join(tmpdir(), 'hsa-doc-'));
  try {
    for (const at of ['plugin.json', '.codex-plugin/plugin.json']) if (existsSync(join(folder, at))) {
      mkdirSync(join(own, at, '..'), { recursive: true });
      copyFileSync(join(folder, at), join(own, at));
    }
    copyFileSync(join(folder, found[0]), join(own, 'mcp.json'));
    return { ...pluginOf3(own, 'codex-plugin'), config: found[0], ...(found.length > 1 && { alsoThere: found.slice(1) }) };
  } finally {
    rmSync(own, { recursive: true, force: true });
  }
}

/** The plugin in `folder`, as `host` reads it. */
export function pluginOf(folder, host = null) {
  const found = host ? [host] : hostsOf(folder);
  if (found.length === 1 && found[0] === 'codex-plugin' && (codexConfig(folder)[0] ?? 'mcp.json') !== 'mcp.json') return codexPlugin(folder, codexConfig(folder));
  return pluginOf3(folder, host ?? (found.length === 1 ? found[0] : null));
}

/**
 * `host` is how its plugin or settings are read, and so whose run it leans on. `names` is how the client
 * puts the name of the server before that of a tool, as far as its documentation tells. `unseen` is what
 * no run by a harness can speak of. `elsewhere` marks a client that may start the command in another
 * machine than this one: the column of its plugin tells that the files are right, and nothing of the client.
 */
export const CLIENTS = [
  { id: 'claude-chat-mcpb', title: 'Claude Desktop, tab Chat, tiện ích .mcpb', host: 'mcpb', names: null, unseen: 'Claude Desktop chạy tệp bằng Node của chính nó. Bản MSIX có vùng tệp riêng, bộ kiểm không thấy.' },
  { id: 'claude-chat-direct', title: 'Claude Desktop, tab Chat, hai mục do bộ cài ghi', host: 'stdio', names: null, unseen: 'Bản MSIX đọc cấu hình ở vùng riêng của gói. Cần nhìn ngay trên máy có bản đó.' },
  { id: 'claude-code-plugin', title: 'Claude Code, plugin', host: 'claude-plugin', names: (plugin, server, tool) => `mcp__plugin_${plugin}_${server}__${tool}`, unseen: 'Lần gọi do một phiên đã đăng nhập thực hiện.' },
  { id: 'claude-cowork-plugin', title: 'Claude Desktop, Cowork, plugin', host: 'claude-plugin', elsewhere: true, names: (plugin, server, tool) => `mcp__plugin_${plugin}_${server}__${tool}`, unseen: 'Cowork có thể chạy lệnh trong máy ảo của nó, nơi không có bản cài của máy chính. Chỉ một phiên Cowork thật mới cho biết.' },
  { id: 'claude-code-direct', title: 'Claude Code, hai mục do bộ cài ghi', host: null, names: (_, server, tool) => `mcp__${server}__${tool}`, unseen: 'Bộ cài gọi chính `claude mcp add`, nên cần Claude Code có trên máy.' },
  { id: 'codex-stdio', title: 'Codex, STDIO do bộ cài ghi', host: 'codex', names: null, unseen: 'Lần gọi do một phiên đã đăng nhập thực hiện.' },
  { id: 'codex-plugin', title: 'Codex, plugin', host: 'codex-plugin', names: null, unseen: 'Máy chủ chạy tại máy chỉ nhận từ đối tác đã được duyệt. Không dựng plugin thế để tính là đạt.' },
  { id: 'antigravity', title: 'Antigravity, plugin', host: 'antigravity', names: (plugin, server, tool) => `mcp_${plugin}_${server}_${tool}`, unseen: 'Lần gọi do một phiên đã đăng nhập thực hiện.' },
];
