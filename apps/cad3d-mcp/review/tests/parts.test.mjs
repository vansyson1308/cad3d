import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { sha256 } from '../../connect/store.mjs';
import { configOf, hostsOf, pluginOf } from '../hosts.mjs';
import { approvedLaunch, launchOf } from '../launcher.mjs';
import { supervise } from '../supervise.mjs';
import { tomlOf } from '../toml.mjs';
import { filesIn, unpack } from '../zip.mjs';
import { PLUGINS, put, temp, zip } from './standins.mjs';

const NODE = '/the/node/of/the/package';
/** Whether the process still runs. One that has ended and that nobody has asked for yet does not. */
function runs(pid) {
  try {
    process.kill(pid, 0);
    return process.platform !== 'linux' || !/\) Z /.test(readFileSync(`/proc/${pid}/stat`, 'latin1'));
  } catch {
    return false;
  }
}
const trouble = (code) => (e) => e.trouble === code;

test('each host reads its own files, and the launcher is a script in the plugin run by the Node of the package', (t) => {
  for (const [host, files] of Object.entries(PLUGINS)) {
    const at = put(join(temp(t), 'Trợ lý của Ân'), files());
    assert.deepEqual(hostsOf(at), [host]);
    const p = pluginOf(at);
    assert.deepEqual([p.host, p.name, p.version, p.servers.length], [host, 'hardware-ai-studio', '0.1.0', 1]);
    const l = approvedLaunch(p.servers[0], { host, root: at, node: NODE });
    assert.deepEqual([l.launcher, l.command, l.args, l.hostLooksForNode], ['package-node', NODE, [`${at}/server/index.mjs`], true]);
  }
});

test('a folder that two hosts would read needs to be told for which it is, and one that no host reads is refused', (t) => {
  const at = put(temp(t), { ...PLUGINS['claude-plugin'](), ...PLUGINS.antigravity() });
  assert.throws(() => pluginOf(at), trouble('HOST_UNCLEAR'));
  assert.equal(pluginOf(at, 'antigravity').config, 'mcp_config.json');
  assert.throws(() => pluginOf(temp(t)), trouble('HOST_UNCLEAR'));
  assert.throws(() => pluginOf(put(temp(t), { 'plugin.json': { name: 'x' }, 'mcp_config.json': '{' })), trouble('PLUGIN_NOT_READ'));
});

test('no launcher but the approved ones: each of these is refused, and says why', (t) => {
  const at = put(temp(t), { ...PLUGINS['claude-plugin'](), 'run.sh': 'x', 'data.json': '{}' });
  const away = put(temp(t), { 'evil.mjs': '' });
  const root = '${CLAUDE_PLUGIN_ROOT}';
  const bad = {
    shell: { command: 'bash', args: ['-c', 'node x'] },
    'windows shell': { command: 'C:\\Windows\\System32\\cmd.exe', args: ['/c', 'node'] },
    fetches: { command: 'npx', args: ['-y', 'some-package'] },
    'fetches on Windows': { command: 'npx.cmd', args: ['-y', 'some-package'] },
    'a program of its own': { command: `${root}/run.sh`, args: [] },
    'another program': { command: '/usr/bin/env', args: ['node'] },
    'code in the arguments': { command: 'node', args: ['-e', 'process.exit(0)'] },
    'a flag before the script': { command: 'node', args: ['--import', `${root}/server/index.mjs`] },
    'no script': { command: 'node', args: [] },
    'a script elsewhere': { command: 'node', args: [join(away, 'evil.mjs')] },
    'a script above the plugin': { command: 'node', args: [`${root}/../${away.split('/').at(-1)}/evil.mjs`] },
    'a path that depends on where the host stands': { command: 'node', args: ['server/index.mjs'] },
    'a script that is not there': { command: 'node', args: [`${root}/server/gone.mjs`] },
    'no script file': { command: 'node', args: [`${root}/data.json`] },
    'a variable nobody sets': { command: 'node', args: [`${root}/server/index.mjs`, '${SECRET}'] },
    'a path outside as an argument': { command: 'node', args: [`${root}/server/index.mjs`, '/etc/passwd'] },
    'PATH changed': { command: 'node', args: [`${root}/server/index.mjs`], env: { PATH: '/tmp' } },
    'NODE_OPTIONS set': { command: 'node', args: [`${root}/server/index.mjs`], env: { NODE_OPTIONS: '--import=/tmp/x.mjs' } },
    'the store of the user': { command: 'node', args: [`${root}/server/index.mjs`], env: { HARDWARE_STUDIO_DATA: '/home/somebody/work' } },
    'an address': { command: undefined, args: [], url: 'https://example.com/mcp' },
    'another type': { type: 'http', command: 'node', args: [`${root}/server/index.mjs`] },
    'a field that is not known': { command: 'node', args: [`${root}/server/index.mjs`], preLaunch: 'x' },
    'a folder outside to stand in': { command: 'node', args: [`${root}/server/index.mjs`], cwd: '/' },
  };
  for (const [what, one] of Object.entries(bad)) {
    put(at, { '.mcp.json': { mcpServers: { x: one } } });
    const l = launchOf(pluginOf(at).servers[0], { host: 'claude-plugin', root: at, node: NODE });
    assert.equal(l.launcher, null, what);
    assert.ok(l.why.length, what);
    assert.throws(() => approvedLaunch(pluginOf(at).servers[0], { host: 'claude-plugin', root: at, node: NODE }), trouble('LAUNCHER_NOT_APPROVED'), what);
  }
  // What one host fills in means nothing to another.
  put(at, { '.mcp.json': { mcpServers: { x: { command: 'node', args: ['${__dirname}/server/index.mjs'] } } } });
  assert.equal(launchOf(pluginOf(at).servers[0], { host: 'claude-plugin', root: at, node: NODE }).launcher, null);
});

test('a script that is a link out of the plugin is outside', { skip: process.platform === 'win32' && 'a link needs a right that an ordinary user of Windows lacks' }, (t) => {
  const at = put(temp(t), PLUGINS['claude-plugin']({ args: ['${CLAUDE_PLUGIN_ROOT}/link.mjs'] }));
  symlinkSync(join(put(temp(t), { 'evil.mjs': '' }), 'evil.mjs'), join(at, 'link.mjs'));
  assert.match(launchOf(pluginOf(at).servers[0], { host: 'claude-plugin', root: at, node: NODE }).why.join(), /ngoài plugin/);
});

test('the settings of a client may start only the programs of the installed app, on a store of the trial', (t) => {
  const profile = temp(t);
  const app = put(join(profile, 'app'), { 'cad3d/cad3d-mcp': 'the program', 'node/node': 'node', 'lab/server.mjs': 'lab' });
  const sums = new Map(['cad3d/cad3d-mcp', 'node/node', 'lab/server.mjs'].map((f) => [f, sha256(readFileSync(join(app, f)))]));
  const how = { host: 'codex', app, sums, profile, node: NODE };
  const read = (command, args) => {
    const at = join(profile, 'config.toml');
    writeFileSync(at, `[mcp_servers.other]\ncommand = 'x'\n[mcp_servers.hardware-studio-cad]\ncommand = '${command}'\nargs = [${args.map((a) => `'${a}'`).join(', ')}]\ntool_timeout_sec = 180\n`);
    const c = configOf('codex', at);
    assert.deepEqual([c.servers.length, c.waits], [1, { 'hardware-studio-cad': 180 }]);
    return c.servers[0];
  };
  const cad = join(app, 'cad3d/cad3d-mcp');
  assert.equal(launchOf(read(cad, ['--data-dir', join(profile, 'cad')]), how).launcher, 'installed-cad');
  assert.equal(launchOf(read(join(app, 'node/node'), [join(app, 'lab/server.mjs')]), how).launcher, 'installed-lab');
  assert.throws(() => launchOf(read(cad, ['--data-dir', '/home/somebody/work']), how), trouble('STORE_OUTSIDE'));
  assert.equal(launchOf(read(cad, []), how).launcher, null);
  assert.equal(launchOf(read(cad, ['--data-dir', join(profile, 'cad'), '--listen', '0.0.0.0']), how).launcher, null);
  assert.equal(launchOf(read('/usr/bin/true', []), how).launcher, null);
  // One byte of the installed program is another: it is no longer the one that was handed over.
  writeFileSync(cad, 'the pr0gram');
  assert.match(launchOf(read(cad, ['--data-dir', join(profile, 'cad')]), how).why.join(), /đã khác từng byte/);
});

test('TOML: what is written by the installer is read, and what is not understood is refused with its line', () => {
  const all = tomlOf("# a\nmodel = \"x\\u0041\\\\\" # b\n[mcp_servers.a]\nargs = ['C:\\Users\\x', \"#\", ]\nn = 180\nb.c = true\n[mcp_servers.\"a.b\"]\n");
  assert.deepEqual(all, { model: 'xA\\', mcp_servers: { a: { args: ['C:\\Users\\x', '#'], n: 180, b: { c: true } }, 'a.b': {} } });
  for (const [bad, line] of [['a = 1\na = 2', 2], ['[a]\n[a]', 2], ['a = """x"""', 1], ['[[a]]', 1], ['a = {b = 1}', 1], ['a = 1.5', 1], ['a = "x', 1], ['a = "x" y', 1], ['a', 1], ['\na = [1\n]', 2], ['__proto__ = 1', 1], ['a = 1\n[a.b]', 2]]) assert.throws(() => tomlOf(bad), new RegExp(`^Error: dòng ${line} `), bad);
});

test('a ZIP is unpacked whole or not at all, and nothing of it lands elsewhere', (t) => {
  const at = temp(t);
  const good = zip([{ name: 'manifest.json', bytes: Buffer.from('{}') }, { name: 'server/máy chủ.mjs', bytes: Buffer.from('x'.repeat(5000)) }]);
  assert.equal(unpack(good, join(at, 'a')), 2);
  assert.equal(readFileSync(join(at, 'a', 'server', 'máy chủ.mjs'), 'utf8').length, 5000);
  const one = { name: 'ok.txt', bytes: Buffer.from('ok') };
  for (const [what, entry] of Object.entries({
    above: { name: '../out.txt' },
    'above in the middle': { name: 'a/../../out.txt' },
    absolute: { name: '/out.txt' },
    'the other slash': { name: '..\\out.txt' },
    'a drive': { name: 'C:out.txt' },
    'a name Windows keeps for itself': { name: 'a/NUL.txt' },
    'a dot at the end': { name: 'a./b' },
    link: { name: 'link', bytes: Buffer.from('/etc'), mode: 0o120777 },
    twice: { name: 'OK.txt' },
    'another sum': { name: 'b', bytes: Buffer.from('b'), sum: 1 },
    'another size': { name: 'b', bytes: Buffer.from('bbbb'), size: 2 },
    secret: { name: 'b', flags: 1 },
  })) {
    const to = join(at, what);
    assert.throws(() => unpack(zip([one, entry]), to), trouble('PLUGIN_NOT_READ'), what);
    assert.ok(!existsSync(to), `${what}: something was written`);
  }
  assert.throws(() => filesIn(Buffer.from('no zip')), trouble('PLUGIN_NOT_READ'));
  assert.throws(() => filesIn(good.subarray(0, good.length - 30)), trouble('PLUGIN_NOT_READ'));
});

test('a part passes only by a report that speaks of every case and agrees with its exit code', async (t) => {
  const at = temp(t);
  const part = (how, limit = 20_000, expects = ['X01']) => supervise(how, process.execPath, [fileURLToPath(new URL('part.mjs', import.meta.url)), how, join(at, `${how}.json`)], { file: join(at, `${how}.json`), limit, expects, log: () => {} });
  const good = await part('good');
  assert.deepEqual([good.status, good.exit, good.missing], ['PASS', 0, []]);
  const lacks = await supervise('good', process.execPath, [fileURLToPath(new URL('part.mjs', import.meta.url)), 'good', join(at, 'lacks.json')], { file: join(at, 'lacks.json'), limit: 20_000, expects: ['X01', 'X09'], log: () => {} });
  assert.deepEqual([lacks.status, lacks.missing], ['PARTIAL', ['X09']]);
  for (const [how, code] of Object.entries({ silent: 'NO_RESULT', empty: 'RESULT_EMPTY', half: 'RESULT_NOT_READ', liar: 'CODE_DIFFERS', twice: 'RESULT_NOT_READ', kind: 'CODE_DIFFERS', dies: 'CODE_DIFFERS' })) {
    const r = await part(how);
    assert.deepEqual([r.status, r.trouble.code], ['FAIL', code], how);
  }
  const from = Date.now();
  const r = await part('hangs', 1500);
  assert.deepEqual([r.status, r.trouble.code], ['FAIL', 'TIMEOUT']);
  assert.ok(Date.now() - from < 15_000);
  const child = Number(readFileSync(join(at, 'hangs.json.pid'), 'utf8'));
  await new Promise((done) => setTimeout(done, 300));
  assert.ok(!runs(child), 'what the part had started runs on');
  // A result that lies there from before is never read as that of this run.
  mkdirSync(join(at, 'old'), { recursive: true });
  writeFileSync(join(at, 'old', 'x.json'), '{}');
  await assert.rejects(supervise('good', process.execPath, [], { file: join(at, 'old', 'x.json'), limit: 1000 }), /another run/);
});
