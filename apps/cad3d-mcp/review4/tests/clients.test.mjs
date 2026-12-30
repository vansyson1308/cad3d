// The table of clients: what may be said of each, and above all what may not be drawn from something else.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';

import { violations } from '../../connect/schema.mjs';
import { STATES, cardOf, clientsOf, markdown, systemOf } from '../clients.mjs';
import { CLIENTS } from '../hosts.mjs';
import { STEPS, stepsOf } from '../steps.mjs';

const json = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const profiles = json('profiles.json');
const root = mkdtempSync(join(tmpdir(), 'hsa-client-'));
after(() => rmSync(root, { recursive: true, force: true }));
const [ZIP, OTHER, RUNNER, TABLE] = ['a', 'b', 'c', 'd'].map((x) => x.repeat(64));
let n = 0;

/** A run of the Claude plugin on `zip`, in which `failed` did not pass. */
function run({ zip = ZIP, failed = null, platform = 'linux', ci = null, wine = false, signer = null, runner = RUNNER } = {}) {
  const folder = join(root, String((n += 1)));
  mkdirSync(join(folder, 'claude-plugin'), { recursive: true });
  const p = profiles.columns['claude-plugin'];
  const cases = Object.entries(profiles.cases).map(([id, { part }]) => (p.required.includes(id) ? { id, part, required: true, status: id === failed ? 'FAIL' : 'PASS' } : { id, part, required: false, status: 'NOT_RUN', why: 'x' }));
  const count = (s) => cases.filter((c) => c.status === s).length;
  const put = (name, v) => writeFileSync(join(folder, name), JSON.stringify(v));
  put('summary.json', { on: { platform, ci, wine }, package: { zipSha256: zip, listSha256: OTHER }, runner, contract: TABLE, columns: { 'claude-plugin': { status: failed ? 'FAIL' : 'PASS' }, antigravity: { status: 'NOT_RUN' } }, clients: [], outputs: { found: [] } });
  put('claude-plugin/result.json', { host: 'claude-plugin', standIn: false, clientVerified: { status: 'NOT_RUN' }, package: { listSha256: OTHER }, launch: [{ form: 'companion', target: { sha256: OTHER, signer } }], layer: { legacy: false }, plugin: { sha256: OTHER }, total: cases.length, counts: { PASS: count('PASS'), FAIL: count('FAIL'), BLOCKED: 0, NOT_RUN: count('NOT_RUN') }, cases });
  for (const part of ['host', 'layer', 'reach']) put(`claude-plugin/${part}.json`, { checks: cases.filter((c) => c.part === part) });
  return folder;
}
const ledger = (more = {}) => ({ schema: 'hsa.cad-connect-client-ledger/v1', package: { zipSha256: ZIP, statedBy: 'A', kind: 'partner-zip' }, probe: { runner: RUNNER, contract: TABLE }, runs: [], evidence: [], decisions: [], ...more });
const table = ({ runs = [], cards = [], ...more } = {}) => clientsOf({ ledger: ledger(more), runs: runs.map((folder, k) => ({ folder, by: 'A', name: `lượt ${k + 1}` })), cards: cards.map((card, k) => ({ name: `thẻ ${k + 1}`, card })) });
const of = (t, client, os) => t.rows.find((r) => r.client === client && (!os || r.os === os));
const said = (r) => STATES.filter((s) => r.states[s].status === 'PASS');
const card = (more = {}) => {
  const c = {
    schema: 'hsa.cad-connect-client-evidence/v1', client: 'claude-code-plugin', clientVersion: '2.1.358', os: 'windows-desktop', osVersion: 'Windows 11 24H2', loggedIn: true, filledBy: 'owner', on: '2026-12-30',
    package: { zipSha256: ZIP, installerSha256: OTHER }, artifact: { kind: 'plugin', sha256: OTHER, launcherSha256: OTHER }, ...more,
  };
  return { ...c, steps: more.steps ?? stepsOf(c).map((s) => ({ id: s.id, status: 'PASS', seen: 'đúng' })) };
};

test('nothing was handed in: a line for every client, and nothing is said of any', () => {
  const t = table();
  assert.deepEqual(t.rows.map((r) => r.client), CLIENTS.map((c) => c.id));
  for (const r of t.rows) assert.deepEqual(said(r), []);
  assert.deepEqual(violations(json('client-ledger.schema.json'), ledger()), []);
});

test('a run of A on the ZIP of A with the runner of B is a cross-check, and nothing more', () => {
  const t = table({ runs: [run()] });
  assert.deepEqual(t.wrong, []);
  assert.deepEqual(said(of(t, 'claude-code-plugin')), ['SELF_TESTED', 'CROSS_CHECKED']);
  assert.equal(of(t, 'claude-code-plugin').os, 'linux');
  // Cowork reads the same files, and may start them in a machine of its own: nothing is said of it.
  assert.deepEqual(said(of(t, 'claude-cowork-plugin')), []);
  assert.equal(of(t, 'claude-cowork-plugin').states.SELF_TESTED.sameFiles, 'PASS');
  for (const id of ['claude-chat-mcpb', 'codex-plugin', 'antigravity']) assert.deepEqual(said(of(t, id)), [], id);
  assert.match(markdown(t), /mới kiểm tệp/);
});

test('it is no cross-check on a package that B has built, with another runner, or on another ZIP', () => {
  assert.deepEqual(said(of(table({ runs: [run()], package: { zipSha256: ZIP, statedBy: 'B', kind: 'built-by-B' } }), 'claude-code-plugin')), ['SELF_TESTED']);
  assert.deepEqual(said(of(table({ runs: [run({ runner: OTHER })] }), 'claude-code-plugin')), ['SELF_TESTED']);
  assert.deepEqual(said(of(table({ runs: [run()], probe: null }), 'claude-code-plugin')), ['SELF_TESTED']);
  const t = table({ runs: [run({ zip: OTHER })] });
  assert.deepEqual(said(of(t, 'claude-code-plugin')), []);
  assert.equal(of(t, 'claude-code-plugin').runs[0].stale, true);
  assert.match(markdown(t), /Gói khác, không tính/);
});

test('a run that has failed is told as failed, and one that lies is not used', () => {
  assert.equal(of(table({ runs: [run({ failed: 'A03-agent' })] }), 'claude-code-plugin').states.CROSS_CHECKED.status, 'FAIL');
  const folder = run();
  writeFileSync(join(folder, 'summary.json'), '');
  const t = table({ runs: [folder] });
  assert.equal(t.wrong.length, 1);
  assert.deepEqual(said(of(t, 'claude-code-plugin')), []);
});

test('a server of a data centre and Wine are not called a Windows desktop', () => {
  assert.equal(systemOf({ platform: 'win32', ci: 'github', wine: false }), 'windows-server-ci');
  assert.equal(systemOf({ platform: 'win32', ci: null, wine: true }), 'wine');
  const t = table({ runs: [run({ platform: 'win32', ci: 'github' })], cards: [card()] });
  assert.deepEqual(said(of(t, 'claude-code-plugin', 'windows-server-ci')), ['SELF_TESTED', 'CROSS_CHECKED']);
  assert.deepEqual(said(of(t, 'claude-code-plugin', 'windows-desktop')), ['CLIENT_VERIFIED']);
});

test('a card of a person verifies that client on that system for that package, and no other', () => {
  const t = table({ cards: [card()] });
  assert.deepEqual(t.wrong, []);
  assert.deepEqual(said(of(t, 'claude-code-plugin')), ['CLIENT_VERIFIED']);
  assert.deepEqual(said(of(t, 'claude-cowork-plugin')), []);
  const stale = table({ cards: [card({ package: { zipSha256: OTHER, installerSha256: null } })] });
  assert.deepEqual(said(of(stale, 'claude-code-plugin')), []);
});

test('a card with a step that was not done, that failed, or without a login verifies nothing', () => {
  const steps = (status) => stepsOf(card()).map((s) => ({ id: s.id, status: s.id === 'S07' ? status : 'PASS', seen: 'x' }));
  assert.equal(cardOf(card()).status, 'PASS');
  assert.deepEqual([cardOf(card({ steps: steps('NOT_RUN') })).status, cardOf(card({ steps: steps('BLOCKED') })).status, cardOf(card({ steps: steps('FAIL') })).status], ['OPEN', 'OPEN', 'FAIL']);
  assert.equal(cardOf(card({ loggedIn: false })).status, 'OPEN');
  for (const status of ['NOT_RUN', 'FAIL']) assert.deepEqual(said(of(table({ cards: [card({ steps: steps(status) })] }), 'claude-code-plugin')), []);
});

test('a card that lacks a step, has one twice, or tells of the machine is not used', () => {
  const all = card().steps;
  for (const steps of [all.slice(1), [...all, all[0]], [...all, { id: 'S14', status: 'PASS', seen: 'x' }], all.map((s) => ({ ...s, seen: 'C:\\Users\\Ân Bình 7Q\\AppData' })), []]) {
    const t = table({ cards: [card({ steps })] });
    assert.ok(t.wrong.length, JSON.stringify(steps).slice(0, 80));
    assert.deepEqual(said(of(t, 'claude-code-plugin')), []);
  }
});

test('the steps of a card follow the client, and an MSIX one is asked for the hidden store', () => {
  assert.equal(new Set(STEPS.map((s) => s.id)).size, STEPS.length);
  const ids = (e) => stepsOf(e).map((s) => s.id);
  assert.ok(ids({ client: 'claude-code-plugin' }).includes('S13') && !ids({ client: 'claude-code-plugin' }).includes('S14'));
  assert.ok(ids({ client: 'claude-chat-mcpb', msix: true }).includes('S14') && !ids({ client: 'claude-chat-mcpb', msix: false }).includes('S14'));
  // Whether it is one is not known: then it is asked.
  assert.ok(ids({ client: 'claude-cowork-plugin' }).includes('S14'));
  const cards = readFileSync(new URL('../CLIENT-CARDS.md', import.meta.url), 'utf8');
  for (const s of STEPS) assert.ok(cards.includes(`| ${s.id} |`), s.id);
  for (const c of CLIENTS) assert.ok(cards.includes(`\`${c.id}\``), c.id);
});

test('signed, sent, approved and listed come from the signature and from decisions, never from a pass', () => {
  const t = table({ runs: [run({ platform: 'win32', signer: { state: 'NotSigned', subject: null, thumbprint: null } })], decisions: [{ what: 'SUBMITTED', client: 'claude-code-plugin', by: 'owner', on: '2027-01-05', seenIn: 'phiếu gửi' }] });
  const r = of(t, 'claude-code-plugin', 'windows');
  assert.equal(r.states.SIGNED.status, 'FAIL');
  // Not read is not known, and it is neither signed nor unsigned.
  const signed = (signer) => of(table({ runs: [run({ platform: 'win32', signer })] }), 'claude-code-plugin', 'windows').states.SIGNED;
  assert.equal(signed({ state: 'Unknown', subject: null, thumbprint: null }).status, 'NOT_RUN');
  assert.deepEqual(signed({ state: 'Valid', subject: 'CN=Nhà phát hành thử', thumbprint: 'AB' }), { status: 'PASS', signer: 'Valid', subject: 'CN=Nhà phát hành thử', of: 'hardware-ai-studio-mcp' });
  assert.deepEqual(said(r), ['SELF_TESTED', 'CROSS_CHECKED', 'SUBMITTED']);
  assert.ok(violations(json('client-ledger.schema.json'), ledger({ decisions: [{ what: 'LISTED', client: 'antigravity', by: 'A', on: '2027-01-05', seenIn: 'đâu đó' }] })).length);
});
