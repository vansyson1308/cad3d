// A Plate Studio that is open already, held against a client that is started here on the folder of the
// configuration, and against what a real assistant answered. It is for a machine on which Hardware
// Studio is installed: the only part that opens a store that is not its own.
//
//   node live.mjs --studio URL --data-dir FOLDER --programs PLACE --temp FOLDER [--out FOLDER]
//     [--mode read-only|temporary-draft] [--answer FILE.json]
//
// URL is the address that Hardware Studio shows, FOLDER of --data-dir the folder that stands in the
// configuration of the assistants. With --mode read-only, which is what it does unless it is told
// otherwise, nothing is written: the client is started with --read-only. With temporary-draft one new
// project under a random name is made in that store, changed once and changed back, and it stays there.
// No other project is opened. --answer is the answer of `cad_capabilities` as an assistant gave it,
// copied from the conversation while the Studio was open. No address is asked but that of this machine.
// The exit code is as for probe.mjs, the result is `live.json`.

import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, realpathSync } from 'node:fs';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, NOT_RUN } from './checks.mjs';
import { byDraft } from './draft.mjs';
import { finish } from './finish.mjs';
import { MISMATCH, SAME, answerIn, baseOf, rightFolder, sameSession, seenBy } from './judge.mjs';
import { programs, trialFolder } from './place.mjs';
import { redactor } from './redact.mjs';
import { clientSide, compare, pageSide, stopStudios, studio } from './sides.mjs';
import { beforeOpening } from './store.mjs';
import { Wire, stillRunning } from './wire.mjs';
import { build } from './workbench.mjs';

const text = { type: 'string' };
let given;
try {
  given = parseArgs({ options: { studio: text, 'data-dir': text, programs: text, temp: text, out: text, mode: text, answer: text } }).values;
  if (!given.studio || !given['data-dir'] || !given.programs || !given.temp) throw new Error('--studio, --data-dir, --programs and --temp are needed');
  if (![undefined, 'read-only', 'temporary-draft'].includes(given.mode)) throw new Error('--mode is read-only or temporary-draft');
} catch (e) {
  console.error(`${e.message}\nnode live.mjs --studio URL --data-dir FOLDER --programs PLACE --temp FOLDER [--out FOLDER] [--mode read-only|temporary-draft] [--answer FILE.json]`);
  process.exit(2);
}
const folder = given['data-dir'];
const drafts = given.mode === 'temporary-draft';

async function live() {
  const trial = trialFolder(given.temp);
  const clean = redactor({ '<thử>': trial.root, '<tạm>': given.temp, '<chương trình>': given.programs, '<kho đang dùng>': folder });
  const facts = { mode: drafts ? 'temporary-draft' : 'read-only' };
  const c = new Checks('live', clean);
  const p = programs(given.programs);
  const page = pageSide(given.studio);
  let client;
  let verdict;
  const fault = (v) => Object.assign(new Error(JSON.stringify(v.told)), { trouble: v.code });
  try {
    await c.check('L01', 'Địa chỉ Studio là của bàn làm việc trên máy này, và đang trả lời', async () => {
      const { base, why } = baseOf(given.studio);
      if (!base) throw Object.assign(new Error(why), { trouble: 'ADDRESS_ODD' });
      const seen = await page.see();
      if (!seen.url) throw Object.assign(new Error('không có bàn làm việc nào trả lời ở địa chỉ này'), { trouble: 'PAGE_CLOSED' });
      return { address: base, id: seen.id, run: seen.run };
    });
    await c.check('L02', 'Thư mục kho trong cấu hình có thật, và Studio đang mở đúng thư mục đó', async () => {
      const state = beforeOpening(folder);
      if (state.trouble && state.state !== 'empty') throw Object.assign(new Error(state.state), { trouble: state.trouble.code });
      client = clientSide(await Wire.open(...p.start(p.mcp, ['--data-dir', p.seen(folder), ...(drafts ? [] : ['--read-only'])]), { name: 'client của phép kiểm' }));
      const seen = await client.see();
      if (!p.wine && !rightFolder(seen, folder, realpathSync(folder))) throw Object.assign(new Error(`client mở ${seen.folder}`), { trouble: 'STORE_OTHER' });
      return { store: state.state, id: seen.id };
    });
    await c.check('L03', 'Studio và client của phép kiểm ở cùng một phiên', async () => {
      if (!client) throw new CannotRun('client chưa mở được');
      verdict = await compare(page, client);
      facts.identity = { state: verdict.state, how: verdict.how, code: verdict.code };
      if (verdict.state === SAME) return verdict.told;
      if (verdict.state === MISMATCH) throw fault(verdict);
      throw new CannotRun(`${verdict.what} ${verdict.todo}`);
    });
    if (!drafts) c.leave('L04', 'Nháp thử tên ngẫu nhiên: cả hai bên thấy cùng phiên bản và contentHash, sửa một số rồi trả lại', NOT_RUN, 'chế độ chỉ đọc; thêm --mode temporary-draft, hoặc --studio-mode temporary-draft khi gọi qua verify.mjs, để tạo một bản nháp thử trong kho này');
    else
      await c.check('L04', 'Nháp thử tên ngẫu nhiên: cả hai bên thấy cùng phiên bản và contentHash, sửa một số rồi trả lại', async () => {
        if (!client || verdict?.state === MISMATCH) throw new CannotRun('hai bên chưa ở cùng một chỗ: không ghi gì vào kho');
        const d = await byDraft(client, [page]);
        facts.identity = { state: d.state, how: d.how, code: d.code };
        if (d.state !== SAME) throw fault(d);
        return d.told;
      });
    await c.check('L05', 'Trang đang mở là của đúng bản dựng được nêu, không phải của một ứng dụng cũ còn mở', async () => {
      const own = trial.at('Kho để so trang', 'cad');
      mkdirSync(own, { recursive: true });
      const s = await studio(p, own);
      const [mine, theirs] = [await build(s.url), await build(baseOf(given.studio).base)];
      await s.stop();
      if (mine.sha256 !== theirs.sha256) throw Object.assign(new Error(`${theirs.sha256} đang mở, ${mine.sha256} trong ${given.programs}`), { trouble: 'OLD_APP' });
      return mine;
    });
    const what = 'Câu trả lời của trợ lý thật nêu đúng phiên mà Studio đang mở';
    if (!given.answer) c.leave('L06', what, NOT_RUN, 'không nêu --answer');
    else
      await c.check('L06', what, async () => {
        if (!existsSync(given.answer)) throw new CannotRun('không có tệp --answer');
        const said = answerIn(readFileSync(given.answer, 'utf8'));
        if (!said) throw new CannotRun('tệp --answer không chứa câu trả lời của cad_capabilities');
        const kept = seenBy('trợ lý', said);
        const now = await page.see();
        const v = sameSession(now, kept, await page.see());
        // The answer is not of this moment. A run that agrees was drawn by the very process that is open
        // now, whenever it was read; one that differs may be of a Studio that was closed since.
        if (v.state === SAME) return { ...v.told, readWhen: 'không biết; mã phiên trùng nên là phiên đang mở' };
        throw new CannotRun(v.state === MISMATCH ? 'Chưa xác minh: mã phiên trong câu trả lời khác phiên đang mở. Hỏi lại trợ lý trong lúc Studio đang mở; vẫn khác thì trợ lý ở kho khác.' : `${v.what} ${v.todo}`);
      });
  } finally {
    for (const w of stillRunning()) await w.close().catch(() => w.kill());
    await stopStudios();
    trial.remove();
  }
  return c.report({ facts });
}

finish('live', await live(), given.out, [given.temp, given.programs, folder]);
