// Numbers as a Vietnamese user types and reads them. A comma or a point marks the decimals; a text
// that could mean two numbers is refused with both readings, never guessed.

const PLAIN = /^[+-]?(\d+([.,]\d+)?|[.,]\d+)$/;
const COULD_BE_THOUSANDS = /^[+-]?[1-9]\d{0,2}[.,]\d{3}$/;

/** `{ ok: true, value }`, or `{ ok: false, message }` saying what to type instead. */
export function parse(text) {
  const t = text
    .normalize('NFKC')
    .replace(/[\u2212\u2013]/g, '-')
    .replace(/^\s*[Øø⌀]\s*/, '')
    .replace(/\s*mm\s*$/i, '')
    .trim();
  if (t === '') return { ok: false, message: 'Nhập một số.' };
  if (/^[+-]?[1-9]\d{0,2}([.,\s]\d{3})+([.,]\d+)?$/.test(t) && !COULD_BE_THOUSANDS.test(t)) {
    const digits = t.replace(/[.,\s](?=\d{3}(\D|$))/g, '');
    return { ok: false, message: `“${t}” không rõ dấu nào là dấu thập phân. Gõ liền chữ số, ví dụ ${digits}.` };
  }
  if (COULD_BE_THOUSANDS.test(t)) {
    const [whole, rest] = t.split(/[.,]/);
    return {
      ok: false,
      message: `“${t}” có thể là ${whole}${rest} hoặc ${whole},${rest}. Gõ ${whole}${rest} hoặc ${whole},${rest}0.`,
    };
  }
  if (!PLAIN.test(t)) {
    const both = t.includes(',') && t.includes('.');
    return {
      ok: false,
      message: both
        ? `“${t}” có cả dấu phẩy và dấu chấm. Chỉ dùng một dấu cho phần thập phân.`
        : `“${t}” không phải là một số.`,
    };
  }
  const value = Number(t.replace(',', '.'));
  if (!Number.isFinite(value)) return { ok: false, message: 'Số này quá lớn.' };
  return { ok: true, value: value + 0 };
}

/** The shortest text that reads back as `v`, and is never one `parse` would refuse. */
export function format(v) {
  let s = String(v);
  if (/e/i.test(s)) s = v.toFixed(12).replace(/\.?0+$/, '');
  if (COULD_BE_THOUSANDS.test(s)) s += '0';
  return s.replace('.', ',').replace(/^-0$/, '0');
}

/** `v` for reading: at most `places` decimals, a true minus sign. */
export function show(v, places = 3) {
  const s = (Math.round(v * 10 ** places) / 10 ** places).toFixed(places);
  const t = s.includes('.') ? s.replace(/\.?0+$/, '') : s;
  return (t === '-0' ? '0' : t).replace('.', ',').replace('-', '−');
}

/** `v` to its last digit, for whoever answers for that very number. */
export const exact = (v) => String(v).replace('.', ',').replace('-', '−');

/** `v` with its sign, for a change. */
export function signed(v, places = 2) {
  const s = show(v, places);
  return v > 0 && s !== '0' ? `+${s}` : s;
}
