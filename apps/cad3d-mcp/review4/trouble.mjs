// The codes that version 4 adds to those of version 3, told in the same three parts.

import { TROUBLE } from '../connect/trouble.mjs';
import { fault, trouble } from '../review/trouble.mjs';

const MORE = {
  COMPANION_NOT_RIGHT: ['Lệnh đi kèm bản cài thiếu, sai bản hoặc khác từng byte với gói.', 'Chạy lại bộ cài từ đúng gói đã kiểm mã băm. Không chép lẻ tệp nào vào thư mục bin.'],
  SIGNATURE_NOT_GOOD: ['Tệp có chữ ký, nhưng Windows không nhận chữ ký đó là tốt.', 'Tệp bị sửa sau khi ký, hoặc máy này không tin người ký. Không thêm gốc tin cậy vào máy để qua ca này; ký lại rồi dựng lại gói.'],
  SIGNATURE_NOT_AS_TOLD: ['Chữ ký mà Windows đọc được khác với điều gói nói về tệp đó.', 'So phat-hanh.json (programs, authenticode) với chữ ký thật. Ký trước khi đóng gói và tính mã băm, đừng ký hay gỡ chữ ký sau đó.'],
  WRONG_TARGET: ['Tên lệnh dẫn tới một tệp khác với tệp của bản cài.', 'Xem đường nào trong PATH đứng trước, ở phần “targets” của kết quả. Không đổi thứ tự PATH của người dùng để qua ca này.'],
  NOT_FOUND_ON_PATH: ['Không tìm thấy lệnh trên PATH của phiên này.', 'Bật lệnh cho plugin ở bộ cài rồi mở lại hẳn trợ lý: chương trình đang mở vẫn giữ PATH cũ.'],
  VIEW_DIFFERS: ['Nội dung tới AI khác hợp đồng hsa.agent-view.v1.', 'Đọc từng dòng: công cụ, chỗ, loại lỗi. PATH_LEFT là che thiếu, OVER_MASKED và CHANGED là sửa quá tay.'],
  NATIVE_DIFFERS: ['Lớp gốc trong máy không còn trả lời như bản CAD đã ghim.', 'Lớp che chỉ được đứng trước client. Không sửa đầu ra của cad3d-mcp hay máy chủ Mạch Lab.'],
  CHECK_IS_BLIND: ['Phép chấm của bộ kiểm không thấy một chỗ hỏng cố ý.', 'Lỗi ở phía bộ kiểm, không phải ở gói. Đừng tin các ca A03-agent và A04-agent của lượt này; báo cho B.'],
  STILL_TELLS: ['Còn một chỗ nói về máy này: đường dẫn hoặc tên tài khoản thử.', 'Xem chỗ được nêu. Bảng của hợp đồng thiếu chỗ đó thì báo cả hai bên, đừng thay cả đoạn chữ.'],
  NAME_TOO_LONG: ['Tên công cụ sau khi trợ lý ghép thêm phía trước dài quá 64 ký tự.', 'Rút ngắn tên plugin hoặc tên mục máy chủ. Trợ lý bỏ hẳn công cụ có tên dài hơn mà không báo.'],
  NOT_LABELLED: ['Có công cụ thiếu tiêu đề hoặc lời khai quyền ở lớp mà AI thấy.', 'Thêm title, readOnlyHint và với công cụ ghi thì destructiveHint, ngay ở máy chủ có công cụ đó.'],
};
for (const [code, said] of Object.entries(MORE)) TROUBLE[code] ??= said;

export { fault, trouble };
