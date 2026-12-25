# morph-cycle-lab/v1

Đề xuất định dạng chung giữa Mạch Lab và CAD3D cho việc **thử cơ cấu lật**. Dữ liệu thử, ngoài production: `production`
luôn là `false`, tệp ghi khác đi thì trình đọc từ chối. Không thay `hsa.segment-trace` v1 và không đi vào hồ sơ xuất.

| Tệp | Nội dung |
| --- | --- |
| `schema.json` | JSON Schema 2020-12, đóng: không nhận trường lạ |
| `8-0-8-6-1-9.json` | Trace thật do Mạch Lab xuất từ mô phỏng firmware, cắt mỗi nửa vòng thành 6 bước. `observed` đều là `null`: chưa ai quan sát thanh nào |

Mỗi phiên (`sessions`) có:

| Trường | Nghĩa |
| --- | --- |
| `digits`, `masks` | Dãy mẫu. Từ hai mẫu trở lên, vì mẫu đầu không có đường đi tới |
| `positions` | Thứ tự vị trí: `a` tới `g`, bit thấp nhất trước. Mọi danh sách bảy góc theo thứ tự này |
| `direction` | Chiều lật. `thereAndBack`: tắt thì từ 0° lên 180°, sáng thì từ 180° về 0°. `onward`: luôn quay tiếp một chiều, 0°, 180°, 360° |
| `steps` | Số bước của một nửa vòng |
| `states` | Với từng mẫu từ mẫu 2: `steps + 1` trạng thái, bước 0 là lúc nghỉ trước đó, bước cuối là lúc nghỉ sau đó |
| `trace` | SHA-256 của đúng tệp trace gốc mà mặt nạ lấy từ đó, hoặc `null` |

Góc tính bằng độ, chiều thuận bàn tay phải quanh +x với thanh nằm và +y với thanh đứng. 0° là mặt sáng ra ngoài, 180° là mặt tối.

**Mong muốn và quan sát là hai trường khác nhau.** `wantedDegrees` là góc được yêu cầu, suy từ mặt nạ. `observed` là `null` cho tới khi có
nguồn đo độc lập, và khi có thì phải kèm sai số, dụng cụ, chi tiết được đo và thời điểm. `source.kind` chỉ nhận `angleSensor`, `camera` và
`measuredByHand`. Không có từ nào cho lệnh, chân ra, mặt nạ, bộ đếm bước hay mô phỏng: những thứ đó chỉ biết thanh *được bảo* đi đâu.

Trình đọc trả lời bốn cách cho mỗi nửa vòng được yêu cầu: thấy tới nơi, thấy ở chỗ khác, đo quá thô nên không biết, không ai quan sát.
Chỉ cách đầu tiên là tới nơi.

Điều schema không nói được, trình đọc tự kiểm: `digits` dài bằng `masks`; đủ số trạng thái và đúng thứ tự; bước đầu và bước cuối khớp mặt nạ;
góc giữa đường không đi lùi; thanh không đổi mặt thì không được yêu cầu quay.
