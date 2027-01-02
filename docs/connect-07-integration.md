# CONNECT-07: đưa mã của CONNECT-06 về gần `main`

Bản ghi của việc tích hợp, để người đọc sau kiểm lại được bằng git. Việc này không đụng tới `main`; chỉ chủ dự án quyết định trên PR
`integration/connect-06` → `main`. Đây là tích hợp mã, không phải duyệt phát hành: trạng thái vẫn là `RC_INTERNAL`, TRIAL và PUBLIC vẫn đóng.

## Hai mốc cố định

| | |
|---|---|
| `main` lúc bắt đầu | `8d83a7c4c439da43a594cc2c40150588430a01b6` |
| Đích CONNECT-06 | `1fbefa39beecdeb5ac6059fa013a97444a0859ed`, 313 commit sau `main`, không thiếu commit nào của `main` |
| Runtime CAD lúc tích hợp | `434e8225242078968154bdcf076fdc466168b58c`; từ đó tới đích không tệp nào làm nên hai chương trình đổi một byte |
| Runtime CAD sau khi sửa G1 và B7 | `3f1e703133b2e40cdf8e2d333e3e048a9fb2b90d` |
| Runtime CAD sau khi sửa thêm H1 | `252b58c33276b08f4dc608fe87c7ac3891c3665f` |
| Kernel | đổi ở đúng hai commit, `517ce64e43c8e652df0ed851fd8c7a89f1af89cf` và `7c2daaf9f81104a6d3d1933360e03b78586f4cda`, đều ở mốc 3 |

## Từng mốc

Mỗi mốc là một commit có sẵn trong lịch sử, là tổ tiên của đích, và vào bằng merge commit: không squash, không rebase, nên SHA gốc còn nguyên. Cây Git sau mỗi lần merge phải **bằng đúng** cây của mốc
trong bảng; lần cuối thì bằng cây của đầu PR #21.

Mốc 1 tới 7 vào từng cái một. Mốc 8 tới 15 vào **cùng một lần** với các sửa đổi của PR #21, vì chúng không thể tách ra mà vẫn đạt mọi check. Lỗi đều ở bài thử hoặc giới hạn giờ, không cái nào là của chương trình:

| Lỗi | Mốc | Sửa ở |
|---|---|---|
| Bài thử bàn phím bấm phím không chọn hết chữ trên macOS | có ở mốc 8 tới 14 | `839e47f3`, mốc 15 |
| Cuộn tới một phần tử mà trang vừa vẽ lại | có ở mốc 10 tới 14 | `839e47f3`, mốc 15 |
| Hết giờ 45 phút trên Windows | bị cắt ở mốc 10 (chạy lại thì đạt), 12, 13 | `839e47f3`, mốc 15 |
| Đọc tệp mà chương trình đang khóa, luôn hỏng trên Windows | mốc 14 | `02f1b43d`, mốc 15 |
| Đọc dòng “mất liên lạc” đúng lúc trang thử nối lại | đỏ ở mốc 11 | `1fbefa39`, mốc 15 |
| Mười hai người ghi cùng lúc cho một hàng đợi tám chỗ, hỏng trên máy macOS chậm | đỏ ở mốc 12, 14, 15 | `618c8ff5`, PR #21 |

Không mốc nào bị viết lại hay đắp thêm commit. Phần đọc soát ghi riêng ở PR của từng mốc.

| Mốc | PR | Phần chính | Commit của mốc | Cây |
|---|---|---|---|---|
| 1 | #6 | bàn làm việc Plate Studio | `78f92ec6c5929b86e44e370c43c5c2bcbe30c072` | `baef2ab7ac8d42266ac68949b7224120c78a067a` |
| 2 | #7 | cad3d-mcp | `b9b6451e80db08fe68b3e9767a6ee038247e91cd` | `e498a4fb42d0200a3613514d011d690e17881b95` |
| 3 | #8 | LightDock, hai commit kernel | `17266c57f5bc2547ec9ffe38baa8d5c0ada6da89` | `05c880d96060caff5c584ef067ad0d275ae32150` |
| 4 | #9 | chữ số MORPH ONE | `3d98521ea673c4da05c9bfec4fe5adefef417022` | `63010d0a7175f4dabbc5332705dfe2b2f536a392` |
| 5 | #10 | kho dùng chung, DXF, gói Windows | `51fcfc20968c733d535ce93c4fe1d054bb70101f` | `4d659bb71b813e628b113a3c02f24dfaebe42d2e` |
| 6 | #11 | phải có người duyệt mới lưu và xuất | `bb2e5b8cb6cc6799dff623092983e37ce004f59f` | `297c091b3b6d445e02425788a65e5280f3f755f1` |
| 7 | #12 | chương trình bị giết, kho mở lại, từ chối hoàn tác | `1dd122845b2de3b1b493efca7cc2b3467da16fba` | `2d563afd5118b289899a0c544c13da2978117010` |
| 8 | #13 | chi tiết khai báo | `1ee641896dc4c731adff2a60ca924a8215c6e637` | `803e5b8bebb9dff23328fa7fcb4237d994416bd6` |
| 9 | #14 | chuyển động | `7627a2774b43c6f652308255710e2e666381e238` | `d46ceeb8c5e47cec7e3b80ac6448486ccaddd510` |
| 10 | #15 | tổng hợp cơ cấu | `e8ae2bdeeb4cbfe3747f501568bdaf694f5b9a7a` | `a542d433de3ea2e21c51b5e43d334576c641f679` |
| 11 | #16 | nguồn số, chấm theo giờ | `913135abc646048fb5172802261bf4ebeb363376` | `235cdfffcdd1bcefd587522e2e138b35ac109c6b` |
| 12 | #17 | vòng 11, runtime ghim | `80f0cbc41947a3d4a204a39887176e4aa74f66c0` | `abe8bb2f714319bd5d3a2d6721fb40503e032955` |
| 13 | #18 | CONNECT-01 và 02, runtime ghim | `de5f00f595e10316ffdb23b2a177d6b7601e3614` | `dbf494fde5485194db62a5e91859e11ddcc275ba` |
| 14 | #19 | CONNECT-03 và 04, sửa hủy sớm, runtime của CONNECT-05 và 06 | `434e8225242078968154bdcf076fdc466168b58c` | `5e50ea1d230b469d539925a17a51ae5b1ab1eeab` |
| 15 | #20 | CONNECT-05 và 06, bộ kiểm | `1fbefa39beecdeb5ac6059fa013a97444a0859ed` | `a1c81989151c9198921bd8571923109cdc6a6be2` |

SHA của merge commit không viết vào đây được, vì tệp này nằm trong một commit của chính nhánh đó. Bảng có đủ SHA ở mô tả của PR `integration/connect-06` → `main`, và đọc lại được bằng git:

```bash
git log --first-parent --merges --format='%H %T %s' 8d83a7c4c439da43a594cc2c40150588430a01b6..origin/integration/connect-06
```

Cột thứ hai là cây, so với bảng trên.

## Gỡ ra

Gỡ thì làm trên một nhánh riêng, từ mốc sau cùng ngược lên: mốc sau dựa vào mốc trước. `git revert -m 1` tạo commit mới, không xóa lịch sử và không cần force push. Muốn đưa trở lại thì revert
chính commit revert đó. Gỡ mã không đổi kho dự án của ai; nhưng bản cũ có thể không đọc được dự án mà bản mới đã sửa, nên sao lưu kho trước khi đổi chương trình.

```bash
git revert -m 1 MERGE_COMMIT
```

Mốc 8 tới 15 và PR #21 chung một merge commit nên gỡ chung một lần. Muốn gỡ một phần trong đó thì revert từng commit của phần ấy.

## Đã đọc những gì

Tám lượt đọc độc lập, mỗi lượt một phần, trên nguồn của từng mốc và của đích; người đọc được viết chương trình thử riêng và không được sửa gì. Lịch sử 313 commit được dò bằng máy: không khóa, không đường dẫn cá nhân, không dữ liệu
khách hàng, không tệp chạy được ngoài `fixtures`. Phát hiện của từng mốc nằm ở mô tả của PR đó.

## Đã sửa trong chương trình

Lúc đọc soát tìm ra một loạt lỗi có sẵn trong chương trình. Hai lỗi làm người dùng tin một điều sai được sửa trước, G1 và B7, rồi tới một lỗi làm chương trình treo, H1,
đều theo quyết định của chủ dự án; mỗi lỗi một commit, phép thử đỏ trên mã cũ rồi mới sửa. Runtime vì vậy là `3f1e7031` sau hai lỗi đầu và nay là `252b58c33276b08f4dc608fe87c7ac3891c3665f`.
Kết quả đo trên `434e8225` và trên `3f1e7031` là của bản cũ và không được mang sang.

| | Lỗi ở `434e8225` | Nay |
|---|---|---|
| **G1** | **Kết luận `PASS` sai.** Chi tiết tựa trên mặt phẳng chỉ được thử có chạm hay không ở 24 góc, cách nhau 15°, mà tầng `contact` và kết luận cả hành trình vẫn là `PASS`. Thanh Ø1 mm tựa trên tấm có lỗ Ø3,2 mm bị hụt tới 1,1 mm hai lần mỗi vòng mà vẫn đạt | Mỗi đoạn của hành trình phải có một chứng minh là chạm (`apps/parametric/src/rest.rs`). Hụt là `rest_apart` kèm góc và khe hở; không chứng minh được là `contact_unproven`, không phải đạt. Hợp đồng, mã lỗi và ngưỡng không đổi, lời duyệt cũ vẫn tính. Gói cũ đọc như trước nếu chỗ tựa của nó được chứng minh; gói cũ mang đúng cái `PASS` sai này thì `verify` từ chối, mã `scan_mismatch`; cả hai đã thử bằng gói do `434e8225` xuất |
| **B7** | **Khung kết quả của Plate Studio nói “Đã duyệt. Đúng các số này” cho số chưa ai duyệt**, khi khối dựng xong trong lúc bản nháp còn đang được ghi, và cứ nói thế tới lần vẽ lại sau. Lưu mốc và xuất hồ sơ thì vẫn đòi duyệt | Khung so lời duyệt với đúng số đang hiện, nói “Đang soát” tới khi bản nháp ghi xong, rồi tự vẽ lại |
| **H1** | **Treo khi máy hết cổng mạng.** Khi máy không còn cổng trống nào để nối tới chính nó, `cad3d-mcp` chờ mãi lúc đóng bàn làm việc của mình: lệnh đang gọi và mọi lệnh sau không có câu trả lời, và đóng client thì chương trình không tự dừng. Một kết nối mở sẵn mà không hỏi gì, như trình duyệt hay làm, cũng giữ nó lại tới 15 giây. Có từ mốc 2. Với 255 cổng thì treo sau vài trăm phiên trên Linux và Windows; với số cổng thường có, chưa thấy ai gặp | Lúc đóng, chương trình chỉ chờ những yêu cầu đã nhận và trả lời hết chúng; không chờ kết nối chưa hỏi gì, không chờ cú nối dùng để tự đánh thức. Bàn làm việc của chính nó mà tạm thời không nối tới được thì vẫn mở, lệnh báo lỗi và lần sau gọi lại được |

## Còn mở trong chương trình

Các lỗi dưới đây nằm trong hai chương trình và **chưa sửa**. Mỗi lần sửa thì runtime đổi SHA và mọi gói phải dựng, kiểm lại. Đây là danh sách cho vòng sửa runtime kế tiếp.

| | Lỗi | Ảnh hưởng | Từ mốc |
|---|---|---|---|
| F1 | Dung sai của một yêu cầu lỗ, tới 1 mm và do trợ lý AI viết, được trừ cả vào khoảng cách tới mép (`apps/parametric/src/judged.rs`). Trang duyệt không hiện dung sai và số đo được | Lỗ gần như chạm mép vẫn được ghi là đạt | 9 |
| B1 | Trang duyệt của mô hình khai báo làm tròn tới ba số lẻ: 9,9996 hiện là 10 mm | Người duyệt đọc một số khác số được niêm phong, lệch dưới 0,0005 mm | 8 |
| F2 | Giới hạn 50 giây không phải lúc nào cũng giữ được: kernel chỉ hỏi còn cần làm không sau mỗi mặt (`src/probe.rs`, có sẵn trong `main`) | Một mô hình 453 byte chạy 450 giây và chặn mọi việc dựng khác | 9 |
| C1, D5 | Xuất hồ sơ hết giờ hoặc bị hủy ở đoạn cuối trả lời là chưa ghi gì, trong khi dự án đã ghi lần xuất và tăng một phiên bản | Bản vẽ không đổi; gọi lại thì có tệp. Trái với lời hứa của `434e8225` | 4 |
| I1 | Khi hàng đợi dựng khối đầy, áp dụng đề xuất và đổi tên (đã thử), hoàn tác và làm lại (theo mã nguồn) trên LightDock, chữ số và mô hình trả lời `busy`, “thử lại sau giây lát”, dù đã ghi xong: phần xem lại kết quả đi sau lần ghi và không có chỗ trong hàng đợi (`kernel_does`) | Không mất, không ghi hai lần: gửi lại đề xuất thì được trả lời là đã áp dụng, đổi tên hay hoàn tác lại thì bị báo xung đột. Cần hơn tám việc chờ cùng lúc mới gặp | 3 |
| I2 | Khi phép quét chưa xong trong lần chờ (mặc định 20 giây), `cad_motion_scan` trả `result` và `conclusion` là `null`, trong khi khuôn nó tự khai nói hai mục đó là đối tượng hoặc không có (`apps/cad3d-mcp/src/motion.rs`) | Client dùng SDK MCP chính thức báo lỗi `-32602` thay cho “đang quét”, và phải gọi lại. Kết quả quét không sai và không mất. Cơ cấu thường gặp quét xong trong lần chờ đầu; máy chậm hay đang bận thì gặp. Tìm thấy khi chạy lại phép thử của vòng sửa G1, B7 trên máy quá tải | 9 |
| C2 | Bị giết khi đang ghi ZIP thì để lại nửa tệp dưới tên thật | `verify` từ chối tệp đó | 2 |
| G2 | `path_infeasible` nói “đã chứng minh” khi mới thử con lăn nhỏ nhất (`apps/synthesis/src/search.rs`); con lăn lớn hơn có khi cần ít chỗ hơn | Con lăn 4 tới 8 mm trong hộp 75 mm: bị từ chối; đúng 6 mm: làm được. Sai về phía từ chối, không cho ra cơ cấu hỏng | 10 |
| G3 | Cạnh và mặt thuộc loại hiếm chỉ được đo rồi nhân đôi, mà câu trả lời vẫn là `proved: true`; chỉ `measuredTriangles` của cặp nói | Chưa thấy câu “hở” nào sai vì nó | 9 |
| E1 | `verify` không so độ chính xác và đơn vị góc ghi trong tệp STEP của tấm, LightDock (`apps/cad3d-model/src/step_text.rs`); `--json` không nói là tệp không giống từng chữ | Một gói bị sửa hai chỗ đó rồi tính lại checksum vẫn được ghi là nguyên vẹn. Khối vẫn đúng khi đọc bằng kernel này; chương trình khác hiểu sao thì chưa thử | 6 |
| E4 | Một tệp STEP cố ý dựng, 10.000 `TRIMMED_CURVE` nối nhau, làm `verify` tràn ngăn xếp (`src/step/geometry.rs`, có sẵn trong `main`) | Lệnh sập, mã thoát 134, không có câu trả lời. Chỉ tới được khi mở gói của người khác bằng `verify` | 1 |
| E3 | `verify` mở mọi mục của ZIP trước khi xem manifest, không giới hạn tổng (`apps/lightdock/src/archive.rs`) | Gói 1,3 MB chiếm 1,4 GB bộ nhớ, gói 71 KB chiếm 4,2 GB | 1, 3 |
| B4 | `cad_undo` lùi cả phần đang khóa của tấm và LightDock mà không cần `unlock` | Có ghi vào danh sách thay đổi, lời duyệt tấm thành cũ | 2, 3 |
| B3, E6 | `verify` in thẳng tên dự án của gói hành trình và tên mốc của LightDock, chữ số, mô hình ra terminal | Tên có mã điều khiển hay xuống dòng có thể giả một câu của chương trình; mã thoát vẫn đúng | 3 |
| B2 | Yêu cầu lỗ hiện “đúng” mà không kèm dung sai | Như F1, ở phần đường kính và vị trí | 9 |

Những chỗ nhỏ hơn, ghi để không quên: hỏi một tư thế ở bên kia góc kỳ dị vẫn được trả lời là đã giải (G4); lời ghi chú trong nguồn về vùng tiếp xúc nói mạnh hơn điều được kiểm (G5); `--read-only` tin một chương trình lạ đứng ở cổng cũ sau khi bàn làm việc bị giết (D6); ZIP hỏng ở bước tự đọc lại không được gỡ (D7); ba công cụ ghi là chỉ đọc mà có tác dụng phụ (D8); yêu cầu lồng
20.000 tầng không có câu trả lời (D9); chương trình trên cùng máy bắt được dịch vụ cấp bộ nhớ khi chưa có khóa (B5); ghi chú và tên mốc nằm ngoài lời duyệt (B6); bước lịch sử gửi tay không được kiểm (C4); bản cũ bỏ đề xuất loại nó không biết (C5);
thư mục không được đẩy xuống đĩa sau khi đổi tên tệp (C6); bản chữ của `verify` không nói khi lời giải thích hay bản phẳng của cạnh bị sửa (E2, E7); ghi chú, giờ tạo mốc và khóa JSON trùng không được nêu (E8); hai nơi xuất cùng byte, một nơi bị hủy có thể gỡ tệp của nơi kia (C3).

Trong kernel: một khối có các tấm rời nằm chung **một** vỏ, như `mesh::solid` và tệp STEP có thể cho, vẫn được xét theo một góc và có thể sai, giống hệt `main` hiện nay. Không ứng dụng nào ở đây đi tới đó.

## Gỡ ứng dụng: chỗ trống đã lấp

Ba bảng 408, 168 và 82 ca có cài, nâng cấp và quay lại, nhưng không ca nào gỡ ứng dụng. `apps/cad3d-mcp/proof6/life.mjs` thêm đúng phần đó: một gói đi trọn từ cài lên bản trước, quay lại, cài lại, tới gỡ và cài lại sau khi gỡ, trong một hồ sơ thử. Chín dòng U01–U09 đếm
riêng, không cộng vào bảng nào. `connect-proof` chạy nó trên đúng gói của ba bảng. Ba bộ cài bị làm hỏng có chủ ý (bỏ sót chương trình, xóa bản vẽ, xóa mục của người khác) đều bị nó bắt ở U05; việc đó thử tay trên Linux, không nằm trong CI.

Bộ cài `.exe`, trình gỡ của nó và một phiên Windows 11 thật vẫn chưa thử ở bên này.

## Còn mở trong bộ kiểm

Bộ kiểm bản 4 và bản 5 được ghim theo mã băm ở cả hai repo, sửa một byte là mọi kết quả cũ mất chỗ dựa. Vì vậy ba giới hạn sau được ghi lại, không sửa:

- `review5/gather.mjs` gộp nhật ký có thể nói đạt khi nửa bản 5 chưa chạy (D3). Kết luận của CONNECT-06 không dựa vào nó mà dựa vào `proof6/report.mjs`.
- `review4/clients.mjs` giữ kết quả tốt hơn khi một ca đạt rồi hỏng (D4).
- Phép kiểm tiến trình mồ côi ghi đạt khi không đọc được danh sách tiến trình, dù chữ bên cạnh có nói (D11).

Bộ đọc `proof6/report.mjs` không nằm trong mã ghim nào và **đã được siết**: nó đọc cả kết luận mà lượt chạy tự ghi, hệ điều hành, nội dung gói và mã của từng chương trình, và không bỏ qua một lượt đã chết. Đọc lại bằng bản mới, bằng chứng của
CONNECT-06 cho cùng kết luận ở cả bốn gói. Hai chốt “nhánh này không đổi chương trình” trong `connect.yml` và `connect-proof.yml` trước đây không khớp thư mục nào; nay khớp, và có phép thử giữ.
