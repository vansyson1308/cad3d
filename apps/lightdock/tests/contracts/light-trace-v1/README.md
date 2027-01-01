# light-trace/v1

Hợp đồng tệp giữa Mạch Lab, bên duy nhất xuất trace thật, và LightDock, bên đọc. Một tệp JSON
UTF-8, tối đa 64 KiB, ghi lại PB5 đã bật hay tắt ở từng mẫu ánh sáng của một lần mô phỏng.

| Tệp | Nội dung |
| --- | --- |
| `schema.json` | JSON Schema 2020-12, đóng: không nhận trường lạ |
| `golden-40-60.json` | Ngưỡng 40/60, 11 mẫu, PB5 đổi 2 lần |
| `golden-50-50.json` | Cùng chuỗi mẫu, ngưỡng 50/50, PB5 đổi 10 lần |
| `golden-hold.json` | Chuỗi 80, 51, 20, 51, 80 ở 40/60 cho 0, 0, 1, 1, 0 |
| `rejected.json` | Các tệp phải bị từ chối, kèm mã lỗi của LightDock |

Ba tệp golden là **dữ liệu thử viết tay**, không do firmware tạo ra. Mã SHA-256 trong đó là chữ lặp
để giữ chỗ. Trace thật có `source` là `labwired-wasm` và ba mã SHA-256 của tệp thật. Hai trace thật từ
Mạch Lab nằm ở [`cad3d-mcp/fixtures/lightdock/mach-lab`](../../../../cad3d-mcp/fixtures/lightdock/mach-lab).

Quy ước:

- Mẫu đầu tiên là mẫu **1**. Trước đó đầu ra là `initial`, luôn bằng 0. Lần đổi được đếm từ đó.
- Tối thì bật, sáng thì tắt: bật khi mẫu < `onBelow`, tắt khi mẫu ≥ `offAtOrAbove`, ở giữa thì giữ.
- LightDock phát lại đúng `outputs` trong tệp. Nó có so với hai ngưỡng và nói chỗ khác, nhưng không
  bao giờ thay `outputs` bằng số tự tính.
- `timebase` là số thứ tự mẫu. Nhịp phát trên trang chỉ để nhìn, không phải thời gian thật.
- `samples` ở trên thang quy ước 0..100, không phải số đọc của bộ ADC. ADC của chip cho 0..1023;
  Mạch Lab chịu trách nhiệm đổi thang, LightDock không đổi ngược lại. Theo tài liệu của Mạch Lab, mức m
  được đưa vào chân thành m × 50 mV và ADC đọc floor(m × 10,24), tối đa 1023: mức 40 là mã 409, mức 100 là
  1023 chứ không phải 1024. Firmware so mã ADC, nên thang quy ước lệch với mã thật ở chỗ làm tròn xuống.
- Hai trace chỉ được so với nhau khi có cùng `samples`.
- Mã SHA-256 để đối chiếu tệp nào đi với tệp nào. Nó không tự chứng minh trace từ đâu ra.

Hai điều schema không nói được, trình đọc phải tự kiểm: `onBelow` ≤ `offAtOrAbove`, và `samples`
dài bằng `outputs`. Số nguyên phải viết không có phần thập phân: `80.0` bị từ chối.
