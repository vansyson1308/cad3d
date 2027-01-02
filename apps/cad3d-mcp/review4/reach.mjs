// Which file a host comes to by what the plugin says, and what the host then has: the place of the command
// on a PATH that a person's machine may really have, the refusals of the command itself, the names and the
// words under which a client shows the tools, and what happens where Hardware Studio is connected twice.
//
//   node reach.mjs --setup FILE.json --out FOLDER
//
// It is called as `host.mjs` is. Everything that is spoiled here lies in the profile of the trial and is
// put back byte for byte. The PATH that is tried is that of the child processes; the one of the account is
// neither read nor changed. What stands in for a foreign program does nothing and ends at once.

import assert from 'node:assert/strict';
import { appendFileSync, chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, statSync, truncateSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, delimiter, dirname, join } from 'node:path';
import { parseArgs } from 'node:util';

import { CannotRun, Checks, NOT_RUN } from '../connect/checks.mjs';
import { trialName } from '../connect/draft.mjs';
import { finish } from '../connect/finish.mjs';
import { labIn } from '../connect/package.mjs';
import { fileOf, programs, trialFolder } from '../connect/place.mjs';
import { RIGHTS, canonical } from '../connect/rights.mjs';
import { changes, contents, same, sha256 } from '../connect/store.mjs';
import { Wire, stillRunning } from '../connect/wire.mjs';
import { leftOn } from '../review/left.mjs';
import { Profile } from '../review/profile.mjs';
import { NEEDS } from './cases.mjs';
import { cleaner } from './clean.mjs';
import { hostOpens, versionOf } from './cli.mjs';
import { ends } from './ends.mjs';
import { Front, givenBy, inside, message } from './front.mjs';
import { CLIENTS } from './hosts.mjs';
import { COMPANION, companionIn } from './launcher.mjs';
import { told } from './oracle.mjs';
import { imagesOf, lookedUp, plainly, signerOf, variable, wrongWith } from './resolve.mjs';
import { fault } from './trouble.mjs';

const { values: given } = parseArgs({ options: { setup: { type: 'string' }, out: { type: 'string' } } });
if (!given.setup || !given.out) {
  console.error('node reach.mjs --setup FILE.json --out FOLDER');
  process.exit(2);
}
const setup = JSON.parse(readFileSync(given.setup, 'utf8'));
const windows = process.platform === 'win32';
const STATUS = 'studio_connection_status';
const COMMAND = `${COMPANION.name}${windows ? '.exe' : ''}`;

async function reaches() {
  const trial = trialFolder(setup.temp);
  const p = programs(setup.app);
  const clean = cleaner({ '<thử>': trial.root, '<hồ sơ thử>': setup.profile, '<ứng dụng đã cài>': setup.app, '<bộ cài>': setup.kit.root, '<tạm>': setup.temp, ...(setup.plugin && { '<plugin>': setup.plugin.folder }) });
  const facts = {};
  const c = new Checks('reach', clean, async () => {
    for (const w of stillRunning()) await w.kill();
  });
  const form = setup.launches[0].form;
  const isPlugin = Boolean(setup.plugin);
  const isCompanion = form === 'companion';
  const kit = { ...setup.kitFull, sums: new Map(setup.kitFull.sums) };
  const [launch] = setup.launches;
  const bin = join(setup.home, 'bin');
  const base = { ...givenBy(setup.env), ...setup.hostEnv };
  const pathKey = Object.keys(base).find((k) => k.toUpperCase() === 'PATH') ?? 'PATH';
  const withPath = (...folders) => ({ ...base, [pathKey]: folders.join(delimiter) });
  const system = variable(base, 'PATH').split(delimiter).filter((f) => f && f !== bin);
  const found = (env, cwd = setup.stands) => lookedUp(launch.command, { env, cwd });
  const open = (name, options = {}, more = {}) => Front.open({ ...setup, ...more }, name, options);
  const down = async (...all) => {
    for (const f of all) if (f && !f.ended) await f.close();
  };
  const secrets = [setup.profile, setup.home, setup.app, setup.store, setup.kit.root, homedir()];
  const untouched = async (job) => {
    const before = contents(setup.home);
    const r = await job();
    const d = changes(before, contents(setup.home));
    assert.ok(same(d), `something was written: ${JSON.stringify(d).slice(0, 600)}`);
    return r;
  };
  /** `job` while the files `[path, how to spoil it, how to mend it]` are spoiled. They are whole again whatever it does. */
  const spoiled = async (path, job, how = 'thêm') => {
    const [size, aside] = [statSync(path).size, `${path}.cat-di`];
    if (how === 'thêm') appendFileSync(path, '\n');
    else renameSync(path, aside);
    try {
      return await job();
    } finally {
      if (how === 'thêm') truncateSync(path, size);
      else renameSync(aside, path);
    }
  };
  const written = async (path, text, job) => {
    const was = readFileSync(path);
    writeFileSync(path, text);
    try {
      return await job();
    } finally {
      writeFileSync(path, was);
    }
  };
  const holds = () => companionIn(setup.home, kit);
  /** A folder with a program of the same name in it that does nothing. */
  const dummy = (name, file = COMMAND) => {
    const folder = trial.at(name);
    mkdirSync(folder, { recursive: true });
    const at = join(folder, file);
    if (file.endsWith('.exe')) copyFileSync(join(process.env.SystemRoot, 'System32', 'where.exe'), at);
    else writeFileSync(at, windows ? '@exit /b 97\r\n' : '#!/bin/sh\nexit 97\n');
    if (!windows) chmodSync(at, 0o755);
    return folder;
  };
  const only = (id, need, what, run) => (setup.has.includes(need) ? c.check(id, what, run) : c.leave(id, what, NOT_RUN, `cần ${NEEDS[need]}`));
  const profile = Object.assign(new Profile(), { kit, home: setup.home, env: setup.env, folder: setup.profile });
  /** Has the installer connect `client` in the profile of the trial, does `job`, and takes it out again. */
  const connected = async (client, job, env = profile.env) => {
    const as = Object.assign(new Profile(), { ...profile, env });
    const ask = client === 'codex' ? ['--dong-y'] : [];
    if (client === 'desktop') {
      const file = join(profile.env.APPDATA, 'Claude', 'claude_desktop_config.json');
      mkdirSync(dirname(file), { recursive: true });
      if (!existsSync(file)) writeFileSync(file, '{}\n');
    }
    const r = await as.job(kit, 'connect', client, ...ask);
    if (r.code !== 0) throw fault('NOT_INSTALLED', `connect ${client}: ${r.said.trim().split('\n').slice(-4).join('\n')}`);
    try {
      return await job();
    } finally {
      const out = await as.job(kit, 'disconnect', client);
      if (out.code !== 0) throw fault('NOT_CLEANED', `disconnect ${client}: ${out.said.trim().split('\n').slice(-4).join('\n')}`);
    }
  };

  try {
    await only('R01', 'companion', 'Tên lệnh trần của manifest, tìm trên PATH mà host đưa: mọi cách tìm đều ra đúng một tệp, và tệp đó đúng từng byte là lệnh trong gói', async () => {
      const at = found(base);
      if (!at.one) throw fault(at.agreed ? 'NOT_FOUND_ON_PATH' : 'WRONG_TARGET', JSON.stringify(at.ways));
      const t = holds();
      if (t.faults.length) throw fault('COMPANION_NOT_RIGHT', t.faults.map((f) => f.say).join('\n'));
      if (plainly(at.one) !== t.real) throw fault('WRONG_TARGET', `${at.one}, không phải ${t.file}`);
      // Node comes signed by its makers, so it shows in this very run that signatures can be read here.
      const [signer, node] = [signerOf(at.one), signerOf(t.node)];
      facts.target = { declared: launch.command, resolved: at.one, full: plainly(at.one), expected: t.real, ...fileOf(at.one), expectedSha256: t.carried.sha256, expectedBy: t.carried.toldBy, ways: Object.keys(at.ways), build: t.build, receipt: t.receipt, signer: signer ?? 'hệ điều hành này không có chữ ký kèm tệp', nodeSigner: node, packageSays: { signed: t.carried.signed, publisher: t.carried.publisher, node: t.carried.nodeSigned } };
      assert.equal(facts.target.sha256, t.carried.sha256);
      for (const [what, is, told] of [['Node đi kèm lệnh', node, { signed: t.carried.nodeSigned, publisher: node?.subject ?? null }], ['lệnh', signer, t.carried]]) {
        const wrong = wrongWith(is, told);
        if (wrong === 'NOT_READ') throw new CannotRun(`máy này không cho đọc chữ ký của ${what}`);
        if (wrong) throw fault(wrong, `${what}: Windows đọc được ${is.state}, ${is.subject}; gói nói ${told.signed}, ${told.publisher}`);
      }
      return facts.target;
    });

    await only('R02', 'companion', 'Tiến trình thật sự chạy sau khi gọi tên trần: lệnh trong gói, rồi Node và tệp máy chủ của chính bộ công cụ đó, không gì khác', async () => {
      const f = await open('xem tiến trình');
      await f.tools();
      const all = imagesOf(f.lines[0].w.pid);
      await down(f);
      if (!all) throw new CannotRun('máy này không cho xem tệp của một tiến trình');
      const t = holds();
      const right = new Map([[t.file, 'lệnh'], [t.node, 'Node của bộ công cụ'], [join(setup.app, 'app', 'node', basename(t.node)), 'Node của ứng dụng'], [p.mcp, 'cad3d-mcp']].map(([k, v]) => [plainly(k), v]));
      const own = all.filter((x) => !x.system);
      const odd = own.filter((x) => !x.file || !right.has(plainly(x.file)));
      if (odd.length) throw fault('WRONG_TARGET', odd.map((x) => `${x.file}: ${x.line}`).join('\n'));
      const opener = own.find((x) => plainly(x.file) === plainly(t.node));
      assert.ok(opener?.line.includes(t.script), 'Node was not started on the script of the package');
      return { started: own.map((x) => right.get(plainly(x.file))), script: t.script, addedByWindows: all.length - own.length ? `${all.length - own.length} conhost.exe của chính hệ điều hành, không mang lệnh nào và không mở gì` : null };
    });

    await only('R03', 'companion', 'Một chương trình trùng tên đứng trước trong PATH: bộ kiểm nhận ra trước khi chạy, và cho thấy host sẽ mở nhầm nó; đứng sau thì không sao', async () => {
      const folder = dummy('Trùng tên, đứng trước');
      const first = withPath(folder, bin, ...system);
      const at = found(first);
      assert.equal(plainly(at.one), plainly(join(folder, COMMAND)));
      assert.notEqual(plainly(at.one), holds().real);
      const r = await untouched(() => ends(launch.command, launch.args, { env: first, cwd: setup.stands }));
      assert.ok(r.code !== 0 && !r.out.includes('jsonrpc'), JSON.stringify(r));
      const after = found(withPath(bin, folder, ...system));
      assert.equal(plainly(after.one), holds().real);
      const told = { opened: 'chương trình trùng tên', code: r.code, behindIsHarmless: true };
      if (windows) {
        // A `.cmd` of that name is passed over by one way of looking and taken by another.
        const batch = found(withPath(dummy('Trùng tên, tệp cmd', `${COMPANION.name}.cmd`), bin, ...system));
        assert.equal(batch.agreed, false);
        told.cmdInFront = Object.fromEntries(Object.entries(batch.ways).map(([k, l]) => [k, l[0]]));
      }
      facts.nameTakenByAnother = 'Lệnh trần mở tệp đầu tiên trong PATH. Chương trình khác trùng tên đứng trước thì host mở nó, và plugin không biết.';
      return told;
    });

    await only('R04', 'companion', 'Host mở từ trước khi PATH có thư mục của lệnh: không tìm thấy, là lỗi cấu hình và nói được cách sửa, không ghi gì', async () => {
      const env = withPath(...system);
      const at = found(env);
      assert.deepEqual([at.agreed, at.one], [true, null]);
      const r = await untouched(() => ends(launch.command, launch.args, { env, cwd: setup.stands }));
      assert.equal(r.error, 'ENOENT');
      return { kind: 'CONFIG', code: r.error, todo: 'chạy Cai-dat.cmd plugin on, rồi đóng hẳn và mở lại trợ lý' };
    });

    await only('R05', 'companion', 'Thư mục có dấu tiếng Việt và khoảng trắng, ở hồ sơ, ở PATH và ở chỗ host đứng: mở được', async () => {
      for (const f of [bin, setup.store]) assert.ok(/[^\x00-\x7f]/.test(f) && f.includes(' '), 'the profile of the trial has no such name');
      const folder = trial.at("Chỗ đứng 'của host' & ký tự lạ");
      mkdirSync(folder, { recursive: true });
      const f = await open('đứng chỗ lạ', { env: withPath(trial.at('Thư mục không có'), bin, ...system) }, { stands: folder });
      const s = await f.call(STATUS);
      const { workspace } = await f.call('cad_capabilities');
      await down(f);
      assert.equal(s.status, 'ready');
      return { status: s.status, store: workspace.id };
    });

    await only('R06', 'companion', 'Lệnh không còn ở chỗ cài: không có gì chạy thay, và biết là thiếu tệp', () =>
      spoiled(holds().file, async () => {
        const t = holds();
        assert.ok(t.faults.some((f) => f.kind === 'CONFIG'));
        assert.equal(found(base).one, null);
        const r = await ends(launch.command, launch.args, { env: base, cwd: setup.stands });
        assert.equal(r.error, 'ENOENT');
        return { code: r.error, kind: t.faults[0].kind, say: t.faults[0].say };
      }, 'dời'));

    await only('R07', 'companion', 'Một byte thừa ở lệnh, ở Node hoặc ở tệp máy chủ: bộ kiểm nêu đúng tệp và không cho chạy', async () => {
      const t = holds();
      const said = {};
      for (const [what, path] of [['lệnh', t.file], ['Node', t.node], ['tệp máy chủ', t.script]]) said[what] = await spoiled(path, () => holds().faults.map((f) => f.say));
      for (const [what, l] of Object.entries(said)) assert.ok(l.some((x) => x.includes('khác từng byte')), `${what}: ${l.join('; ')}`);
      assert.deepEqual(holds().faults, []);
      return Object.fromEntries(Object.entries(said).map(([k, l]) => [k, l[0]]));
    });

    const refusesToRun = async (what, code = 3) => {
      const r = await ends(launch.command, launch.args, { env: base, cwd: setup.stands });
      if (r.code !== code || r.out) throw fault('COMPANION_NOT_RIGHT', `${what}: lệnh vẫn chạy hoặc dừng kiểu khác, mã ${r.code}, stdout ${r.out.length} chữ`);
      assert.ok(r.err.trim().length > 20, `${what}: it does not say why`);
      const at = told(r.err, secrets);
      if (at.length) throw fault('STILL_TELLS', `${what}: lời báo trên stderr còn thư mục của máy`);
      return r.err.trim().split(/\r?\n/)[0];
    };
    await only('R08', 'companion', 'Lệnh tự từ chối khi Node hoặc tệp máy chủ khác biên nhận: mã 3, không mở gì, lời báo không nêu thư mục', async () => {
      const t = holds();
      const says = {};
      for (const [what, path] of [['Node', t.node], ['tệp máy chủ', t.script]]) says[what] = await spoiled(path, () => refusesToRun(what));
      return says;
    });

    await only('R09', 'companion', 'Tham số lạ: mã 2, không mở gì, không ghi gì', async () => {
      const [word] = [launch.args[1]];
      const odd = [['--from'], ['--from', 'chatgpt'], ['--from', word, '--port', '1'], ['--from', `${word} `], ['--from', '../..'], ['--data-dir', setup.store], ['-e', '1'], ['cad'], ['--from', word, '--from', word], ['']];
      const codes = await untouched(async () => {
        const all = [];
        for (const args of odd) all.push(await ends(launch.command, args, { env: base, cwd: setup.stands }));
        return all;
      });
      const wrong = codes.map((r, k) => [odd[k], r]).filter(([, r]) => r.code !== 2 || r.out);
      if (wrong.length) throw fault('COMPANION_NOT_RIGHT', wrong.map(([a, r]) => `${JSON.stringify(a)}: mã ${r.code}`).join('\n'));
      return { tried: odd.length, code: 2 };
    });

    await only('R10', 'companion', 'Máy không có Node nào trong PATH, và biến của Node bị ai đó đặt sẵn: vẫn mở đủ, bằng Node của bản cài, không nạp mã lạ', async () => {
      const mark = trial.at('ma-la-da-chay.txt');
      const strange = trial.at('ma-la.cjs');
      writeFileSync(strange, `require('node:fs').appendFileSync(${JSON.stringify(mark)}, 'x');\n`);
      const env = { ...withPath(bin, ...(windows ? [join(process.env.SystemRoot, 'System32')] : [])), NODE_OPTIONS: `--require "${strange.replaceAll('\\', '\\\\')}"`, NODE_PATH: dirname(strange) };
      assert.equal(lookedUp('node', { env, cwd: setup.stands }).one, null, 'there is a Node on that PATH');
      const f = await open('không có Node', { env });
      const n = (await f.tools()).length;
      const s = await f.call(STATUS);
      await down(f);
      assert.equal(s.status, 'ready');
      assert.ok(!existsSync(mark), 'NODE_OPTIONS of the surroundings has brought code into Node');
      return { tools: n, node: 'của bản cài' };
    });

    await only('R11', 'companion', 'Cập nhật dở dang: lệnh trỏ sang bản khác, hoặc biên nhận mất hay của bản khác: mã 3, không mở gì', async () => {
      const says = {};
      const [name, receipt] = [join(bin, 'ban.txt'), join(bin, 'bien-nhan.txt')];
      says['ban.txt nêu bản không có'] = await written(name, '0.0.0-khong-co\n', () => refusesToRun('ban.txt nêu bản không có'));
      says['ban.txt nêu đường dẫn'] = await written(name, '../../khac\n', () => refusesToRun('ban.txt nêu đường dẫn'));
      if (!existsSync(receipt)) throw fault('COMPANION_NOT_RIGHT', 'bản này không có biên nhận để lệnh so trước khi chạy');
      says['biên nhận mất'] = await spoiled(receipt, () => refusesToRun('biên nhận mất'), 'dời');
      const lines = readFileSync(receipt, 'utf8').split('\n');
      says['biên nhận của bản khác'] = await written(receipt, ['0.0.0-khac', ...lines.slice(1)].join('\n'), () => refusesToRun('biên nhận của bản khác'));
      says['biên nhận thiếu tệp máy chủ'] = await written(receipt, lines.filter((l) => !l.endsWith(COMPANION.script)).join('\n'), () => refusesToRun('biên nhận thiếu tệp máy chủ'));
      return says;
    });

    await only('R12', 'companion', 'Bộ công cụ thiếu Node hoặc thiếu tệp máy chủ: mã 3 kèm lời bảo cài lại', async () => {
      const t = holds();
      const says = {};
      for (const [what, path] of [['thiếu Node', t.node], ['thiếu tệp máy chủ', t.script]]) says[what] = await spoiled(path, () => refusesToRun(what), 'dời');
      return says;
    });

    await only('R13', 'relay', 'Đường nối thẳng: relay chỉ nhận đúng hai dạng; mọi tham số khác bị từ chối với mã 2, kể cả chương trình khác', async () => {
      const [node, script] = [launch.command, launch.args[0]];
      const odd = [[], ['cad'], ['cad', '--data-dir'], ['cad', '--data-dir', setup.store, '--read-only'], ['cad', '--data-dir', setup.store, '--cad', process.execPath], ['lab', 'x'], ['sh', '-c', 'exit 0'], ['cad', '--port', '1'], [setup.store]];
      const all = await untouched(async () => {
        const all = [];
        for (const args of odd) all.push(await ends(node, [script, ...args], { env: base, cwd: setup.stands }));
        return all;
      });
      const wrong = all.map((r, k) => [odd[k], r]).filter(([, r]) => r.code !== 2 || r.out);
      if (wrong.length) throw fault('LAUNCHER_NOT_APPROVED', wrong.map(([a, r]) => `${JSON.stringify(a)}: mã ${r.code}`).join('\n'));
      return { tried: odd.length, code: 2 };
    });

    // What the client has in the end: the tools, under its own names, with the words and the hints.
    let list = null;
    const tools = async () => {
      if (list) return list;
      const f = await open('danh sách');
      try {
        return (list = await f.tools());
      } finally {
        await down(f);
      }
    };
    const FULL = { cad: Object.keys(RIGHTS).length, lab: 13, own: isPlugin ? 1 : 0 };
    const sideOf = (n) => (n.startsWith('cad_') ? 'cad' : n.startsWith('lab_') ? 'lab' : 'own');
    const counted = (all) => ({ cad: 0, lab: 0, own: 0, ...Object.fromEntries(Object.entries(Object.groupBy(all, (t) => sideOf(t.name))).map(([k, l]) => [k, l.length])) });
    await c.check('T01', isPlugin ? 'Ở lớp client nhận: 25 công cụ CAD, 13 của Mạch Lab và 1 của lớp giữa, công cụ nào cũng có tiêu đề và lời khai quyền, quyền đúng như máy chủ gốc khai' : 'Hai mục nối thẳng: 25 công cụ CAD và 13 của Mạch Lab, lời khai quyền đúng như máy chủ gốc khai', async () => {
      const all = await tools();
      const n = counted(all);
      assert.deepEqual(n, FULL, `a full way in has ${JSON.stringify(FULL)}`);
      const native = [];
      for (const [command, args] of [[p.mcp, ['--data-dir', setup.store]], [join(setup.app, 'app', 'node', windows ? 'node.exe' : 'node'), [labIn(setup.app)]]]) {
        const w = await Wire.open(command, args, { name: 'nối thẳng' });
        native.push(...(await w.tools()).tools);
        await w.close();
      }
      const hints = (a = {}) => canonical(Object.fromEntries(Object.entries(a).filter(([k]) => k !== 'title')));
      const wrong = [];
      const rows = {};
      for (const t of all) {
        const [title, other] = [t.title ?? t.annotations?.title, t.annotations?.title];
        const a = t.annotations ?? {};
        const side = (rows[sideOf(t.name)] ??= { count: 0, titled: 0, read: 0, write: 0, destroys: 0, hintsSha256: [] });
        side.count += 1;
        side.titled += Boolean(title);
        side[a.readOnlyHint ? 'read' : 'write'] += 1;
        side.destroys += a.destructiveHint === true;
        side.hintsSha256.push(`${t.name}${hints(a)}`);
        // Mạch Lab's own server gives no title, and the entries of the installer hand on what it says.
        if (!title && (isPlugin || sideOf(t.name) === 'cad')) wrong.push(`${t.name}: không có tiêu đề`);
        if (t.title && other && t.title !== other) wrong.push(`${t.name}: hai tiêu đề khác nhau`);
        if (typeof a.readOnlyHint !== 'boolean' || (a.readOnlyHint === false && typeof a.destructiveHint !== 'boolean')) wrong.push(`${t.name}: không khai đủ quyền`);
        const from = native.find((x) => x.name === t.name);
        if (from && hints(from.annotations) !== hints(a)) wrong.push(`${t.name}: lời khai quyền khác máy chủ gốc`);
      }
      for (const r of Object.values(rows)) r.hintsSha256 = sha256(r.hintsSha256.sort().join('\n'));
      facts.effective = rows;
      if (wrong.length) throw fault('ADAPTER_DIFFERS', wrong.join('\n'));
      return rows;
    });
    await c.check('T02', 'Tên mà từng client đặt cho công cụ: không trùng, không quá 64 ký tự, nên không cái nào bị client bỏ', async () => {
      const all = (await tools()).map((t) => t.name);
      const mine = CLIENTS.filter((x) => x.host === setup.host || (setup.host === 'stdio' && x.id === 'claude-code-direct'));
      const rows = {};
      const wrong = [];
      const owner = new Map();
      if (!isPlugin) for (const l of setup.launches) for (const t of all) if (sideOf(t) === (l.launcher === 'installed-lab' ? 'lab' : 'cad')) owner.set(t, l.key);
      for (const x of mine) {
        if (!x.names) {
          rows[x.id] = 'tài liệu của client không nói cách đặt tên; chỉ kiểm tên gốc';
          continue;
        }
        const names = all.map((t) => x.names(setup.plugin?.name, owner.get(t) ?? setup.plugin?.server, t));
        const longest = names.reduce((a, b) => (b.length > a.length ? b : a));
        if (new Set(names).size !== names.length) wrong.push(`${x.id}: tên trùng nhau`);
        for (const n of names.filter((n) => n.length > 64 || !/^[A-Za-z0-9_-]+$/.test(n))) wrong.push(`${x.id}: ${n} dài ${n.length}`);
        rows[x.id] = { names: names.length, longest: longest.length, name: longest };
      }
      if (new Set(all).size !== all.length || all.some((n) => n.length > 64)) wrong.push('tên gốc trùng hoặc quá dài');
      facts.names = rows;
      if (wrong.length) throw fault('NAME_TOO_LONG', wrong.join('\n'));
      return rows;
    });

    const cliEnv = setup.env;
    const place = () => {
      const at = trial.at('Thư mục dự án của Claude Code');
      mkdirSync(at, { recursive: true });
      return at;
    };
    const REAL = 'Chính chương trình claude, không đăng nhập, mở plugin này: tự tìm ra tên lệnh trần, nối được, và đặt đúng tên cho đủ công cụ';
    if (setup.host !== 'claude-plugin') c.leave('C01', REAL, NOT_RUN, 'ca này chỉ có cho plugin của Claude Code');
    else await only('C01', 'cli', REAL, async () => {
      const version = await versionOf(setup.claude, cliEnv);
      const r = await hostOpens(setup.claude, { folder: setup.plugin.folder, env: cliEnv, cwd: place() });
      const name = `plugin:${setup.plugin.name}:${setup.plugin.server}`;
      facts.realClient = { program: 'claude', version, loggedIn: r.account !== null && r.account !== 'none', servers: r.servers, tools: r.tools.length };
      assert.equal(facts.realClient.loggedIn, false, 'the program found an account, and this trial wants none');
      assert.deepEqual(r.servers, [{ name, status: 'connected' }]);
      const want = (await tools()).map((t) => CLIENTS.find((x) => x.id === 'claude-code-plugin').names(setup.plugin.name, setup.plugin.server, t.name));
      assert.deepEqual([...r.tools].sort(), want.sort());
      return facts.realClient;
    });

    /** What one opened way in has: how many tools, and what its status tool says. */
    const state = async (f) => {
      const names = (await f.tools()).map((t) => t.name);
      const s = names.includes(STATUS) ? inside(await message(f.lines[0].w, STATUS)) : null;
      return { tools: names.length, status: s?.status ?? null, say: s?.say ?? null, names };
    };
    const [ONE, WHOLE] = [[1, 'already-connected'], [FULL.cad + FULL.lab + FULL.own, 'ready']];
    const TWICE = 'Chính trợ lý này đã được bộ cài nối thẳng: đường vào này đứng yên với đúng 1 công cụ trạng thái và nói vì sao; gỡ mục nối thẳng thì lại đủ';
    await (!isPlugin ? only('X16', 'plugin', TWICE) : only('X16', 'twin', TWICE, async () => {
      const client = { mcpb: 'desktop', 'codex-plugin': 'codex', 'claude-plugin': 'claude' }[setup.host];
      const env = client === 'claude' ? { ...profile.env, [pathKey]: [profile.env[pathKey], dirname(setup.claude)].join(delimiter) } : profile.env;
      const seen = await connected(client, async () => {
        const f = await open('nối hai lần', { env: { ...base, ...(client === 'desktop' && { APPDATA: profile.env.APPDATA }) } });
        const s = await state(f);
        await down(f);
        assert.deepEqual([s.tools, s.status], ONE, JSON.stringify({ ...s, names: undefined }));
        if (client !== 'claude') return { harness: { tools: s.tools, status: s.status, say: s.say } };
        // The program itself then has the two entries of the installer, and one tool from the plugin.
        const r = await hostOpens(setup.claude, { folder: setup.plugin.folder, env: cliEnv, cwd: place() });
        const per = Object.fromEntries(r.servers.map((x) => [x.name, { status: x.status, tools: r.tools.filter((t) => t.startsWith(`mcp__${x.name.replaceAll(':', '_')}__`)).length }]));
        assert.deepEqual(Object.values(per).map((x) => x.tools).sort((a, b) => a - b), [1, FULL.lab, FULL.cad], JSON.stringify(per));
        return { harness: { tools: s.tools, status: s.status, say: s.say }, realClient: per };
      }, env);
      const f = await open('gỡ rồi');
      const s = await state(f);
      await down(f);
      assert.deepEqual([s.tools, s.status], WHOLE, 'it does not come back once the entries are gone');
      return { ...seen, afterwards: { tools: s.tools, status: s.status } };
    }));

    await only('X17', 'neighbour', 'Claude Chat đã được bộ cài nối thẳng và đang mở: plugin ở host này vẫn có đủ 39 công cụ, gọi được cả hai bên, và cùng một dự án', () =>
      connected('desktop', async () => {
        const [chat, f] = [await Front.open({ ...setup, launches: setup.desktop }, 'claude-ai'), await open(setup.host)];
        const [there, s] = [await state(chat), await state(f)];
        assert.deepEqual([there.tools, s.tools, s.status], [FULL.cad + FULL.lab, ...WHOLE], JSON.stringify({ ...s, names: undefined }));
        const made = await f.call('cad_create_lightdock', { name: `Đèn từ plugin ${setup.host} ${trialName()}` });
        const same = await chat.call('cad_open', { project: made.project });
        assert.deepEqual([same.version, same.contentHash], [made.version, made.contentHash]);
        const { presets } = await f.call('lab_list_presets', {});
        assert.ok(presets.length);
        await down(f, chat);
        return { claudeChat: there.tools, plugin: { tools: s.tools, status: s.status }, project: 'cùng mã, phiên bản và contentHash ở cả hai' };
      }));

    await only('X18', 'plugin', 'Cùng một trợ lý có cả tiện ích .mcpb lẫn plugin: chỉ một đường có đủ công cụ, đường kia nói vì sao; hai trợ lý khác tên thì ai cũng đủ', async () => {
      const file = join(bin, COMMAND);
      if (!existsSync(file)) throw new CannotRun('bản cài này không có lệnh hardware-ai-studio-mcp, nên không có đường thứ hai để thử');
      const other = [{ ...launch, form: 'companion', command: file, args: isCompanion ? [] : ['--from', 'claude'], cwd: null, env: {} }];
      const f = await open('cùng một trợ lý');
      const g = await open('cùng một trợ lý', {}, { launches: other });
      const h = await open('trợ lý khác', {}, { launches: other });
      const [a, b, d] = [await state(f), await state(g), await state(h)];
      await down(f, g, h);
      assert.deepEqual([[a.tools, a.status], [b.tools, b.status], [d.tools, d.status]], [WHOLE, [1, 'other-route-open'], WHOLE]);
      return { first: a.tools, second: b.tools, says: b.say, otherAssistant: d.tools };
    });

    await only('V03', 'plugin', 'Công cụ tình trạng: lúc sẵn sàng và lúc một tệp của ứng dụng bị sửa, lời nói rõ phải làm gì mà không nêu thư mục nào', async () => {
      const f = await open('tình trạng');
      const list = await f.tools();
      assert.ok(list.some((t) => t.name === STATUS));
      const ready = await message(f.lines[0].w, STATUS);
      await down(f);
      const tells = told(ready, secrets).map((x) => `sẵn sàng ${x.at}`);
      const blocked = await spoiled(join(setup.app, 'app', 'lab', 'apps', 'machlab', 'mcp', 'server.mjs'), async () => {
        const g = await open('ứng dụng bị sửa');
        const names = (await g.tools()).map((t) => t.name);
        const m = await message(g.lines[0].w, STATUS);
        await down(g);
        assert.deepEqual([inside(m).status, names], ['blocked', [STATUS]]);
        return m;
      });
      tells.push(...told(blocked, secrets).map((x) => `bị sửa ${x.at}`));
      assert.ok(inside(blocked).say?.length > 20, 'it does not say what to do');
      facts.status = { ready: Object.keys(inside(ready)).sort(), blockedSays: inside(blocked).say };
      if (tells.length) throw fault('STILL_TELLS', tells.join('\n'));
      return { ready: inside(ready).status, blocked: inside(blocked).status };
    });

    await c.check('R14', 'Sau tất cả: các tệp đã làm hỏng để thử trở lại đúng từng byte, không còn tiến trình nào', async () => {
      for (const w of stillRunning()) await w.close();
      if (isCompanion) assert.deepEqual(holds().faults, []);
      const left = await leftOn(setup.mark);
      if (left) throw fault('ORPHAN', `${left} vẫn chạy trên thư mục thử`);
      trial.remove();
      return { left: left ?? 'máy này không cho xem dòng lệnh; các tiến trình phép kiểm tự mở đều đã dừng' };
    });
  } finally {
    for (const w of stillRunning()) await w.kill();
    try {
      trial.remove();
    } catch {
      // R14 has told of it.
    }
  }
  return c.report({ facts, host: setup.host, standIn: setup.standIn });
}

mkdirSync(given.out, { recursive: true });
finish('reach', await reaches(), given.out, [setup.temp, setup.profile, setup.kit.root]);
