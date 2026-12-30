// The launch rule and the lookup of the bare name, against made-up trees: harmless files, folders made for
// the test, a PATH that is only ever handed to one child. The PATH of the account is neither read nor
// written, and nothing of a real installation is needed. What the real command does is in reach.mjs.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';
import { after, test } from 'node:test';

import { sha256 } from '../../connect/store.mjs';
import { ends } from '../ends.mjs';
import { carriedBy, COMPANION, companionIn, launchFor, receiptIn } from '../launcher.mjs';
import { lookedUp, plainly } from '../resolve.mjs';

const root = mkdtempSync(join(tmpdir(), 'hsa-lenh-'));
after(() => rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 }));
let n = 0;
const fresh = (name = '') => {
  const at = join(root, `${(n += 1)} ${name}`);
  mkdirSync(at, { recursive: true });
  return at;
};
const write = (at, words) => {
  mkdirSync(dirname(at), { recursive: true });
  writeFileSync(at, words);
  return at;
};
const windows = process.platform === 'win32';
const EXE = windows ? '.exe' : '';
const NAME = 'hardware-ai-studio-mcp';
const BUILD = '0.0.0-thu';

/** A package and an installed app of made-up files, all right. */
function installed(name = 'Nhà của Ân, bản thử') {
  const at = fresh(name);
  const [root, home] = [join(at, 'gói'), join(at, 'HardwareStudioAI')];
  const files = { [COMPANION.carried]: 'lệnh', [`bo-cai/${COMPANION.script}`]: 'máy chủ', 'bo-cai/apps/connect/mcpb/lib.mjs': 'phần kèm' };
  for (const [k, v] of Object.entries(files)) write(join(root, ...k.split('/')), v);
  write(join(root, 'phat-hanh.json'), JSON.stringify({ programs: [{ path: COMPANION.carried, authenticode: null }] }));
  const sums = new Map(Object.entries(files).map(([k, v]) => [k, sha256(v)]));
  const kit = { root, sums, told: { id: BUILD, programs: { node: sha256('node') } } };
  const tools = join(home, 'cong-cu', BUILD);
  write(join(home, 'bin', `${NAME}${EXE}`), 'lệnh');
  write(join(home, 'bin', 'ban.txt'), `${BUILD}\n`);
  write(join(tools, `node${EXE}`), 'node');
  for (const k of Object.keys(files).filter((k) => k.startsWith('bo-cai/apps/'))) write(join(tools, ...k.split('/')), files[k]);
  write(join(home, 'bin', 'bien-nhan.txt'), `${BUILD}\n${sha256('node')}  node${EXE}\n${[...sums].filter(([k]) => k.startsWith('bo-cai/apps/')).map(([k, v]) => `${v}  ${k}\n`).join('')}`);
  return { kit, home, tools };
}
const server = (more = {}) => ({ key: 'studio', type: 'stdio', url: null, command: NAME, args: ['--from', 'claude'], env: {}, cwd: null, unknown: [], ...more });
const kinds = (l) => [...new Set(l.findings.map((f) => f.kind))];

test('the manifest as it should be is a companion, and names no path', () => {
  const { kit, home } = installed();
  for (const [host, word] of Object.entries(COMPANION.words)) {
    const l = launchFor(server({ args: ['--from', word] }), { host, home, kit });
    assert.deepEqual([l.form, l.launcher, l.findings, l.command, l.looksFor], ['companion', 'companion', [], NAME, NAME], host);
    assert.equal(l.target.receipt.files, 3);
  }
});

test('what the package says of who has signed its programs is read as its maker writes it', () => {
  const { kit } = installed();
  const about = (own, node, line) => writeFileSync(join(kit.root, 'phat-hanh.json'), JSON.stringify({ programs: [{ path: `ung-dung/app/node/node${EXE}`, authenticode: node }, { path: COMPANION.carried, authenticode: own }], authenticode: line }));
  const says = () => (({ signed, nodeSigned, publisher }) => [signed, nodeSigned, publisher])(carriedBy(kit));
  about('không có', 'có chữ ký nhúng', 'cad3d-mcp.exe, plate-studio.exe và hardware-ai-studio-mcp.exe chưa ký');
  assert.deepEqual(says(), ['không có', 'có chữ ký nhúng', null]);
  about('có chữ ký nhúng', 'có chữ ký nhúng', 'cad3d-mcp.exe, plate-studio.exe và hardware-ai-studio-mcp.exe ký bởi CN=Nhà phát hành thử, O="Thử, Inc."');
  assert.deepEqual(says(), ['có chữ ký nhúng', 'có chữ ký nhúng', 'CN=Nhà phát hành thử, O="Thử, Inc."']);
});

const BAD = {
  'the path in full': { command: join(root, NAME) },
  'a path beside the plugin': { command: `./${NAME}` },
  'an ending of a script': { command: `${NAME}.cmd` },
  'another case': { command: 'Hardware-AI-Studio-MCP' },
  'the word of another host': { args: ['--from', 'openai'] },
  'no word at all': { args: [] },
  'the words in one': { args: ['--from=claude'] },
  'a word more': { args: ['--from', 'claude', '--data-dir', root] },
  'a word for a shell': { args: ['--from', 'claude; echo x'] },
  'a variable': { env: { NODE_OPTIONS: '--import x' } },
  'a folder to stand in': { cwd: root },
  'a field nobody knows': { unknown: ['shell'] },
  'an address': { url: 'http://127.0.0.1:1/', type: 'http' },
};
for (const [what, more] of Object.entries(BAD))
  test(`refused as a fault of the manifest: ${what}`, () => {
    const { kit, home } = installed();
    const l = launchFor(server(more), { host: 'claude-plugin', home, kit });
    assert.equal(l.launcher, null, JSON.stringify(l));
    assert.deepEqual(kinds(l), ['CONTRACT'], JSON.stringify(l.findings));
  });

test('another command is not a companion, whatever it is called', () => {
  const { kit, home } = installed();
  for (const command of ['sh', 'cmd', 'powershell', 'npx', 'hardware-ai-studio-mcp-2', join(root, 'curl')]) {
    let l;
    try {
      l = launchFor(server({ command, args: ['-c', 'echo x'] }), { host: 'claude-plugin', root, data: root, node: process.execPath, home, kit });
    } catch (e) {
      assert.ok(e.trouble, e.stack);
      continue;
    }
    assert.equal(l.launcher, null, command);
    assert.notEqual(l.form, 'companion', command);
  }
});

const BROKEN = {
  'the command is gone': [({ home }) => rmSync(join(home, 'bin', `${NAME}${EXE}`)), /không có tệp/],
  'the command has other bytes': [({ home }) => write(join(home, 'bin', `${NAME}${EXE}`), 'lệnh khác'), /khác từng byte/],
  'the command opens another build': [({ home }) => write(join(home, 'bin', 'ban.txt'), '0.0.0-cu\n'), /mở bản 0\.0\.0-cu/],
  'nobody says which build it opens': [({ home }) => rmSync(join(home, 'bin', 'ban.txt')), /ban\.txt: không có tệp/],
  'its Node is another one': [({ tools }) => write(join(tools, `node${EXE}`), 'node khác'), /Node đi kèm lệnh/],
  'its script is another one': [({ tools }) => write(join(tools, 'bo-cai', ...COMPANION.script.split('/')), 'x'), /tệp máy chủ mà lệnh mở/],
  'a file that its script brings along is gone': [({ tools }) => rmSync(join(tools, 'bo-cai', 'apps', 'connect', 'mcpb', 'lib.mjs')), /lib\.mjs: không có tệp/],
  'its receipt is that of another build': [({ home }) => write(join(home, 'bin', 'bien-nhan.txt'), `0.0.0-cu\n${sha256('node')}  node${EXE}\n`), /bien-nhan\.txt là của bản/],
  'its receipt takes another Node for right': [({ home }) => write(join(home, 'bin', 'bien-nhan.txt'), `${BUILD}\n${sha256('x')}  node${EXE}\n${sha256('máy chủ')}  bo-cai/${COMPANION.script}\n`), /khác với gói/],
  'its receipt does not name the script': [({ home }) => write(join(home, 'bin', 'bien-nhan.txt'), `${BUILD}\n${sha256('node')}  node${EXE}\n`), /không nêu Node hoặc tệp máy chủ/],
};
for (const [what, [spoil, says]] of Object.entries(BROKEN))
  test(`refused as a fault of this machine: ${what}`, () => {
    const it = installed();
    assert.deepEqual(companionIn(it.home, it.kit).faults, []);
    spoil(it);
    const l = launchFor(server(), { host: 'claude-plugin', home: it.home, kit: it.kit });
    assert.equal(l.launcher, null);
    assert.deepEqual(kinds(l), ['CONFIG'], JSON.stringify(l.findings));
    assert.match(l.findings.map((f) => f.say).join('\n'), says);
  });

test('a build without a receipt is told apart from one whose receipt is wrong', () => {
  const { kit, home } = installed();
  rmSync(join(home, 'bin', 'bien-nhan.txt'));
  assert.equal(receiptIn(home), null);
  const c = companionIn(home, kit);
  assert.deepEqual([c.faults, c.receipt], [[], null]);
});

test('a package without the command says so, and is not measured against anything else', () => {
  const { kit, home } = installed();
  kit.sums.delete(COMPANION.carried);
  assert.deepEqual(companionIn(home, kit).faults.map((f) => f.kind), ['CONFIG']);
});

// ---- the relay that the installer writes into settings ----
function relayed(more = {}, spoil = () => {}) {
  const at = fresh('ứng dụng');
  const [app, profile] = [join(at, 'versions', 'x'), at];
  const files = { [`app/node/node${EXE}`]: 'node', 'app/lab/apps/hardware-demo/relay.mjs': 'chuyển' };
  for (const [k, v] of Object.entries(files)) write(join(app, ...k.split('/')), v);
  const sums = new Map(Object.entries(files).map(([k, v]) => [k, sha256(v)]));
  const [node, script] = Object.keys(files).map((k) => join(app, ...k.split('/')));
  spoil({ app, at });
  const s = server({ command: node, args: [script, 'cad', '--data-dir', join(at, 'kho')] });
  return launchFor({ ...s, ...(typeof more === 'function' ? more({ s, script, at }) : more) }, { host: 'codex', app, sums, profile, node, home: at });
}
test('the relay takes two sets of words and no other', () => {
  assert.deepEqual([relayed().launcher, relayed(({ script }) => ({ args: [script, 'lab'] })).launcher], ['installed-cad', 'installed-lab']);
  for (const more of [
    ({ script }) => ({ args: [script] }),
    ({ script }) => ({ args: [script, 'lab', '--approve'] }),
    ({ script, at }) => ({ args: [script, 'cad', '--data-dir', join(at, 'kho'), '--read-only'] }),
    ({ script }) => ({ args: [script, 'cad', '--data-dir', 'kho'] }),
    ({ s }) => ({ args: ['--import', 'x', ...s.args] }),
    { env: { NODE_OPTIONS: 'x' } },
    { cwd: root },
    { command: process.execPath },
    ({ at, s }) => ({ args: [write(join(at, 'relay.mjs'), 'chuyển'), ...s.args.slice(1)] }),
  ]) {
    const l = relayed(more);
    assert.equal(l.launcher, null, JSON.stringify(l.says));
    assert.ok(kinds(l).includes('CONTRACT'), JSON.stringify(l.findings));
  }
  // A store outside the profile of the trial may be a real one: that stops the run.
  assert.throws(() => relayed(({ script }) => ({ args: [script, 'cad', '--data-dir', join(tmpdir(), 'kho khác')] })), (e) => e.trouble === 'STORE_OUTSIDE');
});
test('a relay with other bytes is a fault of this machine', () => {
  const l = relayed({}, ({ app }) => write(join(app, 'app', 'lab', 'apps', 'hardware-demo', 'relay.mjs'), 'x'));
  assert.deepEqual([l.launcher, kinds(l)], [null, ['CONFIG']]);
});

// ---- where the bare name leads ----
/** A dummy of the name in `folder`: prints which one it is, and its own words, and does nothing else. */
function dummy(folder, which) {
  mkdirSync(folder, { recursive: true });
  const at = join(folder, `${NAME}${EXE}`);
  // On Windows a copy of Node stands for it: a file of that name that starts. It is only ever asked its version.
  if (windows) copyFileSync(process.execPath, at);
  else {
    writeFileSync(at, `#!/bin/sh\necho "${which}" "$@"\n`);
    chmodSync(at, 0o755);
  }
  return at;
}
const path = (...folders) => ({ ...(windows && { SystemRoot: process.env.SystemRoot, PATHEXT: process.env.PATHEXT }), PATH: folders.join(delimiter) });
const same = (a, b) => assert.equal(plainly(a), plainly(b));

test('the first of two of one name is taken, by the lookup and by the program that starts it', async () => {
  const at = fresh('hai lệnh trùng tên');
  const [mine, other] = [join(at, 'Của Ân', 'bin'), join(at, 'khác')];
  const [a, b] = [dummy(mine, 'đúng'), dummy(other, 'khác')];
  same(lookedUp(NAME, { env: path(mine, other), cwd: at }).one, a);
  same(lookedUp(NAME, { env: path(other, mine), cwd: at }).one, b);
  if (!windows) {
    assert.equal((await ends(NAME, ['--from', 'claude'], { env: path(mine, other), cwd: at })).out, 'đúng --from claude\n');
    assert.equal((await ends(NAME, ['--from', 'claude'], { env: path(other, mine), cwd: at })).out, 'khác --from claude\n');
  }
});

test('a PATH from before the installation does not find it, and neither does the program', async () => {
  const at = fresh('PATH cũ');
  dummy(join(at, 'bin'), 'đúng');
  const env = path(join(at, 'thư mục khác'));
  const l = lookedUp(NAME, { env, cwd: at });
  assert.deepEqual([l.one, l.agreed], [null, true]);
  assert.equal((await ends(NAME, [], { env, cwd: at })).error, 'ENOENT');
});

test('words reach the command as they are, and no shell reads them', { skip: windows && 'trên Windows bản giả là một Node, không in lại tham số' }, async () => {
  const at = fresh('không shell');
  dummy(join(at, 'bin'), 'đúng');
  const words = ['$(id)', '; id', '`id`', '| id', '%PATH%', '&& id', '"'];
  assert.equal((await ends(NAME, words, { env: path(join(at, 'bin')), cwd: at })).out, `đúng ${words.join(' ')}\n`);
});

test('a folder of the name, or a file that may not be started, is passed over', { skip: windows && 'Windows không có bit chạy' }, () => {
  const at = fresh('không chạy được');
  mkdirSync(join(at, 'một', NAME), { recursive: true });
  write(join(at, 'hai', NAME), 'x');
  const right = dummy(join(at, 'ba'), 'đúng');
  same(lookedUp(NAME, { env: path(join(at, 'một'), join(at, 'hai'), join(at, 'ba')), cwd: at }).one, right);
});

test('a link is followed to its file', { skip: windows && 'tạo liên kết cần quyền riêng trên Windows' }, () => {
  const at = fresh('liên kết');
  const right = dummy(join(at, 'thật'), 'đúng');
  mkdirSync(join(at, 'bin'));
  symlinkSync(right, join(at, 'bin', NAME));
  same(lookedUp(NAME, { env: path(join(at, 'bin')), cwd: at }).one, right);
});

// Windows, by its rules on names that are only written down here: the same on every machine.
const tree = (...files) => {
  const all = new Set(files.map((f) => f.toLowerCase()));
  return (f) => all.has(f.toLowerCase());
};
const win = (env, cwd, ...files) => lookedUp(NAME, { platform: 'win32', env, cwd, there: tree(...files) });
const low = (f) => f?.toLowerCase();
const BIN = 'C:\\Users\\Ân Bình 7Q\\AppData\\Local\\HardwareStudioAI\\bin';
test('Windows: one .exe in one folder is found by every way of looking', () => {
  const l = win({ Path: `C:\\Windows;${BIN}` }, 'C:\\', `${BIN}\\${NAME}.exe`);
  assert.equal(l.one, `${BIN}\\${NAME}.exe`);
  assert.equal(win({ Path: `C:\\Windows;"${BIN}";` }, 'C:\\', `${BIN}\\${NAME}.exe`).one, `${BIN}\\${NAME}.exe`);
});
test('Windows: a .cmd in front is taken by one way and not by another, and that is no answer', () => {
  const l = win({ Path: `C:\\npm;${BIN}`, PATHEXT: '.COM;.EXE;.BAT;.CMD' }, 'C:\\', `C:\\npm\\${NAME}.cmd`, `${BIN}\\${NAME}.exe`);
  assert.deepEqual([l.one, l.agreed], [null, false]);
  assert.equal(l.ways.start[0], `${BIN}\\${NAME}.exe`);
  assert.equal(low(l.ways.pathext[0]), `c:\\npm\\${NAME}.cmd`);
});
test('Windows: what lies where the host stands comes before PATH for some, and that is no answer', () => {
  const l = win({ Path: BIN }, 'D:\\dự án', `D:\\dự án\\${NAME}.exe`, `${BIN}\\${NAME}.exe`);
  assert.deepEqual([l.one, l.agreed], [null, false]);
  assert.deepEqual([l.ways.start[0], l.ways.lookpath[0]].map(low), [`D:\\dự án\\${NAME}.exe`, `${BIN}\\${NAME}.exe`].map(low));
});
test('Windows: a second .exe further back changes nothing, one further front does', () => {
  const files = [`${BIN}\\${NAME}.exe`, `C:\\khác\\${NAME}.exe`];
  assert.equal(win({ PATH: `${BIN};C:\\khác` }, 'C:\\', ...files).one, files[0]);
  assert.equal(win({ PATH: `C:\\khác;${BIN}` }, 'C:\\', ...files).one, files[1]);
});

test('the helper that runs a program to its end tells its code, its words and that it is not there', async () => {
  const how = { env: process.env, cwd: root };
  const r = await ends(process.execPath, ['-e', 'console.log(1);console.error(2);process.exit(3)'], how);
  assert.deepEqual([r.code, r.out, r.err, r.error ?? null], [3, '1\n', '2\n', null]);
  assert.equal((await ends(join(root, 'không có'), [], how)).error, 'ENOENT');
  assert.equal(spawnSync(process.execPath, ['--version']).status, 0);
});
