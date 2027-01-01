// Whether the reader of the components finds what must not be in one. The components here are made up:
// they have the shape of A's and none of A's files.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { sha256 } from '../../connect/store.mjs';
import { VERDICT, WHERE, against, againstList, digest, faults } from '../components.mjs';

const file = (path, body, runs = false) => ({ path, bytes: Buffer.isBuffer(body) ? body : Buffer.from(typeof body === 'string' ? body : JSON.stringify(body)), runs });
const sorted = (files) => files.sort((a, b) => (a.path < b.path ? -1 : 1));
const plugin = (more = [], servers = { studio: { command: 'hardware-ai-studio-mcp', args: ['--from', 'claude'] } }, manifest = { name: 'x' }) =>
  sorted([file('.claude-plugin/plugin.json', manifest), file('.mcp.json', { mcpServers: servers }), file('README.md', 'Đọc'), ...more]);
const MAIN = 'apps/connect/mcpb/index.mjs';
const PART = 'apps/hardware-demo/part.mjs';
const extension = ({ main = "import { join } from 'node:path';\nimport { a } from '../../hardware-demo/part.mjs';\na(join('x'));\n", part = 'export const a = 1;\n', more = [], server = {} } = {}) =>
  sorted([file('manifest.json', { server: { type: 'node', entry_point: MAIN, mcp_config: { command: 'node', args: [`\${__dirname}/${MAIN}`], env: {} }, ...server } }), file(MAIN, main), file(PART, part), ...more]);

test('a component that keeps to the rules has no fault', () => {
  assert.deepEqual(faults('claude-plugin', plugin()), []);
  assert.deepEqual(faults('mcpb', extension()), []);
});

test('a plugin that brings more than text, or starts something else, is found', () => {
  const studio = { command: 'hardware-ai-studio-mcp', args: ['--from', 'claude'] };
  for (const [why, files, want] of [
    ['a script', plugin([file('run.sh', 'x')]), /run\.sh: a plugin of text has no such file/],
    ['a program under another name', plugin([file('icon.png', Buffer.from('MZ\x90\0'))]), /icon\.png: a program/],
    ['hooks', plugin([file('hooks/hooks.json', {})]), /a folder hooks/],
    ['hooks in the manifest', plugin([], { studio }, { name: 'x', hooks: './h.json' }), /manifest: hooks/],
    ['servers in the manifest', plugin([], { studio }, { name: 'x', mcpServers: {} }), /servers beside/],
    ['a second list', plugin([file('mcp.json', {})]), /more than one list/],
    ['a second server', plugin([], { studio, more: studio }), /the launch/],
    ['another command', plugin([], { studio: { ...studio, command: 'node' } }), /the launch/],
    ['another word', plugin([], { studio: { ...studio, args: ['--from', 'claude', '--data-dir', 'x'] } }), /the launch/],
    ['variables', plugin([], { studio: { ...studio, env: { NODE_OPTIONS: '--require x' } } }), /the launch/],
    ['a place elsewhere', plugin([], { studio: { type: 'http', url: 'https://example.com/mcp' } }), /the launch/],
    ['a home folder', plugin([file('GHI.md', 'C:\\Users\\ai-do\\x')]), /a folder under Users/],
    ['a key', plugin([file('GHI.md', `ghp_${'a'.repeat(36)}`)]), /a key/],
    ['a file that may be run', plugin([file('LICENSE', 'MIT', true)]), /may be run/],
  ]) assert.match(faults('claude-plugin', files).join('\n'), want, why);
});

test('a script that reaches out, or runs what it is given, is found', () => {
  for (const [why, made, want] of [
    ['a line', { part: "import net from 'node:net';\nexport const a = 1;\n" }, /asks for node:net/],
    ['a package', { part: "import x from 'left-pad';\nexport const a = 1;\n" }, /asks for left-pad/],
    ['fetch', { part: "export const a = () => fetch('https://example.com');\n" }, /part\.mjs: fetch/],
    ['eval behind what looks like a comment', { part: "export const a = ' // '; eval(a);\n" }, /eval/],
    ['a module by a name that is made', { part: "export const a = () => import('node:' + 'net');\n" }, /import\(\)/],
    ['programs', { part: "import { spawn } from 'node:child_process';\nexport const a = spawn;\n" }, /starts programs/],
    ['a shell', { main: "import { a } from '../../hardware-demo/part.mjs';\na({ shell: true });\n" }, /a shell/],
    ['a file that is not there', { main: "import { a } from './nowhere.mjs';\na();\n" }, /nowhere\.mjs is not in/],
    ['a file that nobody asks for', { more: [file('apps/more.mjs', 'x;')] }, /nothing asks for it/],
    ['variables', { server: { mcp_config: { command: 'node', args: [`\${__dirname}/${MAIN}`], env: { A: '1' } } } }, /sets variables/],
    ['another start on Windows', { server: { platform_overrides: { win32: { command: 'cmd' } } } }, /platform_overrides/],
  ]) assert.match(faults('mcpb', extension(made)).join('\n'), want, why);
});

test('what was not read is not taken, whoever says so', () => {
  const files = plugin();
  const listed = files.map((f) => ({ path: f.path, bytes: f.bytes.length, sha256: sha256(f.bytes) }));
  const v = { components: [{ id: 'claude-plugin', verdict: 'ACCEPTED', contentSha256: digest(files), files: listed, source: [] }] };
  assert.deepEqual(against(v, 'claude-plugin', files), []);
  assert.match(against({ components: [] }, 'claude-plugin', files).join(), /nobody has read it/);
  const turned = files.map((f) => (f.path === 'README.md' ? { ...f, bytes: Buffer.from(f.bytes.map((b, k) => (k ? b : b ^ 1))) } : f));
  assert.match(against(v, 'claude-plugin', turned).join(), /differs in README\.md/);
  assert.match(against(v, 'claude-plugin', files.slice(1)).join(), /was not read/);
  assert.match(against({ components: [{ ...v.components[0], verdict: 'REJECTED' }] }, 'claude-plugin', files).join(), /REJECTED/);
  // Somebody has put the digest of the package at hand beside the files of the one that was read.
  assert.match(against({ components: [{ ...v.components[0], contentSha256: digest(turned) }] }, 'claude-plugin', turned).join(), /not that of the files named/);
});

test('the two files of the verdict say the same, and of all four', () => {
  const v = JSON.parse(readFileSync(VERDICT, 'utf8'));
  const four = JSON.parse(readFileSync(new URL('approved.json', VERDICT), 'utf8'));
  assert.deepEqual(v.components.map((c) => c.id).sort(), Object.keys(WHERE).sort());
  assert.deepEqual(four.plugins.map((p) => [p.host, p.sha256]), v.components.map((c) => [c.id, c.contentSha256]));
  assert.equal(four.schema, 'hsa.approved-launchers/v1');
  for (const c of v.components) assert.equal(sha256(c.files.map((f) => `${f.path}\0${f.sha256}\n`).join('')), c.contentSha256, c.id);
  // A list that says the same is taken; one digest, one file of the source or one component aside is not.
  const list = { components: structuredClone(v.components) };
  assert.deepEqual(againstList(v, list), []);
  for (const change of [(l) => (l[0].contentSha256 = '0'.repeat(64)), (l) => (l[3].source[0].sha256 = '0'.repeat(64)), (l) => l.pop(), (l) => delete l[3].archiveSha256]) {
    const other = structuredClone(list);
    change(other.components);
    assert.notDeepEqual(againstList(v, other), []);
  }
});
