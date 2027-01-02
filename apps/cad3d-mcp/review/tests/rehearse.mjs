// Makes stand-ins for the plugins of three hosts out of an extension that is there: its code as it is,
// beside the manifest that each host asks for. They are for a rehearsal of `review.mjs --stand-in`, so
// that the runner is known to work when a plugin arrives. They are nobody's plugins, are handed to
// nobody, and what passes with them says nothing of the ones that they stand for.
//
//   node tests/rehearse.mjs --extension FOLDER --out FOLDER

import { mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { copyTree } from '../../connect/store.mjs';
import { PLUGINS, put } from './standins.mjs';

const { values: given } = parseArgs({ options: { extension: { type: 'string' }, out: { type: 'string' } } });
if (!given.extension || !given.out) {
  console.error('node tests/rehearse.mjs --extension FOLDER --out FOLDER');
  process.exit(2);
}
const manifest = JSON.parse(readFileSync(join(given.extension, 'manifest.json'), 'utf8'));
const script = manifest.server.mcp_config.args[0].replace('${__dirname}/', '');
for (const [host, root] of [['claude-plugin', '${CLAUDE_PLUGIN_ROOT}'], ['codex-plugin', '${PLUGIN_ROOT}'], ['antigravity', '${PLUGIN_ROOT}']]) {
  const to = resolve(given.out, host);
  mkdirSync(given.out, { recursive: true });
  copyTree(given.extension, to);
  const files = PLUGINS[host]({ args: [`${root}/${script}`] });
  delete files['server/index.mjs'];
  for (const f of Object.values(files)) if (f.name) Object.assign(f, { version: manifest.version, description: 'BẢN THẾ để diễn tập bộ kiểm. Không phải plugin, không giao cho ai.' });
  put(to, files);
  console.log(to);
}
