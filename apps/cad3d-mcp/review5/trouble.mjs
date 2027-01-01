// The codes that version 5 adds to those of the versions before, told in the same three parts.

import { TROUBLE } from '../connect/trouble.mjs';
import { fault, trouble } from '../review4/trouble.mjs';

const MORE = {
  CANCEL_LOST: ['Lệnh hủy tới trước lúc ghi mà bản nháp vẫn được tạo', 'Bản CAD này chưa có bản vá của CONNECT-05. Sau khi hủy một lệnh ghi, gọi cad_list_projects trước khi gọi lại. Đổi sang bản CAD có trong runtimes.json với chữ after.'],
  CANCEL_CROSSED: ['Lệnh hủy trúng nhầm lời gọi khác', 'Không dùng bản này với hai trợ lý cùng lúc. Gửi result.json cho người giữ mã CAD.'],
  NOT_WHOLE: ['Có bản nháp dở dang, tệp tạm hoặc nội dung khác lời gọi không bị hủy', 'Giữ nguyên thư mục thử và gửi cho người giữ mã CAD.'],
  HELD_UP: ['Lời gọi khác bị chặn trong lúc có lệnh hủy', 'Chạy lại khi máy rảnh. Còn lặp lại thì gửi result.json.'],
  TRACE_DIFFERS: ['Kết quả ánh sáng khác đáp án tính riêng', 'Kiểm lại ELF và bộ máy của Mạch Lab trong gói bằng lab_verify_trace.'],
  NOT_THE_PACKAGE: ['Tệp đang dùng không phải tệp trong gói', 'Lấy lại đúng ZIP, đối chiếu SHA-256, giải nén vào thư mục mới.'],
  SAME_LABEL: ['Cùng nhãn nhưng khác tệp', 'Không gộp. Báo riêng từng mã băm, hoặc dựng một lần rồi dùng chung đúng tệp đó.'],
};
for (const [code, said] of Object.entries(MORE)) TROUBLE[code] ??= said;

export { fault, trouble };
