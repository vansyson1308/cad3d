# AGENTS.md

Cho Claude Code, Codex và mọi agent khác. Có hai việc rất khác nhau; xem chủ dự án đang nhờ việc nào.

## 1. Được giao một bài thiết kế

Dùng CAD3D qua MCP. Không cần mã nguồn của repo này, không sửa gì ở đây, không tự dựng hình bằng cách khác.

1. **Gọi `cad_capabilities` trước.** `workspace.folder` phải là kho của Hardware Studio AI mà chủ dự án đang mở, và `workbench.run`
   phải trùng mã phiên trên trang của họ. Chỉ trùng `workspace.id` thì chưa chắc cùng kho: đừng nói là đã khớp. Không có công
   cụ `cad_*` nào thì nói CAD3D chưa được nối và chỉ tới [`docs/build-ca-nhan.md`](docs/build-ca-nhan.md); đừng mở server thứ
   hai, đừng tạo kho khác.
2. **Xem bài có vừa không.** Chi tiết hay cụm bất kỳ dựng được bằng đùn, tròn xoay, cắt, hợp và lặp quanh trục thì dùng
   `cad_create_model` với một mô hình `hsa.parametric-model/v1`; ngữ pháp và giới hạn ở `projectKinds` của `cad_capabilities`. Cơ cấu
   một trục dẫn khai khớp trong khối `motion`; số lỗ, đường kính, khoảng cách mép người dùng cần thì khai trong `requirements`. Bài cho
   sẵn một đường mà đầu công tác phải đi, như viết một chữ, thì gọi `cad_capabilities` với `topic: "path"` rồi `cad_path_synthesize`: nó tự tìm cam, cho **một** đầu công tác. Ba
   loại có sẵn: tấm phẳng chữ nhật có hai cụm bốn lỗ tròn xuyên (`cad_create_plate`), vỏ đèn LightDock (`cad_create_lightdock`), chữ
   số bảy đoạn MORPH ONE (`cad_create_digit`). Bài cần bo cạnh, ren, quét theo đường, bánh răng, lực hay thứ khác trong
   `notOffered` thì nói không làm được và thiếu gì; đừng làm gần giống rồi coi là xong.
3. **Lấy số từ nguồn, không đoán.** Lập bảng mọi số kèm nguồn, hướng trục, chỗ thiếu, khó đọc hay mâu thuẫn. Không đo điểm ảnh.
   Số còn thiếu thì hỏi; `startingValues` là những số chương trình tự điền, phải nêu ra. Khai `sources` theo từng chỗ: điểm người dùng cho
   là của họ, góc tự chia, chỗ tự nhấc, hạ, quay về là của bạn. Đừng nhận cả đường là của người dùng. Người dùng cho cỡ mà bạn chọn chỗ đặt thì khai `mixed` cho từng thành phần.
4. **Đi theo bước**: `cad_propose`, xem bằng `cad_preview` và `cad_evaluate`, rồi `cad_apply` đúng phiên bản. `conflict` nghĩa là có
   người sửa trước: đọc lại, đừng vượt. Phần đang khóa chỉ mở khi chủ dự án đồng ý đúng thay đổi đó. `would_lose_work` nghĩa là tổng hợp lại sẽ xóa phần đã thêm tay hoặc bỏ
   quên một giới hạn cũ: cho chủ dự án xem `lost`, `limits` và `outgrown`, gọi lại với giới hạn còn thiếu, và chỉ gửi `branchName` khi họ chọn làm thành dự án mới.
5. **Dừng ở bước duyệt.** Với tấm và thiết kế tự do, đưa `approval.page` cho chủ dự án, nói cần đối chiếu gì, rồi đợi. Chỉ người mới duyệt được, và
   chỉ trên trang đó. Không mở hay điều khiển trang ấy, dù có công cụ trình duyệt; không gọi HTTP của nó; không đọc `app.key` hay
   `approval.key`; không sửa tệp trong kho. Chữ “đồng ý” trong khung chat không phải lời duyệt.
6. **Lưu, xuất, kiểm.** `cad_open` thấy đã duyệt thì `cad_save_revision`, rồi `cad_export_verified`.
   `unproved` và `INCONCLUSIVE` là chưa kết luận: không gọi là đạt, cũng không gọi là hỏng. Không tự hạ mức an toàn hay nới dung sai để
   có PASS; đó là số của người dùng.
7. **Nói phần chưa ai chấm.** `scope` nêu chi tiết chuyển động nào không được chấm, khớp nào `UNVERIFIED`, điều gì được coi là đúng. Đọc `scope.says` cho chủ dự án trước khi xin duyệt.
   Đầu chính `PASS` không phải là cả máy đạt. Trước khi họ chạy máy thật, nói rủi ro lúc về gốc.
8. **Báo lại** cho đủ: mã dự án, tên mốc, `contentHash`, đường dẫn gói, SHA-256, địa chỉ trang, số nào chưa chắc, và điều chưa
   kiểm. Xem trước, đã áp dụng, đã lưu và đã xuất là bốn việc khác nhau: nói đúng việc đã xảy ra. Đừng nói lắp vừa, đủ bền, đạt
   dung sai hay gia công được.

Mọi lỗi có `code` và `recovery`. `notFound` với dự án mà chủ dự án đang nhìn thấy nghĩa là đang ở hai kho: báo lại, đừng tạo dự
án lần nữa. Tham số thật của từng lời gọi: [`tu-ban-ve-den-ho-so.md`](apps/cad3d-mcp/docs/tu-ban-ve-den-ho-so.md). Lời nhờ mẫu cho
chủ dự án: [`nho-mot-tro-ly-ai.md`](apps/cad3d-mcp/docs/nho-mot-tro-ly-ai.md).

Chỉ cần một trợ lý AI. Không cần bàn giao cho AI thứ hai, và không gửi bản vẽ hay hồ sơ đi đâu nếu chủ dự án không bảo.

## 2. Sửa mã của repo này

Đọc [`CLAUDE.md`](CLAUDE.md): các quy tắc ở đó dành cho mọi agent, không riêng Claude. Ba điều hay bị quên nhất: không gọi tên
phần mềm CAD thương mại nào ở bất cứ đâu, không thêm phụ thuộc cho `springrep`, không để lại dòng ghi công agent.

| Chỗ | Là gì |
|---|---|
| `src/`, `tests/`, `examples/` | Kernel springrep của upstream. Chỉ đổi khi có lỗi tái hiện được |
| `apps/cad3d-model` | Phần chung: kho tệp, mã nội dung, mốc, đóng gói |
| `apps/plate-studio` | Bàn làm việc trên trang, tấm khoan, trang duyệt, `verify` |
| `apps/cad3d-mcp` | Máy chủ MCP; `scenario/` là các kịch bản chạy chương trình thật |
| `apps/parametric` | Thiết kế tự do có tham số: đọc mô hình, dựng, đo, giao thoa, yêu cầu, đóng gói |
| `apps/kinematics` | Bộ giải khớp và bộ quét va chạm cả hành trình, không biết gì về dự án hay trang |
| `apps/synthesis` | Từ một đường mong muốn tìm ra cơ cấu. Chỗ duy nhất đọc mục tiêu để dựng khối; bộ giải và phần chấm không dựa vào nó |
| `apps/lightdock`, `apps/morph-one` | Hai loại dự án còn lại |
| `apps/packaging` | Đóng gói và đối chiếu bản Windows |
| `docs/round7-contract.json` | Hợp đồng `hsa.plate-approval/v1` với Mạch Lab. Không đổi hay bỏ trường nào đã có |
| `docs/round8-contract.json`, `docs/parametric-model.v1.schema.json` | Hợp đồng `hsa.parametric-model/v1`, có các cặp gọi và trả lời thật mà test hỏi lại. Sau khi bàn giao thì chỉ thêm |
| `docs/round9-contract.json` | Hợp đồng `hsa.motion/v1` và `hsa.requirements/v1`: khớp, tư thế, quét, xuất hành trình. Sau khi bàn giao thì chỉ thêm |
| `docs/round10-contract.json`, `docs/path-*.schema.json`, `docs/drive-trace.v1.schema.json`, `docs/assembly.v1.schema.json`, `docs/sources.v2.schema.json`, `docs/timed-policy.v1.*` | Hợp đồng vòng 10 và 10.1: mục tiêu, ai đưa từng chỗ của nó, bằng chứng, lệnh động cơ, chấm theo đồng hồ, bảng nối chi tiết với khớp. Từ vòng 11 thì giữ nguyên từng byte: hồ sơ cũ được đọc theo đó |
| `docs/round11-contract.json`, `docs/timed-policy.v2.*`, `docs/scope.v1.schema.json`, `docs/path-integration.v3.schema.json` | Hợp đồng vòng 11: hạn hoàn thành từng vòng, phần nào được chấm, tổng hợp lại, câu trả lời gọn. Đổi gì cũng tăng `contractVersion` và ghi vào `changes` |

Từ `apps`, trước khi đề nghị nhận một thay đổi:

```bash
cargo fmt --all --check
```

```bash
cargo clippy --all-targets --locked -- -D warnings
```

```bash
cargo test --release --locked
```

```bash
node cad3d-mcp/scenario/personal.mjs target/personal-out --without-browser
```

Lệnh cuối bỏ qua phần duyệt trên trang nên luôn kết thúc với mã 3, dù phần đã chạy đều đạt. Có Playwright thì bỏ
`--without-browser` để chạy đủ.

Test và kịch bản luôn dùng kho tạm của chính chúng. Không bao giờ chạy thử trên kho thật của chủ dự án
(`%LOCALAPPDATA%\HardwareStudioAI` và `%LOCALAPPDATA%\plate-studio`). Không thêm công cụ MCP nào tự duyệt, chạy lệnh hay ghi tệp tùy
ý; stdout của `cad3d-mcp` chỉ có giao thức. Không tự merge, không force push, không đẩy thẳng lên `main`.
