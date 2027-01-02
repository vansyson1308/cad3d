// Every case of a run through one host, by its code, with what it needs beside the installed package and
// the plugin or settings. As in version 2, a case of which nothing is said is `MISSING`, and one that
// was left out is `NOT_RUN` with its reason: neither ever counts as passed.

import { BLOCKED, FAIL, NOT_RUN, PASS } from '../connect/checks.mjs';

export const MISSING = 'MISSING';

export const NEEDS = {
  plugin: 'một plugin hoặc tiện ích; cấu hình STDIO trực tiếp không có phần này',
  direct: 'cấu hình STDIO trực tiếp; plugin không cho đặt tham số của cad3d-mcp',
  old: 'bộ cài bản trước (--old-package)',
  users: 'hai tài khoản có thật của hệ điều hành',
  msix: 'Claude Desktop bản MSIX thật trên Windows',
};

const of = (ids, needs = []) => ids.split(' ').map((id) => ({ id, needs }));
export const CASES = [
  ...of('H01 H02 H03 H04 H05'),
  ...of('X01 X02 X03 X04 X05 X06 X07'),
  ...of('X08', ['plugin', 'old']),
  ...of('X09', ['plugin']),
  ...of('X10', ['users']),
  ...of('X11 X12'),
  ...of('X13', ['plugin', 'old']),
  ...of('X14'),
  ...of('X15', ['msix']),
  ...of('X16', ['plugin']),
  ...of('G01 G02 G03 G04 G05 G06 G07'),
  ...of('G08', ['direct']),
  ...of('E01'),
  ...of('H06 H07'),
];

/** The page in a browser, which is no matter of a host: a part of its own, in a column of its own. */
export const DRAWING = ['W01', 'W02', 'W03', 'W04'];

/** Whether `one` has to pass, where `has` names what this run has. What only a machine can bring never has to. */
export const required = (one, has) => one.needs.every((n) => has.includes(n));

/** Every case of the list with what came of it in `report`, which is null where the part left none. */
export function table(report, has) {
  return CASES.map((one) => {
    const said = report?.checks.find((c) => c.id === one.id);
    const base = { id: one.id, needs: one.needs, required: required(one, has) };
    if (!said) return { ...base, status: MISSING, why: report ? 'phần này đã chạy mà không nói gì về ca này' : 'phần này không để lại kết quả' };
    return { ...base, status: said.status, what: said.what, ms: said.ms, ...(said.status !== PASS && { why: said.why ?? `${said.trouble?.code}: ${said.trouble?.why ?? said.trouble?.what}` }) };
  });
}

/** What the cases come to: `PASS` only where all that has to pass did, nothing is missing and something was asked. */
export function verdict(cases) {
  const counts = Object.fromEntries([PASS, FAIL, BLOCKED, NOT_RUN, MISSING].map((s) => [s, cases.filter((c) => c.status === s).length]));
  const unmet = cases.filter((c) => c.required && c.status !== PASS).map((c) => c.id);
  return { counts, unmet, status: counts.FAIL ? FAIL : unmet.length || counts.MISSING || !cases.some((c) => c.required) ? 'PARTIAL' : PASS };
}
