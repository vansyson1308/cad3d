// Answers as the servers write them, and beside each what a host is to be given, both put down by hand.
// Nothing here was measured and no path is anybody's: the account is made up, and so are the figures.
// `node cases.mjs` writes `raw-expected.json` from this, for a layer that is not written in JavaScript.

import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const OPEN = 'Ask the user to open Hardware AI Studio on this computer, from its own shortcut. The agent view leaves the command out.';
const DIAGNOSTIC = 'The message named a place on this computer, so the agent view leaves it out. The user can read it in full in Hardware AI Studio, under the connection status.';
const OTHER_STORE = 'Call cad_list_projects or cad_open and use an id from there. If the user sees it in the app and it is not listed, this server works in another store than the app, or in another run of it. Two codes tell: `workspace.id` (mã kho) and `workbench.run` (mã phiên), both in cad_capabilities. Have the user hold them against the two codes that Hardware AI Studio shows on its connection page, while both are open. The same mã kho alone does not prove that it is one store. Where one of them differs, the user puts the connection right in Hardware AI Studio, and nothing is changed until both are the same. Do not ask the user for a folder. Do not make the project a second time.';
const NOT_OPENED = 'The workbench could not be reached or opened, and nothing was changed. Tell the user what the message says. Have them open Hardware AI Studio from its own shortcut and hold `workspace.id` (mã kho) of this refusal against the code on its connection page: where they differ, they put the connection right there. If another program holds the store, they close the app and every client that uses it, and open them again. If a version differs, they have the app and this client start the programs of one and the same build. Then they start this client anew. Do not ask the user for a folder.';

const WIN = {
  home: String.raw`C:\Users\Ân Bình 7Q\AppData\Local\HardwareStudioAI`,
  get workspace() { return `${this.home}\\workspaces\\v1\\cad`; },
  get exports() { return `${this.workspace}\\exports`; },
  get root() { return `${this.home}\\apps\\0.1.0-11111111-22222222`; },
  get app() { return `${this.root}\\app\\cad3d\\plate-studio.exe`; },
};
const LINUX = {
  home: '/home/ân bình 7q/.local/share/hardware-studio-ai',
  get workspace() { return `${this.home}/workspaces/v1/cad`; },
  get exports() { return '/mnt/ổ khác/xuất 7Q'; },
  get root() { return `${this.home}/apps/0.1.0-11111111-22222222`; },
  get app() { return `${this.root}/app/cad3d/plate-studio`; },
};
const places = ({ exports, workspace, root, home }) => ({ exports: [exports], workspace: [workspace], app: [root, home] });
const start = ({ app, workspace }) => `"${app}" --data-dir "${workspace}"`;
const J = JSON.stringify;

/** The text of an answer with its figures spelled as the server spells them, and the same as a program reads it. */
const answer = (text, more = []) => ({ result: { content: [{ type: 'text', text }, ...more], isError: false } });
const both = (text) => ({ result: { content: [{ type: 'text', text }], structuredContent: JSON.parse(text), isError: false } });
const refusal = (text) => ({ result: { content: [{ type: 'text', text }], isError: true } });

const capabilities = ({ folder, data, out, app, command }) =>
  `{"server":{"name":"cad3d-mcp","version":"0.1.0"},"readOnly":false,"workbench":{"open":true,"url":"http://127.0.0.1:7413/","run":"0f1e2d3c4b5a6978","lightdockUrl":"http://127.0.0.1:7413/dock.html","digitUrl":"http://127.0.0.1:7413/digit.html","modelUrl":"http://127.0.0.1:7413/model.html","servedByThisProcess":true,"startCommand":${J(command)},"app":${J(app)}},"workspace":{"id":"a1b2c3d4e5f60718","folder":${J(folder)}},"dataFolder":${J(data)},"exportsFolder":${J(out)},"timeLimitSeconds":120,"limitsMm":{"thickness":[0.5,50.0],"diameter":[1.0,200.0]},"notChecked":["độ bền","dung sai in"]}`;
const native = (p) => both(capabilities({ folder: p.workspace, data: p.workspace, out: p.exports, app: p.app, command: start(p) }));
const seen = both(capabilities({ folder: '<workspace>', data: '<workspace>', out: '<exports>', app: '<app>', command: OPEN }));

const exported = (file) => `{"artifact":{"id":"a-0123456789abcdef","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","bytes":48213,"file":${J(file)}},"verified":true,"revision":{"name":"R1","note":"bản \\"cuối\\""},"notChecked":["độ bền"]}`;

// What a person has typed: a name that is a path, a note with a label in it, the very folder of the store.
const TYPED = [String.raw`C:\Users\Ân Bình 7Q\ghi chú.txt`, `xem <workspace>, rồi ${WIN.workspace}`, 'D:/bản vẽ/đèn 40.0'];
const project = `{"project":"d-0123456789ab","name":${J(TYPED[0])},"version":7,"contentHash":"fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210","page":"http://127.0.0.1:7413/dock.html?p=d-0123456789ab","draft":{"note":${J(TYPED[1])},"spec":{"shell":{"width":80.0,"depth":52.50},"mount":{"x":14.0}}},"recentChanges":[{"version":7,"by":"mcp:client-7Q","what":${J(`đổi tên thành ${TYPED[2]}`)}}],"approval":{"state":"needed","page":"http://127.0.0.1:7413/dock.html?p=d-0123456789ab"},"milliseconds":12}`;

const frame = '{"project":"d-0123456789ab","sample":4,"of":5,"sensor":{"reading":51},"led":{"on":true},"outputs":[0,0,1,1,0],"pairs":[{"a":"lid","b":"light_sensor","distance":0.20,"needs":0.5,"ok":false}],"status":"breaksRules","stored":false,"scope":"danh nghĩa","pictures":[{"view":"front"}],"milliseconds":31}';
const PNG = { type: 'image', data: 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', mimeType: 'image/png' };

const fault = (code, message, recovery, more = '') => `{"error":{"code":"${code}","message":${J(message)},"recovery":${J(recovery)}${more}}}`;
const inFolder = (folder) => `,"workspace":{"id":"a1b2c3d4e5f60718","folder":${J(folder)}}`;
const status = (say) => `{"extension":"0.1.0","route":"claude","status":"blocked","say":${J(say)}}`;

export const CASES = [
  { id: 'E01', what: 'cad_capabilities ở Windows, tài khoản có dấu và khoảng trắng', tool: 'cad_capabilities', places: places(WIN), raw: native(WIN), expected: seen },
  { id: 'E02', what: 'cad_capabilities ở Linux, thư mục xuất ở một ổ khác', tool: 'cad_capabilities', places: places(LINUX), raw: native(LINUX), expected: seen },
  {
    id: 'E03', what: 'Thiếu plate-studio: app là null thì vẫn là null', tool: 'cad_capabilities', places: places(WIN),
    raw: both(capabilities({ folder: WIN.workspace, data: WIN.workspace, out: WIN.exports, app: null, command: `plate-studio.exe --data-dir "${WIN.workspace}"` })),
    expected: both(capabilities({ folder: '<workspace>', data: '<workspace>', out: '<exports>', app: null, command: OPEN })),
  },
  { id: 'E04', what: 'Gói xuất: chỉ còn tên tệp, mã băm và số byte giữ nguyên', tool: 'cad_export_verified', places: places(WIN), raw: both(exported(`${WIN.exports}\\Den_ban_R1-2.zip`)), expected: both(exported('<exports>/Den_ban_R1-2.zip')) },
  { id: 'E05', what: 'Gói hành trình cũng vậy', tool: 'cad_motion_export', places: places(LINUX), raw: both(exported(`${LINUX.exports}/But_ve_R2.zip`)), expected: both(exported('<exports>/But_ve_R2.zip')) },
  { id: 'E06', what: 'Chữ của người dùng giống đường dẫn và giống nhãn: không một byte nào đổi', tool: 'cad_open', places: places(WIN), typed: TYPED, raw: both(project), expected: both(project) },
  { id: 'E07', what: 'Khung hình: 0.20 vẫn là 0.20, dãy còn đủ số 0 cuối, ảnh giữ nguyên', tool: 'cad_light_frame', places: places(WIN), raw: answer(frame, [PNG]), expected: answer(frame, [PNG]) },
  {
    id: 'E08', what: 'Không có dự án: thư mục thành nhãn, tên người dùng gõ giữ nguyên', tool: 'cad_open', places: places(WIN), typed: [TYPED[0]],
    raw: refusal(fault('notFound', `There is no project with the id or name “${TYPED[0]}”.`, 'cad_list_projects lists them.', inFolder(WIN.workspace))),
    expected: refusal(fault('notFound', `There is no project with the id or name “${TYPED[0]}”.`, 'cad_list_projects lists them.', inFolder('<workspace>'))),
  },
  {
    id: 'E09', what: 'Chưa ai mở, thiếu chương trình: lời hướng dẫn còn, đường dẫn thì không', tool: 'cad_list_projects', places: places(WIN),
    raw: refusal(fault('notRunning', 'No workbench is open on the data folder, and this server only reads.', `Tell the user that ${WIN.app} is missing.`, `,"startCommand":${J(start(WIN))}${inFolder(WIN.workspace)}`)),
    expected: refusal(fault('notRunning', 'No workbench is open on the data folder, and this server only reads.', String.raw`Tell the user that <app>\app\cad3d\plate-studio.exe is missing.`, `,"startCommand":${J(OPEN)}${inFolder('<workspace>')}`)),
  },
  {
    id: 'E10', what: 'Không mở được kho: lời của hệ điều hành giữ lại', tool: 'cad_list_projects', places: places(LINUX),
    raw: refusal(fault('shut', `không mở được thư mục ${LINUX.workspace}: Permission denied (os error 13)`, 'Tell the user what the message says.', inFolder(LINUX.workspace))),
    expected: refusal(fault('shut', 'không mở được thư mục <workspace>: Permission denied (os error 13)', 'Tell the user what the message says.', inFolder('<workspace>'))),
  },
  {
    id: 'E11', what: 'Không ghi được gói vào ổ khác', tool: 'cad_export_verified', places: places(LINUX),
    raw: refusal(fault('exportsFolder', `The package was made but not written to the exports folder. ${LINUX.exports}: No space left on device (os error 28)`, 'Tell the user to check the folder given by --exports-dir.')),
    expected: refusal(fault('exportsFolder', 'The package was made but not written to the exports folder. <exports>: No space left on device (os error 28)', 'Tell the user to check the folder given by --exports-dir.')),
  },
  {
    id: 'E12', what: 'Thư mục khác có tên bắt đầu giống kho: không phải kho, nên cả lời được thay', tool: 'cad_list_projects', places: places(WIN),
    raw: refusal(fault('shut', `${WIN.workspace} is a link to ${WIN.workspace}2.`, 'Tell the user what the message says.', inFolder(WIN.workspace))),
    expected: refusal(fault('shut', String.raw`<workspace> is a link to <app>\workspaces\v1\cad2.`, 'Tell the user what the message says.', inFolder('<workspace>'))),
  },
  {
    id: 'E13', what: 'Mạch Lab hỏng vì một tệp của ứng dụng, nêu bằng địa chỉ file: đã mã hóa', tool: 'lab_run_light', places: places(WIN),
    raw: refusal(`error: Cannot find module file:///${encodeURI(WIN.root.replaceAll('\\', '/'))}/app/lab/pool.mjs`),
    expected: refusal('error: Cannot find module file:///<app>/app/lab/pool.mjs'),
  },
  { id: 'E14', what: 'Tệp vết của Mạch Lab: JSON nằm trong chuỗi, có mã băm đi kèm, giữ nguyên', tool: 'lab_export_trace', places: places(WIN), raw: both(`{"text":${J('{"schema":"hsa.light-trace","samples":[80,51,20,51,80],"outputs":[0,0,1,1,0],"note":"C:\\\\Users\\\\x"}\n')},"sha256":"${'ab'.repeat(32)}"}`), expected: both(`{"text":${J('{"schema":"hsa.light-trace","samples":[80,51,20,51,80],"outputs":[0,0,1,1,0],"note":"C:\\\\Users\\\\x"}\n')},"sha256":"${'ab'.repeat(32)}"}`) },
  { id: 'E15', what: 'Công cụ tình trạng: ứng dụng bị đổi', tool: 'studio_connection_status', places: places(WIN), raw: answer(status(`Bản ở ${WIN.root} không còn nguyên. Thiếu: không. Đã đổi: app/lab/pool.mjs.`)), expected: answer(status('Bản ở <app> không còn nguyên. Thiếu: không. Đã đổi: app/lab/pool.mjs.')) },
  { id: 'E16', what: 'Lỗi của chính lớp giữa, nêu một chỗ lạ ở ổ khác: thay cả câu', tool: 'cad_open', places: places(WIN), raw: { error: { code: -32000, message: String.raw`EACCES: permission denied, open 'E:\Chỗ khác\khóa.json'` } }, expected: { error: { code: -32000, message: DIAGNOSTIC } } },
  { id: 'E17', what: 'Lỗi mở chương trình: Node nêu cả đường dẫn', tool: 'cad_open', places: places(WIN), raw: { error: { code: -32000, message: `spawn ${WIN.root}\\app\\cad3d\\cad3d-mcp.exe ENOENT`, data: { path: `${WIN.root}\\app\\cad3d\\cad3d-mcp.exe`, errno: -4058 } } }, expected: { error: { code: -32000, message: String.raw`spawn <app>\app\cad3d\cad3d-mcp.exe ENOENT`, data: { path: String.raw`<app>\app\cad3d\cad3d-mcp.exe`, errno: -4058 } } } },
  {
    id: 'E18', what: 'Không có dự án, lời gốc bảo so workspace.folder: thay cả lời khuyên, lời báo có tên người dùng gõ giữ nguyên', tool: 'cad_open', places: places(LINUX), typed: [TYPED[0]],
    raw: refusal(fault('notFound', `There is no project with the id or name “${TYPED[0]}”.`, 'Use an id from there. Compare `workspace.folder` with the folder the app shows: where they differ, the user puts the app’s folder after --data-dir.', inFolder(LINUX.workspace))),
    expected: refusal(fault('notFound', `There is no project with the id or name “${TYPED[0]}”.`, OTHER_STORE, inFolder('<workspace>'))),
  },
  {
    id: 'E19', what: 'Không mở được kho, lời gốc bảo đọc workspace.folder cho người dùng: thay cả lời khuyên', tool: 'cad_list_projects', places: places(WIN),
    raw: refusal(fault('shut', `không mở được thư mục ${WIN.workspace}: Access is denied. (os error 5)`, 'Tell the user what the message says and which folder it is, `workspace.folder`.', inFolder(WIN.workspace))),
    expected: refusal(fault('shut', 'không mở được thư mục <workspace>: Access is denied. (os error 5)', NOT_OPENED, inFolder('<workspace>'))),
  },
];

/** Messages that nobody has asked for. */
export const NOTES = [
  { id: 'N01', what: 'Thông báo tiến độ có nêu kho', places: places(LINUX), raw: { method: 'notifications/progress', params: { progressToken: 3, progress: 0.50, message: `đọc ${LINUX.workspace}/docks` } }, expected: { method: 'notifications/progress', params: { progressToken: 3, progress: 0.5, message: 'đọc <workspace>/docks' } } },
  { id: 'N02', what: 'Nhật ký gửi qua giao thức', places: places(WIN), raw: { method: 'notifications/message', params: { level: 'info', data: { at: WIN.root, n: 1 } } }, expected: { method: 'notifications/message', params: { level: 'info', data: { at: '<app>', n: 1 } } } },
];

export const FILE = { schema: 'hsa.agent-view-example/v1', profile: 'hsa.agent-view.v1', note: 'Made up. No figure was measured and no path is of a real account. `raw` is what a server says to the layer, `expected` what the layer gives to the host.', cases: CASES, notes: NOTES };
if (process.argv[1] === fileURLToPath(import.meta.url)) writeFileSync(new URL('raw-expected.json', import.meta.url), `${JSON.stringify(FILE, null, 1)}\n`);
