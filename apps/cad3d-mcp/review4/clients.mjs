// Puts the runs of both sides, the cards that people have filled in, and what the owner has decided into one
// table: a line for each client on each system, and a column for each thing that may be said of it. No column
// is worked out from another. A run of the runner never makes a client verified, a card never makes a
// package cross-checked, and nothing but a decision with a place to look it up says that a file was sent.
//
//   node clients.mjs --ledger FILE.json --out FOLDER
//
// The ledger is described in client-ledger.schema.json, a card in client-evidence.schema.json. Folders and
// files in it are taken from where the ledger lies. Exit code: 0 the table was made; 1 something handed in
// contradicts itself, and is named; 2 for a call that made no sense.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { leaks } from '../connect/redact.mjs';
import { violations } from '../connect/schema.mjs';
import { sha256 } from '../connect/store.mjs';
import { gate, read } from './gate.mjs';
import { CLIENTS } from './hosts.mjs';
import { stepsOf } from './steps.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const json = (name) => JSON.parse(readFileSync(join(here, name), 'utf8'));
const profiles = json('profiles.json');
export const STATES = ['SELF_TESTED', 'CROSS_CHECKED', 'CLIENT_VERIFIED', 'SIGNED', 'ELIGIBLE', 'SUBMITTED', 'APPROVED', 'LISTED'];
export const WORDS = { SELF_TESTED: 'Tự kiểm', CROSS_CHECKED: 'Kiểm chéo', CLIENT_VERIFIED: 'Ứng dụng thật, đã đăng nhập', SIGNED: 'Đã ký số', ELIGIBLE: 'Đủ điều kiện xét duyệt', SUBMITTED: 'Đã gửi', APPROVED: 'Được duyệt', LISTED: 'Đã niêm yết' };

/** On which system a run was made. A server in a data centre and Wine are no desktop, and are never called one. */
export function systemOf(on) {
  if (on.wine) return 'wine';
  if (on.platform === 'win32') return on.ci ? 'windows-server-ci' : 'windows';
  return { linux: 'linux', darwin: 'macos' }[on.platform] ?? on.platform;
}

/** A card held to its schema, to its own steps and to what a public file may say. */
export function cardOf(card) {
  const wrong = violations(json('client-evidence.schema.json'), card);
  if (wrong.length) return { wrong };
  const ids = card.steps.map((s) => s.id);
  const asked = stepsOf(card).map((s) => s.id);
  for (const id of new Set(ids.filter((x, k) => ids.indexOf(x) !== k))) wrong.push(`${id} có hai lần`);
  for (const id of asked) if (!ids.includes(id)) wrong.push(`${id} không có trong thẻ`);
  for (const id of ids) if (!asked.includes(id)) wrong.push(`${id} không thuộc thẻ của ${card.client}`);
  for (const x of leaks(JSON.stringify(card))) wrong.push(`thẻ nêu thứ riêng của máy: ${x}`);
  const open = card.steps.filter((s) => s.status !== 'PASS').map((s) => `${s.id} ${s.status}`);
  const failed = card.steps.some((s) => s.status === 'FAIL');
  return { wrong, open, status: failed ? 'FAIL' : open.length || !card.loggedIn ? 'OPEN' : 'PASS' };
}

/**
 * The table. `runs` are `{ folder, by, url }` with folders in full, `cards` are `{ name, card }`.
 * Whatever does not hold together is in `wrong`, and says nothing in the table.
 */
export function clientsOf({ ledger, runs, cards }) {
  const wrong = [];
  const zip = ledger.package.zipSha256;
  const rows = new Map();
  const row = (client, os) => {
    const key = `${client} ${os}`;
    if (!rows.has(key)) rows.set(key, { client, title: CLIENTS.find((c) => c.id === client).title, os, states: Object.fromEntries(STATES.map((s) => [s, { status: 'NOT_RUN' }])), runs: [], cards: [], unseen: CLIENTS.find((c) => c.id === client).unseen });
    return rows.get(key);
  };
  const better = (state, next) => (state.status === 'PASS' ? state : next.status === 'FAIL' || state.status === 'NOT_RUN' ? next : state);

  for (const { folder, by, url = null, name } of runs) {
    const { value: about, wrong: none } = read(join(folder, 'summary.json'));
    if (none) {
      wrong.push(`${name}: summary.json: ${none}`);
      continue;
    }
    const held = gate(folder, { profiles, asked: Object.keys(profiles.columns).filter((h) => about.columns?.[h] && about.columns[h].status !== 'NOT_RUN') });
    for (const w of held.wrong) wrong.push(`${name}: ${w}`);
    const same = about.package?.zipSha256 === zip;
    const probe = ledger.probe && about.runner === ledger.probe.runner && about.contract === ledger.probe.contract;
    for (const c of CLIENTS) {
      const col = c.host && held.columns[c.host];
      if (!col) continue;
      const r = row(c.id, systemOf(about.on));
      const result = read(join(folder, c.host, 'result.json')).value;
      const status = held.wrong.length ? 'FAIL' : col.status;
      const targets = (result?.launch ?? []).map((l) => l.target).filter(Boolean);
      r.runs.push({ run: name, by, url, column: c.host, status, required: col.required, counts: col.counts ?? null, unmet: col.unmet, zipSha256: about.package?.zipSha256 ?? null, stale: !same, plugin: result?.plugin?.sha256 ?? null, launcher: targets[0]?.sha256 ?? null, extension: c.host === 'mcpb' ? result?.plugin?.sha256 ?? null : null });
      // Of another package it is told, and says nothing of this one.
      if (!same) continue;
      const told = { status, by, run: name, ...(url && { url }) };
      // The same files were right somewhere else than where this client starts them.
      if (c.elsewhere) {
        r.states.SELF_TESTED = { status: 'NOT_RUN', sameFiles: status, why: c.unseen };
        continue;
      }
      r.states.SELF_TESTED = better(r.states.SELF_TESTED, told);
      // Only the partner's own ZIP under the runner as it was handed over is a cross-check.
      if (ledger.package.kind !== 'built-by-B' && ledger.package.statedBy === 'A' && probe) r.states.CROSS_CHECKED = better(r.states.CROSS_CHECKED, told);
      for (const t of targets) if (t.signer?.state) {
        const read = t.signer.state !== 'Unknown';
        r.states.SIGNED = { status: t.signer.state === 'Valid' ? 'PASS' : read ? 'FAIL' : 'NOT_RUN', signer: t.signer.state, ...(t.signer.subject && { subject: t.signer.subject }), of: 'hardware-ai-studio-mcp', ...(!read && { why: 'máy đó không cho đọc chữ ký' }) };
      }
    }
  }
  for (const { name, card } of cards) {
    const held = cardOf(card);
    if (held.wrong.length) {
      wrong.push(...held.wrong.map((w) => `${name}: ${w}`));
      continue;
    }
    const r = row(card.client, card.os);
    const stale = card.package.zipSha256 !== zip;
    r.cards.push({ card: name, by: card.filledBy, on: card.on, clientVersion: card.clientVersion, osVersion: card.osVersion, msix: card.msix ?? null, loggedIn: card.loggedIn, status: held.status, open: held.open, stale, artifact: card.artifact });
    if (!stale) r.states.CLIENT_VERIFIED = better(r.states.CLIENT_VERIFIED, { status: held.status, by: card.filledBy, card: name, clientVersion: card.clientVersion });
  }
  // A client that nobody has touched still has its line.
  for (const c of CLIENTS) if (![...rows.values()].some((r) => r.client === c.id)) row(c.id, 'windows-desktop');
  for (const d of ledger.decisions) {
    const mine = [...rows.values()].filter((r) => r.client === d.client);
    if (!mine.length) wrong.push(`quyết định ${d.what}: không có client ${d.client}`);
    for (const r of mine) r.states[d.what] = { status: 'PASS', by: d.by, on: d.on, seenIn: d.seenIn };
  }
  return { schema: 'hsa.cad-connect-clients/v1', package: ledger.package, probe: ledger.probe ?? null, wrong, rows: [...rows.values()].sort((a, b) => CLIENTS.findIndex((c) => c.id === a.client) - CLIENTS.findIndex((c) => c.id === b.client) || a.os.localeCompare(b.os)) };
}

const SHOWN = { PASS: 'CÓ', FAIL: 'HỎNG', OPEN: 'CÒN THIẾU CA', NOT_RUN: 'CHƯA' };
export const markdown = (t) => `# Từng client, từng điều được phép nói

Gói: \`${t.package.zipSha256}\` (${{ 'partner-zip': 'ZIP do A giao', 'built-by-B': 'B tự dựng từ nguồn của A', release: 'bản để phát hành' }[t.package.kind]}).

| Client | Hệ | ${STATES.map((s) => WORDS[s]).join(' | ')} |
|---|---|${STATES.map(() => '---').join('|')}|
${t.rows.map((r) => `| ${r.title} (\`${r.client}\`) | ${r.os} | ${STATES.map((s) => `${SHOWN[r.states[s].status]}${r.states[s].by ? ` (${r.states[s].by})` : ''}${r.states[s].sameFiles ? ', mới kiểm tệp' : ''}`).join(' | ')} |`).join('\n')}

## Ai chạy, trên gói nào

${t.rows.flatMap((r) => [...r.runs.map((x) => `- \`${r.client}\`, ${r.os}: bên ${x.by} chạy ${x.run}, cột ${x.column}, ${x.required.passed}/${x.required.of} ca bắt buộc${x.unmet.length ? `, chưa đạt ${x.unmet.map((u) => `${u.id} ${u.status}`).join(' ')}` : ''}${x.stale ? '. **Gói khác, không tính vào bảng**' : ''}`), ...r.cards.map((x) => `- \`${r.client}\`, ${r.os}: thẻ ${x.card} của ${x.by}, ${x.clientVersion}, ${x.on}${x.open.length ? `, còn ${x.open.join(' ')}` : ''}${x.stale ? '. **Gói khác, không tính vào bảng**' : ''}`)]).join('\n') || 'Chưa có.'}

## Điều mà bộ kiểm không thấy được

${CLIENTS.map((c) => `- \`${c.id}\`: ${c.unseen}`).join('\n')}
${t.wrong.length ? `\n## Không dùng được\n\n${t.wrong.map((w) => `- ${w}`).join('\n')}\n` : ''}`;

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  let [ledger, at, given] = [];
  try {
    given = parseArgs({ options: { ledger: { type: 'string' }, out: { type: 'string' } } }).values;
    if (!given.ledger || !given.out) throw new Error('--ledger and --out are needed');
    ledger = JSON.parse(readFileSync(given.ledger, 'utf8'));
    at = dirname(resolve(given.ledger));
    const bad = violations(json('client-ledger.schema.json'), ledger);
    if (bad.length) throw new Error(`--ledger: ${bad.slice(0, 8).join('; ')}`);
    for (const f of [...ledger.runs.map((r) => r.folder), ...ledger.evidence]) if (!existsSync(resolve(at, f))) throw new Error(`--ledger: ${f} is not there`);
  } catch (e) {
    console.error(`${e.message}\nnode clients.mjs --ledger FILE.json --out FOLDER`);
    process.exit(2);
  }
  const cards = [];
  const broken = [];
  for (const f of ledger.evidence) {
    const { value, wrong } = read(resolve(at, f));
    if (wrong) broken.push(`${f}: ${wrong}`);
    else cards.push({ name: f, card: value, sha256: sha256(readFileSync(resolve(at, f))) });
  }
  const t = clientsOf({ ledger, runs: ledger.runs.map((r) => ({ ...r, name: r.folder, folder: resolve(at, r.folder) })), cards });
  t.wrong.unshift(...broken);
  mkdirSync(given.out, { recursive: true });
  writeFileSync(join(given.out, 'clients.json'), `${JSON.stringify(t, null, 2)}\n`);
  writeFileSync(join(given.out, 'CLIENTS.md'), markdown(t));
  for (const w of t.wrong) console.log(`SAI  ${w}`);
  for (const r of t.rows) console.log(`${r.client.padEnd(22)} ${r.os.padEnd(18)} ${STATES.map((s) => `${s}=${r.states[s].status}`).join(' ')}`);
  process.exitCode = t.wrong.length ? 1 : 0;
}
