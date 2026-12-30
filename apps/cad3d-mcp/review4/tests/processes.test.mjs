// Which processes come of one, and which of them Windows has put there by itself.
//   node --test processes.test.mjs

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { test } from 'node:test';

import { comeOf, consoleOfSystem, imagesOf, plainly } from '../resolve.mjs';

const ROOT = 'C:\\Windows';
const HOST = 'C:\\Windows\\system32\\conhost.exe';
const one = (more = {}) => ({ pid: 9, parent: 2, begun: 5, file: HOST, line: `\\??\\${HOST} 0x4`, ...more });

test('the whole tree is told, children of children as well, and no stranger with a number that was used before', () => {
  const all = [[7, 1, 5], [9, 7, 6], [4, 9, 7], [8, 7, 2], [3, 1, 9]].map(([pid, parent, begun]) => ({ pid, parent, begun }));
  assert.deepEqual(comeOf(7, all).map((p) => p.pid), [7, 9, 4]);
  assert.deepEqual(comeOf(99, all), []);
});

test('the console that Windows adds is known by its file, by what it was called with, and by starting nothing', () => {
  assert.ok(consoleOfSystem(one(), [one()], ROOT));
  assert.ok(consoleOfSystem(one({ line: `\\??\\${HOST.toUpperCase()} 0xffffffff -ForceV1` }), [], ROOT));
  for (const [why, p] of Object.entries({
    'another folder': one({ file: 'C:\\Users\\Ân\\conhost.exe', line: '\\??\\C:\\Users\\Ân\\conhost.exe 0x4' }),
    'the name of the right file, another file': one({ file: 'C:\\Users\\Ân\\conhost.exe' }),
    'told to run a program': one({ line: `${HOST} cmd.exe /c echo x` }),
    'a program after the number': one({ line: `\\??\\${HOST} 0x4 cmd.exe` }),
    'without a window, for another program': one({ line: `\\??\\${HOST} --headless --width 80 0x4` }),
    'nothing is known of its call': one({ line: null }),
    'nothing is known of its file': one({ file: null }),
    'another program of the system': one({ file: 'C:\\Windows\\system32\\cmd.exe', line: '\\??\\C:\\Windows\\system32\\cmd.exe 0x4' }),
  })) assert.ok(!consoleOfSystem(p, [p], ROOT), why);
  assert.ok(!consoleOfSystem(one(), [one(), { pid: 11, parent: 9, begun: 6 }], ROOT), 'it has started a program');
  assert.ok(consoleOfSystem(one(), [one(), { pid: 11, parent: 9, begun: 4 }], ROOT), 'an older program whose parent had this number before');
  assert.ok(!consoleOfSystem(one(), [], ''), 'a system without Windows');
});

test('on this machine: a program and the one that it starts are told, and nothing else but a console of Windows', { skip: !['linux', 'win32'].includes(process.platform) && 'this system does not tell' }, async () => {
  const child = 'console.log("con"); setInterval(() => {}, 1000)';
  const p = spawn(process.execPath, ['-e', `require('child_process').spawn(process.execPath, ['-e', ${JSON.stringify(child)}], { stdio: ['ignore', 'inherit', 'inherit'], windowsHide: true }); process.stdin.on('end', () => process.exit()).resume()`], { stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true });
  let all;
  try {
    await once(p.stdout, 'data');
    all = imagesOf(p.pid);
  } finally {
    // The inner one first: nobody is left behind.
    for (const x of (all ?? []).filter((x) => !x.system && x.pid !== p.pid)) process.kill(x.pid);
    p.kill();
    await once(p, 'close');
  }
  assert.ok(all, 'this machine does not tell');
  const own = all.filter((x) => !x.system);
  assert.deepEqual(own.map((x) => plainly(x.file)), [plainly(process.execPath), plainly(process.execPath)], JSON.stringify(all, null, 1));
  assert.ok(own[1].line.includes('con'));
  if (process.platform !== 'win32') assert.equal(all.length, 2);
});
