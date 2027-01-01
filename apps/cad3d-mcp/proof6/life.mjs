// The whole life of one package in the profile of one person, in a trial: the build before it is installed
// and two assistants are connected beside an entry of somebody else, this package is put over it, taken back,
// put over it again, and removed. Version 4 tries the upgrade and the way back through each plugin (X13) and
// nothing there removes the app, so the end of its life is tried here. What is promised is that the programs
// go and that the drawings, and whatever belongs to somebody else, stay.
//
//   node life.mjs --package FOLDER --package-sha256 SHA256 --old-package FOLDER --temp FOLDER --out FILE.json
//
// These checks are counted by themselves and add to none of the three tables. The installer looks for a
// cad3d-mcp on the whole machine before it goes back or removes anything: close every assistant first. Exit
// code: 0 all passed, 1 something failed, 3 something was not run, 2 for a call that made no sense.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, exitCode } from '../connect/checks.mjs';
import { programs, trialFolder } from '../connect/place.mjs';
import { redactor } from '../connect/redact.mjs';
import { changes, contents, same, sha256 } from '../connect/store.mjs';
import { TROUBLE } from '../connect/trouble.mjs';
import { Wire } from '../connect/wire.mjs';
import { changed, kitOf, sumsOf } from '../review/kit.mjs';
import { Profile, reason } from '../review/profile.mjs';
import { tidied } from '../review/tidy.mjs';
import { fault } from './trouble.mjs';

TROUBLE.CONFIG_CHANGED ??= ['Cấu hình của chủ máy không còn như trước khi cài', 'Bộ cài chỉ được đụng tới hai mục của chính nó. Gửi kết quả cho bên Mạch Lab.'];
TROUBLE.DRAWINGS_CHANGED ??= ['Kho bản vẽ đổi khi cài hay gỡ', 'Không làm bước nào như vậy trên kho thật. Gửi kết quả cho bên Mạch Lab.'];
TROUBLE.PROGRAM_LEFT ??= ['Gỡ xong mà tệp của gói vẫn còn', 'Gửi danh sách tệp còn lại cho bên Mạch Lab. Đừng xóa thư mục workspaces: bản vẽ nằm ở đó.'];

const EMPTY = sha256('');
const OTHER = 'nguoi-khac';
/** What stands in the settings of two assistants before ours come, as a person may have written it. */
export const SETTINGS = {
  codex: `# Ghi chú của chủ máy\nmodel = "mo-hinh-rieng"\n\n[mcp_servers.${OTHER}]\ncommand = "khong-phai-cua-studio"\nargs = ["--giu", "nguyên"]\n`,
  desktop: `${JSON.stringify({ globalShortcut: 'Ctrl+Space', mcpServers: { [OTHER]: { command: 'khong-phai-cua-studio', args: ['--giu', 'nguyên'] } } }, null, 2)}\n`,
};

/** Every file below `folder` that is one of a package, whatever it is called now: by its content alone. */
export function filesOf(folder, digests) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name))
    .filter((f) => { const d = sha256(readFileSync(f)); return d !== EMPTY && digests.has(d); }).map((f) => relative(folder, f).split(sep).join('/')).sort();
}

/** Whether the settings of `client` are as the person left them: Codex to the byte, Claude Desktop, which is written anew, in all that it says. */
export function asBefore(client, text) {
  return client === 'codex' ? text === SETTINGS.codex : JSON.stringify(JSON.parse(text)) === JSON.stringify(JSON.parse(SETTINGS.desktop));
}

/** How many entries of the app stand in `text`, and that the entry of somebody else is whole beside them. */
export function entriesIn(client, text) {
  if (client === 'codex') {
    if (!text.includes(SETTINGS.codex.trimEnd())) throw fault('CONFIG_CHANGED', 'config.toml: phần của chủ máy không còn như cũ');
    return [...text.matchAll(/^\[mcp_servers\."?(hardware-studio-[\w-]+)"?\]$/gm)].map((m) => m[1]).sort();
  }
  const [is, was] = [JSON.parse(text), JSON.parse(SETTINGS.desktop)];
  const { [OTHER]: theirs, ...ours } = is.mcpServers ?? {};
  if (JSON.stringify([theirs, is.globalShortcut]) !== JSON.stringify([was.mcpServers[OTHER], was.globalShortcut])) throw fault('CONFIG_CHANGED', 'claude_desktop_config.json: phần của chủ máy không còn như cũ');
  return Object.keys(ours).sort();
}

/** The search path of the person's own account as Windows keeps it. It is only read. */
function accountPath() {
  if (process.platform !== 'win32') return null;
  try {
    return execFileSync(join(process.env.SystemRoot, 'System32', 'reg.exe'), ['query', 'HKCU\\Environment', '/v', 'Path'], { encoding: 'latin1', windowsHide: true, stdio: ['ignore', 'pipe', 'ignore'] });
  } catch {
    return 'none';
  }
}

async function main() {
  const text = { type: 'string' };
  let given;
  try {
    given = parseArgs({ options: { package: text, 'package-sha256': text, 'old-package': text, temp: text, out: text } }).values;
    for (const k of ['package', 'old-package', 'temp', 'out']) if (!given[k]) throw new Error(`--${k} is needed`);
    if (!/^[0-9a-f]{64}$/.test(given['package-sha256'] ?? '')) throw new Error('--package-sha256 is the sum of the ZIP, 64 digits of 0-9 and a-f');
    if (existsSync(given.out)) throw new Error(`${given.out} is there already, and a result is never mixed with that of another run`);
  } catch (e) {
    console.error(`${e.message}\nnode life.mjs --package FOLDER --package-sha256 SHA256 --old-package FOLDER --temp FOLDER --out FILE.json`);
    return 2;
  }

  const trial = trialFolder(given.temp);
  const clean = redactor({ '<bộ cài>': resolve(given.package), '<bộ cài cũ>': resolve(given['old-package']), '<thử>': trial.root, '<tạm>': resolve(given.temp) });
  const c = new Checks('life', clean);
  const facts = {};
  let [kit, old, p, made, stop] = [null, null, null, null, null];
  const file = { codex: () => join(p.env.CODEX_HOME, 'config.toml'), desktop: () => join(p.env.APPDATA, 'Claude', 'claude_desktop_config.json') };
  const settings = (client) => readFileSync(file[client](), 'utf8');
  const shortcut = () => join(p.env.APPDATA, 'Microsoft', 'Windows', 'Start Menu', 'Programs', 'Hardware AI Studio.lnk');
  const state = () => JSON.parse(readFileSync(join(p.home, 'ca-nhan.json'), 'utf8'));
  const store = () => contents(p.store);
  /** Holds that no file of the store came, went or changed since `was`. */
  const untouched = (was) => {
    const d = changes(was, store());
    if (!same(d)) throw fault('DRAWINGS_CHANGED', `thêm ${d.added.length}, mất ${d.removed.length}, đổi ${d.changed.length}: ${[...d.removed, ...d.changed, ...d.added].slice(0, 4).join(', ')}`);
  };
  const need = () => { if (stop) throw new CannotRun(`bước trước không đạt: ${stop}`); };
  /** A step leans on the one before it, so the first that does not pass leaves the others untried. */
  const step = async (id, what, run) => { if (!(await c.check(id, what, async () => { need(); return run(); }))) stop ??= id; };

  /** Runs a job of the installer and holds it to the code it has to end with. */
  const job = async (from, code, ...args) => {
    const r = await p.job(from, ...args);
    if (r.code === 3 && code !== 3 && r.said.includes('client MCP khác đang mở')) throw new CannotRun('bộ cài thấy một cad3d-mcp khác đang chạy trên máy; đóng hẳn các trợ lý rồi chạy lại một mình');
    assert.equal(r.code, code, `${args.join(' ')}: ${reason(r.said)}`);
    return r.said;
  };
  /** Opens the installed CAD on the person's drawings, as an assistant does. */
  const cad = (name) => Wire.open(programs(p.current.root).mcp, ['--data-dir', p.store], { name, env: p.env, cwd: p.folder });
  /** The build that is installed is `k`, file by file, both assistants point into it, and the drawing is what it was. */
  const whole = async (k, name) => {
    assert.deepEqual([p.current.id, p.current.lab, p.current.cad], [k.told.id, k.told.lab, k.told.cad]);
    const { root } = p.current;
    const wrong = await changed(root, sumsOf(readFileSync(join(root, 'SHA256SUMS'), 'utf8')));
    if (wrong.length || sha256(readFileSync(join(root, 'SHA256SUMS'))) !== k.sums.get('ung-dung/SHA256SUMS')) throw fault('NOT_THE_PACKAGE', `đã cài nhưng khác: ${wrong.slice(0, 5).join(', ') || 'SHA256SUMS'}`);
    for (const client of ['codex', 'desktop']) {
      assert.equal(entriesIn(client, settings(client)).length, 2, client);
      assert.ok(settings(client).includes(k.told.id), `${client} does not name ${k.told.id}`);
    }
    const w = await cad(name);
    try {
      const is = await w.call('cad_open', { project: made.project });
      assert.deepEqual([is.version, is.contentHash], [made.version, made.contentHash]);
      assert.deepEqual((await w.call('cad_list_projects')).projects.map((x) => x.project), [made.project]);
    } finally {
      await w.close();
    }
    return { installed: p.current.id, files: sumsOf(readFileSync(join(root, 'SHA256SUMS'), 'utf8')).size, project: made.project, version: made.version, contentHash: made.contentHash };
  };

  try {
    [kit, old] = [await kitOf(given.package), await kitOf(given['old-package'])];
    assert.notEqual(kit.told.id, old.told.id, 'the package before this one is this one');
    const zip = `${kit.root}.zip`;
    if (existsSync(zip) && sha256(readFileSync(zip)) !== given['package-sha256']) throw fault('NOT_THE_PACKAGE', 'ZIP nằm cạnh thư mục không có mã băm đã nêu');
    Object.assign(facts, { package: { ...kit.told, zipSha256: given['package-sha256'] }, before: old.told });
    const path = accountPath();
    const all = new Set([...kit.sums.values(), ...old.sums.values()]);

    await step('U01', 'Cài bản trước vào hồ sơ mới, nối Codex và Claude Desktop: thêm đúng hai mục ở mỗi bên, mục của người khác còn nguyên', async () => {
      p = await Profile.make(old, trial.at('w'));
      for (const client of ['codex', 'desktop']) {
        mkdirSync(dirname(file[client]()), { recursive: true });
        writeFileSync(file[client](), SETTINGS[client]);
        await job(old, 0, 'connect', client, ...(client === 'codex' ? ['--dong-y'] : []));
      }
      const w = await cad('người vẽ');
      made = await w.call('cad_create_lightdock', { name: 'Bản vẽ phải còn sau khi gỡ' });
      await w.close();
      return { ...(await whole(old, 'mở lại')), entries: entriesIn('codex', settings('codex')) };
    });

    await step('U02', 'Cài gói này lên bản trước: không hỏi thì không đổi gì; đồng ý thì đúng từng tệp của gói, cùng dự án, hai trợ lý trỏ sang bản mới', async () => {
      const [was, config] = [store(), ['codex', 'desktop'].map(settings)];
      await job(kit, 3, 'install');
      untouched(was);
      assert.equal(p.current.id, old.told.id, 'the installer changes the version unasked');
      assert.deepEqual(['codex', 'desktop'].map(settings), config);
      await job(kit, 0, 'install', '--doi-ban');
      return whole(kit, 'sau nâng cấp');
    });

    await step('U03', 'Quay lại bản trước, rồi lại cài gói này: mỗi lần đúng từng tệp của bản đó, cùng dự án, cùng contentHash', async () => {
      await job(kit, 0, 'rollback');
      const back = await whole(old, 'sau khi quay lại');
      await job(kit, 0, 'install', '--doi-ban');
      return { back: back.installed, again: (await whole(kit, 'cài lại gói này')).installed };
    });

    await step('U04', 'Gỡ khi một trợ lý còn mở CAD: bị từ chối, chương trình và bản vẽ còn nguyên, trợ lý đang mở vẫn gọi được', async () => {
      const w = await cad('trợ lý còn mở');
      try {
        const was = store();
        const said = await job(kit, 3, 'uninstall');
        const { root } = p.current;
        assert.deepEqual(await changed(root, sumsOf(readFileSync(join(root, 'SHA256SUMS'), 'utf8'))), []);
        untouched(was);
        assert.equal((await w.call('cad_open', { project: made.project })).contentHash, made.contentHash);
        return { said: reason(said) };
      } finally {
        await w.close();
      }
    });

    await step('U05', 'Gỡ: không còn tệp nào của gói này hay của bản trước, không còn mục nào ở hai trợ lý; bản vẽ, mục và cài đặt của người khác còn nguyên', async () => {
      const was = store();
      // The check has to be able to see what it looks for: before the removal it is all there.
      const before = filesOf(p.folder, all).length;
      assert.ok(before > kit.told.files / 2, `only ${before} files of the packages were seen before the removal`);
      const said = await job(kit, 0, 'uninstall');
      const left = filesOf(p.folder, all);
      if (left.length) throw fault('PROGRAM_LEFT', `${left.length} tệp của gói còn lại sau khi gỡ: ${left.slice(0, 6).join(', ')}`);
      const { current, previous, clients } = state();
      assert.deepEqual([current ?? null, previous ?? null, Object.keys(clients ?? {})], [null, null, []]);
      for (const client of ['codex', 'desktop']) if (!asBefore(client, settings(client))) throw fault('CONFIG_CHANGED', `${client}: cấu hình không về như trước khi cài`);
      assert.ok(!existsSync(shortcut()) && !existsSync(join(p.home, 'bin')), 'the shortcut or the command of the plugins is still there');
      untouched(was);
      assert.ok(was.length > 0);
      return { programsBefore: before, programsLeft: 0, drawings: was.length, left: readdirSync(p.home).sort(), said: reason(said) };
    });

    await step('U06', 'Gỡ lần nữa: nói là không có gì để gỡ, và không đổi gì', async () => {
      const was = store();
      const said = await job(kit, 3, 'uninstall');
      untouched(was);
      return { said: reason(said) };
    });

    await step('U07', 'Cài lại gói này sau khi gỡ: thấy lại đúng bản vẽ cũ, và không tự nối vào trợ lý nào', async () => {
      await job(kit, 0, 'install');
      assert.equal(p.current.id, kit.told.id);
      for (const client of ['codex', 'desktop']) assert.ok(asBefore(client, settings(client)), client);
      const w = await cad('sau khi cài lại');
      const is = await w.call('cad_open', { project: made.project }).finally(() => w.close());
      assert.deepEqual([is.version, is.contentHash], [made.version, made.contentHash]);
      return { installed: p.current.id, contentHash: is.contentHash };
    });

    if (path === null) c.leave('U08', 'Path của tài khoản Windows không đổi sau trọn một vòng đời', 'NOT_RUN', 'chỉ có trên Windows');
    else await c.check('U08', 'Path của tài khoản Windows không đổi sau trọn một vòng đời', () => { assert.ok(accountPath() === path, 'the search path of the account changed'); });
  } catch (e) {
    await c.check('U00', 'Gói và hồ sơ thử dùng được', () => { throw e; });
  }
  const last = await tidied(trial);
  await c.check('U09', 'Không tiến trình nào của hồ sơ thử còn chạy, và dọn được thư mục của nó', () => { if (last.trouble) throw fault(last.trouble.code, last.trouble.why); return { left: last.left }; });
  // On another system than Windows the one that is left out there does not make the run a partial one.
  const unmet = c.list.filter((x) => x.status !== 'PASS' && !(x.id === 'U08' && process.platform !== 'win32'));
  const status = c.counts.FAIL ? 'FAIL' : unmet.length ? 'PARTIAL' : 'PASS';
  mkdirSync(dirname(resolve(given.out)), { recursive: true });
  writeFileSync(given.out, `${JSON.stringify({ schema: 'hsa.cad-proof-life/v1', ...c.report(clean(facts)), status, note: 'Đếm riêng, không cộng vào 408, 168 hay 82 ca. Bộ cài .exe không có trong phép này.' }, null, 2)}\n`);
  console.log(status);
  return exitCode(status);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = await main();
