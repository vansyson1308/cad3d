// Has the antivirus of the machine look at files before anything runs them, and writes down what it
// said, of which bytes, and with which signatures.
//
//   node apps/packaging/scan.mjs RECORD.json WHAT PATH ...
//
// RECORD is made, or added to where it is there already; WHAT says in words what the paths are. It
// ends with 1 where a threat was found. Where there was no scan it ends with 0 and warns: the record
// then says `notScanned` and why, which is never the same as nothing found.
//
// The scanner is Microsoft Defender's command line tool, used as "Configure and manage Microsoft
// Defender Antivirus with the mpcmdrun.exe command-line tool", learn.microsoft.com, says. It is for
// the machine that builds: a scan first lays down the harmless EICAR test file, which is there to be
// found, and Windows on somebody's desk will say that it found it.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, existsSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';

import { run } from './origin.mjs';

const MINUTE = 60_000;
/** The EICAR test file, https://www.eicar.org, in two parts so that this file is not one. */
const EICAR = ['X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR', '-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*'];
const ABOUT = 'Phần mềm diệt virus của máy dựng nói gì về đúng những tệp có SHA-256 dưới đây, vào lúc ghi. noThreatFound: nó không thấy gì, không phải lời bảo đảm. notScanned: chưa quét, không phải là đạt. SmartScreen và bước kiểm khi trình duyệt tải tệp không chạy ở đây.';

/** What one call of the tool, `{ code, said, error }`, says of what it was given. It ends with 2 both
 *  for a threat and for a scan that failed, so its words are read as well. */
export function verdict({ code, said, error }) {
  if (error) return { status: 'notScanned', reason: error };
  const threats = [...new Set([...said.matchAll(/^\s*Threat\s*:\s*(.+?)\s*$/gm)].map((m) => m[1]))];
  if (threats.length || /found [1-9]\d* threat/i.test(said)) return { status: 'threatFound', threats };
  const failed = /failed with hr|\bhr\s*=\s*0x/i.test(said);
  if (code === 0 && !failed) return { status: 'noThreatFound' };
  if (code === 2 && !failed) return { status: 'threatFound', threats };
  return { status: 'notScanned', reason: `the scanner ended with ${code}: ${said.trim().split(/\r?\n/).pop()}` };
}

/** The worst of several: a threat before a scan that was not, that before nothing found. */
export const worst = (all) => ['threatFound', 'notScanned', 'noThreatFound'].find((s) => all.includes(s)) ?? 'notScanned';

/** Every file at `path`, itself or in it, with its size and SHA-256. */
function files(path) {
  const one = (at, name) => ({ path: name, bytes: statSync(at).size, sha256: createHash('sha256').update(readFileSync(at)).digest('hex') });
  if (!existsSync(path)) return [];
  if (!statSync(path).isDirectory()) return [one(path, basename(path))];
  const inside = (at, name) => readdirSync(at, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? inside(join(at, e.name), `${name}${e.name}/`) : [one(join(at, e.name), name + e.name)]));
  return inside(path, '').sort((a, b) => (a.path < b.path ? -1 : 1));
}

/** Has `scanner` look at each of `paths`. Its `call` takes the tool's arguments; its `about` is what
 *  it says of itself; without a `call`, `missing` says why. `work` is a folder for the test file. */
export function scan(what, paths, scanner, work) {
  const look = (path) => {
    const r = scanner.call(['-Scan', '-ScanType', '3', '-File', path, '-DisableRemediation']);
    return { ...verdict(r), exitCode: r.code ?? null, said: (r.said ?? '').split(/\r?\n/).map((l) => l.trim()).filter(Boolean).slice(0, 60) };
  };
  let silent = scanner.missing;
  let control = null;
  if (scanner.call) {
    const at = join(mkdtempSync(join(work, 'eicar-')), 'eicar.com');
    try {
      writeFileSync(at, EICAR.join(''));
      control = look(at);
    } catch (e) {
      control = { status: 'notScanned', reason: e.message };
    }
    // Protection that never sleeps takes it away before it can be scanned.
    if (control.status !== 'threatFound' && !existsSync(at) && scanner.about?.realTimeProtection === true) control.status = 'threatFound';
    try {
      rmSync(dirname(at), { recursive: true, force: true, maxRetries: 5 });
    } catch {
      // Held by whoever found it. It is harmless, and what was asked for is still to be scanned.
    }
    if (control.status !== 'threatFound') silent = `the scanner did not find the test file that is there to be found (${control.status}), so nothing found would say nothing`;
  }
  const scans = paths.map((path) => {
    const of = { what, of: basename(path), at: new Date().toISOString(), files: files(path) };
    if (!of.files.length) return { ...of, status: 'notScanned', reason: 'there is no file' };
    if (!scanner.call) return { ...of, status: 'notScanned', reason: silent };
    const seen = look(path);
    return { ...of, ...seen, ...(silent && seen.status === 'noThreatFound' && { status: 'notScanned', reason: silent }) };
  });
  return { control: control && { what: 'EICAR test file', status: control.status, exitCode: control.exitCode ?? null, ...(control.reason && { reason: control.reason }) }, scans };
}

/** `record`, or a new one, with what [`scan`] came to. */
export function noted(record, about, { control, scans }, env) {
  const all = [...(record?.scans ?? []), ...scans.map((s) => ({ ...s, control }))];
  return { schema: 'cad3d/scan', version: 1, status: worst(all.map((s) => s.status)), about: ABOUT, run: run(env), scanner: about ?? record?.scanner ?? null, scans: all };
}

/** Microsoft Defender as it is on this machine, with the signatures of today where it can get them. */
function defender(updated) {
  if (process.platform !== 'win32') return { missing: 'Microsoft Defender is looked for on Windows alone' };
  const { ProgramData = 'C:\\ProgramData', ProgramFiles = 'C:\\Program Files' } = process.env;
  // It updates itself beside the one Windows came with.
  const find = () => {
    const newer = join(ProgramData, 'Microsoft', 'Windows Defender', 'Platform');
    const versions = existsSync(newer) ? readdirSync(newer).sort((a, b) => b.localeCompare(a, 'en', { numeric: true })) : [];
    return [...versions.map((v) => join(newer, v)), join(ProgramFiles, 'Windows Defender')].map((d) => join(d, 'MpCmdRun.exe')).find((f) => existsSync(f));
  };
  const start = (program, args, minutes, env = process.env) => {
    const r = spawnSync(program, args, { encoding: 'utf8', timeout: minutes * MINUTE, windowsHide: true, maxBuffer: 1 << 26, env });
    // Without the noughts there would be between the letters, were they two bytes each.
    const [out, err] = [r.stdout, r.stderr].map((t) => (t ?? '').replaceAll('\0', ''));
    return { code: r.status, said: out + err, out, error: r.error ? `${basename(program)}: ${r.error.message}` : null };
  };
  if (!find()) return { missing: 'MpCmdRun.exe is not on this machine' };
  let update = updated;
  for (const from of update ? [] : [[], ['-MMPC']]) {
    const r = start(find(), ['-SignatureUpdate', ...from], 10);
    update = { exitCode: r.code, said: r.error ?? r.said.trim().split(/\r?\n/).pop() };
    if (r.code === 0) break;
  }
  // What it is and how it is set. The settings are of the machine, and say how far a scan here goes.
  const ask = `$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
    $s = Get-MpComputerStatus; $p = Get-MpPreference
    [ordered]@{
      productVersion = [string]$s.AMProductVersion; engineVersion = [string]$s.AMEngineVersion; runningMode = [string]$s.AMRunningMode
      signatureVersion = [string]$s.AntivirusSignatureVersion; signatureAgeInDays = [long]$s.AntivirusSignatureAge
      realTimeProtection = [bool]$s.RealTimeProtectionEnabled; cloudReporting = [int]$p.MAPSReporting; unwantedPrograms = [int]$p.PUAProtection
      excluded = @($p.ExclusionPath | Where-Object { $_ })
    } | ConvertTo-Json`;
  // Another PowerShell above this one leaves word of modules that the one of Windows cannot read.
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => name.toLowerCase() !== 'psmodulepath'));
  const said = start('powershell.exe', ['-NoProfile', '-NonInteractive', '-OutputFormat', 'Text', '-EncodedCommand', Buffer.from(ask, 'utf16le').toString('base64')], 3, env);
  let state;
  try {
    state = JSON.parse(said.out);
  } catch {
    state = { stateUnknown: said.error ?? `powershell ended with ${said.code}: ${said.said.trim().slice(0, 400)}` };
  }
  return { about: { name: 'Microsoft Defender Antivirus', program: find(), update, ...state }, call: (args) => start(find(), args, 10) };
}

if (process.argv[1] && realpathSync(process.argv[1]) === import.meta.filename) {
  const [to, what, ...paths] = process.argv.slice(2);
  if (!paths.length) {
    console.error('node apps/packaging/scan.mjs RECORD.json WHAT PATH ...');
    process.exit(2);
  }
  const path = resolve(to);
  const before = existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : null;
  const scanner = defender(before?.scanner?.update);
  const done = scan(what, paths.map((p) => resolve(p)), scanner, dirname(path));
  const record = noted(before, scanner.about, done, process.env);
  writeFileSync(path, `${JSON.stringify(record, null, 2)}\n`);
  const { GITHUB_ACTIONS: actions, GITHUB_STEP_SUMMARY: summary } = process.env;
  const lines = done.scans.map((s) => `${s.status}: ${what}, ${s.of}${s.threats?.length ? `: ${s.threats.join(', ')}` : ''}${s.reason ? ` (${s.reason})` : ''}`);
  const by = scanner.about ? `${scanner.about.name} ${scanner.about.productVersion ?? '?'}, chữ ký ${scanner.about.signatureVersion ?? '?'}` : 'không có phần mềm quét';
  console.log([by, ...lines].join('\n'));
  if (summary) appendFileSync(summary, `${lines.map((l) => `- \`${l.replaceAll('`', "'")}\``).join('\n')}\n- ${by}\n\n`);
  const status = worst(done.scans.map((s) => s.status));
  if (actions && status !== 'noThreatFound') console.log(`::${status === 'threatFound' ? 'error' : 'warning'}::${lines.join('; ').replaceAll('%', '%25').replaceAll(/[\r\n]+/g, ' ')}`);
  if (status === 'threatFound') process.exitCode = 1;
}
