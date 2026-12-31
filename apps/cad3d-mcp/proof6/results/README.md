# Kết quả đã đọc

Mỗi tệp nói về đúng một gói trên đúng một hệ. Không cộng các tệp với nhau. Số trong đây do [`../report.mjs`](../report.mjs) tính lại từ từng ca.

Đọc [`KET-QUA.md`](KET-QUA.md) trước: nó nói từng tệp dưới đây thuộc lượt CI nào và đạt hay hỏng.

| Tệp, thư mục | Là gì |
|---|---|
| `moc-noi-thang*.json`, `.md` | Bảng hủy theo từng mốc, nối thẳng `cad3d-mcp`, bản cũ và bản đã sửa, mỗi tệp một lượt |
| `linux-ci-…`, `windows-ci-…` | Gói do bên CAD dựng lại từ nguồn của bên Mạch Lab, tên thư mục mang nguồn Lab |
| `a-linux-…`, `a-windows-…` | Gói do bên Mạch Lab dựng, đọc từ nhật ký thô của họ, tên thư mục mang công thức gói |
| [`xac-nhan-a.json`](xac-nhan-a.json) | Lời xác nhận theo mã băm của từng gói bên Mạch Lab, do [`../confirm.mjs`](../confirm.mjs) viết. Gói không có tên ở đây là gói chưa được xác nhận |
| [`v8-truoc-sau`](v8-truoc-sau) | Máy chủ Mạch Lab khi V8 bị ép bỏ mã: `…-truoc` là gói còn lỗi, `…-sau` là gói đã sửa, `…-lap` là gói đã sửa chạy liên tục 50 phút mà không ép. `linux` là máy của bên CAD, `ubuntu-ci` và `windows-ci` là lượt 52955615443. Của lượt 52953293591 trên Windows chỉ còn nhật ký, vì job bị dừng trước khi in báo cáo |

[`SHA256SUMS-bo-kiem-05.txt`](SHA256SUMS-bo-kiem-05.txt) không phải kết quả: đó là mã băm từng tệp của bộ kiểm bản 5, đọc bằng git từ `3fe64f72aa12e648cfbb086ba5eb520147de12a3`.
