// The codes that this folder adds to those of the versions before, told in the same three parts.

import { TROUBLE } from '../connect/trouble.mjs';
import { fault, trouble } from '../review5/trouble.mjs';

const MORE = {
  DONE_TWICE: ['Một lệnh tạo tới bàn làm việc hơn một lần, hoặc có thêm bản nháp', 'Không gọi lại lệnh ghi khi mất câu trả lời. Gửi result.json cho người giữ mã.'],
  GUESSED: ['Một bản nháp được nhận là kết quả mà không đủ căn cứ', 'Khi có hơn một bản nháp có thể là nó thì phải nói “chưa xác định” và để người dùng chọn.'],
  NOT_SAID: ['Lời nói về một lệnh ghi không có câu trả lời thiếu hoặc sai', 'Lời đó phải nói chưa rõ, dặn không gọi lại, và chỉ tới cad_list_projects.'],
  NOT_RESET: ['Kết quả của một dãy sáng mang theo trạng thái của dãy trước', 'Mỗi dãy phải bắt đầu lại từ đèn tắt. Gửi dấu vết cho người giữ mã Mạch Lab.'],
  SAID_TOO_MUCH: ['Màn hình nói điều mà chưa ai kiểm: đã nối, đã đo, hay đã duyệt', 'Sửa lời trên màn hình. Phát lại một bản ghi không phải là một kết nối.'],
};
for (const [code, said] of Object.entries(MORE)) TROUBLE[code] ??= said;

export { fault, trouble };
