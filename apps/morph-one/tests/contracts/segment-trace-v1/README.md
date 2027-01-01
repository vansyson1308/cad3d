# segment-trace/v1

Hợp đồng tệp giữa Mạch Lab, bên duy nhất xuất trace thật, và MORPH ONE, bên đọc. Một tệp JSON UTF-8,
tối đa 64 KiB, ghi lại chữ số đã gửi cho firmware và bảy chân ra khi đó sáng hay tắt.

| Tệp | Nội dung |
| --- | --- |
| `schema.json` | JSON Schema 2020-12, đóng: không nhận trường lạ |
| `fixture-0-9-0.json` | Chữ số 0 tới 9 rồi 0, đủ mười hình |
| `fixture-0-9-0-reversed.json` | Cùng chuỗi, đi ngược |
| `fixture-two-eights.json` | Hai số 8 liên tiếp: hai mẫu, không thanh nào lật |
| `fixture-odd-mask.json` | Mẫu 2 gửi 7 mà mặt nạ là 39: hiện 39 và cảnh báo |
| `rejected.json` | Các tệp phải bị từ chối, kèm mã lỗi |

Bốn tệp fixture là **dữ liệu thử viết tay**, không do firmware tạo ra. Mã SHA-256 trong đó là chữ `a`,
`b`, `c` lặp 64 lần để giữ chỗ. Ba tệp đầu giống từng byte với tệp cùng nội dung bên Mạch Lab. Trace
thật có `source` là `labwired-wasm` và ba mã SHA-256 của engine, ELF và mô tả bo mạch.

Quy ước:

- Bit 0 là `a`, thanh trên cùng. Rồi `b` phải trên, `c` phải dưới, `d` đáy, `e` trái dưới, `f` trái
  trên. Bit 6 là `g`, thanh giữa. Bit bằng 1 là mặt sáng.
- `pins` nói chân nào lái thanh nào, theo thứ tự đó: PD2 tới PD7 rồi PB0. Chân lên cao là sáng.
- Mẫu đầu tiên là mẫu **1**. Trước nó không có gì, nên ở mẫu 1 không thanh nào đang lật.
- MORPH ONE hiện đúng `masks`. Nó so `masks` với hình quen thuộc của chữ số chỉ để cảnh báo, và không
  bao giờ thay mặt nạ bằng số tự suy ra từ `digits`.
- `timebase` là số thứ tự mẫu. Nhịp phát trên trang chỉ để nhìn, không phải thời gian thật.
- Mã SHA-256 để đối chiếu tệp nào đi với tệp nào. Nó không tự chứng minh trace từ đâu ra.

Điều schema không nói được, trình đọc phải tự kiểm: `digits` dài bằng `masks`. Số nguyên phải viết
không có phần thập phân: `63.0` bị từ chối.
