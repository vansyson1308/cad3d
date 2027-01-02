// A part of the checks that goes wrong as its first argument says, for the tests of `supervise.mjs`.
//   node part.mjs HOW FILE

import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';

const [how, file] = process.argv.slice(2);
const say = (status, checks) => writeFileSync(file, JSON.stringify({ status, checks }));
const [ok, bad] = [{ id: 'X01', status: 'PASS' }, { id: 'X02', status: 'FAIL' }];
const HOW = {
  good: () => say('PASS', [ok]),
  // Ends with 0 and has nothing to show for it.
  silent: () => {},
  empty: () => say('PASS', []),
  half: () => writeFileSync(file, '{"status":"PASS","chec'),
  liar: () => say('PASS', [ok, bad]),
  twice: () => say('PASS', [ok, ok]),
  // The report says that something failed, and the exit code does not.
  kind: () => say('FAIL', [bad]),
  dies: () => {
    say('PASS', [ok]);
    process.kill(process.pid, 'SIGKILL');
  },
  // Hangs, with a child of its own that would hang on without it.
  hangs: () => {
    const child = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore' });
    writeFileSync(`${file}.pid`, String(child.pid));
    setInterval(() => {}, 1000);
  },
};
HOW[how]();
