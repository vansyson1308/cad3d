# Hardware Studio: tiến độ

Tệp này để tiếp tục công việc sau khi mất ngữ cảnh. Mỗi mục ghi điều đã có bằng chứng, cách chạy
lại, và điều chưa xác minh. Cập nhật cùng commit với phần việc nó nói tới.

## Nhánh và PR

| Phần | Nhánh | Nhắm vào | PR |
| --- | --- | --- | --- |
| Plate Studio | `claude/magical-mendel-t3njlk` | `main` | [vansyson1308/cad3d#1](https://github.com/vansyson1308/cad3d/pull/1) |
| B. CAD3D MCP | `claude/cad3d-mcp-plate-studio` | nhánh của PR 1 | chưa mở |
| C. LightDock | chưa tạo, đi từ nhánh B | nhánh B | chưa mở |

Quy tắc giữ suốt: không thêm tính năng vào PR 1, không force push, không tự merge, không đụng cổng
provenance và dependency (hai mục đó chủ repo quyết định), không đổi kernel khi không có lỗi tái
hiện được. Khi PR nền được squash-merge, chuyển riêng commit mới lên nhánh sạch từ `main`.

## A. PR 1 ở mốc `78f92ec`

Kiểm tra ngày 2026-12-23, lần chạy thứ ba của run 51289055710 (Plate Studio) và 51289055495 (ci).

| Job | Kết quả |
| --- | --- |
| Linux, Windows, wasm, lint, `macos-aarch64 (lib 1/2)` | đạt |
| `plate-studio (macos-latest)`, `macos-aarch64 (lib 2/2)`, `(tests 1/2)`, `(tests 2/2)` | **chưa chạy**, xếp hàng chờ máy |

Hai lần chạy trước, các job macOS này bị hủy với câu "The job was not acquired by Runner of type
hosted even after multiple attempts", 0 bước, `runner_id` 0. Đây là runner không nhận việc, không
phải test đỏ. Không bấm chạy lại thêm.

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

### Lệnh tái lập, từ thư mục `apps`

```bash
cargo test --locked
```

```bash
cargo build --release --locked && node cad3d-mcp/scenario/r1-r2.mjs scenario-out
```

### Còn lại

- [ ] Trang cập nhật trực tiếp, giữ nháp bẩn, so sánh và nhân bản khi xung đột.
- [ ] E2E: hai client MCP và một tab cùng sửa.
- [ ] Thử Claude Code và Codex thật; cấu hình; sơ đồ luồng ghi và vòng đời dự án.
- [ ] Mẫu bằng chứng trong `apps/cad3d-mcp/fixtures`, CI, Draft PR.

## C. LightDock và light-trace/v1

Chưa bắt đầu.
