// The cases of version 5, which stand beside the 68 of version 4 and change none of them. A case may need
// something that a way in does not have; `profiles.json` holds which are asked of which, once and for all.

export const DELAYS = [0, 1, 5, 10, 15, 24, 25, 30, 40, 50, 59, 60, 100];
/** Around the moment at which an undisturbed call is written, in ms from it. */
export const AROUND = [-60, -40, -25, -15, -10, -6, -3, -1, 0, 1, 3, 6, 10, 25].map((d) => ({ fromTheWriting: d }));

export const CASES = [
  ['K01', 'Không hủy: mỗi lời gọi một câu trả lời, một bản nháp đúng nội dung', 'cancel', []],
  ['K02', 'Hủy sau 0, 1, 5, 10, 15, 24, 25, 30, 40, 50, 59, 60, 100 ms', 'cancel', []],
  ['K03', 'Hủy quanh lúc ghi: có trọn hoặc không có, không có gì lặng lẽ ở lại', 'cancel', []],
  ['K04', 'Hủy sau khi đã có câu trả lời: bản nháp ở lại, lời gọi sau vẫn chạy', 'cancel', []],
  ['K05', 'Hủy lặp ba lần', 'cancel', []],
  ['K06', 'Hủy sai mã: không dừng lời gọi nào, không chặn lời gọi về sau mang đúng mã đó', 'cancel', []],
  ['K07', 'Hai phiên cùng một mã: hủy bên này không đụng bên kia', 'cancel', []],
  ['K08', 'Client đóng đầu vào giữa chừng', 'cancel', []],
  ['K09', 'Client bị giết giữa chừng', 'cancel', []],
  ['K10', 'Việc của client khác trong lúc hủy liên tục: vẫn trả lời, không bị chặn', 'cancel', []],
  ['K11', 'Bảy công cụ ghi khác bị hủy ngay lúc gửi', 'cancel', []],
  ['K12', 'Thứ tự hai lệnh tới bàn làm việc, và nó đã nói gì', 'cancel', []],
  ['K13', 'Lời gọi hết giờ: nói đúng còn hay không còn bản nháp, không lộ đường dẫn ở chữ lẫn ở trường', 'cancel', ['limit']],
  ['K14', 'Đóng rồi mở lại: cùng dự án, cùng mã nội dung, không tệp tạm, không khóa, không tiến trình', 'cancel', []],
  ['K15', 'Qua lớp che: mọi câu trả lời và lỗi quanh lệnh hủy không lộ đường dẫn, ở chữ, ở structuredContent, ở _meta, ở lỗi giao thức', 'cancel', ['mask']],

  ['E01', 'ELF 40/60 và bộ máy lấy từ chính gói: đúng SHA256SUMS, đúng danh mục, là mã AVR', 'firmware', ['lab']],
  ['E02', 'Firmware đó chạy: dấu vết mang đúng mã băm của hai tệp, đầu ra đúng luật tính riêng; chạy ở máy chủ khác ra đúng từng byte', 'firmware', ['lab']],
  ['E03', 'lab_verify_trace chạy lại và khớp từng mẫu', 'firmware', ['lab']],
  ['E04', 'CAD nhận đúng từng byte: tệp trong kho, mã băm, nội dung', 'firmware', ['lab']],
  ['E05', 'Mức 51 hai lần, hai trạng thái ngược nhau: mẫu 2 tắt, mẫu 4 sáng, ở dữ liệu và ở điểm ảnh', 'firmware', ['lab']],
  ['E06', 'Dãy biên 80, 40, 39, 40, 59, 60, 59 ra 0, 0, 1, 1, 1, 0, 0 suốt từ firmware tới hình', 'firmware', ['lab']],
  ['E07', 'Phản ví dụ: lật một bit của ELF, của mã băm, của một đầu ra, của một mẫu', 'firmware', ['lab']],
  ['E08', 'Phản ví dụ: mã băm nêu kèm không đúng thì CAD từ chối, không thêm tệp nào', 'firmware', ['lab']],
  ['E09', 'Phản ví dụ: kho khác không có dấu vết và dự án này', 'firmware', ['lab']],
  ['E10', 'Phản ví dụ: khung hình giữ từ trước khi sửa vỏ bị nhận ra là bản cũ', 'firmware', ['lab']],
  ['E11', 'Dấu vết viết tay của W01–W04 không bao giờ được nhận là của firmware', 'firmware', ['lab']],
  ['E12', 'Trang trong trình duyệt: hai trạng thái của mức 51 và cả dãy biên, từ dấu vết của firmware; bản cũ bị nhận ra', 'firmware', ['lab', 'page']],
].map(([id, what, part, needs]) => ({ id, what, part, needs }));

export const NEEDS = {
  mask: 'một plugin hoặc tiện ích, tức đường có lớp che của A',
  lab: 'máy chủ Mạch Lab và tệp firmware trong gói của A',
  page: 'Playwright (--playwright) cho phần trang',
  limit: 'một mục cấu hình có dòng lệnh của cad3d-mcp để thêm --time-limit; plugin và tiện ích không có',
};
export const required = (c, has) => c.needs.every((n) => has.includes(n));
