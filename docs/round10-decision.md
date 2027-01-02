# Vòng 10: quyết định kiến trúc

Ngày 2026-12-26. Trạng thái: đang dùng trên `claude/round10-inverse`.

## Bài toán

Người dùng đưa một đường mà đầu công tác cần đi trong một vòng quay của **một** trục. Chương trình phải tìm ra cơ cấu, và phải biết khi cơ cấu mình tìm ra đi sai.
Khó nhất là chỗ thứ hai: một chương trình vừa dựng vừa chấm rất dễ chấm bằng chính số nó đã dùng để dựng.

## Quyết định

**1. Ba phần không gặp nhau.** Bộ tổng hợp (`synthesis`) đọc mục tiêu và viết ra một mô hình tham số bình thường. Bộ giải (`kinematics`, gọi qua `parametric::walk`) chỉ có khối, khớp
và góc. Phần chấm (`parametric::proof`) chỉ có bảng vị trí và mục tiêu. Biên dạng cam được đọc lại từ mặt của khối đã dựng, không từ bảng hành trình. Bảng hành trình của bộ tổng
hợp không được lưu ở đâu, nên không ai đọc nhầm được.

**2. Kết quả là một mô hình như mọi mô hình.** Không có loại dự án mới, không có “cam” đặc biệt trong kho. Khối, khớp, chỗ chạm và mục tiêu đều nằm trong `hsa.parametric-model/v1`, sửa, duyệt,
hoàn tác, xuất như cũ. Đổi pha một cam là đổi một tham số, và đường đi đổi theo.

**3. Ba cam trên một trục, nối tới đúng một đầu công tác.** X đẩy bàn trượt, Y đẩy một chốt trong rãnh của bàn mang, Z đẩy một nêm nâng cần dụng cụ. Bàn mang đi cả X lẫn Y, cần dụng cụ đi theo bàn mang
và thêm Z. Ba con lăn không tự cộng thành tọa độ: bộ giải phải đi hết chuỗi khớp tới điểm đầu công tác, và tự đếm được một bậc tự do.

**4. Hai loại khớp mới, có giả thiết ghi thẳng trong mô hình.** `cam_roller` và `point_on_plane` đều bắt phải khai `kept: ideal_return`: có gì đó luôn ép chúng vào nhau. Đó là giả thiết hình học. Chưa có lò xo,
lực, hay tốc độ tới hạn.

**5. Hai con số cho mỗi sai lệch.** Tệ nhất trong các góc đã thử, và chặn trên cho mọi góc bằng số học khoảng. Không có số thứ hai thì nói là chưa có.

**6. Không tìm được có hai nghĩa.** `path_infeasible` là đã chứng minh cho kiểu cơ cấu này. `search_exhausted` là mới hết lượt thử.

## Phương án đã cân nhắc

| Phương án | Vì sao không |
|---|---|
| Ba trục động cơ hay ba bảng chuyển động | Không phải cơ cấu một bậc tự do, và đường mục tiêu sẽ tự thành kết quả |
| Cơ cấu nhiều thanh | Ít khâu thì không dừng và nhấc được đúng lịch 11 mốc ở 0,1 mm; nhiều khâu thì bài tìm lớn mà không chứng minh được là không có |
| Biên dạng cam bằng đường spline | Đọc biên dạng từ khối, đo bán kính cong có dấu và ghi DXF 1:1 chính xác hơn với đoạn thẳng và cung. Cặp cung tiếp tuyến cho sai lệch biên dạng tới 0,002 mm |
| Chấm bằng điểm gần nhất trên đường | Sai pha hay nối tắt vẫn được điểm tốt. Đề bài cấm |
| Bỏ hẳn cặp cam và con lăn khi quét va chạm | Con lăn đâm vào mặt khác của cam sẽ không ai thấy. Cặp đó được chứng minh là chỉ gặp nhau ở chỗ tựa |
| Để khe giữa lỗ cam và trục, khai “gắn cứng” cho xong | Lab chỉ ra: khi ấy không có gì giữ cam. Nay lỗ khít, và gắn cứng mà không áp vào nhau là lỗi `joint_apart` |

## Cái giá

- Chỉ một kiểu cơ cấu. Đường cần góc áp lực lớn hơn giới hạn thì cam phải to ra; quá hộp bao thì bị từ chối, dù một cơ cấu khác có thể làm được.
- Bộ tìm thử theo bước 1 mm và 0,5 mm, từ nhỏ tới lớn. Nó cho phương án vừa đầu tiên theo thứ tự ấy, không phải phương án tốt nhất theo nghĩa nào khác.
- Lực, ma sát, độ rơ, độ bền, chế tạo: không nằm trong mô hình, nên không câu trả lời nào nói tới.
