# Hardware Studio: tiến độ

Tệp này để tiếp tục công việc sau khi mất ngữ cảnh. Mỗi mục ghi điều đã có bằng chứng, cách chạy
lại, và điều chưa xác minh. Cập nhật cùng commit với phần việc nó nói tới.

## Nhánh và PR

| Phần | Nhánh | Nhắm vào | PR |
| --- | --- | --- | --- |
| Plate Studio | `claude/magical-mendel-t3njlk` | `main` | [vansyson1308/cad3d#1](https://github.com/vansyson1308/cad3d/pull/1) |
| B. CAD3D MCP | `claude/cad3d-mcp-plate-studio` | nhánh của PR 1 | Draft, số ghi ở lần cập nhật sau |
| C. LightDock | chưa tạo, đi từ nhánh B | nhánh B | chưa mở |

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

Chưa bắt đầu.
