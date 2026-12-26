# Phần CAD3D phải xong trước khi đóng băng

Dùng cho vòng 11. **Vòng 10.1 chưa đóng băng gì**, và ô nào cũng để trống cho tới khi có bằng chứng của đúng cặp cuối.

Danh sách chính, cách khóa cặp và mẫu manifest nằm ở Mạch Lab: [`docs/freeze-checklist.md`](https://github.com/vansyson1308/labwired-core/blob/claude/hardware-studio-r10-1/docs/freeze-checklist.md). Trang này chỉ thêm việc riêng của CAD3D.

Tên gọi duy nhất được dùng: **ứng viên nội bộ, mô phỏng, chưa xác nhận trên máy chủ dự án**. Không phải bản sản xuất, không phải bản phát hành.

## Khóa cặp

- Lab chọn cặp ở `apps/hardware-demo/package/cad-sha.txt`. CAD3D không ghi ngược SHA của Lab vào mã, nên hai commit không phải biết nhau trước.
- Manifest nằm **ngoài cả hai commit**, có: hai SHA 40 ký tự; SHA-256 của `docs/round10-contract.json` và `docs/timed-policy.v1.json`; Rust 1.99.0 và SHA-256 của `apps/Cargo.lock`; phiên bản Node, Python, `cadquery-ocp`; URL từng lần CI và trạng thái từng job; tên và SHA-256 từng tệp bằng chứng.
- Sửa một dòng mã sau lần kiểm cuối thì kiểm lại cả cặp. Commit chỉ đổi tài liệu thì ghi riêng, kèm `git diff --stat` cho thấy không tệp nào của chương trình đổi.

## Tài liệu: đọc lại và sửa, không chỉ xem qua

- [ ] [README gốc](../README.md): phần fork, bảng tương thích, đường bắt đầu nhanh; giữ nguyên phần của dự án gốc
- [ ] README ứng dụng: [`plate-studio`](../apps/plate-studio/README.md), [`cad3d-mcp`](../apps/cad3d-mcp/README.md), [`synthesis`](../apps/synthesis/README.md); [`AGENTS.md`](../AGENTS.md)
- [ ] `PERSONAL-SETUP.md` và README ứng dụng của Lab
- [ ] Mô tả công cụ MCP, `cad_capabilities`, schema và ví dụ, đối với hành vi thật
- [ ] Nhật ký thay đổi: phần ứng dụng ở [`hardware-studio-progress.md`](hardware-studio-progress.md); `CHANGELOG.md` gốc là của kernel, giữ nguyên lịch sử
- [ ] Bảng tương thích: kho và gói của vòng nào mở được bằng bản nào
- [ ] [Hướng dẫn dựng](build-ca-nhan.md): `$sha` là commit đã thử, bảng toolchain đúng với lần CI cuối, mục quay về bản cũ
- [ ] Mọi liên kết mở được; không điểm bắt đầu nào trỏ về nhánh cũ
- [ ] Mọi lệnh chạy được từ checkout sạch. Không câu nào bảo bỏ qua cảnh báo của trình duyệt hay Windows

## Chương trình, trên đúng cặp cuối

- [ ] Bộ thử đủ trên Linux và Windows. Test nào bị bỏ qua thì nêu tên và lý do
- [ ] Bài hai nét, R2, đề bất khả thi, cam lệch 10°, gói bị sửa
- [ ] Biến thể theo seed sinh **sau** khi khóa SHA
- [ ] Đọc lại STEP bằng Open CASCADE. `cadquery-ocp` 8.0.1.1.0 đang ghim đã bị rút trên PyPI, lý do ghi ở đó là “License fixes in newer release”. Nó chỉ dùng khi kiểm, không nằm trong gói nào giao đi, và cài bằng `==` vẫn được. Trước khi đóng băng: đọc giấy phép của bản mới, đổi cùng lúc ở cả hai repo, chạy lại mọi phép kiểm dùng nó
- [ ] Gói và lời duyệt của vòng 8, 9, 10 và 10.1; kho cũ mở bằng bản mới, rồi quay về bản cũ từ `backup/models`
- [ ] Hợp đồng ở commit cuối có đúng SHA-256 mà Lab ghi
- [ ] Một AI mới, qua MCP thật, với đề chưa có trong kho mã. Ghi loại client, số lần gọi, lỗi, chỗ tự sửa

## Chỉ chủ dự án quyết định được

- [ ] Phạm vi đóng băng, gồm hoặc không gồm [đầu ra phụ trên cùng trục](round10-1-results.md#thăm-dò-thêm-một-đầu-ra-phụ-trên-cùng-trục)
- [ ] macOS: chạy hay ghi rõ là không hỗ trợ
- [ ] Đưa các nhánh về `main`, cùng hai cổng nguồn gốc và phụ thuộc của kho
- [ ] Chạy thử trên máy của mình
- [ ] Đồng ý đóng băng. Không chương trình hay agent nào đánh dấu thay ô này

## Lệnh phục hồi phải thử lại

Sao lưu, phục hồi, lên bản mới và quay lại bản cũ: [`build-ca-nhan.md`](build-ca-nhan.md#sao-lưu-và-phục-hồi). Thử trên **bản chép** của kho trước. Dùng qua Mạch Lab thì theo `Doctor` và `Rollback` của Lab.
