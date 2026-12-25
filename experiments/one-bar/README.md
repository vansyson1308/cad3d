# Thử một thanh có trục

Thí nghiệm tùy chọn, **mặc định tắt**: không ứng dụng nào trong `apps` gọi tới, dựng hay đóng gói thư mục này. Nó dùng khối của
[`morph-one`](../../apps/morph-one) nhưng không sửa gì ở đó, không đọc và không ghi kho dự án. Bỏ thí nghiệm là xóa hai chỗ:

```bash
git rm -r experiments/one-bar .github/workflows/one-bar.yml
```

Câu hỏi của nó: nếu **một** thanh của chữ số có trục dọc và hai gối đỡ thì trên khối danh nghĩa có gì chạm nhau không, khi lật và khi tháo?
Chưa nghĩ tới bảy thanh. Chưa chọn động cơ, cam, cơ cấu hồi, vật liệu hay dung sai.

**Mọi kích thước là minh họa. Chưa có chi tiết nào được đo và chưa có gì quay thật.**

## Chạy

```bash
cd experiments/one-bar && cargo run --release -- try /tmp/thu-mot-thanh
```

Thư mục phải là thư mục mới. Trong đó có `bao-cao.md` (kết quả, bảng kích thước, bảng điều chưa biết, điều kiện để gọi là cơ cấu),
`cat-doc-truc.png`, `cat-ngang-goi.png`, `toan-canh.png`, `mot-thanh.step`, `so-lieu.json` và `ket-qua.json`. Mã thoát 0 là các khối danh nghĩa không va
nhau, 1 là có cặp chưa đạt, 2 là không xét được.

Đổi số liệu: lấy mẫu bằng `cargo run --release -- start > so-lieu.json`, sửa, rồi đưa tệp đó làm tham số thứ hai của `try`. `segment` chọn thanh `a` tới `g`.

## Đo thật và minh họa

Số trong `digit` và `mount` là số để vẽ, luôn được coi là minh họa. Số đo thật nằm riêng trong `measured`, theo tên kích thước, và phải có sai số, dụng cụ,
chi tiết và ngày đo:

```json
"measured": { "mount.shaft": { "valueMm": 0, "spreadMm": 0, "with": "", "part": "", "on": "" } }
```

Số đo đứng cạnh số vẽ trong báo cáo chứ không thay nó. Báo cáo nói số vẽ có nằm trong sai số đo không.

## Xét thế nào

- **Khối:** thanh liền trục; mỗi đầu có gối dưới đứng trên đáy khung và một nắp gối, mỗi bên nửa lỗ. Khe theo bán kính là tham số.
- **Ý định trước, đo sau.** Trục và lỗ gối được phép chạm. Gối tựa trên đáy, nắp tựa trên gối thì phải chạm. Mọi cặp khác không được chạm, kể cả khi chỉ
  chạm mà không ăn vào nhau.
- **Lật, không bỏ góc nào.** Trước hết lấy khối tròn xoay ôm thanh ở mọi góc. Hai khối như vậy rời nhau thì không góc nào chạm. Nếu chúng quá gần, chương
  trình đi theo cả nửa vòng: khe đo được ở một góc cho biết còn trống thêm bao nhiêu độ nữa, rồi đo lại ở đó
  ([`turn.rs`](src/turn.rs)). Không kết luận được thì ghi là chưa chứng minh được, không ghi là đạt.
- **Hàng xóm:** hai hoặc bốn thanh ở cùng góc, mỗi thanh cũng có trục và gối như vậy, đứng ở góc bất kỳ.
- **Tháo:** nắp gối nhấc thẳng lên, rồi thanh nhấc thẳng lên. Xét toàn bộ chỗ mà từng khối quét qua.
- **Rơ gối:** trừ khỏi khe phần mà thanh có thể lệch do khe trục trong gối, tính tay trong [`spec.rs`](src/spec.rs).

Với số minh họa ban đầu, chỗ chật nhất không phải là vùng quét mà là **góc chữ số**: khe 3,6 mm từ mũi thanh tới góc phải chứa khe đầu, gối và nửa bề ngang gối
của thanh bên, nên trục trong hình chỉ có đường kính 1,2 mm.

## Soát bằng kernel khác

[`check.py`](check.py) mở `mot-thanh.step` bằng Open CASCADE, dựng lại thanh, khung và thanh lân cận từ số liệu, rồi tự quay và tự tìm chỗ chạm:

```bash
python3 -m venv occ && occ/bin/pip install cadquery-ocp==8.0.1.1.0
```

```bash
occ/bin/python -I experiments/one-bar/check.py /tmp/thu-mot-thanh
```

## Từ logic sang cơ khí

Một bit đổi là một yêu cầu, không phải một thanh đã quay. `ket-qua.json` để `turn.observedDegrees` là `null` và `mayBeCalledMechanism` là `false` cho tới khi:

1. khối danh nghĩa không va nhau trong cả nửa vòng và khi tháo;
2. mọi kích thước đã đo trên chi tiết thật, và bản vẽ nằm trong sai số đo;
3. khe quay, chặn dọc trục và dung sai đã thử trên chi tiết thật;
4. đã chọn dẫn động và cơ cấu hồi, đã đo mô-men cần và mô-men có;
5. có cữ dừng ở 0° và 180° với sai số đã đo;
6. một nguồn đo độc lập thấy thanh tới đúng góc ở mọi lần lật được yêu cầu.

Điều 3, 4 và 5 chưa có chỗ ghi trong thí nghiệm này, nên hiện không số liệu nào làm `mayBeCalledMechanism` thành `true` được. Đó là chủ ý.

Điều 6 dùng [`morph-cycle-lab/v1`](fixtures/morph-cycle-lab/README.md), nơi góc mong muốn và góc quan sát là hai trường khác nhau. Lấy tệp mong muốn từ một trace:

```bash
cargo run --release -- wanted ../../apps/cad3d-mcp/fixtures/morph-one/segment-tu-nhap.json 6 > cycle.json
```

## Giới hạn

- Khối danh nghĩa, quay quanh một trục đứng yên. Rơ gối chỉ tính khi nắp gối giữ được trục.
- Chưa có gì chặn thanh trượt dọc trục, chưa có cách giữ nắp, chưa có chỗ cho dây và đèn.
- Khi vùng quét của hai thanh chạm nhau, chỉ xét bốn cách lật: cùng chiều, ngược chiều, từng thanh một.
- Không xét lực, độ bền, nhiệt hay khả năng chế tạo.
