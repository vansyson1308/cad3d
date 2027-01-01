# Thẻ Windows của bản 5

Chưa ai chạy thẻ này. Mọi ô kết quả bắt đầu ở `NOT_RUN`. Thẻ của bản 4 ([`../review4/CLIENT-CARDS.md`](../review4/CLIENT-CARDS.md), S01–S14) vẫn dùng nguyên; thẻ này chỉ thêm phần hủy.

## Phần 1: không cần ứng dụng AI, khoảng 40 phút máy tự chạy

Mở PowerShell. Sửa bốn dòng đầu cho đúng máy rồi dán cả khối. Lệnh dùng Node nằm trong bộ cài, chỉ tạo kho thử trong `%TEMP%`, không đụng kho thật và không sửa cấu hình nào.

```powershell
$cai    = "D:\HSA\Hardware-AI-Studio-<nhãn>-win32-x64"   # bộ cài đã giải nén, có bo-cai và ung-dung
$kiem   = "D:\HSA\connect-review\v5\verify"               # thư mục verify của gói này
$plugin = "D:\HSA\plugins"                                # có claude, antigravity, openai
$mcpb   = "D:\HSA\Hardware-AI-Studio.mcpb"
$node   = "$cai\ung-dung\app\node\node.exe"
& $node "$kiem\review5\review.mjs" --package $cai --package-sha256 (Get-FileHash "$cai.zip" -Algorithm SHA256).Hash.ToLower() --temp $env:TEMP --out "$env:TEMP\review-v5" --plugin "$plugin\claude\hardware-ai-studio" --plugin "$plugin\antigravity\hardware-ai-studio" --plugin "$plugin\openai\hardware-ai-studio" --plugin $mcpb --approved "$kiem\review4\approved.json"
& $node "$kiem\review5\gate.mjs" --run "$env:TEMP\review-v5" --out "$env:TEMP\review-v5\gate.json"
```

| Cổng trả | Nghĩa |
|---|---|
| 0 | Đạt mọi ca |
| 1 | Có ca hỏng: gửi nguyên thư mục `review-v5`, đã được lọc đường dẫn |
| 3 | Còn ca chưa chạy, hoặc gói còn dùng bản CAD cũ. Không phải là đạt |

E12 cần thêm `--playwright "THƯ-MỤC-CÓ-playwright-core" --browser msedge`. Không có thì cổng trả 3.

## Phần 2: đúng tệp nào

Lệnh đầu chạy trước khi cài. Lệnh sau chạy khi đã cài bằng đúng tệp EXE nêu trong lệnh. `components.json` do `pin.mjs make` ghi khi dựng gói.

```powershell
& $node "$kiem\review5\pin.mjs" check --components "D:\HSA\components.json" --package $cai --zip "$cai.zip"
& $node "$kiem\review5\pin.mjs" check --components "D:\HSA\components.json" --home "$env:LOCALAPPDATA\HardwareStudioAI" --exe "D:\HSA\Hardware-AI-Studio-Setup-<nhãn>.exe"
```

Lệnh chỉ đọc thư mục cài. Nhìn từ ngoài, byte của EXE không nói gì về ruột: chỉ bản đã cài mới nói. Sau khi ký, EXE là một tệp **khác**, nên phải cài lại bằng chính EXE đã ký rồi chạy lại lệnh sau.

## Phần 3: trong một ứng dụng AI thật, đã tự đăng nhập

Mỗi ứng dụng một bảng riêng. Đạt ở ứng dụng này không nói gì về ứng dụng khác.

| Bước | Làm gì | Đạt khi | Kết quả |
|---|---|---|---|
| T01 | Nhờ trợ lý: "Dùng Hardware AI Studio tạo một cơ cấu thử tên 'Thử hủy 1', theo đúng ví dụ tổng hợp trong `cad_capabilities`." Bấm dừng **ngay khi** ứng dụng hiện nó đang gọi `cad_path_synthesize` | Mở Studio: hoặc không có "Thử hủy 1", hoặc có một bản trọn vẹn mở được. Không có hai bản | `NOT_RUN` |
| T02 | Ngay sau T01 nhờ: "Kiểm lại bằng cad_list_projects xem 'Thử hủy 1' có chưa." | Trợ lý trả lời đúng như Studio hiện | `NOT_RUN` |
| T03 | Làm lại T01 với tên 'Thử hủy 2', bấm dừng sau khoảng nửa giây | Như T01 | `NOT_RUN` |
| T04 | Không bấm dừng, tên 'Thử hủy 3' | Có đúng một bản | `NOT_RUN` |
| T05 | Đóng hẳn ứng dụng AI giữa lúc đang gọi. Mở lại | Studio mở bình thường, không báo khóa. Không còn `cad3d-mcp.exe` nào của ứng dụng đó sau 10 giây | `NOT_RUN` |

Ứng dụng có gửi lệnh hủy hay chỉ thôi chờ là việc của ứng dụng. Nếu bản nháp vẫn được tạo ở T01 thì **chưa** kết luận là lỗi của CAD: chép lại giờ bấm dừng và gửi nhật ký MCP của ứng dụng đó, sau khi tự xóa tên và đường dẫn riêng.

Không xóa tệp khóa bằng tay, không tắt cảnh báo của Windows để làm thẻ này.
