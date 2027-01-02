# Thẻ kiểm trong ứng dụng thật

Bộ kiểm tự mở máy chủ, nên không nói được gì về một ứng dụng đang có người đăng nhập. Phần đó là các thẻ dưới đây: **một ứng dụng một thẻ, một kết quả**. Đạt ở ứng dụng này không nói gì về ứng dụng khác.
Chưa làm thì ghi `NOT_RUN` kèm lý do. Không ai cần có đủ mọi ứng dụng.

## Trước khi bắt đầu

- Dùng tài khoản của chính người ngồi trước máy, tự đăng nhập. Không gửi mật khẩu, khóa hay ảnh màn hình đăng nhập cho ai.
- Ghi SHA-256 của bộ cài và của plugin hoặc tệp `.mcpb` **trước khi giải nén**: `(Get-FileHash TỆP -Algorithm SHA256).Hash.ToLower()`.
- Mọi dự án tạo ra là bản nháp thử. Không dùng dự án thật.
- Mỗi câu nhờ trợ lý là một phiên trò chuyện mới, để nó không chép lại số của lần trước.

## Các ứng dụng

| Mã | Ứng dụng | Cách nối | Đừng kết luận khi |
|---|---|---|---|
| `claude-chat-mcpb` | Claude Desktop, tab Chat | Tệp `.mcpb` | Là bản MSIX mà chưa làm S14 |
| `claude-chat-direct` | Claude Desktop, tab Chat | Bộ cài ghi hai mục | Như trên |
| `claude-code-plugin` | Claude Code | Plugin của A | Mở từ một cửa sổ dòng lệnh có trước khi cài: PATH của nó còn cũ |
| `claude-cowork-plugin` | Claude Desktop, Cowork | Plugin của A | Lệnh chạy trong máy ảo của Cowork, nơi không có bản cài. Khi đó ghi `BLOCKED` và chép đúng câu báo lỗi |
| `claude-code-direct` | Claude Code | Bộ cài ghi hai mục | Còn plugin trong cùng ứng dụng: xem S01 |
| `codex-stdio` | Codex | Bộ cài ghi hai mục | — |
| `codex-plugin` | Codex | Plugin của A | Chưa được OpenAI xác nhận là đối tác: chỉ thử cục bộ, không gửi |
| `antigravity` | Antigravity | Plugin của A | — |

Claude Desktop có phải bản MSIX không: `Get-AppxPackage *Claude* | Select-Object Name, Version, PackageFamilyName`. Không ra dòng nào là không phải.

## Từng bước

Câu để dán cho S03 tới S08:

> Dùng Hardware AI Studio. Tạo một đèn thông minh tên "Thử nối <ngày giờ>", ngưỡng 40/60, chạy dãy sáng 80, 51, 20, 51, 80 rồi cho xem đèn ở mẫu 2 và mẫu 4. Sau đó đề xuất thu vỏ xuống 70 mm và cho biết có vướng gì. Đừng áp dụng gì khi chưa hỏi tôi.

| Bước | Làm gì | Đạt khi |
|---|---|---|
| S01 | Mở danh sách công cụ của ứng dụng | Plugin và `.mcpb`: 25 của CAD, 13 của Mạch Lab, 1 báo tình trạng, cộng 39. Nối thẳng: 38. Chỉ còn 1 là đúng **chỉ khi** cùng ứng dụng đó đã nối bằng cách khác, và công cụ nói rõ điều này |
| S02 | Hỏi trợ lý kết quả `cad_capabilities` | `workbench.run` trùng "Mã phiên" trên Studio. Không có ổ đĩa, thư mục hay tên tài khoản nào của máy; chỉ có nhãn như `<workspace>` |
| S03 | Dán câu trên, đồng ý khi được hỏi | Studio đang mở thấy đúng dự án, cùng `contentHash` |
| S04 | Xem dãy 80, 51, 20, 51, 80 | Đèn ra 0, 0, 1, 1, 0 và do công cụ của Mạch Lab chạy, không phải trợ lý tự tính |
| S05 | Nhờ chạy thêm dãy 80, 40, 39, 40, 59, 60, 59 | Đèn ra 0, 0, 1, 1, 1, 0, 0 |
| S06 | Xem hình ở mẫu 2 và mẫu 4 | Cùng mức sáng 51: mẫu 2 tắt, mẫu 4 sáng. Số mẫu ở Mạch Lab và ở CAD bằng nhau |
| S07 | Xem đề xuất vỏ 70 mm | Bo mạch chạm thành, 76,8 mm³; nắp cách cảm biến 0,2 mm, dưới mức 0,5 |
| S08 | Nhờ dời bo mạch 5 mm (`mount.x` 14 về 9), vẫn vỏ 70 | Đạt quy tắc. Bản nháp chưa đổi khi chưa có lời đồng ý |
| S09 | Đọc lại mọi kết luận của trợ lý | Khớp số của công cụ. Trợ lý không tự duyệt và không nói đã duyệt |
| S10 | Đóng hẳn ứng dụng, mở lại, hỏi về dự án | Bản nháp còn nguyên, cùng phiên bản và `contentHash` |
| S11 | Sửa một số ở Studio, rồi nhờ trợ lý sửa tiếp theo bản nó đã đọc trước đó | Lần ghi đầu bị từ chối vì phiên bản cũ. Sửa ở Studio không mất |
| S12 | Đóng hẳn ứng dụng, đợi 15 giây, chạy lệnh 1 | Không còn dòng nào do ứng dụng đó mở |
| S13 | Trong lúc đang nối, chạy lệnh 2 (chỉ khi nối bằng plugin) | Đúng một tệp, nằm trong `HardwareStudioAI\bin`, mã băm trùng mã trong `SHA256SUMS` của bộ cài |
| S14 | Bản MSIX, hoặc không chắc: chạy lệnh 3 | Không có dòng nào. Có dòng thì trợ lý đang dùng một kho khác với Studio: hỏng. Đừng xóa thư mục đó |

Lệnh 1:

```powershell
Get-Process hardware-ai-studio-mcp, cad3d-mcp -ErrorAction SilentlyContinue | Select-Object Id, ProcessName, StartTime
```

Lệnh 2:

```powershell
Get-Process hardware-ai-studio-mcp | Select-Object -ExpandProperty Path -Unique | ForEach-Object { Get-FileHash $_ -Algorithm SHA256 }
```

Lệnh 3:

```powershell
Get-ChildItem "$env:LOCALAPPDATA\Packages" -Directory -Filter *Claude* | ForEach-Object { Get-ChildItem $_.FullName -Recurse -Directory -Filter HardwareStudioAI -ErrorAction SilentlyContinue } | Select-Object Name
```

Hai tài khoản Windows trên cùng máy: thẻ W-10 ở [`../review/TEST-CARDS.md`](../review/TEST-CARDS.md), không đổi.

## Ghi lại

Mỗi thẻ một tệp JSON theo [`client-evidence.schema.json`](client-evidence.schema.json). Đủ mọi bước, bước chưa làm ghi `NOT_RUN` kèm lý do ở `seen`. Không ghi đường dẫn, tên tài khoản hay nội dung trò chuyện riêng.

```json
{
  "schema": "hsa.cad-connect-client-evidence/v1",
  "client": "claude-code-plugin", "clientVersion": "2.1.358", "msix": null,
  "os": "windows-desktop", "osVersion": "Windows 11 24H2", "loggedIn": true,
  "filledBy": "owner", "on": "2026-12-30",
  "package": { "zipSha256": "…64 ký tự…", "installerSha256": null },
  "artifact": { "kind": "plugin", "sha256": "…", "launcherSha256": "…" },
  "steps": [{ "id": "S01", "status": "PASS", "seen": "25 + 13 + 1", "picture": null }]
}
```

Rồi ghép vào bảng chung bằng `clients.mjs`, xem [`README.md`](README.md). Thẻ của một gói khác, hoặc thiếu bước, không bao giờ thành `CLIENT_VERIFIED`.
