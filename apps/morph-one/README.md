# MORPH ONE

Một chữ số bảy đoạn bằng cơ khí, dựng thành **khối thật** bằng springrep: bảy thanh `a` tới `g` và một
khung. Mỗi thanh có một mặt sáng, một mặt tối, và lật nửa vòng quanh trục dọc của nó theo đúng một bit nhận
được. Đây là thư viện; mở nó bằng trang **MORPH ONE** của [Plate Studio](../plate-studio/README.md) hoặc
cho agent dùng qua [`cad3d-mcp`](../cad3d-mcp/README.md).

![Dừng ở 90° khi đi từ 7 sang 8: thanh d, e, f, g đang lật](../cad3d-mcp/fixtures/anh/6-morph-one-lat-90.png)

## Không nói gì

Đây là **kiểm chứng logic bảy đoạn và hoạt hình chuyển động theo lệnh**. Không có động cơ, nam châm, trục, ổ
đỡ, dây hay lực nào trong mô hình; không có thời gian lật; không cam kết chế tạo được. Mọi kích thước có sẵn
là số minh họa. Danh sách đầy đủ nằm ở `notChecked` trong mọi kết quả.

## Hình và quy ước

Đơn vị mm. Gốc ở tâm thanh `g`; x sang phải, y lên trên chữ số, z về phía người đọc.

| ID | Bit | Chân | Chỗ | Trục |
|---|---|---|---|---|
| `a` | 0 | PD2 | trên cùng | ngang |
| `b` | 1 | PD3 | phải trên | đứng |
| `c` | 2 | PD4 | phải dưới | đứng |
| `d` | 3 | PD5 | đáy | ngang |
| `e` | 4 | PD6 | trái dưới | đứng |
| `f` | 5 | PD7 | trái trên | đứng |
| `g` | 6 | PB0 | giữa | ngang |
| `tray` | | | khung | |

Bit 1 là mặt sáng ra ngoài, góc 0°. Bit 0 là mặt tối, góc 180°. Thanh tắt thì lật tới, thanh sáng lại thì lật
ngược về theo đường cũ; thanh có bit không đổi thì đứng yên.

**Mặt nạ là thứ duy nhất lái các thanh.** Chữ số đã gửi chỉ dùng để ghi chữ và để so: nếu mặt nạ khác hình
quen thuộc của chữ số thì có cảnh báo, và hình vẫn đúng mặt nạ quan sát được.

## Kiểm va chạm thế nào

1. **Thử từng góc.** Mười cặp thanh kề nhau, mỗi cặp bốn cách lật (cả hai cùng chiều, cả hai ngược chiều, chỉ
   một trong hai), và bảy thanh trong khung: 47 lượt lật, mỗi lượt 37 góc cách nhau **5°**, tổng 1739 tư thế.
   Ở mỗi tư thế kernel đo khe hở và phần thể tích chiếm chung. Mười một cặp còn lại đứng xa nhau hơn mọi
   ngưỡng nên không thử; kết quả ghi rõ số cặp bỏ qua và chúng cách nhau bao nhiêu.
2. **Thử từng góc chưa chứng minh toàn hành trình.** Hai thanh vẫn có thể chạm nhau giữa hai góc đã thử.
   Kết quả nào cũng ghi câu này, kèm bước 5°.
3. **Vùng quét.** Vì vậy kernel dựng thêm khối chứa cả nửa vòng lật của từng thanh. Khi các vùng quét tách rời
   nhau thì các góc ở giữa cũng không vướng, với hình danh nghĩa. Vùng quét chạm nhau thì chưa kết luận gì.
   Khe giữa hai vùng quét được đo trên **mặt cắt qua trục** của chúng: hai trục nằm cùng một mặt phẳng, mỗi vùng
   quét là khối lồi đối xứng qua mặt đó, nên khe nhỏ nhất nằm ngay trên mặt đó. Test so cách này với phép đo thẳng
   giữa hai khối.

Khi có va chạm, kết quả gộp cả bốn cách lật: nặng nhất ở góc nào, đụng ở bao nhiêu trong 148 tư thế, và từ góc nào
tới góc nào.

Hai công thức tính tay giữ kết quả của kernel. Với `s` là nửa chiều dày, `w` là bề rộng thanh, hai thanh kề cùng
lật tới góc `t` thì bắt đầu chạm nhau khi khe **Cách góc** nhỏ hơn:

- `s·sin t`, nếu ở góc đó hai thanh quay cùng loại mặt lên;
- `m·tan(t/2)` với `m = min(s, (w/2)·tan t)`, nếu quay hai loại mặt khác nhau lên.

Cùng chiều hay ngược chiều cho ra trường hợp nào thì tùy góc của chữ số, nên test thử cả hai ở mọi góc.

**Ca va chạm cố ý.** Để hai mũi thanh cách góc 2 mm: ở 90°, `s = 3` lớn hơn 2 nên hai mũi ăn vào nhau. Tám góc
của chữ số đều báo, mỗi góc 2/3 mm³, đúng bằng số tính tay. Nới lên 3,6 mm thì khe nhỏ nhất là 0,85 mm và hết
vướng. Test ở [`tests/motion.rs`](tests/motion.rs); trang và cầu MCP có cùng ca này.

![Khe 2 mm: ba góc cùng vướng khi đi từ 7 sang 8](../cad3d-mcp/fixtures/morph-one/va-cham-khe-2.png)

## Trace bảy đoạn

[`tests/contracts/segment-trace-v1`](tests/contracts/segment-trace-v1/README.md) giữ hợp đồng, schema, bốn tệp thử
và 45 tệp phải bị từ chối. Mạch Lab là bên duy nhất xuất trace thật. `hsa.light-trace/v1` của LightDock không đổi.

Engine của Mạch Lab lái được cả bảy chân của hợp đồng, nên không cần đổi chân hay đề xuất hợp đồng mới.

## Dùng thử

Từ thư mục `apps`. Linux, macOS:

```bash
cargo run --release --locked -p plate-studio
```

Windows, trong PowerShell:

```powershell
cargo run --release --locked -p plate-studio
```

Bấm **MORPH ONE** ở đầu trang, **Nạp tệp trace…** rồi chọn
`cad3d-mcp/fixtures/morph-one/segment-len.json` (trace thật của Mạch Lab, 0 tới 9 rồi 0). Kéo **Góc lật** để dừng ở
bất kỳ góc nào, bật **Vùng quét** để xem khối chứa cả nửa vòng. Gõ `2` vào **Cách góc** để thấy va chạm.

Với agent đã nối `cad3d`: "Tạo một chữ số MORPH ONE, nạp trace này, cho tôi xem mẫu 9 khi lật tới 90°."

### Trình chiếu

Nút **Trình chiếu** ở góc trên bên phải, hoặc thêm `&show=1` vào địa chỉ của trang. Khối nằm bên trái, bên phải là số
đã gửi, mặt nạ quan sát, bảy chân với mức và mặt **cần hiện** của từng thanh, góc đang lật và điều kernel thấy ở góc đó.

| Phím | Việc |
|---|---|
| Cách | Phát, dừng |
| ← → | Mẫu trước, mẫu sau |
| Home, End | Mẫu đầu, mẫu cuối |
| ↑ ↓ | Góc lật, mỗi lần 5° |
| 1, 2 | Nhìn từ trên để kiểm tra, nhìn chếch 3/4 để trình diễn |
| N | Nền tối, nền sáng |
| Esc | Thoát, góc nhìn trở về như trước khi trình chiếu |

![Trình chiếu, thanh b lật tới 90° khi đi từ 8 sang 6](../cad3d-mcp/fixtures/morph-one/trinh-chieu-chech.png)

Đổi mẫu hay đổi trace không đổi góc nhìn. Máy đặt giảm chuyển động thì thanh lật ngay, không có đoạn chuyển.

### So khe góc

**So khe 2, 3,5 và 3,6 mm…** trong cột kết quả đặt ba khe cạnh nhau, mỗi dòng là khối kernel dựng và lật thật:

| Khe góc | Đứng yên, 0° | Quét từng 5° | Bao quét cả hành trình | Ngưỡng 0,5 mm |
|---|---|---|---|---|
| 2 mm | hở 2,83 mm | giao 0,67 mm³ ở 90° | chạm nhau | chưa đạt |
| 3,5 mm | hở 4,95 mm | hở 0,71 mm ở 90° | tách rời | đạt |
| 3,6 mm | hở 5,09 mm | hở 0,85 mm ở 90° | tách rời | đạt |

Đứng yên mà hở chỉ là một tư thế. Quét từng 5° tìm chỗ đụng ở các góc đã thử, chưa chứng minh các góc ở giữa. Chỉ khi
hai bao quét tách rời thì mới không góc nào chạm, với hình danh nghĩa. Bảng không chọn khe thay bạn và không tính dung
sai, độ rơ hay cơ cấu lật.

## Mốc và STEP tham khảo

**Lưu mốc** giữ lại số liệu dưới tên R1, R2…; mốc đã lưu không đổi nữa. **Mốc** mở lại, so hai mốc hay so mốc với bản
nháp. Hai người cùng sửa thì bản đến sau được hỏi, không ghi đè.

**Xuất STEP…** xuất một mốc ở đúng tư thế đang xem: một mẫu của trace, đứng yên hay dừng giữa đường lật.

![Hộp xuất: từng thanh cần hiện mặt nào, và ở 60° mặt nào đang quay ra](../cad3d-mcp/fixtures/morph-one/xuat-step.png)

Gói ZIP gồm:

| Tệp | Có gì |
|---|---|
| `…_bar.step` | Một thanh, nằm quanh gốc, mặt sáng lên trên. Bảy thanh giống hệt nhau |
| `…_tray.step` | Khung |
| `…_assembly.step` | Khung và bảy thanh ở tư thế đó, có tên, góc và màu mặt đang hiện |
| `manifest.json` | Đơn vị, hệ trục, mặt nạ, chữ số đã gửi, mã trace; từng thanh có ID, bit, chân, góc, mặt đang hiện, gốc, ma trận xoay; loại kiểm tra và SHA-256 từng tệp |
| `project.json`, `review.json` | Số liệu của mốc và kết quả soát |

Manifest ghi riêng bốn loại kiểm tra, vì mỗi loại nói một điều khác nhau: tư thế trong tệp, lật thử từng 5°, bao quét cả
vòng, và đọc lại tệp STEP. Soát của mốc chưa đạt, hay hai khối chiếm chung chỗ ở tư thế đã chọn, thì không có gói.

Gói mang nhãn **Mô hình hình học tham khảo**: khối danh nghĩa ở một tư thế. Chưa có trục, ổ đỡ hay cơ cấu lật, và gói
không phải kết luận in được, lắp được hay đủ bền.

Kiểm một gói còn nguyên, rồi đọc các tệp STEP bằng Open CASCADE:

```bash
cargo run --release --locked -p plate-studio -- verify MORPH-ONE_R1_mask127.zip
```

Gói không chứa trace. Nếu tư thế lấy từ một mẫu của trace thì chữ số, số mẫu và nguồn trong manifest chỉ là lời của gói,
cho tới khi thêm tệp trace vào cuối lệnh:

```bash
cargo run --release --locked -p plate-studio -- verify cad3d-mcp/fixtures/morph-one/goi-R1_mask127-63_60deg.zip cad3d-mcp/fixtures/morph-one/segment-tu-nhap.json
```

```bash
occ/bin/python -I cad3d-mcp/scenario/step_check.py MORPH-ONE_R1_mask127.zip bao-cao-step.json
```

Gói mẫu, mẫu 2 của trace Mạch Lab dừng ở 60°, cùng kết quả đọc của Open CASCADE:
[`goi-R1_mask127-63_60deg.zip`](../cad3d-mcp/fixtures/morph-one/goi-R1_mask127-63_60deg.zip),
[`bao-cao-step.json`](../cad3d-mcp/fixtures/morph-one/bao-cao-step.json).

Dự án chữ số đã có mốc thì bản ứng dụng cũ hơn không mở được. Dự án cũ mở bằng bản này thì được, và giữ nguyên số liệu.

## Kiểm thử

```bash
cargo test --locked -p morph-one
```

Trang, trong Chromium, đọc từng thanh bằng điểm ảnh:

```bash
node --test plate-studio/e2e/digit.test.mjs plate-studio/e2e/present.test.mjs
```

Hai máy chủ MCP thật, cách chuẩn bị giống ca LightDock trong README của
[`cad3d-mcp`](../cad3d-mcp/README.md#kiểm-thử):

```bash
node cad3d-mcp/scenario/morph.mjs /duong/dan/labwired-core/apps/machlab/mcp/server.mjs morph-out
```

```powershell
node cad3d-mcp\scenario\morph.mjs C:\duong\dan\labwired-core\apps\machlab\mcp\server.mjs morph-out
```

Số mong đợi là công thức viết trong test, không lấy từ phần mềm khác.

Đo ngày 23/12/2026 trên Intel Xeon 2,10 GHz, 4 luồng, Linux, bản release. Soát trọn chữ số có sẵn: 0,38 s; ca va
chạm khe 2 mm: 0,58 s. Với 84 chữ số ngẫu nhiên trong khoảng số cho phép, hai phần năm con số nằm ngay ở đầu khoảng:
p50 0,62 s, p95 2,0 s, lâu nhất 3,2 s. Soát một góc đang dừng p50 18 ms.

Giấy phép: MIT hoặc Apache-2.0.
