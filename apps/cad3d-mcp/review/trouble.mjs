// What this folder adds to the codes of `connect/trouble.mjs`: what can be wrong with a plugin, with how
// it would be started, or with the run of the checks itself. They are told in the same three parts.

import { TROUBLE, trouble } from '../connect/trouble.mjs';

const MORE = {
  PLUGIN_NOT_READ: ['Không đọc được cấu hình của plugin.', 'Đưa đúng thư mục đã giải nén của plugin, hoặc tệp .mcpb. Mỗi host một dạng tệp, xem bảng trong README.'],
  HOST_UNCLEAR: ['Thư mục này hợp với hơn một host, hoặc không host nào.', 'Nêu host trước đường dẫn, ví dụ --plugin codex-plugin=THƯ-MỤC. Các tên: mcpb, claude-plugin, codex-plugin, antigravity.'],
  LAUNCHER_NOT_APPROVED: ['Lệnh khởi chạy không thuộc loại đã duyệt. Bộ kiểm chưa chạy gì của plugin này.', 'Plugin chỉ được gọi node với một tệp nằm trong chính nó. Không shell, không npx, không địa chỉ mạng, không cờ của node.'],
  NOT_APPROVED: ['Chưa ai duyệt đúng nội dung này. Bộ kiểm chưa chạy gì của plugin.', 'Đọc phần “sẽ chạy” ở kết quả, rồi chạy lại với --approve kèm mã băm được nêu, hoặc ghi nó vào tệp --approved.'],
  PACKAGE_CHANGED: ['Bộ cài không còn đúng từng tệp như SHA256SUMS của chính nó.', 'Giải nén lại từ ZIP đã kiểm mã băm. Không chép lẻ tệp nào vào.'],
  NOT_INSTALLED: ['Bộ cài dừng trước khi cài xong vào hồ sơ thử, nên chưa cột nào được thử.', 'Đọc lời của chính bộ cài ở dòng trên rồi sửa đúng chỗ đó.'],
  NOT_CLEANED: ['Không dọn được thư mục thử: còn chương trình đang giữ nó.', 'Đóng đúng chương trình được nêu rồi tự xóa thư mục thử. Bộ kiểm không tắt chương trình nào nó không tự mở.'],
  STORE_OUTSIDE: ['Cấu hình trỏ kho ra ngoài hồ sơ thử.', 'Bộ kiểm không mở kho của người dùng. Để bộ kiểm tự cài vào hồ sơ thử rồi lấy cấu hình từ đó.'],
  STATUS_NOT_READY: ['Plugin chưa nối được tới ứng dụng đã cài.', 'Đọc lời của công cụ tình trạng trong kết quả: nó nói chưa cài, cài hỏng hay đã nối bằng đường khác.'],
  FRAME_OLD: ['Trang vẫn hiện hình của mẫu trước.', 'Đợi trang vẽ lại rồi so tiếp; quá hạn mà vẫn vậy là hỏng, không chụp một khung bất kỳ.'],
  DRAWING_NOT_BACK: ['Trình duyệt lấy mất phần vẽ 3D và không trả lại trong thời hạn.', 'Tải lại trang. Còn lặp lại thì dùng trình duyệt khác và gửi kèm mốc thời gian trong kết quả.'],
  TIMEOUT: ['Một phần của phép kiểm quá thời hạn và đã bị dừng cùng mọi tiến trình nó mở.', 'Chạy lại riêng host đó với --limit lớn hơn. Quá hạn không bao giờ được tính là đạt.'],
  NO_RESULT: ['Phép kiểm kết thúc mà không để lại kết quả, dù mã thoát có thể là 0.', 'Đọc nhật ký của phần đó. Không có kết quả thì không có gì để tính là đạt.'],
  RESULT_NOT_READ: ['Tệp kết quả hỏng hoặc không đúng dạng.', 'Chạy lại vào một thư mục kết quả mới.'],
  RESULT_EMPTY: ['Tệp kết quả không có ca nào.', 'Kiểm lại lệnh gọi: một phép kiểm không có ca nào thì chưa kiểm gì.'],
  CODE_DIFFERS: ['Mã thoát và kết quả nói hai điều khác nhau.', 'Tin vào bên xấu hơn. Gửi cả hai cho người giao bộ kiểm.'],
};
for (const [code, said] of Object.entries(MORE)) TROUBLE[code] ??= said;

export { trouble };
/** An error that carries one of the codes. */
export const fault = (code, message) => Object.assign(new Error(message), { trouble: code });
