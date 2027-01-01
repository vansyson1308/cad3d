// The workbench as a browser meets it, asked over the loopback address and nowhere else.

import { createServer } from 'node:net';
import { request } from 'node:http';
import { networkInterfaces } from 'node:os';

import { sha256 } from './store.mjs';

const LOCAL = /^http:\/\/127\.0\.0\.1:(\d+)\/$/;

/** The port in the address a server gave. An address elsewhere than on this machine is a fault. */
export function portOf(url) {
  const m = LOCAL.exec(url ?? '');
  if (!m) throw new Error(`the page is not on the loopback address: ${url}`);
  return Number(m[1]);
}

/** One request: its status, headers and body, or why there was none. */
export function get(url, { method = 'GET', headers = {}, body, wait = 10_000 } = {}) {
  return new Promise((done) => {
    const r = request(url, { method, headers, timeout: wait, agent: false }, (res) => {
      const parts = [];
      res.on('data', (d) => parts.push(d)).on('end', () => done({ status: res.statusCode, headers: res.headers, body: Buffer.concat(parts) }));
      res.on('error', (e) => done({ status: null, why: e.code ?? e.message }));
    });
    r.on('timeout', () => r.destroy(Object.assign(new Error('timeout'), { code: 'ETIMEDOUT' })));
    r.on('error', (e) => done({ status: null, why: e.code ?? e.message }));
    r.end(body);
  });
}

/** What the workbench at `url` tells of itself without a key. */
export async function meta(url) {
  const r = await get(new URL('api/meta', url));
  if (r.status !== 200) return null;
  try {
    return JSON.parse(r.body.toString('utf8'));
  } catch {
    return null; // Some other program has the port.
  }
}

const PAGES = ['', 'dock.html', 'digit.html', 'model.html'];
const PARTS = /(?:src|href)="(?:\.?\/)?([\w.-]+\.(?:js|css|html|svg))"|(?:from|import)\s*\(?\s*['"]\.\/([\w.-]+\.js)['"]/g;

/**
 * A code of all pages and scripts that are built into the program at `url`. Two builds whose pages
 * differ are told apart by it, though both say version 0.1.0: how a program from before an update,
 * still open, is found out. Builds that differ only in what is not a page are not told apart.
 */
export async function build(url) {
  const seen = new Map();
  const todo = [...PAGES];
  while (todo.length) {
    const name = todo.pop();
    if (seen.has(name)) continue;
    const { status, body } = await get(new URL(name, url));
    if (status === null) throw new Error(`the workbench at ${url} went away`);
    // A refusal may name the page it was asked for, and nothing else in it matters here.
    seen.set(name, status === 200 ? sha256(body) : String(status));
    if (status === 200) for (const m of body.toString('utf8').matchAll(PARTS)) todo.push(m[1] ?? m[2]);
  }
  return { files: seen.size, sha256: sha256([...seen].map(([n, s]) => `${n}\0${s}\n`).sort().join('')) };
}

/** Every address of this machine that others can reach it by. */
export const outside = () => Object.values(networkInterfaces()).flat().filter((a) => !a.internal && a.family === 'IPv4').map((a) => a.address);

/**
 * A listener on the loopback address that is no workbench: at `port`, or at any that is free. `asked`
 * counts who came.
 */
export function stranger(port = 0) {
  return new Promise((done, fail) => {
    const s = createServer((c) => {
      it.asked += 1;
      // Unread input would keep the connection open, and with it this listener.
      c.on('error', () => {}).resume();
      c.end('HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}');
    });
    const it = { asked: 0, close: () => new Promise((r) => s.close(r)) };
    s.once('error', fail);
    s.listen(port, '127.0.0.1', () => done(Object.assign(it, { port: s.address().port })));
  });
}

/** A port that nobody has at this moment. */
export async function freePort() {
  const s = await stranger();
  await s.close();
  return s.port;
}
