# Giới hạn đã biết

Bản CAD được nói tới: `de5f00f595e10316ffdb23b2a177d6b7601e3614`. Mỗi mục ghi rõ **đo lại được ở đây** hay **ghi nhận từ trước, chưa thử lại**.

## 1. Kiểm khe hở và chuyển động không chứng minh có đường truyền lực

> Kiểm tra khe hở và chuyển động không tự chứng minh đủ liên kết truyền lực.

Ba câu hỏi khác nhau, và chương trình chỉ trả lời hai câu đầu:

| Câu hỏi | Ai trả lời | Trả lời dựa trên |
|---|---|---|
| Hình có dựng được, đúng cỡ không? | `cad_open`, `cad_verify`, khối `requirements` | khối đặc do nhân hình học dựng |
| Các vật có đâm vào nhau trên cả vòng không? | `cad_motion_scan`: lớp `clearance` và `freedom` | khối đặc, và các khớp **do người viết mô hình khai** |
| Đĩa quay có thật sự đẩy được con trượt không? | **Không phần nào** của `cad_motion_scan` | cần thấy có vật nằm giữa và chạm cả hai bên |

Khớp trong mô hình là một lời khai: “trục chốt nằm trên đường giữa rãnh”. Bộ giải tin lời khai đó và cho con trượt chạy đúng công thức, dù chốt không
hề được vẽ. Phép quét chỉ tìm chỗ vật đâm vào nhau. Bớt đi một vật thì càng dễ không đâm, nên vẫn PASS.

### Đo lại được: cơ cấu bốn vật tự đặt

[`limits/four.mjs`](limits/four.mjs) vẽ một cơ cấu không thuộc sản phẩm nào: đế, đĩa quay, chốt trên đĩa, con trượt có rãnh. Con trượt đi theo `x = 12·cos(góc)`.
[`limits/limits.mjs`](limits/limits.mjs) đưa bốn biến thể qua đúng các công cụ mà trợ lý AI có, mỗi biến thể hai bộ tên.

```bash
node limits/limits.mjs --cad cad3d-mcp --temp THƯ_MỤC_TẠM
```

| Biến thể | Đĩa đẩy được con trượt? | `cad_motion_solve` | `cad_motion_scan` | Có vật liệu trên trục chốt? | Chốt chạm đĩa? |
|---|---|---|---|---|---|
| Đủ bốn vật | có | giải được | **PASS** | 3,142 mm³ | chạm |
| Bỏ chốt, giữ khớp | **không** | giải được | **PASS** | **0** | không có chốt |
| Bỏ chốt và bỏ khớp | **không** | `underconstrained` | từ chối, `motion_unsolved` | **0** | không có chốt |
| Chốt treo cách đĩa 1 mm, vẫn khai gắn cứng | **không** | giải được | **PASS** | 2,513 mm³ | **hở 1 mm** |

- Đổi tên mọi vật và mọi khớp thì từng con số vẫn y nguyên: kết luận không dựa vào tên.
- Hai cột cuối là hai câu hỏi mà phép quét không hỏi. Có đủ cả hai mới phân biệt được bốn dòng. Chúng đo được bằng công cụ sẵn có: một que dò
  đường kính 1 mm đặt trên trục chốt, và mục `pairs.near` của câu trả lời khi tạo mô hình.
- `pairs.near` chỉ liệt kê cặp cách nhau không quá 1 mm. Cặp không có trong danh sách nghĩa là **xa hơn 1 mm**, không phải là “chưa đo” và càng không phải là “đang chạm”.
- `limits.mjs` trả 1 nếu chương trình **không còn** nói như bảng này. Đó có thể là tin tốt: khi ấy phải viết lại mục này.

### Ghi nhận từ trước, chưa thử lại: ca N8

Trạng thái: **HISTORICAL / NOT_RETESTED**.

N8 là nhãn một nhóm phản ví dụ trong một dự án cơ khí khác, chạy trên bản R11. Nó không phải bo mạch và không phải một chuẩn. N8g và N8h là mô hình bốn vật bị bỏ
chốt nối đĩa với con trượt mà ứng dụng vẫn báo PASS. N8i, ở một cụm khác, cho thấy `clearance` và `freedom` vẫn PASS khi mất đường truyền. Tệp gốc của dự án đó không có
ở đây và không được đưa lên kho công khai này.

Phép đo ở trên là **thử tương tự**: cùng kiểu lỗi, cho cùng kiểu kết quả trên bản hiện tại. Nó không tái hiện nguyên trạng N8.

### Chỗ nào chương trình đã có kiểm liên quan

Tầng `contact` của phần bằng chứng đường đi (loại dự án có `target`) báo `joint_apart` khi hai vật bị khai gắn cứng mà không chạm nhau. Tầng đó
**không chạy** cho một mô hình `motion` thường như bốn biến thể trên. Khớp `pin_in_slot` cũng không có phép kiểm nào hỏi chốt có thật hay không.

### Lời cảnh báo đề nghị cho trợ lý AI

Chưa đổi chương trình CAD ở vòng này, và không đổi cổng duyệt. Đề nghị A đưa nguyên văn đoạn sau vào hướng dẫn cho trợ lý (skill hoặc `instructions` của plugin):

> Khi báo kết quả `cad_motion_scan` hay `cad_motion_solve`: PASS nghĩa là các vật đã vẽ không đâm vào nhau và các khớp đã khai giải được. Nó không nói rằng có đủ vật để truyền chuyển động. Trước khi nói một cơ cấu “chạy được”, hãy kiểm từng khớp: có một vật thật nằm ở khớp đó không, và nó có chạm vật nó gắn vào không (`evaluation.pairs.near`). Nếu chưa kiểm, hãy nói rõ là chưa kiểm liên kết truyền lực.

Bản tiếng Anh:

> When you report `cad_motion_scan` or `cad_motion_solve`: PASS means that the parts that were drawn do not run into each other and that the declared joints can be solved. It does not say that the parts are there which carry the motion. Before you call a mechanism working, look at every joint: is there a real part at that joint, and does it touch the part it is fixed to (`evaluation.pairs.near`)? If you have not checked this, say that the load path has not been checked.

Skill của ba plugin ở Mạch Lab `f341869f` đã có nguyên văn bản tiếng Anh, và một câu dặn cho mục 2. Tiện ích `.mcpb` không mang skill nên trợ lý ở tab Chat không đọc được lời này.

LightDock là hộp đứng yên, không có khớp nào, nên mục này không chặn bài LightDock.

## 2. Lệnh hủy tới quá sớm thì bị bỏ qua

**Đo lại được ở đây**, trên bản `de5f00f5`, nối thẳng và qua lớp chuyển tiếp đều vậy.

Trợ lý gọi một công cụ dài (`cad_path_synthesize`, gần 1 giây) rồi hủy (`notifications/cancelled`). Hủy trong khoảng 0–24 ms đầu: lệnh hủy bị bỏ qua, việc vẫn chạy tới cùng và
**một bản nháp được tạo**. Hủy từ 60 ms trở đi: không còn gì lại. Khoảng giữa chưa đo.

- Vì sao: `cad3d-mcp` gửi lệnh hủy song song với lời gọi. Lệnh hủy tới trước khi việc được xếp hàng thì không tìm thấy việc nào để dừng, và không ai nhớ lại.
- Hậu quả: thừa một bản nháp mà người dùng tưởng đã hủy. Không dự án nào bị ghi đè, không gì được duyệt hay lưu mốc.
- Cách tránh: sau khi hủy, gọi `cad_list_projects` trước khi gọi lại.
- Chưa sửa ở vòng này vì bản CAD đang được ghim. Nếu sửa sẽ là một commit riêng ở chương trình CAD, kèm lý do để A kiểm lại.

## 3. Che đường dẫn chỉ bao phần máy tự sinh

- Chữ người dùng gõ, kể cả một đường dẫn trong ghi chú, vẫn tới nhà cung cấp AI. Đó là chủ ý: xem [`agent-view/CONTRACT.md`](agent-view/CONTRACT.md).
- Mục nối thẳng do bản Studio 03 trở về trước ghi vào cấu hình của trợ lý **không** qua lớp che. Xem [`DATA-FLOW-v4.md`](DATA-FLOW-v4.md).
- `workspace.id` là phần đầu mã băm của đường dẫn kho. Ai đoán đúng đường dẫn thì xác nhận được.

## 4. Máy nhiều người dùng

Khi bàn làm việc đang mở, chương trình bất kỳ trên cùng máy đọc và sửa được bản nháp qua `127.0.0.1` mà không cần khóa. Duyệt thì không. Đừng ghi là an toàn trên máy dùng chung.
