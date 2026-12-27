# Vòng 11: phần CAD3D của Hardware Studio AI Personal 1.0

Nhánh `claude/round11-personal`, từ nền `913135abc646048fb5172802261bf4ebeb363376` của nhánh `claude/round10-1-proof`. Không PR, không merge, không tag, không phát hành.
Tên gọi duy nhất được dùng: **ứng viên nội bộ, mô phỏng khớp lý tưởng, dựng từ mã nguồn, Windows x64**.

Hợp đồng: [`round11-contract.json`](round11-contract.json). Chính sách theo đồng hồ: [`timed-policy.v2.json`](timed-policy.v2.json). Việc phải xong trước khi đóng băng: [`freeze-checklist.md`](freeze-checklist.md).

## Trang này nói gì và không nói gì

- Trang này kể đã đổi gì, vì sao, test nào đỏ rồi xanh, và điều gì chưa có. Số trong đây là của các lượt chạy **khi phát triển**, trên máy Linux.
- Số của đúng commit cuối, URL từng lượt CI, mã từng artifact nằm trong bản kê ngoài hai commit, do Mạch Lab giữ. Ghi chúng ở đây sẽ là sửa chính commit đang được kiểm.
- CAD3D chỉ nói được `CAD_READY` về phần của mình. `BLOCKED` hay `READY_FOR_OWNER` của cả cặp do Lab kết luận. `OWNER_CONNECTED` và việc đóng băng chỉ chủ dự án quyết định.
- Mọi con số là hình học danh nghĩa. **Chưa có gì được đo trên vật thật.**

## Phạm vi được chấm

Một trục, một mục tiêu cho một đầu công tác, và các họ dự án cũ trong giới hạn đã ghi. Đầu ra phụ khai tay trên cùng trục chạy được ở mức **thử nghiệm**: chương trình giải và quét va chạm cho nó, nhưng không chấm nó đi đúng hay sai.

`PASS` của đường chính không phải `PASS` của cả máy. Vì vậy mọi câu trả lời về đường đi kèm `scope` (`hsa.scope/v1`), mà một chương trình đọc được:

| Trường | Trả lời |
| --- | --- |
| `judged` | ID đầu công tác, khung tọa độ và ID các đoạn đã được chấm |
| `notJudged` | chi tiết nào chuyển động mà không có mục tiêu nào |
| `support` | từng khớp trượt hay quay: `UNVERIFIED`, kèm khoảng cách gần nhất giữa hai chi tiết |
| `assumed` | điều được coi là đúng: hồi vị, con lăn, khớp lý tưởng |
| `machine` | luôn là `NOT_JUDGED` |
| `says` | những điều trên bằng tiếng Việt, để đưa nguyên cho người dùng |

`scope` có ở `cad_path_check`, ở trang, ở bảng duyệt và ở `plate-studio verify --json`. Các công cụ khác trả bản ngắn `scopeShort`.

## Đỏ rồi xanh

| Điều sai | Trước | Nay | Test giữ |
| --- | --- | --- | --- |
| Bài hai nét, 3200 bước mỗi vòng, xung 9600 và mọi sự kiện sau nó trễ 1.000.000 µs. Đầu công tác đứng yên nên XYZ vẫn khép | luật bản 9 cho qua | đúng đường `PASS`, đúng hạn `FAIL`, chỉ vì `deadline` | `contract11.rs`, ca `lastStepASecondLate` |
| Cùng bài, mọi xung đúng giờ nhưng trục mất **một** bước từ bước 9500, lúc đầu công tác gần như đứng yên. Một bước nhỏ hơn dung sai nên XYZ vẫn khép | luật bản 9 cho qua | đúng đường `PASS`, đúng hạn `FAIL`, chỉ vì `phase` | `contract11.rs`, ca `oneStepLostAtRest` |
| Tổng hợp lại một dự án có phần thêm tay | con trượt phụ mất, không ai nói | 409 `would_lose_work` kèm từng chỗ sẽ mất; tệp dự án giữ nguyên từng byte | `hand.rs`, `path.rs`, `round11.rs`, `way.test.mjs`, `aux-output.mjs` |
| Gói vòng 10 có số đo cách ngưỡng dưới 5e-7 mm | `scan_mismatch`, `path_mismatch`; mốc đã duyệt thành `stale_approval` | gói đọc được, mốc xuất được; câu khác chữ được kể ở `otherWords` | `package.rs` của `synthesis`, hai gói mẫu ở [`fixtures/round10`](../apps/parametric/tests/fixtures/round10) |
| Người dùng cho cỡ, agent chọn gốc tọa độ | phải gán cả chỗ cho một bên | nguồn `mixed`, từng thành phần một | `round11.rs` |
| Không câu trả lời nào nói đầu phụ chưa được chấm | `PASS`, không nói thêm | `scope` | `scope.rs`, `aux-output.mjs` |
| Bộ đọc STEP độc lập ghim một bản đã bị rút | cài mới có thể hỏng | `cadquery-ocp` 8.0.1.2.0, ghim bằng SHA-256 | bước cài của CI, mọi phép kiểm STEP |

Không ngưỡng nào đổi. Không kiểm tra số, nguồn hay phiên bản nào bị nới: khi `verify` so hai báo cáo, mọi trường vẫn phải khớp như trước, trừ bốn trường câu chữ `why`, `says`, `reason`, `remedy`.

## Hạn hoàn thành từng vòng

Cho vòng thứ *n*, bước cuối phải tới lúc `startUs + n * cycleUs`, sai không quá **một chu kỳ bước danh nghĩa cộng một nhịp đồng hồ**, cả sớm lẫn muộn. Công thức số nguyên và lý do của từng số hạng: khối `timed.deadline` của hợp đồng.

Bốn câu hỏi mà một đầu công tác đứng yên trả lời giống nhau nay có chỗ riêng: xong đúng hạn (`deadline`), khép đúng chỗ (`closing`), gửi đủ bước (`turns`, `order`), trục theo đủ bước (`phase`). Không câu nào được suy ra từ câu khác, và góc không bao giờ được suy ra từ công tắc home.

`phase` đếm số bước trục đã đi so với số bước đã gửi, ngay sau bước cuối của mỗi vòng, và mức cho phép là **0**. Nó không được đo vào đúng lúc hết hạn: khi đó một lần chạy vẫn kịp giờ cũng có thể còn thiếu một bước chưa tới, nhìn giống hệt một bước đã mất. Điều kiện này do Mạch Lab đề nghị trong vòng 11, trước khi khóa hợp đồng.

Fixture cho người viết bộ chấm khác: [`timed-cases.json`](../apps/parametric/tests/fixtures/round11/timed-cases.json) có 23 lần chạy, 28 phép thử sát hai phía của hạn ở mọi tốc độ được hỗ trợ và 2 hồ sơ không dùng được. Đáp số tính bằng công thức kín, không lấy từ bộ chấm nào.
Trong đó có: sai số đồng hồ nhỏ, dừng sớm, hai xung cùng giờ, chỉ vòng giữa chậm, pha khác 0.

Ngưỡng 0,1 mm và ba vòng là của **bài 10B**, áp ở bộ chấm theo đồng hồ của Lab. `cad_path_check`, `cad_motion_scan` và `verify` dùng dung sai và mức của chính mục tiêu trong mô hình. Mức vẽ khác 0 được giữ như đã cho; không chương trình nào lặng lẽ dời nó về 0.

Bản v1 của chính sách và hợp đồng bản 9 giữ nguyên từng byte để đọc hồ sơ cũ.

## Tổng hợp lại không xóa phần thêm tay

Chương trình không trộn được phần thêm tay vào cơ cấu mới, nên không giả vờ là trộn được:

1. Nó tính xem bản đang có khác bản mà chính nó sẽ viết ra ở đâu. Không khác thì tổng hợp lại như trước.
2. Có khác thì từ chối, kể từng ID bị thêm, bị đổi hay bị bỏ. `unlockPaths` không mở được cửa này.
3. Người dùng muốn thì chọn tạo dự án khác, bằng `branchName` hay nút trên trang. Dự án mới bắt đầu từ bản nháp chưa duyệt, không mang theo mốc hay lời duyệt nào. Dự án cũ không đổi một byte.

## Đầu ra phụ, cả chuỗi

`aux-output.mjs` thêm một đĩa lệch tâm, con lăn, con trượt và khối dẫn trên cùng trục, rồi đi hết đường: quét, chấm, duyệt, lưu, xuất, đọc lại, mở nguội, tổng hợp lại, tách dự án, hoàn tác, phục hồi mốc. Một lượt trên máy phát triển, seed 11:

| Việc | Kết quả |
| --- | --- |
| Con trượt phụ so với `e·cos a + √((R + r)² − e²·sin² a)` ở 360 góc đều và 128 góc lẻ | lệch tối đa 1,8e-14 mm. Đây là **mẫu**, không phải chứng minh cho mọi góc |
| Cùng so sánh đó, do Open CASCADE giải lại từ gói, ở 3740 góc | lệch tối đa 1,0e-10 mm |
| Đường chính | `PASS`, XY tệ nhất 0,001223 mm, quét liên tục cả vòng |
| Bỏ khối dẫn của con trượt phụ | đường chính vẫn `PASS`; `guide_aux` là `UNVERIFIED`, cách 4,5 mm |
| Bỏ gối của trục | đường chính vẫn `PASS`; `turn` là `UNVERIFIED`, cách 0,1 mm, bằng lúc còn gối |

Hai dòng cuối là lý do `support` không bao giờ nói “đạt”: một khớp là lời khai, và khoảng cách giữa hai chi tiết không cho biết có gì đỡ chúng hay không.

## Câu trả lời gọn

Cùng một chuỗi việc, từng lần gọi một: tổng hợp bài hai nét, thêm đầu ra phụ, giải 24 góc, chấm, quét, sửa một nguồn.

| Lần gọi | Vòng 10.1, byte | Vòng 11, byte |
| --- | ---: | ---: |
| `cad_path_synthesize` | 8 350 | 12 016 |
| `cad_propose`, thêm phần phụ | 17 646 | 9 889 |
| `cad_apply` | 11 109 | 3 352 |
| `cad_open` | 936 | 2 605 |
| `cad_motion_solve`, 24 góc | 66 649 | 10 087 |
| `cad_path_check` | 3 497 | 7 963 |
| `cad_motion_scan` | 16 858 | 4 485 |
| Sửa nguồn một chỗ, đề xuất rồi áp dụng | 22 607 | 6 899 |
| **Cộng các lần gọi**, cả những lần không kể riêng | **185 526** | **97 067** |

Ba dòng tăng là có chủ ý: chúng mang thêm `scope`, `setting` và phần chưa được chấm. Danh sách công cụ cũng dài hơn, 113 714 thành 126 877 byte, và `cad_capabilities` đầy đủ từ 37 874 thành 39 771.

Đây là so bằng script trên một đề, không phải số của một lượt AI. Bản gọn không bao giờ bỏ trạng thái, cảnh báo, cặp chi tiết lỗi, góc tệ nhất hay phần chưa chứng minh. `gapAtLeastMm` và `leastProvedGap` là **cận dưới** chứng minh được, không phải khe đo được; số tệ nhất ở các góc mẫu và cận cho mọi góc là hai trường khác nhau.

## Nói sẵn trước khi người ta đoán sai

`cad_capabilities` và `setting` nay nói, lấy số từ chính mô hình: tâm và cỡ thật của đầu công tác; đế và mặt làm việc ở đâu; quay ngược trục thì thứ tự nét đảo lại; con lăn là khớp `fixed`; hồi vị là giả thiết; và **khi về gốc, đầu công tác có thể quét qua mặt làm việc**.
Điều cuối cùng CAD3D không kiểm được, và nói là không kiểm (`homing_not_looked_at`): nó không biết máy rời gốc ở góc nào.

## Bộ đọc STEP độc lập

`cadquery-ocp` 8.0.1.1.0 bị rút khỏi nơi phát hành. Bản thay là 8.0.1.2.0, cùng số với phần tạm của nó, cùng nhân Open CASCADE. Mọi wheel cho Linux và Windows, Python 3.13, ghim bằng SHA-256 trong [`requirements.txt`](../apps/cad3d-mcp/scenario/requirements.txt).

Cùng các gói vòng 10.1, chấm bằng hai bản trên Linux: mọi số và mọi kết luận như nhau, chỉ khác tên phiên bản và thời gian chạy. Windows cho cùng câu trả lời hay không thì xem CI của commit cuối.

Python, Open CASCADE, `ezdxf`, Node và Playwright chỉ dùng để **kiểm**. Người dùng mở ứng dụng, thiết kế, duyệt, xuất và `verify` không cần cái nào. Dựng từ mã nguồn thì theo [hướng dẫn](build-ca-nhan.md).

## Kho, gói và lời duyệt cũ

- Dạng tệp trong kho và dạng gói **không đổi**.
- `old-aux.mjs` cho chương trình vòng 10.1 thật tạo dự án có đầu ra phụ, duyệt, lưu R1, xuất; chép kho; rồi bản này mở. Đọc không ghi một byte. R1 xuất ra đúng tệp cũ. Bản này lưu thêm R2, có một chỗ nguồn `mixed`. Quay về vòng 10.1 bằng kho đang có thì cả R1, R2 và hai lời duyệt đều đọc được, và chỗ `mixed` hiện là của agent chứ không phải của người dùng; quay về bằng bản chép thì mọi byte như trước. Rồi lên lại.
- `old-places.mjs`, `old-yes.mjs`, `old-models.mjs`, `old-folder.mjs` làm việc tương tự với chương trình vòng 10, 9, 8 và 6.

## Chưa có, và những điều dễ hiểu lầm

- **Không có gì ở đây nói máy sẽ chạy được ngoài đời.** Lực, ma sát, độ rơ, độ cứng, then, chốt, thứ tự lắp và khả năng chế tạo đều chưa được xét. Con lăn chưa quay; hồi vị là giả thiết.
- Không tầng nào phản đối một khớp không có gì đỡ. Nó được kể là `UNVERIFIED`, và người xem phải tự xem.
- Đầu ra phụ phải tự vẽ, tự khai, và không được chấm. Không có bộ tổng hợp nhiều mục tiêu.
- Một mô hình vẫn chỉ nhận một mục tiêu.
- `quantization`, `timing`, `stepLoss` trong bằng chứng của CAD3D luôn là `BLOCKED`: chúng cần vết của trục, và Lab chấm.
- Đường đi của đầu công tác khi về gốc không ai kiểm.
- Trang chỉ thử trên Chromium. macOS chưa chạy bước nào.
- **Chưa có AI đăng nhập bằng tài khoản thật nào chạy**, và Windows 10 hay 11 của chủ dự án chưa được thử. Lượt mù với AI trên gói cuối do Lab điều phối; kết quả của nó, hoặc chữ BLOCKED, nằm trong bản kê của Lab.
- Trong mọi kịch bản có duyệt, người bấm nút là **một chương trình đóng vai người**, trên kho tạm. Báo cáo của kịch bản ghi rõ điều đó ở `approvedBy`. Đó không phải là AI, cũng không phải là chủ dự án.

## Chạy lại

Đây là lệnh kiểm, không phải lệnh cho người dùng. Từ thư mục `apps`:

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
node cad3d-mcp/scenario/aux-output.mjs target/aux-out --seed 11
```

```bash
target/release/plate-studio verify target/path-out/Hai-net-mot-truc_R2-motion.zip --json
```

`verify` thoát mã `0` khi gói đúng và `PASS`, `3` khi đúng nhưng chưa `PASS`, `1` và `2` khi có lỗi. Hai kịch bản lái trang bằng Chromium qua Playwright, nên Node phải tìm thấy gói `playwright`. Thiếu Open CASCADE thì chúng thoát mã `3` và kể tên phần `NOT RUN`; muốn đủ thì thêm `--python`, [cách cài](../apps/cad3d-mcp/README.md#kiểm-thử).
