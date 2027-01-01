// The commands of a guide for Windows, as one script, so that they are tried word for word as they
// are printed there: in their order, in one window, stopping at the first that fails.
//
//   node apps/packaging/guide.mjs docs/build-ca-nhan.md SHA [--gnu] > script.ps1
//
// SHA is the commit to build. The guide asks Mạch Lab for it, which names one only when that one has
// been tried, so here the command that asks is tried on a commit of Lab that never changes, and then
// SHA is put in its place. --gnu puts the build of the part "Không có Visual Studio" in the place of
// the one before it. The command that opens the app and stays is started beside the others and ended
// once it has the store. Nobody made a package by then: the sample in the source stands in for one.

import { readFileSync, realpathSync } from 'node:fs';

const GNU = '## Không có Visual Studio';
/** A commit of Lab, and the one of this repository that it names. */
const LAB = ['c96eaaa17657bbafd8f1b4981f468486a13bbeb9', 'eaaaa94a93a7a8c2e8084ee118b93682aa8b8633'];
const BRANCH = /^(\$lab = '[^']+\/)claude\/[a-z0-9-]+'$/m;
const ASKS = /^\$sha = \(Invoke-RestMethod .+$/m;

/** The commands of `text`, each with the heading it stands under. */
export function commands(text) {
  let under = '';
  const out = [];
  for (const m of text.replaceAll('\r\n', '\n').matchAll(/^(## .+)$|^```powershell\n([\s\S]*?)^```$/gm)) {
    if (m[1]) under = m[1];
    else out.push({ under, run: m[2] });
  }
  return out;
}

export function script(text, sha, gnu) {
  if (!/^[0-9a-f]{40}$/.test(sha)) throw new Error('a commit is named by its 40 characters');
  const all = commands(text);
  const other = all.filter((c) => c.under === GNU);
  const build = all.findIndex((c) => /^cargo build /m.test(c.run));
  if (other.length !== 1 || build < 0) throw new Error('the guide has no longer one build of each kind');
  const run = all.filter((c) => c !== other[0]);
  if (gnu) run[build] = other[0];
  if (!BRANCH.test(run[0].run) || !ASKS.test(run[0].run)) throw new Error('the guide no longer begins by asking which commit');
  const [first] = run;
  run[0] = {
    ...first,
    run: first.run
      .replace(BRANCH, `$1${LAB[0]}'`)
      .replace(ASKS, (line) => `${line}\nif ($sha -cne '${LAB[1]}') { throw "Lab names $sha" }\n$sha = '${sha}'`),
  };
  // Every command stands on a line of its own, and each is asked how it ended.
  const asked = (line) => [line, 'if ($global:LASTEXITCODE) { Write-Host "it ended with $global:LASTEXITCODE"; exit 1 }'];
  const lines = ["$ErrorActionPreference = 'Stop'", '$global:LASTEXITCODE = 0'];
  for (const c of run) {
    if (/[^\x20-\x7e\n]/.test(c.run)) throw new Error(`more than plain letters, which a window may take otherwise:\n${c.run}`);
    const stays = /^& ("\$cai\\plate-studio\.exe") (--data-dir "\$kho")\n$/.exec(c.run);
    lines.push(`Write-Host @'\n\n${c.run.replace(/^/gm, '> ').replace(/\n> $/, '')}\n'@`);
    if (/^& .+ verify /m.test(c.run)) {
      lines.push('New-Item -ItemType Directory -Force "$kho\\exports" | Out-Null', 'Copy-Item "$nguon\\apps\\plate-studio\\fixtures\\goi-mau\\*.zip" "$kho\\exports"');
    }
    if (stays) {
      lines.push(
        `$app = Start-Process -FilePath ${stays[1]} -ArgumentList '--no-open', '--data-dir', "\`"$kho\`"" -PassThru -WindowStyle Hidden`,
        'foreach ($i in 1..100) { if (Test-Path "$kho\\app.port") { break }; Start-Sleep -Milliseconds 200 }',
        'Get-Content "$kho\\app.port"', ...asked('taskkill /F /PID $app.Id'), '$app.WaitForExit()',
      );
    } else lines.push(...c.run.trimEnd().split('\n').flatMap(asked));
  }
  return `${lines.join('\n')}\n`;
}

if (process.argv[1] && realpathSync(process.argv[1]) === import.meta.filename) {
  const [file, sha, ...rest] = process.argv.slice(2);
  // A word that is not understood stops it: with it passed over, the other build would be tried.
  if (!file || !/^[0-9a-f]{40}$/.test(sha ?? '') || rest.length > 1 || rest.some((word) => word !== '--gnu')) {
    console.error('usage: node apps/packaging/guide.mjs GUIDE.md SHA [--gnu]');
    process.exit(2);
  }
  process.stdout.write(script(readFileSync(file, 'utf8'), sha, rest.length === 1));
}
