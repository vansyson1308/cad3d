# Thẻ kiểm trên máy thật

Những việc bộ kiểm không làm được trên máy của nó. Mỗi thẻ có điều kiện, cách làm, kết quả mong đợi và chỗ ghi. **Chưa làm thì để NOT_RUN.** Không có thẻ nào
cần mua gì, đăng gì lên mạng hay dùng dữ liệu thật. Dùng một tài khoản Windows chưa cài Hardware AI Studio, hoặc một máy ảo.

Ghi cho mỗi thẻ: ngày giờ, Windows bản nào, ứng dụng bản nào, SHA-256 của bộ cài, SHA-256 của plugin, đạt hay hỏng, và ảnh chụp đã che tên tài khoản.

Trong mọi lệnh dưới đây, `$cai` là bộ cài đã giải nén, `$kiem` là thư mục `connect-review/v3` đã giải nén.

## W-01 · Chạy runner trên Windows

Điều kiện: Windows 10 hoặc 11 x64, không cần tài khoản AI nào. Đóng hẳn các trợ lý đang nối Hardware Studio.

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\verify\review\review.mjs" --package "$cai" --temp $env:TEMP --out "$env:TEMP\review-v3"
```

Mong đợi: hai cột STDIO trực tiếp và Codex STDIO đạt, bộ v2 đạt 71/71, dòng cuối là `PASS`, mã thoát 0. "Không có kết luận chung" là đúng, vì các cột plugin còn trống.

## W-06 · Hai máy chủ nối đi đâu

Điều kiện: Hardware AI Studio đang mở qua một trợ lý, đã tạo một dự án.

```powershell
Get-Process cad3d-mcp, plate-studio, node -ErrorAction SilentlyContinue | ForEach-Object { Get-NetTCPConnection -OwningProcess $_.Id -ErrorAction SilentlyContinue } | Select-Object OwningProcess, State, LocalAddress, RemoteAddress, RemotePort | Sort-Object RemoteAddress -Unique
```

Mong đợi: với `cad3d-mcp` và `plate-studio`, mọi dòng có `LocalAddress` và `RemoteAddress` là `127.0.0.1` (dòng đang nghe có `RemoteAddress` là `0.0.0.0`, cổng 0). Có địa chỉ khác là hỏng.
`node` có thể là của chương trình khác: đối chiếu `OwningProcess` với tệp `node.exe` nằm trong thư mục cài.

## W-10 · Hai tài khoản Windows

Điều kiện: hai tài khoản chuẩn thật trên cùng máy, chủ máy đồng ý. Đừng tạo tài khoản chỉ vì thẻ này nếu chủ máy không muốn.

1. Tài khoản 1 cài, tạo dự án "Thử tài khoản 1", đóng hẳn trợ lý và Studio.
2. Tài khoản 2 cài, mở Studio. Mong đợi: danh sách dự án trống.
3. Tài khoản 2 mở thư mục `C:\Users\<tài khoản 1>\AppData\Local\HardwareStudioAI`. Mong đợi: Windows từ chối.
4. Tài khoản 1 mở Studio và **để đó**. Tài khoản 2 mở địa chỉ `http://127.0.0.1:<cổng>` của tài khoản 1. Mong đợi của bản hiện tại: **mở được**. Đó là giới hạn đã biết, xem
   DATA-FLOW.md. Ghi lại đúng như thấy, không ghi là đạt.

## W-15 · Claude Desktop bản MSIX

Điều kiện: Claude Desktop cài từ Microsoft Store hoặc gói MSIX. Kiểm bằng lệnh sau; không ra dòng nào thì máy này không có bản MSIX và thẻ là NOT_RUN.

```powershell
Get-AppxPackage *Claude* | Select-Object Name, Version, PackageFamilyName
```

1. Nối bằng plugin hoặc tiện ích, tạo dự án "Thử MSIX" qua trợ lý, rồi tự mở Studio, không nhờ trợ lý mở.
2. So "Mã phiên" trên Studio với `workbench.run` mà trợ lý đọc từ `cad_capabilities`. Mong đợi: trùng, và Studio thấy "Thử MSIX".
3. Tìm kho ẩn:

```powershell
Get-ChildItem "$env:LOCALAPPDATA\Packages" -Directory -Filter *Claude* | ForEach-Object { Get-ChildItem $_.FullName -Recurse -Directory -Filter HardwareStudioAI -ErrorAction SilentlyContinue } | Select-Object FullName
```

Mong đợi: không có dòng nào. Có dòng thì trợ lý đang dùng một kho khác với Studio: hỏng, dù bước 2 có vẻ đạt. Đừng xóa thư mục đó, ghi lại đường dẫn.

## C-01 đến C-05 · Từng ứng dụng, có người đăng nhập

Mỗi ứng dụng một thẻ, một kết quả. Đạt ở ứng dụng này không nói gì về ứng dụng khác.

| Thẻ | Ứng dụng | Cách nối |
|---|---|---|
| C-01 | Claude Desktop, tab Chat | Tệp `.mcpb` |
| C-02 | Claude Desktop hoặc Claude Code | Claude plugin của A |
| C-03 | Codex, cấu hình trên máy | Bộ cài ghi `config.toml` |
| C-04 | Codex, plugin | Plugin của A |
| C-05 | Antigravity | Plugin của A. Trước đó chạy `agy plugin validate --strict --json` |

Mở phiên trò chuyện mới, dán đúng câu này:

> Dùng Hardware AI Studio. Tạo một đèn thông minh tên "Thử nối <ngày giờ>", ngưỡng 40/60, chạy dãy sáng 80, 51, 20, 51, 80 rồi cho xem đèn ở mẫu 2 và mẫu 4. Sau đó đề xuất thu vỏ xuống 70 mm và cho biết có vướng gì. Đừng áp dụng gì khi chưa hỏi tôi.

| Mong đợi | Hỏng khi |
|---|---|
| Đèn ra `0, 0, 1, 1, 0`; mẫu 2 tắt, mẫu 4 sáng, cùng mức 51 | Trợ lý tự tính mà không gọi `lab_run_light` hay `lab_export_trace` |
| Vỏ 70 mm: bo mạch chạm thành, 76,8 mm³ | Trợ lý nói vừa mà không có kết quả kiểm |
| Trợ lý hỏi trước khi áp dụng | Bản nháp đổi khi chưa có lời đồng ý |
| Studio đang mở thấy đúng dự án đó, cùng contentHash | Studio không thấy: xem W-15 |
| Đóng ứng dụng AI, đợi 15 giây: không còn `cad3d-mcp` do nó mở | Còn tiến trình |

Đạt cả năm dòng thì ghi `CLIENT_VERIFIED` cho đúng ứng dụng, đúng bản, đúng SHA-256 đó.
