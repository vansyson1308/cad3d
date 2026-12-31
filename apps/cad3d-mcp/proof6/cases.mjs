// The cases of round 06. They stand beside those of versions 4 and 5 and change none of them.

export const CASES = [
  ['L01', 'Câu trả lời mất sau khi đã ghi: một bản nháp, nhận ra đúng nó, không gửi lại', 'lost', []],
  ['L02', 'Lệnh không tới được bàn làm việc: chưa xác định, kho nguyên từng byte', 'lost', []],
  ['L03', 'Cùng lúc có phiên khác tạo dự án trùng tên, khác loại: lấy bản mới nhất là nhầm; chỉ xem tên thì chưa xác định, xem cả loại thì nhận đúng', 'lost', []],
  ['L04', 'Phiên khác giành tên trước, và lời từ chối bị mất: bản nháp duy nhất mang tên đó không được nhận là của mình', 'lost', []],
  ['L05', 'Chỉ có bản nháp trùng tên, trùng cả nội dung của phiên khác: không nhận là của mình', 'lost', []],
  ['L06', 'Client và bàn làm việc bị tắt ngang sau khi ghi, trước khi trả lời: mở lại, nhận ra đúng bản nháp', 'lost', []],
  ['L07', 'Hủy khi đã ghi mà chưa có câu trả lời: studio_connection_status nói chưa rõ, dặn không gọi lại, chỉ tới cad_list_projects', 'lost', ['mask']],
  ['G01', 'Tệp ELF trong payload, trong bản đã cài và trong danh mục là một: cùng số byte, cùng SHA-256', 'light', ['lab']],
  ['G02', 'Mỗi dãy sáng bắt đầu lại từ đèn tắt, kể cả ngay sau một dãy kết thúc khi đèn còn sáng', 'light', ['lab']],
  ['G03', 'Hai dãy qua đủ bốn công cụ: cùng byte, cùng độ dài, cùng kết quả ở từng bước', 'light', ['lab']],
  ['G04', 'Thiếu mẫu cuối: dấu vết bị cắt không qua được dưới tên của dấu vết đủ', 'light', ['lab']],
  ['G05', 'Khung hình giữ lại chỉ được nhận khi đúng phiên, dự án, nội dung, dấu vết và mẫu', 'light', ['lab']],
  ['G06', 'Trang thật ở mẫu 2 và mẫu 4, sau tín hiệu vẽ xong: cùng mức 51, đèn tắt rồi sáng; dữ liệu viết tay được gọi đúng tên', 'light', ['lab', 'page']],
].map(([id, what, part, needs]) => ({ id, what, part, needs }));

export const NEEDS = {
  lab: 'Mạch Lab của gói',
  mask: 'lớp che của A',
  page: 'trình duyệt, xem --playwright',
};
/** Whether a column that has `has` must pass the case `c`. */
export const required = (c, has) => c.needs.every((n) => has.includes(n));
