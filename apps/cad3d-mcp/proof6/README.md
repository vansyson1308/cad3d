# Vòng 06, bên CAD: đối chứng độc lập

Đọc nhanh cho chủ dự án: [`README-FIRST.vi.md`](README-FIRST.vi.md). Trang này dành cho người chạy lại và cho bên Mạch Lab.

Thư mục này **đứng cạnh** [`../review4`](../review4) và [`../review5`](../review5). Hai bộ đó giữ nguyên từng byte. Trong vòng 06 chương trình CAD cũng không đổi: runtime là
`434e8225242078968154bdcf076fdc466168b58c`. Sau vòng đó ba lỗi được sửa và runtime thành
`7c0a0c7cbbcbc2dde1129c2cc71fc54661707b10`; kết quả trong thư mục này là của bản trước và không mang sang, xem [bản ghi của CONNECT-07](../../../docs/connect-07-integration.md).

## Đường dẫn cố định cho bên Mạch Lab

Ghim theo SHA của commit, không theo tên nhánh.

| Cần gì | Ở đâu |
|---|---|
| Kết luận cho bốn thành phần, để người đọc | [`verdict/KET-LUAN.md`](verdict/KET-LUAN.md) |
| Kết luận, để máy đọc | [`verdict/components.json`](verdict/components.json) |
| Bốn mã theo khuôn `--approved` của bộ chạy | [`verdict/approved.json`](verdict/approved.json) |
| Bảng thay A01–A10 | [`A01-A10.md`](A01-A10.md), bản máy đọc [`replaced.json`](replaced.json) |
| Kết quả đã đọc, theo từng gói | [`results/`](results) |
| Bộ kiểm bản 5, mã băm từng tệp | [`results/SHA256SUMS-bo-kiem-05.txt`](results/SHA256SUMS-bo-kiem-05.txt) |
| Đường về `main` | [`VE-MAIN.md`](VE-MAIN.md) |

## Năm loại SHA, không thay cho nhau

| Loại | Giá trị |
|---|---|
| Runtime CAD | `434e8225242078968154bdcf076fdc466168b58c` |
| Bộ kiểm bản 5 (đã đóng băng) | `3fe64f72aa12e648cfbb086ba5eb520147de12a3` |
| Bộ kiểm vòng 06 | commit mà bạn đang đọc; mã của các tệp quyết định nằm ở [`pins.json`](pins.json) |
| Nguồn của bốn thành phần | `04b89c0e4aaf951331de2d811db8939f611df5a9` ở repo của bên Lab |
| Mã băm của tệp | nêu ở từng kết quả, không bao giờ thay cho một commit |

Mọi lệnh dưới đây đứng ở `apps/cad3d-mcp` của một bản checkout sạch, Node 22.24.0. Trên Windows đặt `git config core.autocrlf false` trước khi checkout, nếu không mã băm sẽ khác.

## Lấy bộ kiểm bản 5 từ GitHub, không cần ZIP

```bash
git worktree add --detach ../kiem-05 3fe64f72aa12e648cfbb086ba5eb520147de12a3
```

```bash
cd ../kiem-05 && sha256sum --quiet -c ../cad3d/apps/cad3d-mcp/proof6/results/SHA256SUMS-bo-kiem-05.txt
```

Danh sách có 181 tệp. Cả 181 tệp cũng đã được so với `connect-review-v5.zip` (SHA-256 `438dc9fa466ad9c2c0ecce8607a18343a7aaa566727b64b9817bb1863b260c92`): không tệp nào khác. ZIP chỉ có thêm hai tệp giấy
phép và `connect/ban.json` ghi commit của bộ kiểm. Ai lấy theo cách này thì ghi `SOURCE_PINNED`, không ghi là đã xác minh byte của ZIP.

## Lỗi hủy: năm thời điểm, không phải hai

`apps/plate-studio/tests/order.rs` chạy trọn trong một tiến trình với một đồng hồ đơn điệu, và ép từng thứ tự bằng rào chắn đặt ở chỗ ghi đĩa. Rào chắn chỉ có trong phép thử. Mỗi thứ tự mười lượt; số micro giây
được in ra để đọc, không phép so nào dựa vào nó.

| Thời điểm | Nhìn thấy ở đâu |
|---|---|
| Gửi hủy | `word sent` |
| Server nhận hủy | nằm giữa `word sent` và `word answered`; câu trả lời nói luôn nó thấy gì |
| Chốt | nằm giữa `file whole` và `file in place`: một phép so rồi đổi, mở thành đã hủy hoặc đã chốt, đúng một lần |
| Ghi bền | nội dung được đẩy xuống đĩa trước khi có tên: `file whole` |
| Phản hồi | `call answered` |

- **Hủy tới trước lúc chốt**: `canceled: true`, `state: stopped`. Không có bản nháp, không còn tệp dở, không còn khóa.
- **Ghi thắng**: `canceled: false`, `state: committed`. Đúng một bản nháp hợp lệ, và lệnh hủy không gỡ nó.
- Bản trước sửa, `de5f00f595e10316ffdb23b2a177d6b7601e3614`, trên cùng tệp thử: hai thứ tự "hủy trước" hỏng, hai thứ tự "ghi trước" đạt.

**Chưa chứng minh:** thư mục không được đẩy xuống đĩa sau khi đặt tên. Mất điện đúng lúc đó thì chưa biết cái tên có còn không.

Từ ngoài vào, bộ v5 thử mười ba mốc, mỗi mốc ít nhất mười lần. Đọc theo từng mốc bằng:

```bash
node proof6/marks.mjs --least 10 --table moc.md THU_MUC_KET_QUA_V5
```

Số ms ở đây là lúc thử, không phải điều kiện đạt. Điều kiện là: không bản nháp nào nằm lại mà không có lời nào nói tới.

| Đề hỏi | Ca | Điều phải thấy |
|---|---|---|
| Trước chốt, sau chốt | K02, K03, K04, `order.rs` | hủy trước: không có gì. Ghi trước: một bản nháp trọn vẹn, và một dòng ở stderr nói nó còn đó |
| Hủy lặp | K05 | ba lần hủy cho cùng một kết cục |
| Sai ID | K06 | không dừng lời gọi nào, và không chặn lời gọi về sau mang đúng ID đó |
| Hai phiên cùng ID | K07 | hủy bên này không đụng bên kia |
| Đóng client, client bị giết | K08, K09 | có trọn hoặc không có |
| Khởi động lại | K14 | cùng dự án, cùng mã nội dung, không tệp tạm, không khóa, không tiến trình |
| Nhường hàng đợi cho client khác | K10 | client khác luôn được trả lời, không lần nào bị từ chối vì bận |
| Qua adapter thật của gói | mọi ca trên, ở sáu đường | K15 xem thêm: không lộ đường dẫn quanh lệnh hủy |

## Mất câu trả lời sau khi đã ghi

L01–L07 cắt đường nối giữa `cad3d-mcp` và bàn làm việc ở một điểm gọi tên được, rồi chụp `cad_list_projects` trước và sau.

| Tình huống | Kết luận mà một trợ lý được phép rút |
|---|---|
| Danh sách có thêm đúng một dự án, đúng tên, đúng loại, đúng người ghi, đúng nội dung | Nhận ra được. Không gọi lại |
| Không có gì thêm | Chưa xác định cho tới khi đọc lại; kho không đổi byte nào |
| Phiên khác tạo cùng lúc một dự án cùng tên, khác loại | Lấy "bản mới nhất" là **nhầm**. Chỉ xem tên thì chưa xác định; xem cả loại thì nhận đúng |
| Chỉ có bản của phiên khác, kể cả trùng cả nội dung | Không nhận là của mình |

Không ca nào gọi lại lệnh ghi và không ca nào xóa. Kho CAD từ chối hai dự án cùng loại, cùng tên, nên hai nháp giống hệt nhau không thể cùng xuất hiện; trùng tên chỉ có thể khác loại.

**Bên Mạch Lab đang tìm bản nháp thế nào:** lớp giữa không tự tìm. Lời gọi chưa rõ kết quả nằm trong `unsettledWrites` của `studio_connection_status`, kèm lời dặn đọc `cad_list_projects` trước và không gọi lại. Trang Studio
hiện "Chưa xác định đã lưu hay chưa". Hai đường STDIO không có công cụ tình trạng đó; ở đấy lời dặn nằm trong chính câu lỗi `unsure`.

**Một chỗ từng đoán nhầm, ở trang Studio, đã sửa:** với bản vẽ vừa đưa vào, trang nhận bản nháp bằng mã ngẫu nhiên `bv-…` trong tên dự án, chỉ khi có đúng một dự án loại tấm mang mã đó, rồi tự mở dự án. Mã đó chỉ ra **bản vẽ**, không chỉ ra **ai đã ghi**. Trước đây câu "Chưa xác định" biến mất khi trang chuyển, nên bản nháp của phiên khác trông như bản vừa lưu. Từ nguồn Lab `812608d5b06bac4f524251e7f21ba39a3645f9aa`, câu báo ở lại. Bên CAD đã dựng ca nhầm trên bản cũ, rồi chạy lại đúng ca đó trên bản sửa. Chi tiết ở [`verdict/KET-LUAN.md`](verdict/KET-LUAN.md).

## Từ ELF tới màn hình

```bash
node proof6/prove.mjs --package GOI_DA_GIAI_NEN --package-sha256 SHA_CUA_ZIP --temp TAM --out RA --plugin PLUGIN … --approved proof6/verdict/approved.json --playwright PLAYWRIGHT
```

Tệp ELF lấy từ chính payload, đi qua `lab_export_trace`, `lab_verify_trace`, `cad_import_light_trace`, `cad_light_frame` trên sáu tuyến. Mỗi chuỗi bắt đầu lại từ đèn tắt.

| Thử gì | Ca | Phải thấy |
|---|---|---|
| `[80,51,20,51,80]` và `[80,40,39,40,59,60,59]` | G03 | `[0,0,1,1,0]` và `[0,0,1,1,1,0,0]`, cùng byte, cùng độ dài |
| Mẫu 2 và mẫu 4 trên trang thật, sau khi trang báo đã vẽ xong | G06 | cùng mức 51, tắt rồi sáng; hai ảnh `khung-nhin-mau-2.png`, `khung-nhin-mau-4.png` |
| Đổi một bit đầu ra | E07 | bị từ chối |
| Sai mã băm nêu kèm | E08 | bị từ chối, không thêm tệp nào |
| Khung giữ từ trước khi sửa vỏ | E10, W04, G05 | nhận ra là cũ |
| Sai phiên, sai kho | E09, G05 | không được nhận |
| Thiếu mẫu cuối | G04 | không qua được dưới tên của dấu vết đủ |
| Dấu vết viết tay (W01–W04) và dấu vết do ELF | E11, G06 | trang gọi đúng tên từng loại |

Firmware chạy trong bộ mô phỏng của Mạch Lab. **Không có phép đo phần cứng nào.** N8 vẫn là `HISTORICAL / NOT_RETESTED`: bản gốc không có ở đây. Kiểm tra khe hở và chuyển động không tự chứng minh đủ liên kết truyền lực.

### Trang phát lại của bên Mạch Lab

```bash
node proof6/replay.mjs --site TRANG/connect --playwright PLAYWRIGHT --light RA/stdio/light.json --payload GOI/ung-dung --out RA_TRANG
```

Dựng trang bằng `apps/connect/site/dung.mjs --out TRANG` của họ. Sáu ca: có nhãn phát lại cạnh mỗi hình; năm mẫu đúng như ghi; tín hiệu đúng từng byte với lần chạy ELF ở trên; không câu nào nhận là đã nối, không hỏi mạng; bản ghi bị sửa thì
khóa; không có WebGL thì ảnh thế chỗ có ghi rõ.

**Giới hạn:** trang so bản ghi với chính nó. Bản ghi bị giả đồng bộ thì trang không tự biết. Muốn biết phải so với D03 hoặc với một mã ghim ở nơi khác.

## Đọc báo cáo, ngoại tuyến

```bash
node proof6/report.mjs --expect expect.json --run KET_QUA_V4 --run KET_QUA_V5 --run KET_QUA_V6 --out report.json --table BAO-CAO.md
```

Khóa của một dòng là hệ, SHA-256 của gói, bộ, tuyến và mã ca. Bộ đọc tính lại mọi số từ từng ca, không lấy tổng của ai. Có một điều sai thì **không cho ra số tổng nào**. `--log` đọc nhật ký của một job; đọc nhật ký không bao giờ
thành "đã chạy lại trên cùng tệp".

| Mức | Khi nào |
|---|---|
| `A_SELF_TESTED` | lời của bên Lab. Bộ đọc này không nói thay |
| `B_PROBE_ON_A_CI` | bộ kiểm của bên CAD chạy trong CI của bên Lab, mọi ca bắt buộc đạt |
| `B_REVIEWED_REPORT` | bên CAD đã đọc từng ID của báo cáo trên đúng gói bên Lab dựng: không thiếu dòng nào, không thấy gì sai |
| `B_RERAN_SAME_BYTES` | bên CAD tự chạy lại trên đúng tệp đó. Chỉ mức này chứng minh điều đó |

Mẫu đạt và mẫu phải bị từ chối, viết ra tệp kèm lệnh đọc, hoặc thử hết một lượt:

```bash
node proof6/samples.mjs --out MAU
```

```bash
node proof6/samples.mjs --check
```

## Xác nhận một gói do bên Lab dựng

```bash
node proof6/confirm.mjs --expect expect.json --log NHAT_KY_JOB --out results/xac-nhan-a.json
```

Đọc nhật ký thô của **một** job ở CI của bên Lab, không chạy gì và không hỏi mạng. Chỉ ghi lời xác nhận khi mọi thứ sau khớp: từng ca do bộ kiểm in ra với từng dòng trong `report.json` của họ; mã ba bộ kiểm với `pins.json`; bảng thành phần với đúng mã đã khai, đúng gói, đúng nguồn; bốn thành phần với `verdict/components.json`; và đủ các kiểu làm hỏng bằng chứng bị cổng của họ bắt. Lệch một chỗ thì nêu chỗ lệch, thoát mã 1 và không ghi tệp. Lời xác nhận chỉ nói về đúng SHA-256 đó, và không bao giờ là `B_RERAN_SAME_BYTES`.

## Trọn một vòng đời của gói: cài, nâng cấp, quay lại, gỡ

```bash
node proof6/life.mjs --package GOI_DA_GIAI_NEN --package-sha256 SHA256 --old-package BAN_TRUOC_DA_GIAI_NEN --temp THU_MUC_TAM --out life.json
```

Ba bảng 408, 168 và 82 ca có cài, nâng cấp và quay lại (X13 ở từng plugin), nhưng không ca nào gỡ ứng dụng. Phép này đứng riêng, **không cộng vào ba bảng đó**. Nó đi trọn một chuỗi trong một hồ sơ thử, bằng chính bộ cài trong gói:

| Mã | Điều phải thấy |
|---|---|
| U01 | Cài bản trước, nối Codex và Claude Desktop: thêm đúng hai mục ở mỗi bên |
| U02 | Cài gói này lên: không đồng ý thì không đổi gì, đồng ý thì đúng từng tệp của gói |
| U03 | Quay lại bản trước, rồi lại cài gói này |
| U04 | Gỡ khi một trợ lý còn mở CAD: bị từ chối, chương trình và bản vẽ còn nguyên |
| U05 | Gỡ: không còn tệp nào của hai gói, tìm theo nội dung chứ không theo tên; bản vẽ nguyên từng byte |
| U06 | Gỡ lần nữa: nói là không có gì để gỡ |
| U07 | Cài lại: thấy đúng bản vẽ cũ, và không tự nối vào trợ lý nào |
| U08 | Path của tài khoản Windows không đổi; nơi khác ghi `NOT_RUN` |
| U09 | Không tiến trình nào còn chạy |

Ở U02 tới U07, mục và cài đặt của người khác trong hai tệp cấu hình phải còn nguyên; bước nào không đạt thì các bước sau ghi `NOT_RUN`. Đóng hẳn các trợ lý trước khi chạy: bộ cài tìm `cad3d-mcp` trên cả máy trước khi quay lại hay gỡ.

Chưa thử ở đây: bộ cài `.exe` và trình gỡ của nó, mục trong Settings của Windows, và một phiên Windows 11 thật.

## Khi một chương trình tự sập

```bash
CAD3D_WITNESS=RA/sap node --import ./proof6/witness.mjs review4/review.mjs …
```

Bộ v4 và v5 chỉ kể dòng cuối của stderr. Khi chính Node sập thì dòng đó chỉ là một địa chỉ, lý do đứng ở đầu. `witness.mjs` đứng cạnh, giữ trọn stderr và mã thoát của mọi chương trình bị sập, kể cả chương trình do từng phần của bộ kiểm mở. Nó không quyết định gì.

Nó cũng nhìn máy chủ nào chưa dừng bảy giây sau khi đầu vào đã đóng, trước khi bộ kiểm buộc nó dừng ở giây thứ mười lăm: tiến trình nào còn lại, từng luồng đang chờ gì, còn kết nối nào. Trên Windows, đặt `CAD3D_WITNESS_DEBUGGER` tới `cdb.exe` thì biết thêm từng luồng đứng ở đâu trong mã. Bản ghi nằm ở `late-*.json`. Máy chủ đã chậm sẽ đứng yên thêm một lát trong lúc được đọc; ngoài điều đó bộ kiểm thấy đúng những gì nó vốn thấy.

```bash
node proof6/again.mjs --package GOI --out RA.json --servers 4 --minutes 40
```

Gọi lại đoạn chạy firmware của `A03` nhiều vòng trên máy chủ Mạch Lab của gói. Mã thoát 1 khi có một lần sập, dù hiếm. Không sập lần nào thì đó là số vòng đã chạy, không phải bằng chứng là sẽ không sập.

```bash
node proof6/again.mjs --package GOI --out RA.json --pressed
```

Phép này không chờ may. Nó buộc V8 bỏ mã đã tối ưu đều đặn (`--deopt-every-n-times`), đúng việc làm Node 22.24.0 sập, ở sáu mức, và đòi kết quả giống từng byte máy chủ không bị ép. Thêm `--breaks` thì đảo lại: chỉ đạt khi gói sập **đúng chỗ đó**, dùng cho gói biết trước là còn lỗi, để phép thử tự chứng minh là nó bắt được.

## Khi một máy chủ không tự dừng

```bash
node proof6/ends.mjs --program CAD3D-MCP --relay LAB/apps/hardware-demo/relay.mjs --lab --out RA.json --minutes 80
```

Mở hai phiên trên cùng một kho, gọi rồi hủy vài lệnh, đóng cả hai, và lặp lại. Máy chủ nào đóng chậm thì được xem ngay lúc còn đứng đó: tiến trình nào, từng luồng đang chờ gì, còn kết nối nào, và cuối cùng có tự dừng không.
Bỏ `--relay` thì thử riêng `cad3d-mcp`. Thêm `--at-work` thì máy chủ Mạch Lab bị đóng giữa lúc đang chạy firmware. Mã thoát 1 khi có một lần chậm hoặc một lệnh không được trả lời. Không lần nào chậm thì đó là số lần đã đóng, không phải bằng chứng là sẽ không có.

```bash
CAD3D_WITNESS=RA/sap node --import ./proof6/witness.mjs proof6/whole.mjs --programs THU-MUC --relay LAB/apps/hardware-demo/relay.mjs --out RA --minutes 80
```

`ends.mjs` đóng rất nhiều lần nhưng mỗi phiên làm ít việc. `whole.mjs` chạy trọn phần hủy của bộ v5, phần mà `K14` đóng lại, nhiều vòng, đúng thứ tự các ca và đúng hai máy chủ của cột cài vào ứng dụng máy tính. `witness.mjs` đứng cạnh để nhìn máy chủ nào chậm.

```
node proof6/ends.mjs --program CAD3D-MCP --silent --out RA.json --minutes 5
node proof6/strangers.mjs --out RA.json -- node proof6/whole.mjs …   (hoặc --minutes 80 để chỉ canh)
```

`--silent` mở một kết nối tới bàn làm việc mà không hỏi gì, ngay trước hoặc ngay sau lúc đóng. Trước `252b58c3`, một kết nối như vậy giữ máy chủ lại 15 giây, đúng bằng hạn chờ của `K14`. Không phần nào của chúng ta mở loại kết nối này, nên `strangers.mjs` mở vài cổng ở 127.0.0.1, không mời ai, và ghi lại chương trình nào của máy tự nối vào, tên gì, ở lại bao lâu. Nó không giữ nội dung được gửi. Báo cáo ghi cả thời gian đã canh (`watchedMs`): "không ai nối vào" chỉ có nghĩa trong khoảng đó.

`connect-ends.yml` chạy cả hai trên Windows Server, và chạy thêm một lượt khi cả máy chỉ còn 255 cổng: chính lượt đó tìm ra H1, ghi ở [bản ghi của CONNECT-07](../../../docs/connect-07-integration.md).

## Một lỗi của bộ kiểm ở mốc 05

Ở `3fe64f72…`, phép thử Rust `cancel` hỏng trên Windows vì **hàm phụ của phép thử** đọc một tệp mà bàn làm việc đang khóa. Chương trình không sai. Nhánh 05 không được đẩy
thêm nên bản sửa nằm ở nhánh này, trong `apps/plate-studio/tests/cancel.rs`. Runtime không đổi một byte.
