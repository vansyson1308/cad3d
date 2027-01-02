# Đường về `main`: đề xuất

**Đã được duyệt và làm ở CONNECT-07**: [`docs/connect-07-integration.md`](../../../docs/connect-07-integration.md) ghi việc đã làm, khác gì với đề xuất này, và cách gỡ từng nhóm. Phần dưới giữ nguyên như lúc đề xuất.

Mọi số ở đây đọc bằng git và API ngày 2026-12-31, lúc nhánh 06 ở `05cf2b8b6cf919173e30114a0b0cb8aabc096bc3`. Trước khi bắt đầu phải đọc lại: ai đẩy thêm một commit là số đổi. Đây là một việc riêng, **không** đi qua nhánh 04 và không đi qua PR xem xét 05+06.

## Hiện trạng

| | |
|---|---|
| `main` | `8d83a7c4c439da43a594cc2c40150588430a01b6` |
| `feature/connect-04-cad-review` | `75a2e85ac0892d656531fff26a448d14e49c9039`, hơn `main` **285** commit, `main` không có commit nào mà nhánh này thiếu |
| Trong đó | **250** commit nền tới R11 (`80f0cbc4`) và **35** commit CONNECT |
| `main` → 04 | 667 tệp, +184497 −30 |
| R11 → 04 | 138 tệp, +20045 −56 |
| 04 → 05 | 2 commit: `434e8225` (bản sửa hủy, 18 tệp, +1480 −111) và `3fe64f72` (bộ kiểm bản 5, 22 tệp, +2804) |
| 05 → 06 | chỉ bộ kiểm, tài liệu, một workflow; `apps/*/src` không đổi một byte |
| Nhánh STEM trong repo này | **không có** |

285 commit này **chưa có người thứ hai nào đọc**. Đẩy hết vào `main` một lần là gộp mã chưa duyệt.

## Bốn PR cũ

Cả bốn là nháp, chưa merge, xếp chồng nhau. Đầu của cả bốn đều là tổ tiên của nhánh 04, nên không có gì trong chúng bị thiếu ở 04.

| PR | Nền | Đầu | Commit mới so với tầng dưới | Kiểm trên GitHub ở đầu nhánh |
|---|---|---|---|---|
| #1 | `main` | `78f92ec6` | 3 | 28 đạt, 2 hỏng, 4 bị hủy |
| #2 | PR 1 | `b9b6451e` | 6 | 28 đạt, 2 hỏng, 4 bị hủy |
| #3 | PR 2 | `17266c57` | 20 | 30 đạt, 2 hỏng, 3 bị hủy |
| #4 | PR 3 | `3d98521e` | 22 | 28 đạt, 2 hỏng, 4 bị hủy |

Đã mở các job đỏ ra đọc. Ở mỗi PR, hai job "hỏng" là hai cổng gom của macOS và chỉ báo lại rằng các phần macOS bị bỏ giữa chừng. Xem kỹ PR 1: phần `lib 2/2` và `plate-studio (macos-latest)` bị hủy sau 15 phút **mà chưa có bước nào chạy**, tức là không
nhận được máy macOS. Đó không phải lời chứng rằng mã chạy được trên macOS: ở bốn PR này macOS là **chưa chạy đủ**. Còn đỏ thì chưa merge.

## Vì sao không squash và không rebase

Gói đã giao ghim CAD bằng SHA: `80f0cbc4`, `de5f00f5`, và nay `434e8225`. Rebase, cherry-pick hay squash đều tạo SHA mới, còn SHA đã ghim sẽ không nằm trong `main`. Vì vậy:

- Đưa vào bằng **merge commit**, để mọi SHA đã ghim vẫn là tổ tiên của `main` và dựng lại được.
- Nếu buộc phải cherry-pick, thì đó là một runtime **mới**: ghim lại, dựng lại, chạy lại mọi cổng. Không dùng lại kết quả của SHA cũ.
- Không xóa nhánh nào đang giữ SHA đã ghim. Trước khi dọn nhánh, đặt nhánh lưu trữ trỏ đúng SHA đó.

## Đề xuất

Một nhánh mới từ `main`, ví dụ `integration/r11-connect`. Đi từng tầng, mỗi tầng một lần đọc. Các tầng là đúng các mốc đã có nên không phải tạo lại commit nào:

| Tầng | Tới | Commit | Tệp, dòng | Đọc gì trước |
|---|---|---|---|---|
| 0 | hai commit nhân `7c2daaf`, `517ce64` | 2, nằm trong tầng 3 | `src/overlap.rs` +193, `tests/overlaps.rs` +386 | **Đọc riêng.** Đây là thay đổi duy nhất trong nhân hình học |
| 1 | `78f92ec6` | 3 | 60, +13451 | Workbench đầu tiên |
| 2 | `b9b6451e` | 6 | 69, +10653 −846 | Máy chủ MCP |
| 3 | `17266c57` | 20 | 104, +13056 −569 | LightDock, dấu vết ánh sáng |
| 4 | `3d98521e` | 22 | 86, +9058 −559 | Chữ số bảy thanh |
| 5 | `51fcfc20` | 48 | 107, +13090 −967 | Kho dùng chung |
| 6 | `bb2e5b8c` | 41 | 141, +15468 −1208 | Cổng duyệt |
| 7 | `1dd12284` | 13 | 60, +4118 −244 | |
| 8 | `1ee64189` | 25 | 115, +20963 −299 | Mô hình tham số |
| 9 | `7627a277` | 53 | 117, +33962 −552 | Chuyển động |
| 10 | `e8ae2bde` | 7 | 148, +19356 −550 | Tổng hợp cơ cấu |
| 11 | `913135ab` | 5 | 71, +6873 −461 | |
| 12 | `80f0cbc4` | 7 | 96, +11416 −731 | R11: hết phần nền |
| 13 | `de5f00f5` | 8 | trong đó 1 commit đổi chương trình | CONNECT-01, 02 |
| 14 | `434e8225` | 28 | trong đó 1 commit đổi chương trình | CONNECT-03, 04 và bản sửa hủy |
| 15 | đầu nhánh 06 | bộ kiểm và tài liệu | không đổi chương trình | CONNECT-05, 06 |

Hai commit nhân không tách được khỏi tầng 3 mà giữ nguyên SHA. "Đọc riêng" là đọc diff của đúng hai commit đó, không phải đưa vào riêng.

## Phải quyết trước khi bắt đầu

1. **Workflow.** Bảy workflow có sẵn của `main` không đổi. Sáu workflow mới: `plate-studio.yml` chạy cho mọi PR đụng `apps/**`; `cad3d-win-x64.yml`, `connect.yml`, `connect-review.yml`, `connect-cancel.yml`, `connect-proof.yml` chỉ chạy trên các nhánh nêu tên hay khi bấm tay. Sau khi vào `main`, năm tệp sau không
   còn tự chạy ở đâu nữa. Phải chọn: để bấm tay, hay cho chạy trên nhánh `integration/*`.
2. **Bài soát phiên bản nhân** (`semver.yml`) sẽ chạy vì `src/overlap.rs` đổi.
3. **Phát hành.** Merge mã không phải là duyệt phát hành. `release.yml` chỉ chạy bằng tay và không được bấm trong việc này. Bộ cài vẫn `RC_INTERNAL`.

## Quay lại

Trước mỗi tầng ghi SHA của `main`. Hỏng thì `git revert -m 1` đúng merge commit của tầng đó. Không ép đẩy. Dữ liệu trong kho của người dùng không phụ thuộc `main`: bản cài ghim SHA riêng.
