# Dữ liệu đi đâu, bản v4

Áp dụng cho CAD `de5f00f595e10316ffdb23b2a177d6b7601e3614` và Studio `f76a1389758ae2e17c192ec6f69406940008bb30`, lớp nối ở `f341869fd741e3a8dfb8b326d788374d69f62df3`. Bản v3 vẫn ở
[`../review/DATA-FLOW.md`](../review/DATA-FLOW.md). Tài liệu này là phần B đưa cho A để A điền hồ sơ. Nó không phải chính sách riêng tư.

Cột “Biết từ đâu” có ba mức: **đo** (chạy thật trên kho tạm), **mã** (đọc mã nguồn đúng SHA trên, chưa chạy thử), **chưa biết**.

## Câu được viết và câu không được viết

- Không viết: “dữ liệu không rời khỏi máy”, “mọi đường dẫn đều được che”.
- Viết được: “Dự án được lưu và tính trên máy này. Phần mà trợ lý đọc qua công cụ, gồm tên, kích thước, hình vẽ và lỗi, được ứng dụng AI bạn đang dùng xử lý theo chính sách của ứng dụng đó. Đường dẫn do Studio tự sinh được thay bằng nhãn trước khi tới ứng dụng AI, trên các đường nối do bản này ghi.”

## Bốn rủi ro lộ đường dẫn, tách riêng

| Rủi ro | Có gì | Ai đọc được | Tình trạng | Ca kiểm |
|---|---|---|---|---|
| **1. Native** | `cad3d-mcp` trả đường dẫn thật ở `workspace.folder`, `dataFolder`, `exportsFolder`, `workbench.app`, `startCommand`, `artifact.file` và một số lỗi | Tiến trình đứng ngay sau nó: Studio, lớp chuyển tiếp | Chủ ý giữ nguyên. Studio cần đường dẫn thật | A03-native, A04-native |
| **2. Cấu hình cũ** | Mục nối thẳng do Studio 03 trở về trước ghi vào cấu hình của trợ lý chạy thẳng `cad3d-mcp` | Ứng dụng AI, rồi nhà cung cấp AI | **Không được che.** Studio 04 nhận ra, ghi nhãn và mời đổi; người dùng phải đồng ý | R12, X05 |
| **3. Thứ AI nhận** | Câu trả lời, lỗi, thông báo, tên tệp đã xuất | Ứng dụng AI, rồi nhà cung cấp AI | Che theo `hsa.agent-view.v1` trên đường plugin, `.mcpb`, Codex STDIO và mục nối thẳng do 04 ghi | A03-agent, A04-agent, V01–V04 |
| **4. Nhật ký** | stderr của máy chủ, nhật ký phiên của Studio, nhật ký cài | Ứng dụng AI có thể lưu stderr. Nhật ký Studio nằm trên máy | stderr qua lớp chuyển tiếp đã che. Nhật ký **trên máy** vẫn có đường dẫn thật, vì chúng để người dùng đọc | V02 |

Số 4 cần nói rõ khi hỗ trợ: tệp trong `phien-…/logs` có đường dẫn kho, nên đừng mời người dùng gửi nguyên thư mục đó. Báo cáo do lệnh Doctor in ra thì viết là không có đường dẫn (mã, chưa đo).

## Đọc và ghi

`<nhà>` là `%LOCALAPPDATA%\HardwareStudioAI`; `<kho>` là `<nhà>\workspaces\v1\cad`.

### Phần CAD

| Dữ liệu | Ở đâu | Ai ghi, khi nào | Đi tới AI? | Giữ bao lâu | Biết từ đâu |
|---|---|---|---|---|---|
| Dự án: tên, ghi chú, kích thước, mốc, lời duyệt, tên ứng dụng đã sửa | `<kho>\docks`, `digits`, `projects`, `models`, mỗi dự án một tệp | Công cụ ghi, trang Studio | Có, phần mà công cụ được gọi trả về. `cad_list_projects` trả tên **mọi** dự án | Tới khi người dùng xóa. Hoàn tác nhớ tối đa 100 bước | đo; số 100: mã `store.rs` |
| Đề xuất đang chờ | `<kho>\proposals\*.json` | `cad_propose`, dù công cụ khai chỉ đọc | Có | Mỗi loại giữ 200 đề xuất gần nhất | đo; số 200: mã `proposal.rs` |
| Tín hiệu đã nhập | `<kho>\traces`, `segment-traces` | `cad_import_light_trace`, `cad_import_segment_trace` | Có, từng mẫu khi được hỏi | Tới khi người dùng xóa | đo |
| Hồ sơ đã xuất: STEP, DXF, CSV, ảnh, bản kê | `<kho>\exports`, tên tệp mang tên dự án | `cad_export_verified`, `cad_motion_export` | Tên tệp, cỡ và mã băm: có. Nội dung tệp: không | Tới khi người dùng xóa | đo |
| Kết quả quét chuyển động | Bộ nhớ của bàn làm việc | `cad_motion_scan` | Có | Mất khi đóng; nhớ tối đa 16 lượt | hợp đồng vòng 9 |
| Khóa của trang | `<kho>\app.key` | Khi mở bàn làm việc | Không. Không câu trả lời nào có khóa | Xóa khi đóng đàng hoàng. Bị tắt ngang thì còn lại, lần mở sau thay | đo phần đóng đàng hoàng; phần tắt ngang: mã |
| Cổng, khóa kho | `<kho>\app.port`, `app.lock` | Khi mở | Số cổng: có, trong địa chỉ `127.0.0.1` | Còn lại sau khi đóng, không có nội dung riêng tư | đo |
| Dòng chẩn đoán | stderr | Khi mở: phiên bản, thư mục kho, thư mục xuất, địa chỉ trang, mã kho | Không vào câu trả lời. Ứng dụng AI có thể lưu | Do ứng dụng AI quyết định: **chưa biết** | đo |

### Phần Studio và lớp nối

| Dữ liệu | Ở đâu | Đi tới AI? | Giữ bao lâu | Biết từ đâu |
|---|---|---|---|---|
| Bản vẽ PNG người dùng đưa vào | `<nhà>\workspaces\v1\ban-ve`, mỗi ảnh một thư mục | **Khi người dùng tự đưa thư mục đó cho trợ lý** | Tới khi người dùng xóa; không thấy mã tự xóa | mã `drawings.mjs` |
| Bản vẽ nào thuộc dự án nào | `<nhà>\workspaces\v1\lien-ket.json` | Không | Như trên | mã |
| Kết quả kiểm hồ sơ, tín hiệu gốc | `<nhà>\workspaces\v1\kiem-ho-so.json`, `trace-goc`; bản sao hồ sơ trong `ho-so-kiem` | Không | Nhớ 200 gói; tệp thì không thấy mã tự xóa | mã `evidence.mjs` |
| Nhật ký phiên | `<nhà>\phien-…\nhat-ky.txt` và `phien-…\logs\*.txt` | Không | Tới khi người dùng xóa. **Có đường dẫn thật** | mã `start.mjs`, `session.mjs` |
| Nhật ký cài | `<nhà>\nhat-ky-cai` | Không | 20 tệp gần nhất | mã `main.mjs` |
| Trạng thái cài | `<nhà>\ca-nhan.json` | Không | Tới khi gỡ | mã `place.mjs` |
| Bản sao cấu hình trợ lý và kho | `<nhà>\sao-luu\<lúc>`, chỉ tài khoản này đọc được | Không | Tới khi người dùng xóa. **Có thể có khóa của công cụ khác** | mã `place.mjs` |
| Phiếu cửa nối: giờ, loại cửa, tên trợ lý | `<nhà>\cua-noi\<PID>.json` | Không | Xóa khi đóng; bỏ đi khi quá 90 giây không ai chạm | đo ở ca X17, mã |
| Biên nhận của lệnh `hardware-ai-studio-mcp` | `<nhà>\bin\bien-nhan.txt`: tên và mã băm, không có dữ liệu người dùng | Không | Tới khi gỡ | đo ở ca X04 |
| Trang báo không mở được | `%TEMP%\hardware-studio-loi.html`, có thể có đường dẫn trong lời lỗi | Không | Tới khi Windows dọn thư mục tạm | mã `start.mjs` |
| Mô phỏng của Mạch Lab | Bộ nhớ của tiến trình | Có, khi công cụ được gọi | Mất khi đóng | đo ở v3 |

### Bên nhận ngoài máy

| Bên nhận | Nhận gì | Biết từ đâu |
|---|---|---|
| Ứng dụng AI và nhà cung cấp của nó | Tham số và kết quả của mỗi lượt gọi: tên, kích thước, nhận xét, tín hiệu, ảnh, địa chỉ `127.0.0.1`, mã kho, mã phiên | Nội dung tới ứng dụng: đo. Từ ứng dụng ra ngoài: **không nhìn thấy từ đây** |
| Tác giả Studio, tác giả phần CAD | Không gì. Không thấy telemetry; hai máy chủ chỉ dùng `127.0.0.1` | đo trên Linux ở v3 (`strace`); trên Windows: chưa đo |

## Những gì vẫn tới AI, có chủ ý

- **Chữ người dùng gõ**, kể cả một đường dẫn trong tên hay ghi chú của dự án. Che chữ này là sửa thiết kế của họ.
- `workspace.id`, 16 chữ số đầu mã băm của đường dẫn kho. Không đọc ngược được, nhưng ai đoán đúng đường dẫn thì xác nhận được.
- `workbench.run`, mã của lần mở bàn làm việc. Biết mã này không mở được gì.
- Địa chỉ `http://127.0.0.1:CỔNG/…`, để người dùng mở đúng trang mà duyệt.

## Chỗ chưa biết, A hoặc chủ dự án điền

| # | Câu hỏi | Vì sao B không trả lời được |
|---|---|---|
| 1 | Từng ứng dụng AI lưu câu trả lời và stderr ở đâu, bao lâu, có dùng để huấn luyện không | Phải đọc chính sách của từng hãng vào ngày nộp |
| 2 | Kết nối mạng của Studio, launcher và hai máy chủ trên Windows desktop | B chỉ đo trên Linux; CI là Windows Server |
| 3 | Bản MSIX của ứng dụng AI, hay máy ảo của Cowork, thấy `<nhà>` nào | Chưa có host thật nào ở phía B |
| 4 | Gỡ Studio thì mục trong cấu hình trợ lý còn không, trên máy có cả bản 03 lẫn 04 | Chỉ đo ở mức bộ cài trên hồ sơ tạm |
| 5 | Quyền đọc thực tế của `<kho>` trên máy có hai tài khoản Windows | Chưa có máy hai tài khoản |
| 6 | Nơi đặt trang tải có giữ nhật ký truy cập không | Chưa chọn nơi đặt |

## Đối chiếu với bảng dữ liệu của A

Bảng `apps/connect/submissions/shared/data-map.en.md` ở `f341869f` khớp với những gì B đo hoặc đọc được. Bốn chỗ B nêu là còn thiếu ở `3e8bc562` nay đã có trong bảng:

1. `workspaces\v1\ban-ve` và `lien-ket.json`: ảnh do người dùng đưa vào. Đây là dữ liệu nhạy cảm nhất sau dự án.
2. `workspaces\v1\kiem-ho-so.json`, `trace-goc` và bản sao trong `ho-so-kiem`.
3. Nhật ký phiên **có đường dẫn thật**, gồm cả stderr nguyên bản của máy chủ CAD. Hồ sơ nay dặn người dùng đọc lại trước khi gửi cho ai.
4. `%TEMP%\hardware-studio-loi.html` khi ứng dụng không mở được.

Một đường nữa do A tự tìm thấy ở `3e8bc562`: lệnh Verify của bộ cài in câu để người dùng dán vào chat, và câu đó có đường dẫn kho thật. Từ `f341869f` câu chỉ mang mã kho 16 ký tự hoặc bảo trợ
lý đọc mã ra. Đường này đi qua tay người dùng, không qua lớp `hsa.agent-view.v1`, nên phép chấm của B không thấy được nó. B đã đọc mã mới, chưa chạy riêng một phép kiểm.
