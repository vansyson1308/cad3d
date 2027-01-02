// A part for the trial of `looks.mjs`: it closes three servers at once. One ends at once, one is late, and one it has to
// kill. It tells how each ended, and whether a server was given anything that is meant for the witness.
//
//   node late.mjs SERVER.mjs MS

import { Wire } from '../../connect/wire.mjs';

const [server, slow, ...more] = process.argv.slice(2);
const given = new Set();
const told = await Promise.all([[0, 15_000], [Number(slow), 60_000], [600_000, Number(slow)]].map(async ([stays, wait]) => {
  const w = await Wire.open(process.execPath, [server, String(stays)], { name: `stays ${stays}` });
  w.about.given.forEach((k) => given.add(k));
  return w.close(wait).then((e) => ({ code: e.code }), (e) => ({ fault: e.code }));
}));
console.log(JSON.stringify({ told, given: [...given], argv: 2 + more.length }));
