// An unpacked Hardware Studio: whether the two CAD programs in it are the files that it names, built
// from the commit that was handed over, and where Mạch Lab's own server lies in it.

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { basename, join } from 'node:path';
import { inflateRawSync } from 'node:zlib';

import { FAIL, NOT_RUN, PASS } from './checks.mjs';
import { fileOf, programs } from './place.mjs';
import { redactor } from './redact.mjs';
import { violations } from './schema.mjs';
import { sha256 } from './store.mjs';

/** Mạch Lab's own server in an unpacked package: its repository is copied into a folder of `app`. */
export function labIn(root) {
  const app = join(root, 'app');
  if (!existsSync(app)) return null;
  const found = readdirSync(app).map((d) => join(app, d, 'apps', 'machlab', 'mcp', 'server.mjs')).filter((f) => existsSync(f));
  return found.length === 1 ? found[0] : null;
}

/**
 * The two programs at `place` against the package they lie in, and against the file of a handover.
 * `trouble` is the code of what is wrong, `WRONG_VERSION` before all others: of programs of another
 * commit nothing that is found out says anything about what was handed over.
 */
export function installed(place, contract = null) {
  const clean = redactor({ '<gói>': place });
  const wrong = [];
  let p;
  try {
    p = programs(place);
  } catch (e) {
    return { status: FAIL, trouble: e.trouble ?? 'PROGRAM_MISSING', wrong: [clean(e.message)] };
  }
  const files = { 'cad3d-mcp': fileOf(p.mcp), ...(p.studio && { 'plate-studio': fileOf(p.studio) }) };
  let trouble = null;
  /** The first thing that is wrong gives the code; a commit that is another one goes before all. */
  const odd = (code, what) => {
    wrong.push(what);
    trouble = code === 'WRONG_VERSION' ? code : (trouble ?? code);
  };
  if (!p.studio) odd('STUDIO_MISSING', 'plate-studio is not beside cad3d-mcp');
  const known = [];
  const list = join(place, 'release-manifest.json');
  if (existsSync(list)) {
    const m = JSON.parse(readFileSync(list, 'utf8'));
    for (const [name, f] of Object.entries(files)) {
      const said = m.sha256?.[`app/cad3d/${name}${p.windows ? '.exe' : ''}`];
      if (said !== f.sha256) odd('PACKAGE_ODD', `${name} is not the file that the package names`);
    }
    known.push({ from: 'release-manifest.json', cadCommit: m.cad3d?.sha ?? null, labCommit: m.labwired?.sha ?? null, clean: m.cad3d?.clean ?? null });
  }
  if (contract) {
    const c = JSON.parse(readFileSync(contract, 'utf8'));
    for (const w of violations(JSON.parse(readFileSync(new URL('cad-contract.schema.json', import.meta.url), 'utf8')), c)) odd('CONTRACT_ODD', `cad-contract.json: ${w}`);
    const same = c.artifactHashes?.measured?.find((m) => Object.entries(files).every(([n, f]) => m.files?.[n]?.sha256 === f.sha256));
    // Another build of the same source has other bytes: it is told, and is no fault.
    known.push({ from: 'cad-contract.json', sourceSha: c.sourceSha, measuredBuild: same?.build ?? null });
    const other = known.find((k) => k.cadCommit && k.cadCommit !== c.sourceSha);
    if (other) odd('WRONG_VERSION', `the package was built from ${other.cadCommit}, and ${c.sourceSha} was handed over`);
  }
  const status = wrong.length ? FAIL : known.some((k) => k.cadCommit || k.measuredBuild) ? PASS : NOT_RUN;
  return { status, ...(trouble && { trouble }), ...(status === NOT_RUN && { why: 'không có release-manifest.json hay cad-contract.json nêu đúng hai tệp này: chưa biết chúng dựng từ đâu' }), files, known, wrong };
}

/** The commit that the programs are known to be of, and who says so. */
export function commitOf({ known = [] }) {
  const k = known.find((x) => x.cadCommit) ?? known.find((x) => x.measuredBuild);
  return k ? { sha: k.cadCommit ?? k.sourceSha, from: k.from } : null;
}

/**
 * The sum of every file in the ZIP `bytes` whose own name is one of `names`: `{ name: [sums] }`. The list
 * at the end of the file is read (APPNOTE 6.3, 4.3.12 and 4.3.16), stored or deflated; ZIP64 is not.
 */
export function sumsInZip(bytes, names) {
  const end = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 5, 6]));
  if (end < 0) throw new Error('this is no ZIP file');
  const found = Object.fromEntries(names.map((n) => [n, []]));
  let at = bytes.readUInt32LE(end + 16);
  for (let left = bytes.readUInt16LE(end + 10); left > 0; left -= 1) {
    if (bytes.readUInt32LE(at) !== 0x02014b50) throw new Error('the list of this ZIP file is not whole');
    const [how, size, name, extra, note, from] = [bytes.readUInt16LE(at + 10), bytes.readUInt32LE(at + 20), bytes.readUInt16LE(at + 28), bytes.readUInt16LE(at + 30), bytes.readUInt16LE(at + 32), bytes.readUInt32LE(at + 42)];
    const own = basename(bytes.toString('utf8', at + 46, at + 46 + name).replaceAll('\\', '/'));
    if (Object.hasOwn(found, own)) {
      const start = from + 30 + bytes.readUInt16LE(from + 26) + bytes.readUInt16LE(from + 28);
      const packed = bytes.subarray(start, start + size);
      if (![0, 8].includes(how)) throw new Error(`${own} is packed in a way not read here`);
      found[own].push(sha256(how ? inflateRawSync(packed) : packed));
    }
    at += 46 + name + extra + note;
  }
  return found;
}
