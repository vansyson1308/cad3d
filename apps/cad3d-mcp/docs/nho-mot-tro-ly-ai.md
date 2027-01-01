# Nhờ một trợ lý AI làm trọn việc

Chọn **một** trong ba cách. Cách nào cũng đi trọn từ ảnh bản vẽ tới hồ sơ R1, R2 và cho cùng loại hồ sơ:

| Cách | Cần có | Không cần |
|---|---|---|
| Claude Code | Claude Code đã đăng nhập, hai máy chủ MCP | Codex CLI |
| Codex CLI | Codex CLI đã đăng nhập, hai máy chủ MCP | Claude Code |
| Thao tác tay | Plate Studio | Trợ lý AI nào |

Không có bước chuyển giao giữa hai trợ lý. Mở cả hai trên cùng một kho vẫn được, nhưng đó là lựa chọn thêm. Cách
khai báo máy chủ MCP ở [README](../README.md#claude-code); máy chủ của Mạch Lab chỉ cần cho bước 4.

## Phần của bạn: duyệt số

Trợ lý AI đọc ảnh và điền số. Người chịu trách nhiệm về các số đó là bạn, nên chưa có bạn duyệt thì chương trình không
lưu mốc và không xuất hồ sơ, dù ai gọi. Khi trợ lý AI đưa địa chỉ trang duyệt:

1. Mở địa chỉ đó trong trình duyệt của máy này.
2. Chọn đúng ảnh bản vẽ đã đưa cho trợ lý AI. Không có bản vẽ thì đánh dấu **Không có bản vẽ, số được nhập tay**.
3. So từng số với bản vẽ. Cột **Nguồn** cho biết số do ai đưa vào. “Mặc định, chưa ai nhập” là số của chương trình,
   không phải của bản vẽ: đánh dấu xác nhận từng giá trị, hoặc bảo trợ lý AI sửa.
4. Bấm **Duyệt**, rồi nói với trợ lý AI là đã duyệt.

Đổi một số, đổi ảnh hay đổi góc xoay thì phải duyệt lại. R1 đã duyệt vẫn là R1. Trả lời “đồng ý” trong khung chat
không thay cho nút này, và trợ lý AI không có công cụ nào để tự duyệt.

Duyệt ở đây là “các số này đúng với nguồn”. Đó không phải duyệt gia công: chương trình không kết luận lắp vừa, đủ bền
hay đạt dung sai.

## Giao một bài mới

Mở Hardware Studio AI trước, rồi mở trợ lý AI đã nối. Đính kèm ảnh bản vẽ nếu có, và gửi đoạn này sau khi điền chỗ trong ngoặc:

> Dùng CAD3D thiết kế giúp tôi: [chi tiết, cụm hay cơ cấu gì; dùng vào việc gì].
> Số đã biết: [kích thước, bước lỗ, đường kính, chiều dày; đơn vị mm].
> Khoảng vật liệu ít nhất phải còn: giữa hai lỗ [ ] mm, từ lỗ tới mép [ ] mm, theo [quy tắc của ai].
> Được phép đổi: [ ]. Không được đổi: [ ].
> Kiểm `cad_capabilities` trước và cho tôi biết đang ở kho nào. Lập bảng mọi số kèm nguồn, hỏi tôi số còn thiếu, đừng đoán. Cho xem
> bản nháp rồi đợi tôi duyệt trên trang. Duyệt xong thì lưu mốc, xuất hồ sơ, kiểm lại và báo mã dự án, đường dẫn gói, SHA-256 và điều
> chưa kiểm.

CAD3D làm được: tấm chữ nhật phẳng với hai cụm bốn lỗ tròn xuyên, vỏ đèn LightDock, chữ số MORPH ONE, chi tiết và cụm bất kỳ dựng bằng đùn, tròn xoay,
cắt, hợp và lặp quanh trục, có hoặc không có khớp, và cơ cấu cam một trục cho một đường mong muốn. Bài cần bo cạnh, ren, bánh răng, lực hay độ bền thì trợ lý AI phải
nói là chưa làm được, không ép vào loại gần giống.

### Khi bài là một đường cần đi

> Tôi cần một cơ cấu một trục đưa đầu công tác đi theo đường này: [vẽ hoặc tả các nét, kích thước mm]. Giữa hai nét phải nhấc lên ít nhất [ ] mm, hết một vòng thì về
> đúng chỗ đầu. Lệch cho phép: [ ] mm. Số nào tôi chưa cho thì bạn chọn, nhưng phải nói rõ là bạn chọn. Cho tôi xem bản nháp, chỗ lệch nhiều nhất, và những phần
> chưa ai chấm, rồi đợi tôi duyệt trên trang.

Trước khi duyệt, đọc ba thứ trên trang: ai đưa từng điểm và từng góc, đường giải ra lệch bao nhiêu, và mục phần **chưa ai chấm**. Chương trình chỉ chấm **một** đầu công tác. Chi tiết phụ thêm trên cùng
trục được vẽ và quét va chạm, nhưng nó đi có đúng ý không thì bạn phải tự xem. Trợ lý AI đề nghị tổng hợp lại một dự án có phần thêm tay thì chương trình từ chối, trừ khi bạn chọn
làm thành dự án mới; dự án cũ được giữ nguyên.

**Trước khi chạy máy thật:** lúc tìm công tắc gốc, trục quay từ một chỗ không ai biết, nên đầu công tác có thể đi xuyên qua mặt làm việc. Bỏ vật và dụng cụ ra trước.

## Bốn lời nhờ mẫu, trên HS-06

Gửi lần lượt, mỗi lần một đoạn. Bước 1 kèm ảnh bản vẽ. Bước 2 mở trong **phiên mới** của cùng trợ lý AI; thay `[ID]`
bằng mã dự án dạng `p-…` nhận được ở bước 1.

**Bước 1**

> Hãy dùng hai MCP của Hardware Studio AI, chỉ đọc ảnh tôi cung cấp và làm việc trong kho thử đang chọn. Đọc kích thước, ghi rõ số nào chưa chắc hay chưa được cho. Không tự đoán. Tạo dự án tấm mới khi đủ dữ liệu, hiển thị bản nháp và kết quả kiểm hình học. Đợi tôi duyệt trên app. Sau khi app xác nhận đã duyệt, lưu R1, xuất hồ sơ, kiểm lại rồi trả ID dự án, mã băm và đường dẫn hồ sơ. Nếu bị chặn, báo đúng lý do.

**Bước 2**

> Dùng MCP mở dự án [ID] và kiểm tra R1. Chỉ tăng chiều dày 2 mm. So sánh, hiển thị bản nháp và chờ tôi duyệt lại trên app. Khi đã được duyệt, lưu và xuất R2. Xác minh hồ sơ, đối chiếu các lỗ và chứng minh R1 còn nguyên.

**Bước 3 trên HS-06**

> Thử dời tâm cụm B đến X = 16 mm và Y = 10 mm. Chỉ xem trước, chưa áp dụng. Nêu cặp lỗ bị ảnh hưởng và xác nhận R2 còn nguyên.

**Bước 4**

> Trên một dự án chữ số riêng, dùng Mạch Lab mô phỏng 808619 rồi chuyển tín hiệu sang CAD3D qua MCP. Cho xem kết quả trong app và báo mẫu sai khi thử đảo một bit trên bản sao tín hiệu.

## Làm tay, không có trợ lý AI

1. Mở `plate-studio`. Kho trống thì trang hỏi bắt đầu từ đâu: chọn **Tạo dự án mới** hoặc mở tệp JSON. **Mở dự án
   mẫu** chỉ để làm quen.
2. Nhập các số theo bản vẽ, xem hình và các chỗ báo lỗi.
3. Mở trang duyệt từ dòng **Duyệt số liệu**, chọn ảnh hoặc đánh dấu nhập tay, rồi duyệt.
4. **Lưu mốc**, đặt tên, **Xuất hồ sơ**. Nút **Mở thư mục** mở đúng nơi có tệp ZIP.
5. Đổi chiều dày, duyệt lại, lưu và xuất R2.

Kiểm một gói bất cứ lúc nào, kể cả gói người khác gửi:

```bash
plate-studio verify goi.zip
```

## So hai trợ lý AI cho công bằng

Mỗi lượt một kho trống của riêng nó, cùng hai chương trình, cùng tùy chọn, cùng ảnh. Đặt theo mã lượt chạy, ví dụ:

```text
D:\thu\2026-12-25-a\claude-code\cad
D:\thu\2026-12-25-a\codex-cli\cad
```

Mỗi trợ lý AI chỉ được khai báo với kho của nó, và trang cũng phải mở đúng kho đó:

```powershell
plate-studio --data-dir D:\thu\2026-12-25-a\claude-code\cad
```

- Trước khi chạy, trong lúc cả hai đang mở, so **mã phiên** trên trang (kho trống hiện sẵn, kho có dự án thì bấm tên dự án) với
  `workbench.run` mà trợ lý AI đọc từ `cad_capabilities`. Khác nhau là đang ở hai kho. Chỉ cùng mã kho (`workspace.id`) thì chưa đủ.
- Chỉ đưa cho trợ lý AI ảnh và đoạn lời nhờ của bước đang làm. Không đưa trang này, đáp án, mã nguồn, nhật ký cũ hay
  kết quả của trợ lý kia.
- Giới hạn trợ lý AI ở việc đọc ảnh và gọi MCP. Một chương trình chạy được lệnh bất kỳ hay điều khiển được trình duyệt
  dưới tên bạn thì làm được mọi thứ bạn làm được, kể cả bấm nút duyệt; chương trình này không ngăn nổi điều đó.
- So từng tâm lỗ, đường kính, khối, DXF và CSV theo nghĩa. Mã SHA-256 của hai tệp ZIP thì khác nhau, vì trong đó có mã
  dự án và giờ lưu.
- Ghi báo cáo riêng, sau khi đã đóng cả hai lượt.
