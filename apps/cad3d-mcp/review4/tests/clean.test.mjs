// What is kept of a run tells of nobody, and still is a result, whatever the account is called.
//   node --test clean.test.mjs

import assert from 'node:assert/strict';
import { syncBuiltinESMExports } from 'node:module';
import os from 'node:os';
import { mock, test } from 'node:test';

const called = (username) => {
  mock.restoreAll();
  mock.method(os, 'userInfo', () => ({ username }));
  syncBuiltinESMExports();
};

const { OWN, cleaner } = await import('../clean.mjs');
const { HOSTS } = await import('../hosts.mjs');

const kept = { startedBy: 'runner', status: 'PASS', on: { platform: 'linux' }, columns: { codex: { required: { of: 46 } } }, cases: [{ id: 'H01', status: 'PASS' }] };

test('an account called as a word of the results: the results are what they were', () => {
  for (const name of ['runner', 'codex', 'stdio', 'linux', 'status', 'PASS', 'required', 'columns', 'mcpb', 'node']) {
    called(name);
    assert.deepEqual(cleaner()(kept), kept, name);
  }
});

test('the same account is taken out of a sentence, a path and a command', () => {
  called('runner');
  const clean = cleaner();
  for (const s of ['opened by runner', '/srv/runner/x', 'su runner -c x', 'owner=runner']) assert.ok(!/\brunner\b/.test(clean(s)), clean(s));
});

test('any other account is taken out wherever it stands, by itself as well, as a name of a field too', () => {
  called('an.binh7');
  const clean = cleaner({ '<thử>': '/srv/thu 7' });
  assert.deepEqual(clean({ startedBy: 'an.binh7', found: { 'an.binh7': ['/srv/thu 7/a', 'by an.binh7'] } }), { startedBy: '<người dùng>', found: { '<người dùng>': ['<thử>/a', 'by <người dùng>'] } });
});

test('the words that are left are those of this folder: every column, and no folder, sentence or digest', () => {
  for (const h of Object.keys(HOSTS)) assert.ok(OWN.has(h), h);
  for (const w of OWN) assert.match(w, /^[\w.$/-]+( [\w-]+)?$/u, w);
  assert.ok(![...OWN].some((w) => /^(\/|[A-Za-z]:|[0-9a-f]{16})/.test(w)));
});
