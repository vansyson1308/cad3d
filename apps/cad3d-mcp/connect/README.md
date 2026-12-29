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
$goi = 'D:\Hardware-Studio-AI'; $kiem = 'D:\connect-handoff\v1'; & "$goi\app\node\node.exe" "$kiem\verify\connect\verify.mjs" --programs "$goi" --contract "$kiem\cad-contract.json"
```

Từ mã nguồn, sau khi dựng bản phát hành trong `apps`:

```bash
node cad3d-mcp/connect/verify.mjs --programs target/release --temp /tmp
```

Dòng cuối in ra trạng thái, dòng trên nó nói kết quả nằm ở thư mục nào. Mã thoát: `0` tất cả đạt, `1` có mục hỏng, `3`
không mục nào hỏng nhưng có mục chưa chạy, `2` gọi sai.

| Tham số | Để làm gì |
|---|---|
| `--programs` | Gói đã giải nén, thư mục có hai chương trình, hoặc chính `cad3d-mcp` |
| `--temp` | Nơi tạo thư mục thử. Không nêu thì dùng thư mục tạm của hệ thống. Thư mục đang chứa dự án bị từ chối |
| `--out` | Nơi ghi kết quả. Phải là thư mục chưa có kết quả nào |
| `--contract` | `cad-contract.json` được giao, để so hash và commit |
| `--lab` | `apps/machlab/mcp/server.mjs` của Mạch Lab. Trong gói đã giải nén thì tự tìm thấy |
| `--trace`, `--sha256` | Một tệp trace Mạch Lab đã xuất, kèm hash bên đó báo. Dùng khi không có máy chủ Mạch Lab |
| `--adapter` | Tệp JSON nêu lệnh chạy lớp đứng giữa, xem [dưới](#kiểm-lớp-đứng-giữa) |
| `--old` | Một bản dựng cũ của hai chương trình, để thử cảnh cập nhật mà ứng dụng cũ còn mở |

Ba phần chạy riêng được, cùng cách gọi: `probe.mjs` (máy chủ), `two-clients.mjs` (hai trợ lý), `trace.mjs` (bài chung).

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

`FIXTURE_ONLY` nghĩa là trace viết tay: chỉ nói phần đọc và vẽ của CAD đúng, không nói gì về firmware.

## Hai bên có cùng kho không

So `workspace.id` là chưa đủ. Mã này tính từ **đường dẫn**, nên hai thư mục khác nhau mà mang cùng đường dẫn thì có cùng
mã. Chuyện đó có thật trên Windows: một ứng dụng cài từ Microsoft Store có thể được cấp bản AppData riêng, và khi ấy nó
thấy `%LOCALAPPDATA%\HardwareStudioAI` của riêng nó.

Cách chắc chắn: mở cả hai bên, rồi gọi `cad_capabilities` ở mỗi bên trong lúc bên kia vẫn mở.

| `workspace.id` | `workbench.url` | Kết luận |
|---|---|---|
| giống | giống, và nhiều nhất một bên có `servedByThisProcess: true` | Cùng một kho |
| khác | | Hai kho: `STORE_OTHER` |
| giống | khác | Hai thư mục cùng tên: `STORE_TWIN` |
| | một bên không có | Chưa kết luận được: bên đó chưa mở kho, gọi `cad_list_projects` rồi hỏi lại |

Lý do: một kho chỉ có một tiến trình phục vụ trang tại một lúc, các bên đến sau nối vào đúng địa chỉ đó.
Hàm `sameStore` trong [`judge.mjs`](judge.mjs) làm đúng bảng này; bộ cài dùng lại được.

**Trước khi nối** một client, hỏi `beforeOpening` trong [`store.mjs`](store.mjs) với đường dẫn sắp ghi vào cấu hình. Máy
chủ tự tạo thư mục còn thiếu, nên một đường dẫn gõ sai trông y như một kho mới trống. Hàm này nói trước điều đó và không
tạo gì.

**Cùng một bản dựng không.** Mọi bản hiện nay đều tự xưng `0.1.0` và cùng mã kernel, nên số bản không nói được ứng dụng
cũ còn mở. Dấu vân tay các tệp trang (`build` trong [`workbench.mjs`](workbench.mjs)) thì nói được.

Mọi mã lỗi kèm cách xử lý bằng tiếng Việt nằm trong [`trouble.mjs`](trouble.mjs).

## Bài tái hiện với ứng dụng thật

Phần này **chưa ai làm**, và phép kiểm bằng chương trình không thay được. Ghi lại phiên bản của từng ứng dụng, ngày giờ,
và nguyên văn câu trả lời của hai lần gọi `cad_capabilities`.

Chuẩn bị: cài gói, nối cả Claude lẫn Codex từ trang Kết nối, tắt hẳn hai ứng dụng rồi mở lại.

1. **Claude tạo.** Phiên mới trong Claude: *"Gọi lab_capabilities và cad_capabilities, cho tôi mã kho và địa chỉ trang.
   Sau đó tạo một LightDock tên 'Đèn thử kết nối', cho tôi mã dự án, phiên bản và contentHash."*
2. **Codex mở cùng dự án.** Giữ Claude mở. Phiên mới trong Codex: *"Gọi cad_capabilities, cho tôi mã kho và địa chỉ
   trang. Mở dự án `d-…` bằng cad_open, cho tôi phiên bản, contentHash và chiều rộng vỏ."*
   Đạt khi mã kho, **địa chỉ trang**, phiên bản và `contentHash` trùng bước 1.
3. **Codex sửa.** *"Đề xuất vỏ rộng thêm 4 mm, cho xem hình, rồi áp dụng."* Quay lại Claude: *"Mở lại dự án đó."* Claude
   phải thấy phiên bản mới.
4. **Studio cho xem.** Mở Hardware AI Studio, so mã kho trên trang, mở "Đèn thử kết nối". Trợ lý không tự bật trình
   duyệt: người dùng bấm địa chỉ `page` trong câu trả lời, hoặc mở trong Studio.
5. **Đóng rồi mở lại.** Tắt cả ba. Mở theo thứ tự ngược lại: Studio, Codex, Claude. Mã dự án và mã kho không đổi. Địa chỉ
   trang có thể đổi cổng, nên lấy địa chỉ mới từ câu trả lời mới, đừng dùng dấu trang cũ.
6. **Dọn.** Dự án thử để lại trong kho, có nhãn "thử" trong tên. Không lưu mốc, không xuất hồ sơ.

Cần ứng dụng thật vì chỉ ở đó mới thấy: ứng dụng có được cấp AppData riêng không, hộp thoại cho phép công cụ hiện ra sao,
ứng dụng có tự đóng máy chủ khi đóng cửa sổ không, và nó cắt lời gọi sau bao lâu.

Khi hai bên lệch kho: ghi lại hai `workbench.url`, `workspace.id` và `workspace.folder`, tra bảng ở trên, rồi **nối lại từ
trang Kết nối**. Đừng sửa tay cấu hình, đừng chép thư mục kho, đừng xóa `app.lock`.

## Kiểm lớp đứng giữa

Nếu một client cần một máy chủ trung gian, viết một tệp JSON cho phép kiểm biết cách chạy nó. `{cad}` và `{data}` được
thay bằng chương trình và kho của phép thử:

```json
{ "command": "C:\\duong\\dan\\node.exe", "args": ["C:\\duong\\dan\\adapter.mjs", "{cad}", "--data-dir", "{data}"], "prefix": "" }
```

`prefix` là phần thêm trước tên công cụ, nếu có. Kết quả nằm ở `facts.adapter.differences`: mỗi dòng là một công cụ và một
trường (`description`, `inputSchema`, `outputSchema`, `annotations`) không còn như máy chủ thật. Đạt là bảng trống. Mất một công cụ,
thêm một công cụ, hay một công cụ được nới quyền đều là hỏng.

## Giới hạn

- C1 và C2 là hai tiến trình của phép kiểm. Chúng chứng minh hai trợ lý *có thể* dùng chung kho, không chứng minh Claude
  hay Codex đã dùng.
- Cảnh hai thư mục cùng tên được dựng bằng không gian mount riêng của Linux, cần quyền quản trị. Bản Microsoft Store thật
  chưa thử.
- Hai tài khoản Windows trên một máy chưa thử.
- Ca kho chỉ đọc không chạy được bằng tài khoản root. Ca khóa đang bị giữ dừng một tiến trình bằng tín hiệu nên không chạy trên Windows.
- Hủy một lời gọi ngay khi vừa gửi thì lệnh vẫn có thể chạy hết, đúng như giao thức cho phép. Sau khi hủy một lệnh ghi, đọc
  lại danh sách dự án trước khi gửi lại.
- CAD không chạy firmware. Một trace giả có hash tính lại vẫn đúng hợp đồng, và chỉ Mạch Lab chạy lại mới phát hiện được.

## Bàn giao

`handoff.mjs` gom kết quả thành `connect-handoff/v1`: `cad-contract.json`, schema của nó, phép kiểm này, bằng chứng đã ẩn
đường dẫn, `SHA256SUMS`. `cad-contract.json` không bao giờ nằm trong commit: nó nói về commit.

Test: `node --test cad3d-mcp/connect/tests/*.test.mjs` từ `apps`, sau khi dựng bản phát hành. `CAD3D_MCP` trỏ tới một bản khác.
