// What a segment trace says of the sample shown, for a reader beside the picture: the digit that was
// sent, the mask that was seen, and the seven pins it was read from. All of it is taken from the
// file as it is; nothing here is worked out from the digit.

import { NAMES, lit } from './bars.js';
import { h, kept, s } from './dom.js';
import { show } from './number.js';

/** A digit as its mask draws it. */
export function glyph(mask) {
  const at = [[4, 1, 10, 3], [15, 4, 3, 10], [15, 18, 3, 10], [4, 28, 10, 3], [0, 18, 3, 10], [0, 4, 3, 10], [4, 14.5, 10, 3]];
  return s('svg', { viewBox: '0 0 18 32', class: 'glyph', 'aria-hidden': 'true' },
    ...at.map(([x, y, width, height], k) => s('rect', { x, y, width, height, rx: 1.2, class: lit(mask, k) ? 'is-lit' : '' })));
}

/** The bits of a mask as they are written, the one of bar g first. */
export const bits = (mask) => mask.toString(2).padStart(NAMES.length, '0');

/**
 * The seven pins at the sample shown: which bar each drives, how it stands and which side the bar
 * is to show. With `angles` also how far each bar has turned from its light side; where the bars
 * are `handed` over as they stand, also which side is out at that angle, as the files name it.
 */
export function pins(player, angles = null, handed = false) {
  const { trace: t, masks: { mask }, turning } = player;
  const heads = ['Thanh', 'Chân', 'Mức', 'Cần hiện', ...(angles ? ['Góc lật'] : []), ...(handed ? ['Quay ra'] : [])];
  const side = (light, text) => h('td', {}, h('span', { class: `side-of${light ? ' is-light' : ''}` }), text);
  return h('table', { class: 'pins', id: handed ? 'pack-pins' : angles ? 'board-pins' : 'pins' },
    h('caption', { class: 'sr', text: `Bảy chân ở mẫu ${player.sample}` }),
    h('thead', {}, h('tr', {}, ...heads.map((text, i) => h('th', { scope: 'col', class: i === 4 ? 'num' : null, text })))),
    h('tbody', {}, ...NAMES.map((name, k) => {
      const on = lit(mask, k);
      // The contract knows no other display than one lit by a high level.
      return h('tr', { class: `${on ? 'is-lit' : ''}${turning.includes(name) ? ' is-turning' : ''}`, 'data-bar': name },
        h('th', { scope: 'row', text: name }), h('td', { text: t.pins[k] }), h('td', { text: on ? 'cao (1)' : 'thấp (0)' }),
        side(on, on ? 'sáng' : 'tối'),
        angles && h('td', { class: 'num', 'data-angle': name, text: `${show(angles[k], handed ? 3 : 0)}°` }),
        handed && side(angles[k] < 90, angles[k] < 90 ? 'sáng' : angles[k] > 90 ? 'tối' : 'cạnh'));
    })));
}

/** The board beside the picture while the digit is presented, and in `under`, below the picture and
 * never scrolled away, what all this is and is not. */
export class Board {
  constructor(host, under) {
    this.host = host;
    this.sent = h('strong', { id: 'board-digit' });
    this.seen = h('div', { id: 'board-mask' });
    this.table = h('div', {});
    this.at = h('p', { id: 'board-at' });
    this.met = h('p', { id: 'board-met', role: 'status' });
    this.odd = h('p', { class: 'odd', id: 'board-odd', hidden: true });
    this.about = h('p', { class: 'mute', id: 'board-about' });
    host.append(
      h('div', { class: 'board-pair' },
        h('div', {}, h('span', { class: 'mute', text: 'Số đã gửi' }), this.sent),
        h('div', {}, h('span', { class: 'mute', text: 'Mặt nạ quan sát' }), this.seen)),
      this.odd, this.table, this.at, this.met,
      h('p', { class: 'mute keys' }, ...[['Cách', 'phát, dừng'], ['← →', 'mẫu'], ['↑ ↓', 'góc'], ['1 2', 'góc nhìn'], ['N', 'nền'], ['Esc', 'thoát']].map(([key, does]) => h('span', {}, h('kbd', { text: key }), ` ${does}`))));
    under.append(this.about);
  }

  /** `met` is what the kernel found of the bars as they stand: its words, and whether they collide. */
  draw(player, met) {
    const { trace: t, sample: n } = player;
    const key = t ? `${t.id} ${n}` : '';
    if (this.shown !== key) {
      this.shown = key;
      this.whole(player);
    }
    if (t) {
      const { angles, turning } = player;
      for (const [k, cell] of [...this.table.querySelectorAll('[data-angle]')].entries()) {
        const said = `${show(angles[k], 0)}°`;
        if (cell.textContent !== said) cell.textContent = said;
      }
      this.at.textContent = `Mẫu ${n}/${t.masks.length} • ${turning.length ? `lật ${show(player.turn, player.playing ? 0 : 3)}°: ${turning.join(', ')}` : n === 1 ? 'mẫu đầu, chưa thanh nào lật' : 'như mẫu trước, không thanh nào lật'}`;
    }
    const words = kept(`Ở góc này: ${met.text}`);
    if (this.met.textContent !== words) this.met.textContent = words;
    this.met.className = met.bad ? 'is-bad' : '';
  }

  whole(player) {
    const { trace: t, sample: n } = player;
    this.host.classList.toggle('is-empty', !t);
    if (!t) {
      this.sent.textContent = '–';
      this.seen.replaceChildren('–');
      this.table.replaceChildren();
      this.at.textContent = 'Chưa có trace. Thoát trình chiếu rồi nạp tệp hsa.segment-trace.';
      this.odd.hidden = true;
      this.about.textContent = '';
      return;
    }
    const mask = t.masks[n - 1];
    this.sent.textContent = t.digits[n - 1];
    this.seen.replaceChildren(glyph(mask), h('span', {}, h('b', { text: mask }), h('small', { text: `gfedcba ${bits(mask)}` })));
    this.table.replaceChildren(pins(player, player.angles));
    const odd = t.unlikeDigits.includes(n);
    this.odd.hidden = !odd;
    this.odd.textContent = odd ? `Mặt nạ khác hình quen thuộc của số ${t.digits[n - 1]}. Các thanh theo đúng mặt nạ.` : '';
    this.about.textContent = `${t.source === 'fixture' ? 'Dữ liệu thử viết tay, không do firmware tạo ra.' : 'Phát lại một lần mô phỏng firmware.'} Khối danh nghĩa do kernel dựng, chưa có cơ cấu lật. Không phải bo thật, không theo thời gian thực.`;
  }
}
