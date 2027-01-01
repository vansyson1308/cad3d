// What stands between cad3d-mcp and the workbench for a while, and writes down when each of the two words
// of a call that is taken back has come there: the call, and the cancellation. They travel on two
// connections, so that the order in which a client has sent them says nothing of the order in which they
// come. It passes everything on as it is, but for the name of the port, holds nothing back and adds no
// wait of its own.

import { readFileSync, writeFileSync } from 'node:fs';
import { connect, createServer } from 'node:net';
import { join } from 'node:path';

const GO_ON = Buffer.from('HTTP/1.1 100');
const now = () => performance.timeOrigin + performance.now();

/** Puts itself before the workbench that has `store` open. `seen` has a line for each request, in the order they came. */
export async function between(store) {
  const file = join(store, 'app.port');
  const told = readFileSync(file, 'utf8');
  const real = /127\.0\.0\.1:(\d+)/.exec(told)?.[1];
  if (!real) throw new Error('the store does not say at which port its workbench is');
  const seen = [];
  const open = new Set();
  const server = createServer((from) => {
    open.add(from);
    let head = Buffer.alloc(0);
    from.on('error', () => {}).on('close', () => open.delete(from));
    const read = (d) => {
      head = Buffer.concat([head, d]);
      const end = head.indexOf('\r\n\r\n');
      if (end < 0) return;
      from.off('data', read);
      from.pause();
      const words = head.subarray(0, end + 4).toString('latin1');
      const one = { path: words.split(' ')[1], job: /^x-job: *(.*)\r$/im.exec(words)?.[1] ?? null, came: now(), wentOn: null, ended: null, sent: head.subarray(end + 4).toString('utf8'), answer: '' };
      seen.push(one);
      const to = connect(Number(real), '127.0.0.1');
      to.setNoDelay(true);
      from.setNoDelay(true);
      open.add(to);
      to.on('error', () => from.destroy()).on('close', () => open.delete(to));
      to.write(words.replace(/^(host: *127\.0\.0\.1:)\d+/im, `$1${real}`), 'latin1');
      to.write(head.subarray(end + 4));
      from.on('data', (more) => {
        one.wentOn ??= now();
        if (one.sent.length < 4096) one.sent += more.toString('utf8');
      });
      to.on('data', (more) => {
        // The word to go on with the body is not the answer.
        if (!more.subarray(0, 12).equals(GO_ON)) one.ended ??= now();
        if (one.answer.length < 4096) one.answer += more.toString('utf8');
      });
      from.pipe(to);
      to.pipe(from);
      from.resume();
    };
    from.on('data', read);
  });
  await new Promise((done, fail) => server.once('error', fail).listen(0, '127.0.0.1', done));
  writeFileSync(file, told.replace(real, String(server.address().port)));
  return {
    seen,
    async stop() {
      writeFileSync(file, told);
      for (const s of open) s.destroy();
      await new Promise((done) => server.close(done));
    },
  };
}

/** The last answer in what came back on a connection: its status and its body. A `100` before it is passed over. */
export function answerOf(one) {
  const at = one.answer.lastIndexOf('HTTP/1.1 ');
  if (at < 0) return null;
  const last = one.answer.slice(at);
  const status = Number(last.slice(9, 12));
  const body = last.slice(last.indexOf('\r\n\r\n') + 4);
  try {
    return { status, body: JSON.parse(body) };
  } catch {
    return { status, body: null };
  }
}
