# Kết luận của bên CAD cho bốn thành phần của bên Mạch Lab

Bản máy đọc: [`components.json`](components.json) (từng tệp, từng nguồn) và [`approved.json`](approved.json) (bốn mã cho bộ chạy, theo khuôn của `review4/approved.json`).

**Phạm vi của chữ ACCEPTED:** đã đọc nguồn, đã tự dựng lại ra đúng mã, và bộ kiểm được phép tự mở nó. Không phải duyệt phát hành, không phải đã thử trong ứng dụng thật có đăng nhập. Đổi một byte là phải đọc lại.

| Thành phần | Mã nội dung (SHA-256) | Kết luận |
|---|---|---|
| `claude-plugin` | `2141f47390e99188adf083d26bdf631adad7c9fd7816fd39e15b9319bab4238c` | ACCEPTED |
| `antigravity` | `749ad9e50aaf3c94e4cbf303654f285d32c07b70e83185e9a9aa151b9ca795dd` | ACCEPTED |
| `codex-plugin` | `61991782708549bd2fcd3366a4172a02cc4573e36f5a3035b41d5fe368aff0a0` | ACCEPTED |
| `mcpb`, nội dung | `15bbb6be4e9c16ec7eeea430436594bd65326af65d83a23a55ccc51c4a5afff4` | ACCEPTED |
| `mcpb`, tệp `.mcpb` | `ed0016b7bb5facab96d992c612afad416b2159372bc09fda166e133cb53209d2` | ACCEPTED |

Mã nội dung là SHA-256 của các dòng `đường dẫn NUL sha256 LF`, xếp theo đường dẫn. Bốn mã này **do bên CAD tự đếm trên bản tự dựng**, rồi mới so với danh mục của bên Lab.

## Nguồn đã đọc

| | |
|---|---|
| Repo | `https://github.com/vansyson1308/labwired-core` |
| Commit nguồn mà danh mục nêu | `04b89c0e4aaf951331de2d811db8939f611df5a9` |
| Danh mục | `apps/connect/phat-hanh/can-duyet.json` ở `0277e444b56ea75bbdcd4d6ec704aba65a72e7fe`, SHA-256 `e4120cebe9c73d44c649922dd253a85145192e1d67d1325fa3b00d77292c1a47` |
| Đã dựng lại từ | `6725e750f4caa846a42c2e4af3f0586c5c579a77`, `67beb6efae2eb90585b2be632f1c63d754b68127` và `48432f895d63bcc1954b74b373a6bab63f091621`; cả ba ra cùng bốn mã. Commit `d240b078da90e1ea314b9ce0c2b5e19d21501ebe` không đổi tệp nguồn nào của bốn thành phần |

## Dựng lại và so

Đứng ở bản checkout của Lab, với một thư mục mới `$MOI`:

```bash
node apps/connect/plugins/dung.mjs --out "$MOI/plugin"
```

```bash
node apps/connect/mcpb/dong-goi.mjs "$MOI"
```

Rồi đứng ở `apps/cad3d-mcp` của nhánh này:

```bash
node proof6/components.mjs --built "$MOI" --list LAB/apps/connect/phat-hanh/can-duyet.json
```

Mã thoát 0 là cả bốn đúng byte đã đọc và giữ đúng các luật dưới đây. Bộ đọc này viết riêng, không dùng dòng mã nào của bên Lab.

## Đã xem gì ở từng thành phần

| | Ba plugin | Tiện ích `.mcpb` |
|---|---|---|
| Có gì | Chỉ chữ và một ảnh PNG. Không tệp chạy được | 9 tệp `.mjs`, `manifest.json`, `LICENSE` |
| Khởi chạy | Đúng một máy chủ `studio`: `hardware-ai-studio-mcp --from claude`, `antigravity`, `openai` | `node ${__dirname}/apps/connect/mcpb/index.mjs`, không đặt biến môi trường |
| Quyền | Không hook, không lệnh, không agent, không danh sách máy chủ thứ hai | Mở chương trình ở bốn tệp đã đọc: cad3d-mcp, máy chủ Lab, Studio, và lệnh của client |
| Mạng | Không có mã | Chỉ `http://127.0.0.1`, đúng cổng mà Studio ghi. Không mở cổng nào |
| Dữ liệu | Không giữ, không gửi. Câu trả lời của công cụ đi tới dịch vụ AI mà người dùng đang dùng, sau lớp che `hsa.agent-view.v1` | Như bên trái. Không telemetry |
| Trùng công cụ | Một nguồn tên `studio`. Đường khác đang mở thì chỉ còn `studio_connection_status` | Như bên trái |
| Phụ thuộc | Không. Cần lệnh do bộ cài đặt sẵn; thiếu thì client báo, plugin không tự tải | Chỉ các phần có sẵn của Node. Không gói npm |

## Khuyến nghị, không chặn

1. `SKILL.md` dặn đúng là không gọi lại lệnh ghi bị hủy và phải đọc lại danh sách. Chưa nói phải làm gì khi có **nhiều nháp cùng tên**. Nên thêm: "chưa xác định, để người dùng chọn".
2. Lời gọi bị hủy mà không bao giờ có trả lời thì nằm lại trong `unsettledWrites` tới khi đóng kết nối. Đúng ý an toàn, nhưng nên ghi rõ trong tài liệu.
3. Dòng `outcome: unknown` của một lệnh **tạo** không mang mã dự án, vì chưa ai biết. Trợ lý không được đoán theo tên; xem phép thử L03 ở [`../README.md`](../README.md).

Sửa theo khuyến nghị 1 là đổi nội dung cả ba plugin và tiện ích: mã đổi, phải đọc lại.

## Không nằm trong kết luận này

Ứng dụng Studio, trang web, bộ cài, tệp EXE, chữ ký, và hành vi trong client thật có đăng nhập.
