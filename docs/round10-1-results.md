# Vòng 10.1: nguồn từng đoạn và bằng chứng kiểm lại được

Nhánh `claude/round10-1-proof`, từ nền `e8ae2bdeeb4cbfe3747f501568bdaf694f5b9a7a`. Không mở PR, không merge, không phát hành, **không đóng băng**. Đây là ứng viên nội bộ, mô phỏng, chưa xác nhận trên máy chủ dự án.
Hợp đồng: [`round10-contract.json`](round10-contract.json), bản 9. Số liệu của vòng trước: [`round10-results.md`](round10-results.md).

Mọi con số là hình học danh nghĩa. **Chưa có gì được đo trên vật thật**, `physicallyMeasured` luôn là `false`. Phần firmware và thời gian do Mạch Lab chấm; trang này không chứng nhận thay.

Cặp CAD3D và Lab chính thức chỉ được chọn ở một chỗ: tệp [`cad-sha.txt` của Lab](https://github.com/vansyson1308/labwired-core/blob/claude/hardware-studio-r10-1/apps/hardware-demo/package/cad-sha.txt).

## Đã giao gì

| | |
| --- | --- |
| Commit chương trình, để ghim | `eaaaa94a93a7a8c2e8084ee118b93682aa8b8633` |
| CI của nó | [lượt 52013907804](https://github.com/vansyson1308/cad3d/actions/runs/52013907804): 16 trên 16 job xanh |
| Commit tài liệu | các commit sau đó trên nhánh. Chúng chỉ đổi tệp trong `docs` |
| Hợp đồng bản 9 | SHA-256 `70adab3246843a08a214c506a4d63f801142fc7e4ef797f9626cd7a71039ed17` |
| Chính sách ngưỡng | SHA-256 `74733a828ad28086456caa94315cf8d0d1e07c30f3cbee477249f0f2e5980a14` |
| Mã chương trình | đổi lần cuối ở `14ecaf1a`; commit để ghim chỉ thêm hợp đồng, fixture và test |
| Mạch Lab, mã chương trình đã kiểm cùng commit trên | [`ef18ce7ec27bdb4e2036ea9f6530feb09eab7345`](https://github.com/vansyson1308/labwired-core/tree/ef18ce7ec27bdb4e2036ea9f6530feb09eab7345), CI [21 trên 21](https://github.com/vansyson1308/labwired-core/actions/runs/52022205782) và [8 trên 8](https://github.com/vansyson1308/labwired-core/actions/runs/52022205667) job xanh |

## Bốn kết luận khác nhau

Không kết luận nào thay được kết luận kia. PASS tổng cần đủ cả, trên cùng mốc, mục tiêu, hình, chính sách ngưỡng, firmware và vết.

| Kết luận | Trả lời câu gì | Ai chấm |
| --- | --- | --- |
| Lời duyệt | Có người đã xem đúng nội dung này và muốn giữ | người, trên trang; không công cụ nào bấm thay |
| Hình học theo góc | Ở mỗi góc trục, đầu công tác có đúng chỗ không | CAD3D: `freedom`, `nominal`, `contact`, `clearance` |
| Chạy theo đồng hồ | Theo giờ của từng xung, đầu công tác có đúng lịch không | Mạch Lab, theo [`timed-policy.v1.json`](timed-policy.v1.json) |
| Cảm biến | Firmware có thấy điều nó cần không | Mạch Lab |

Trễ xung chỉ đổi phán quyết chạy. Hồ sơ hình học vẫn đúng từng byte: CAD3D không nhận giờ, nên không có gì để hỏng theo.

## Trước và sau

| Việc | Vòng 10 | Vòng 10.1 |
| --- | --- | --- |
| Người cho nét, agent tự chia góc và thêm nâng, hạ, hồi | một nguồn cho cả `target`; khai riêng từng chỗ thì `invalid_sources` | mỗi đoạn có nguồn riêng cho loại, XY, Z và góc; mức vẽ, mức an toàn, từng dung sai và luật nội suy cũng vậy |
| Chỗ không ai nói tới | chung số phận với cả `target` | `unknown`, hiện trên trang duyệt và trong gói. Không đoán từ đoạn bên cạnh |
| Điểm người dùng gõ trên trang | tính cho cả `target` | đúng chỗ đã gõ. `identityVerified` luôn `false`: gõ trên trang không chứng minh là ai |
| Đổi một điểm | nguồn cũ của cả `target` mất | chỗ đó thành `unknown`; chỗ khác giữ nguyên |
| Chỉ đổi nguồn | không làm được cho từng chỗ | mất lời duyệt (`sourcesChanged`), giữ kết quả quét và chấm |
| Độ cao chuyển bằng đúng mức an toàn | “2,5 mm, phải giữ 2,5 mm”, và khuyên hạ mức | nói là chưa đủ biên để chứng minh, không phải vi phạm, thiếu bao nhiêu; giữ `levels.clear`, khuyên nâng đường đi |
| Thấp hơn 1e-9 mm | cùng một câu như trên | nói là vi phạm, kèm phản ví dụ có góc và đoạn, viết đủ chữ số để thấy hai số khác nhau |
| Chấm theo đồng hồ (việc của Lab, luật ở đây) | mỗi bên tự hiểu | một chính sách, một bộ luật về biên, 15 ca có đáp số tính bằng công thức kín |
| Tọa độ thật cho lưới bước của động cơ | nhiều lượt, mỗi lượt 361 góc | một lượt `grid`, tới 6400 góc, tính từ khối và khớp, không lấy từ mục tiêu |

## Test đỏ rồi xanh

| Test | Trên vòng 10 | Nay |
| --- | --- | --- |
| Đề hỗn hợp: người cho nét, agent cho góc và nâng hạ (`target_sources.rs`) | đỏ, 422 `invalid_sources` | xanh, cả đổi thứ tự, chia, gộp, ID trùng, ID mồ côi, sửa trị, sửa chỉ nguồn, hoàn tác, lưu, nhập, mở nguội, R1 và R2 |
| Mức an toàn bằng, thấp hơn rất ít, có dư (`proof.rs`, `round10.rs`) | hỏi thẳng chương trình cũ: hai phía của ngưỡng đọc như nhau, và khuyên hạ mức | xanh |
| Tọa độ ở lưới góc bất kỳ, cả khe 1/3 bước và qua 360° (`path.rs`) | không có `grid`, phải hỏi từng lô 361 góc | xanh |
| Mục tiêu 64 đoạn: chỗ nào cũng phải được kể (`round10.rs`) | không có câu trả lời theo chỗ | bản làm dở kể 122 trên 269 chỗ, đỏ; nay đủ |
| Luật chấm theo đồng hồ (`contract10_1.rs`) | bản 8 của chính vòng này, đọc đúng chữ: trục mất **trọn một vòng** vẫn PASS mọi điều kiện; đề chỉ có nét vẽ thì không bao giờ đạt; `closing` vừa phải FAIL vừa bị cấm FAIL | bản 9: xanh, thêm 5 lần chạy và 5 báo cáo mẫu |
| Câu trả lời gọn phải nói tầng nào chưa chấm và điều gì chưa kiểm (`round10.rs`) | không có câu trả lời gọn | một agent thử đọc `unchecked: []` ở bản làm dở mà không thấy phần bị chặn; nay có `layers` và `notChecked` |

Sửa `sources.json` rồi tính lại mọi mã vẫn bị bắt trong các cách đã thử, trừ một: đổi nguồn của một góc thành “người dùng” rồi tính lại **mọi** mã trong gói. Gói tự nó không chứng minh được ai nói. Cái chặn là lời duyệt:
mã của `sources.json` nằm trong lời duyệt mà kho giữ, nên gói sửa như vậy không khớp với mốc trong kho. Bảng đầy đủ do `tamper.py` in ra.

## Đọc lại một gói

```bash
plate-studio verify GOI.zip --json
```

`0` là đúng và PASS; `3` là đúng nhưng chưa PASS; `1` và `2` là lỗi. `holds.sources` đếm số chỗ theo từng loại nguồn và kể tên những chỗ chưa rõ; từng chỗ một thì đọc trong `sources.json` của gói. Gói vòng 10 đọc ra như nó là: `target` là `whole`, chưa rõ từng đoạn. Không gói cũ nào được nâng thành PASS mới.
Đầu vào mẫu, tốt và xấu: [`apps/parametric/tests/fixtures/round10-1`](../apps/parametric/tests/fixtures/round10-1).

## Vì sao lượt thử vòng 10 tốn 138 lần gọi

Lab còn giữ nhật ký của lượt đó. **122 trên 138 lần chỉ để khiêng tọa độ từ máy chủ này sang máy chủ kia**: hai bản nháp, mỗi bản hỏi 800 rồi 3200 góc, mỗi lần được 100 góc.

| Công cụ | Lần gọi |
| --- | ---: |
| `cad_motion_solve` | 81 |
| `lab_read_axis_run` | 21 |
| `lab_report_axis_run` | 20 |
| `cad_path_synthesize` | 3, trong đó 1 lần lỗi, gọi lại thì được |
| `cad_motion_scan`, `cad_path_check`, `cad_open`, `lab_run_axis`, `lab_verify_axis_run` | mỗi thứ 2 |
| `cad_capabilities`, `cad_preview`, `lab_capabilities` | mỗi thứ 1 |

Phần của CAD3D nay là một lần gọi cho mỗi lưới góc. Đo bằng script trên cùng một cơ cấu, 800 và 3200 góc: **40 lần gọi, 8,8 MB** theo cách cũ; **2 lần gọi, 0,25 MB** với `grid`. Hai cách ra cùng một tọa độ, lệch 0 mm ở cả 4000 góc.
Phần gửi tọa độ vào Lab, 400 góc một lần, là của Lab và chưa đổi ở phía này.

Riêng phần CAD, đo lại bằng AI: cùng một đề chữ T, cùng cách nối MCP, mỗi lần một agent mới chưa biết gì về kho mã, chỉ công cụ CAD, dừng ở bản nháp. Lượt này không cùng dạng với lượt 138, nên đừng ghép hai con số vào một so sánh.

| | Chữ T, vòng 10 | Chữ T, vòng 10.1 | Chữ K, đúng chương trình được giao |
| --- | ---: | ---: | ---: |
| Lần gọi công cụ | 22 | 14, thêm 2 lần cố ý thử đề sai | 15 |
| Trong đó `cad_path_check` | 12 | 4 | 4 |
| Bị từ chối | 1 | 2, đều cố ý | 0 |
| Tổng câu trả lời | 1 701 824 byte | 417 198 byte | 449 202 byte |
| Kết quả | PASS ở bản nháp | PASS ở bản nháp, XY tệ nhất 0,00119 mm | PASS ở bản nháp, XY tệ nhất 0,00120 mm |

Nguyên nhân thấy được trong nhật ký: để biết chỗ tệ nhất của từng đoạn, agent phải tự hỏi hàng nghìn góc, 361 góc mỗi lượt; và câu trả lời nào cũng kèm toàn bộ bằng chứng. Nay `summary` có sẵn số tệ nhất, góc và dư địa của từng đoạn;
`grid` trả cả lưới trong một lượt; `brief` bỏ phần dài; `cad_capabilities` nhận `topic: "path"` (8 KB thay cho 38 KB). Không có quota nào được đặt ra. Mỗi cột chỉ là **một** lượt, nên đây là dấu hiệu chứ không phải trung bình.

## Lượt thử mù cuối: chữ K

Loại client: một agent AI độc lập, gọi `cad3d-mcp` thật qua STDIO bằng một lệnh nhỏ ghi lại từng lần gọi. Không phải Claude Code hay Codex đã đăng nhập trên máy của ai. Nó chỉ nhận đề bằng lời, không đọc kho mã, không được duyệt, và dừng ở bản nháp. Chương trình là đúng hai tệp của commit được giao.

Đề: chữ K ba nét, chưa có trong fixture nào. Agent tự chia 12 đoạn. Quét 91 cặp chi tiết: không cặp nào chồng nhau, 10 cặp chạm đúng chỗ đã khai.

| Nét | XY tệ nhất, mm | Ở góc |
| --- | ---: | ---: |
| `net_dung` | 0,00087 | 34,3° |
| `net_cheo_tren` | 0,00116 | 161,8° |
| `net_cheo_duoi` | 0,00115 | 246,7° |
| Cả đường, kể cả lúc chuyển | 0,00120 | 323,3° |

Bảng này không lấy từ lời của agent: nó được tính lại từ 3601 tọa độ mà chương trình trả, đối với mục tiêu của agent. Cận chứng minh cho **mọi** góc: XY không quá 0,0150 mm, Z không quá 0,0127 mm, độ cao khi chuyển không dưới 2,488 mm.

Agent không phải tự sửa lỗi nào, nhưng mất ba lần gọi vì `target.start.z` vẫn là chưa rõ sau khi nó đã khai độ cao của mọi nét. Các chỗ vướng khác nó nêu nằm ở phần giới hạn.

## Thăm dò: thêm một đầu ra phụ trên cùng trục

Không phải điều kiện của vòng này. `node cad3d-mcp/scenario/aux-output.mjs`, là **script**, không phải AI.

- **Được:** một đề xuất thêm đĩa lệch tâm, con lăn, con trượt, khối dẫn và trục dài hơn. Vẫn một bậc tự do. Con trượt đúng công thức của cam lệch tâm ở 10 góc, tới 1,1e-14 mm. Quét cả vòng PASS, đường chính vẫn đạt; duyệt, lưu, xuất, mở nguội rồi quét lại vẫn thế.
- **Vướng:** một mô hình chỉ nhận một mục tiêu, nên **không có kết luận nào về đầu ra phụ**. Trỏ mục tiêu sang đầu ra phụ thì đầu ra chính không còn được chấm. Tổng hợp lại thì mất đầu ra phụ, vì công cụ viết lại cả mô hình. Cam phụ phải tự vẽ và tự khai.
  Con trượt phụ không có khối dẫn cũng không tầng nào phản đối: chương trình chỉ xét hai khối có áp vào nhau ở khớp gắn cứng.

Đủ để quyết định phạm vi đóng băng. Vòng này không viết thêm bộ giải cho nó.

## Chưa có, và những điều dễ hiểu lầm

- **Con lăn chưa được mô phỏng quay tự do.** `axle_x`, `axle_y`, `axle_z` là khớp `fixed`: con lăn là vật tì tròn lý tưởng, trượt trên cam không ma sát. Trang, hồ sơ và công cụ nay nói đúng như vậy.
- **Đầu công tác là một trụ phẳng đường kính 3 mm.** Sai lệch tính cho tâm của nó. Nét thật to bằng cái gắn vào đấy, và mặt dưới của đế ngang với mức vẽ, nên mặt để vẽ phải ở ngoài đế. `cad_capabilities` chưa nói điều này; một agent thử của Lab chỉ thấy nó trong giả định của `tool_end`.
- `zClear` chỉ nói về đoạn chuyển trên cao. Lúc nâng và hạ thì thấp hơn, đúng như phải thế.
- Hồi vị là giả thiết `ideal_return`. Then, chốt, lực, ma sát, độ rơ, độ bền và thứ tự lắp chưa tính.
- Một gói vòng 10 **trượt** mục tiêu, có số đo cách ngưỡng dưới 5e-7 mm, có thể bị từ chối vì câu giải thích nay viết nhiều chữ số hơn. Gói đạt không bị gì.
- Chưa có danh sách gọn cho `cad_motion_scan`, và số tệ nhất riêng cho các nét vẽ phải tự lấy từ bảng từng đoạn.
- **Khớp chuyển động không cần có gì đỡ.** Con trượt không ray, trục không gối đều không bị tầng nào phản đối. Cụm do `cad_path_synthesize` dựng thì có đủ cột dẫn hướng và hai gối; phần tự vẽ thêm thì phải tự xem.
- Hai bên của một ngưỡng được phân biệt bằng số máy, không làm tròn. Số viết cho người đọc có đủ chữ số để thấy hai bên khác nhau, nhưng đừng đọc số từ câu chữ.
- Chỗ `xy` là một chỗ duy nhất: chưa tách được “cỡ chữ do người dùng cho, gốc tọa độ do agent chọn”. Lượt thử của Lab nêu điều này.
- Quay ngược trục thì thứ tự nét đảo lại; chưa văn bản nào của công cụ nói sẵn điều đó.
- Lượt chữ K còn chê: `cad_open` dài 56 KB nếu không dùng `brief`; 22 góc của `cad_motion_solve` dài 54 KB và chưa có dạng gọn; sửa mỗi nguồn cũng trả 12 KB; bảng từng đoạn chỉ có số tìm thấy, chưa có cận chứng minh; `gapAtLeastMm` dễ bị đọc thành khe đo được; không có khe hở nhỏ nhất chung cho cả lần quét.
- Trang chỉ thử trên Chromium. macOS chưa chạy bước nào của vòng này. Chưa có AI đăng nhập nào chạy trên máy chủ dự án.

## Đã chạy gì, và ra sao

Trên máy Linux, hai chương trình dựng từ đúng mã nguồn được giao:

| Việc | Kết quả |
| --- | --- |
| `cargo test --release --locked`, `clippy`, `fmt` | 656 test đạt, 0 trượt, 0 bỏ qua; hai việc kia sạch. Dựng từ checkout sạch của đúng commit đó |
| Test trang bằng Chromium | 352 đạt, 0 trượt, 0 bỏ qua |
| Hai nét, R1 và R2 (`path.mjs --seed 202612`) | PASS. XY tệ nhất 0,001223 mm ở 45,6° (R1) và 0,001173 mm ở 51,6° (R2); Z tệ nhất 0,000848 mm; độ cao khi chuyển 2,5 mm |
| Cùng hai hồ sơ, đọc lại bằng Open CASCADE | 79 và 43 phép kiểm đạt; đường tính lại lệch bảng của chương trình tối đa 7,5e-10 mm |
| Biến thể sinh theo seed sau khi dựng | đạt cả 4 đường của hai seed `202612` và `1798322387` (7, 7, 12 và 14 đoạn). XY tệ nhất 0,001202 mm, Z tệ nhất 0,000913 mm |
| Cam lệch 10°, từng cam một | FAIL cả ba, nêu đúng cam: 1,74, 2,32 và 1,45 mm |
| Đề bất khả thi, đề không khép, tìm hết lượt | từ chối kèm chỗ và lý do, không để lại dự án nào |
| Sửa hồ sơ R2 rồi tính lại mã (`tamper.py`) | 14 trên 14 cách cho đúng kết quả phải có |
| Bản vòng 10 thật và bản này trên cùng một kho, đi và về | đạt |
| Kho, gói và lời duyệt của vòng 6, 8 và 9; giá đỡ, hai con trượt, vỏ đèn, bản vẽ | đạt. Gói vòng 9 đọc lại ra `0`, `0`, `3`, đúng như phải thế |

Bị chặn hoặc bỏ qua:

- `quantization`, `timing`, `stepLoss` luôn là BLOCKED trong bằng chứng của CAD3D: chúng cần vết của trục, và Lab chấm.
- CI có đúng một test bị bỏ qua, trên Windows: “where the folder cannot be shown or written, the page says so and the package is still good”. Máy đó không thay được trình quản lý tệp bằng một cái cố ý hỏng. Linux chạy test này và đạt.
- CI trên Linux: 656 test Rust, 416 test Node. Trên Windows: 556 test Rust, 351 test trang. 100 test Rust còn lại thuộc `cad3d-model`, `lightdock` và `morph-one`, và chỉ chạy trên Linux.
- macOS không có bước nào.

## Ghép với Mạch Lab

Cặp đã kiểm: CAD3D `eaaaa94a` và Lab `ef18ce7e`. Lab dựng gói, chạy trên máy Windows khác và chấm; CAD3D không chấm thay, chỉ đọc lại CI, nhật ký và phần Lab đã đổi. Báo cáo đầy đủ: [bản cố định của Lab](https://github.com/vansyson1308/labwired-core/blob/4da3375157bc107f3f7ec67409b9f9cf8986ba43/docs/round10-1-results.md).

Bài chuẩn, ba vòng, firmware thật chạy trong mô phỏng, seed của các biến thể sinh lúc CI chạy (`52022205782-1`). Ngưỡng 0,10 mm cho cả XY và Z:

| Lần chạy | XY tệ nhất, mm | Z tệ nhất, mm | Kết luận |
| --- | ---: | ---: | --- |
| 3200 bước mỗi vòng, sạch | 0,0319 | 0,0184 | PASS |
| 800 bước, sạch | 0,1261 | 0,0711 | FAIL vì XY |
| 800 bước, mất 1 bước | 0,2518 | 0,1412 | FAIL |
| 800 bước, mất 20 bước | 1,9084 | | FAIL, firmware dừng ở xung 803 |
| 3200 bước, cố ý dời giờ một cụm xung | 0,0319 | 0,1866 | FAIL chỉ vì Z. Vòng 10 gọi lần này là PASS |

- Bộ chấm của Lab cho 16 trên 16 việc đúng, và ra lại y như vậy khi chỉ có bằng chứng tải về, trên Linux và Windows mới. Hồ sơ bị sửa: bắt 20 trên 20. Lệch pha cam 10°: không đạt, không lưu được.
- 800 bước không đủ cho bài này. Không ngưỡng nào được nới vì thế.
- Hai bộ chấm viết riêng của Lab khớp cả năm lần chạy thêm ở bản 9, từng số lệch không quá 1e-9. Đối với năm báo cáo mẫu thì luật của Lab hở hai ca (`theTravelWasLeftOut`, `aFigureOfNothing`); Lab đã sửa. Ca `anotherPhase` Lab không chạy, vì trục của Lab luôn rời gốc ở 0°; `beginsWithinTheTurn` thay cho nó.
- Hai lượt CI trước của Lab đỏ vì bộ thử của Lab: một lần đồng hồ canh quá ngắn cho máy chậm, một lần thiếu một tệp trong bộ thử gửi sang Windows. Cả hai không do CAD3D và không đổi điều kiện chấm nào.
- Ba lượt AI đi cả chuỗi hai máy chủ, do Lab chạy, mỗi lượt một đề: 218 lần gọi (chữ H), 275 (chữ K), 69 (mũi tên). `cad_motion_solve` là 0 ở lượt mũi tên và lượt chữ H, so với 81 ở vòng 10. Nhưng **tổng số lần gọi chưa giảm một cách chắc chắn**: ở lượt mũi tên, 48 trên 69 lần là đọc và gửi dữ liệu theo trang ở phía Lab.
- BLOCKED: AI đăng nhập bằng tài khoản thật, Windows 10 và 11 thật, và mọi bước cần chủ dự án.

## Chạy lại

Từ thư mục `apps`:

```bash
cargo build --release --locked
```

```bash
cargo test --release --locked
```

```bash
node cad3d-mcp/scenario/path.mjs target/path-out --seed 202612
```

```bash
target/release/plate-studio verify target/path-out/Hai-net-mot-truc_R2-motion.zip --json
```

```bash
node cad3d-mcp/scenario/aux-output.mjs target/aux-out
```

Kịch bản lái trang bằng Chromium qua Playwright, nên Node phải tìm thấy gói `playwright`. `path.mjs` thoát mã 3 và ghi `not run` khi không có Open CASCADE; muốn đủ thì thêm `--python`, [cách cài ở vòng 10](round10-results.md#chạy-lại). Việc phải xong trước khi đóng băng: [`freeze-checklist.md`](freeze-checklist.md).
