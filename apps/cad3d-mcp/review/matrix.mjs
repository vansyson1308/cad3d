// Which of the 97 cases of version 2 each way of calling it is held to, by their codes, and what each
// environment has come to in every one of them. Totals of two runs say nothing of each other: 76 of 76
// and 81 of 81 are two different lists, and this is where one can see which.
//
//   node matrix.mjs --out FOLDER [--result NAME=result.json]…
//
// It leaves `matrix.json` and `MATRIX.md`. A result is held against the list again before it is taken:
// one that calls itself passed over a case that did not pass, lacks a case or has one twice is refused.

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

import { FAIL, NOT_RUN, PASS } from '../connect/checks.mjs';
import * as v2 from '../connect/cases.mjs';
import { CASES, DRAWING } from './cases.mjs';

/** The ways of calling `verify.mjs --profile package` that have been used, by what is given beside the package. */
export const WAYS = {
  'gói': [],
  'gói, trình duyệt': ['browser'],
  'gói, bản cũ': ['old'],
  'gói, bản cũ, trình duyệt': ['old', 'browser'],
  'gói, lớp giữa': ['adapter'],
  'gói, lớp giữa, bản cũ': ['adapter', 'old'],
  'gói, lớp giữa, bản cũ, trình duyệt, Studio mở sẵn': ['adapter', 'old', 'browser', 'studio'],
};

/** The codes that have to pass where `has` is given beside the package. */
export const heldTo = (has) => v2.CASES.filter((one) => v2.required(one, { profile: 'package', mode: 'temporary-draft', has, studioMode: 'temporary-draft' })).map((one) => one.id);

/**
 * What the instruction of this round asks for, and which case answers it: `v2` of the suite, `v3` of the
 * runner for one host. `open` says what is still to be seen on a machine that we do not have.
 */
export const ASKED = [
  { what: 'Nhận đúng ứng dụng đang chạy và đúng kho', v2: 'P05 P06 S01 S03', v3: 'H03 X01' },
  { what: 'C1 tạo dự án, C2 đọc cùng mã và contentHash', v2: 'C02', v3: 'X02' },
  { what: 'Studio hiện đúng bản đó, có hình', v2: 'T14', v3: 'X02 W04' },
  { what: 'Đề xuất cũ bị từ chối sau khi đã sửa', v2: 'C04', v3: 'X03' },
  { what: 'Tắt tiến trình chủ, client còn lại tiếp quản', v2: 'C05 S10', v3: 'X04' },
  { what: 'Mở lại', v2: 'P16 C06 S04', v3: 'X05' },
  { what: 'Cổng đổi', v2: 'P07 C14 S06', v3: 'X06' },
  { what: 'Kho song sinh: cùng tên, cùng mã', v2: 'C10 S05 S07', v3: 'X07' },
  { what: 'Bản R11 không có workbench.run', v2: 'S11', v3: 'X08' },
  { what: 'Hồ sơ khác của cùng hệ điều hành', v2: 'C09', v3: 'X09' },
  { what: 'Hủy một lệnh', v2: 'P14 P14b A06', v3: 'X11' },
  { what: 'Thoát phiên, bị cắt ngang', v2: 'P15 P17 A08 A09', v3: 'X12' },
  { what: 'Nâng cấp rồi quay lại', v2: 'C13 C16 C21', v3: 'X13' },
  { what: 'Mở và lấy mã phiên cùng lúc', v2: 'C07 C07b', v3: 'X14' },
  { what: 'Hai người dùng tách biệt', v2: 'C22', v3: 'X10', open: 'W-10' },
  { what: 'Bản MSIX không sinh thêm kho kín', v2: '', v3: 'X15', open: 'W-15' },
  { what: 'Ứng dụng đã nối bằng đường khác', v2: '', v3: 'X16' },
  { what: 'Mất phần vẽ 3D: có hạn, và hình đúng mẫu kế tiếp', v2: 'T15', v3: 'W01 W02 W03' },
  { what: 'Khung giữ lại so với bản mới sau khi sửa', v2: '', v3: 'W04' },
  { what: 'Lệnh, tham số, chỗ đứng, bản, quyền, danh sách và khuôn công cụ', v2: 'P02 P04 P09 A01 A02', v3: 'H01 H02 H03 H04 H05' },
  { what: 'Đường đọc không tạo nháp', v2: 'P12', v3: 'G01' },
  { what: 'Đề xuất khác với áp dụng', v2: 'C03', v3: 'G02' },
  { what: 'Không đánh dấu được là đã đo', v2: 'P11', v3: 'G03' },
  { what: 'Chưa duyệt thì không xuất', v2: 'P11', v3: 'G04' },
  { what: 'Tên giống mệnh lệnh', v2: '', v3: 'G05' },
  { what: 'Sai nguồn, sai mã băm', v2: 'T07 T09', v3: 'G06' },
  { what: 'Dự án của kho khác', v2: 'C09', v3: 'G07' },
  { what: 'Quyền chỉ đọc', v2: 'P18', v3: 'G08' },
  { what: 'Bài đèn 40/60 và sửa vỏ', v2: 'T01 T04 T05 A07', v3: 'E01' },
];

/** What a result.json of version 2 says of each case, or an error where it contradicts itself. */
export function taken(name, report) {
  const bad = (why) => {
    throw new Error(`${name}: ${why}`);
  };
  if (report.schema !== 'hsa.cad-connect-result/v2') bad(`không phải kết quả v2 (${report.schema})`);
  const ids = report.cases.map((c) => c.id);
  const known = v2.CASES.map((c) => c.id);
  const lacks = known.filter((id) => !ids.includes(id));
  if (lacks.length) bad(`thiếu ${lacks.join(', ')}`);
  if (ids.length !== known.length) bad('có ca lạ hoặc ca nêu hai lần');
  const must = report.cases.filter((c) => c.required);
  const unmet = must.filter((c) => c.status !== PASS).map((c) => c.id);
  if (report.status === PASS && (unmet.length || !must.length || report.cases.some((c) => c.status === FAIL || c.status === v2.MISSING))) bad(`tự nhận PASS mà ${unmet.join(', ') || 'có ca hỏng hoặc không có ca bắt buộc'}`);
  if (report.required.of !== must.length || report.required.passed !== must.length - unmet.length) bad('số ca bắt buộc không khớp danh sách của chính nó');
  return {
    name, status: report.status, on: `${report.on.os}${report.on.wine ? ' (Wine)' : ''}`, ci: report.on.ci, runtime: report.runtimeCommit?.sha ?? null, program: report.runtimeHash?.['cad3d-mcp'] ?? null, probeFilesSha256: report.probeFilesSha256,
    adapterHash: report.adapterHash ?? null, counts: report.counts, required: must.map((c) => c.id), unmet,
    cases: Object.fromEntries(report.cases.map((c) => [c.id, { status: c.status, ...(c.status !== PASS && { why: c.why }) }])),
  };
}

const list = (ids) => (ids.length ? ids.join(' ') : '–');
/** What stands in `a` and not in `b`. */
const less = (a, b) => a.filter((id) => !b.includes(id));

function page(m) {
  const base = heldTo([]);
  const rows = (head, body) => [`| ${head.join(' | ')} |`, `|${head.map(() => '---').join('|')}|`, ...body.map((r) => `| ${r.join(' | ')} |`), ''];
  return [
    '# 97 ca của bộ kiểm v2, theo từng cách gọi',
    '',
    'Tệp này do `matrix.mjs` viết ra từ danh sách ca và từ các tệp `result.json`. Không sửa tay.',
    '',
    '## Vì sao các tổng khác nhau',
    '',
    `Mọi cách gọi dưới đây đều dùng \`--profile package\` và cùng ${base.length} ca gốc. Đưa thêm thứ gì vào thì các ca của thứ đó mới thành bắt buộc.`,
    '',
    ...rows(['Đưa vào', 'Số ca bắt buộc', `Ca thêm so với ${base.length} ca gốc`], m.ways.map((w) => [w.name, w.required.length, list(less(w.required, base))])),
    `76 và 81 không phải 76 rồi thêm 5: phần chung là ${base.length} ca gốc; 76 có ${list(less(heldTo(['old', 'browser']), heldTo(['adapter'])))}, 81 có ${list(less(heldTo(['adapter']), heldTo(['old', 'browser'])))}. 84 là 81 thêm ${list(less(heldTo(['adapter', 'old']), heldTo(['adapter'])))}, và vẫn không có ${list(less(heldTo(['old', 'browser']), heldTo(['adapter', 'old'])))}.`,
    '',
    `Không bao giờ bắt buộc ở profile này, dù vẫn được kể: ${list(m.never)}.`,
    '',
    ...(m.runs.length
      ? [
          '## Từng môi trường',
          '',
          'Mỗi dòng là một lượt chạy riêng. Không cộng hai dòng với nhau, và một dòng đạt không nói gì về dòng khác.',
          '',
          ...rows(['Môi trường', 'Hệ điều hành', 'Commit CAD', 'SHA-256 của cad3d-mcp', 'Đạt', 'Hỏng', 'Chưa chạy', 'Bắt buộc'], m.runs.map((r) => [r.name, r.on, r.runtime ? `\`${r.runtime.slice(0, 8)}\`` : 'không ghi', r.program ? `\`${r.program.slice(0, 8)}\`` : 'không ghi', r.counts.PASS, r.counts.FAIL, r.counts.NOT_RUN + r.counts.BLOCKED + r.counts.MISSING, `${r.required.length - r.unmet.length}/${r.required.length}`])),
          '### Ca không đạt ở ít nhất một môi trường',
          '',
          'Ca không có trong bảng thì đạt ở mọi môi trường trên. `·` là đạt.',
          '',
          ...rows(['Ca', 'Cần', ...m.runs.map((r) => r.name)], v2.CASES.filter((c) => m.runs.some((r) => r.cases[c.id].status !== PASS)).map((c) => [c.id, list(c.needs), ...m.runs.map((r) => (r.cases[c.id].status === PASS ? '·' : r.cases[c.id].status))])),
        ]
      : []),
    '## Yêu cầu của vòng này và ca trả lời',
    '',
    'Cột v3 là runner theo từng host (H, X, G, E) và phép kiểm trang (W). Ca X và H chạy lại từ đầu cho mỗi host.',
    '',
    ...rows(['Yêu cầu', 'Ca v2', 'Ca v3', 'Còn phải làm trên máy thật'], ASKED.map((a) => [a.what, list(a.v2.split(' ').filter(Boolean)), a.v3, a.open ? `thẻ ${a.open}` : ''])),
  ].join('\n');
}

export function matrix(results) {
  const ways = Object.entries(WAYS).map(([name, has]) => ({ name, has, required: heldTo(has) }));
  const ever = new Set(ways.flatMap((w) => w.required));
  return { schema: 'hsa.cad-connect-matrix/v3', cases: v2.CASES.length, ways, never: v2.CASES.map((c) => c.id).filter((id) => !ever.has(id)), runs: results.map(([name, r]) => taken(name, r)), asked: ASKED, perHost: { cases: CASES, page: DRAWING }, words: { [PASS]: 'đã làm và đạt', [NOT_RUN]: 'chưa làm, kèm lý do', [v2.MISSING]: 'phần chứa nó đã chạy mà không nói tới: cả lượt không đạt' } };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const { values: given } = parseArgs({ options: { out: { type: 'string' }, result: { type: 'string', multiple: true, default: [] } } });
  if (!given.out) {
    console.error('node matrix.mjs --out FOLDER [--result NAME=result.json]…');
    process.exit(2);
  }
  const results = given.result.map((r) => {
    const k = r.indexOf('=');
    if (k < 1) throw new Error(`--result ${r}: NAME=FILE`);
    return [r.slice(0, k), JSON.parse(readFileSync(r.slice(k + 1), 'utf8'))];
  });
  const m = matrix(results);
  const out = resolve(given.out);
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'matrix.json'), `${JSON.stringify(m, null, 2)}\n`);
  writeFileSync(join(out, 'MATRIX.md'), page(m));
  console.log(`${m.cases} ca, ${m.ways.length} cách gọi, ${m.runs.length} lượt chạy`);
}
