// What stands between the two programs spoils the one call that it is told to, and nothing else.
//   node --test tests/cut.test.mjs

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, request } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { cut } from '../cut.mjs';

const ask = (port, path, body = 'x') => new Promise((done) => {
  const r = request({ host: '127.0.0.1', port, path, method: 'POST', agent: false, headers: { expect: '100-continue', 'content-length': body.length } }, (a) => {
    let t = '';
    a.on('data', (d) => (t += d)).on('end', () => done(t)).on('error', () => done(null));
  });
  r.on('continue', () => r.end(body)).on('error', () => done(null));
  r.flushHeaders();
});

test('a call that never comes, an answer that is lost, one that is held, and all others as they are', async (t) => {
  const store = mkdtempSync(join(tmpdir(), 'cut-'));
  const got = [];
  const server = createServer((q, a) => {
    let body = '';
    q.on('data', (d) => (body += d)).on('end', () => (got.push([q.url, q.headers.host, body]), a.end(`done ${q.url}`)));
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const real = server.address().port;
  const said = `127.0.0.1:${real}\n`;
  writeFileSync(join(store, 'app.port'), said);
  const line = await cut(store);
  t.after(async () => (await line.stop().catch(() => {}), server.closeAllConnections(), server.close(), rmSync(store, { recursive: true, force: true })));
  const port = Number(/:(\d+)/.exec(readFileSync(join(store, 'app.port'), 'utf8'))[1]);
  assert.notEqual(port, real);

  assert.equal(await ask(port, '/a'), 'done /a');
  assert.deepEqual(got.pop(), ['/a', `127.0.0.1:${real}`, 'x'], 'the workbench is asked under its own address');

  let one = line.arm('/a', 'never-comes');
  assert.throws(() => line.arm('/b', 'never-comes'), /waited for already/);
  assert.equal(await ask(port, '/b'), 'done /b', 'another call is not touched');
  assert.equal(await ask(port, '/a'), null);
  await one.point;
  assert.deepEqual(got.map((g) => g[0]), ['/b'], 'nothing of it came to the workbench');
  assert.equal(await ask(port, '/a'), 'done /a', 'only one is spoiled');

  one = line.arm('/a', 'answer-lost');
  assert.equal(await ask(port, '/a'), null);
  await one.point;
  assert.deepEqual(got.map((g) => g[0]), ['/b', '/a', '/a'], 'it was carried out, and only its answer is gone');

  one = line.arm('/a', 'answer-held');
  let answered = false;
  const later = ask(port, '/a').then((x) => ((answered = true), x));
  await one.point;
  assert.equal(await ask(port, '/b'), 'done /b');
  assert.equal(answered, false);
  one.release();
  assert.equal(await later, 'done /a');

  one = line.arm('/a', 'never-comes', { always: true });
  assert.deepEqual([await ask(port, '/a'), await ask(port, '/a')], [null, null]);
  one.rest();
  assert.equal(await ask(port, '/a'), 'done /a');
  assert.equal(line.seen.filter((x) => x.path === '/a').length, 8);
  await line.stop();
  assert.equal(readFileSync(join(store, 'app.port'), 'utf8'), said);
});
