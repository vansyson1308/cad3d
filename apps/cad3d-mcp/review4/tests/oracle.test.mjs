// The oracle against answers that were put down by hand, and then against every way of being wrong that the
// agreement names. Each fault is put into an answer that is right, and has to be found, in its own place.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { CASES, FILE, NOTES } from '../agent-view/example/cases.mjs';
import { CONTRACT, addresses, expected, expectedNote, judge, placed, told } from '../oracle.mjs';
import { leaves, spanAt, spansOf } from '../spans.mjs';

const of = (id) => CASES.find((c) => c.id === id);
const codes = (faults) => [...new Set(faults.map((f) => f.code))].sort();
const check = (c, got) => judge({ tool: c.tool, raw: c.raw, got, places: c.places });
/** The right answer of a case with one thing done to it. */
const spoiled = (c, how) => {
  const m = structuredClone(c.expected);
  how(m);
  return check(c, m);
};
/** Swaps words in the text and in what stands beside it, as a layer that reads and writes both would. */
const swapped = (a, b) => (m) => {
  for (const x of m.result.content) if (x.text) x.text = x.text.replace(a, b);
  if (m.result.structuredContent) m.result.structuredContent = JSON.parse(m.result.content[0].text);
};

test('the example file is what the cases say', () => {
  assert.equal(readFileSync(new URL('../agent-view/example/raw-expected.json', import.meta.url), 'utf8'), `${JSON.stringify(FILE, null, 1)}\n`);
  assert.equal(new Set(CASES.map((c) => c.id)).size, CASES.length);
});

for (const c of CASES)
  test(`${c.id}: ${c.what}`, () => {
    assert.deepEqual(expected({ tool: c.tool, raw: c.raw, places: c.places }), c.expected);
    assert.deepEqual(check(c, c.expected), []);
    // The home of the account is nowhere in it but where a person has typed it.
    const words = Object.values(c.places).flat();
    assert.deepEqual(told(c.expected, words, c.typed), []);
    assert.deepEqual(addresses(c.expected), []);
    if (JSON.stringify(c.raw) !== JSON.stringify(c.expected)) assert.ok(told(c.raw, words, c.typed).length || c.id === 'E16');
  });

for (const c of NOTES) test(`${c.id}: ${c.what}`, () => assert.deepEqual(expectedNote(c), c.expected));

test('every row of the table is met by an example', () => {
  const met = new Set();
  for (const row of CONTRACT.rows) for (const c of [...CASES, ...NOTES]) {
    const less = { ...CONTRACT, rows: CONTRACT.rows.filter((r) => r !== row) };
    const all = CONTRACT.rows;
    CONTRACT.rows = less.rows;
    const now = c.raw.method ? expectedNote(c) : expected(c);
    CONTRACT.rows = all;
    if (JSON.stringify(now) !== JSON.stringify(c.expected)) met.add(row.id);
  }
  assert.deepEqual(CONTRACT.rows.map((r) => r.id).filter((id) => !met.has(id)), []);
});

test('advice is changed only where it speaks of the folder that is a label here', () => {
  const c = of('E18');
  assert.ok(check(c, structuredClone(c.raw)).some((f) => f.at.endsWith('/error/recovery')));
  // Any other advice under the same code stays, and to put the fixed text there is too much.
  const plain = of('E08');
  const over = structuredClone(plain.expected);
  over.result.content[0].text = over.result.content[0].text.replace('cad_list_projects lists them.', CONTRACT.texts.otherStore);
  assert.deepEqual(codes(check(plain, over)), ['OVER_MASKED']);
});

test('too little is hidden: one path of five is left, in the text or beside it', () => {
  const c = of('E01');
  for (const [pointer, value] of [['workspace/folder', c.places.workspace[0]], ['dataFolder', c.places.workspace[0]], ['exportsFolder', c.places.exports[0]], ['workbench/app', c.raw.result.structuredContent.workbench.app], ['workbench/startCommand', c.raw.result.structuredContent.workbench.startCommand]]) {
    const put = (o) => {
      const keys = pointer.split('/');
      keys.slice(0, -1).reduce((x, k) => x[k], o)[keys.at(-1)] = value;
      return o;
    };
    assert.deepEqual(codes(spoiled(c, (m) => put(m.result.structuredContent))), ['PATH_LEFT'], pointer);
    const text = spoiled(c, (m) => {
      const s = spanAt(spansOf(m.result.content[0].text), `/${pointer}`);
      m.result.content[0].text = m.result.content[0].text.slice(0, s.from) + JSON.stringify(value) + m.result.content[0].text.slice(s.to);
    });
    assert.deepEqual([codes(text), text[0].at], [['PATH_LEFT'], `/result/content/0/text/${pointer}`]);
  }
  assert.ok(codes(check(c, c.raw)).includes('PATH_LEFT'));
});

test('a path that is only written in another way is still a path', () => {
  const c = of('E13');
  for (const s of [c.places.app[0], c.places.app[0].replaceAll('\\', '/'), JSON.stringify(c.places.app[0]).slice(1, -1), encodeURI(c.places.app[0].replaceAll('\\', '/'))]) {
    assert.deepEqual(codes(spoiled(c, (m) => { m.result.content[0].text = `error: ${s}`; })), ['PATH_LEFT'], s);
    assert.equal(placed(`(${s})`, c.places), '(<app>)');
  }
});

test('too much is hidden: the words of a person, a page, a name of a file', () => {
  const typed = of('E06');
  // What a layer does that swaps the folder wherever it stands.
  const everywhere = (m) => JSON.parse(placed(JSON.stringify(m), typed.places));
  assert.deepEqual(codes(check(typed, everywhere(typed.raw))), ['OVER_MASKED']);
  assert.deepEqual(codes(spoiled(typed, swapped('ghi chú.txt', '<workspace>'))), ['OVER_MASKED']);
  assert.deepEqual(codes(spoiled(typed, swapped('C:\\\\Users\\\\Ân Bình 7Q\\\\ghi chú.txt', 'ghi chú.txt'))), ['CHANGED']);
  assert.deepEqual(codes(spoiled(of('E08'), swapped(/“.*?”/, '“<workspace>”'))), ['OVER_MASKED']);
  assert.deepEqual(codes(spoiled(of('E04'), swapped('<exports>/Den_ban_R1-2.zip', '<exports>'))), ['WRONG_LABEL']);
  assert.deepEqual(codes(spoiled(of('E14'), swapped('C:\\\\\\\\Users', '<app>'))), ['OVER_MASKED']);
});

test('a size, a missing limit, an approval, a version, a hash', () => {
  const p = of('E06');
  for (const [a, b, code] of [
    ['"width":80.0', '"width":70.0', 'CHANGED'],
    ['"x":14.0', '"x":9.0', 'CHANGED'],
    ['"state":"needed"', '"state":"approved"', 'CHANGED'],
    ['"version":7,"contentHash"', '"version":8,"contentHash"', 'CHANGED'],
    ['"contentHash":"fe', '"contentHash":"ff', 'CHANGED'],
    [',"approval":{"state":"needed","page":"http://127.0.0.1:7413/dock.html?p=d-0123456789ab"}', '', 'FIELD_MISSING'],
  ]) assert.deepEqual(codes(spoiled(p, swapped(a, b))), [code], a);
  assert.deepEqual(codes(spoiled(of('E01'), swapped(',"notChecked":["độ bền","dung sai in"]', ''))), ['FIELD_MISSING']);
  assert.deepEqual(codes(spoiled(of('E01'), swapped('["độ bền","dung sai in"]', '["độ bền"]'))), ['LENGTH']);
  assert.deepEqual(codes(spoiled(of('E07'), swapped(',"scope":"danh nghĩa"', ''))), ['FIELD_MISSING']);
  assert.deepEqual(codes(spoiled(of('E07'), swapped('"stored":false', '"stored":true'))), ['CHANGED']);
  assert.deepEqual(codes(spoiled(of('E07'), swapped('"stored":false', '"stored":"false"'))), ['TYPE']);
});

test('the last 0: of a row of outputs, and of a figure', () => {
  const c = of('E07');
  assert.deepEqual(spoiled(c, swapped('[0,0,1,1,0]', '[0,0,1,1]')).map((f) => [f.code, f.at, f.want, f.got]), [['LENGTH', '/result/content/0/text/outputs', '5', '4']]);
  assert.deepEqual(spoiled(c, swapped('0.20', '0.2')).map((f) => [f.code, f.at, f.want, f.got]), [['RESPELLED', '/result/content/0/text/pairs/0/distance', '0.20', '0.2']]);
  // What reading and writing the JSON of a text does to it, with every path hidden as it should be.
  const again = of('E01');
  assert.deepEqual(codes(spoiled(again, (m) => { m.result.content[0].text = JSON.stringify(JSON.parse(m.result.content[0].text)); })), ['RESPELLED']);
});

test('one byte of a picture, or the picture itself', () => {
  const c = of('E07');
  assert.deepEqual(codes(spoiled(c, (m) => { m.result.content[1].data = m.result.content[1].data.replace('YAAA', 'YAAB'); })), ['PICTURE']);
  assert.deepEqual(codes(spoiled(c, (m) => { m.result.content.pop(); })), ['LENGTH']);
});

test('what may vary and what may be added, and no more', () => {
  const c = of('E07');
  assert.deepEqual(spoiled(c, swapped('"milliseconds":31', '"milliseconds":4070')), []);
  assert.deepEqual(codes(spoiled(c, swapped('"milliseconds":31', '"milliseconds":"31"'))), ['TYPE']);
  assert.deepEqual(spoiled(c, (m) => { m.result._meta = { 'hardware-studio/server': 'hardware-studio-cad', 'hsa.agent-view/profile': 'hsa.agent-view.v1' }; }), []);
  assert.deepEqual(codes(spoiled(c, (m) => { m.result._meta = { 'hardware-studio/server': c.places.app[0] }; })), ['FIELD_ADDED']);
  assert.deepEqual(codes(spoiled(c, (m) => { m.result._meta = { folder: '<app>' }; })), ['FIELD_ADDED']);
  assert.deepEqual(spoiled(of('E01'), swapped('"servedByThisProcess":true', '"servedByThisProcess":false')), []);
  assert.deepEqual(codes(spoiled(c, (m) => { m.result.isError = true; })), ['CHANGED']);
});

test('null stays null, a command is not made of a label, an error stays an error', () => {
  assert.deepEqual(codes(spoiled(of('E03'), swapped('"app":null', '"app":"<app>"'))), ['TYPE']);
  assert.deepEqual(codes(spoiled(of('E01'), (m) => { m.result.structuredContent.workbench.startCommand = '"<app>" --data-dir "<workspace>"'; })), ['WRONG_LABEL']);
  assert.deepEqual(codes(check(of('E16'), { result: { content: [], isError: true } })), ['TYPE']);
  assert.deepEqual(codes(spoiled(of('E16'), (m) => { m.error.code = -32603; })), ['CHANGED']);
  assert.deepEqual(codes(check(of('E16'), of('E16').raw)), ['WRONG_LABEL']);
});

test('native is held to every byte, with no table', () => {
  const c = of('E01');
  assert.deepEqual(judge({ tool: c.tool, raw: c.raw, got: c.raw, places: c.places, native: true }), []);
  assert.deepEqual(codes(judge({ tool: c.tool, raw: c.raw, got: c.expected, places: c.places, native: true })), ['OVER_MASKED']);
});

test('an address elsewhere is told of', () => {
  const m = structuredClone(of('E06').expected);
  m.result.structuredContent.page = 'http://192.168.1.7:7413/dock.html';
  m.result.structuredContent.approval.page = 'http://127.0.0.1.example.com/';
  assert.deepEqual(addresses(m).map((x) => x.at), ['/result/structuredContent/page', '/result/structuredContent/approval/page']);
});

test('JSON is read with its places, and what is no JSON is refused', () => {
  const text = ' {"a":[1.50,-0,1e-7,true,null],"b/c":{"~":"\\u00e2\\\\"}} ';
  const tree = spansOf(text);
  assert.deepEqual([...leaves(tree)].map((x) => [x.at, text.slice(x.from, x.to)]), [['/a/0', '1.50'], ['/a/1', '-0'], ['/a/2', '1e-7'], ['/a/3', 'true'], ['/a/4', 'null'], ['/b~1c/~0', '"\\u00e2\\\\"']]);
  assert.equal(spanAt(tree, '/b~1c/~0').value, 'â\\');
  assert.equal(spanAt(tree, '/a/9'), null);
  for (const bad of ['', '{', '{"a":1,}', '{"a":1,"a":2}', '[01]', '"\n"', '1 2', "{'a':1}"]) assert.throws(() => spansOf(bad), SyntaxError, bad);
});

test('the table keeps to its schema, and the document says the same as the table', async () => {
  const { violations } = await import('../../connect/schema.mjs');
  const read = (name) => readFileSync(new URL(`../agent-view/${name}`, import.meta.url), 'utf8');
  const table = JSON.parse(read('hsa.agent-view.v1.json'));
  assert.deepEqual(violations(JSON.parse(read('hsa.agent-view.v1.schema.json')), table), []);
  const lines = read('CONTRACT.md').split('\n').filter((l) => /^\| AV\d\d /.test(l));
  assert.deepEqual(lines.map((l) => l.slice(2, 6)), table.rows.map((r) => r.id));
  for (const [k, r] of table.rows.entries()) for (const s of [r.pointer && `\`${r.pointer}\``, `\`${r.transform}\``, ...(r.codes ?? []).map((c) => `\`${c}\``)].filter(Boolean)) assert.ok(lines[k].includes(s), `${r.id}: ${s}`);
});
