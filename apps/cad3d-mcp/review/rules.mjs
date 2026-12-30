// What the published documentation of each host asks of a plugin and can be seen in its files alone.
// This is no review by a vendor and no part of PASS or FAIL: a plugin may work and still be held back
// by its directory, and the other way round. Every line names its page. The pages were read on
// `READ_ON`; whoever hands something in reads them again that day.

import { lstatSync, readFileSync, readdirSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

export const READ_ON = '2026-12-30';
const PAGES = {
  checklist: 'https://claude.com/docs/plugins/pre-submission-checklist',
  claude: 'https://code.claude.com/docs/en/plugins/manifest-reference',
  mcpb: 'https://claude.com/docs/connectors/building/mcpb',
  manifest: 'https://github.com/modelcontextprotocol/mcpb/blob/main/MANIFEST.md',
  desktop: 'https://developers.openai.com/plugins/deploy/desktop-only',
  openai: 'https://developers.openai.com/plugins/build/plugins',
  antigravity: 'https://antigravity.google/docs/build-plugins',
};
const [MEETS, LACKS, PERSON] = ['MEETS', 'LACKS', 'PERSON'];

const KEBAB = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const TEXT = /\.(md|txt|json|jsonc|ya?ml|toml|mjs|cjs|js|ts|py|sh|ps1|cmd|html|css|svg|csv|xml)$|(^|\/)(LICENSE|NOTICE|README)[^/]*$/i;
const PICTURE = /\.(png|jpe?g|gif|webp|svg|woff2?|ttf|otf)$/i;

/** Every entry below `root` with its size and what it is, links not followed. */
export function entries(root) {
  return readdirSync(root, { recursive: true, withFileTypes: true }).map((f) => {
    const at = join(f.parentPath, f.name);
    const s = lstatSync(at);
    return { path: relative(root, at).split(sep).join('/'), bytes: s.size, file: s.isFile(), folder: s.isDirectory(), link: s.isSymbolicLink() };
  });
}

/** Rows of `{ rule, state, detail, source }`. `PERSON` is what nobody can tell from the files. */
export function rulesFor(plugin, root) {
  const rows = [];
  const row = (source, rule, ok, detail = null) => rows.push({ rule, state: ok === null ? PERSON : ok ? MEETS : LACKS, ...(detail && { detail }), source: PAGES[source] });
  const all = entries(root);
  const files = all.filter((f) => f.file);
  const m = plugin.about;
  const has = (re) => files.find((f) => re.test(f.path));
  const words = (() => {
    const readme = has(/^README[^/]*\.md$/i);
    return readme ? readFileSync(join(root, readme.path), 'utf8').replace(/```[\s\S]*?```/g, ' ').split(/\s+/).filter((w) => /\p{L}/u.test(w)).length : 0;
  })();
  const licence = Boolean(m.license || has(/^LICEN[CS]E/i));
  const names = plugin.servers.map((s) => s.key);
  if (plugin.host === 'mcpb') {
    row('mcpb', 'Danh mục không còn nhận tệp .mcpb; máy chủ chạy tại máy đi vào danh mục bằng một plugin', false, 'tệp .mcpb chỉ còn dùng để cài tay');
    row('manifest', 'manifest có manifest_version, name, version, description, author.name, server', Boolean(m.manifest_version && m.name && m.version && m.description && m.author?.name && m.server));
    row('manifest', 'privacy_policies khi nối tới dịch vụ ngoài', m.privacy_policies ? true : null, 'plugin này chỉ nối trong máy; người nộp xác nhận');
    return rows;
  }
  if (plugin.host === 'claude-plugin') {
    row('claude', 'name là kebab-case, tối đa 64 ký tự, không mang tên dành riêng', KEBAB.test(m.name) && m.name.length <= 64 && !/^(claude|anthropic|official|plugin|mcp|test)$|^(claude|anthropic|anthropics|cc-plugin)-/.test(m.name), m.name);
    row('checklist', 'có description, author và version', Boolean(m.description && m.author && m.version));
    for (const [k, what] of [['icon', 'biểu tượng'], ['documentationUrl', 'trang tài liệu'], ['supportUrl', 'trang hỗ trợ'], ['privacyPolicyUrl', 'chính sách riêng tư'], ['termsOfServiceUrl', 'điều khoản']]) row('checklist', `${k}: ${what} cho trang giới thiệu`, Boolean(m[k]));
    row('checklist', 'README ít nhất 40 từ, không tính khối mã', words >= 40, `${words} từ`);
    row('checklist', 'có LICENSE hoặc trường license', licence);
    row('checklist', 'dưới 10.000 tệp và 256 MiB; trên 512 tệp thì bị giữ lại xem', files.length <= 512 && files.reduce((a, f) => a + f.bytes, 0) < 256 * 2 ** 20, `${files.length} tệp`);
    const big = files.filter((f) => f.bytes >= (PICTURE.test(f.path) ? 5 * 2 ** 20 : 256 * 2 ** 10)).map((f) => f.path);
    row('checklist', 'mỗi tệp dưới 5 MiB; tệp không phải hình hay phông dưới 256 KiB', !big.length, big.join(', '));
    const odd = files.filter((f) => !TEXT.test(f.path) && !PICTURE.test(f.path)).map((f) => f.path);
    row('checklist', 'chỉ có tệp chữ, hình và phông; tệp nhị phân khác bị giữ lại', !odd.length, odd.slice(0, 5).join(', '));
    const links = all.filter((f) => f.link || /(^|\/)(\.gitmodules|\.npmrc|\.DS_Store|Thumbs\.db|desktop\.ini|__MACOSX)$/.test(f.path)).map((f) => f.path);
    row('checklist', 'không liên kết, submodule, .npmrc hay tệp rác của hệ điều hành', !links.length, links.join(', '));
    const packs = files.filter((f) => /\.(mcpb|dxt|zip|exe|dll|so|dylib)$/i.test(f.path)).map((f) => f.path);
    row('checklist', 'không kèm gói .mcpb, .dxt hay tệp chạy', !packs.length, packs.join(', '));
    row('checklist', 'máy chủ chạy bằng `node ${CLAUDE_PLUGIN_ROOT}/…`, tham số thường', plugin.servers.every((s) => s.command === 'node' && s.args[0]?.startsWith('${CLAUDE_PLUGIN_ROOT}/')));
    row('checklist', 'README nói mọi thứ plugin chạy, gửi và tải', null, 'người nộp đối chiếu với DATA-FLOW.md');
    return rows;
  }
  if (plugin.host === 'codex-plugin') {
    row('desktop', 'Máy chủ chạy tại máy chỉ nhận từ đối tác đã được duyệt', null, 'ELIGIBILITY_BLOCKED cho tới khi có xác nhận của OpenAI');
    row('openai', 'plugin.json ở gốc có $schema của agent-plugins.org', /agent-plugins\.org\/schemas\//.test(m.$schema ?? ''), m.$schema ?? 'không có');
    row('openai', 'name, version, description', Boolean(m.name && m.version && m.description));
    row('openai', 'mcp.json khai type "stdio" và cwd trong plugin', plugin.servers.every((s) => s.type === 'stdio' && String(s.cwd ?? '').startsWith('${PLUGIN_ROOT}')));
    row('desktop', 'Không có hook vòng đời: plugin có hook không vào danh mục công khai', !has(/(^|\/)hooks?(\.json|\/)/i));
    row('desktop', 'Đã thử cài sạch trên ứng dụng máy tính', null, 'cần một phiên thật, xem TEST-CARDS.md');
    return rows;
  }
  row('antigravity', 'name đúng ^[a-z0-9]+(-[a-z0-9]+)*$', KEBAB.test(m.name), m.name);
  row('antigravity', 'có displayName, không mở đầu bằng tên của host khác', Boolean(m.displayName) && !/^(antigravity|gemini|claude|cursor)\b/i.test(m.displayName), m.displayName ?? 'không có');
  row('antigravity', 'có version, author và logo', Boolean(m.version && m.author && m.logo));
  row('antigravity', 'description từ 120 đến 160 ký tự là vừa', (m.description ?? '').length >= 120 && m.description.length <= 160, `${(m.description ?? '').length} ký tự`);
  row('antigravity', '`agy plugin validate --strict --json` không lỗi', null, 'cần công cụ của Antigravity trên máy có nó');
  row('antigravity', 'tên máy chủ không trùng nhau', new Set(names).size === names.length);
  return rows;
}
