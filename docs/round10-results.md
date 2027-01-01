# Vòng 10: kết quả

Ngày 2026-12-26, nhánh `claude/round10-inverse`, từ nền `7627a2774b43c6f652308255710e2e666381e238`. Tệp này không ghi SHA của chính nó; SHA bàn giao và lần CI nằm trong lời bàn giao.
Hợp đồng: [`round10-contract.json`](round10-contract.json), bản 6. Vì sao dựng như vậy: [`round10-decision.md`](round10-decision.md).

Mọi con số dưới đây là hình học danh nghĩa trong mô phỏng. **Chưa có gì được đo trên vật thật**, và không câu nào nói về lực, độ bền, dung sai hay khả năng chế tạo.

## Từng tầng

| Tầng | Trạng thái | Căn cứ |
| --- | --- | --- |
| `freedom` | PASS | một tư thế duy nhất cho mọi góc của cả vòng, khép tại 0/360 |
| `nominal` | PASS | bảng dưới; có cả số tệ nhất đã thử và chặn trên cho mọi góc |
| `contact` | PASS | con lăn luôn tựa cam, không cắt lẹm, không góc nhọn, góc áp lực dưới giới hạn, chi tiết gắn cứng áp vào nhau |
| `clearance` | PASS | 91 cặp quét liên tục cả vòng: 81 cặp hở, 10 cặp chỉ chạm ở đúng chỗ đã khai, 0 cặp chưa kết luận |
| `quantization`, `timing`, `stepLoss` | BLOCKED | cần vết điều khiển (`hsa.drive-trace/v1`) của Mạch Lab. CAD3D không tự nghĩ ra |

## Bài chuẩn: hai nét ABC và DE

Một cam đĩa cho mỗi trục X, Y, Z, cùng một trục quay. Đường thực hiện do bộ giải tính từ khối đã dựng; mục tiêu chỉ được đọc ở bước chấm.

| Điều kiện | Ngưỡng | Tệ nhất đã thử | Ở góc | Chặn trên cho mọi góc |
| --- | ---: | ---: | ---: | ---: |
| Sai lệch XY | 0,10 mm | 0,00122 mm | 45,6° | 0,0082 mm |
| Sai lệch XY, RMS | 0,05 mm | 0,00047 mm | | |
| Sai lệch Z theo lịch | 0,10 mm | 0,00085 mm | 165,2° | 0,0065 mm |
| Z khi đi nét | 0,05 mm | 3e-11 mm | 196,2° | 0,0065 mm |
| XY khi nâng, hạ | 0,05 mm | 5e-11 mm | 112° | 0,0047 mm |
| Z khi di chuyển trên cao | ít nhất 2 mm | 2,5 mm | 314,8° | không dưới 2,496 mm |
| Khép vòng XYZ | 0,01 mm | 1e-14 mm | 360° | |

Đã thử 3600 góc cách 0,1° của [0, 360), hai phía của mọi biên (cách 1e-6°), 120 góc lẻ sinh theo seed, và ba vòng liên tiếp. Chấm theo **đúng góc**, không ghép điểm gần nhất. Đi ngược, xáo thứ tự, đứng yên,
nhảy và chạy quá 360° đều cho cùng vị trí.

**Tổng hợp.** Xét hết 774 phương án, 663 phương án giữ được mọi giới hạn. Phương án được chọn, giá trị và vì sao chọn nằm trong câu trả lời của `cad_path_synthesize`.

**Đổi pha một cam 10°, giữ mục tiêu.** Cả ba đều bị bắt, chỉ đúng tên cam, và không nơi nào còn ghi đạt:

| Cam | Lệch XYZ lớn nhất | Ở góc |
| --- | ---: | ---: |
| X | 1,740 mm | 190° |
| Y | 2,321 mm | 40° |
| Z | 1,451 mm | 100° |

**R2 dời một điểm.** Là đề xuất mới, R1 không đổi một byte sau khi tắt hẳn rồi mở lại. R2 phải duyệt lại. XY tệ nhất 0,00117 mm ở 51,6°.

**Bất khả thi.** Đi 2 mm trong 2° bị từ chối với `path_infeasible`: cam X, đoạn `doan_2`, góc 31,0°, góc áp lực 73,9° trong khi giới hạn 30°, muốn giữ thì cần bán kính 185 mm trong khi chỉ được 30 mm, hoặc đoạn phải dài
ít nhất 13°. Đường không khép và hết lượt thử có mã khác hẳn (`invalid_target`, `search_exhausted`).

**Biến thể.** Seed sinh sau khi dựng xong chương trình, đổi điểm, pha, số đoạn, thời lượng. Mỗi seed cho hai đường, mỗi đường được tổng hợp, chấm trên cùng lưới góc và quét cả vòng; cả tám đường đều đạt:

| Seed | Số đoạn, góc bắt đầu | XY tệ nhất | Z tệ nhất |
| ---: | --- | ---: | ---: |
| 77123 | 9 từ 174,96°; 14 từ 119,72° | 0,00120 mm | 0,00091 mm |
| 231095 | 10 từ −21,39°; 5 từ 114,2° | 0,00116 mm | 0,00091 mm |
| 702316 | 19 từ 47,84°; 6 từ −45,29° | 0,00119 mm | 0,00092 mm |
| 7126090 | 16 từ 49,35°; 7 từ 159,74° | 0,00119 mm | 0,00091 mm |

CI dùng số của chính lần chạy làm seed và in ra.

## Kiểm từ bên ngoài

`path_check.py` chỉ nhận gói ZIP, không gọi mã nào của CAD3D. Nó đọc STEP bằng Open CASCADE, tự lấy biên dạng cam từ mặt khối, tự viết 42 phương trình cho 42 ẩn và tự giải, rồi mới mở mục tiêu.

| So | Kết quả |
| --- | --- |
| Đường nó tự giải với `samples.csv` ở 3600 góc | lệch nhiều nhất 7,5e-10 mm |
| XY tệ nhất nó tự tìm ra | 0,00122 mm ở 45,6°, như CAD3D |
| Mép DXF cam 1:1 với mặt khối cam trong STEP | lệch nhiều nhất 1,1e-10 mm |
| Chi tiết trong từng STEP tư thế với `assembly.json` | lệch nhiều nhất 1,4e-9 mm |
| Khoảng cách con lăn với cam; hai chi tiết gắn cứng | nhiều nhất 6e-12 mm; 3e-15 mm |
| Số điều đã xét, R1 và R2 | 79 và 43, đúng cả |
| Quay một cam 10° trong STEP sau khi xuất, tính lại mọi mã | bị bắt, cả ba cam |

## Ngân sách sai số

| Khâu | Phần của nó | Cách biết |
| --- | ---: | --- |
| Thay đường cong bằng cặp cung tiếp tuyến | tới 0,002 mm mỗi cam | bộ dựng biên dạng dừng chia khi đã dưới mức này |
| Giải tiếp xúc và khớp | dưới 1e-9 mm | phần dư của mọi khớp ở `residuals.csv` |
| Ghi STEP, đọc lại bằng Open CASCADE | dưới 2e-9 mm | bảng trên |
| Chặn liên tục giữa các góc | thêm tới 0,007 mm | khoảng số học, chưa phải sai lệch thật |

## Từng mục phải kiểm

| Mục | Kiểm bằng gì | Mã khi hỏng |
| --- | --- | --- |
| Góc áp lực | hướng pháp tuyến ở chỗ tựa với hướng trượt; tệ nhất đã thử và chặn trên cho mọi góc | `pressure_angle_exceeded` |
| Bán kính cong có dấu, cắt lẹm | đọc từng cung của biên dạng đã dựng, so chỗ lõm với bán kính con lăn | `cam_undercut` |
| Góc nhọn, đường nối 0/360 | hướng hai đoạn liền nhau, kể cả đoạn cuối với đoạn đầu | `cam_edge` |
| Tự giao, không kín | biên dạng tự cắt hay hở bị từ chối trước khi đùn; đường lăn đọc lại từ khối phải là một đường kín gồm đoạn thẳng và cung | `profile_open`, `profile_invalid`, `cam_wall_unread`, `cam_wall_unsupported` |
| Mất tiếp xúc, sườn sai | khớp chỉ nhận chỗ tựa ở mặt ngoài của cam; hết chỗ tựa thì không có tư thế nào cho góc đó, và khối của con lăn phải đúng là hình tròn đã khai | `cam_out_of_reach`, `contact_unproven`, `cam_roller_unfit` |
| Hành trình | khoảng của từng khớp, chứng minh trên cả vòng | `travel_exceeded`, `bounds_unproven` |
| Bậc tự do | hạng của hệ phương trình ở từng góc, không lấy từ tên khớp | `underconstrained`, `joints_contradict`, `singular` |
| Đứt chuỗi truyền | hai khối của một khớp gắn cứng phải áp vào nhau | `joint_apart` |
| Xuyên vật liệu | quét liên tục mọi cặp. Cặp cam và con lăn không bị bỏ qua: phần ngoài chỗ tựa vẫn phải hở | `path_overlap`, `path_touching`, `path_unproven` |

## Chi phí

Intel Xeon 2,60 GHz, 4 luồng, Linux, trung vị 5 lần, `node e2e/cost.mjs 5` trong `apps/plate-studio`:

| | Một cam | Cả cụm |
| --- | ---: | ---: |
| Tổng hợp và dựng | 0,05 s (chỉ dựng) | 1,1 s |
| Một tư thế qua HTTP | 3,8 ms | 7,7 ms |
| Chấm đường cả vòng | | 3,0 s |
| Quét cả vòng | 0,7 s | 7,1 s |
| Cặp, khoảng, lần hỏi kernel | 3, 243, 2 | 91, 5656, 161 |
| Tam giác thật đã dựng, của số khối | 3068, 3 | 7648, 12 |
| Hỏi tư thế khi đang quét, chậm nhất | 6 ms | 24 ms |
| Hủy tới lúc dừng hẳn | 2 ms | 5 ms |
| Bộ nhớ cao nhất của tiến trình | 22 MiB | 58 MiB |

Một lưới không được chia mịn thêm khi đã quá 40 000 tam giác. Hết giờ hoặc hết lượt thì phần còn lại là chưa kết luận, không bao giờ là hở.

## Lỗi tìm ra trong vòng này

| Lỗi | Từ đâu | Ai tìm ra | Nay |
| --- | --- | --- | --- |
| Khớp chưa chứng minh trong giới hạn vẫn được tính là sạch; mốc chưa chứng minh mang nhãn như mốc đạt; quét một phần hiện dấu đạt; đổi nguồn mà lời duyệt còn | vòng 9 | test đỏ của 10.0 | đã sửa, xem mục M trong tiến độ |
| `verify` dạng chữ từ chối mọi gói hành trình | vòng 9 | test đỏ | đã sửa |
| Cam cách trục 0,1 mm và con lăn cách chốt 0,1 mm: khai gắn cứng mà không có gì giữ | lát 1 | Mạch Lab | lỗ khít, thêm luật `joint_apart` |
| **Bản lát 1 và lát 2 (`b075bef8`, `8cb7f8f2`) từ chối gói hành trình của vòng 9** với `motion_mismatch`, vì một câu giải thích nằm trong gói đã dài thêm | lát 1 | `old-yes.mjs` | mô hình không có cam xuất lại đúng từng byte; hai gói vòng 9 thật nằm trong test nên CI luôn kiểm |
| Câu “then, chốt hay vít chưa vẽ” chỉ có trong câu trả lời lúc tổng hợp, không theo lời duyệt và gói | lát 1 | Mạch Lab | mỗi khớp gắn cứng là một giả định `held_fixed` trên trang duyệt, trong `sources.json` và `path-proof.json` |
| Quét xong mà bảng duyệt chưa đọc lại thì trang thoáng ghi “Lần quét không cho kết quả” | vòng 9 | CI Linux, lúc máy chậm | trong lúc đọc lại trang vẫn ghi là đang quét |
| Chọn mốc khác để so thì bảng và nút của lần so trước còn đứng dưới tên mốc mới; bấm vào ra một câu tiếng Anh | trước vòng 10 | bài thử trang, lúc máy chậm | phần cũ mất ngay khi chọn, có “So lại” nếu hỏng; đóng bảng giữa chừng không báo lỗi |
| **`cad_path_check` hỏi thêm góc thì `asked.farthestXyMm`, `farthestZMm` luôn bằng 0**, kể cả khi một cam xoay 10° làm lệch 2,32 mm. Phần `proof` và `atAngles` vẫn đúng | lát 1 | Mạch Lab, lúc cho một agent lạ dùng thử | tính từ chính các điểm; test so với `atAngles` ở cả bài đạt và bài lệch |
| Trang ghi “hở ít nhất 0 mm” cho cặp đang áp vào nhau, vì thiếu số bị đọc thành 0 | vòng 9 | rà lại sau lỗi trên | không có số thì không ghi số |
| `target_unproven` không nói chứng minh được bao nhiêu so với hạn nào; đặt `levels.clear` đúng bằng độ cao di chuyển thì không biết phải sửa gì | lát 1 | Mạch Lab, cùng agent ấy | có cả hai số và cách sửa; `cad_capabilities` nói trước |
| Phát chuyển động khi máy chậm: một khung hình trễ nhảy qua vài tư thế, dừng ở 228° và nói sau đó không còn tư thế, trong khi 230° vẫn còn; cũng có thể nhảy qua một khoảng không có tư thế | vòng 9 | CI Linux, lúc máy chậm | đi qua từng tư thế, không bỏ góc nào |
| Bỏ một thay đổi đang gõ: hành trình khớp của bản vừa bỏ vẫn hiện như số hiện hành cho tới khi soát xong | vòng 9 | CI Windows, lúc máy chậm | mờ đi trong lúc chờ như các số khác |
| Hàng số liệu đúng ở biên bị thay bằng hàng cách nó 1e-6° khi vẽ | lát 3 | test trang | đã sửa |
| Hộp báo lỗi lồng hai vùng `alert`: trình đọc màn hình đọc hai lần | lát 3 | test trang | đã sửa |

Gói do các **ứng viên** giữa vòng này xuất ra (`e2d72769` tới `638173aa`) có thể không được bản này nhận, vì giả định đi cùng gói đã đủ hơn và hình học đã đổi. Lời duyệt làm bằng các bản ấy, của mô hình có khớp gắn cứng, thành
`stale`. Đó là các bản để thử, chưa bàn giao; duyệt và xuất lại là xong. Gói của vòng 8 và vòng 9 không bị gì.

## Chạy lại

Từ thư mục `apps`, sau khi `cargo build --release --locked`:

```bash
node cad3d-mcp/scenario/path.mjs target/path-out --seed 77123
```

Thêm kiểm độc lập bằng Open CASCADE:

```bash
python3 -m venv occ && occ/bin/pip install cadquery-ocp==8.0.1.1.0
```

```bash
node cad3d-mcp/scenario/path.mjs target/path-out --python occ/bin/python --seed 77123
```

Trang và chi phí, từ `apps/plate-studio`:

```bash
node --test e2e/way.test.mjs
```

```bash
node e2e/cost.mjs 5
```

Mẫu nhỏ nhất cho một client trong kho trống nằm ở `apps/cad3d-mcp/README.md`, phần đường mong muốn. Đầu vào mẫu, cả tốt lẫn xấu: `apps/parametric/tests/fixtures/round10/`.

## Chưa có

- **Chỉ một kiểu cơ cấu**: ba cam đĩa đẩy con lăn từ phía ngoài. `path_infeasible` là chứng minh cho kiểu này, không phải cho mọi cơ cấu.
- **Hồi vị là giả thiết** (`kept: ideal_return`). Chưa có lò xo, lực ép, ma sát, độ rơ, mòn hay tốc độ tới hạn. Con lăn có thể nảy khỏi cam ở tốc độ nào thì không biết.
- Trục và gối là hình và ràng buộc. Chưa tính tải, độ võng hay tuổi thọ.
- Then, chốt, vít hay độ chặt để giữ cam trên trục và con lăn trên chốt chưa vẽ và chưa tính. Chương trình chỉ xét hai khối có áp vào nhau. Chưa xét thứ tự lắp và chặn dọc trục.
- Đường công tác phải là một vòng đúng 360° và khép kín; Z chỉ là nâng hạ theo lịch, không phải mặt cong.
- Bốn tầng cơ khí là của CAD3D. PASS toàn phần cần ba tầng còn lại do Mạch Lab chấm trên đúng SHA.
- Bên gọi công cụ trong mọi phép thử là kịch bản. Chưa có AI nào đăng nhập và chạy thật ở vòng này.
- Trang mới thử trên Chromium; chưa thử trình đọc màn hình thật hay cảm ứng thật. macOS chưa chạy bước nào của vòng này.
