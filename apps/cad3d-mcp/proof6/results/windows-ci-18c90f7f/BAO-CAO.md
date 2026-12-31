# Báo cáo đọc độc lập, Windows Server CI: FAIL

Chỉ nói về đúng gói, đúng hệ ở expect. Ba bộ báo riêng, không cộng thành một số. Đây là số phép kiểm, không phải số tính năng hay số người dùng. Windows Server CI không thay cho Windows 11. Không dòng nào là phiên có người đăng nhập, là chữ ký hay là duyệt phát hành.

| Thứ | Giá trị |
|---|---|
| Gói ZIP, SHA-256 | `55ccf039c8adfe92f78bb030babea63b779484b849b459b8bf0c324989d87645` |
| Ai dựng, ai chạy | B, B_CI |
| Nguồn Lab | `18c90f7f48b167f3bb1d6ed02e6a63c2542698d9` |
| Runtime CAD | `434e8225242078968154bdcf076fdc466168b58c` |
| CI | https://github.com/vansyson1308/cad3d/actions/runs/52927537631 |
| Bộ kiểm v4 | `b70a7a2f4ae6281b95bc397ec9c4991530aae2630368039af9a4dc7d421b056d` |
| Bộ kiểm v5 | `faf526eb5698dc7a464743face1cbc8ab98e3a80acfc37fc4f10855e963df66d` |
| Bộ kiểm v6 | `ec7eac3231023a86c68945ec450cc2f7619d1f62e28be455e284fe3ab8d29434` |

## Mức bằng chứng

| Mức | | Vì sao |
|---|---|---|
| A_SELF_TESTED | NOT_SAID | là lời của bên A, bộ đọc này không nói thay |
| B_PROBE_ON_A_CI | NOT_RUN | lượt này không chạy ở CI của bên A |
| B_REVIEWED_REPORT | NOT_RUN | gói này không do bên A dựng |
| B_RERAN_SAME_BYTES | NOT_RUN | gói này do bên B tự dựng từ nguồn của A: SOURCE_PINNED, không phải cùng tệp |

## Từng tuyến

| Tuyến | Kết luận | v4 | v5 | v6 |
|---|---|---|---|---|
| Nối thẳng cad3d-mcp | **NOT_USABLE** |  | 14/14 | 6/6 |
| Claude plugin | **NOT_USABLE** | 64/64 | 26/26 | 13/13 |
| Antigravity | **FAIL** | 61/62 FAIL | 26/26 | 13/13 |
| Codex plugin | **NOT_USABLE** | 63/63 | 26/26 | 13/13 |
| MCPB | **NOT_USABLE** | 50/50 | 26/26 | 13/13 |
| Codex STDIO | **NOT_USABLE** | 46/46 | 25/25 | 12/12 |
| STDIO trực tiếp | **NOT_USABLE** | 46/46 | 25/25 | 12/12 |
| Trang web | **NOT_USABLE** | 4/4 |  |  |
| Nền v2 | **NOT_USABLE** | 76/76 |  |  |

Không có số tổng nào: có kết quả không dùng được.

## Thay mười ca A01–A10 của v2

| Mã cũ | Mã thay | | Còn thiếu |
|---|---|---|---|
| A01 | A01 | BLOCKED | kết quả không dùng được |
| A02 | A02 | BLOCKED | kết quả không dùng được |
| A03 | A03-native, A03-agent | FAIL | antigravity A03-native FAIL |
| A04 | A04-native, A04-agent | BLOCKED | kết quả không dùng được |
| A05 | A05 | BLOCKED | kết quả không dùng được |
| A06 | A06 | BLOCKED | kết quả không dùng được |
| A07 | A07 | BLOCKED | kết quả không dùng được |
| A08 | A08 | BLOCKED | kết quả không dùng được |
| A09 | A09 | BLOCKED | kết quả không dùng được |
| A10 | A10 | BLOCKED | kết quả không dùng được |

connect-handoff-v2.zip: VERIFIED. Chỉ chứng minh nguồn của báo cáo cũ. Không có tệp thì ghi UNVERIFIED riêng; việc đó không bỏ qua và không thay cho phép kiểm nào của hợp đồng hiện hành.

## Hỏng hoặc không dùng được

- v4 antigravity A03-native hỏng: SERVER_GONE: the server ended (2147483651): 6: 000001AA40540526

## Không bắt buộc và chưa chạy

| Bộ | Ca | Tuyến | Lý do |
|---|---|---|---|
| v4 | X10 | Claude plugin, Antigravity, Codex plugin, MCPB, Codex STDIO, STDIO trực tiếp | cần hai tài khoản có thật của hệ điều hành. Thẻ kiểm W-10 trong TEST-CARDS.md |
| v4 | X15 | Claude plugin, Antigravity, Codex plugin, MCPB, Codex STDIO, STDIO trực tiếp | cần Claude Desktop bản MSIX thật trên Windows. Thẻ kiểm W-15 trong TEST-CARDS.md; không kết luận từ máy này |
| v4 | G08 | Claude plugin, Antigravity, Codex plugin, MCPB | cần hai mục do bộ cài ghi; plugin không cho đặt tham số của cad3d-mcp |
| v4 | R13 | Claude plugin, Antigravity, Codex plugin, MCPB | cần mục do bộ cài ghi, chạy qua relay.mjs |
| v4 | X16 | Antigravity, Codex STDIO, STDIO trực tiếp | cần cách nối thẳng của chính trợ lý này, để có cảnh nối hai lần |
| v4 | C01 | Antigravity, Codex plugin, MCPB, Codex STDIO, STDIO trực tiếp | ca này chỉ có cho plugin của Claude Code |
| v4 | R01 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R02 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R03 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R04 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R05 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R06 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R07 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R08 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R09 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R10 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R11 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | R12 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin gọi lệnh hardware-ai-studio-mcp của bản đã cài |
| v4 | X17 | MCPB, Codex STDIO, STDIO trực tiếp | cần plugin của một host khác Claude Desktop |
| v4 | X08 | Codex STDIO, STDIO trực tiếp | cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | X09 | Codex STDIO, STDIO trực tiếp | cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | X13 | Codex STDIO, STDIO trực tiếp | cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | V03 | Codex STDIO, STDIO trực tiếp | cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | X18 | Codex STDIO, STDIO trực tiếp | cần một plugin hoặc tiện ích; hai mục do bộ cài ghi không có phần này |
| v4 | C10 | Nền v2 | chỉ dựng được trên Linux; hai kho cùng đường dẫn mở lần lượt có ở S07, còn MSIX thật cần Windows và ứng dụng thật |
| v4 | C18 | Nền v2 | Windows không có lệnh ngừng tạm một tiến trình; phần này chỉ chạy trên Linux và macOS |
| v4 | C22 | Nền v2 | phép này không tạo tài khoản; cần làm tay với hai tài khoản có thật |
| v4 | A01 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A02 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A03 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A04 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A05 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A06 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A07 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A08 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A09 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | A10 | Nền v2 | cần lớp đứng giữa của Mạch Lab (--adapter) |
| v4 | L01 | Nền v2 | cần một Studio đang mở sẵn (--studio và --data-dir) |
| v4 | L02 | Nền v2 | cần một Studio đang mở sẵn (--studio và --data-dir) |
| v4 | L03 | Nền v2 | cần một Studio đang mở sẵn (--studio và --data-dir) |
| v4 | L04 | Nền v2 | cần một Studio đang mở sẵn (--studio và --data-dir) |
| v4 | L05 | Nền v2 | cần một Studio đang mở sẵn (--studio và --data-dir) |
| v4 | L06 | Nền v2 | cần một Studio đang mở sẵn (--studio và --data-dir) |
| v5 | K15 | Nối thẳng cad3d-mcp, STDIO trực tiếp, Codex STDIO | cần một plugin hoặc tiện ích, tức đường có lớp che của A |
| v5 | E01 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E02 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E03 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E04 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E05 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E06 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E07 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E08 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E09 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E10 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E11 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | E12 | Nối thẳng cad3d-mcp | phần này không được chọn hoặc cột này không có |
| v5 | K13 | STDIO trực tiếp, Codex STDIO, MCPB, Claude plugin, Codex plugin, Antigravity | cần một mục cấu hình có dòng lệnh của cad3d-mcp để thêm --time-limit; plugin và tiện ích không có |
| v6 | L07 | Nối thẳng cad3d-mcp, Codex STDIO, STDIO trực tiếp | đường này không có công cụ studio_connection_status |
| v6 | G01 | Nối thẳng cad3d-mcp | cần Mạch Lab của gói |
| v6 | G02 | Nối thẳng cad3d-mcp | cần Mạch Lab của gói |
| v6 | G03 | Nối thẳng cad3d-mcp | cần Mạch Lab của gói |
| v6 | G04 | Nối thẳng cad3d-mcp | cần Mạch Lab của gói |
| v6 | G05 | Nối thẳng cad3d-mcp | cần Mạch Lab của gói |
| v6 | G06 | Nối thẳng cad3d-mcp | cần Mạch Lab của gói; trình duyệt, xem --playwright |
