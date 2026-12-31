// A picture that was kept, held against what is open now.
//   node --test tests/evidence.test.mjs

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { stale } from '../evidence.mjs';

const kept = { session: 's1', project: 'd-1', contentHash: 'c1', traceSha256: 't1', sample: 4 };

test('the same five: evidence. Any other: the first that differs is named', () => {
  assert.equal(stale(kept, { ...kept }), null);
  for (const [field, why] of [['session', 'OTHER_SESSION'], ['project', 'OTHER_PROJECT'], ['contentHash', 'OLD_CONTENT'], ['traceSha256', 'OTHER_TRACE'], ['sample', 'OTHER_SAMPLE']]) assert.equal(stale(kept, { ...kept, [field]: 'x' }), why);
  assert.equal(stale(kept, { ...kept, session: 'x', contentHash: 'x' }), 'OTHER_SESSION');
});

test('something that is not said, on either side, is no evidence', () => {
  for (const field of Object.keys(kept)) for (const nothing of [undefined, null, '']) {
    assert.equal(stale({ ...kept, [field]: nothing }, kept), 'NOT_WHOLE');
    assert.equal(stale(kept, { ...kept, [field]: nothing }), 'NOT_WHOLE');
  }
  assert.equal(stale(null, kept), 'NOT_WHOLE');
});
