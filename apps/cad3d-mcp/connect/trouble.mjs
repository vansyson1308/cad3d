// What can be wrong with a connection, told to the person who meets it: a code that stays the same,
// what it is and what to do, in Vietnamese. Nothing here says to delete a lock, to end a program by
// force or to switch a protection off: where a store cannot be opened, whoever has it is closed.

export const TROUBLE = {
  PROGRAM_MISSING: ['Không thấy chương trình CAD ở chỗ đã khai.', 'Mở lại trang Kết nối của Hardware AI Studio và bấm kết nối lại, để cấu hình trỏ vào bản đang cài. Đừng tải lẻ một tệp exe về thay.'],
  PROGRAMS_DIFFER: ['Hai chương trình cad3d-mcp và plate-studio không cùng một bản dựng.', 'Cài lại cả gói. Không chép riêng một trong hai tệp.'],
  STUDIO_MISSING: ['Thiếu plate-studio bên cạnh cad3d-mcp.', 'Cài lại cả gói. Trợ lý vẫn thiết kế được, nhưng không kiểm được gói xuất và không mở trang bằng tay được.'],
  PATH_NOT_ABSOLUTE: ['--data-dir trong cấu hình không phải đường dẫn đầy đủ, nên kho sẽ đổi theo thư mục mà trợ lý tình cờ đứng.', 'Kết nối lại từ trang Kết nối. Cấu hình đúng ghi trọn đường dẫn của kho.'],
  STORE_MISSING: ['Thư mục kho trong cấu hình không có trên máy. Nối vào lúc này sẽ tạo một kho mới, trống.', 'Dừng lại và so đường dẫn này với thư mục mà Hardware AI Studio đang ghi trong phần Kho. Chỉ tiếp tục khi đây đúng là lần dùng đầu tiên.'],
  STORE_NOT_A_FOLDER: ['Đường dẫn kho trỏ vào một tệp, không phải thư mục.', 'Kết nối lại từ trang Kết nối, đừng đổi tên hay xóa tệp đó.'],
  STORE_EMPTY: ['Kho này chưa có dự án nào.', 'Nếu trước đây đã có dự án thì trợ lý đang ở nhầm kho: so thư mục kho với Hardware AI Studio rồi kết nối lại. Đừng tạo lại dự án.'],
  STORE_OTHER: ['Hai bên đang mở hai kho khác nhau.', 'Kết nối lại từ trang Kết nối của Hardware AI Studio cho trợ lý bị lệch, rồi tắt hẳn và mở lại ứng dụng đó. Không cần chép hay tạo lại dự án.'],
  STORE_TWIN: ['Hai bên ghi cùng một đường dẫn và cùng mã kho, nhưng đang làm việc qua hai bàn làm việc khác nhau: đây là hai thư mục khác nhau mang cùng tên. Thường gặp khi một ứng dụng cài từ Microsoft Store được Windows chuyển hướng AppData.', 'Tắt cả hai trợ lý, mở Hardware AI Studio trước, rồi mở lại từng trợ lý. Nếu vẫn lệch thì đặt kho ở một thư mục ngoài AppData bằng HARDWARE_STUDIO_DATA và kết nối lại cả hai. Dữ liệu của cả hai thư mục còn nguyên, đừng xóa thư mục nào.'],
  STORE_UNEXPECTED: ['Chưa xác minh: hai bên cùng một phiên, nhưng mã kho không phải mã mà cấu hình đang chờ.', 'So thư mục kho mà hai bên đang nêu với thư mục trong Hardware AI Studio. Lệch thì kết nối lại từ trang Kết nối; đừng mở thêm kho nào.'],
  SESSION_CHANGED: ['Chưa xác minh: bàn làm việc vừa đóng hoặc mở lại trong lúc đang so.', 'So lại từ đầu, đọc mới cả hai bên. Không dùng lại mã phiên hay địa chỉ đã đọc trước đó.'],
  RUN_MISSING: ['Chưa xác minh: có bên không nêu mã phiên, thường là bản CAD từ vòng 11 trở về trước. Cùng mã kho và cùng địa chỉ chưa đủ để kết luận.', 'Thử bằng một bản nháp: tạo ở một bên, mở đúng mã dự án đó ở bên kia, so phiên bản và contentHash.'],
  EVIDENCE_ODDS: ['Chưa xác minh: các bằng chứng trái nhau.', 'So lại từ đầu trong lúc cả hai bên đang mở. Vẫn vậy thì thử bằng một bản nháp và gửi tệp kết quả cho người giao bản cài.'],
  ADDRESS_ODD: ['Chưa xác minh: địa chỉ được nêu không phải địa chỉ của bàn làm việc trên máy này. Phép kiểm không gọi tới địa chỉ đó.', 'Lấy địa chỉ từ câu trả lời mới nhất của cad_capabilities, hoặc bấm Mở trong Hardware AI Studio.'],
  DRAFT_UNSEEN: ['Bản nháp vừa tạo ở một bên không có ở bên kia: hai bên đang ở hai kho.', 'Kết nối lại từ trang Kết nối cho bên bị lệch, rồi tắt hẳn và mở lại ứng dụng đó. Bản nháp thử còn nguyên trong kho đã tạo nó.'],
  STORE_SHUT: ['Không mở được kho.', 'Đọc lý do kèm theo. Thư mục chỉ đọc thì cấp lại quyền ghi cho chính tài khoản đang dùng; ổ đầy thì dọn chỗ. Đừng xóa app.lock.'],
  STORE_HELD: ['Kho đang được một chương trình giữ mà không trả lời.', 'Tắt Hardware AI Studio và các trợ lý đang mở rồi mở lại. Đừng xóa app.lock: khóa tự nhả khi chương trình giữ nó đóng.'],
  VERSION_OLDER: ['Kho đang được một bản CAD3D khác phiên bản mở.', 'Đóng bản cũ, tức là ứng dụng hay trợ lý đang chạy nó, rồi thử lại. Dữ liệu không bị đổi.'],
  OLD_APP: ['Trang đang trả lời đến từ một bản dựng khác bản vừa cài. Thường là một ứng dụng hay trợ lý mở từ trước khi cập nhật.', 'Tắt hẳn mọi trợ lý và Hardware AI Studio rồi mở lại, để cùng chạy bản mới. Trong lúc đó đừng tổng hợp lại cơ cấu.'],
  OLD_ADDRESS: ['Địa chỉ trang đã đổi sau lần mở lại.', 'Hỏi trợ lý mở lại dự án để lấy địa chỉ mới, hoặc bấm Mở trong Hardware AI Studio. Mã dự án không đổi.'],
  PAGE_CLOSED: ['Trang không trả lời vì không còn chương trình nào phục vụ nó.', 'Mở Hardware AI Studio, hoặc gọi trợ lý lần nữa. Dự án vẫn còn trong kho.'],
  STDOUT_NOT_PROTOCOL: ['Máy chủ, hoặc một lớp đứng giữa, in chữ lạ vào luồng giao thức.', 'Gỡ lệnh bọc ngoài, tệp .cmd hay hồ sơ shell có in chữ. Chẩn đoán phải ra stderr.'],
  NO_ANSWER: ['Quá thời gian chờ mà chưa có câu trả lời.', 'Đọc lại dự án bằng cad_open trước khi làm lại: lệnh ghi có thể đã xong.'],
  SERVER_GONE: ['Máy chủ CAD đã dừng.', 'Mở lại phiên trợ lý. Lệnh ghi đang chạy dở thì đọc lại dự án bằng cad_open trước khi gửi lại.'],
  ORPHAN: ['Tiến trình CAD không tự dừng sau khi client đóng.', 'Báo cho người giao bản cài, kèm tệp kết quả này.'],
  TOOLS_LOOP: ['Danh sách công cụ lặp trang mãi không hết.', 'Lỗi của lớp đứng giữa. Nối thẳng tới cad3d-mcp để so.'],
  TOOLS_DIFFER: ['Danh sách công cụ không khớp với hợp đồng của bản này.', 'So phiên bản đang cài với phiên bản trong gói bàn giao.'],
  PACKAGE_ODD: ['Chương trình trong gói không phải tệp mà chính gói đó nêu.', 'Tải và giải nén lại cả gói, rồi so SHA-256 của tệp ZIP. Không chép lẻ tệp nào vào.'],
  CONTRACT_ODD: ['cad-contract.json không đúng schema mà bộ kiểm này đọc được.', 'Dùng đúng tệp đi kèm bộ kiểm trong cùng một bàn giao. Bộ kiểm bản 2 không đọc hợp đồng bản 1 và ngược lại.'],
  WRONG_VERSION: ['Gói này không phải bản mà bàn giao mô tả.', 'Lấy đúng gói dựng từ commit ghi trong cad-contract.json, hoặc đúng bàn giao đi kèm gói này. Không trộn kết quả của hai bản.'],
  ADAPTER_DIFFERS: ['Lớp đứng giữa làm đổi tên, schema hay quyền của công cụ.', 'Đọc bảng chênh lệch trong kết quả. Lớp này chỉ được chuyển tiếp, không được mở thêm quyền.'],
  UNKNOWN: ['Phép kiểm hỏng ở chỗ chưa có mã riêng.', 'Gửi tệp kết quả đã ẩn đường dẫn cho người giao bản cài.'],
};

/** What a person is told of `code`: `{ code, what, todo }`, with `why` where there is more to say. */
export function trouble(code, why) {
  const [what, todo] = TROUBLE[code] ?? TROUBLE.UNKNOWN;
  return { code: TROUBLE[code] ? code : 'UNKNOWN', what, todo, ...(why && { why: String(why) }) };
}

/** The code for what a tool or the line said, by its own code first and by its words last. */
export function codeOf(e) {
  if (TROUBLE[e?.code]) return e.code;
  if (e?.code === 'ENOENT' || /ENOENT/.test(e?.message ?? '')) return 'PROGRAM_MISSING';
  if (e?.code === 'notRunning') return 'PAGE_CLOSED';
  if (e?.code === 'timeout') return 'NO_ANSWER';
  if (e?.code === 'unsure') return 'SERVER_GONE';
  if (e?.code === 'shut') {
    if (/khác phiên bản/.test(e.message)) return 'VERSION_OLDER';
    if (/does not answer|đang được một chương trình khác dùng/.test(e.message)) return 'STORE_HELD';
    return 'STORE_SHUT';
  }
  return 'UNKNOWN';
}
