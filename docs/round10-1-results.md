# Vòng 10.1: nguồn từng đoạn và bằng chứng kiểm lại được

> **Bản nháp.** Commit mã, CI của nó, lượt thử mù cuối và cặp Lab đã dùng chưa ghi ở đây.

Nhánh `claude/round10-1-proof`, từ nền `e8ae2bdeeb4cbfe3747f501568bdaf694f5b9a7a`. Không mở PR, không merge, không phát hành, **không đóng băng**. Đây là ứng viên nội bộ, mô phỏng, chưa xác nhận trên máy chủ dự án.
Hợp đồng: [`round10-contract.json`](round10-contract.json), bản 9. Số liệu của vòng trước: [`round10-results.md`](round10-results.md).

Mọi con số là hình học danh nghĩa. **Chưa có gì được đo trên vật thật**, `physicallyMeasured` luôn là `false`. Phần firmware và thời gian do Mạch Lab chấm; trang này không chứng nhận thay.

Cặp CAD3D và Lab chính thức chỉ được chọn ở một chỗ: tệp [`cad-sha.txt` của Lab](https://github.com/vansyson1308/labwired-core/blob/claude/hardware-studio-r10-1/apps/hardware-demo/package/cad-sha.txt).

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
| Tọa độ thật cho lưới bước của động cơ | nhiều lượt, mỗi lượt 361 góc | một lượt `grid`, tới 6400 góc, tính từ khối và khớp, không lấy từ mục tiêu |

## Test đỏ rồi xanh

| Test | Trên vòng 10 | Nay |
| --- | --- | --- |
| Đề hỗn hợp: người cho nét, agent cho góc và nâng hạ (`target_sources.rs`) | đỏ, 422 `invalid_sources` | xanh, cả đổi thứ tự, chia, gộp, ID trùng, ID mồ côi, sửa trị, sửa chỉ nguồn, hoàn tác, lưu, nhập, mở nguội, R1 và R2 |
| Mức an toàn bằng, thấp hơn rất ít, có dư (`proof.rs`, `round10.rs`) | hỏi thẳng chương trình cũ: hai phía của ngưỡng đọc như nhau, và khuyên hạ mức | xanh |
| Tọa độ ở lưới góc bất kỳ, cả khe 1/3 bước và qua 360° (`path.rs`) | không có `grid`, phải hỏi từng lô 361 góc | xanh |
| Mục tiêu 64 đoạn: chỗ nào cũng phải được kể (`round10.rs`) | không có câu trả lời theo chỗ | bản làm dở kể 122 trên 269 chỗ, đỏ; nay đủ |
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

Lượt đó dùng cả hai máy chủ và phía này không có nhật ký theo từng công cụ, nên con số 138 chưa tách ra được. Phần CAD3D thì đo lại: cùng một đề chữ T, cùng cách nối MCP, một agent mới chưa biết gì về kho, chỉ công cụ CAD, dừng ở bản nháp.

| | Vòng 10 | Vòng 10.1 |
| --- | ---: | ---: |
| Lần gọi công cụ | 22 | 14, thêm 2 lần cố ý thử đề sai |
| Trong đó `cad_path_check` | 12 | 4 |
| Tổng câu trả lời | 1 701 824 byte | 417 198 byte |
| Kết quả | PASS ở bản nháp | PASS ở bản nháp, XY tệ nhất 0,00119 mm |

Nguyên nhân thấy được trong nhật ký: để biết chỗ tệ nhất của từng đoạn, agent phải tự hỏi hàng nghìn góc, 361 góc mỗi lượt; và câu trả lời nào cũng kèm toàn bộ bằng chứng. Nay `summary` có sẵn số tệ nhất, góc và dư địa của từng đoạn;
`grid` trả cả lưới trong một lượt; `brief` bỏ phần dài; `cad_capabilities` nhận `topic: "path"` (8 KB thay cho 38 KB). Không có quota nào được đặt ra. Mỗi bên chỉ đo **một** lượt, nên đây là dấu hiệu chứ không phải trung bình.

## Thăm dò: thêm một đầu ra phụ trên cùng trục

Không phải điều kiện của vòng này. `node cad3d-mcp/scenario/aux-output.mjs`, là **script**, không phải AI.

- **Được:** một đề xuất thêm đĩa lệch tâm, con lăn, con trượt, khối dẫn và trục dài hơn. Vẫn một bậc tự do. Con trượt đúng công thức của cam lệch tâm ở 10 góc, tới 1,1e-14 mm. Quét cả vòng PASS, đường chính vẫn đạt; duyệt, lưu, xuất, mở nguội rồi quét lại vẫn thế.
- **Vướng:** một mô hình chỉ nhận một mục tiêu, nên **không có kết luận nào về đầu ra phụ**. Trỏ mục tiêu sang đầu ra phụ thì đầu ra chính không còn được chấm. Tổng hợp lại thì mất đầu ra phụ, vì công cụ viết lại cả mô hình. Cam phụ phải tự vẽ và tự khai.
  Con trượt phụ không có khối dẫn cũng không tầng nào phản đối: chương trình chỉ xét hai khối có áp vào nhau ở khớp gắn cứng.

Đủ để quyết định phạm vi đóng băng. Vòng này không viết thêm bộ giải cho nó.

## Chưa có, và những điều dễ hiểu lầm

- **Con lăn chưa được mô phỏng quay tự do.** `axle_x`, `axle_y`, `axle_z` là khớp `fixed`: con lăn là vật tì tròn lý tưởng, trượt trên cam không ma sát. Trang, hồ sơ và công cụ nay nói đúng như vậy.
- **Đầu công tác là một trụ phẳng đường kính 3 mm.** Sai lệch tính cho tâm của nó. Nét thật to bằng cái gắn vào đấy, và mặt dưới của đế ngang với mức vẽ, nên mặt để vẽ phải ở ngoài đế.
- `zClear` chỉ nói về đoạn chuyển trên cao. Lúc nâng và hạ thì thấp hơn, đúng như phải thế.
- Hồi vị là giả thiết `ideal_return`. Then, chốt, lực, ma sát, độ rơ, độ bền và thứ tự lắp chưa tính.
- Một gói vòng 10 **trượt** mục tiêu, có số đo cách ngưỡng dưới 5e-7 mm, có thể bị từ chối vì câu giải thích nay viết nhiều chữ số hơn. Gói đạt không bị gì.
- Chưa có danh sách gọn cho `cad_motion_scan`, và số tệ nhất riêng cho các nét vẽ phải tự lấy từ bảng từng đoạn.
- Trang chỉ thử trên Chromium. macOS chưa chạy bước nào của vòng này. Chưa có AI đăng nhập nào chạy trên máy chủ dự án.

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

Kịch bản này lái trang bằng Chromium qua Playwright. Việc phải xong trước khi đóng băng: [`freeze-checklist.md`](freeze-checklist.md).
