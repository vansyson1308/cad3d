// The LightDock demo: about a minute on the real page, done by hand and recorded.
//
//   node apps/cad3d-mcp/scenario/demo.mjs [FOLDER] [--trace FILE.json] [--before FILE.json]
//
// The shell is opened; cut to 70 mm it runs into the board, the clash is pointed at and the package
// is held back; the board is moved; an opening of 9 mm is tried and left; two traces of simulated
// firmware meet at sample 7; then the lid, and the package of revision R2. Every click and key goes
// to the page as a person's would, on a data folder of its own, and what each caption says is read
// off the page or worked out here before the recording goes on: where it is not so, there is no
// film. Two things are added to the picture for whoever watches: a ring where the pointer is, which
// a recording leaves out, and the captions below it.
//
// Without files two that Mạch Lab exported are played. FOLDER, `demo-out` without one, receives
// demo.webm as recorded, demo.vtt with the captions, goi-R2.zip, report.json, and, where ffmpeg is
// at hand, demo.mp4 with the captions under the picture.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { studio } from './client.mjs';
import { filmed, ready } from './film.mjs';
import { sha256 } from './record.mjs';

const kept = (name) => fileURLToPath(new URL(`../fixtures/lightdock/mach-lab/${name}.json`, import.meta.url));
const { values: given, positionals } = parseArgs({ allowPositionals: true, options: { trace: { type: 'string' }, before: { type: 'string' } } });
const [out = 'demo-out'] = positionals;
const files = { after: given.trace ?? kept('light-40-60'), before: given.before ?? kept('light-50') };
const [after, before] = await Promise.all([files.after, files.before].map(async (f) => JSON.parse(await readFile(f, 'utf8'))));
// The film is about these: the same light at samples 3 and 7, told apart by what came before.
assert.deepEqual([after.samples, after.samples[2], after.samples[6]], [before.samples, 51, 51]);
assert.deepEqual([before.outputs[2], before.outputs[6], after.outputs[2], after.outputs[6]], [0, 0, 0, 1]);

let said;
const film = await filmed(out, {
  view: { width: 1440, height: 810 },
  opening: 'Vỏ đèn 80 × 50 mm, khối do kernel dựng. Kích thước linh kiện là số minh họa, chưa ai đo.',
}, {
  before: async (p, url) => {
    // A dock kept as R1 is there before the film begins.
    await p.goto(`${url}dock.html`);
    await p.locator('#begin-new').click();
    await ready(p);
    await p.locator('#keep').click();
    await p.locator('#revision-name').fill('Vỏ 80 mm');
    await p.keyboard.press('Enter');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    return p.url();
  },
  play: async (p, { say, hold, press, type, slide }) => {
    const lead = p.locator('.headline .lead');
    assert.equal(await lead.textContent(), 'Không thấy chỗ vướng');
    assert.equal(await p.locator('.tag-soft:visible').count(), 4);
    await press('#lid-up');
    await hold(6.5);

    say('Thu vỏ còn 70 mm: thành đế ăn vào bo mạch. Kernel đo được 76,8 mm³ và bản này không xuất được.');
    await press('#lid-up');
    await type('shell.width', '70');
    await press('#apply');
    await p.locator('#pending').waitFor({ state: 'hidden' });
    await ready(p);
    // The board's 4 mm beside the opening, 8 high, through a wall of 2.4.
    const clash = '.finding button:has-text("Đế vướng Bo mạch")';
    assert.match((await p.locator(clash).textContent()).replace(/\s/g, ' '), /76,8 mm³/);
    await press(clash);
    await p.locator('.solid-labels', { hasText: '76,8' }).waitFor();
    await p.waitForTimeout(1500);
    const away = await p.locator('#export').boundingBox();
    await p.mouse.move(away.x + away.width / 2, away.y + away.height / 2, { steps: 25 });
    assert.ok(await p.locator('#export').isDisabled());
    assert.match(await p.locator('#export-state').textContent(), /^Còn \d+ chỗ chưa đạt$/);
    await hold(12.5);

    say('Dời bo mạch vào 5 mm và đo lại: hết chỗ vướng, bo mạch cách thành 1,1 mm.');
    await type('mount.x', '9');
    assert.equal(await lead.textContent(), 'Không thấy chỗ vướng');
    assert.match((await p.locator('#results').textContent()).replace(/\s/g, ' '), /Bo mạch tới thành đế.{0,12}?1,1 mm/);
    await press('#apply');
    await p.locator('#pending').waitFor({ state: 'hidden' });
    await ready(p);
    await hold(8);

    say('Thử lỗ đầu cắm 9 mm: đầu cắm rộng 12 mm bị che. Đây mới là xem thử, chưa ghi, nên bỏ đi.');
    await type('opening.width', '9');
    assert.match((await p.locator('.findings').first().textContent()).replace(/\s/g, ' '), /Đế vướng Đầu cắm ?57,6 mm³/);
    await press('.finding button:has-text("Đế vướng Đầu cắm")');
    await p.locator('.solid-labels', { hasText: '57,6' }).waitFor();
    await hold(6.5);
    await press('#drop');
    await ready(p);
    assert.equal(await lead.textContent(), 'Không thấy chỗ vướng');
    await hold(8);

    say('Hai trace Mạch Lab chạy từ firmware mô phỏng: trước là một ngưỡng 50, sau là hai ngưỡng 40/60.');
    for (const f of [files.before, files.after]) {
      await p.locator('#trace-file').setInputFiles(f);
      await p.waitForFunction((n) => document.getElementById('trace-after').selectedOptions[0]?.textContent.startsWith(n), f === files.after ? '40/60' : '50/50');
    }
    assert.equal(await p.locator('#trace-label').textContent(), 'Phát lại mô phỏng firmware');
    await slide('#trace-sample', 3);
    assert.match(await p.locator('#trace-now').textContent(), /^Mẫu 3\/11 • ánh sáng 51 • trước TẮT → sau TẮT$/);
    await hold(6);

    say('Mẫu 3 và mẫu 7 cùng mức sáng 51. Ở mẫu 7, bản một ngưỡng TẮT, bản hai ngưỡng vẫn BẬT.');
    await slide('#trace-sample', 7);
    assert.match(await p.locator('#trace-now').textContent(), /^Mẫu 7\/11 • ánh sáng 51 • trước TẮT → sau BẬT$/);
    await p.locator('.solid-labels', { hasText: 'PB5 BẬT' }).waitFor();
    await hold(7);

    say('Nắp nhấc thẳng lên không vướng gì. Lưu mốc R2, xuất gói: đế, nắp và cụm lắp ở dạng STEP.');
    await press('#lid-up');
    await p.waitForTimeout(1200);
    await press('#lid-up');
    await press('#keep');
    await p.keyboard.type('Vỏ 70 mm', { delay: 60 });
    await p.keyboard.press('Enter');
    await p.locator('#dialog').waitFor({ state: 'hidden' });
    await p.waitForFunction(() => document.getElementById('export-state').textContent === 'Mốc R2');
    const coming = p.waitForEvent('download');
    await press('#export');
    await (await coming).saveAs(join(out, 'goi-R2.zip'));
    said = execFileSync(studio, ['verify', join(out, 'goi-R2.zip')], { encoding: 'utf8' });
    assert.match(said, /Gói LightDock nguyên vẹn: .* R2 /);
    await hold(8);
  },
});
await writeFile(join(out, 'report.json'), `${JSON.stringify({
  ...film,
  program: { sha256: sha256(await readFile(studio)) },
  traces: await Promise.all(Object.entries(files).map(async ([as, f]) => ({ as, sha256: sha256(await readFile(f)), source: (as === 'after' ? after : before).source }))),
  package: { file: 'goi-R2.zip', sha256: sha256(await readFile(join(out, 'goi-R2.zip'))), verify: said.trim().split('\n')[0] },
}, null, 2)}\n`);
console.log(`${film.seconds.toFixed(1)} s, every caption held. ${film.films.reverse().join(' and ')} are in ${out}`);
