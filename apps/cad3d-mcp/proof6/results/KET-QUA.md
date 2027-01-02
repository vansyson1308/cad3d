# Kết quả vòng 06

Trạng thái phát hành: `RC_INTERNAL`. TRIAL và PUBLIC đóng.

Mỗi bảng dưới đây nói về đúng một cặp chương trình, trên đúng một hệ. Không cộng hai bảng với nhau. Windows ở đây là **Windows Server 2025 trên CI**, không phải Windows 11.

| | |
|---|---|
| Runtime CAD đã sửa | `434e8225242078968154bdcf076fdc466168b58c` |
| Runtime CAD trước khi sửa, để đối chiếu | `de5f00f595e10316ffdb23b2a177d6b7601e3614` |
| Lượt 1, bộ kiểm `989da5c7ecfa315dd64072b21c6d205067d14937` | <https://github.com/vansyson1308/cad3d/actions/runs/52920317941>. Bốn job hủy đạt. Hai job cả gói bị ngắt vì commit mới, không có kết quả |
| Lượt 2, bộ kiểm `e704be75762472f413c4dbb787d6fb106fac1ecc` | <https://github.com/vansyson1308/cad3d/actions/runs/52927537631> |
| Lượt 3, bộ kiểm `db016a518587258719fb9123c54b53976cabd8f8` | <https://github.com/vansyson1308/cad3d/actions/runs/52950622427>. Bốn job hủy đạt. Hai job cả gói và job lặp bị ngắt vì commit mới, không có kết quả |
| Lượt 4, bộ kiểm `85c6fa0f76006ccd89e92f881f32270b26dbab94` | <https://github.com/vansyson1308/cad3d/actions/runs/52953293591>. Bốn job hủy đạt. Hai job cả gói bị ngắt vì commit mới, không có kết quả; phép ép V8 trên Windows đã xong trước đó |
| Lượt 5, bộ kiểm `e609d5dd35a8c1cb43fa4b59fb38e8e012fa7f41` | <https://github.com/vansyson1308/cad3d/actions/runs/52955615443>. Bốn job hủy đạt |

## 1. Lỗi hủy sớm, nối thẳng vào `cad3d-mcp`

Số bản nháp còn lại trên số lần hủy, ở từng mốc. Năm lượt chạy riêng, không cộng với nhau. “Cũ” là runtime trước khi sửa, “Mới” là runtime đã sửa, số đứng sau là lượt. Trong mỗi lượt, mỗi hệ dựng lại cả hai bản từ mã nguồn rồi chạy cùng một bộ kiểm.

### Windows Server 2025

| Hủy sau | Cũ 1 | Cũ 2 | Cũ 3 | Cũ 4 | Cũ 5 | Mới 1 | Mới 2 | Mới 3 | Mới 4 | Mới 5 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 1 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 5 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 10 ms | 9/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 15 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 24 ms | 10/10 | 10/10 | 10/10 | 7/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 25 ms | 10/10 | 10/10 | 10/10 | 6/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 30 ms | 10/10 | 10/10 | 10/10 | 5/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 40 ms | 4/10 | 5/10 | 9/10 | 0/10 | 9/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 50 ms | 0/10 | 1/10 | 5/10 | 0/10 | 2/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 59 ms | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 60 ms | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 100 ms | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| **Tổng 13 mốc** | **83/130** | **86/130** | **94/130** | **68/130** | **91/130** | **0/130** | **0/130** | **0/130** | **0/130** | **0/130** |

### Ubuntu 24.04

| Hủy sau | Cũ 1 | Cũ 2 | Cũ 3 | Cũ 4 | Cũ 5 | Mới 1 | Mới 2 | Mới 3 | Mới 4 | Mới 5 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 1 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 5 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 10 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 15 ms | 10/10 | 10/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 24 ms | 6/10 | 6/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 25 ms | 3/10 | 6/10 | 10/10 | 10/10 | 10/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 30 ms | 1/10 | 2/10 | 3/10 | 10/10 | 7/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 40 ms | 0/10 | 0/10 | 0/10 | 7/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 50 ms | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 59 ms | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 60 ms | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| 100 ms | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 | 0/10 |
| **Tổng 13 mốc** | **60/130** | **64/130** | **73/130** | **87/130** | **77/130** | **0/130** | **0/130** | **0/130** | **0/130** | **0/130** |

Các mốc muộn, nơi bản cũ cũng về 0, **không** chứng minh bản sửa. Bằng chứng nằm ở các mốc sớm và ở phép ép thứ tự ngay dưới. Số mili giây chỉ cho biết lúc gửi, không quyết định đạt hay hỏng.

### Hai thứ tự bị ép bằng điểm chặn trong phép thử, mười lượt mỗi phép

| Phép thử trong `order.rs` | Bản cũ, cả hai hệ, cả năm lượt | Bản đã sửa, cả hai hệ, cả năm lượt |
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
| Ca bắt buộc đạt, lượt 3 | 8/14 | 14/14 | 7/14 | 14/14 |
| Ca bắt buộc đạt, lượt 4 | 7/14 | 14/14 | 7/14 | 14/14 |
| Ca bắt buộc đạt, lượt 5 | 7/14 | 14/14 | 7/14 | 14/14 |
| Ca hỏng | K02 K03 K05 K07 K10 K11 K12; lượt 3 không có K03 | không | K02 K03 K05 K07 K10 K11 K12; lượt 2 không có K03 | không |
| Mất câu trả lời, L01–L06, từng lượt | không chạy | 6/6 | không chạy | 6/6 |

Ở bản cũ, K03 hỏng hay không còn tùy lúc lệnh hủy đến. Vì vậy một lần đạt của bản cũ không nói lên điều gì, và phép ép thứ tự ở trên mới là phép phân xử.

K15 và L07 là `NOT_RUN` ở đường này vì cả hai cần lớp che của bên Mạch Lab. Chúng được chạy ở các tuyến qua gói, mục 2.

Bảng máy đọc: [`moc-noi-thang.json`](moc-noi-thang.json) cho lượt 1, [`moc-noi-thang-luot-2.json`](moc-noi-thang-luot-2.json) cho lượt 2, [`moc-noi-thang-luot-3.json`](moc-noi-thang-luot-3.json) cho lượt 3, [`moc-noi-thang-luot-4.json`](moc-noi-thang-luot-4.json) cho lượt 4, [`moc-noi-thang-luot-5.json`](moc-noi-thang-luot-5.json) cho lượt 5.

## 2. Các tuyến qua gói cài, gói do bên CAD dựng

CI của bên CAD tự dựng gói từ nguồn của bên Mạch Lab, một lần cho mỗi hệ, rồi chạy cả ba bộ trên đúng gói đó. Đây là mức `SOURCE_PINNED`: cùng nguồn, **không phải** cùng tệp với gói do bên Mạch Lab dựng.

### Gói hiện hành, đã sửa lỗi V8

| | Ubuntu 24.04 | Windows Server 2025 |
|---|---|---|
| Kết luận | **PASS** | **PASS** |
| Gói ZIP, SHA-256 | `be89b73a917fafccfaf29628cf2f5aa0ab023baa6ba80140bf99ff7576165228` | `e46624f2769b816462248af299f2395cab55c54bdab2dcf7fa6a52707ab212b6` |
| Nguồn Lab | `c8e550c152abe32c95cf0abcd88435c874121c6e` | cùng nguồn |
| Công thức đóng gói | `38c3dc001ec22104ea4ad1ab65032b8f3d278981` | cùng công thức |
| Bộ kiểm | `e609d5dd35a8c1cb43fa4b59fb38e8e012fa7f41` | cùng bộ kiểm |
| Lượt chạy | [52955615443](https://github.com/vansyson1308/cad3d/actions/runs/52955615443) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | 408/408, 3/3 |
| v5 | 168/168 | 168/168 |
| v6 | 82/82 | 82/82 |
| Hủy, từng tuyến trong bảy tuyến | 0/10 ở từng mốc trong 13 mốc, 0/130 mỗi tuyến: [`moc.md`](linux-ci-c8e550c1/moc.md) | 0/10 ở từng mốc trong 13 mốc, 0/130 mỗi tuyến: [`moc.md`](windows-ci-c8e550c1/moc.md) |
| Ép V8 trên chính gói này | giữ 6/6 mức: [`pressed.json`](linux-ci-c8e550c1/pressed.json) | giữ 6/6 mức: [`pressed.json`](windows-ci-c8e550c1/pressed.json) |
| Báo cáo từng ca | [`linux-ci-c8e550c1`](linux-ci-c8e550c1/BAO-CAO.md) | [`windows-ci-c8e550c1`](windows-ci-c8e550c1/BAO-CAO.md) |

Mọi tuyến đều đủ ca trên cả hai hệ: v4 64/64, 62/62, 63/63, 50/50, 46/46, 46/46, 4/4, 76/76 theo thứ tự cột cố định, ba cột đầu tính cả X08. Mười ca A01–A10 đều có phép thay thế đạt. Không cộng hai hệ với nhau.

#### Từ ELF tới màn hình

Tệp `bat40-tat60.elf` lấy từ chính gói, 988 byte, SHA-256 `026ce3e188e9e6d5763b7ce5157b59b5618c454971171a0dab247cbe11f758e6`. Sáu tuyến có Mạch Lab, trên cả hai hệ, cho ra cùng từng byte:

| Dãy ánh sáng, bắt đầu từ đèn tắt | Đèn | Độ dài | Tín hiệu đi ra và tệp trong kho CAD |
|---|---|---|---|
| 80, 51, 20, 51, 80 | 0, 0, 1, 1, 0 | 5 | 479 byte, `984ec72061c1260839719a0d1c1d92b46ed1f1cbba5baba663e43063c300490f` |
| 80, 40, 39, 40, 59, 60, 59 | 0, 0, 1, 1, 1, 0, 0 | 7 | 489 byte, `6a258321c5f9bc6e54c2e7154a6944abb2f39f604c7def056f4fe1c422d7e269` |

| Trang thật, đọc sau tín hiệu đã vẽ xong | Trang viết | Ảnh |
|---|---|---|
| Mẫu 2, mức 51 | "Mẫu 2/5 • ánh sáng 51 • đèn TẮT" | khác ảnh mẫu 4 |
| Mẫu 4, mức 51 | "Mẫu 4/5 • ánh sáng 51 • đèn BẬT" | khác ảnh mẫu 2 |

Đổi một bit, sai mã băm, khung cũ, sai phiên và thiếu mẫu cuối đều bị từ chối hoặc bị nhận ra, trên cả sáu tuyến (E07–E10, G04, G05). Dấu vết viết tay W01–W04 không được nhận là của firmware (E11). Mã băm của ảnh khác nhau giữa hai hệ vì trình duyệt khác bản; không so ảnh giữa hai hệ. Bản đọc được của một tuyến: [Ubuntu](linux-ci-c8e550c1/elf-toi-man-hinh-stdio.json), [Windows Server](windows-ci-c8e550c1/elf-toi-man-hinh-stdio.json).

Trang phát lại của bên Mạch Lab: 6/6 ca trên mỗi hệ ([Ubuntu](linux-ci-c8e550c1/trang-demo.json), [Windows Server](windows-ci-c8e550c1/trang-demo.json)). Không trạng thái nào của trang nhận là đã nối. Firmware chạy trong bộ mô phỏng: **không có phép đo phần cứng nào.** N8 vẫn `HISTORICAL / NOT_RETESTED`.

### Gói trước, còn lỗi V8

| | Ubuntu 24.04 | Windows Server 2025 |
|---|---|---|
| Kết luận | **PASS** | **FAIL**, một ca |
| Gói ZIP, SHA-256 | `7ce9547378eaffb1fad8f78ec5aedec7440ffdad1abe0ffb6398c31681fefe05` | `55ccf039c8adfe92f78bb030babea63b779484b849b459b8bf0c324989d87645` |
| Nguồn Lab | `18c90f7f48b167f3bb1d6ed02e6a63c2542698d9` | cùng nguồn |
| Lượt chạy | [52927537631](https://github.com/vansyson1308/cad3d/actions/runs/52927537631) | cùng lượt |
| Báo cáo | [`linux-ci-18c90f7f`](linux-ci-18c90f7f/BAO-CAO.md) | [`windows-ci-18c90f7f`](windows-ci-18c90f7f/BAO-CAO.md) |

Nguồn `18c90f7f` là bản **trước** khi bên Mạch Lab sửa lỗi đoán nhầm ở trang Studio. Kết quả của gói này không nói gì về hai bản sửa sau đó của bên Mạch Lab.

#### Ubuntu 24.04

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

#### Windows Server 2025

| Tuyến | Bộ v4 | trong đó X08 | Bộ v5 | Bộ v6 |
|---|---|---|---|---|
| Claude plugin | 64/64 | đạt | 26/26 | 13/13 |
| Antigravity | **61/62, hỏng `A03-native`** | đạt | 26/26 | 13/13 |
| Codex plugin | 63/63 | đạt | 26/26 | 13/13 |
| MCPB | 50/50 | | 26/26 | 13/13 |
| Codex STDIO | 46/46 | | 25/25 | 12/12 |
| STDIO trực tiếp | 46/46 | | 25/25 | 12/12 |
| Nối thẳng `cad3d-mcp` | | | 14/14 | 6/6 |
| Trang web | 4/4 | | | |
| Nền v2 | 76/76 | | | |

Vì có một ca hỏng, gói này **không có số tổng** và không dùng để kết luận đạt. Các ca hủy đều đạt: 0/10 ở từng mốc trong 13 mốc, 0/130 mỗi tuyến, ở cả bảy tuyến: [`windows-ci-18c90f7f/moc.md`](windows-ci-18c90f7f/moc.md).

**Ca hỏng.** Trong `A03-native` ở tuyến Antigravity, một chương trình Node 22.24.0 của gói tự sập khi đang có lời gọi, mã `0x80000003`, sau 54,7 giây của ca. **Ước** theo tỉ lệ thời gian với cùng ca trên Linux, lúc đó đang ở đoạn gọi các công cụ `lab_*`, là đoạn chạy firmware giả lập. Đã biết và chưa biết:

- Không phải trả lời sai. Client nhận được lỗi ngay, không có số nào giả làm kết quả.
- Cùng ca ở năm tuyến kia đạt. Mở lại rồi chạy đủ 52 lời gọi ngay sau đó, trong `A03-agent`, cũng đạt.
- Lần đó bộ kiểm chỉ giữ dòng cuối của stderr, nên lý do đứng ở đầu đã mất.

**Nguyên nhân.** Một lỗi của V8 trong Node 22.24.0. Khi một hàm JavaScript đang chờ một lời gọi vào WebAssembly mà mã đã tối ưu của nó bị bỏ đi, và lời gọi ấy trả về một đối tượng JavaScript, V8 dừng cả tiến trình: `Fatal error … unreachable code`, trong `Deoptimizer::DoComputeBuiltinContinuation`. Lúc dùng thật, bộ gom rác là thứ bỏ mã, nên hiếm và không đoán trước được. Bên Mạch Lab tìm ra trước; bên CAD tự dựng lại bằng cách khác:

| Mẫu vài dòng của bên CAD, trên Linux, Node 22.24.0 của gói | Kết quả |
|---|---|
| Lời gọi trả về đối tượng (`externref`) | sập |
| Cùng mẫu, trả về số nguyên (`i32`) | không sập |

Rồi ép trên chính gói: gọi `lab_run_axis` trong lúc V8 bị buộc bỏ mã, sáu mức, tối đa bốn vòng mỗi mức. Mỗi dòng là một lượt chạy riêng.

| Nơi chạy | Gói có nguồn Lab `812608d5` | Gói có nguồn Lab `c8e550c1` |
|---|---|---|
| Linux, máy của bên CAD | sập 6/6 mức | giữ 6/6 |
| Windows Server, lượt [52953293591](https://github.com/vansyson1308/cad3d/actions/runs/52953293591) | sập 6/6 mức | giữ 6/6 |
| Windows Server, lượt [52955615443](https://github.com/vansyson1308/cad3d/actions/runs/52955615443) | sập 6/6 mức | giữ 6/6 |
| Ubuntu 24.04, cùng lượt 52955615443 | sập 5/6 mức, mức thưa nhất không sập | giữ 6/6 |

Lần nào sập cũng in đúng lời báo trên. Vòng nào không sập cũng cho kết quả giống từng byte máy chủ không bị ép, ở cả hai gói.

Không ép, gói đã sửa chạy liên tục các lời gọi firmware của A03 trong 50 phút trên bốn máy chủ: Ubuntu 812 vòng, Windows Server 344 vòng, không sập và không sai lần nào. Số đó **không** chứng minh lỗi không bao giờ xảy ra; phép ép trước và sau mới phân biệt được hai gói.

- Chương trình bị sập là máy chủ Mạch Lab, vì engine của nó có lời gọi kiểu đó. `cad3d-mcp` và bàn làm việc viết bằng Rust, không dính. Lớp giữa không gọi engine; `fetch` của Node cũng dùng WebAssembly nhưng ép ở năm mức không sập.
- Lần sập trên Windows ở trên dừng ở khung `6: 000001AA40540526`, mã `0x80000003`. Trong mười hai lần bị ép trên Windows qua hai lượt, sáu lần có cùng mã đó và sáu lần thoát với mã `0xC0000005`; hai trong mười hai lần dừng đúng ở khung 6 với đuôi địa chỉ `0526`, mười lần còn lại dừng ở khung 7. Nói lần sập kia là **cùng** lỗi này vẫn là suy luận, vì thiếu phần đầu của lời báo, nhưng dấu vết trùng nhau.
- Bản sửa của bên Mạch Lab tắt đúng phép tối ưu gây lỗi, không thử lại và không nới hạn chờ. Vì đổi nguồn nên phải dựng gói mới và chạy lại từ đầu; kết quả của gói cũ không chuyển sang.

Phép ép nằm ở [`../again.mjs`](../again.mjs), kết quả trước và sau ở [`v8-truoc-sau`](v8-truoc-sau). [`../witness.mjs`](../witness.mjs) giữ trọn stderr của mọi chương trình bị sập mà không đổi một byte nào của bộ v4 và v5. Lượt sau xanh cũng **không** xóa lần hỏng này.

## 3. Gói do bên Mạch Lab dựng

Bên Mạch Lab dựng một lần trong CI của họ và chạy ba bộ trên đúng tệp đó. Bên CAD tải nhật ký thô của job, đọc lại từng ca bằng [`../report.mjs`](../report.mjs), rồi đối chiếu bằng [`../confirm.mjs`](../confirm.mjs): từng dòng của báo cáo bên Mạch Lab, mã ba bộ kiểm, bảng thành phần, bốn mã đã duyệt và các ca làm hỏng bằng chứng. Gói nào qua hết mới có tên trong [`xac-nhan-a.json`](xac-nhan-a.json).

### Lượt 52932153662, không dùng để bàn giao

Bên Mạch Lab đã dừng lượt này vì tổng kiểm trên Windows hỏng một ca của trang demo. Gói Linux của lượt vẫn được đọc trọn. Lời xác nhận cho nó **không** áp dụng cho gói nào khác.

| | Linux | Windows Server |
|---|---|---|
| Gói ZIP, SHA-256 | `9040764b9ccf14590b606919a6810c5a8468c0fb387be66d42b0be4ade0a54f6` | không xác nhận: job bị dừng trước ba bộ kiểm |
| Nguồn Lab | `812608d5b06bac4f524251e7f21ba39a3645f9aa` | cùng nguồn |
| Công thức đóng gói | `5f6c01f959638fb3d2a8ad3b740a19d6561fdacf` | cùng công thức |
| Lượt chạy | [52932153662](https://github.com/vansyson1308/labwired-core/actions/runs/52932153662) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | |
| v5 | 168/168 | |
| v6 | 82/82 | |
| Dòng khớp giữa báo cáo của họ và nhật ký | 789/789 | |
| Báo cáo | [`a-linux-5f6c01f9`](a-linux-5f6c01f9/BAO-CAO.md) | chưa có |

### Mức bằng chứng của lượt 52932153662

| Mức | Linux | Windows Server | Nghĩa |
|---|---|---|---|
| `A_SELF_TESTED` | bên Mạch Lab ghi đạt | FAIL | lời của họ, bên CAD không nói thay |
| `B_PROBE_ON_A_CI` | đạt | chưa chạy tới | bộ kiểm của bên CAD, chạy ở CI của họ |
| `B_REVIEWED_REPORT` | đạt | chưa | bên CAD đã đọc và đối chiếu |
| `B_RERAN_SAME_BYTES` | **chưa** | **chưa** | không có đường chuyển riêng cho tệp đó, và không đưa tệp cài lên nơi công khai để đạt mức này |

Còn mở trong báo cáo của họ trên Linux: gói chưa ký; chưa kiểm chéo ZIP của bên CAD; bộ v2 đòi tiện ích trả giống từng byte nên thay bằng A01–A10 ở bộ v4. Mọi phiên có người đăng nhập đều `NOT_RUN`.

### Lượt 52942468116, đã bị bản sau thay

Nguồn Lab còn là `812608d5b06bac4f524251e7f21ba39a3645f9aa`, tức **còn lỗi V8 ở mục 2**. Cả hai gói đạt, được đọc trọn và xác nhận theo mã băm, nhưng không phải gói để bàn giao.

| | Linux | Windows Server |
|---|---|---|
| Gói ZIP, SHA-256 | `004d8bb207d4b0497c394fc16cfabc402c1b886ab74ae26824b628705e04338a` | `b9c05b9c4252384e9930c9aed0c23568dd2a7195d9a337630baf42ffa6d963f4` |
| Bộ cài `.exe`, SHA-256 | | `27512aa6e737471bb87b9e7742da87254e5c85010d1d9da41e6446bb65daa8e0` |
| Công thức đóng gói | `79757acdd97883f22006fd44c21395da57c273cb` | cùng công thức |
| Lượt chạy | [52942468116](https://github.com/vansyson1308/labwired-core/actions/runs/52942468116) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | 408/408, 3/3 |
| v5 | 168/168 | 168/168 |
| v6 | 82/82 | 82/82 |
| Dòng khớp giữa báo cáo của họ và nhật ký | 789/789 | 789/789 |
| Báo cáo | [`a-linux-79757acd`](a-linux-79757acd/BAO-CAO.md) | [`a-windows-79757acd`](a-windows-79757acd/BAO-CAO.md) |

Bảng Windows đạt đủ trong khi gói vẫn còn lỗi. Một lượt xanh vì vậy không nói rằng lỗi hiếm này đã hết; phép ép ở mục 2 mới nói được điều đó.

### Lượt 52952076497, ứng viên bàn giao

Bản có sửa lỗi V8 ở mục 2. Bên Mạch Lab nêu hai gói dưới đây là ứng viên bàn giao. Bên CAD đã đọc trọn cả hai và xác nhận theo mã băm.

| | Linux | Windows Server |
|---|---|---|
| Kết luận | **PASS** | **PASS** |
| Gói ZIP, SHA-256 | `d8974398a72a0f60ef80d43935fe5843616fb95808ee55f39ce735c465da0eae` | `0bcf340908c44eff5eb97ca22b4df999273f49157c0f106dd3428094fcd936e0` |
| Bộ cài `.exe`, SHA-256 | | `5b5b742fc8f8491ce6e11e8d28b068dc65cee1b75cf7466e5a9b9bcdbead9d06` |
| Nguồn Lab | `c8e550c152abe32c95cf0abcd88435c874121c6e` | cùng nguồn |
| Công thức đóng gói | `38c3dc001ec22104ea4ad1ab65032b8f3d278981` | cùng công thức |
| Lượt chạy | [52952076497](https://github.com/vansyson1308/labwired-core/actions/runs/52952076497) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | 408/408, 3/3 |
| v5 | 168/168 | 168/168 |
| v6 | 82/82 | 82/82 |
| Dòng khớp giữa báo cáo của họ và nhật ký | 789/789 | 789/789 |
| Báo cáo | [`a-linux-38c3dc00`](a-linux-38c3dc00/BAO-CAO.md) | [`a-windows-38c3dc00`](a-windows-38c3dc00/BAO-CAO.md) |

| Mức | Linux | Windows Server |
|---|---|---|
| `A_SELF_TESTED` | bên Mạch Lab ghi đạt | bên Mạch Lab ghi đạt |
| `B_PROBE_ON_A_CI` | đạt | đạt |
| `B_REVIEWED_REPORT` | đạt | đạt |
| `B_RERAN_SAME_BYTES` | **chưa** | **chưa** |

Ba bộ kiểm của bên CAD chạy trên gói ZIP. Phần cài `.exe`, nâng cấp, quay lại và gỡ là phép thử **của bên Mạch Lab**: nhật ký của họ ghi 1620 tệp đã cài trùng từng byte với gói. Bên CAD đọc thấy lời đó, không tự chạy lại.

Gói chưa ký, nên mục phát hành trong tổng kiểm của họ ghi `BLOCKED`, và mọi phiên có người đăng nhập đều `NOT_RUN`. Ký xong là một tệp khác, phải kiểm lại từ đầu. Vì vậy hai gói này vẫn là `RC_INTERNAL`; `TRIAL` và `PUBLIC` đóng. Windows Server không thay cho Windows 11.

### Lượt 53078875501, bản cuối của CONNECT-07

Sau CONNECT-06, bên Mạch Lab sửa Studio, bộ cài và tài liệu rồi dựng lại. Đó là hai gói **khác** với hai gói ở trên; không kết quả nào ở trên được tính cho chúng. Bên CAD đã đọc trọn nhật ký thô của cả hai job và xác nhận theo mã băm.

| | Linux | Windows Server |
|---|---|---|
| Kết luận | **PASS** | **PASS** |
| Gói ZIP, SHA-256 | `dcd30edae9df560e54ff6e4baa6169133662f3770213d13f7542f00817249b0b` | `e98e4a80d69eed6555f6fff0b4affa59ea361066c9b47636d5d56b3545913eb2` |
| Bộ cài `.exe`, SHA-256 | | `70fc07f89224ca13d1f84f4dc6b68013dd0d302cd038e9b0bfddc2c7a4c48ea0` |
| Nguồn Lab | `89eb61b932bf2dd6c4018139dff79c437343170c` | cùng nguồn |
| Runtime CAD | `434e8225242078968154bdcf076fdc466168b58c` | cùng runtime |
| Công thức đóng gói | `72242735c31ff35d975063184e1f1a93e35b8322` | cùng công thức |
| Lượt chạy | [53078875501](https://github.com/vansyson1308/labwired-core/actions/runs/53078875501) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | 408/408, 3/3 |
| v5 | 168/168 | 168/168 |
| v6 | 82/82 | 82/82 |
| Dòng khớp giữa báo cáo của họ và nhật ký | 789/789 | 789/789 |
| Báo cáo | [`a-linux-72242735`](a-linux-72242735/BAO-CAO.md) | [`a-windows-72242735`](a-windows-72242735/BAO-CAO.md) |

| Mức | Linux | Windows Server |
|---|---|---|
| `A_SELF_TESTED` | bên Mạch Lab ghi đạt | bên Mạch Lab ghi đạt |
| `B_PROBE_ON_A_CI` | đạt | đạt |
| `B_REVIEWED_REPORT` | đạt | đạt |
| `B_RERAN_SAME_BYTES` | **chưa** | **chưa** |

Cài `.exe`, nâng cấp, quay lại và gỡ vẫn là phép thử của bên Mạch Lab. Nhật ký Windows của họ ghi 1621 tệp đã cài trùng từng byte với gói, và sau khi gỡ thì hết ứng dụng, hết lối tắt, Path như cũ, bản vẽ còn. Bên CAD đọc thấy lời đó, không tự chạy lại.

Hai gói chưa ký, mọi phiên có người đăng nhập đều `NOT_RUN`, và Windows Server không thay cho Windows 11. Chúng vẫn là `RC_INTERNAL`; `TRIAL` và `PUBLIC` đóng.

### Lượt 53187597456, sau khi sửa G1 và B7

Hai gói dựng lại với runtime CAD mới, nên là hai gói **khác** với mọi gói ở trên; không kết quả nào ở trên được tính cho chúng. Bên CAD đã đọc trọn nhật ký thô của cả hai job và xác nhận theo mã băm. Nguồn Lab khác lượt trước ở đúng bốn dòng của ứng dụng: dòng ghim runtime CAD và ba chỗ gọi tên tầng tiếp xúc.

| | Linux | Windows Server |
|---|---|---|
| Kết luận | **PASS** | **PASS** |
| Gói ZIP, SHA-256 | `29275c738c25377434f4717c58bb0ed9e58d447b53a37f37fa7c0b249c479ed5` | `45d0056313b5656fe3d1e7d3bf8e86a3c662b5790b3c6cafce577f96dd805252` |
| Bộ cài `.exe`, SHA-256 | | `fcadf3d4b1b6fba17cb2ad35f5b142c51772d674d00509c4c57bc29b09c24db2` |
| Nguồn Lab | `17a1548832d39407d3f1131ad2709ddc3100de7a` | cùng nguồn |
| Runtime CAD | `3f1e703133b2e40cdf8e2d333e3e048a9fb2b90d` | cùng runtime |
| Công thức đóng gói | `3cfcf9e209343d167580d39df584b7c7a91ac4b1` | cùng công thức |
| Lượt chạy | [53187597456](https://github.com/vansyson1308/labwired-core/actions/runs/53187597456) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | 408/408, 3/3 |
| v5 | 168/168 | 168/168 |
| v6 | 82/82 | 82/82 |
| Dòng khớp giữa báo cáo của họ và nhật ký | 789/789 | 789/789 |
| Báo cáo | [`a-linux-3cfcf9e2`](a-linux-3cfcf9e2/BAO-CAO.md) | [`a-windows-3cfcf9e2`](a-windows-3cfcf9e2/BAO-CAO.md) |

| Mức | Linux | Windows Server |
|---|---|---|
| `A_SELF_TESTED` | bên Mạch Lab ghi đạt | bên Mạch Lab ghi đạt |
| `B_PROBE_ON_A_CI` | đạt | đạt |
| `B_REVIEWED_REPORT` | đạt | đạt |
| `B_RERAN_SAME_BYTES` | **chưa** | **chưa** |

Cài `.exe`, nâng cấp, quay lại và gỡ là phép thử của bên Mạch Lab; bên CAD không tự chạy lại. Hai gói chưa ký, mọi phiên có người đăng nhập đều `NOT_RUN`, và Windows Server không thay cho Windows 11. Chúng vẫn là `RC_INTERNAL`; `TRIAL` và `PUBLIC` đóng.

### Lượt 53268720541, sau khi sửa lỗi treo khi hết cổng mạng

Runtime CAD lại đổi, nên đây lại là hai gói **khác**; không kết quả nào ở trên được tính cho chúng. Bên CAD đã đọc trọn nhật ký thô của cả hai job và xác nhận theo mã băm. Nguồn Lab khác lượt trước ở đúng một dòng của ứng dụng là dòng ghim runtime CAD; phần còn lại là thông tin của bản phát hành, mẫu ghi sẵn cho trang xem và phép thử của họ. Trên Linux, `cad3d-mcp` và `plate-studio` trong gói của họ trùng từng byte với hai tệp bên CAD tự dựng. Trên Windows thì không trùng, nên ở đó chỉ nói được là cùng nguồn.

| | Linux | Windows Server |
|---|---|---|
| Kết luận | **PASS** | **PASS** |
| Gói ZIP, SHA-256 | `047ee78aec85b12f29df066bb099c59947bd0f92d2ad4350cff9e33749f02f1f` | `1ef55ddc728a38228d479179a97952e8b8cae940e8ac6318b6213ed2892ff0fa` |
| Bộ cài `.exe`, SHA-256 | | `cf015f401a40642164329074ad77ec3c126764f8363bb57df1d220830d039d1b` |
| Nguồn Lab | `f461406d286ef4feaa1dc21e1f98ef673ca47fcb` | cùng nguồn |
| Runtime CAD | `7c0a0c7cbbcbc2dde1129c2cc71fc54661707b10` | cùng runtime |
| Công thức đóng gói | `f3cfad7d058e5823573ac56e07e513e4f577bbf3` | cùng công thức |
| Lượt chạy | [53268720541](https://github.com/vansyson1308/labwired-core/actions/runs/53268720541) | cùng lượt |
| v4 cố định, X08 | 408/408, 3/3 | 408/408, 3/3 |
| v5 | 168/168 | 168/168 |
| v6 | 82/82 | 82/82 |
| Dòng khớp giữa báo cáo của họ và nhật ký | 789/789 | 789/789 |
| Báo cáo | [`a-linux-f3cfad7d`](a-linux-f3cfad7d/BAO-CAO.md) | [`a-windows-f3cfad7d`](a-windows-f3cfad7d/BAO-CAO.md) |

| Mức | Linux | Windows Server |
|---|---|---|
| `A_SELF_TESTED` | bên Mạch Lab ghi đạt | bên Mạch Lab ghi đạt |
| `B_PROBE_ON_A_CI` | đạt | đạt |
| `B_REVIEWED_REPORT` | đạt | đạt |
| `B_RERAN_SAME_BYTES` | **chưa** | **chưa** |

`K14` đạt ở cả bảy cột trên cả hai hệ. Với một gói dựng từ runtime trước (`3f1e7031`), ca này từng hỏng một lần trên Windows Server, ở lượt [53211694793](https://github.com/vansyson1308/cad3d/actions/runs/53211694793) của bên CAD. Kết quả ở đây không chứng minh đã tìm ra nguyên nhân của lần đó.

Cài `.exe`, nâng cấp, quay lại và gỡ là phép thử của bên Mạch Lab; bên CAD không tự chạy lại. Hai gói chưa ký, mọi phiên có người đăng nhập đều `NOT_RUN`, và Windows Server không thay cho Windows 11. Chúng vẫn là `RC_INTERNAL`; `TRIAL` và `PUBLIC` đóng.
