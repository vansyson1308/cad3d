# Thiết kế tự do có tham số

Dựng chi tiết và cụm tĩnh từ một **mô hình khai báo**, `hsa.parametric-model/v1`: tham số có đơn vị, biên dạng kín, vài phép
dựng, và chỗ đặt từng chi tiết. Hình do kernel springrep dựng và đo. Đây là thư viện; mở nó bằng trang **Thiết kế tự do** của
[Plate Studio](../plate-studio/README.md) hoặc cho trợ lý AI dùng qua [`cad3d-mcp`](../cad3d-mcp/README.md).

## Không nói gì

Kết quả chỉ là **hình học danh nghĩa** của từng khối và của cụm ở đúng một vị trí. Không kiểm độ bền, vật liệu, dung sai, kiểu
lắp, khả năng gia công, mối ghép hay chuyển động. “Không giao thoa” chỉ nghĩa là hai khối danh nghĩa không chiếm chung thể
tích. Khối lượng chỉ có khi người dùng khai khối lượng riêng.

## Một mô hình gồm gì

| Phần | Là gì |
|---|---|
| `parameters` | Số có tên và loại: `length` (mm), `angle` (độ), `count` (số nguyên), `number`. Có thể kèm `min`, `max` |
| `parts` | Chi tiết gốc, mỗi chi tiết một hệ trục riêng: `profiles`, `features`, và `body` là phép dựng cho ra chi tiết |
| `occurrences` | Từng lần đặt một chi tiết vào cụm: `place` là các bước quay, dịch theo thứ tự; `pattern` lặp quanh một trục |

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
lời thật, mã lỗi, giới hạn: [`docs/round8-contract.json`](../../docs/round8-contract.json).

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

`plate-studio verify GÓI.zip --json` dựng lại cả mô hình rồi so từng tệp. Đọc bằng một kernel khác thì dùng
[`assembly_check.py`](../cad3d-mcp/scenario/assembly_check.py).

## Giới hạn

100 tham số, 24 chi tiết gốc, 128 khối trong cụm, mỗi mẫu lặp 128 bản, mỗi biên dạng 64 vòng, mỗi vòng 256 đoạn, tọa độ
trong ±1000 mm, mô hình viết ra không quá 256 KiB. Dựng một mô hình được 50 giây; quá thì dừng với mã `too_costly`. Danh sách đủ
nằm trong `limits` của `cad_capabilities`.

## Kiểm thử

Từ thư mục `apps`:

```bash
cargo test --release --locked -p parametric
```

Giá trị mong đợi trong test là công thức tính tay. Cụm giá đỡ trong [`tests/fixtures`](tests/fixtures) là dữ liệu thử; chương trình
không biết tới nó.
