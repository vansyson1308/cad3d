# Báo cáo đọc độc lập, Windows Server CI: PASS

Chỉ nói về đúng gói, đúng hệ ở expect. Ba bộ báo riêng, không cộng thành một số. Đây là số phép kiểm, không phải số tính năng hay số người dùng. Windows Server CI không thay cho Windows 11. Không dòng nào là phiên có người đăng nhập, là chữ ký hay là duyệt phát hành.

| Thứ | Giá trị |
|---|---|
| Gói ZIP, SHA-256 | `1ef55ddc728a38228d479179a97952e8b8cae940e8ac6318b6213ed2892ff0fa` |
| Ai dựng, ai chạy | A, A_CI |
| Nguồn Lab | `f461406d286ef4feaa1dc21e1f98ef673ca47fcb` |
| Runtime CAD | `7c0a0c7cbbcbc2dde1129c2cc71fc54661707b10` |
| CI | https://github.com/vansyson1308/labwired-core/actions/runs/53268720541 |
| Bộ kiểm v4 | `b70a7a2f4ae6281b95bc397ec9c4991530aae2630368039af9a4dc7d421b056d` |
| Bộ kiểm v5 | `faf526eb5698dc7a464743face1cbc8ab98e3a80acfc37fc4f10855e963df66d` |
| Bộ kiểm v6 | `ec7eac3231023a86c68945ec450cc2f7619d1f62e28be455e284fe3ab8d29434` |

## Mức bằng chứng

| Mức | | Vì sao |
|---|---|---|
| A_SELF_TESTED | NOT_SAID | là lời của bên A, bộ đọc này không nói thay |
| B_PROBE_ON_A_CI | PASS |  |
| B_REVIEWED_REPORT | PASS |  |
| B_RERAN_SAME_BYTES | NOT_RUN | bên B chưa chạy lại trên cùng tệp |

## Từng tuyến

| Tuyến | Kết luận | v4 | v5 | v6 |
|---|---|---|---|---|
| Nối thẳng cad3d-mcp | **PASS** |  | 14/14 | 6/6 |
| Claude plugin | **PASS** | 64/64 | 26/26 | 13/13 |
| Antigravity | **PASS** | 62/62 | 26/26 | 13/13 |
| Codex plugin | **PASS** | 63/63 | 26/26 | 13/13 |
| MCPB | **PASS** | 50/50 | 26/26 | 13/13 |
| Codex STDIO | **PASS** | 46/46 | 25/25 | 12/12 |
| STDIO trực tiếp | **PASS** | 46/46 | 25/25 | 12/12 |
| Trang web | **PASS** | 4/4 |  |  |
| Nền v2 | **PASS** | 76/76 |  |  |

v4: bảng cố định 408/408, X08 3/3, cả hai 411/411.
v5: 168/168 theo bảng ca của v5.
v6: 82/82 theo bảng ca của v6.

## Thay mười ca A01–A10 của v2

| Mã cũ | Mã thay | | Còn thiếu |
|---|---|---|---|
| A01 | A01 | PASS |  |
| A02 | A02 | PASS |  |
| A03 | A03-native, A03-agent | PASS |  |
| A04 | A04-native, A04-agent | PASS |  |
| A05 | A05 | PASS |  |
| A06 | A06 | PASS |  |
| A07 | A07 | PASS |  |
| A08 | A08 | PASS |  |
| A09 | A09 | PASS |  |
| A10 | A10 | PASS |  |

connect-handoff-v2.zip: UNVERIFIED. Chỉ chứng minh nguồn của báo cáo cũ. Không có tệp thì ghi UNVERIFIED riêng; việc đó không bỏ qua và không thay cho phép kiểm nào của hợp đồng hiện hành.

## Không bắt buộc và chưa chạy

| Bộ | Ca | Tuyến | Lý do |
|---|---|---|---|
| v4 | X10 | Claude plugin, Antigravity, Codex plugin, MCPB, Codex STDIO, STDIO trực tiếp | Hai tài khoản hệ điều hành: không đọc được kho của nhau: cần hai tài khoản có thật của hệ điều hành. Thẻ kiểm W-10 trong TEST-CARDS.md |
| v4 | X15 | Claude plugin, Antigravity, Codex plugin, MCPB, Codex STDIO, STDIO trực tiếp | Claude Desktop bản MSIX: không có thêm kho nào ẩn trong vùng riêng của gói: cần Claude Desktop bản MSIX thật trên Windows. Thẻ kiểm W-15 trong TEST-CARDS.md; không kết luận từ máy này |
| v4 | G08 | Claude plugin, Antigravity, Codex plugin, MCPB | Máy chủ mở ở chế độ chỉ đọc: không còn công cụ ghi, lệnh ghi bị từ chối, kho không đổi: cần hai mục do bộ cài ghi; plugin không cho đặt tham số của cad3d-mcp |
| v4 | R13 | Claude plugin, Antigravity, Codex plugin, MCPB | Đường nối thẳng: relay chỉ nhận đúng hai dạng; mọi tham số khác bị từ chối với mã 2, kể cả chương trình khác: cần mục do bộ cài ghi, chạy qua relay.mjs |
| v4 | X16 | Antigravity, Codex STDIO, STDIO trực tiếp | Chính trợ lý này đã được bộ cài nối thẳng: đường vào này đứng yên với đúng 1 công cụ trạng thái và nói vì sao; gỡ mục nối thẳng thì lại đủ: cần cách nối thẳng của chính trợ lý này, để có cảnh nối hai lần |
| v4 | C01 | Antigravity, Codex plugin, MCPB, Codex STDIO, STDIO trực tiếp | Chính chương trình claude, không đăng nhập, mở plugin này: tự tìm ra tên lệnh trần, nối được, và đặt đúng tên cho đủ công cụ: ca này chỉ có cho plugin của Claude Code |
| v4 | R01 | MCPB, Codex STDIO, STDIO trực tiếp | Tên lệnh trần của manifest, tìm trên PATH mà host đưa: mọi cách tìm đều ra đúng một tệp, và tệp đó đúng từng byte là lệnh trong gói: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R02 | MCPB, Codex STDIO, STDIO trực tiếp | Tiến trình thật sự chạy sau khi gọi tên trần: lệnh trong gói, rồi Node và tệp máy chủ của chính bộ công cụ đó, không gì khác: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R03 | MCPB, Codex STDIO, STDIO trực tiếp | Một chương trình trùng tên đứng trước trong PATH: bộ kiểm nhận ra trước khi chạy, và cho thấy host sẽ mở nhầm nó; đứng sau thì không sao: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R04 | MCPB, Codex STDIO, STDIO trực tiếp | Host mở từ trước khi PATH có thư mục của lệnh: không tìm thấy, là lỗi cấu hình và nói được cách sửa, không ghi gì: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R05 | MCPB, Codex STDIO, STDIO trực tiếp | Thư mục có dấu tiếng Việt và khoảng trắng, ở hồ sơ, ở PATH và ở chỗ host đứng: mở được: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R06 | MCPB, Codex STDIO, STDIO trực tiếp | Lệnh không còn ở chỗ cài: không có gì chạy thay, và biết là thiếu tệp: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R07 | MCPB, Codex STDIO, STDIO trực tiếp | Một byte thừa ở lệnh, ở Node hoặc ở tệp máy chủ: bộ kiểm nêu đúng tệp và không cho chạy: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R08 | MCPB, Codex STDIO, STDIO trực tiếp | Lệnh tự từ chối khi Node hoặc tệp máy chủ khác biên nhận: mã 3, không mở gì, lời báo không nêu thư mục: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R09 | MCPB, Codex STDIO, STDIO trực tiếp | Tham số lạ: mã 2, không mở gì, không ghi gì: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R10 | MCPB, Codex STDIO, STDIO trực tiếp | Máy không có Node nào trong PATH, và biến của Node bị ai đó đặt sẵn: vẫn mở đủ, bằng Node của bản cài, không nạp mã lạ: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R11 | MCPB, Codex STDIO, STDIO trực tiếp | Cập nhật dở dang: lệnh trỏ sang bản khác, hoặc biên nhận mất hay của bản khác: mã 3, không mở gì: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R12 | MCPB, Codex STDIO, STDIO trực tiếp | Bộ công cụ thiếu Node hoặc thiếu tệp máy chủ: mã 3 kèm lời bảo cài lại: cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | X17 | MCPB, Codex STDIO, STDIO trực tiếp | Claude Chat đã được bộ cài nối thẳng và đang mở: plugin ở host này vẫn có đủ 39 công cụ, gọi được cả hai bên, và cùng một dự án: cần plugin của một host khác Claude Desktop |
| v4 | X08 | Codex STDIO, STDIO trực tiếp | Bản R11 chưa có mã phiên, mở qua chính plugin này: chưa kết luận, rồi nháp thử quyết định: cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | X09 | Codex STDIO, STDIO trực tiếp | Hồ sơ người dùng khác, chưa cài gì: nói rõ là chưa cài, không lấy ứng dụng hay kho của hồ sơ kia: cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | X13 | Codex STDIO, STDIO trực tiếp | Nâng cấp rồi quay lại bản trước bằng bộ cài: cùng dự án, cùng contentHash, đúng bản ở mỗi bước: cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | V03 | Codex STDIO, STDIO trực tiếp | Công cụ tình trạng: lúc sẵn sàng và lúc một tệp của ứng dụng bị sửa, lời nói rõ phải làm gì mà không nêu thư mục nào: cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | X18 | Codex STDIO, STDIO trực tiếp | Cùng một trợ lý có cả tiện ích .mcpb lẫn plugin: chỉ một đường có đủ công cụ, đường kia nói vì sao; hai trợ lý khác tên thì ai cũng đủ: cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | C10 | Nền v2 | Hai kho chép từ một nguồn, cùng đường dẫn, mở cùng lúc (như AppData bị chuyển hướng): mã kho trùng, mã phiên và địa chỉ lộ ra: chỉ dựng được trên Linux; hai kho cùng đường dẫn mở lần lượt có ở S07, còn MSIX thật cần Wind |
| v4 | C18 | Nền v2 | Kho đang bị một tiến trình treo giữ: báo mã, cách xử lý, không giành khóa: Windows không có lệnh ngừng tạm một tiến trình; phần này chỉ chạy trên Linux và macOS |
| v4 | C22 | Nền v2 | Hai tài khoản Windows trên cùng máy, mỗi tài khoản một kho: phép này không tạo tài khoản; cần làm tay với hai tài khoản có thật |
| v4 | A01 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A02 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A03 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A04 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A05 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A06 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A07 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A08 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A09 | Nền v2 | không có kết quả nào cho ca này |
| v4 | A10 | Nền v2 | không có kết quả nào cho ca này |
| v4 | L01 | Nền v2 | không có kết quả nào cho ca này |
| v4 | L02 | Nền v2 | không có kết quả nào cho ca này |
| v4 | L03 | Nền v2 | không có kết quả nào cho ca này |
| v4 | L04 | Nền v2 | không có kết quả nào cho ca này |
| v4 | L05 | Nền v2 | không có kết quả nào cho ca này |
| v4 | L06 | Nền v2 | không có kết quả nào cho ca này |
| v5 | K15 | Nối thẳng cad3d-mcp, STDIO trực tiếp, Codex STDIO | Qua lớp che: mọi câu trả lời và lỗi quanh lệnh hủy không lộ đường dẫn, ở chữ, ở structuredContent, ở _meta, ở lỗi giao thức: cần một plugin hoặc tiện ích, tức đường có lớp che của A |
| v5 | E01 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E02 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E03 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E04 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E05 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E06 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E07 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E08 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E09 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E10 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E11 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | E12 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v5 | K13 | STDIO trực tiếp, Codex STDIO, MCPB, Claude plugin, Codex plugin, Antigravity | Lời gọi hết giờ: nói đúng còn hay không còn bản nháp, không lộ đường dẫn ở chữ lẫn ở trường: cần một mục cấu hình có dòng lệnh của cad3d-mcp để thêm --time-limit; plugin và tiện ích không có |
| v6 | L07 | Nối thẳng cad3d-mcp, Codex STDIO, STDIO trực tiếp | Hủy khi đã ghi mà chưa có câu trả lời: studio_connection_status nói chưa rõ, dặn không gọi lại, chỉ tới cad_list_projects: đường này không có công cụ studio_connection_status |
| v6 | G01 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v6 | G02 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v6 | G03 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v6 | G04 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v6 | G05 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
| v6 | G06 | Nối thẳng cad3d-mcp | không có kết quả nào cho ca này |
