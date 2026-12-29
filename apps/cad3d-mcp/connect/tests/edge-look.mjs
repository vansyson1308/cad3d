// soi.mjs PROGRAMS TEMP PLAYWRIGHT CHANNEL TIMES : what the page of one light frame shows, from the first moment on
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const [place, temp, folder, channel, times] = process.argv.slice(2);
const at = (f) => import(pathToFileURL(resolve('tools/apps/cad3d-mcp', f)).href);
const [{ settled, bare }, { decode }, { Wire }, { sha256 }] = await Promise.all(['scenario/stage.mjs', 'scenario/led.mjs', 'connect/wire.mjs', 'connect/store.mjs'].map(at));
const { chromium } = createRequire(join(resolve(folder), 'node_modules/playwright-core/package.json'))('.');
const cad = await Wire.open(join(place, process.platform === 'win32' ? 'cad3d-mcp.exe' : 'cad3d-mcp'), ['--data-dir', join(temp, 'kho')], { name: 'soi' });
const dock = await cad.call('cad_create_lightdock', { name: 'thử' });
const text = readFileSync('tools/apps/cad3d-mcp/connect/fixtures/light-51-twice.json', 'utf8');
const t = await cad.call('cad_import_light_trace', { json: text, sha256: sha256(Buffer.from(text)) });
const { page: url } = await cad.call('cad_light_frame', { project: dock.project, trace: t.trace, sample: 1, stateOnly: true });
const share = (png) => {
  const i = decode(png);
  const g = 3 * (240 * i.width + 2);
  let n = 0;
  for (let p = 0; p < i.rgb.length; p += 3) if (Math.max(...[0, 1, 2].map((k) => Math.abs(i.rgb[p + k] - i.rgb[g + k]))) > 20) n += 1;
  return `${i.width}x${i.height} nền ${[...i.rgb.subarray(g, g + 3)]} vẽ ${(n / (i.rgb.length / 3)).toFixed(3)}`;
};
let shown = false;
for (let k = 0; k < Number(times); k += 1) {
  const b = await chromium.launch(channel === '-' ? {} : { channel });
  const p = await (await b.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  await p.addInitScript(() => {
    window.said = [];
    for (const kind of ['webglcontextlost', 'webglcontextrestored']) document.addEventListener(kind, () => window.said.push(`${kind} ${Math.round(performance.now())}`), true);
    const get = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (...a) { const gl = get.apply(this, a); if (a[0] === 'webgl2') { window.gl = gl; window.said.push(`webgl2 ${gl ? 'có' : 'không'} ${Math.round(performance.now())}`); } return gl; };
  });
  await p.goto('about:blank');
  await p.goto(url);
  const begun = Date.now();
  await settled(p);
  const line = [`settled sau ${Date.now() - begun} ms`];
  for (const wait of [0, 300, 1000, 2500]) {
    await p.waitForTimeout(wait);
    const png = await bare(p);
    line.push(share(png));
    if (/vẽ 0\.0[01]/.test(line.at(-1)) && !shown) { shown = true; console.log(`ẢNH ${png.toString('base64')}`); }
  }
  const state = await p.evaluate(() => ({ said: window.said, lost: window.gl?.isContextLost(), by: window.gl && window.gl.getParameter(window.gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL), error: window.gl?.getError(), dpr: devicePixelRatio, visible: document.visibilityState, note: document.getElementById('stage-note')?.innerText, canvas: ((c) => c && [c.width, c.height, c.clientWidth, c.clientHeight])(document.querySelector('#model canvas')) }));
  await p.locator('#model canvas').press('0');
  line.push(`sau phím 0: ${share(await bare(p))}`);
  console.log(`${channel} ${b.version()} lần ${k + 1}: ${line.join(' | ')}\n   ${JSON.stringify(state)}`);
  await b.close();
}
await cad.close();
