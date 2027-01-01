# Ánh xạ ca: v2, v3 sang v4

Không ca nào bị bỏ. `mapping.json` có cùng nội dung cho máy đọc, và `tests/lists.test.mjs` giữ nó khớp với danh sách ca của ba bản.

## Bộ nền v2: 97 ca

Cả 97 ca vẫn chạy bằng đúng các tệp của v2, không sửa byte nào, thành cột riêng "v2". Mười ca của lớp giữa (A01–A10) trong cột đó là NOT_RUN vì cần tham số riêng; chúng chạy ở từng cột host dưới dạng sau.

| v2 | v4 | Thay đổi | Lý do |
|---|---|---|---|
| A01 | A01 | giữ nguyên |  |
| A02 | A02 | giữ nguyên |  |
| A03 | A03-native, A03-agent | tách | Hai lớp, hai đáp án. Lớp gốc phải đúng từng byte như máy chủ trong gói. Lớp tới AI phải đúng bằng thứ bảng hsa.agent-view.v1 tính ra từ câu gốc, do oracle.mjs tính lại độc lập. |
| A04 | A04-native, A04-agent | tách | Như A03, cho lời từ chối và lỗi, kể cả lỗi của hệ điều hành có kèm đường dẫn. |
| A05 | A05 | giữ nguyên |  |
| A06 | A06 | giữ nguyên |  |
| A07 | A07 | giữ nguyên |  |
| A08 | A08 | giữ nguyên |  |
| A09 | A09 | giữ nguyên |  |
| A10 | A10 | giữ nguyên |  |

## v3 sang v4

| v3 | v4 | Thay đổi | Lý do |
|---|---|---|---|
| H01 | H01 | đổi cách đo | Nêu thêm dạng khởi chạy (trong plugin, lệnh đồng hành, relay, máy chủ gốc) và tên mà host phải tự tìm. |
| H03 | H03 | đổi cách đo | v3 tìm chương trình của trang bằng đường dẫn trong câu trả lời. Ở v4 đường dẫn đó đã là nhãn, nên bộ kiểm hỏi thêm máy chủ gốc trên cùng kho, cùng mã phiên rồi mới so hash. |
| X08 | X08 | đổi cách đo | Tách khỏi bản dùng cho X13: cần một bản trước mà CAD chưa có mã phiên. Không có thì là NOT_RUN, không lấy bản khác thay. |
| X09 | X09 | đổi cách đo | Với lệnh đồng hành, hồ sơ khác không có lệnh trong PATH; chép riêng tệp lệnh sang chỗ khác thì lệnh phải dừng mã 3. Dạng nằm trong plugin giữ nguyên phép thử của v3. |
| X13 | X13 | đổi cách đo | Thêm bước so lệnh, Node và mọi tệp của bộ công cụ với đúng gói ở từng bước: bản trước, sau nâng cấp, sau quay lại. |
| X16 | X16, X17, X18 | tách | v3 chỉ hỏi "nối hai lần thì đứng yên". Có ba tình huống khác nhau: X16 cùng trợ lý đã nối thẳng (1 tool); X17 trợ lý khác đã nối thẳng (vẫn đủ 39 tool); X18 cùng trợ lý có cả tiện ích lẫn plugin (chỉ một đường đủ). |
| G08 | G08 | đổi cách đo | Mục do bộ cài ghi nay chạy qua relay.mjs, tệp này không nhận --read-only. Quyền chỉ đọc được thử ở chính cad3d-mcp của bản cài. |

Giữ nguyên: H02, H04, H05, X01, X02, X03, X04, X05, X06, X07, X10, X11, X12, X14, X15, G01, G02, G03, G04, G05, G06, G07, E01, H06, H07, W01, W02, W03, W04.

## Ca mới của v4

| Ca | Kiểm gì |
|---|---|
| V01 | Che quá tay: tên và ghi chú người dùng gõ giống đường dẫn, giống nhãn, giống cả thư mục thật, phải tới AI đúng từng chữ. |
| V02 | Kênh ngoài tools/call: lời chào, hướng dẫn, danh sách, thông báo tiến độ. |
| V04 | Tên và nội dung tệp xuất ra, chữ kèm trong ảnh. |
| V05 | Mười hai chỗ hỏng cố ý trên chính câu trả lời thật: sót đường dẫn, đổi kích thước, thiếu giới hạn, sửa duyệt, đổi phiên bản, bỏ số 0 cuối, sửa ảnh, che quá tay. Không bị bắt thì ca này đỏ. |
| R01 | Tên trần của manifest tìm ra tệp nào. |
| R02 | Tiến trình thật chạy sau đó. |
| R03 | Chương trình trùng tên đứng trước trong PATH. |
| R04 | PATH cũ sau khi cài. |
| R05 | Dấu và khoảng trắng. |
| R06 | Lệnh bị mất. |
| R07 | Bộ kiểm bắt được hash sai. |
| R08 | Chính lệnh từ chối khi hash sai. |
| R09 | Tham số lạ. |
| R10 | Không có Node hệ thống, biến của Node bị đặt sẵn. |
| R11 | Cập nhật dở dang. |
| R12 | Bộ công cụ thiếu tệp. |
| R13 | relay.mjs chỉ nhận hai dạng. |
| T01 | Đủ 25, 13 và 1 tool, tiêu đề và lời khai quyền ở lớp client nhận. |
| T02 | Tên mà từng client đặt: không trùng, không quá dài. |
| V03 | Công cụ tình trạng của lớp giữa, lúc sẵn sàng và lúc bị chặn. |
| C01 | Chính chương trình claude mở plugin, không đăng nhập. |
| R14 | Trở lại nguyên trạng sau khi thử. |

## Ba ca còn lại trong báo cáo v3

Báo cáo v3 trên Linux: 97 ca = 79 PASS + 18 NOT_RUN; bắt buộc 76/76. 97 - 76 - 18 = 3 ca là ba ca PASS nhưng không bắt buộc. Đã đọc theo ID ở v2/result.json của lượt cuối CONNECT-03 và của lượt chạy lại từ đúng connect-review-v3.zip:

| Ca | Trạng thái | Vì sao không bắt buộc |
|---|---|---|
| P08 | PASS | trang chỉ nghe trong máy; cần máy có một địa chỉ mạng |
| C10 | PASS | hai kho cùng đường dẫn mở cùng lúc; cần không gian mount riêng của Linux |
| C18 | PASS | kho bị một tiến trình treo giữ; cần ngừng tạm được một tiến trình, Windows không có cách đó |

18 ca NOT_RUN: C19, C22, A01, A02, A03, A04, A05, A06, A07, A08, A09, A10, L01, L02, L03, L04, L05, L06.
