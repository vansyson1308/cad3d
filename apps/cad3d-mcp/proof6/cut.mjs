// Stands between cad3d-mcp and the workbench, as `review5/between.mjs` does, and spoils one call of the
// kind that it is told to: the call never comes to the workbench, or its answer never comes back. Everything
// else goes through as it is. It waits for no clock: a call is spoiled when it has come to the point that is named.

import { readFileSync, writeFileSync } from 'node:fs';
import { connect, createServer } from 'node:net';
import { join } from 'node:path';

const GO_ON = Buffer.from('HTTP/1.1 100');

/**
 * Puts itself before the workbench that has `store` open. `arm(path, how)` spoils the next call to `path`, or
 * with `always` every one until `rest` is called:
 *
 * - `never-comes`: the line breaks as soon as the head of the call is here, and nothing of it goes on.
 * - `answer-lost`: the workbench has carried it out and answers, and the line breaks there and then.
 * - `answer-held`: the answer is kept until `release` is called.
 *
 * It gives `{ point, release, rest }`; `point` is done when the call has come to where it is spoiled.
 */
export async function cut(store) {
  const file = join(store, 'app.port');
  const told = readFileSync(file, 'utf8');
  const real = /127\.0\.0\.1:(\d+)/.exec(told)?.[1];
  if (!real) throw new Error('the store does not say at which port its workbench is');
  const open = new Set();
  const seen = [];
  let armed = null;
  const server = createServer((from) => {
    open.add(from);
    from.on('error', () => {}).on('close', () => open.delete(from));
    let head = Buffer.alloc(0);
    const read = (d) => {
      head = Buffer.concat([head, d]);
      const end = head.indexOf('\r\n\r\n');
      if (end < 0) return;
      from.off('data', read);
      from.pause();
      const words = head.subarray(0, end + 4).toString('latin1');
      const [method, path] = words.split(' ');
      seen.push({ method, path });
      const mine = armed && path === armed.path ? armed : null;
      if (mine && !mine.always) armed = null;
      if (mine?.how === 'never-comes') {
        from.destroy();
        return void mine.reached();
      }
      const to = connect(Number(real), '127.0.0.1');
      to.setNoDelay(true);
      from.setNoDelay(true);
      open.add(to);
      to.on('error', () => from.destroy()).on('close', () => open.delete(to));
      to.write(words.replace(/^(host: *127\.0\.0\.1:)\d+/im, `$1${real}`), 'latin1');
      to.write(head.subarray(end + 4));
      from.pipe(to);
      if (!mine) return void to.pipe(from);
      const kept = [];
      let held = true;
      to.on('data', (d) => {
        // The word to go on with the body is not the answer.
        if (held && kept.length === 0 && d.subarray(0, 12).equals(GO_ON)) return void from.write(d);
        if (!held) return void from.write(d);
        kept.push(d);
        if (mine.how === 'answer-lost') from.destroy();
        mine.reached();
      });
      to.on('end', () => (held ? kept.push(null) : from.end()));
      mine.let = () => {
        held = false;
        for (const d of kept) if (d) from.write(d);
          else from.end();
      };
      from.resume();
    };
    from.on('data', read);
  });
  await new Promise((done, fail) => server.once('error', fail).listen(0, '127.0.0.1', done));
  writeFileSync(file, told.replace(real, String(server.address().port)));
  return {
    seen,
    arm(path, how, { always = false } = {}) {
      if (armed) throw new Error('a call is waited for already');
      const one = { path, how, always, let: () => {} };
      const point = new Promise((done) => (one.reached = done));
      armed = one;
      return { point, release: () => one.let(), rest: () => void (armed === one && (armed = null)) };
    },
    async stop() {
      writeFileSync(file, told);
      for (const s of open) s.destroy();
      await new Promise((done) => server.close(done));
    },
  };
}
