import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import test from 'node:test';

import { noted, scan, verdict, worst } from '../scan.mjs';

const sha256 = (text) => createHash('sha256').update(text).digest('hex');
const TOOL = join(import.meta.dirname, '..', 'scan.mjs');

/** What the tool prints, as its users have shown it. */
const found = (path, ...threats) => `Scan starting...\r\nScan finished.\r\nScanning ${path} found ${threats.length} threats.\r\n\r\n<===========================LIST OF DETECTED THREATS==========================>\r\n${threats.map((t) => `----------------------------- Threat information ------------------------------\r\nThreat                  : ${t}\r\nResources               : 1 total\r\n    file                : ${path}\r\n`).join('')}`;
const nothing = (path) => `Scan starting...\r\nScan finished.\r\nScanning ${path} found no threats.\r\n`;
const FAILED = 'Scan starting...\r\nCmdTool: Failed with hr = 0x800106ba. Check C:\\Windows\\Temp\\MpCmdRun.log for more information\r\n';

const holds = (path, text) => (statSync(path).isDirectory() ? readdirSync(path).some((f) => holds(join(path, f), text)) : readFileSync(path, 'utf8').includes(text));
/** A scanner that knows the test file, and one more thing. */
const good = (calls = []) => ({
  about: { name: 'phép thử', signatureVersion: '1' },
  call: (args) => {
    calls.push(args);
    const path = args[args.indexOf('-File') + 1];
    if (holds(path, 'ANTIVIRUS-TEST-FILE')) return { code: 2, said: found(path, 'Virus:DOS/EICAR_Test_File') };
    return holds(path, 'thứ xấu') ? { code: 2, said: found(path, 'Trojan:Win32/A', 'Trojan:Win32/B') } : { code: 0, said: nothing(path) };
  },
});
const inDir = (then) => {
  const dir = mkdtempSync(join(tmpdir(), 'cad3d-scan-'));
  try {
    mkdirSync(join(dir, 'gói', 'giay-phep'), { recursive: true });
    writeFileSync(join(dir, 'gói', 'a.exe'), 'một');
    writeFileSync(join(dir, 'gói', 'giay-phep', 'b.txt'), 'hai');
    writeFileSync(join(dir, 'c.exe'), 'thứ xấu');
    return then(dir);
  } finally {
    rmSync(dir, { recursive: true });
  }
};

test('a threat, nothing found, and a scan that failed are told apart', () => {
  assert.deepEqual(verdict({ code: 2, said: found('x', 'T/A', 'T/B', 'T/A') }), { status: 'threatFound', threats: ['T/A', 'T/B'] });
  assert.deepEqual(verdict({ code: 0, said: nothing('x') }), { status: 'noThreatFound' });
  // Words before the number: a threat that was found is one, whatever the tool ends with.
  assert.equal(verdict({ code: 0, said: found('x', 'T/A') }).status, 'threatFound');
  // It ends with 2 for both.
  const failed = verdict({ code: 2, said: FAILED });
  assert.equal(failed.status, 'notScanned');
  assert.match(failed.reason, /ended with 2: .*0x800106ba/);
  assert.equal(verdict({ code: 2, said: 'words nobody has seen before' }).status, 'threatFound');
  assert.equal(verdict({ code: 0, said: FAILED }).status, 'notScanned');
  assert.equal(verdict({ code: 1, said: '' }).status, 'notScanned');
  assert.deepEqual(verdict({ code: null, said: nothing('x'), error: 'MpCmdRun.exe: ETIMEDOUT' }), { status: 'notScanned', reason: 'MpCmdRun.exe: ETIMEDOUT' });
});

test('of several the worst counts, and none at all is no scan', () => {
  assert.equal(worst(['noThreatFound', 'notScanned', 'threatFound']), 'threatFound');
  assert.equal(worst(['noThreatFound', 'notScanned']), 'notScanned');
  assert.equal(worst(['noThreatFound', 'noThreatFound']), 'noThreatFound');
  assert.equal(worst([]), 'notScanned');
});

test('every path is scanned as asked, and the record says of which bytes', () => {
  inDir((dir) => {
    const calls = [];
    const r = scan('hai chương trình', [join(dir, 'gói'), join(dir, 'c.exe')], good(calls), dir);
    assert.equal(r.control.status, 'threatFound');
    assert.deepEqual(r.scans.map((s) => [s.what, s.of, s.status, s.exitCode, s.threats ?? null]), [
      ['hai chương trình', 'gói', 'noThreatFound', 0, null], ['hai chương trình', 'c.exe', 'threatFound', 2, ['Trojan:Win32/A', 'Trojan:Win32/B']],
    ]);
    assert.deepEqual(r.scans[0].files, [{ path: 'a.exe', bytes: Buffer.byteLength('một'), sha256: sha256('một') }, { path: 'giay-phep/b.txt', bytes: 3, sha256: sha256('hai') }]);
    assert.deepEqual(r.scans[1].files, [{ path: 'c.exe', bytes: Buffer.byteLength('thứ xấu'), sha256: sha256('thứ xấu') }]);
    assert.equal(calls.length, 3);
    for (const c of calls) assert.deepEqual([c[0], c[1], c[2], c[3], c.at(-1)], ['-Scan', '-ScanType', '3', '-File', '-DisableRemediation']);
    // Nothing is left of the test file.
    assert.deepEqual(readdirSync(dir).sort(), ['c.exe', 'gói']);
  });
});

test('a scanner that misses the test file has found nothing out', () => {
  inDir((dir) => {
    const blind = { about: {}, call: (args) => ({ code: 0, said: nothing(args[4]) }) };
    const r = scan('x', [join(dir, 'gói')], blind, dir);
    assert.deepEqual([r.control.status, r.scans[0].status], ['noThreatFound', 'notScanned']);
    assert.match(r.scans[0].reason, /test file/);
    // What it finds all the same stays found.
    const odd = { about: {}, call: (args) => (basename(args[4]) === 'c.exe' ? { code: 2, said: found(args[4], 'T/A') } : { code: 0, said: nothing(args[4]) }) };
    assert.equal(scan('x', [join(dir, 'c.exe')], odd, dir).scans[0].status, 'threatFound');
  });
});

test('protection that takes the test file away before the scan has seen it', () => {
  inDir((dir) => {
    const quick = (realTimeProtection) => ({ about: { realTimeProtection }, call: (args) => {
      if (!args[4].endsWith('eicar.com')) return { code: 0, said: nothing(args[4]) };
      rmSync(args[4]);
      return { code: 2, said: FAILED };
    } });
    assert.equal(scan('x', [join(dir, 'gói')], quick(true), dir).scans[0].status, 'noThreatFound');
    assert.equal(scan('x', [join(dir, 'gói')], quick(false), dir).scans[0].status, 'notScanned');
  });
});

test('without a scanner, or without a file, nothing is called scanned', () => {
  inDir((dir) => {
    const r = scan('x', [join(dir, 'gói')], { missing: 'there is none here' }, dir);
    assert.deepEqual([r.control, r.scans[0].status, r.scans[0].reason, r.scans[0].files.length], [null, 'notScanned', 'there is none here', 2]);
    assert.deepEqual(scan('x', [join(dir, 'không có')], good(), dir).scans.map((s) => [s.status, s.reason]), [['notScanned', 'there is no file']]);
    mkdirSync(join(dir, 'trống'));
    assert.equal(scan('x', [join(dir, 'trống')], good(), dir).scans[0].status, 'notScanned');
  });
});

test('one record holds every scan of a run, and is as bad as the worst of them', () => {
  inDir((dir) => {
    const env = { GITHUB_RUN_ID: '7' };
    const first = noted(null, good().about, scan('trước khi chạy', [join(dir, 'gói', 'a.exe')], good(), dir), env);
    assert.deepEqual([first.schema, first.version, first.status, first.run, first.scanner.signatureVersion], ['cad3d/scan', 1, 'noThreatFound', { id: '7' }, '1']);
    const second = noted(first, undefined, scan('thư mục', [join(dir, 'gói')], { missing: 'gone' }, dir), env);
    assert.deepEqual(second.scans.map((s) => [s.what, s.status, s.control?.status ?? null]), [['trước khi chạy', 'noThreatFound', 'threatFound'], ['thư mục', 'notScanned', null]]);
    assert.deepEqual([second.status, second.scanner.signatureVersion], ['notScanned', '1']);
    assert.equal(noted(second, good().about, scan('z', [join(dir, 'c.exe')], good(), dir), env).status, 'threatFound');
  });
});

test('this file and the scanner beside it are not the test file themselves', () => {
  const whole = ['STANDARD', 'ANTIVIRUS', 'TEST', 'FILE'].join('-');
  for (const f of [TOOL, import.meta.filename]) assert.ok(!readFileSync(f, 'latin1').includes(`EICAR-${whole}`), f);
});

test('from the command line: the record, the summary and a warning where nobody scanned', () => {
  assert.equal(spawnSync(process.execPath, [TOOL]).status, 2);
  // Windows would scan in earnest here, which is for the machine that builds: see the workflow.
  if (process.platform === 'win32') return;
  inDir((dir) => {
    const [record, summary] = [join(dir, 'quét.json'), join(dir, 'tóm tắt.md')];
    const call = (what, path) => spawnSync(process.execPath, [TOOL, record, what, path], { encoding: 'utf8', env: { ...process.env, GITHUB_ACTIONS: 'true', GITHUB_STEP_SUMMARY: summary } });
    const r = call('hai chương trình', join(dir, 'gói', 'a.exe'));
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /^::warning::notScanned: hai chương trình, a\.exe/m);
    call('thư mục', join(dir, 'gói'));
    const said = JSON.parse(readFileSync(record, 'utf8'));
    assert.deepEqual([said.status, said.scanner, said.scans.map((s) => s.what)], ['notScanned', null, ['hai chương trình', 'thư mục']]);
    assert.equal(readFileSync(summary, 'utf8').match(/notScanned/g).length, 2);
  });
});
