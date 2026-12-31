# Kết quả vòng 06

Trạng thái phát hành: `RC_INTERNAL`. TRIAL và PUBLIC đóng.

Mỗi bảng dưới đây nói về đúng một cặp chương trình, trên đúng một hệ. Không cộng hai bảng với nhau. Windows ở đây là **Windows Server 2025 trên CI**, không phải Windows 11.

| | |
|---|---|
| Runtime CAD đã sửa | `434e8225242078968154bdcf076fdc466168b58c` |
| Runtime CAD trước khi sửa, để đối chiếu | `de5f00f595e10316ffdb23b2a177d6b7601e3614` |
| Bộ kiểm của lượt chạy | `989da5c7ecfa315dd64072b21c6d205067d14937` |
| Lượt chạy của bên CAD | <https://github.com/vansyson1308/cad3d/actions/runs/52920317941> |

## 1. Lỗi hủy sớm, nối thẳng vào `cad3d-mcp`

Số bản nháp còn lại trên số lần hủy, ở từng mốc. Cùng bộ kiểm cho cả bốn cột. Mỗi hệ dựng cả hai bản từ mã nguồn, trong lượt chạy đó.

| Hủy sau | Windows Server, bản cũ | Windows Server, bản đã sửa | Ubuntu 24.04, bản cũ | Ubuntu 24.04, bản đã sửa |
|---|---|---|---|---|
| 0 ms | 10/10 | 0/10 | 10/10 | 0/10 |
| 1 ms | 10/10 | 0/10 | 10/10 | 0/10 |
| 5 ms | 10/10 | 0/10 | 10/10 | 0/10 |
| 10 ms | 9/10 | 0/10 | 10/10 | 0/10 |
| 15 ms | 10/10 | 0/10 | 10/10 | 0/10 |
| 24 ms | 10/10 | 0/10 | 6/10 | 0/10 |
| 25 ms | 10/10 | 0/10 | 3/10 | 0/10 |
| 30 ms | 10/10 | 0/10 | 1/10 | 0/10 |
| 40 ms | 4/10 | 0/10 | 0/10 | 0/10 |
| 50 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 59 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 60 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 100 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| **Tổng 13 mốc của từng cột** | **83/130** | **0/130** | **60/130** | **0/130** |

Các mốc muộn, nơi bản cũ cũng về 0, **không** chứng minh bản sửa. Bằng chứng nằm ở các mốc sớm và ở phép ép thứ tự ngay dưới. Số mili giây chỉ cho biết lúc gửi, không quyết định đạt hay hỏng.

### Hai thứ tự bị ép bằng điểm chặn trong phép thử, mười lượt mỗi phép

| Phép thử trong `order.rs` | Bản cũ, cả hai hệ | Bản đã sửa, cả hai hệ |
|---|---|---|
| Hủy trước, tạo nháp mới: không được có nháp | hỏng | đạt |
| Hủy trước, sửa nháp có sẵn: nháp giữ nguyên | hỏng | đạt |
| Ghi trước, tạo nháp mới: đúng một nháp | đạt | đạt |
| Ghi trước, sửa nháp có sẵn: thay đổi ở lại | đạt | đạt |

### Các ca hủy còn lại

| | Windows Server, bản cũ | Windows Server, bản đã sửa | Ubuntu, bản cũ | Ubuntu, bản đã sửa |
|---|---|---|---|---|
| Ca bắt buộc đạt | 7/14 | 14/14 | 7/14 | 14/14 |
| Ca hỏng | K02 K03 K05 K07 K10 K11 K12 | không | K02 K03 K05 K07 K10 K11 K12 | không |
| Mất câu trả lời, L01–L06 | không chạy | 6/6 | không chạy | 6/6 |

K15 và L07 là `NOT_RUN` ở đường này vì cả hai cần lớp che của bên Mạch Lab. Chúng được chạy ở các tuyến qua gói, mục 2.

Bảng máy đọc: [`moc-noi-thang.json`](moc-noi-thang.json).

## 2. Các tuyến qua gói cài

**Đang chạy.** Gói được dựng lại từ nguồn của bên Mạch Lab trong CI của bên CAD, một lần cho mỗi hệ. Số sẽ được ghi vào đây khi cả hai hệ xong và đã được đọc lại.

## 3. Gói do bên Mạch Lab dựng

**Chưa xác nhận gói nào.** Khi một gói đạt trọn, mã SHA-256 của nó sẽ nằm ở đây cùng bằng chứng.
