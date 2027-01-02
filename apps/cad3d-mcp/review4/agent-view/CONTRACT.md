# hsa.agent-view.v1: thứ một host AI được nhận

Bản nháp để hai bên kiểm chéo. Bảng cho máy đọc là [`hsa.agent-view.v1.json`](hsa.agent-view.v1.json);
nơi nào chữ dưới đây khác bảng thì bảng đúng. Ví dụ tự đặt, không có số đo và không có đường dẫn của ai:
[`example/raw-expected.json`](example/raw-expected.json).

## Hai lớp

- **Native**: thứ `cad3d-mcp` và máy chủ của Mạch Lab nói với lớp chuyển tiếp. Giữ nguyên giao thức, giữ nguyên
  test cũ (A03-native so từng byte, theo quy tắc của bộ kiểm v2). Chương trình CAD **không phải đổi**.
- **Agent**: thứ lớp chuyển tiếp ghi ra đầu ra chuẩn cho host đọc. Chỉ khác native ở đúng các dòng trong bảng.

Áp dụng cho mọi đường đi qua lớp chuyển tiếp: plugin, `.mcpb`, và mục nối thẳng do Studio ghi nếu nó gọi lớp
này. Mục cũ gọi thẳng `cad3d-mcp` thì không có lớp nào ở giữa: vẫn là native, phải ghi rõ như vậy.

## Bảng

`content[].text` là JSON nằm trong chuỗi, và `structuredContent` là cùng câu trả lời: mỗi dòng áp cho cả hai.
Con trỏ theo RFC 6901.

| Dòng | Công cụ | Kênh | Con trỏ | Kiểu vào | Phép đổi | Ra |
|---|---|---|---|---|---|---|
| AV01 | `cad_capabilities` | kết quả | `/workspace/folder` | chuỗi | `label` | `<workspace>` |
| AV02 | `cad_capabilities` | kết quả | `/dataFolder` | chuỗi | `label` | `<workspace>` |
| AV03 | `cad_capabilities` | kết quả | `/exportsFolder` | chuỗi | `label` | `<exports>` |
| AV04 | `cad_capabilities` | kết quả | `/workbench/app` | chuỗi hoặc null | `label` | `<app>`; null giữ là null |
| AV05 | `cad_capabilities` | kết quả | `/workbench/startCommand` | chuỗi | `open` | câu cố định, không phải lệnh |
| AV06 | `cad_export_verified` | kết quả | `/artifact/file` | chuỗi | `exported` | `<exports>/TÊN_TỆP` |
| AV07 | `cad_motion_export` | kết quả | `/artifact/file` | chuỗi | `exported` | `<exports>/TÊN_TỆP` |
| AV08 | `cad_*` | lỗi `shut`, `notRunning`, `notFound` | `/error/workspace/folder` | chuỗi | `label` | `<workspace>` |
| AV09 | `cad_*` | lỗi `notRunning` | `/error/startCommand` | chuỗi | `open` | câu cố định |
| AV10 | `cad_*` | lỗi `notRunning` | `/error/recovery` | chuỗi | `places` | chỗ đã biết thành nhãn |
| AV11 | `cad_*` | lỗi `shut` | `/error/message` | chuỗi | `diagnostic` | như `places`, còn đường dẫn lạ thì thay cả câu |
| AV12 | `cad_*` | lỗi `exportsFolder` | `/error/message` | chuỗi | `diagnostic` | như trên |
| AV13 | `lab_*` | lỗi dạng chữ, không phải JSON | cả đoạn | chuỗi | `places` | chỗ đã biết thành nhãn |
| AV14 | `studio_connection_status` | kết quả | `/say` | chuỗi hoặc vắng | `diagnostic` | như AV11 |
| AV15 | mọi công cụ | lỗi JSON-RPC | `/message` | chuỗi | `diagnostic` | như AV11 |
| AV16 | mọi công cụ | lỗi JSON-RPC | `/data` | bất kỳ hoặc vắng | `diagnostic` | từng chuỗi bên trong |
| AV17 | — | thông báo | `/message` | chuỗi hoặc vắng | `places` | chỗ đã biết thành nhãn |
| AV18 | — | thông báo | `/data` | bất kỳ hoặc vắng | `places` | từng chuỗi bên trong |
| AV19 | `cad_*` | lỗi `notFound` | `/error/recovery` | chuỗi | `advice` | câu cố định `otherStore`, khi lời gốc có `workspace.folder` |
| AV20 | `cad_*` | lỗi `shut` | `/error/recovery` | chuỗi | `advice` | câu cố định `notOpened`, khi lời gốc có `workspace.folder` |

## Phép đổi, nói cho đủ

- **Chỗ đã biết** là ba nhóm thư mục: kho (`workspace.folder` của câu native), thư mục xuất (`exportsFolder`), và ứng
  dụng (gốc bản đang cài, bộ công cụ nối, thư mục nhà của Studio). Thay chuỗi dài trước, vì thư mục xuất
  nằm trong kho và kho nằm trong nhà.
- Bốn cách viết phải nhận ra: như gốc, `\` thành `/`, `\` nhân đôi như trong JSON, và `/` rồi mã hóa phần trăm như
  trong địa chỉ `file:`.
- Sau chỗ đó không được là chữ, số, `_` hay `-`: `…\cad2` không phải `…\cad`.
- `open` là câu cố định, không ghép từ nhãn. `"<app>" --data-dir "<workspace>"` là **sai**: trông như một
  lệnh, mà AI có thể đem chạy.
- `diagnostic`: sau khi thay chỗ đã biết mà vẫn khớp `anyPath` thì thay **cả câu** bằng câu cố định. Chỉ dùng cho câu do
  máy viết. Không dùng cho `notFound`, `badInput` hay lỗi của `lab_*`, vì trong đó có chữ người dùng gõ.
- `advice`: lời khuyên gốc bảo AI đọc hoặc so `workspace.folder`. Ở lớp này chỗ đó là nhãn, nên AI sẽ xin người dùng dán
  đường dẫn vào chat. Câu thay thế bảo so **hai mã**: `workspace.id` với mã kho, `workbench.run` với mã phiên, trên trang
  kết nối của Studio. Chỉ thay khi lời gốc có đúng chữ `workspace.folder`; lời khác giữ nguyên. Do bên A đề nghị.

## Không được đổi

| Thứ | Vì sao |
|---|---|
| `workspace.id` | 16 chữ số đầu của SHA-256 của đường dẫn. Không đọc ngược ra đường dẫn được, nhưng ai đoán đúng thì xác nhận được: rủi ro còn lại, thấp. Nó **không** phải bằng chứng cùng một kho |
| `workbench.run` | Bằng chứng đúng phiên. So ở máy với `run` của `GET /api/meta` |
| Mã dự án, phiên bản, `contentHash`, `sha256`, mã gói | Lần gọi sau phải khớp với thứ đã xem |
| `url`, `lightdockUrl`, `digitUrl`, `modelUrl`, mọi `page` | Người dùng duyệt ở đó. Chỉ chấp nhận `http://127.0.0.1:CỔNG/…`; không ai tự mở |
| Tên, ghi chú, nguồn, nhãn do người gõ, **kể cả khi giống đường dẫn hoặc giống nhãn** | Thiết kế không bị sửa. Đổi chữ này là lỗi `OVER_MASKED` |
| `text` của `lab_export_trace`, `lab_export_segment_trace` | Có `sha256` đi kèm; sai một byte thì CAD không nhận vết |
| Ảnh | Cùng base64 |
| Số đo, trạng thái duyệt, giới hạn, `notChecked`, `scope`, `stored` | Là nội dung của câu trả lời |

## Từng byte của `content[].text`

Ngoài các đoạn trong bảng, chuỗi `text` phải giống native **từng byte**: thứ tự khóa, khoảng trắng, cách viết số.
`JSON.parse` rồi `JSON.stringify` biến `80.0` thành `80`; phép kiểm gọi đó là `RESPELLED`. Cách làm đơn giản: đọc JSON
để biết giá trị, rồi thay đúng đoạn chuỗi của giá trị đó trong `text` gốc. `structuredContent` so theo giá trị,
vì nó đi qua bộ đọc JSON của host.

Được phép khác: `milliseconds` và `tookMs` (vẫn là số), `workbench.servedByThisProcess` (vẫn là boolean). Được phép thêm vào `_meta` của
kết quả: `hardware-studio/server` và `hsa.agent-view/profile` = `hsa.agent-view.v1`. Mọi khóa khác là `FIELD_ADDED`.

## Ngoài phạm vi, nói thẳng

- **Chữ người dùng tự gõ** vẫn tới nhà cung cấp AI, kể cả khi họ gõ đường dẫn. Hồ sơ này chỉ che thứ máy tự sinh.
- **Đầu ra lỗi chuẩn** (stderr) có thư mục kho và thư mục xuất. Host có thể ghi nó vào nhật ký của host. Không phải kênh AI đọc, nhưng là
  một rủi ro riêng.
- **Mục cũ gọi thẳng `cad3d-mcp`**: không được che.
- AI không nêu được tên thư mục nữa. Muốn so hai kho, người dùng so mã kho và mã phiên trong Studio (AV19, AV20).
- Chạy tại máy không có nghĩa là nội dung không tới nhà cung cấp AI.

## Cách chấm

```bash
node --test apps/cad3d-mcp/review4/tests/oracle.test.mjs
```

[`oracle.mjs`](../oracle.mjs) tính câu trả lời phải có từ câu native và bảng này, không dùng dòng mã nào của lớp chuyển tiếp.
Mã lỗi: `PATH_LEFT` che thiếu, `OVER_MASKED` che quá tay, `WRONG_LABEL` sai giá trị thay thế, `CHANGED` đổi nội dung,
`FIELD_MISSING`, `FIELD_ADDED`, `LENGTH`, `TYPE`, `PICTURE`, `RESPELLED`.
