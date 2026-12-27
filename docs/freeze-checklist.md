# Phần CAD3D phải xong trước khi đóng băng

Dùng cho **Hardware Studio AI Personal 1.0**. Trang này là danh sách việc, không phải kết quả: ô nào cũng để trống, vì đánh dấu ở đây là sửa chính commit đang được chứng nhận. Kết quả của đúng cặp cuối nằm trong bản kê ngoài hai commit.

Danh sách chính, cách khóa cặp và bản kê nằm ở Mạch Lab: [`docs/freeze-checklist.md`](https://github.com/vansyson1308/labwired-core/blob/claude/hardware-studio-r11/docs/freeze-checklist.md). Trang này chỉ thêm việc riêng của CAD3D.

Tên gọi duy nhất được dùng: **ứng viên nội bộ, mô phỏng khớp lý tưởng, dựng từ mã nguồn, Windows x64**. Không phải bản sản xuất, không phải bản phát hành.

## Ai kết luận gì

| Trạng thái | Ai ghi | Khi nào |
| --- | --- | --- |
| `CAD_READY` | CAD3D, trong lời bàn giao | CI của đúng commit xanh đủ, tài liệu đã xong. Chỉ nói về CAD3D, không nói về cặp |
| `BLOCKED` hoặc `READY_FOR_OWNER` | Mạch Lab, trong bản kê | sau khi kiểm đúng cặp |
| `OWNER_CONNECTED`, đồng ý đóng băng | chỉ chủ dự án | trên máy của mình. Không chương trình hay agent nào ghi thay |

## Khóa cặp

- Lab chọn cặp ở `apps/hardware-demo/package/cad-sha.txt`. CAD3D không ghi ngược SHA của Lab vào mã, nên hai commit không phải biết nhau trước.
- Sửa một tệp bất kỳ sau lần kiểm cuối, kể cả tài liệu, thì đó là một commit khác và phải kiểm lại cả cặp. Không lấy bằng chứng của commit khác thay vào.
- Bản kê của Lab lấy từ CAD3D: SHA 40 ký tự và mã cây; SHA-256 của [`round11-contract.json`](round11-contract.json), [`timed-policy.v2.json`](timed-policy.v2.json), `round10-contract.json`, `timed-policy.v1.json`, `apps/Cargo.lock` và [`requirements.txt`](../apps/cad3d-mcp/scenario/requirements.txt) của bộ kiểm; Rust 1.99.0; URL lượt CI, trạng thái từng job, bước bị bỏ; tên và SHA-256 từng artifact.

## Tài liệu: đọc lại và sửa, không chỉ xem qua

- [ ] [README gốc](../README.md): phần fork, bảng cặp đi cùng nhau, `main` có gì; giữ nguyên phần của dự án gốc
- [ ] README ứng dụng: [`plate-studio`](../apps/plate-studio/README.md), [`cad3d-mcp`](../apps/cad3d-mcp/README.md), [`parametric`](../apps/parametric/README.md), [`synthesis`](../apps/synthesis/README.md), [`packaging`](../apps/packaging/README.md); [`AGENTS.md`](../AGENTS.md); [lời nhờ mẫu](../apps/cad3d-mcp/docs/nho-mot-tro-ly-ai.md)
- [ ] Mô tả công cụ MCP, `cad_capabilities`, schema và ví dụ, đối với hành vi thật
- [ ] [Nhật ký thay đổi](hardware-studio-progress.md#nhật-ký-thay-đổi) của ứng dụng; `CHANGELOG.md` gốc là của kernel, giữ nguyên lịch sử
- [ ] [Hướng dẫn dựng](build-ca-nhan.md): CI chạy từng lệnh của trang và dựng chính commit đang thử; mục quay về bản cũ
- [ ] [Kết quả vòng 11](round11-results.md)
- [ ] Mọi liên kết và neo mở được; không điểm bắt đầu nào trỏ về nhánh cũ
- [ ] Mọi lệnh cho người dùng chạy được từ checkout sạch, không có chữ giữ chỗ. Không câu nào bảo bỏ qua cảnh báo của trình duyệt hay Windows

## Chương trình, trên đúng commit cuối

- [ ] Bộ thử đủ trên Linux và Windows. Test nào bị bỏ qua thì nêu tên và lý do
- [ ] Bài hai nét, R2, đề bất khả thi, cam lệch 10°, gói bị sửa rồi tính lại mã
- [ ] Biến thể theo seed sinh **sau** khi khóa SHA
- [ ] Đầu ra phụ thêm tay: đúng công thức ở 360 góc đều và góc lẻ, chưa chấm ở mọi câu trả lời, bỏ ray hay gối thì khớp đó là `UNVERIFIED` có tên, tổng hợp lại không xóa nó
- [ ] Xung cuối đến trễ 1.000.000 µs mà đầu đứng yên bị từ chối; hai phía của hạn đúng ở mọi tốc độ được hỗ trợ; mất một bước lúc đầu đứng yên cũng bị từ chối
- [ ] Đọc lại STEP bằng Open CASCADE trên Linux và Windows, với wheel ghim bằng SHA-256; gói vòng 10.1 cho cùng số và cùng kết luận như bản wheel cũ
- [ ] Gói và lời duyệt của vòng 8, 9, 10 và 10.1; kho cũ mở bằng bản mới, sao lưu, rồi quay về bản cũ **trên bản chép**; mốc cũ còn nguyên từng byte
- [ ] Hợp đồng ở commit cuối có đúng SHA-256 mà Lab ghi
- [ ] Một AI mới, qua hai MCP của gói cuối, đề chọn sau khi khóa; do Lab điều phối. Không có thì ghi BLOCKED, không thay bằng kịch bản

## Chỉ chủ dự án quyết định được

- [ ] Chấp nhận phạm vi: một trục, một đầu công tác được chấm; đầu ra phụ ở mức thử nghiệm
- [ ] Chạy trên máy của mình và ghi `OWNER_CONNECTED`
- [ ] Đồng ý đóng băng

Không cần để chốt bản cá nhân: đưa các nhánh về `main`, ký số, macOS, gia công, tổng hợp nhiều đầu ra.

## Lệnh phục hồi phải thử lại

Sao lưu, phục hồi, lên bản mới và quay lại bản cũ: [`build-ca-nhan.md`](build-ca-nhan.md#sao-lưu-và-phục-hồi). Thử trên **bản chép** của kho trước. Dùng qua Mạch Lab thì theo `Doctor` và `Rollback` của Lab.
