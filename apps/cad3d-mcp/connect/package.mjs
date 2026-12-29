// An unpacked Hardware Studio: whether the two CAD programs in it are the files that it names, built
// from the commit that was handed over, and where Mạch Lab's own server lies in it.

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { FAIL, NOT_RUN, PASS } from './checks.mjs';
import { fileOf, programs } from './place.mjs';
import { redactor } from './redact.mjs';
import { violations } from './schema.mjs';

/** Mạch Lab's own server in an unpacked package: its repository is copied into a folder of `app`. */
export function labIn(root) {
  const app = join(root, 'app');
  if (!existsSync(app)) return null;
  const found = readdirSync(app).map((d) => join(app, d, 'apps', 'machlab', 'mcp', 'server.mjs')).filter((f) => existsSync(f));
  return found.length === 1 ? found[0] : null;
}

/** The two programs at `place` against the package they lie in, and against the file of a handover. */
export function installed(place, contract = null) {
  const clean = redactor({ '<gói>': place });
  const wrong = [];
  let p;
  try {
    p = programs(place);
  } catch (e) {
    return { status: FAIL, wrong: [clean(e.message)] };
  }
  const files = { 'cad3d-mcp': fileOf(p.mcp), ...(p.studio && { 'plate-studio': fileOf(p.studio) }) };
  if (!p.studio) wrong.push('plate-studio is not beside cad3d-mcp');
  const known = [];
  const list = join(place, 'release-manifest.json');
  if (existsSync(list)) {
    const m = JSON.parse(readFileSync(list, 'utf8'));
    for (const [name, f] of Object.entries(files)) {
      const said = m.sha256?.[`app/cad3d/${name}.exe`];
      if (said !== f.sha256) wrong.push(`${name} is not the file that the package names`);
    }
    known.push({ from: 'release-manifest.json', cadCommit: m.cad3d?.sha ?? null, labCommit: m.labwired?.sha ?? null, clean: m.cad3d?.clean ?? null });
  }
  if (contract) {
    const c = JSON.parse(readFileSync(contract, 'utf8'));
    wrong.push(...violations(JSON.parse(readFileSync(new URL('cad-contract.schema.json', import.meta.url), 'utf8')), c).map((w) => `cad-contract.json: ${w}`));
    const same = c.artifactHashes?.measured?.find((m) => Object.entries(files).every(([n, f]) => m.files?.[n]?.sha256 === f.sha256));
    // Another build of the same source has other bytes: it is told, and is no fault.
    known.push({ from: 'cad-contract.json', sourceSha: c.sourceSha, measuredBuild: same?.build ?? null });
    const other = known.find((k) => k.cadCommit && k.cadCommit !== c.sourceSha);
    if (other) wrong.push(`the package was built from ${other.cadCommit}, and ${c.sourceSha} was handed over`);
  }
  const status = wrong.length ? FAIL : known.some((k) => k.cadCommit || k.measuredBuild) ? PASS : NOT_RUN;
  return { status, ...(status === NOT_RUN && { why: 'không có release-manifest.json hay cad-contract.json nêu đúng hai tệp này: chưa biết chúng dựng từ đâu' }), files, known, wrong };
}
