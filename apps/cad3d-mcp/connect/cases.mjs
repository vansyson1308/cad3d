// Every case there is, by its code, the part it is in, and what it needs beside the two programs. A
// report that does not speak of one that it should have is no report: `verify.mjs` holds each against
// this list, so that a case can neither be dropped nor forgotten without being seen.

import { BLOCKED, FAIL, NOT_RUN, PASS } from './checks.mjs';

/** What a case comes to where its part was run and did not speak of it. */
export const MISSING = 'MISSING';

/**
 * What a case may need. The first seven are given by whoever calls; the last are of the machine, and
 * whether it has them shows when the case is tried: it then says itself that it was not run.
 */
export const NEEDS = {
  lab: 'máy chủ của Mạch Lab (--lab, hoặc gói đã giải nén)',
  sdk: 'SDK chính thức (có trong gói, cạnh máy chủ Mạch Lab)',
  adapter: 'lớp đứng giữa của Mạch Lab (--adapter)',
  old: 'một bản dựng cũ (--old)',
  browser: 'Playwright và một trình duyệt (--playwright)',
  studio: 'một Studio đang mở sẵn (--studio và --data-dir)',
  answer: 'câu trả lời của một trợ lý thật (--answer)',
  machine: 'điều kiện của máy: hệ điều hành, tài khoản thường, không gian mount riêng, một địa chỉ mạng',
  accounts: 'hai tài khoản Windows có thật',
};

const all = (part, ids, needs = []) => ids.split(' ').map((id) => ({ id, part, needs }));
export const CASES = [
  ...all('probe', 'P01 P02 P03 P04 P05 P06 P07'),
  ...all('probe', 'P08', ['machine']),
  ...all('probe', 'P09 P10 P11 P12 P13 P14 P14b P15 P15b P16 P17 P18'),
  ...all('probe', 'P19', ['sdk']),
  ...all('probe', 'P21 P22 P23'),
  ...all('two-clients', 'C01 C02 C03 C04 C05 C06 C07 C07b C08 C09'),
  ...all('two-clients', 'C10', ['machine']),
  ...all('two-clients', 'C11 C12 C13 C14 C15 C16 C17'),
  ...all('two-clients', 'C18 C19', ['machine']),
  ...all('two-clients', 'C20'),
  ...all('two-clients', 'C21', ['old']),
  ...all('two-clients', 'C22', ['accounts']),
  ...all('two-clients', 'C23 C24'),
  ...all('trace', 'T01', ['lab']),
  ...all('trace', 'T02 T03 T04'),
  ...all('trace', 'T05', ['lab']),
  ...all('trace', 'T06 T07 T08'),
  ...all('trace', 'T09', ['lab']),
  ...all('trace', 'T10 T11'),
  ...all('trace', 'T12', ['lab']),
  ...all('trace', 'T13'),
  ...all('trace', 'T14 T15', ['browser']),
  ...all('session', 'S01 S02 S03 S04 S05 S06 S07 S08 S09 S10'),
  ...all('session', 'S11', ['old']),
  ...all('session', 'S12'),
  ...all('adapter', 'A01 A02 A03 A04 A05 A06', ['adapter']),
  ...all('adapter', 'A07', ['adapter', 'lab']),
  ...all('adapter', 'A08 A09 A10', ['adapter']),
  ...all('bench', 'B01 B02 B03'),
  ...all('bench', 'B04', ['old']),
  ...all('bench', 'B05'),
  ...all('live', 'L01 L02 L03 L04 L05', ['studio']),
  ...all('live', 'L06', ['studio', 'answer']),
];

/** P20 of version 1, one look at what stands between, has become these. */
export const GREW = { P20: ['A01', 'A02', 'A03', 'A04', 'A05', 'A06', 'A07', 'A08', 'A09', 'A10'] };

/** The cases that make nothing in any store: what is left with --mode read-only. */
export const READ_ONLY = new Set('P01 P02 P03 P04 P05 P06 P07 P08 P09 P15 P18 P21 P22 P23 A01 A02 A08 A10 L01 L02 L03 L05 L06'.split(' '));

/**
 * What a run is held to. `all` needs everything, and is told of whatever was left out: no machine has
 * all of it. The others name what their caller has to bring, and are met without the rest; what is
 * brought beside that is asked for as well. What a machine cannot do is left out of them, and still told.
 */
export const PROFILES = {
  all: Object.keys(NEEDS),
  programs: [],
  package: ['lab', 'sdk'],
  pilot: ['lab', 'sdk', 'adapter', 'old'],
};

/** Whether `one` has to pass in this run. `studioMode` is that of the Studio which was open already. */
export const required = (one, { profile, mode, has = [], studioMode = 'read-only' }) => ((one.part === 'live' ? studioMode : mode) !== 'read-only' || READ_ONLY.has(one.id)) && one.needs.every((n) => PROFILES[profile].includes(n) || has.includes(n));

/**
 * Every case of the list with what came of it. `reports` has the report of each part that was started,
 * null where it left none. `stopped` is the code for which the checks ended before they began.
 */
export function table(reports, { stopped = null, ...how }) {
  return CASES.map((one) => {
    const said = reports[one.part]?.checks.find((c) => c.id === one.id);
    const base = { id: one.id, part: one.part, needs: one.needs, required: required(one, how) };
    if (said) return { ...base, status: said.status, what: said.what, ms: said.ms, ...(said.status !== PASS && { why: said.why ?? `${said.trouble?.code}: ${said.trouble?.why ?? said.trouble?.what}` }) };
    if (one.part in reports) return { ...base, status: MISSING, why: 'phần này đã chạy mà không nói gì về ca này' };
    // The parts that nobody asked for.
    const lacks = one.needs.filter((n) => ['adapter', 'studio'].includes(n));
    return { ...base, status: NOT_RUN, why: stopped ? `dừng trước khi kiểm: ${stopped}` : lacks.length ? `cần ${lacks.map((n) => NEEDS[n]).join(' và ')}` : 'chế độ chỉ đọc' };
  });
}

/**
 * What a run comes to. It is `PASS` only where everything that is required passed and nothing is
 * missing; `others` are the states of what is no case, as of the package.
 */
export function verdict(cases, others = []) {
  const counts = Object.fromEntries([PASS, FAIL, BLOCKED, NOT_RUN, MISSING].map((s) => [s, cases.filter((c) => c.status === s).length]));
  const unmet = cases.filter((c) => c.required && c.status !== PASS);
  const some = cases.some((c) => c.required);
  return { counts, unmet, status: counts.FAIL || others.includes(FAIL) ? FAIL : unmet.length || counts.MISSING || !some ? 'PARTIAL' : PASS };
}
