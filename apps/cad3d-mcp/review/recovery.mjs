// What the page shows once a browser has given its drawing back. A browser may take the drawing away at
// any time, and while it is gone nothing on the page is a picture of anything. So waiting is not enough
// and neither is the next picture that can be taken: the page has to say again, in a limited time, that
// it draws, and what it draws has to be the sample that is asked for now.

import { look, PAGE, STAGE } from '../scenario/led.mjs';
import { bare } from '../scenario/stage.mjs';
import { drawingNow } from '../connect/browser.mjs';
import { fault } from './trouble.mjs';

/**
 * Waits at most `back` ms for the page `p` to draw again and to show sample `want.sample` of its trace
 * with the lamp as `want.on`. Gives when the drawing went and came by the clock of the page, and after
 * how many ms the right picture was seen. Throws `DRAWING_NOT_BACK` where the page still has nothing to
 * draw with, and `FRAME_OLD` where it draws, and draws something else than what is asked for.
 */
export async function shownAgain(p, spec, want, back = 20_000) {
  const from = performance.now();
  const left = () => back - (performance.now() - from);
  const shows = async () => {
    const now = await drawingNow(p);
    if (now.lost !== false || now.note) return { gone: now };
    const says = await p.locator('#trace-now').textContent();
    if (!says.startsWith(`Mẫu ${want.sample}/`)) return { other: says };
    const png = await bare(p);
    // It may have been taken away again while the picture was made.
    const after = await drawingNow(p);
    if (after.lost !== false || after.note) return { gone: after };
    let on;
    try {
      on = look(png, spec, PAGE, STAGE);
    } catch (e) {
      return { other: e.message };
    }
    return on === want.on ? { png, says, said: after.said } : { other: `đèn ${on ? 'sáng' : 'tắt'} ở ${says}` };
  };
  let last;
  do {
    last = await shows();
    if (last.png) return { afterMs: Math.round(performance.now() - from), page: last.said, says: last.says, png: last.png };
    await new Promise((r) => setTimeout(r, 100));
  } while (left() > 0);
  if (last.gone) throw fault('DRAWING_NOT_BACK', `sau ${back} ms trang vẫn không có hình; ${JSON.stringify(last.gone)}`);
  throw fault('FRAME_OLD', `sau ${back} ms trang có hình nhưng không phải mẫu ${want.sample}, đèn ${want.on ? 'sáng' : 'tắt'}: ${last.other}`);
}
