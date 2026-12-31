# Giới hạn sau khi sửa lỗi hủy

Bản CAD được nói tới: `434e8225242078968154bdcf076fdc466168b58c`. Giới hạn của `de5f00f5` ở [`../review4/KNOWN-LIMITS.md`](../review4/KNOWN-LIMITS.md) được giữ nguyên làm lịch sử;
bản sửa chỉ khép mục 2 của tệp đó. Mục 1, 3 và 4 vẫn đúng như cũ.

Đo ở vòng này cho thấy mục 2 cũ nói còn nhẹ. Ở `de5f00f5`, việc đã hủy không chỉ để lại bản nháp: nó vẫn chiếm hàng đợi dựng khối. Khi một client hủy liên tục, client khác có lúc bị từ chối
với mã `busy` (K10). Bản sửa dừng cả việc đang chờ lẫn việc đang tính, nên hàng đợi trống lại ngay.

## 1. Im lặng sau khi hủy không có nghĩa là chưa ghi

Theo giao thức MCP, lời gọi đã hủy không có câu trả lời. Lệnh hủy tới **trước** lúc chốt ghi thì không gì được tạo. Tới **sau** thì bản nháp ở lại, và client cũng chỉ thấy im lặng. Khoảng đó
rất ngắn, từ lúc tệp nhận tên tới lúc câu trả lời đi ra, nhưng nó có thật và không thể bỏ: xóa một bản nháp đã ghi là xóa một kết quả hợp lệ.

- Sau khi hủy một lệnh ghi: gọi `cad_list_projects`, hoặc `cad_open` với `brief: true` để xem `version` và `contentHash`, rồi mới gọi lại.
- `cad3d-mcp` ghi một dòng ở stderr nếu lệnh hủy tới khi lời gọi **còn ở trong nó**. Đó là để dò lỗi, trợ lý AI không đọc được.
- Lệnh hủy tới khi câu trả lời **đã rời** `cad3d-mcp` thì không có dòng nào: giao thức bảo máy chủ bỏ qua mã nó không còn biết. Một lớp đứng giữa nhận lệnh hủy trong lúc câu trả lời đang trên
  đường thì bỏ câu trả lời đó, nên client thấy im lặng, bản nháp có đủ, và stderr cũng im. Đo được ở đường MCPB: 7 bản nháp ở lại trong im lặng, 5 có lời nhắn, 2 không; cả 2 tệp đó đã ghi
  trước khi lệnh hủy được gửi.

Vì vậy **đừng chấm hỏng một bản nháp chỉ vì không có lời nhắn**. Hỏng là khi không có lời nhắn **và** tệp được ghi sau khi lệnh hủy được gửi. `order.mjs` chấm theo đúng thứ tự đó.

## 2. Client tắt không phải là hủy

Client đóng đầu vào: `cad3d-mcp` làm nốt lời gọi đang chạy, tối đa 5 giây, nên bản nháp thường có trọn vẹn. Client bị giết: có trọn vẹn một bản nháp hoặc không có. Không bao giờ có bản nháp dở dang
(K08, K09).

## 3. Những việc lệnh hủy không dừng

- Lượt quét `cad_motion_scan` đã chạy nền. Nó không ghi bản nháp nào và có `cancel` riêng.
- Phần tính của một lời gọi **chỉ đọc**, khi lệnh hủy vượt lên trước nó. Không ghi gì, chỉ tốn máy thêm một lượt tính.
- Hai lời gọi của một client tự đặt cùng một tên việc thì bị rút cùng nhau. `cad3d-mcp` không bao giờ đặt trùng.

## 4. Lớp giữa của A

Hai điều đọc thấy trong mã ở commit `f341869f`, đã báo A, không sửa ở đây. A trả lời là đã sửa cả hai ở nhánh 05 của mình; mã đó chưa tới tay B nên chưa kiểm:

- Lệnh hủy tới đúng lúc máy chủ bên trong đang được **mở lại** thì mất: `#running` chỉ được đặt sau khi `open()` xong.
- `close()` giết tiến trình con sau 3 giây, còn `cad3d-mcp` có thể cần tới 5 giây để làm nốt. Kết quả vẫn theo mục 2: trọn vẹn hoặc không có.

## 5. `lab_verify_trace` nói `ok: true` chưa đủ

Khi mã băm bộ máy hay mã băm bo mạch trong dấu vết khác một bit mà đầu ra vẫn khớp, Mạch Lab trả `ok: true` kèm `status: "other-engine"`. Muốn nói "đúng bộ máy này, đúng bo mạch này" thì phải thấy
`status: "match"`. E07 kiểm đúng điều đó.

## 6. Đọc đèn từ điểm ảnh không nói hết về vỏ

E12 đọc đèn trên trang bằng điểm ảnh và số đo của vỏ. Với đèn **sáng**, vỏ 80 mm và vỏ 70 mm cho hai chỗ khác nhau và bị phân biệt. Với đèn **tắt**, đèn xám nằm trong nắp xám, nên điểm ảnh không nói được
đang là vỏ nào. Vì vậy ca âm "vỏ cũ" chỉ được hỏi ở mẫu đèn sáng. Ở câu trả lời của công cụ thì luôn có `contentHash` để biết (E10).

## 7. Chưa đo

| Việc | Trạng thái |
|---|---|
| Mọi ca K và E trên Windows | NOT_RUN: nhánh 05 chưa được đẩy lên nên chưa có máy Windows nào chạy nó |
| Trong ứng dụng AI thật đã đăng nhập | NOT_RUN |
| macOS | Không thuộc phạm vi |

## 8. Ca N8

Vẫn **HISTORICAL / NOT_RETESTED**, như bản 4 đã ghi. Vòng này không sửa lỗi cơ khí. Kiểm tra khe hở và chuyển động không tự chứng minh đủ liên kết truyền lực.
