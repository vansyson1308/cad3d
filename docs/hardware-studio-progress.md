# Hardware Studio: tiến độ

Tệp này để tiếp tục công việc sau khi mất ngữ cảnh. Mỗi mục ghi điều đã có bằng chứng, cách chạy
lại, và điều chưa xác minh. Cập nhật cùng commit với phần việc nó nói tới.

## Nhánh và PR

| Phần | Nhánh | Nhắm vào | PR |
| --- | --- | --- | --- |
| Plate Studio | `claude/magical-mendel-t3njlk` | `main` | [vansyson1308/cad3d#1](https://github.com/vansyson1308/cad3d/pull/1) |
| B. CAD3D MCP | `claude/cad3d-mcp-plate-studio` | nhánh của PR 1 | [vansyson1308/cad3d#2](https://github.com/vansyson1308/cad3d/pull/2) |
| C. LightDock | `claude/lightdock-light-trace` | nhánh B | [vansyson1308/cad3d#3](https://github.com/vansyson1308/cad3d/pull/3) |

Quy tắc giữ suốt: không thêm tính năng vào PR 1, không force push, không tự merge, không đụng cổng
provenance và dependency (hai mục đó chủ repo quyết định), không đổi kernel khi không có lỗi tái
hiện được. Khi PR nền được squash-merge, chuyển riêng commit mới lên nhánh sạch từ `main`.

## A. PR 1 ở mốc `78f92ec`

Kiểm tra ngày 2026-12-23, lần chạy thứ ba của run 51289055710 (Plate Studio) và 51289055495 (ci).

| Job | Kết quả |
| --- | --- |
| Linux, Windows, wasm, lint, `macos-aarch64 (lib 1/2)` | đạt |
| `plate-studio (macos-latest)`, `macos-aarch64 (lib 2/2)`, `(tests 1/2)`, `(tests 2/2)` | **chưa chạy**: hủy lúc 10:10 UTC, 0 bước, `runner_id` 0 |
| `macos-aarch64 (lib)`, `macos-aarch64 (tests)` | đỏ, vì là job tổng hợp của các job bị hủy ở trên |

Cả ba lần chạy, các job macOS bị hủy đều ghi "The job was not acquired by Runner of type hosted even
after multiple attempts". Đây là GitHub không cấp máy macOS, không phải test đỏ: chưa một bước nào
chạy. Không bấm chạy lại thêm, không đổi workflow để che việc này.

## B. CAD3D MCP cho Plate Studio

### Đã có

- Một chủ duy nhất ghi thư mục dữ liệu. `cad3d-mcp` mở thư mục nếu chưa ai mở, hoặc nối vào bàn làm
  việc đang chạy qua loopback. Khóa cho client cục bộ đổi mỗi lần chạy, chỉ người dùng đọc được.
- 13 công cụ `cad_*`: mười công cụ bắt buộc, thêm `cad_undo`, `cad_compare`, `cad_search`.
- Đề xuất có ID, `baseVersion`, mã nội dung, thay đổi theo từng lỗ; chỉ áp vào đúng phiên bản, đúng
  dự án. Gọi lại không tạo bản sao. Phần đang khóa cần `unlock`, chỉ dùng khi người dùng cho phép.
- Ảnh vẽ từ khối kernel dựng lúc hỏi, có tên lỗ, chỗ lỗi, chú thích, kích thước; tệp PNG mang cùng
  `contentHash` với JSON.
- Chế độ `--read-only`, `--exports-dir`, `--port`, `--time-limit`; hủy hoặc hết giờ thì kernel dừng.

- Trang cập nhật trực tiếp qua `GET /api/changes/MARK`, không tải lại. Nháp bẩn, kể cả ô gõ dở, được giữ; khi hai
  bên cùng sửa thì có so sánh, nhân bản, đưa lên trên, hoặc mở bản mới nhất.
- Sơ đồ luồng ghi và vòng đời dự án: [`apps/cad3d-mcp/docs/luong-ghi.md`](../apps/cad3d-mcp/docs/luong-ghi.md).
- Bằng chứng: [`apps/cad3d-mcp/fixtures`](../apps/cad3d-mcp/fixtures): transcript, ảnh trước và sau, gói R2, phiên
  Claude Code thật.

### Lệnh tái lập, từ thư mục `apps`

```bash
cargo test --locked
```

```bash
cargo build --release --locked
```

```bash
node cad3d-mcp/scenario/r1-r2.mjs scenario-out
```

```bash
node --test plate-studio/e2e/*.test.mjs
```

### Kết quả trên Linux, 2026-12-23

| Kiểm | Kết quả |
| --- | --- |
| `cargo test --locked` | 105 test đạt |
| `cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --all --check` | sạch |
| Test JavaScript của trang | 5 đạt |
| E2E Chromium | 63 mục đạt, gồm hai client MCP và một tab cùng sửa |
| Ca bắt buộc R1, 66, xoay 90°, R2 | đạt; bốn lỗi 1,60233 mm, mép nhỏ nhất 4 mm |
| Claude Code 2.1.357 | phiên thật, AI tự chọn công cụ, tới gói R2 |
| Codex CLI 0.180.0 | nối và gọi được công cụ; chưa có phiên AI vì chưa đăng nhập |

### Test cố tình tạo lỗi

Xoay khi khóa, đi vòng khóa bằng cách quay về mốc cũ hay hoàn tác, đề xuất cũ, đề xuất của dự án khác, xuất bản chưa đạt, xuất với mã nội dung sai, khóa client sai,
hết giờ và hủy giữa chừng, gói bị sửa tay, tệp khác đã có tên của gói, UI sửa giữa đề xuất và áp dụng: đều có test chứng minh bị từ chối và
không ghi gì.

### Chưa xác minh

- Cấu hình trên máy Windows và macOS thật; phiên AI của Codex.
- STEP đọc lại bằng phần mềm khác ngoài springrep.

## C. LightDock và light-trace/v1

### Đã có

- Loại dự án riêng (crate `apps/lightdock`, tệp riêng trong `docks/`), không đụng `PlateSpec`: đế, nắp tháo được, chỗ
  bo mạch, cửa sổ LED, lỗ cảm biến, lỗ đầu cắm. Khối thật từ springrep, STEP từng chi tiết và cả cụm, đọc lại.
- Kiểm giao nhau mọi cặp, khe hở, đường tháo thẳng của nắp, đầu cắm, bo mạch. Kích thước chưa đo mang nhãn minh họa.
- Ba công cụ mới: `cad_create_lightdock`, `cad_import_light_trace`, `cad_light_frame`; các công cụ cũ dùng chung.
- Trang `dock.html`: sửa số liệu, xem thử, áp dụng, mốc, xuất, xung đột; thanh kéo, đồ thị, LED và hai dòng
  trước/sau chạy cùng nhau.
- Hợp đồng ở `apps/lightdock/tests/contracts/light-trace-v1`; `rejected.json` giữ các tệp phải bị từ chối.
- Một lệnh làm hết: [`apps/cad3d-mcp/scenario/lightdock.mjs`](../apps/cad3d-mcp/scenario/lightdock.mjs). Bằng chứng ở
  [`apps/cad3d-mcp/fixtures/lightdock`](../apps/cad3d-mcp/fixtures/lightdock).

### Lệnh tái lập, từ thư mục `apps`

```bash
node cad3d-mcp/scenario/lightdock.mjs lightdock-out
```

```bash
node cad3d-mcp/scenario/lightdock.mjs lightdock-out --trace cad3d-mcp/fixtures/lightdock/mach-lab/light-40-60.json --before cad3d-mcp/fixtures/lightdock/mach-lab/light-50.json
```

```bash
cargo run --release --locked -p plate-studio -- verify cad3d-mcp/fixtures/lightdock/goi-R2.zip
```

### Kết quả trên Linux, 2026-12-23

| Kiểm | Kết quả |
| --- | --- |
| `cargo test --locked` cả workspace | 144 test đạt |
| clippy, `cargo fmt --check` | sạch |
| Kernel, từ thư mục gốc | `cargo test --lib` 1546 đạt; `booleans`, `corner_balls`, `distance`, `grazing`, `imprint` 109 đạt |
| E2E Chromium | 85 mục đạt, 22 mục là của LightDock |
| Ca LightDock với dữ liệu thử | đạt; vướng 76,8 và 57,6 mm³, bằng số tính tay |
| Claude Code 2.1.357 | phiên thật: thấy vướng 76,8 mm³, dời bo mạch, xuất R2, đọc trace của Mạch Lab |
| Ca LightDock với hai trace của Mạch Lab | đạt; mẫu 1, 6, 11 cho tắt, bật, tắt |

### Test cố tình tạo lỗi

Thu vỏ làm thành ăn vào bo mạch; lỗ che đầu cắm; xuất bản còn vướng; đề xuất cũ; agent đánh dấu "đã đo"; gói bị sửa
tay; hơn 20 kiểu trace sai (phiên bản, thiếu mẫu, ngoài miền, hash sai dạng, quá lớn, trường lạ, `true` hay `"1"`
thay số); SHA-256 không khớp; so hai trace khác `samples`.

### Lượt soát lỗi độc lập, 2026-12-23

Một lượt đọc và chạy thử riêng báo 12 chỗ. 11 chỗ có thật, đã sửa kèm test. Chỗ còn lại là tên trùng: hai dự án cùng
loại không trùng được vì ứng dụng tự đánh số, còn một tấm và một LightDock trùng tên thì chương trình trả
`ambiguous` kèm hai id, có test từ trước.

- Kernel nhận nhầm một khối nằm ngoài là nằm trong khi tia đi trúng cạnh lưới (`src/overlap.rs`): bản tốt bị chặn oan.
- Agent quay về mốc cũ, hay hoàn tác, thì bỏ qua được khóa và ngưỡng người dùng vừa đặt. Lỗi này có cả ở tấm, sửa ở PR 2.
- Linh kiện bị agent đổi kích thước vẫn mang dấu "đã đo".
- Bo mạch nằm hẳn ngoài vỏ vẫn đạt; đầu cắm chạm thành từ trong không rút ra được vẫn đạt khi ngưỡng bằng 0.
- Số gõ trong lúc đang lưu bị mất; kết quả soát có lúc thuộc số liệu khác với ô nhập.
- Góc 2,7 mm, trụ cao quá mép hay trụ vừa chạm thành làm bước dựng báo lỗi; `source` dạng khác chữ; `sample` lẻ.

### Hai lỗi chỉ thấy trên Windows, 2026-12-23

CI của Windows đỏ hai lần trên nhánh này, và Linux không thấy lỗi nào trong hai lỗi đó.

- `verify` báo hỏng một gói làm trên Linux: nó so số đo từng chữ số, mà chữ số cuối và chỗ gần nhất giữa hai mặt chạy
  dọc nhau thì mỗi hệ tính ra một khác. Nay số được so theo dung sai ghi trong manifest; chữ, mã, số mặt và kết luận
  vẫn phải trùng hẳn. Có test cho gói từ máy khác và chín kiểu sửa gian.
- Một test lật bit ở chỗ đếm theo độ dài gói, trên Windows rơi vào giờ của một mục ZIP. Test nay kiểm đúng điều gói
  cam kết: đổi một chữ trong tệp nào cũng bị từ chối.

### Tích hợp với Mạch Lab

- Repo `vansyson1308/labwired-core`, [PR 2](https://github.com/vansyson1308/labwired-core/pull/2) ở `a28344bb`. Chỉ
  đọc. Ba fixture golden của hai repo giống nhau từng byte.
- Đã phát hai trace thật của họ (`source: labwired-wasm`). Tệp artifact không tải được vì mạng của phiên làm việc
  chặn kho artifact của GitHub, nên tệp được ghép lại từ những gì lượt CI 51309155409 công bố và chỉ được giữ
  vì **SHA-256 trùng từng tệp**. Chi tiết trong [`fixtures/NOTICE`](../apps/cad3d-mcp/fixtures/NOTICE).
- Hai ứng dụng trao đổi bằng tệp, chưa nối trực tiếp. LightDock không chạy lại firmware; việc đó do lệnh
  `verify:light-trace` của Mạch Lab làm.

### Chưa xác minh

- Kích thước linh kiện thật, in, lắp. Mọi số linh kiện là minh họa.
- STEP đọc lại bằng phần mềm khác ngoài springrep.
- Phiên AI của Codex (chưa đăng nhập).
