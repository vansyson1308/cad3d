// edge-look.mjs PROGRAMS TEMP PLAYWRIGHT CHANNEL ROUNDS : the way of T14 round after round, telling of
// every frame that shows no solid what the page and its WebGL context said at that moment.
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [place, temp, folder, channel, rounds] = process.argv.slice(2);
const at = (f) => import(pathToFileURL(resolve('tools/apps/cad3d-mcp', f)).href);
const { settled, photographed, bare } = await at('scenario/stage.mjs');
const { look, PAGE, STAGE } = await at('scenario/led.mjs');
const { pictureNote } = await at('connect/browser.mjs');
const { Wire } = await at('connect/wire.mjs');
const { sha256 } = await at('connect/store.mjs');
const { chromium } = createRequire(join(resolve(folder), 'node_modules/playwright-core/package.json'))('.');
const cad = await Wire.open(join(place, process.platform === 'win32' ? 'cad3d-mcp.exe' : 'cad3d-mcp'), ['--data-dir', join(temp, 'kho')], { name: 'edge-look' });
const dock = await cad.call('cad_create_lightdock', { name: 'thử' });
const text = readFileSync('tools/apps/cad3d-mcp/connect/fixtures/light-51-twice.json', 'utf8');
const t = await cad.call('cad_import_light_trace', { json: text, sha256: sha256(Buffer.from(text)) });
const { page: url } = await cad.call('cad_light_frame', { project: dock.project, trace: t.trace, sample: 1, stateOnly: true });
const total = { rounds: 0, frames: 0, blank: 0, wrong: 0, lost: 0 };
let shown = false;
for (let k = 1; k <= Number(rounds); k += 1) {
  const begun = Date.now();
  const b = await chromium.launch(channel === '-' ? {} : { channel });
  const p = await (await b.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  p.on('pageerror', (e) => console.log(`vòng ${k}: trang lỗi ${e.message}`));
  await p.addInitScript(() => {
    window.said = [];
    for (const kind of ['webglcontextlost', 'webglcontextrestored']) document.addEventListener(kind, () => window.said.push([kind, Math.round(performance.now())]), true);
  });
  for (let open = 1; open <= 3; open += 1) {
    await p.goto('about:blank');
    await p.goto(url);
    await settled(p);
    for (let i = 0; i < 6; i += 1) {
      const sample = (i % t.content.samples.length) + 1;
      total.frames += 1;
      const png = await photographed(p, sample);
      try {
        if (look(png, dock.draft.spec, PAGE, STAGE) !== (t.content.outputs[sample - 1] === 1)) total.wrong += 1;
      } catch (e) {
        total.blank += 1;
        const now = async () => ({ note: await pictureNote(p), ...(await p.evaluate(() => ({ said: window.said, lost: document.querySelector('#model canvas').getContext('webgl2')?.isContextLost(), at: Math.round(performance.now()) }))) });
        console.log(`vòng ${k} lượt ${open} khung ${i + 1}: ${e.message} ${JSON.stringify(await now())}`);
        if (!shown) console.log(`ẢNH ${png.toString('base64')}`);
        shown = true;
        for (const wait of [100, 1000, 3000]) {
          await p.waitForTimeout(wait);
          let r;
          try { r = `đèn ${look(await bare(p), dock.draft.spec, PAGE, STAGE)}`; } catch (x) { r = x.message; }
          console.log(`   sau thêm ${wait} ms: ${r} ${JSON.stringify(await now())}`);
        }
      }
    }
    const said = await p.evaluate(() => window.said);
    if (said.length) { total.lost += 1; console.log(`vòng ${k} lượt ${open}: ${JSON.stringify(said)}`); }
  }
  total.rounds += 1;
  console.log(`vòng ${k} ${b.version()}: ${Date.now() - begun} ms`);
  await b.close();
}
await cad.close();
console.log(`TỔNG ${channel} ${JSON.stringify(total)}`);
