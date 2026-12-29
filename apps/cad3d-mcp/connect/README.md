# Kiểm phần CAD trước khi nối trợ lý

Thư mục này trả lời một câu: **hai chương trình CAD đang có trong tay có chạy đúng với mọi trợ lý trên cùng một kho hay
không**. Nó dành cho người làm bộ cài và trang Kết nối, và cho người phải tìm lý do khi hai trợ lý không thấy cùng một
dự án. Người dùng thường không cần tới: việc nối là của
[Hardware Studio AI](https://github.com/vansyson1308/labwired-core/tree/claude/hardware-studio-r11/apps/hardware-demo).

Không cần tài khoản, không gọi mô hình nào, không cài thêm gì, không dùng mạng. Phép kiểm làm việc trong một thư mục mới
rồi tự dọn. Nó không mở kho của bạn, không đọc và không sửa cấu hình của Claude hay Codex, không tắt chương trình nào
ngoài những tiến trình nó tự mở, và không xóa khóa.

## Chạy

Trên Windows, từ gói đã giải nén, một dòng trong PowerShell. Thay hai đường dẫn đầu; Node là bản đi kèm trong gói:

```powershell
$goi = 'D:\Hardware-Studio-AI'; $kiem = 'D:\connect-handoff\v2'; & "$goi\app\node\node.exe" "$kiem\verify\connect\verify.mjs" --programs "$goi" --contract "$kiem\cad-contract.json" --profile package
```

Từ mã nguồn, sau khi dựng bản phát hành trong `apps`:

```bash
node cad3d-mcp/connect/verify.mjs --programs target/release --temp /tmp --profile programs
```

Dòng cuối in ra trạng thái, dòng trên nó nói kết quả nằm ở thư mục nào. Mã thoát: `0` mọi ca bắt buộc của profile đều đạt, `1`
có mục hỏng, `3` không mục nào hỏng nhưng có ca bắt buộc chưa chạy hoặc bị thiếu trong kết quả, `2` gọi sai.

| Tham số | Để làm gì |
|---|---|
| `--programs` | Gói đã giải nén, thư mục có hai chương trình, hoặc chính `cad3d-mcp`. Không bao giờ tìm trong PATH |
| `--contract` | `cad-contract.json` được giao, để so hash và commit. Gói dựng từ commit khác thì dừng ngay với `WRONG_VERSION` |
| `--profile` | Những ca nào là bắt buộc, xem bảng dưới. Không nêu thì là `all` |
| `--mode` | `temporary-draft` (mặc định): tạo nháp trong kho tạm. `read-only`: không tạo dự án nào, các ca cần nháp ghi `NOT_RUN` |
| `--temp` | Nơi tạo thư mục thử. Không nêu thì dùng thư mục tạm của hệ thống. Thư mục đang chứa dự án bị từ chối |
| `--out` | Nơi ghi kết quả. Phải là thư mục chưa có kết quả nào |
| `--lab` | `apps/machlab/mcp/server.mjs` của Mạch Lab. Trong gói đã giải nén thì tự tìm thấy |
| `--trace`, `--sha256` | Một tệp trace Mạch Lab đã xuất, kèm hash bên đó báo. Dùng khi không có máy chủ Mạch Lab |
| `--adapter` | Tệp JSON nêu lệnh chạy lớp đứng giữa, xem [dưới](#kiểm-lớp-đứng-giữa) |
| `--old` | Một bản dựng cũ của hai chương trình, để thử cảnh cập nhật mà ứng dụng cũ còn mở |
| `--playwright`, `--browser` | Một `node_modules` có Playwright và trình duyệt để dùng, ví dụ `msedge`: so từng khung hình với trang. Không nêu `--browser` thì dùng Chromium của Playwright. Trình duyệt phải có WebGL 2 |
| `--studio`, `--data-dir` | Một Studio đang mở sẵn và thư mục kho trong cấu hình, xem [dưới](#kiểm-studio-đang-mở) |
| `--studio-mode`, `--answer` | Với Studio đó thì mặc định `read-only`, dù `--mode` là gì; `temporary-draft` tạo một bản nháp trong kho đó. `--answer` là câu trả lời `cad_capabilities` đã chép lại |
| `--partner-zip`, `--partner-sha256` | ZIP của bên kia và SHA-256 họ báo. Thiếu một trong hai thì kết quả chỉ là `SELF_TESTED` |

| Profile | Ca bắt buộc |
|---|---|
| `programs` | Mọi ca chỉ cần hai chương trình |
| `package` | Thêm các ca cần máy chủ Mạch Lab và SDK chính thức, tức là gói đã giải nén |
| `pilot` | Thêm các ca cần lớp đứng giữa và một bản cũ |
| `all` | Tất cả, kể cả những ca máy này không làm được: không máy nào đủ điều kiện cho mọi ca |

Đưa thêm gì vào thì ca của thứ đó cũng thành bắt buộc: có `--adapter` là cả mười ca A01–A10 phải đạt, ở profile nào cũng vậy.

Danh sách ca, phần chứa nó và điều kiện của từng ca nằm trong [`cases.mjs`](cases.mjs). Ca không làm được trên máy đang chạy (tài
khoản thường, không gian mount riêng, hai tài khoản Windows) vẫn được kể ra với lý do dù không bắt buộc. Một ca có trong danh sách mà
phần chứa nó không nói tới thì ghi `MISSING` và cả lượt không đạt.

Từng phần chạy riêng được, cùng cách gọi: `probe.mjs` (máy chủ), `two-clients.mjs` (hai trợ lý), `trace.mjs` (bài chung), `session.mjs`
(cùng phiên hay không), `bench.mjs` (thời gian), `adapter.mjs` (lớp đứng giữa), `live.mjs` (Studio đang mở).

## Đọc kết quả

`result.json` nêu bốn mức, mỗi mức tự đứng một mình. Mức thấp không bao giờ thay cho mức cao.

| Mức | Phép kiểm này chứng minh được không |
|---|---|
| `INSTALLED` | Được, khi có `release-manifest.json` của gói hoặc `--contract` nêu đúng hash của hai tệp |
| `CONFIGURED` | Không. Phép kiểm không đọc cấu hình của client |
| `MCP_SMOKE` | Được, khi có cả máy chủ Mạch Lab và SDK chính thức |
| `CLIENT_VERIFIED` | Không bao giờ. Phải là chính ứng dụng, trong một phiên mới. Tới lúc đó ghi "Chờ kiểm tra" |

`PASS` chỉ viết cho việc đã làm và đạt. Việc không làm được trên máy này ghi `NOT_RUN` kèm lý do. Tệp kết quả đã bỏ đường
dẫn cá nhân, tên người dùng, tên máy và khóa của trang; nếu sau khi bỏ vẫn còn sót thì tệp không được ghi ra.

`result.json` theo mẫu `hsa.cad-connect-result/v2`: `runtimeHash`, `runtimeCommit`, `runtimeVersion`, `probeSha` (commit của bộ kiểm),
`adapterHash`, `mode`, `profile`, `counts`, `cases` với mã từng ca, `identity` và `crossCheck`. Chưa nhận lớp đứng giữa thì `adapter` là
`ADAPTER_NOT_RUN`. `identity` nói về các tiến trình của phép kiểm, trừ khi có `--studio`.

`FIXTURE_ONLY` nghĩa là trace viết tay: chỉ nói phần đọc và vẽ của CAD đúng, không nói gì về firmware.

## Hai bên có cùng kho không

So `workspace.id` là chưa đủ. Mã này tính từ **đường dẫn**, nên hai thư mục khác nhau mà mang cùng đường dẫn thì có cùng
mã. Chuyện đó có thật trên Windows: một ứng dụng cài từ Microsoft Store có thể được cấp bản AppData riêng, và khi ấy nó
thấy `%LOCALAPPDATA%\HardwareStudioAI` của riêng nó. So địa chỉ cũng chưa đủ: cổng được dùng lại sau khi bàn làm việc trước đóng.

Thứ phân biệt được là **mã phiên**, `workbench.run`: tiến trình giữ khóa của kho bốc ngẫu nhiên khi mở kho, và mọi bên làm việc qua nó
nhận cùng một mã. Mở cả hai bên, đọc Studio, đọc client, rồi đọc lại Studio.

| Thấy | Kết luận |
|---|---|
| Cùng `workbench.run`, cùng địa chỉ gốc, cùng `workspace.id` như mong đợi | `SAME`: cùng một phiên |
| Hai mã phiên khác nhau, và Studio vẫn như lần đọc đầu | `MISMATCH`: hai kho, `STORE_OTHER` hoặc `STORE_TWIN` |
| Bản cũ không nêu mã phiên, hai địa chỉ khác cổng, cả hai đang mở | `MISMATCH` |
| Còn lại: một bên chưa mở, thiếu mã phiên, Studio vừa mở lại, địa chỉ lạ, bằng chứng trái nhau | `UNKNOWN`: chưa xác minh |

`UNKNOWN` không phải là đạt. Khi đó thử bằng một bản nháp tên ngẫu nhiên (`byDraft` trong [`draft.mjs`](draft.mjs)): tạo ở một bên, mở
đúng mã dự án đó ở bên kia, so phiên bản và `contentHash`, đổi một số rồi trả lại. Kho chép từ trước sẽ không có bản nháp mới.

Địa chỉ chỉ so phần gốc: đường dẫn, tham số và phần sau `#` bị bỏ, `localhost` là `127.0.0.1`. `[::1]`, tên máy khác, `https` hay địa chỉ có
tên người dùng là `UNKNOWN` và không bao giờ được gọi tới. Hàm `sameSession` trong [`judge.mjs`](judge.mjs) làm đúng bảng này; bộ cài dùng
lại được. Kết luận chỉ đúng vào lúc so: mở lại bàn làm việc thì đọc lại từ đầu, rồi mở lại dự án và so nội dung.

**Trước khi nối** một client, hỏi `beforeOpening` trong [`store.mjs`](store.mjs) với đường dẫn sắp ghi vào cấu hình. Máy
chủ tự tạo thư mục còn thiếu, nên một đường dẫn gõ sai trông y như một kho mới trống. Hàm này nói trước điều đó và không
tạo gì.

**Cùng một bản dựng không.** Mọi bản hiện nay đều tự xưng `0.1.0` và cùng mã kernel, nên số bản không nói được ứng dụng
cũ còn mở. Dấu vân tay các tệp trang (`build` trong [`workbench.mjs`](workbench.mjs)) thì nói được.

Mọi mã lỗi kèm cách xử lý bằng tiếng Việt nằm trong [`trouble.mjs`](trouble.mjs).

## Kiểm Studio đang mở

Đây là phần duy nhất mở một kho không phải của phép kiểm. Mở Hardware AI Studio, lấy địa chỉ trang CAD và thư mục kho đang nằm trong cấu
hình của trợ lý:

```powershell
& "$goi\app\node\node.exe" "$kiem\verify\connect\live.mjs" --programs "$goi" --temp $env:TEMP --studio 'http://127.0.0.1:7413/' --data-dir "$env:LOCALAPPDATA\HardwareStudioAI\workspaces\v1\cad"
```

Mặc định chỉ xem: client của phép kiểm chạy với `--read-only`, không ghi gì. Thêm `--mode temporary-draft` thì nó tạo đúng một dự án tên
"Nháp thử kết nối …" trong kho đó, đổi một số rồi trả lại; bản nháp ở lại trong kho vì không công cụ nào xóa dự án. Muốn đối chiếu một trợ lý
thật: chép nguyên văn câu trả lời `cad_capabilities` của nó vào một tệp rồi thêm `--answer TỆP`. Mã phiên trùng là bằng chứng; mã khác chỉ là
"chưa xác minh", vì câu trả lời có thể đã cũ.

## Bài tái hiện với ứng dụng thật

Phần này **chưa ai làm**, và phép kiểm bằng chương trình không thay được. Ghi lại phiên bản của từng ứng dụng, ngày giờ,
và nguyên văn câu trả lời của hai lần gọi `cad_capabilities`.

Chuẩn bị: cài gói, nối cả Claude lẫn Codex từ trang Kết nối, tắt hẳn hai ứng dụng rồi mở lại.

1. **Claude tạo.** Phiên mới trong Claude: *"Gọi lab_capabilities và cad_capabilities, cho tôi mã kho, mã phiên và địa chỉ trang.
   Sau đó tạo một LightDock tên 'Đèn thử kết nối', cho tôi mã dự án, phiên bản và contentHash."*
2. **Codex mở cùng dự án.** Giữ Claude mở. Phiên mới trong Codex: *"Gọi cad_capabilities, cho tôi mã kho, mã phiên
   (workbench.run) và địa chỉ trang. Mở dự án `d-…` bằng cad_open, cho tôi phiên bản, contentHash và chiều rộng vỏ."*
   Đạt khi **mã phiên**, mã kho, địa chỉ trang, phiên bản và `contentHash` trùng bước 1.
3. **Codex sửa.** *"Đề xuất vỏ rộng thêm 4 mm, cho xem hình, rồi áp dụng."* Quay lại Claude: *"Mở lại dự án đó."* Claude
   phải thấy phiên bản mới.
4. **Studio cho xem.** Mở Hardware AI Studio, bấm tên dự án để thấy “Mã phiên” và so với bước 1, mở "Đèn thử kết nối". Trợ lý không tự bật trình
   duyệt: người dùng bấm địa chỉ `page` trong câu trả lời, hoặc mở trong Studio.
5. **Đóng rồi mở lại.** Tắt cả ba. Mở theo thứ tự ngược lại: Studio, Codex, Claude. Mã dự án và mã kho không đổi. Mã phiên
   phải là mã mới, giống nhau ở cả ba. Địa chỉ trang có thể đổi cổng, nên lấy địa chỉ mới từ câu trả lời mới, đừng dùng dấu trang cũ.
6. **Dọn.** Dự án thử để lại trong kho, có nhãn "thử" trong tên. Không lưu mốc, không xuất hồ sơ.

Cần ứng dụng thật vì chỉ ở đó mới thấy: ứng dụng có được cấp AppData riêng không, hộp thoại cho phép công cụ hiện ra sao,
ứng dụng có tự đóng máy chủ khi đóng cửa sổ không, và nó cắt lời gọi sau bao lâu.

Khi hai bên lệch kho: ghi lại hai `workbench.run`, `workbench.url`, `workspace.id` và `workspace.folder`, tra bảng ở trên, rồi **nối lại từ
trang Kết nối**. Đừng sửa tay cấu hình, đừng chép thư mục kho, đừng xóa `app.lock`.

## Kiểm lớp đứng giữa

Nếu một client cần một máy chủ trung gian, viết một tệp JSON cho phép kiểm biết cách chạy nó:

```json
{
  "command": "C:\\đường\\dẫn\\node.exe",
  "args": ["C:\\đường\\dẫn\\index.mjs"],
  "env": { "HARDWARE_STUDIO_DATA": "{root}" },
  "prefix": "",
  "store": "{root}/workspaces/v1/cad",
  "own": ["studio_connection_status"],
  "files": "C:\\đường\\dẫn"
}
```

`{cad}` thành `cad3d-mcp`, `{root}` thành một thư mục mới của lượt này, `{data}` thành một kho trong đó. `store` là nơi kho CAD thật sự nằm khi
lớp này chạy, `own` là công cụ của riêng nó, `prefix` là phần thêm trước tên công cụ, `files` là thư mục mã nguồn của nó để tính `adapterHash`.
Công cụ riêng mà không khai trong `own` thì A02 hỏng. Lớp chỉ chuyển công cụ của CAD, không chuyển của Mạch Lab, thì thêm `"lab": false`: A07 khi đó
không chạy, nên chưa bao giờ đủ để thành `CROSS_CHECKED`. Rồi chạy như thường với `--adapter TỆP`.

Với bộ cài và extension của Mạch Lab thì khỏi viết tay. Lệnh sau cài gói vào một hồ sơ mới trong `--temp`, không nối client nào, và ghi tệp
JSON đó ra. `$cai` là bộ cài đã giải nén (có `bo-cai` và `ung-dung`), `$mcpb` là tệp `.mcpb` đã giải nén:

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\verify\connect\adapter-from-package.mjs" --package "$cai" --extension "$mcpb" --temp $env:TEMP --out "$env:TEMP\adapter.json"
```

Rồi kiểm cả gói lẫn lớp đứng giữa. `$zip` là bộ cài chưa giải nén, `$sha` là SHA-256 mà Mạch Lab báo cho nó:

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\verify\connect\verify.mjs" --programs "$cai\ung-dung" --contract "$kiem\cad-contract.json" --profile package --adapter "$env:TEMP\adapter.json" --partner-zip $zip --partner-sha256 $sha
```

Chỉ khi mười ca đều đạt, không ca nào hỏng, ZIP đúng hash và chứa đúng hai chương trình vừa chạy thì `crossCheck` mới là `CROSS_CHECKED`. Hash phải do
Mạch Lab báo; tự tính từ tệp trong tay thì không chứng minh gì.

Mười ca A01–A10 so tên, mô tả, schema, quyền, kết quả từng byte, lời từ chối, cùng phiên, hủy lệnh, ba chuỗi ánh sáng, đóng đầu vào và cắt
ngang. Mất một công cụ, thêm một công cụ, hay một công cụ được nới quyền đều là hỏng. Bảng chênh lệch nằm ở `facts.tools.differences`; đạt là
bảng trống.

## Giới hạn

- C1 và C2 là hai tiến trình của phép kiểm. Chúng chứng minh hai trợ lý *có thể* dùng chung kho, không chứng minh Claude
  hay Codex đã dùng.
- Cảnh hai thư mục cùng tên, cùng lúc, được dựng bằng không gian mount riêng của Linux. Trên Windows chỉ dựng được cảnh lần lượt
  (S05–S07). Bản Microsoft Store thật chưa thử.
- Hai tài khoản Windows trên một máy chưa thử.
- Ca kho chỉ đọc không chạy được bằng tài khoản root. Ca khóa đang bị giữ dừng một tiến trình bằng tín hiệu nên không chạy trên Windows.
- Hủy một lời gọi ngay khi vừa gửi thì lệnh vẫn có thể chạy hết, đúng như giao thức cho phép. Sau khi hủy một lệnh ghi, đọc
  lại danh sách dự án trước khi gửi lại.
- T15 ngắt phần vẽ 3D bằng công tắc có sẵn của trình duyệt, không phải bằng card đồ họa hỏng. `taken` ở T14 và T15 ghi những lần chính trình
  duyệt ngắt trong lúc kiểm; Edge đã làm thế khi chạy lần đầu trên một máy. Trang phải tự vẽ lại trong 20 giây, không thì ca hỏng.
- CAD không chạy firmware. Một trace giả có hash tính lại vẫn đúng hợp đồng, và chỉ Mạch Lab chạy lại mới phát hiện được.

## Bàn giao

`handoff.mjs` gom kết quả thành `connect-handoff/v2`: `cad-contract.json` theo schema 2, schema của nó, phép kiểm này, bằng chứng đã ẩn
đường dẫn, tệp khóa phiên bản thư viện, `SHA256SUMS`. `cad-contract.json` không bao giờ nằm trong commit: nó nói về commit. Hợp đồng bản 1 giữ
nguyên mọi tên trường ở bản 2; phần thêm và cách chuyển nằm trong `mappingFromV1`.

Test: `node --test cad3d-mcp/connect/tests/*.test.mjs` từ `apps`, sau khi dựng bản phát hành. `CAD3D_MCP` trỏ tới một bản khác.
