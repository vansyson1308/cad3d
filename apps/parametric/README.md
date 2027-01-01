# Thiết kế tự do có tham số

Dựng chi tiết và cụm từ một **mô hình khai báo**, `hsa.parametric-model/v1`: tham số có đơn vị, biên dạng kín, vài phép
dựng, và chỗ đặt từng chi tiết. Muốn thì khai thêm yêu cầu về lỗ và thành, hoặc khớp để tính chuyển động. Hình do kernel springrep dựng và đo. Đây là thư viện; mở nó bằng trang **Thiết kế tự do** của
[Plate Studio](../plate-studio/README.md) hoặc cho trợ lý AI dùng qua [`cad3d-mcp`](../cad3d-mcp/README.md).

## Không nói gì

Kết quả chỉ là **hình học danh nghĩa**: của từng khối, của cụm ở vị trí đang đặt, và nếu có khai khớp thì của chuyển động lý
tưởng các khớp đó cho phép. Không kiểm độ bền, vật liệu, dung sai, độ rơ, kiểu lắp, khả năng gia công, mối ghép, lực, mô-men, ma
sát hay động cơ. “Không giao thoa” chỉ nghĩa là hai khối danh nghĩa không chiếm chung thể
tích. Khối lượng chỉ có khi người dùng khai khối lượng riêng.

## Một mô hình gồm gì

| Phần | Là gì |
|---|---|
| `parameters` | Số có tên và loại: `length` (mm), `angle` (độ), `count` (số nguyên), `number`. Có thể kèm `min`, `max` |
| `parts` | Chi tiết gốc, mỗi chi tiết một hệ trục riêng: `profiles`, `features`, và `body` là phép dựng cho ra chi tiết |
| `occurrences` | Từng lần đặt một chi tiết vào cụm: `place` là các bước quay, dịch theo thứ tự; `pattern` lặp quanh một trục |
| `requirements` | Tùy chọn, `hsa.requirements/v1`: chi tiết phải có lỗ nào, thành dày ít nhất bao nhiêu. Xem [Yêu cầu](#yêu-cầu-về-lỗ-và-thành) |
| `motion` | Tùy chọn, `hsa.motion/v1`: khớp, trục dẫn và khoảng góc của nó. Xem [Chuyển động](#chuyển-động) |
| `target` | Tùy chọn, `hsa.path-target/v1`: đầu công tác cần đi đâu ở mỗi góc của một vòng. Xem [Đường mong muốn](#đường-mong-muốn) |

- **Biên dạng** nằm trên một mặt phẳng, gồm các vòng kín: `circle`, `polygon`, hoặc `path` của đoạn thẳng và cung. Một vòng là
  biên ngoài, các vòng khác là lỗ. `path` phải tự quay về điểm đầu; hở thì bị từ chối, không tự khép.
- **Phép dựng**: `extrude`, `revolve`, `cut`, `union`, `circular_pattern`. Chưa có quét theo đường, bo cạnh, vát cạnh hay ren.
- **Biểu thức** là cây toán tử có kiểu, ví dụ `{"add": [{"param": "ring"}, {"mm": 1}]}`. Đơn vị được kiểm; không có mã nào được
  chạy.
- **ID** là chữ cái rồi chữ, số, `_`, `-`, tối đa 40 ký tự. Mọi thứ gọi nhau bằng ID, thứ tự trong tệp không có nghĩa. Bản sao của
  một lần đặt tên là `sleeve.1`, `sleeve.2`…
- **Trục**: thuận tay phải, Z hướng lên, góc dương ngược kim đồng hồ khi nhìn từ đầu mũi trục về gốc. Điểm `p` của chi tiết nằm ở
  `rotation·p + origin` trong cụm.

Khuôn đầy đủ cho máy đọc: [`docs/parametric-model.v1.schema.json`](../../docs/parametric-model.v1.schema.json). Các cặp gọi và trả
lời thật, mã lỗi, giới hạn: [`docs/round8-contract.json`](../../docs/round8-contract.json), và cho yêu cầu cùng chuyển động
[`docs/round9-contract.json`](../../docs/round9-contract.json), và cho đường mong muốn cùng khớp cam
[`docs/round10-contract.json`](../../docs/round10-contract.json), và cho phạm vi được chấm
[`docs/round11-contract.json`](../../docs/round11-contract.json). Mô hình không có khối tùy chọn nào thì tệp và mã nội dung y như
trước khi có chúng.

## Yêu cầu về lỗ và thành

Không khai gì thì không có gì được chấm: hai lỗ dính vào nhau hay một lỗ cắt ra mép vẫn là hình hợp lệ, mô hình vẫn `ready`, và
chỉ có ghi chú trong `undetermined` nói lỗ nào không còn là một lỗ riêng. Khai rồi thì mỗi mục được đo trên khối đã dựng:

```json
"requirements": {"schema": "hsa.requirements/v1",
  "holes": {"screws": {"part": "plate", "feature": "holed", "kind": "through_hole", "count": 4, "diameter": 6.6, "edge": 3}},
  "walls": {"shell": {"part": "plate", "least": 2}}}
```

- `kind` là `through_hole`, `blind_hole` hoặc `slot` (rãnh có chủ đích). Có thể khai `count`, `diameter`, `length` của rãnh, `at` và
  `axis` cho vị trí, `edge` là vật liệu ít nhất tới mặt gần nhất. Cần ít nhất một trong `feature`, `count`, `at`.
- Một lỗ là một vách khép kín quanh trục và kết thúc ở miệng lỗ, dù vách gồm mấy mặt trụ. Không đếm mặt trụ.
- Mỗi mục trả về `met`, `failed` hoặc `unproven` kèm số đo. Sai hoặc không chứng minh được thì trạng thái là `unmet`: xem nháp được,
  không duyệt, không lưu mốc, không xuất. `required: false` thì chỉ nhắc.
- Chưa làm: rãnh cong, phần rộng của lỗ bậc, vết khuyết hở có chủ đích. `walls` so các mặt đối diện nhau, lệch không quá khoảng
  11°, và các cặp mặt phẳng mở ra dưới 45° mà không gặp nhau; cạnh nhọn, nơi hai mặt gặp nhau, không tính là thành.
- Lỗ xuyên là lỗ mở ở cả hai đầu. Đầu kia mở vào một khoang mà khoang ấy còn lối ra khác, dù rất nhỏ, thì vẫn là xuyên. Phần chứng minh từng loại ở đầu [`judged.rs`](src/judged.rs).

## Chuyển động

Khớp nằm **trên chính chi tiết**: gốc, trục và hướng `x` ghi trong hệ trục riêng của nó, nên dời hay quay cả cụm không đổi gì.
Có `fixed`, `revolute`, `prismatic`, `pin_in_slot`, `cam_roller` và `point_on_plane`; đúng một khớp `revolute` là trục dẫn. Chi tiết phải được đặt sẵn ở một tư thế
đúng với mọi khớp; lệch thì báo `placement_off`, không tự kéo vào.

| Hỏi gì | Trả gì |
|---|---|
| Tư thế ở các góc | Chỗ đứng của từng chi tiết, tọa độ điểm đo, giá trị từng khớp, phần dư của phương trình khớp. Góc nào cũng giải riêng, theo thứ tự nào cũng ra một kết quả |
| Cơ cấu | Số bậc tự do khi có và không có trục dẫn, chi tiết còn tự do, khớp thừa, hành trình từng khớp trên cả khoảng góc |
| Quét cả hành trình | Từng cặp chi tiết: `clear`, `contact`, `touching`, `inconclusive` hoặc `overlap`, chứng minh cho **mọi góc** của đoạn chứ không phải cho vài góc đã thử |

Bộ giải và bộ quét, cách làm và giới hạn của chúng: [`apps/kinematics`](../kinematics/README.md). Ba điều dễ đọc nhầm:

- `pin_in_slot` là quan hệ giữa trục chốt và **đường giữa** rãnh. Chốt có lọt hai vách rãnh hay không là việc của phép thử khối.
- Thử khối ở vài góc không nói gì về giữa các góc đó. Chỉ `coverage: "continuous"` mới nói về cả hành trình của trục dẫn, và chỉ với khối danh nghĩa.
  Quét một đoạn ngắn hơn thì `coverage` là `partial`; `proved: true` nói mọi cặp đã được chứng minh trên đúng đoạn đó.
- Khai `contacts` là khai một vùng trụ nhỏ nơi hai chi tiết được chạm. Phần còn lại của cặp đó vẫn bị xét như mọi cặp.

Mô hình có khớp chỉ duyệt được khi cả khoảng của trục dẫn đã được quét **cho đúng nội dung đó** và không có chỗ chồng nhau. Đoạn
nào chưa chứng minh được thì người duyệt thấy và bằng chứng duyệt ghi lại; đó không phải là không va chạm.

## Đường mong muốn

Mô hình có `target` thì đường thật của đầu công tác được chấm so với nó. Ba phần tách hẳn nhau:

| Phần | Biết gì | Không biết gì |
|---|---|---|
| `walk` | khối, khớp, góc | mục tiêu. Nó cho ra bảng vị trí, `samples.csv` |
| `proof` | bảng vị trí và mục tiêu | cơ cấu |
| `rolling` | biên dạng đọc từ khối cam, con lăn | mục tiêu |

- Chấm **theo góc**: vị trí ở góc nào so với chỗ cần đến ở đúng góc đó, không ghép điểm gần nhất. Lưới 0,1°, hai phía mỗi biên, 180 góc lẻ, và ba vòng liền.
- Mỗi số có `worstMm`, tệ nhất trong các góc đã thử, và khi chứng minh được thì có `atMostMm`, chặn trên cho **mọi** góc.
- Tầng `contact` xem con lăn có tựa đúng trên cam không, góc áp lực, bán kính cong, cạnh gãy, và chỗ gắn cứng có áp vào nhau thật không.
- Chỗ tựa trên mặt phẳng, khớp `point_on_plane`, phải được chứng minh là chạm ở **mọi** góc: trên mỗi đoạn nhỏ của hành trình có một điểm của khối này nằm trên mặt của khối kia, cách mép mặt ấy
  xa hơn quãng nó đi được trong đoạn đó ([`rest.rs`](src/rest.rs)). Chỗ nào đo thấy hở thì là `rest_apart`, kèm góc và khe hở. Không tìm được điểm nào và cũng không đo thấy hở thì là `contact_unproven`,
  không phải đạt: hai khối chỉ chạm nhau dọc một cạnh hay tại một điểm ngay mép, chi tiết nghiêng đi mà đầu tì không phải viên bi, con lăn hay cạnh thẳng có tâm hoặc trục đi qua điểm của khớp,
  hoặc chỗ hụt hẹp hơn đoạn nhỏ nhất được xem, khoảng 0,004° của trục dẫn.
- Lệch thì vấn đề nói đoạn, góc, giới hạn, trị thật và từng cam góp bao nhiêu.

Bộ tìm cơ cấu nằm riêng ở [`apps/synthesis`](../synthesis/README.md); crate này không đọc mục tiêu để dựng khối.

### Điều đường đó không nói

`PASS` chỉ nói về đường của một điểm. [`scope.rs`](src/scope.rs) tính từ chính các khớp phần nào của mô hình được chấm, `hsa.scope/v1`: chi tiết mà vị trí đầu công tác **phụ thuộc vào** (bỏ nó thì các khớp còn lại không giữ được đầu) thì có
phần trong kết quả; mọi chi tiết chuyển động khác là `notJudged`, kể cả con trượt phụ cưỡi trên một con trượt của đường chính. Điểm đo khác nằm trên chính các chi tiết ấy là `otherProbes`. Khớp trượt hay quay nào cũng `UNVERIFIED`, vì không phần nào ở đây xét ray, ổ hay gối có đỡ được nó không.
[`setting.rs`](src/setting.rs) đo trên khối: đầu công tác nằm trên mặt nào, to bao nhiêu, mặt làm việc ở đâu. Khuôn: [`docs/scope.v1.schema.json`](../../docs/scope.v1.schema.json).

## Khi có chỗ sai

Mỗi lỗi có mã, đường dẫn trong mô hình, ID của tham số, biên dạng, phép dựng hay lần đặt, lý do và cách sửa. Không số nào bị
đổi giúp. Phép dựng thất bại thì chi tiết đó không có hình, và không có khối nào được vẽ thay vào.

Hai chi tiết chiếm chung chỗ thì mô hình vẫn áp dụng và xem được, nhưng không lưu mốc và không xuất. Hai mặt chạm nhau thì
được. Đo giao thoa bằng phần thể tích chung do kernel dựng, không phải bằng lưới hiển thị.

## Hồ sơ xuất ra

| Tệp | Nội dung |
|---|---|
| `…_part-<ID>.step` | Mỗi chi tiết gốc một lần, trong hệ trục riêng của nó |
| `…_assembly.step` | Cả cụm. Mỗi chi tiết gốc là **một** product; mỗi lần đặt là một usage có tên và phép đặt riêng trỏ tới product đó |
| `bom.csv` | Bảng chi tiết: số lượng, tên từng lần đặt, thể tích, khối lượng nếu có khối lượng riêng, tệp STEP |
| `project.json` | Mô hình của đúng mốc đó |
| `review.json` | Số đo từng chi tiết, từng cặp đứng gần nhau, giá trị từng tham số |
| `manifest.json` | Mốc, mã nội dung, ghi nhận duyệt, hệ trục, phép đặt, điều chưa kiểm, SHA-256 của mọi tệp trên |

Mô hình có khớp thì `…_assembly.step` chỉ ghi **một tư thế**, tư thế đang đặt, và `manifest.json` nói rõ góc nào. Hành trình có hồ sơ
riêng, tên `…-motion.zip`:

| Tệp | Nội dung |
|---|---|
| `motion.json` | Khớp, trục dẫn, bậc tự do, hành trình từng khớp |
| `poses.json` | Từng góc: điểm đo, khớp, chỗ đứng của từng chi tiết |
| `path.csv`, `residuals.csv` | Bảng hành trình và phần dư của phương trình, mỗi góc một dòng |
| `scan.json` | Kết quả quét cả khoảng của trục dẫn |
| `…_pose-01.step`… | Mỗi tệp đúng một tư thế, tối đa 12 góc |
| `project.json`, `manifest.json` | Mô hình, ghi nhận duyệt, góc của từng tệp, SHA-256, điều chưa kiểm |
| `sources.json` | Ai đưa ra từng số, và điều được coi là đúng mà không kiểm |

Có `target` thì gói thêm:

| Tệp | Nội dung |
|---|---|
| `target.json`, `path-proof.json` | Mục tiêu, và bằng chứng `hsa.path-proof/v1` nêu mã của mọi tệp nó dựa vào |
| `samples.csv`, `errors.csv` | Đường giải ra, viết trước khi so; rồi độ lệch so với mục tiêu, cùng thứ tự dòng |
| `assembly.json` | Từng lần đặt, khớp, hệ trục, cam, con lăn và chỗ chạm, nối với tên khối trong STEP |
| `part_*.step`, `cam_*.dxf` | Từng chi tiết trong hệ trục riêng; biên dạng cam 1:1. Chỉ có ở mốc đã duyệt |

Mỗi tư thế mang một mã `poseHash`, giống nhau trong câu trả lời của `cad_motion_solve`, ảnh `cad_preview` ở góc đó, `poses.json` và
danh sách tệp STEP trong `manifest.json`. Đó là SHA-256 của ba dòng `hsa.pose/v1`, mã nội dung và góc viết đủ chín số lẻ, nên ai có
hồ sơ cũng tính lại được và hai máy khác nhau cho cùng một mã.

Nội dung chưa duyệt hoặc có lỗi vẫn xuất được để tìm nguyên nhân: tên tệp có `CHUA-DAT`, nhãn ghi chưa đạt, không có STEP, và
`verify` không bao giờ trả `PASS` cho nó.

`plate-studio verify GÓI.zip --json` dựng lại cả mô hình rồi so từng tệp; với hồ sơ hành trình thì giải và quét lại từ đầu. Mọi số, trạng thái, góc, nguồn và mã phải đúng như tính lại; riêng câu chữ giải thích
của bản cũ được phép khác, và câu nào khác thì `--json` kể ra ở `otherWords` (bản chữ chưa nói). Khi nhiều góc tốt như nhau, gói làm trên máy khác có thể nêu góc khác: `verify` giải hay đo lại đúng ở góc đó, và chỉ nhận khi số gói nêu là đúng. Đọc bằng một kernel khác thì dùng
[`assembly_check.py`](../cad3d-mcp/scenario/assembly_check.py).

## Giới hạn

100 tham số, 24 chi tiết gốc, 128 khối trong cụm, mỗi mẫu lặp 128 bản, mỗi biên dạng 64 vòng, mỗi vòng 256 đoạn, tọa độ
trong ±1000 mm; 64 khớp, 64 điểm đo, 64 vùng tiếp xúc; 64 yêu cầu lỗ, 64 yêu cầu thành. Mô hình viết ra không quá 256 KiB. Dựng một mô hình được 50 giây; quá thì dừng với mã `too_costly`. Danh sách đủ
nằm trong `limits` của `cad_capabilities`.

Ba điều chưa làm đúng, chưa sửa:

- **Dung sai của một yêu cầu lỗ được trừ cả vào khoảng cách tới mép.** Đòi cách mép 0,5 mm với dung sai 1 mm thì lỗ chỉ còn cách mép 0,0001 mm vẫn được
  ghi là đạt. Trang duyệt không hiện dung sai và số đo được của yêu cầu, nên phải đọc yêu cầu trong mô hình, hoặc để dung sai nhỏ.
- **Trang duyệt làm tròn tới ba số lẻ.** 9,9996 mm hiện là 10 mm. Hồ sơ và lời duyệt giữ số đúng.
- **50 giây không phải lúc nào cũng giữ được.** Kernel chỉ hỏi còn cần làm không sau mỗi mặt. Một mô hình rất nhỏ nhưng lặp nhiều có thể chạy nhiều phút,
  và trong lúc đó bàn làm việc không dựng được gì khác.

## Kiểm thử

Từ thư mục `apps`:

```bash
cargo test --release --locked -p parametric
```

Giá trị mong đợi trong test là công thức tính tay. Cụm giá đỡ trong [`tests/fixtures`](tests/fixtures) là dữ liệu thử; chương trình
không biết tới nó.
