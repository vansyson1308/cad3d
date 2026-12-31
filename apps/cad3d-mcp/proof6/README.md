# Vòng 06, bên CAD: đối chứng độc lập

Thư mục này **đứng cạnh** [`../review4`](../review4) và [`../review5`](../review5). Hai bộ đó giữ nguyên từng byte. Chương trình CAD cũng không đổi: runtime vẫn là
`434e8225242078968154bdcf076fdc466168b58c`.

## Đường dẫn cố định cho bên Mạch Lab

Ghim theo SHA của commit, không theo tên nhánh.

| Cần gì | Ở đâu |
|---|---|
| Kết luận cho bốn thành phần, để người đọc | [`verdict/KET-LUAN.md`](verdict/KET-LUAN.md) |
| Kết luận, để máy đọc | [`verdict/components.json`](verdict/components.json) |
| Bốn mã theo khuôn `--approved` của bộ chạy | [`verdict/approved.json`](verdict/approved.json) |
| Bộ đọc bốn thành phần, viết riêng, không dùng mã của bên Lab | [`components.mjs`](components.mjs) |

## Năm loại SHA, không thay cho nhau

| Loại | Giá trị |
|---|---|
| Runtime CAD | `434e8225242078968154bdcf076fdc466168b58c` |
| Bộ kiểm bản 5 (đã đóng băng) | `3fe64f72aa12e648cfbb086ba5eb520147de12a3` |
| Bộ kiểm vòng 06 | commit mà bạn đang đọc |
| Nguồn của bốn thành phần | `04b89c0e4aaf951331de2d811db8939f611df5a9` ở repo của bên Lab |
| Mã băm của tệp | nêu ở từng kết quả, không bao giờ thay cho một commit |

## Một lỗi của bộ kiểm ở mốc 05

Ở `3fe64f72…`, phép thử Rust `cancel` hỏng trên Windows vì **hàm phụ của phép thử** đọc một tệp mà bàn làm việc đang khóa. Chương trình không sai. Nhánh 05 không được đẩy
thêm nên bản sửa nằm ở nhánh này, trong `apps/plate-studio/tests/cancel.rs`. Runtime không đổi một byte.
