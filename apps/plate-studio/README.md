# CAD3D | Plate Studio

Bàn làm việc chạy trên máy của bạn, soát **hình học danh nghĩa** của một tấm chuyển gá: tấm chữ
nhật có hai cụm bốn lỗ tròn xuyên. Cụm A gắn vào đế đang có, cụm B nhận thiết bị khách gửi.

Khách đổi bước lỗ B. Ứng dụng được làm để kỹ thuật viên tự nói được câu này, bằng số thật:

> Bốn lỗ B dịch 3 mm, phần vật liệu còn lại chỉ 1,60 mm. Tôi phải hỏi khách có được xoay thiết bị
> hay không.

Sau đó gửi cho xưởng một bộ hồ sơ có tên phiên bản, mở lại được và đối chiếu được.

![Bản khách đổi B, đang chọn một cặp lỗ quá sát](fixtures/anh/3-chon-cap-lo.png)

Claude Code, Codex hay agent khác nói MCP cũng làm được các việc này qua [`cad3d-mcp`](../cad3d-mcp/README.md),
trên cùng dự án. Trang đang mở tự cập nhật, ghi rõ ai vừa sửa gì, và không bỏ mất việc bạn đang làm dở.

Mục **LightDock** ở đầu trang mở bàn thứ hai: [vỏ đèn báo](../lightdock/README.md) dựng thành khối thật, đo chỗ
vướng và khe hở, và phát lại trạng thái LED từ một trace mà Mạch Lab xuất. Hai loại dự án để riêng, dùng chung
cách lưu, hoàn tác, mốc, xuất hồ sơ và xử lý xung đột.

Mục **MORPH ONE** mở bàn thứ ba: [một chữ số bảy đoạn](../morph-one/README.md) gồm bảy thanh lật theo đúng mặt nạ
trong trace, dừng được ở góc bất kỳ để xem va chạm và vùng quét. Lưu mốc, so mốc và xuất bộ STEP tham khảo ở tư thế
đang xem đều làm được ở đây.
Nút **Trình chiếu** chiếu chữ số lên cả màn hình trong khung 16:9, [cách dùng](../morph-one/README.md#trình-chiếu).

Mục **Thiết kế tự do** mở bàn thứ tư: [chi tiết và cụm tĩnh có tham số](../parametric/README.md), do trợ lý AI đề xuất hoặc mở từ
tệp dự án. Trang hiện cây đặc trưng, từng chi tiết, mặt cắt, trước và sau một thay đổi, chỗ nào thất bại và vì sao; sửa được tham số
và duyệt ngay ở đó. Loại này cũng phải có người duyệt đúng nội dung thì mới lưu mốc và xuất được.

Mô hình có khai khớp thì trang có thêm thanh **Chuyển động**: nhập hay kéo góc trục dẫn, chạy tới, chạy lùi, dừng, bước từng nấc. Mọi tư thế trên
hình là tư thế bộ giải đã trả lời, không nội suy; khi dừng, trang hỏi lại đúng góc đang xem và thử các khối ở góc đó. **Quét cả hành trình** xét
cả các góc ở giữa và đưa bạn tới đúng góc có va chạm. Kéo thanh hay quét không ghi gì vào dự án. Bảng duyệt tự quét cả hành trình trước rồi mới có nút Duyệt.

## Ứng dụng không nói gì

Kết quả “Đạt” chỉ có nghĩa là số danh nghĩa đạt hai ngưỡng bạn nhập: vật liệu giữa hai lỗ và vật
liệu từ lỗ tới mép. Ứng dụng **không** kiểm lắp vừa, đầu bulông và khoảng thao tác, dung sai, tải,
độ bền, vật liệu, đồ gá hay khả năng gia công. Hai ngưỡng 3 mm có sẵn là **số mẫu để thử**, chưa phải
quy tắc của xưởng nào. Màn hình và hồ sơ đều ghi rõ các điều này.

Bản này chỉ nhận tấm phẳng chữ nhật, hai cụm lỗ, mỗi cụm bốn lỗ tròn xuyên, hướng 0/90/180/270°, đơn
vị mm. Miền số: phôi 1 đến 1000, dày 0,1 đến 200, bước 0,1 đến 1000, đường kính 0,1 đến 500, tâm −1000
đến 1000, ngưỡng 0 đến 100.

## Chạy từ bản clone sạch

Dùng cùng Mạch Lab thì bắt đầu ở
[Hardware Studio AI](https://github.com/vansyson1308/labwired-core/tree/claude/hardware-studio-r11/apps/hardware-demo); ứng
dụng đó tự mở CAD3D, bạn không phải chạy gì ở đây. Trên Windows, cách dựng, đặt vào chỗ ở lâu dài, sao lưu và quay lại bản cũ ở
[`docs/build-ca-nhan.md`](../../docs/build-ca-nhan.md).

Cần Git và Rust cài bằng [rustup](https://rustup.rs). rustup tự lấy đúng bản Rust ghi trong
`rust-toolchain.toml`. Trên Windows, trình cài rustup sẽ hướng dẫn cài thêm bộ công cụ biên dịch C++
để liên kết chương trình. Không cần Node, không cần tài khoản. Lần biên dịch đầu cần mạng để tải thư
viện Rust; sau đó chạy không cần mạng.

```bash
git clone --no-checkout https://github.com/vansyson1308/cad3d
git -C cad3d checkout --detach 434e8225242078968154bdcf076fdc466168b58c
cd cad3d/apps/plate-studio
cargo run --release --locked
```

Trình duyệt mở tại `http://127.0.0.1:7413/`. Thư mục dữ liệu trống thì trang hỏi bắt đầu từ đâu và không tự tạo
gì: tạo dự án mới, mở tệp, hoặc xem dự án mẫu. Nếu cổng bận, chương trình thử chín
cổng tiếp theo và in ra địa chỉ. Nhấn `Ctrl+C` ở cửa sổ lệnh để dừng.

`plate-studio` là **một tệp duy nhất**, giao diện nằm sẵn bên trong, và `cad3d-mcp` cần nó nằm ngay cạnh để kiểm gói. Tệp tự
dựng không được ký số. Windows, Defender hay trình duyệt cảnh báo thì dừng và ghi lại cảnh báo, đừng bỏ qua.

### Khi sửa giao diện

```bash
cargo run -- --web web
```

Giao diện được đọc thẳng từ thư mục `web/`; sửa tệp rồi tải lại trang, không cần biên dịch lại.

### Các lệnh khác

| Lệnh | Việc |
|---|---|
| `plate-studio --port 8000 --data-dir D:\du-an --no-open` | Chọn cổng, nơi lưu, không tự mở trình duyệt |
| `plate-studio --exports-dir D:\ho-so` | Giữ các gói đã xuất ở nơi khác. Không ghi thì là `exports` trong nơi lưu, như của `cad3d-mcp` |
| `plate-studio demo thu-muc` | Chạy cả kịch bản mẫu bằng kernel thật, ghi gói R2 và báo cáo lỗi |
| `plate-studio verify goi.zip` | Mở một gói đã gửi, của tấm, LightDock, MORPH ONE hoặc thiết kế tự do, đối chiếu checksum, mã phiên bản, khối STEP, bản vẽ DXF, bảng lỗ, tờ soát và manifest. Gói MORPH ONE xuất từ một mẫu của trace: thêm tệp trace vào cuối lệnh để soát cả chữ số, số mẫu và nguồn |
| `plate-studio verify goi.zip --json` | Như trên, in một dòng `cad3d.verify/v1` cho chương trình khác đọc: `verdict`, `geometryVerified`, `traceVerified`, `traceState`, mã của từng lỗi. Mã thoát 0 là đạt, 1 không đạt, 2 không đọc được tệp, 3 chưa đủ vì gói nêu một trace mà không ai đưa |
| `plate-studio verify` trên hồ sơ hành trình | Dòng `--json` có thêm `holds.motion.scope`: đầu nào được chấm, phần nào chưa. Gói của bản cũ đúng số mà khác câu chữ thì vẫn đạt, và `otherWords` nói khác ở đâu. Gói làm trên máy khác nêu một góc khác tốt như nhau thì góc đó được kiểm riêng, và `otherChoices` kể ra |
| `plate-studio bench 200` | Đo thời gian trên máy của bạn |

Khi gọi qua Cargo, thêm `cargo run --release --locked --` phía trước.

Dự án nằm ở `%LOCALAPPDATA%\plate-studio` trên Windows, `~/.local/share/plate-studio` trên Linux,
`~/Library/Application Support/plate-studio` trên macOS. Mỗi dự án là một tệp JSON. Không có dữ liệu
nào rời khỏi máy.

Bấm tên dự án để thấy **Ở đâu trên máy này**: địa chỉ của đúng dự án đang mở, mã dự án, thư mục dữ liệu, thư mục hồ
sơ, **mã kho** và **mã phiên**. Trang nào, trợ lý AI nào đang mở và báo cùng mã phiên (`workbench.run`) là đang làm trên cùng các dự
án. Mã phiên sinh ngẫu nhiên mỗi lần Plate Studio mở, nên phải so lại sau khi mở lại. Mã kho tính từ đường dẫn thư mục: khác nhau
là khác đường dẫn, còn giống nhau thì chưa chắc cùng kho. Hai mã này không phải khóa. Đổi tên dự án không đổi mã dự án và địa chỉ.

**Tải tệp dự án** lưu cả dự án, đủ các mốc và bản nháp, thành một tệp JSON; **Mở tệp JSON…** mở tệp đó thành một dự án
riêng có mã mới, trên máy này hay máy khác. Tấm khoan, LightDock và MORPH ONE đều có, mỗi trang chỉ nhận tệp của loại
mình. Tệp nguồn chỉ được đọc. Tệp có trường lạ, số ngoài miền hay mốc không khớp mã nội dung bị từ chối kèm lý do.
Danh sách thay đổi và danh sách lần xuất không đi theo; dấu “Đã đo trên linh kiện thật” của LightDock thì có. Trợ lý AI
không mở được tệp thay bạn.

## Demo 100 giây

| Giây | Làm | Nói |
|---|---|---|
| 0 | Mở trang, bấm **Mở dự án mẫu**. | “Đây là tấm khách đã chốt, R1. Chỗ sát nhất còn 4,18 mm.” |
| 10 | Bấm **Thử thay đổi của khách**, hoặc gõ `66` vào **Bước X** của thiết bị B. | “Khách đổi thiết bị. Bốn lỗ B dịch 3 mm, vật liệu chỉ còn 1,60 mm.” |
| 25 | Bấm dòng **A.NE và B.NE chỉ còn 1,60 mm**. | “Đúng chỗ này, giữa hai mép lỗ. Khối vẫn dựng được, nhưng nút xuất đã khóa.” |
| 40 | Đánh dấu **Được phép thử xoay B 90°**, bấm **Xem trước**. | “Ứng dụng chỉ thử điều tôi cho phép. Xoay thì còn 4,00 mm, nhưng phải hỏi khách.” |
| 55 | **Áp dụng…**, đọc cảnh báo, **Đã hiểu, áp dụng**. | “Hướng thiết bị đã đổi, cảnh báo này đi theo hồ sơ.” |
| 65 | Dòng **Duyệt số liệu**, mở trang duyệt, xác nhận từng số, **Duyệt**. | “Chưa có người duyệt số thì không lưu mốc, không ra hồ sơ. AI cũng không tự duyệt được.” |
| 80 | **Lưu mốc**, đặt tên, **Xuất hồ sơ**, **Tạo hồ sơ R2**. | “R1 còn nguyên. Xưởng nhận STEP, DXF, bảng lỗ, bản vẽ soát và mã phiên bản.” |
| 95 | Mở `review.svg` trong ZIP. | “Có ghi rõ những gì chưa kiểm.” |

Muốn làm lại từ đầu: bấm tên dự án, chọn **Tạo lại dự án mẫu**. Dự án cũ không bị ghi đè.

## Duyệt số liệu

Mỗi số của tấm nhớ nó từ đâu tới: được cung cấp lúc tạo, mặc định chưa ai nhập, đã sửa sau khi tạo, hoặc chưa rõ
nguồn (dự án của bản cũ, tệp nhập vào). Chưa có người duyệt đúng các số đang có thì không lưu mốc và không xuất được,
dù bấm trên trang, gọi qua MCP hay xuất lại một mốc cũ.

Trang duyệt (`approve.html`, mở từ dòng **Duyệt số liệu**) đặt bản vẽ gốc cạnh 13 số, chỉ ra số nào đã đổi so với mốc
trước, và bắt xác nhận từng giá trị chưa ai nhập. Sửa một số, đổi góc xoay, ngưỡng hay đổi ảnh là phải duyệt lại. Mốc
giữ lần duyệt của riêng nó. Mốc của bản cũ mang nhãn chưa có bằng chứng duyệt, duyệt ngay trên trang này được, và không
bao giờ tự thành đã duyệt.

Ảnh bản vẽ ở lại trong thư mục dữ liệu; hồ sơ chỉ mang mã SHA-256 và cỡ ảnh. Duyệt là đối chiếu số với nguồn, không
phải duyệt gia công. Nút duyệt chỉ nhận từ chính trang này trong trình duyệt của máy, nên trang web khác hay công cụ MCP
không bấm được. Nó **không** chặn được một chương trình đang chạy bằng tài khoản của bạn và điều khiển được trình duyệt,
cũng không chặn được chương trình của tài khoản khác đang chạy trên cùng máy. Trên máy dùng chung, tắt ứng dụng và trợ
lý AI khi rời máy.
[Hướng dẫn từng bước](../cad3d-mcp/docs/nho-mot-tro-ly-ai.md) và [hợp đồng cho Mạch Lab](../../docs/round7-contract.json).

LightDock và MORPH ONE không qua bước này. Thiết kế tự do thì có, ngay trên trang của nó: người dùng xem khối, từng chi tiết,
kích thước và số lượng rồi duyệt đúng nội dung đang hiện. Không bắt có ảnh nguồn. Đổi tham số, chỗ đặt, số lần đặt hay công thức
thì phải duyệt lại.
Bảng duyệt ghi cạnh mỗi tham số nó được khai thẳng hay tính ra và ai đưa ra: người dùng gõ trên trang, chương trình
nói lại, hay chưa rõ. Số chưa rõ được đánh dấu; việc đó không chặn nút duyệt.

## Đường của đầu công tác

Thiết kế tự do có mục tiêu `hsa.path-target/v1` thì trang vẽ **đường mong muốn** (nét rộng, nhạt) và **đường giải ra** (nét mảnh, đậm) chồng lên nhau, mỗi loại
đoạn một màu, có mũi tên chỉ chiều đi. Kéo góc thì chấm trên hình, số XYZ và khối 3D cùng đi. Dưới hình là từng số của bằng chứng kèm giới hạn; bấm vào góc nào thì cơ
cấu mở đúng tư thế góc đó, và **Tới góc …** đưa tới chỗ tệ nhất.

- Đổi pha hay kích thước một cam thì đường mới hiện ngay lúc xem thử, đường đang lưu nằm cạnh bằng nét xám, và trang nói cam nào làm lệch.
- Dưới hai đường là mục **chưa ai chấm**: chi tiết nào chuyển động mà đầu công tác không phụ thuộc vào, khớp nào chưa biết có gì đỡ, và những điều được coi là đúng.
  Bảng duyệt có cùng mục đó. “Đạt” ở đây chỉ nói về một đầu công tác, không nói về cả cụm.
- **Tổng hợp lại cơ cấu…** tìm cơ cấu cho mục tiêu đang có, với giới hạn do bạn đặt. Dự án có phần thêm hay sửa tay mà cơ cấu mới không có thì trang không thay: nó
  kể từng chỗ sẽ mất và cho chọn đặt cơ cấu mới thành một dự án khác, còn dự án này giữ nguyên bản nháp, mốc và lời duyệt. Giới hạn cũ mà bạn không gõ lại cũng được hỏi như vậy; gõ thêm giới hạn
  thì phải tìm lại. Cơ cấu mới to hơn hay cong gắt hơn cơ cấu cũ thì trang nói từ bao nhiêu thành bao nhiêu. Tìm xong vẫn là xem thử; bấm áp dụng mới ghi. Không tìm được thì trang nói đoạn
  nào đòi điều gì, và phân biệt đã chứng minh là không thể với mới hết số lượt thử.
- **Dán JSON…** nhận cả một mục tiêu: trang tổng hợp ra một dự án mới, chưa duyệt.
- So hai mốc thì hai đường nằm cạnh nhau, kèm chỗ cách nhau xa nhất.
- Bảng duyệt có cả mục tiêu, ai đưa ra nó, và hai đường. Đường lệch mục tiêu thì không duyệt được.

## Khi mất liên lạc với chương trình

Chương trình giữ kho bị tắt ngang thì trang đang hiện báo ngay và khóa các nút ghi: lưu, duyệt, xuất, đổi tên, tạo, nhập,
áp dụng. Trang đang ẩn thì đọc lại lúc được mở ra. Ô số vẫn gõ được; số đó nằm trên trang và chưa vào máy. Khi có chương
trình mở lại kho, trang tự nối lại, đọc lại mã, phiên bản và mã nội dung của dự án đang mở rồi mới mở khóa:

- Không có gì đổi: nói vậy và đi tiếp.
- Dự án đã khác lúc trang đọc, kể cả khi vẫn mang số phiên bản cũ: trang nói khác gì. Có bản đang sửa thì trang giữ nguyên bản
  đó, chưa ghi, và cho chọn như khi hai bên cùng sửa.
- Địa chỉ đó nay phục vụ một kho khác: nói rõ là kho nào, và vẫn khóa.
- Một lệnh ghi đã gửi mà mất câu trả lời: trang **không tự gửi lại**. Nó đọc lại rồi nói lệnh đó đã vào máy, chưa, hay không
  rõ.

## Bộ hồ sơ

`Doi-cum-ga-01_R2.zip`, xem bản mẫu trong [`fixtures/goi-mau`](fixtures/goi-mau):

| Tệp | Nội dung |
|---|---|
| `…_R2.step` | STEP AP214 ghi từ chính khối vừa kiểm |
| `project.json` | Dự án cho tới mốc này, mở lại bằng **Mở tệp JSON…** |
| `holes.csv` | ID, cụm, x, y, đường kính, kiểu xuyên, đơn vị; dấu thập phân là dấu chấm |
| `review.svg` | Bản rà soát A4 ngang để hỏi giá, mở bằng trình duyệt và in được |
| `…_R2.dxf` | Bản vẽ cắt 1:1, đơn vị mm: một vòng bao kín và tám vòng tròn |
| `manifest.json` | Mốc, mã nội dung, bản kernel, kết quả soát, điều chưa kiểm, ghi nhận duyệt số liệu, SHA-256 của năm tệp trên |

Gói chỉ được tạo khi STEP đọc lại cho đúng một khối, đúng tám trục lỗ và đường kính (sai lệch tối đa
10⁻⁶ mm), đúng hộp bao và thể tích. Đọc lại sai thì dừng, báo lý do, bản nháp vẫn còn. Bản chưa đạt
không có gói; thay vào đó có **báo cáo lỗi** `BAO-CAO-LOI_….svg`, không kèm tệp chế tạo.

Trình duyệt tải gói về như thường, và một bản nữa được giữ trong thư mục hồ sơ. Xuất xong, trang ghi tên mốc, đường
dẫn và có nút **Mở thư mục**; nút **Mở thư mục hồ sơ** cũng nằm trong danh sách mốc. Xuất lại một mốc thì ra đúng
tệp cũ, trừ khi dự án đã đổi tên từ lần xuất trước. Trùng tên với tệp khác thì ghi thành `…-2.zip`, không ghi đè.
Chỉ trang mở được thư mục, và chỉ đúng thư mục ấy; agent không có lệnh này.

Bản vẽ DXF viết theo bản 12 (`AC1009`), cùng gốc và trục với STEP, nhìn từ +Z. Lớp `OUTLINE` chỉ có vòng bao,
lớp `HOLES` chỉ có tám lỗ; không có kích thước, chữ hay đường tâm. Đường vẽ là biên danh nghĩa, **chưa bù bề rộng
mạch cắt**. Trước khi giao gói, bản vẽ được đọc lại và so từng góc, từng tâm, từng bán kính với dự án. Manifest mô tả
nó ở mục `drawing`. Tệp không ghi mã bản của định dạng ở phần đầu, và thiếu mã đó nghĩa là bản 12. Gói làm trước khi có bản vẽ, như gói mẫu, không có mục này và vẫn mở được.

## Dữ liệu đi thế nào

```text
 ô nhập ──► Draft.spec (PlateSpec) ──► holes(spec): một danh sách 8 lỗ, mã A.NE … B.SE
   ▲            │  mã nội dung                │
   │            │  = SHA-256 của bản chuẩn    ├─► soát khoảng cách ─► Finding ─► 2D, cột kết quả
   │            ▼                             ├─► so với mốc ───────► bảng dịch chuyển, nét đứt
 undo/redo   tự lưu vào một tệp JSON          └─► springrep: profile 8 vòng ─► extrude ─► check
                │                                       │
                │ Lưu mốc                               ├─► lưới hiển thị ─► 3D (chỉ để nhìn)
                ▼                                       └─► STEP ─► đọc lại ─► so với danh sách lỗ
           Revision (không đổi nữa) ──► soát lại, dựng lại, đọc lại ──► ZIP + manifest
```

- Máy chủ Rust tính mọi con số. Trang web chỉ gửi số liệu và vẽ câu trả lời.
- Mỗi lần sửa có số yêu cầu và mã nội dung. Câu trả lời của bản cũ về muộn thì bị bỏ. Nút xuất khóa từ
  phím gõ đầu tiên, và máy chủ tự chặn lần nữa khi có ai gọi thẳng API.
- Mã nội dung là SHA-256 của một văn bản có thứ tự cố định, bắt đầu bằng `plate-studio/spec@1`, mỗi
  dòng một số ở dạng thập phân ngắn nhất đọc lại ra đúng số đó. Xem `canonical` trong `src/model.rs`.
- Mã phiên bản băm cả tên mốc, ghi chú, thời điểm và mã của mốc cha, nên tệp bị sửa tay sẽ lộ ra. Đây
  là để phát hiện nhầm lẫn, không phải chữ ký số.
- Checksum ai cũng tính lại được, nên `verify` không tin nó một mình: STEP, DXF, `holes.csv`, từng dòng của
  `review.svg` và từng mục của manifest đều được so với `project.json`. Sửa một tệp rồi tính lại checksum
  thì vẫn bị bắt, và lời báo ghi rõ chỗ lệch.
- Tệp STEP và DXF không được có gì ngoài những thứ một tấm cần: thêm một mặt cạnh khối, một đơn vị thứ hai hay
  một lớp lạ đều bị từ chối, vì phần mềm khác có thể hiện hay đọc đúng cái đó. Hai chỗ không ai soát: chú
  thích (mã nhóm 999) trong DXF, và bản phẳng của từng cạnh mà STEP ghi kèm khối. Với STEP, `verify` nói khi
  tệp không giống từng chữ với tệp chương trình viết cho cùng số liệu.
- **Ba chỗ `434e8225` chưa làm đúng điều vừa nói, chưa sửa.** Độ chính xác và đơn vị **góc** ghi trong tệp STEP của tấm và LightDock không được so: đổi
  hai chỗ đó rồi tính lại checksum thì vẫn đạt. Câu “không giống từng chữ” chỉ có ở bản chữ của tấm; `--json` và các loại gói khác không nói. Và
  `verify` chưa chịu được tệp cố ý dựng để phá: một ZIP rất nhỏ có thể chiếm vài GB bộ nhớ hoặc làm lệnh sập (mã thoát khác 0). Tệp nhận từ người lạ
  thì so mã phiên bản với người gửi trước, và coi lệnh bị sập là không đạt. Bàn làm việc và `cad3d-mcp` không mở tệp STEP hay gói của người khác.
- Ba điều `verify` không biết được. Gói không có chữ ký, nên làm lại **trọn vẹn** gói cho một tấm khác thì nó
  vẫn nhận: hãy so mã phiên bản với người gửi. Tệp DXF không ghi tên lỗ, nên đổi chỗ hai lỗ cùng cỡ trong đó
  vẫn là cùng một bản vẽ; tên lỗ nằm ở `holes.csv`, `review.svg` và trên mặt lỗ trong tệp STEP. Bản chương
  trình, kernel và giờ xuất ghi trong manifest là lời của gói, không có gì để đối chiếu.
- Gói LightDock, MORPH ONE và thiết kế tự do được soát cùng một cách: từng mặt của từng khối, tên, màu, đơn vị và chỗ đặt trong mỗi
  tệp STEP phải đúng như số liệu trong `project.json`, tên tệp phải đúng dự án và mốc, và không tệp nào có thêm gì.

## Chọn kỹ thuật

| Việc | Cách làm | Vì sao |
|---|---|---|
| Dựng khối | Một profile có tám vòng trong đặt tên, extrude một lần | Khỏi phép trừ khối; mỗi mặt trụ mang tên lỗ của nó, giữ nguyên sau khi dựng lại |
| Khoảng cách | Công thức `hypot(dx, dy) − ri − rj` trên số thực, so trước khi làm tròn | Chính xác, không phụ thuộc lưới |
| Kiểm STEP | So từng trục và đường kính, không chỉ thể tích | Dời một lỗ thì thể tích không đổi; có test chứng minh việc này bị bắt |
| Giao diện | HTML, CSS, JavaScript thuần, nhúng trong chương trình | Không CDN, không bước build, chạy khi không có mạng |
| Máy chủ | `std::net` và `httparse`, một luồng cho một yêu cầu | Bản đầu dùng `tiny_http`; test trình duyệt cho thấy kết nối giữ mở của trình duyệt có lúc làm trang treo |
| Tách khỏi kernel | Crate riêng, `Cargo.lock` riêng | Kernel vẫn không có phụ thuộc nào, API và giấy phép giữ nguyên |

Gõ `57,375` bị từ chối vì có thể là 57375 hoặc 57,375; ô nhập gợi ý gõ `57,3750`. Đây là chủ ý: thà
hỏi lại còn hơn đoán sai.

## Kiểm thử

```bash
cargo test --locked
```

```bash
node --test web/tests/*.test.mjs
```

Test trình duyệt cần Node 20 trở lên, Playwright có Chromium, và bản release đã biên dịch:

```bash
npm install --no-save playwright && npx playwright install chromium
```

```bash
node --test e2e/*.test.mjs
```

Workflow [`plate-studio.yml`](../../.github/workflows/plate-studio.yml) chạy các lệnh trên cho cả `cad3d-mcp`,
cùng `cargo fmt`, `cargo clippy`, ca nghiệm thu qua MCP và lệnh `verify` trên gói mẫu, ở mỗi pull request có
sửa ứng dụng hay kernel.

Đặt `SHOTS=thu-muc` để lưu ảnh chụp từng bước. `node e2e/bench.mjs 60` đo thời gian người dùng phải chờ.
`node e2e/cold.mjs 30` mở trang MORPH ONE 30 lần từ số không, mỗi lần một tiến trình, một thư mục dữ liệu và một trình
duyệt mới, và báo lỗi nếu có lần nào quá 10 giây.

## Thời gian đo được

Đo ngày 23/12/2026 trên Intel Xeon 2,10 GHz, 4 luồng, Linux x86_64, bản release, tấm mẫu tám lỗ, máy
không chạy việc khác. Máy khác sẽ cho số khác.

`plate-studio bench 200`, 200 mẫu mỗi dòng, bước lỗ B đổi theo từng mẫu:

| Việc | p50 | p95 | Lâu nhất |
|---|---:|---:|---:|
| Soát bằng công thức | 0,16 ms | 0,19 ms | 0,23 ms |
| Dựng và kiểm khối | 1,0 ms | 1,1 ms | 1,5 ms |
| Dựng, ghi STEP, đọc lại, làm lưới hiển thị | 7,3 ms | 7,9 ms | 9,4 ms |
| Đóng gói ZIP, gồm dựng và mở kiểm lại | 12,8 ms | 13,5 ms | 14,2 ms |

`node e2e/bench.mjs 60`, 60 mẫu mỗi dòng, Chromium không cửa sổ:

| Người dùng chờ | p50 | p95 | Lâu nhất |
|---|---:|---:|---:|
| Gõ xong tới kết quả soát | 70 ms | 75 ms | 82 ms |
| Gõ xong tới khối đã kiểm | 349 ms | 349 ms | 350 ms |
| Bấm tạo tới khi ZIP nằm trên đĩa | 60 ms | 63 ms | 77 ms |

Hai dòng đầu gồm cả khoảng ứng dụng cố ý đợi người dùng gõ xong: 60 ms trước khi soát và thêm 260 ms
trước khi dựng khối.

## Giới hạn đã biết

- Chưa thử với người dùng thật. Kịch bản thử nằm ở [`docs/thu-nghiem.md`](docs/thu-nghiem.md).
- Trên Windows, test tự động đã qua trên máy ảo của GitHub Actions, gồm cả test trình duyệt bằng Chromium
  không cửa sổ. **Chưa ai dùng thử bằng tay** trên một máy Windows thật.
- macOS có trong workflow. Chỉ coi là đã kiểm ở bản nào mà job `plate-studio (macos-latest)` của bản đó
  xanh; job bị hủy vì GitHub không cấp được máy thì chưa kiểm gì.
- STEP đã được đọc lại bằng springrep và Open CASCADE, chưa bằng phần mềm nào khác.
- Bản vẽ DXF đã đọc thử bằng thư viện mã nguồn mở `ezdxf`. Chưa ai nạp nó vào phần mềm của một máy cắt thật.
- Hai cửa sổ, hoặc bạn và một agent, cùng mở một dự án thì thấy thay đổi của nhau. Khi cả hai cùng sửa, trang
  giữ bản đang sửa và để bạn so sánh, nhân bản hay chọn; ứng dụng không tự trộn hai bản.
- Mã SHA-256 cho biết tệp có bị đổi hay không, không cho biết ai gửi.

Việc để sau nằm ở [`docs/backlog.md`](docs/backlog.md).

Giấy phép như springrep: MIT hoặc Apache-2.0.
