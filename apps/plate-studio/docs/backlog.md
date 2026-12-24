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

## Máy nhiều tài khoản

Bản này dành cho máy một người dùng. **Không tuyên bố an toàn trên máy dùng chung.** Đang có: chỉ nghe ở `127.0.0.1`; mọi lệnh ghi
phải từ đúng nguồn của trang; khóa `app.key` và `approval.key` chỉ tài khoản chủ kho đọc được trên Linux và macOS, còn trên Windows
thì theo quyền của thư mục người dùng; lời duyệt cần phiên của trang và mã chống giả mạo. Còn hở: loopback không phân biệt tài
khoản, nên một chương trình của tài khoản khác đang chạy cùng lúc tự mở được trang duyệt và gửi được lời duyệt.
Xong khi: máy chủ chỉ nhận kết nối từ tiến trình của đúng tài khoản chủ kho trên Windows, Linux và macOS, có test bằng hai tài
khoản thật trên từng hệ. Tới lúc đó, trên máy dùng chung hãy tắt ứng dụng và trợ lý AI khi rời máy.

## `verify` cho LightDock và MORPH ONE

`verify` của tấm khoan so STEP, DXF, bảng lỗ và manifest với dự án từng mục. Của hai loại kia chưa chặt bằng: gói bị sửa rồi tính lại
checksum có thể lọt khi thêm một mặt thừa, dời cả khối, bỏ đơn vị trong STEP hay để hai tệp trùng tên trong ZIP. Đang có: checksum từng
tệp, mã mốc, và STEP được đọc lại rồi so với dự án trước khi gói được ghi ra, nên gói **do chương trình vừa xuất** vẫn được kiểm.
Đừng coi `verify` đạt trên một gói LightDock hay chữ số nhận từ người khác là bằng chứng gói đó chưa bị sửa.
Xong khi: `tamper.py` có bảng cho hai loại này và mọi dòng bị bắt như của tấm, còn các gói lành trong `fixtures` vẫn mở được.

## Không làm trong sản phẩm này

Vẽ phác tự do, bộ giải ràng buộc tổng quát, nhận dạng STEP bất kỳ, báo giá tiền, đường chạy dao, tính bền,
cộng tác đám mây.
