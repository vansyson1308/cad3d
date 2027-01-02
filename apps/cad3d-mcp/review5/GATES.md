# Ca nào thay ca nào, và vì sao

Quy ước của vòng 05: thay một ca thì phải có mã cũ, lý do, mã mới, ca âm, ai duyệt và phạm vi. Bảng này chỉ **nêu**; cột "Duyệt" để trống nghĩa là chưa ai duyệt, và khi đó
ca cũ vẫn giữ trạng thái cũ của nó.

## Thay hoặc tách ca cũ

| Mã cũ | Lý do | Mã mới | Ca âm giữ cho mã mới không đạt rỗng | Phạm vi | Duyệt |
|---|---|---|---|---|---|
| v2 A03 (so từng byte với máy chủ gốc) | Lớp che của A cố ý đổi câu trả lời gửi tới AI, nên so byte thô ở đó luôn hỏng. So byte vẫn đúng ở lớp gốc | A03-native **và** A03-agent, phải đạt cả hai | `review4/tests/oracle.test.mjs`: bỏ một thay đổi, đổi thừa một trường, bỏ cả object đều bị bắt | Bốn plugin và tiện ích. Không áp cho `stdio`, `codex`, `v2` | |
| v2 A04 (như A03, cho lời từ chối) | Như trên | A04-native **và** A04-agent | Như trên, thêm lỗi hệ điều hành có đường dẫn | Như trên | |
| v2 A01, A02, A05–A10 | Bộ v2 chạy không qua lớp giữa, các ca này cần tham số riêng | Cùng mã ở từng cột host của v4 | Như v2 | Như trên | |
| v4 KNOWN-LIMITS mục 2 (hủy sớm) | Đó là một lời ghi nhận, không phải ca có thể đạt hay hỏng | K01–K15 | Chạy trên `de5f00f5` phải ra `KNOWN_FAULT` với đúng mã `CANCEL_LOST`, không bao giờ `PASS` | Mọi cột của v5 | |
| v4 W01–W04 (trang phát lại ánh sáng) | Vẫn giữ và vẫn đạt. Nhưng dấu vết dùng ở đó **viết tay**, nên không chứng minh gì về firmware | Không thay. E01–E12 đứng cạnh | E11: dấu vết viết tay không bao giờ được nhận là của firmware | Mọi cột có Mạch Lab | |

Không ca nào của v2, v3, v4 bị bỏ hay sửa tại chỗ. Ca A03 và A04 của v2 vẫn là `NOT_RUN` trong bảng v2, không được đổi thành `PASS` vì ca mới đạt.

## 408 và 411

`review4/profiles.json` quy định 408 ca bắt buộc cho tám cột: 63 + 61 + 62 + 50 + 46 + 46 + 4 + 76.

`X08` (bản trước có plugin mà chưa có mã phiên) **không** nằm trong 408, vì lúc viết bảng chưa có bản trước nào như vậy. Khi lượt chạy được đưa một bản như thế qua `--old-package`,
`review4/review.mjs` tự đòi thêm `X08`:

| Cột | Theo bảng | Ca thêm | Lượt chạy tự ghi |
|---|---|---|---|
| `claude-plugin` | 63 | X08 | 64 |
| `antigravity` | 61 | X08 | 62 |
| `codex-plugin` | 62 | X08 | 63 |
| Năm cột còn lại | 222 | | 222 |
| Cộng | **408** | 3 | 411 |

Hai con số cùng đúng và nói hai chuyện. `gather.mjs` luôn chấm theo 408, ghi ba ca kia riêng ở `extra` và không cộng vào. Đây là số phép kiểm trên các cột, không phải số
tính năng và không phải số người dùng.

## Ba chặn trong bài tổng kiểm của A ở CONNECT-04

| Mã của A | Trạng thái | Cần gì để đổi |
|---|---|---|
| `chu-ky` | **SIGNING_BLOCKED** | Chữ ký thật trên chính tệp giao, rồi kiểm lại đúng những byte đã ký bằng `pin.mjs check --exe` |
| `b-ma-bam` | **BLOCKED** ở lượt đó: máy chạy không có ZIP v2 của B | Đưa đúng ZIP có SHA-256 `9b8501387970ffe979d65f87517d6b0dfb30dedcd0de532c8dc83443f070d11b`. Không có thì hợp đồng v2 chỉ là bằng chứng lịch sử |
| `b-tien-ich-a01-a10` | **Không áp dụng** cho lớp che; không phải PASS | Duyệt hai dòng A03, A04 ở bảng trên |
