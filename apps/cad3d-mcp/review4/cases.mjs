// Every case of a run through one way in, by its code: the part that makes it, what it needs, and the case
// of an earlier version that it stands for. `table` turns the reports of the parts into one row for every
// case, and `verdict` says what the rows come to. Nothing here is decided by what is lacking: a way in
// without the layer of hsa.agent-view.v1 is still asked for it, and fails.

import { BLOCKED, FAIL, NOT_RUN, PASS } from '../connect/checks.mjs';

export const STATUSES = [PASS, FAIL, BLOCKED, NOT_RUN];

/** What a run may have, and in which words it is asked for where it has not. */
export const NEEDS = {
  plugin: 'một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này',
  direct: 'hai mục do bộ cài ghi; plugin không cho đặt tham số của cad3d-mcp',
  companion: 'plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài',
  relay: 'mục do bộ cài ghi, chạy qua relay.mjs',
  old: 'bộ cài bản trước có cùng đường vào này (--old-package)',
  runless: 'bộ cài bản trước mà CAD chưa có mã phiên, và có cùng đường vào này (--old-package)',
  twin: 'cách nối thẳng của chính trợ lý này, để có cảnh nối hai lần',
  neighbour: 'plugin của một host khác Claude Desktop',
  cli: 'chương trình claude thật trên máy (--claude), không cần đăng nhập',
  users: 'hai tài khoản có thật của hệ điều hành',
  msix: 'Claude Desktop bản MSIX thật trên Windows',
};
/** What a machine or a person brings and no argument of a run: a case that needs one is never required. */
const OUTSIDE = ['users', 'msix'];

const of = (part, ids, needs = [], from = null) => ids.split(' ').map((id) => ({ id, part, needs, from: from ?? id }));
export const CASES = [
  // As in version 3, by the same codes.
  ...of('host', 'H01 H02 H03 H04 H05'),
  ...of('host', 'X01 X02 X03 X04 X05 X06 X07'),
  ...of('host', 'X08', ['plugin', 'runless']),
  ...of('host', 'X09', ['plugin']),
  ...of('host', 'X10', ['users']),
  ...of('host', 'X11 X12'),
  ...of('host', 'X13', ['plugin', 'old']),
  ...of('host', 'X14'),
  ...of('host', 'X15', ['msix']),
  ...of('host', 'G01 G02 G03 G04 G05 G06 G07'),
  ...of('host', 'G08', ['direct']),
  ...of('host', 'E01 H06 H07'),
  // The ten of version 2 for what stands between, two of them for two layers, and three of their own.
  ...of('layer', 'A01 A02'),
  ...of('layer', 'A03-native A03-agent', [], 'A03'),
  ...of('layer', 'A04-native A04-agent', [], 'A04'),
  ...of('layer', 'V01 V02 V04 V05', [], ''),
  ...of('layer', 'A05 A06 A07 A08 A09 A10'),
  // Which file the host comes to, and what else stands beside it.
  ...of('reach', 'R01 R02 R03 R04 R05 R06 R07 R08 R09 R10 R11 R12', ['companion'], ''),
  ...of('reach', 'R13', ['relay'], ''),
  ...of('reach', 'T01 T02', [], ''),
  ...of('reach', 'V03', ['plugin'], ''),
  ...of('reach', 'X16', ['plugin', 'twin']),
  ...of('reach', 'X17', ['neighbour'], 'X16'),
  ...of('reach', 'X18', ['plugin'], ''),
  ...of('reach', 'C01', ['cli'], ''),
  ...of('reach', 'R14', [], ''),
];

/** The page in a browser, which is no matter of a host: a part of its own, in a column of its own. */
export const DRAWING = ['W01', 'W02', 'W03', 'W04'];

/** Whether `one` has to pass, where `has` names what this run has. */
export const required = (one, has) => !one.needs.some((n) => OUTSIDE.includes(n)) && one.needs.every((n) => has.includes(n));

/**
 * Every case of the list with what came of it in the reports of the parts, `{ part: report }`. A case of
 * which no part has said anything is NOT_RUN and `missing`, which no gate lets through.
 */
export function table(reports, has) {
  return CASES.map((one) => {
    const report = reports[one.part] ?? null;
    const said = report?.checks.find((c) => c.id === one.id);
    const base = { id: one.id, part: one.part, needs: one.needs, required: required(one, has) };
    if (!said) return { ...base, status: NOT_RUN, missing: true, why: report ? 'phần này đã chạy mà không nói gì về ca này' : 'phần này không để lại kết quả' };
    return { ...base, status: said.status, what: said.what, ms: said.ms, ...(said.status !== PASS && { why: said.why ?? `${said.trouble?.code}: ${said.trouble?.why ?? said.trouble?.what}` }) };
  });
}

/** What the cases come to. `total` is always the sum of the four, and that of the list. */
export function verdict(cases) {
  const counts = Object.fromEntries(STATUSES.map((s) => [s, cases.filter((c) => c.status === s).length]));
  const unmet = cases.filter((c) => c.required && c.status !== PASS).map((c) => c.id);
  const missing = cases.filter((c) => c.missing).map((c) => c.id);
  return { total: cases.length, counts, unmet, missing, status: counts[FAIL] ? FAIL : unmet.length || missing.length || !cases.some((c) => c.required) ? 'PARTIAL' : PASS };
}
