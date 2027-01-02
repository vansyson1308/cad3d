# Dữ liệu đi đâu

Tài liệu này nói phần CAD, các công cụ của Mạch Lab và công cụ tình trạng trả về những gì, để lại gì trên máy, và đề nghị che gì ở lớp plugin.
Mỗi câu dưới đây dựa trên lượt gọi thật của [`dataflow.mjs`](dataflow.mjs) trên một kho tạm. Bảng từng công cụ nằm ở `TOOLS.md` mà lệnh đó viết
ra; số đo đầy đủ nằm ở `dataflow.json` cạnh nó. Chạy lại lệnh khi đổi bản CAD hoặc đổi plugin.

## Hai chặng khác nhau

```text
kho trên máy ── máy chủ MCP ── plugin ── ứng dụng AI (host) ──▶ nhà cung cấp AI
└────────────── ở lại trên máy ──────────────────┘             └ theo chính sách của ứng dụng đó
```

- **Chặng trong máy.** Hai máy chủ chạy trên máy người dùng. Trong cả lượt đo, chúng chỉ mở và nhận kết nối ở `127.0.0.1`; máy chủ Mạch Lab không mở
  kết nối nào. Không thấy telemetry. Phép đo này làm trên Linux; trên Windows theo thẻ W-06 trong [`TEST-CARDS.md`](TEST-CARDS.md).
- **Chặng ra ngoài.** Mỗi câu trả lời của công cụ đi vào ứng dụng AI. Ứng dụng đó có thể gửi nguyên câu trả lời, kể cả hình và lỗi, cho nhà cung cấp
  của nó để mô hình đọc. Bộ kiểm không nhìn thấy và không kiểm soát được chặng này.

Vì vậy **không được viết "dữ liệu không rời khỏi máy"**. Câu đúng là:

> Dự án được lưu và tính trên máy này. Phần mà trợ lý đọc qua công cụ, gồm tên, kích thước, hình vẽ và lỗi, được ứng dụng AI bạn đang dùng xử lý theo chính sách của ứng dụng đó.

## Những gì có trong câu trả lời

| Loại | Ở đâu | Có cần cho trợ lý không |
|---|---|---|
| Kích thước, vật liệu, kết quả kiểm, contentHash, phiên bản | Hầu hết công cụ | Cần: đó là việc của công cụ |
| Tên dự án, ghi chú, tên mốc do người dùng đặt | `name`, `draft.note`, `recentChanges[].what`, `revisions[]` | Cần để gọi đúng dự án. Người dùng nên biết điều này |
| Hình vẽ thiết kế | `cad_preview`, `cad_light_frame`, `cad_digit_frame` | Cần để xem. Có đường không gửi hình: `stateOnly` ở hai công cụ khung hình |
| **Đường dẫn đầy đủ trên máy** | `cad_capabilities`: `workspace.folder`, `dataFolder`, `exportsFolder`, `workbench.app`, `workbench.startCommand`. `cad_export_verified`: `artifact.file`. Lỗi `notFound` và `notRunning` | **Không.** Trên Windows đường dẫn thường chứa tên tài khoản |
| Địa chỉ trang trong máy | `page`, `approval.page`, `workbench.*Url`, lỗi `approval_required` | Cần để đưa người dùng tới trang. Địa chỉ này chỉ mở được trên chính máy đó |
| Mã phiên, mã kho, mã dự án | `workbench.run`, `workspace.id`, `project` | Cần để biết có cùng phiên. Không phải khóa: biết mã này không mở được gì |
| Tên của client đã ghi | `recentChanges[].by`, `revisions[].by`, lỗi `conflict` | Có ích: nói ai vừa sửa. Là tên ứng dụng, không phải tên người |
| Giờ sửa, giờ lưu | `savedAt`, `recentChanges[].at` | Có ích |

Không thấy trong câu trả lời nào: khóa của trang (`app.key`, ca D09) và tên máy. `approval.key` không sinh ra trong lượt đo, nên chưa được kiểm. Riêng
`cad_list_projects` trả tên **mọi** dự án trong kho, kể cả dự án trợ lý không được nhờ.

Mô tả của `cad_capabilities` mời trợ lý gọi nó đầu tiên, nên đường dẫn đi ra ngay từ đầu gần như mọi cuộc trò chuyện.

## Những gì để lại trên máy

| Chỗ | Nội dung |
|---|---|
| `docks`, `digits`, `projects`, `models` trong kho | Mỗi dự án một tệp. Có tên, ghi chú, lịch sử sửa và tên client đã ghi |
| `proposals` | Đề xuất đang chờ. **`cad_propose` khai là chỉ đọc nhưng có ghi ở đây**: dự án, phiên bản và contentHash giữ nguyên, đề xuất thì được nhớ |
| `traces`, `segment-traces` | Đúng từng byte của trace đã nhập |
| `exports` | Hồ sơ đã xuất. Tên tệp mang tên dự án |
| stderr của `cad3d-mcp` | Đường dẫn kho, đường dẫn xuất, địa chỉ trang, mã kho. Nhiều host lưu dòng này vào nhật ký của họ, và nhật ký đó hay được đính kèm khi báo lỗi |
| stderr của Mạch Lab | Một dòng, không có đường dẫn |

Kho nằm ngoài ứng dụng. Gỡ plugin hoặc gỡ ứng dụng không xóa kho.

## Ai trên máy đọc được

- Trang chỉ nghe ở `127.0.0.1`: máy khác trong mạng không vào được. Trang web lạ mở trong trình duyệt bị từ chối, mã `foreign`.
- **Chương trình bất kỳ đang chạy trên cùng máy đọc và sửa được bản nháp qua trang, không cần khóa**, kể cả chương trình của một tài khoản khác. Lời
  duyệt thì cần phiên của trang: gửi thẳng bị từ chối với mã `notThePage`. Việc này chỉ đúng khi bàn làm việc đang mở.
- Trên Linux, tệp trong kho theo umask của hệ thống, thường là ai trên máy cũng đọc được.
- Đây là giới hạn đã nêu từ trước ở `docs/backlog.md` của Plate Studio: bản này dành cho máy một người dùng. **Đừng ghi là an toàn trên máy dùng chung.**

## Đề nghị cho lớp plugin

Đều làm được ở lớp plugin, không đổi giao thức R11, không đổi `cad3d-mcp`. Hàm `masked` trong [`mask.mjs`](mask.mjs) là bản thử: nó giữ nguyên từng trường và
kiểu dữ liệu, chỉ thay phần chữ. Ca D08 giữ điều đó với câu trả lời thật, test `held.test.mjs` giữ với đường dẫn Windows và câu trả lời kiểu R11.

| Việc | Vì sao |
|---|---|
| 1. Thay năm đường dẫn trong `cad_capabilities` bằng `<kho>`, `<kho>/exports`, `<ứng dụng>` | Trợ lý không mở tệp bằng đường dẫn đó. Người dùng cần thì đã có nút mở thư mục trên trang |
| 2. `artifact.file` chỉ giữ `<kho>/exports/<tên tệp>` | Tên tệp đủ để chỉ cho người dùng |
| 3. Trong lời của lỗi, thay thư mục kho và thư mục ứng dụng bằng nhãn | Lỗi cũng là câu trả lời và cũng đi tới nhà cung cấp |
| 4. Bỏ đường dẫn khỏi dòng stderr mà plugin chuyển tiếp cho host | Nhật ký của host hay được gửi đi khi báo lỗi |
| 5. Nói rõ trong mô tả và README rằng tên dự án, kích thước và hình đi vào ứng dụng AI | Người dùng quyết định trước khi hỏi, không phải sau |

**Ba điều phải giữ khi che:**

- Không thêm `workbench.run` vào câu trả lời của R11 và không bỏ nó ở bản mới. Thiếu thì để thiếu: người so phiên dựa vào đó để trả `UNKNOWN`.
- Không đụng `workspace.id`, `contentHash`, `version`, mã dự án, `page`. Các ca X02, X03 và A05 dựa vào chúng.
- **Ca A03 sẽ đỏ sau khi che**, vì nó đòi câu trả lời qua plugin giống nối thẳng từng byte. Đó là đúng việc của ca ấy. Khi A làm lớp che, B sẽ ra bản kiểm nhận
  danh sách trường được phép khác; tới lúc đó đừng nới A03 bằng tay và đừng bỏ nó.

Nơi so phiên không được dùng `workspace.folder` đã che để kết luận cùng kho. Bảng so phiên của v2 vốn không dùng trường này.

## Công cụ của Mạch Lab

| Đã thấy | Đề nghị |
|---|---|
| 13 công cụ không có `title` | Thêm tiêu đề. Host hiện tiêu đề khi xin phép người dùng; thiếu thì người dùng thấy `lab_run_axis` |
| Không trả đường dẫn, địa chỉ hay tên người dùng | Giữ nguyên |
| Không để lại tệp nào trong kho CAD, không mở kết nối nào | Giữ nguyên |
| Mọi công cụ khai chỉ đọc, và lượt đo không thấy điều gì trái lại | Giữ nguyên |

## Công cụ tình trạng `studio_connection_status`

Ca H05 của runner ghi lại câu trả lời của nó có những loại trường nào, ở `facts.statusTool` trong `result.json` của từng host.
Một điều cần A xem lại: khi Claude Desktop đã được bộ cài nối trực tiếp, plugin đứng yên và chỉ còn công cụ này, **kể cả khi plugin đang chạy trong một host
khác** như Codex hay Antigravity, nơi chưa có công cụ nào. Ở Claude Desktop thì đúng; ở host khác người dùng sẽ thấy một plugin trống. Xem `caution` ở ca X16.

## Chưa đo được ở đây

- Ứng dụng AI thật gửi gì cho nhà cung cấp, giữ bao lâu, có dùng để huấn luyện không. Phải đọc chính sách của từng ứng dụng vào ngày nộp.
- Kết nối mạng của hai máy chủ trên Windows (thẻ W-06), hai tài khoản Windows (W-10), bản MSIX (W-15).
- Các tài liệu của ba danh mục mà B đã đọc ngày 30/12/2026 không nêu yêu cầu nào về việc che trường. Bảng đề nghị trên là của B, không phải yêu cầu của nhà cung cấp.
