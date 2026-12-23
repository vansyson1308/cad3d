# Việc để sau

Chưa làm mục nào dưới đây. Thứ tự do kết quả [thử với người dùng](thu-nghiem.md) quyết định.

## Hai hướng chờ bằng chứng

**So sánh hai bản STEP của tấm phẳng.** Khi công việc thường bắt đầu từ hai tệp có sẵn. Đọc hai tệp,
nhận ra tấm phẳng và các lỗ trụ xuyên, ghép lỗ gần nhau, báo lỗ nào dịch, thêm, mất hay đổi đường kính.
Tệp có hình khác tấm phẳng thì nói không hỗ trợ, không đoán.
Xong khi: mười cặp tệp thật được phép dùng cho kết quả đúng, và mọi tệp ngoài phạm vi bị từ chối có lý do.

**Nhập bảng biến thể.** Khi nhu cầu chính là làm nhiều tấm từ một bảng tính. Mỗi dòng một tấm, cột theo
tên trường. Báo lỗi theo dòng và cột, soát hết rồi mới tạo dự án, không tạo dở dang.
Xong khi: bảng 50 dòng có 5 dòng lỗi thì báo đúng 5 dòng và tạo đúng 45 dự án sau khi người dùng xác nhận.

## Nâng độ tin cậy của bộ hồ sơ

- Mở `fixtures/goi-mau` bằng ít nhất hai phần mềm khác ở xưởng, ghi lại phần mềm, kích thước đo được và
  ảnh. Hiện STEP chỉ được đọc lại bằng chính springrep.
- Dùng thử bằng tay trên máy Windows thật: mở, sửa, tắt ngang, xuất, đường dẫn có dấu tiếng Việt. Test tự
  động đã chạy trên Windows của GitHub Actions, nhưng không thay được việc này.
- In `review.svg` ra giấy A4 từ vài trình duyệt và máy in.
- Chạy test trình duyệt trên Firefox và Safari.
- Thêm thông tin người nhận nói còn thiếu để báo giá, sau khi có câu trả lời thật.

## Không làm trong sản phẩm này

Vẽ phác tự do, bộ giải ràng buộc tổng quát, nhận dạng STEP bất kỳ, AI sinh CAD, báo giá tiền, đường
chạy dao, tính bền, cộng tác đám mây.
