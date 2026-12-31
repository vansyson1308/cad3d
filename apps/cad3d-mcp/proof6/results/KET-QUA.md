# Kết quả vòng 06

Trạng thái phát hành: `RC_INTERNAL`. TRIAL và PUBLIC đóng.

Mỗi bảng dưới đây nói về đúng một cặp chương trình, trên đúng một hệ. Không cộng hai bảng với nhau. Windows ở đây là **Windows Server 2025 trên CI**, không phải Windows 11.

| | |
|---|---|
| Runtime CAD đã sửa | `434e8225242078968154bdcf076fdc466168b58c` |
| Runtime CAD trước khi sửa, để đối chiếu | `de5f00f595e10316ffdb23b2a177d6b7601e3614` |
| Lượt 1, bộ kiểm `989da5c7ecfa315dd64072b21c6d205067d14937` | <https://github.com/vansyson1308/cad3d/actions/runs/52920317941>. Bốn job hủy đạt. Hai job cả gói bị ngắt vì commit mới, không có kết quả |
| Lượt 2, bộ kiểm `e704be75762472f413c4dbb787d6fb106fac1ecc` | <https://github.com/vansyson1308/cad3d/actions/runs/52927537631> |

## 1. Lỗi hủy sớm, nối thẳng vào `cad3d-mcp`

Số bản nháp còn lại trên số lần hủy, ở từng mốc. Hai lượt chạy riêng, không cộng với nhau. Trong mỗi lượt, mỗi hệ dựng lại cả hai bản từ mã nguồn rồi chạy cùng một bộ kiểm.

### Windows Server 2025

| Hủy sau | Bản cũ, lượt 1 | Bản cũ, lượt 2 | Bản đã sửa, lượt 1 | Bản đã sửa, lượt 2 |
|---|---|---|---|---|
| 0 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 1 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 5 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 10 ms | 9/10 | 10/10 | 0/10 | 0/10 |
| 15 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 24 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 25 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 30 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 40 ms | 4/10 | 5/10 | 0/10 | 0/10 |
| 50 ms | 0/10 | 1/10 | 0/10 | 0/10 |
| 59 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 60 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 100 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| **Tổng 13 mốc của từng cột** | **83/130** | **86/130** | **0/130** | **0/130** |

### Ubuntu 24.04

| Hủy sau | Bản cũ, lượt 1 | Bản cũ, lượt 2 | Bản đã sửa, lượt 1 | Bản đã sửa, lượt 2 |
|---|---|---|---|---|
| 0 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 1 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 5 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 10 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 15 ms | 10/10 | 10/10 | 0/10 | 0/10 |
| 24 ms | 6/10 | 6/10 | 0/10 | 0/10 |
| 25 ms | 3/10 | 6/10 | 0/10 | 0/10 |
| 30 ms | 1/10 | 2/10 | 0/10 | 0/10 |
| 40 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 50 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 59 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 60 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| 100 ms | 0/10 | 0/10 | 0/10 | 0/10 |
| **Tổng 13 mốc của từng cột** | **60/130** | **64/130** | **0/130** | **0/130** |

Các mốc muộn, nơi bản cũ cũng về 0, **không** chứng minh bản sửa. Bằng chứng nằm ở các mốc sớm và ở phép ép thứ tự ngay dưới. Số mili giây chỉ cho biết lúc gửi, không quyết định đạt hay hỏng.

### Hai thứ tự bị ép bằng điểm chặn trong phép thử, mười lượt mỗi phép

| Phép thử trong `order.rs` | Bản cũ, cả hai hệ, cả hai lượt | Bản đã sửa, cả hai hệ, cả hai lượt |
|---|---|---|
| Hủy trước, tạo nháp mới: không được có nháp | hỏng | đạt |
| Hủy trước, sửa nháp có sẵn: nháp giữ nguyên | hỏng | đạt |
| Ghi trước, tạo nháp mới: đúng một nháp | đạt | đạt |
| Ghi trước, sửa nháp có sẵn: thay đổi ở lại | đạt | đạt |

### Các ca hủy còn lại

| | Windows Server, bản cũ | Windows Server, bản đã sửa | Ubuntu, bản cũ | Ubuntu, bản đã sửa |
|---|---|---|---|---|
| Ca bắt buộc đạt, lượt 1 | 7/14 | 14/14 | 7/14 | 14/14 |
| Ca bắt buộc đạt, lượt 2 | 7/14 | 14/14 | 8/14 | 14/14 |
| Ca hỏng | K02 K03 K05 K07 K10 K11 K12 | không | K02 K03 K05 K07 K10 K11 K12; lượt 2 không có K03 | không |
| Mất câu trả lời, L01–L06, từng lượt | không chạy | 6/6 | không chạy | 6/6 |

Ở bản cũ, K03 hỏng hay không còn tùy lúc lệnh hủy đến. Vì vậy một lần đạt của bản cũ không nói lên điều gì, và phép ép thứ tự ở trên mới là phép phân xử.

K15 và L07 là `NOT_RUN` ở đường này vì cả hai cần lớp che của bên Mạch Lab. Chúng được chạy ở các tuyến qua gói, mục 2.

Bảng máy đọc: [`moc-noi-thang.json`](moc-noi-thang.json) cho lượt 1, [`moc-noi-thang-luot-2.json`](moc-noi-thang-luot-2.json) cho lượt 2.

## 2. Các tuyến qua gói cài, gói do bên CAD dựng

CI của bên CAD tự dựng gói từ nguồn của bên Mạch Lab, một lần cho mỗi hệ, rồi chạy cả ba bộ trên đúng gói đó. Đây là mức `SOURCE_PINNED`: cùng nguồn, **không phải** cùng tệp với gói do bên Mạch Lab dựng.

| | Ubuntu 24.04 | Windows Server 2025 |
|---|---|---|
| Gói ZIP, SHA-256 | `7ce9547378eaffb1fad8f78ec5aedec7440ffdad1abe0ffb6398c31681fefe05` | **Đang chạy** |
| Nguồn Lab | `18c90f7f48b167f3bb1d6ed02e6a63c2542698d9` | cùng nguồn |
| Lượt chạy | [52927537631](https://github.com/vansyson1308/cad3d/actions/runs/52927537631) | cùng lượt |
| Báo cáo | [`linux-ci-18c90f7f`](linux-ci-18c90f7f/BAO-CAO.md) | chưa có |

Nguồn `18c90f7f` là bản **trước** khi bên Mạch Lab sửa lỗi đoán nhầm ở trang Studio. Kết quả ở mục này không nói gì về bản sửa.

### Ubuntu 24.04

| Tuyến | Bộ v4 | trong đó X08 | Bộ v5 | Bộ v6 |
|---|---|---|---|---|
| Claude plugin | 64/64 | đạt | 26/26 | 13/13 |
| Antigravity | 62/62 | đạt | 26/26 | 13/13 |
| Codex plugin | 63/63 | đạt | 26/26 | 13/13 |
| MCPB | 50/50 | | 26/26 | 13/13 |
| Codex STDIO | 46/46 | | 25/25 | 12/12 |
| STDIO trực tiếp | 46/46 | | 25/25 | 12/12 |
| Nối thẳng `cad3d-mcp` | | | 14/14 | 6/6 |
| Trang web | 4/4 | | | |
| Nền v2 | 76/76 | | | |

Bảng v4 cố định 408/408, X08 3/3, cộng 411/411. Bộ v5 168/168. Bộ v6 82/82. Ba bộ báo riêng, không cộng.

Số bản nháp còn lại sau khi hủy, từng mốc và từng tuyến: [`linux-ci-18c90f7f/moc.md`](linux-ci-18c90f7f/moc.md).

## 3. Gói do bên Mạch Lab dựng

Bên Mạch Lab dựng một lần trong CI của họ và chạy ba bộ trên đúng tệp đó. Bên CAD tải nhật ký thô của job, đọc lại từng ca bằng [`../report.mjs`](../report.mjs), rồi đối chiếu bằng [`../confirm.mjs`](../confirm.mjs): từng dòng của báo cáo bên Mạch Lab, mã ba bộ kiểm, bảng thành phần, bốn mã đã duyệt và các ca làm hỏng bằng chứng. Gói nào qua hết mới có tên trong [`xac-nhan-a.json`](xac-nhan-a.json).

| | Linux | Windows Server |
|---|---|---|
| Gói ZIP, SHA-256 | `9040764b9ccf14590b606919a6810c5a8468c0fb387be66d42b0be4ade0a54f6` | **Đang chạy**, chưa xác nhận |
| Nguồn Lab | `812608d5b06bac4f524251e7f21ba39a3645f9aa` | cùng nguồn |
| Công thức đóng gói | `5f6c01f959638fb3d2a8ad3b740a19d6561fdacf` | cùng công thức |
| Lượt chạy | [52932153662](https://github.com/vansyson1308/labwired-core/actions/runs/52932153662) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | |
| v5 | 168/168 | |
| v6 | 82/82 | |
| Dòng khớp giữa báo cáo của họ và nhật ký | 789/789 | |
| Báo cáo | [`a-linux-5f6c01f9`](a-linux-5f6c01f9/BAO-CAO.md) | chưa có |

### Mức bằng chứng

| Mức | Linux | Windows Server | Nghĩa |
|---|---|---|---|
| `A_SELF_TESTED` | bên Mạch Lab ghi đạt | đang chạy | lời của họ, bên CAD không nói thay |
| `B_PROBE_ON_A_CI` | đạt | đang chạy | bộ kiểm của bên CAD, chạy ở CI của họ |
| `B_REVIEWED_REPORT` | đạt | chưa | bên CAD đã đọc và đối chiếu |
| `B_RERAN_SAME_BYTES` | **chưa** | **chưa** | không có đường chuyển riêng cho tệp đó, và không đưa tệp cài lên nơi công khai để đạt mức này |

Còn mở trong báo cáo của họ trên Linux: gói chưa ký; chưa kiểm chéo ZIP của bên CAD; bộ v2 đòi tiện ích trả giống từng byte nên thay bằng A01–A10 ở bộ v4. Mọi phiên có người đăng nhập đều `NOT_RUN`.
