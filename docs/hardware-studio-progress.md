# Hardware Studio: tiến độ

Tệp này để tiếp tục công việc sau khi mất ngữ cảnh. Mỗi mục ghi điều đã có bằng chứng, cách chạy
lại, và điều chưa xác minh. Cập nhật cùng commit với phần việc nó nói tới.

## Nhánh và PR

| Phần | Nhánh | Nhắm vào | PR |
| --- | --- | --- | --- |
| Plate Studio | `claude/magical-mendel-t3njlk` | `main` | [vansyson1308/cad3d#1](https://github.com/vansyson1308/cad3d/pull/1) |
| B. CAD3D MCP | `claude/cad3d-mcp-plate-studio` | nhánh của PR 1 | [vansyson1308/cad3d#2](https://github.com/vansyson1308/cad3d/pull/2) |
| C. LightDock | `claude/lightdock-light-trace` | nhánh B | [vansyson1308/cad3d#3](https://github.com/vansyson1308/cad3d/pull/3) |
| E. MORPH ONE | `claude/morph-one` | nhánh C | [vansyson1308/cad3d#4](https://github.com/vansyson1308/cad3d/pull/4) |
| F. Desktop Preview 0.1 | `claude/desktop-preview` | chưa mở PR, xem mục F | |
| G. Từ bản vẽ tới hồ sơ | `claude/round6-shared-projects` | từ nhánh F, không mở PR | |
| H. Nguồn số và người duyệt | `claude/round7-approval` | từ nhánh G, không mở PR | |
| I. Bản cá nhân 7.1 | `claude/round7-approval` | tiếp trên nhánh H, không mở PR | |
| J. Vòng 7.2, sau mốc bàn giao | `claude/round7-2` | từ nhánh H ở `bb2e5b8c`, không mở PR | |
| J. Thí nghiệm một thanh | `claude/one-bar-bench` | từ nhánh H ở `bb2e5b8c`, tháo bỏ được, không mở PR | |
| K. Vòng 8, thiết kế tự do | `claude/round8-parametric` | từ nhánh J ở `1dd12284`, không mở PR | |
| L. Vòng 9, khớp và chuyển động | `claude/round9-motion` | từ nhánh K ở `1ee64189`, không mở PR | |
| M. Vòng 10, từ đường tới cơ cấu | `claude/round10-inverse` | từ nhánh L ở `7627a277`, không mở PR | |
| N. Vòng 10.1, nguồn từng đoạn | `claude/round10-1-proof` | từ nhánh M ở `e8ae2bde`, không mở PR | |
| O. Vòng 11, bản cá nhân | `claude/round11-personal` | từ nhánh N ở `913135ab`, không mở PR | |
| P. CONNECT-01, phần CAD | `feature/connect-01-cad` | từ nhánh O ở `80f0cbc4`, chỉ thêm phép kiểm và tài liệu, không mở PR | |
| Q. CONNECT-02, phần CAD | `feature/connect-02-cad` | từ nhánh P ở `076ca5b5`, không mở PR | |
| R. CONNECT-03 tới 06, phần CAD | `feature/connect-03-cad-review` … `feature/connect-06-*` | nối tiếp nhánh Q; `434e8225` sửa lỗi hủy sớm, sau đó chỉ có phép kiểm | [vansyson1308/cad3d#5](https://github.com/vansyson1308/cad3d/pull/5) chỉ so 04 với 06 |
| S. CONNECT-07, đưa về `main` | `integration/connect-06` | từ `main`, nhận từng nhóm qua PR; hai lỗi của chương trình được sửa, runtime `3f1e7031` | [ghi ở đây](connect-07-integration.md) |

Quy tắc giữ suốt: không thêm tính năng vào PR 1, không force push, không tự merge, không đụng cổng
provenance và dependency (hai mục đó chủ repo quyết định), không đổi kernel khi không có lỗi tái
hiện được. Khi PR nền được squash-merge, chuyển riêng commit mới lên nhánh sạch từ `main`.

## Nhật ký thay đổi

Mới nhất ở trên. `CHANGELOG.md` ở gốc là nhật ký của kernel springrep, không phải của ứng dụng.

### CONNECT-02, chưa vào cặp nào

- **Hai trợ lý ở hai kho mà vẫn bị coi là một.** Mã kho (`workspace.id`) tính từ đường dẫn, và hai thư mục khác nhau có thể mang cùng đường dẫn. Nay so bằng mã phiên: `workbench.run` trong
  `cad_capabilities` và “Mã phiên” trên trang, trong lúc cả hai bên đang mở. Chi tiết ở [mục Q](#q-connect-02-phần-cad).

### Vòng 11, Hardware Studio AI Personal 1.0, ứng viên nội bộ

Đã sửa:

- **Trễ cả giây mà vẫn được gọi là đạt.** Luật chấm theo đồng hồ của vòng 10.1 cho lệch một xung ở biên vòng, nên xung cuối đến trễ bao lâu cũng qua khi đầu đứng yên. `hsa.timed-policy/v2` đòi
  mỗi vòng xong trong hạn: trễ không quá một chu kỳ bước cộng một nhịp đồng hồ; và trục không được mất bước nào. Bản v1 giữ nguyên để đọc hồ sơ cũ.
- **Tổng hợp lại xóa phần thêm tay.** Nay bị từ chối với `would_lose_work` kèm danh sách; cơ cấu mới chỉ thành một dự án khác khi người dùng chọn.
- **Gói vòng 10 sát ngưỡng bị từ chối vì câu chữ.** `verify` so số, trạng thái, góc, nguồn và mã; câu giải thích khác chữ thì được kể ra, không làm hỏng kết luận.
- **Gói làm trên Linux bị `verify` trên Windows từ chối**, có từ vòng 9. Hai hệ chọn khác nhau giữa những góc tốt như nhau. Nay mỗi lựa chọn khác được giải, đo hay chứng minh lại đúng ở đó, và được kể ở
  `otherChoices`. [Cách kiểm](round11-results.md#gói-làm-trên-hệ-điều-hành-khác).
- Chín lỗi do lượt soát cuối của chính vòng này tìm ra, [từng cái một](round11-results.md#chín-lỗi-do-lượt-soát-cuối-tìm-ra).
- Bộ kiểm độc lập dùng `cadquery-ocp` 8.0.1.2.0 thay bản đã bị rút. Chỉ CI và người sửa mã cần nó.

Mới:

- `scope` (`hsa.scope/v1`): đầu nào được chấm, phần nào chưa, khớp nào `UNVERIFIED`, điều gì được coi là đúng, ở công cụ, trang, bảng duyệt và `verify`.
- `setting`: đầu công tác ở mặt nào, to bao nhiêu, mặt làm việc ở đâu. Rủi ro khi về gốc được nói sẵn.
- `brief` cho `cad_open`, `cad_propose`, `cad_apply`, `cad_undo`, `cad_motion_solve`, `cad_motion_scan`, `cad_path_check`; nguồn `mixed` cho cỡ của người dùng và gốc do AI chọn.

Không đổi: dạng tệp trong kho, dạng gói, API duyệt, mọi hợp đồng từ vòng 7 tới vòng 10.1.

### Vòng 10.1

Ai đưa từng chỗ của mục tiêu; tọa độ thật ở lưới góc bất kỳ; tóm tắt gọn; chấm theo đồng hồ. Mục [N](#n-vòng-101-nguồn-từng-đoạn-và-bằng-chứng-kiểm-lại-được).

### Vòng 10

Từ đường mong muốn tới cơ cấu cam một trục; duyệt tách khỏi kết luận. Mục [M](#m-vòng-10-từ-đường-mong-muốn-tới-cơ-cấu-một-trục).

### Vòng 9

Khớp, bộ giải, quét va chạm cả hành trình. Mục [L](#l-vòng-9-khớp-cơ-khí-và-kiểm-tra-chuyển-động-2026-12-26).

### Vòng 8

Thiết kế tự do có tham số. Mục [K](#k-vòng-8-dựng-chi-tiết-tự-do-có-tham-số-2026-12-25).

### Vòng 7 và 7.1

Nguồn của từng số, trang duyệt, bản cá nhân. Mục [H](#h-vòng-7-nguồn-của-từng-số-và-lời-duyệt-của-người-2026-12-24) và [I](#i-bản-cá-nhân-71). Trước đó: các mục A tới G.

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

### Lượt soát độc lập

Một lượt đọc mã riêng, không biết trước kết luận nào, đưa ra 11 phát hiện. Cả 11 đã sửa, mỗi cái có test:

| Phát hiện | Cách sửa |
| --- | --- |
| Soát chữ số có thanh rộng và mỏng mất từ 3 tới 22 giây, có ca tạo mới vượt hạn 120 giây, và giữ hàng đợi của mọi dự án | Khe giữa hai vùng quét đo trên mặt cắt qua trục; bằng phép đo thẳng ở 214/214 chữ số ngẫu nhiên, lệch nhiều nhất 1,2 × 10⁻¹⁴ mm. Tạo chữ số dùng lại lần soát trước khi lưu. Lâu nhất nay khoảng 4 giây |
| Câu báo va chạm chỉ kể khoảng góc của một cách lật (70° tới 110°), trong khi cách khác đụng từ 45° | Gộp cả bốn cách lật, kể số tư thế và khoảng góc |
| `cad_digit_frame` trả "không đụng gì" cho chữ số không dựng được khối | `met` là `null`, kèm lý do |
| Trên màn hình thấp, có nút không chạm tới được | Sửa bố cục; có sẵn ở LightDock nên sửa từ nhánh PR 3. Thử ở 8 cỡ màn hình |
| Bề rộng ảnh công cụ nói nhận được, từ 1430 tới 2000, lại bị từ chối | Giới hạn 1428, có test vẽ đúng cỡ đó |
| Agent hoàn tác một bước đổi ngưỡng thì bị từ chối kèm lời khuyên không làm được | Mã `stepLocked`, và nói đúng việc làm tiếp |
| Kéo thanh góc lâu thì trình duyệt có thể từ chối đổi địa chỉ, kết quả đứng yên. Chỉ giả lập, chưa thử Firefox hay Safari | Đổi địa chỉ nhiều nhất hai lần mỗi giây; bị từ chối thì trang vẫn chạy |
| Góc lẻ bị làm tròn khi hiện và khi mở lại từ địa chỉ | Hiện và giữ đúng góc; dừng khi đang phát thì về độ chẵn |
| "Đang soát…" không bao giờ hết khi số liệu không dựng được khối | Nói là chưa có khối để soát góc này |
| Ảnh chỉ kể bốn va chạm mà không nói còn nữa | Kể các chỗ nặng nhất, ghi còn bao nhiêu |
| Danh sách các cặp tự đóng khi kéo góc | Giữ trạng thái mở |

Khi viết test cho chúng còn thấy hai lỗi nữa, cũng đã sửa: dải mẫu bị bóp còn 6 px trên điện thoại nằm ngang, và dải mẫu cuộn lệch
khỏi mẫu đang xem. CI Windows của `be8a475` đỏ vì test chụp trang khi trang còn đang chuyển sang trace mới; `91efe28` cho test
chờ xong rồi mới chụp.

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
- STEP đọc bằng phần mềm nào khác ngoài springrep và Open CASCADE (mục D).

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

### Tích hợp với Mạch Lab, vòng 3

- Repo `vansyson1308/labwired-core`, [PR 2](https://github.com/vansyson1308/labwired-core/pull/2) ở `a28344bb`. Chỉ
  đọc. Ba fixture golden của hai repo giống nhau từng byte.
- Đã phát hai trace thật của họ (`source: labwired-wasm`). Tệp artifact không tải được vì mạng của phiên làm việc
  chặn kho artifact của GitHub, nên tệp được ghép lại từ những gì lượt CI 51309155409 công bố và chỉ được giữ
  vì **SHA-256 trùng từng tệp**. Chi tiết trong [`fixtures/NOTICE`](../apps/cad3d-mcp/fixtures/NOTICE).
- Hai tệp đó mang mã engine `dc9c72ee…` của bản wasm do CI của họ dựng. Bản dựng tại chỗ ở mục D có mã engine khác,
  nên SHA-256 của trace cũng khác; mã ELF và mã bo mạch thì trùng.
- Vòng 3 chỉ trao đổi bằng tệp. Hai máy chủ MCP nối trực tiếp là việc của mục D.

### Chưa xác minh

- Kích thước linh kiện thật, in, lắp. Mọi số linh kiện là minh họa. Cách đo:
  [`do-linh-kien.md`](../apps/lightdock/docs/do-linh-kien.md).
- Phiên AI của Codex (chưa đăng nhập).

## D. Vòng QC 4 cho LightDock, 2026-12-23

Mọi số dưới đây đo trên Linux x86_64 với bản dựng sẵn ở `8967f04`. Commit sau đó trên nhánh này chỉ sửa tài liệu,
`step_check.py`, bố cục trang trên màn hình thấp và cách trang đọc link; e2e đã chạy lại sau mỗi lần sửa trang.

### Các cặp SHA đã nối thật

Hai máy chủ MCP thật, mỗi bên một tiến trình, nói qua stdio. Engine wasm dựng tại chỗ, SHA-256 `4d3b9306…`.

| CAD3D | LabWired | Kịch bản | Kết quả |
| --- | --- | --- | --- |
| `17d37d3` | `e56552c` | kịch bản QC gửi kèm vòng 4, không sửa | đạt |
| `8967f04` | `e56552c` | `labwired.mjs` và kịch bản QC | đạt |
| `8967f04` | `0a0bfdd` | `labwired.mjs`, kịch bản QC, và `integration:real` của LabWired | đạt cả ba |

`labwired.mjs` đọc 22 trạng thái, 22 ảnh từ máy chủ, 22 ảnh từ trang. Hai preset cho kết quả khác nhau đúng ở mẫu 2,
4, 7, 9. Đèn được đọc bằng điểm ảnh trong vùng LED tính từ số liệu vỏ: 637 điểm trong ảnh của máy chủ, 112 trên trang.

| Trace | SHA-256 | ELF |
| --- | --- | --- |
| 50/50 | `d41a7908789d676d524066e2a2f4040e60ad4bcdb7acf4f6206b928126b7a182` | `30ac6256…` |
| 40/60 | `999a2902c7200d03f0c0323dd3924b5dfaf1bce4560203b22f2f2903792eb2f4` | `026ce3e1…` |

- Bảy thứ đóng thế đều bị bắt: LED tô cố định sáng hay tối, ảnh của mẫu khác, câu trả lời của mẫu khác, của firmware
  khác, của dự án khác, LED của trang tô sai dưới chữ đúng.
- Lật một bit rồi tính lại mã băm: CAD3D nhận và hiện đúng tệp đó, vì mã băm chỉ nói tệp còn nguyên. `lab_verify_trace`
  chạy lại firmware và báo sai ở mẫu 7. Đây là cách chia việc đã định, không phải lỗ hổng chưa xử lý.
- Thiếu máy chủ LabWired, thiếu `cad3d-mcp`, hay gặp máy chủ đóng thế thì mã thoát khác 0. Không có trạng thái "bỏ qua".
- Kéo nhanh thanh mẫu 1 → 11 → 7 trong khi câu trả lời cũ về muộn: trang vẫn ở mẫu 7.
- Phép thử này không nằm trong CI bắt buộc của hai repo.

### Kiểm lại hai lần sửa kernel ở `src/overlap.rs`

| Bản | Kết quả của `tests/overlaps.rs` | Chỗ nhận nhầm trong lưới 202.752 vị trí |
| --- | --- | --- |
| trước `517ce64` | 4 trong 8 test đỏ; LED cao 30 mm bị báo chung 235,619 mm³ dù cách 10,1 mm | 160 |
| `17d37d3` | 3 trong 8 test đỏ | 320 |
| `7c2daaf` | 8 đạt | 0 |

Thời gian, tám lượt xen kẽ trên một lõi, trung vị của p50 / p95, micro giây:

| Ca | trước `517ce64` | `17d37d3` | nay |
| --- | --- | --- | --- |
| khay và LED | 84,0 / 106,6 | 77,8 / 105,4 | 74,6 / 103,7 |
| khay và khối vuông | 15,3 / 21,3 | 12,8 / 17,9 | 16,0 / 20,5 |
| cầu r 40 và khối bên trong | 10,8 / 15,1 | 11,0 / 15,3 | 11,5 / 15,8 |
| `between`, khay và LED, tạo lưới cả hai | 6008 / 6598 | 5712 / 6682 | 6289 / 6828 |

Chênh lệch giữa các lượt lớn hơn chênh lệch giữa các bản: không đo được thay đổi. Phép tính góc khối dự phòng được gọi
**0 lần trong 84.150 câu hỏi**; tia thứ hai cần 565 lần và tia thứ ba 4 lần trong 6.251 câu ở ca số tròn. Một điểm hỏi
khối cầu 24.002 điểm lưới tốn 1,9 µs bằng tia và 3,2 ms bằng góc khối, nên con đường dự phòng chậm thật nếu bị gọi.

Kết quả giao nhau dựa trên lưới của khối nên có sai số của lưới. Nó cho biết hai khối danh nghĩa có chiếm chung chỗ hay
không, **không chứng nhận độ chính xác gia công**.

### STEP đọc bằng kernel khác

[`step_check.py`](../apps/cad3d-mcp/scenario/step_check.py) đọc gói R2 bằng Open CASCADE (`cadquery-ocp` 8.0.1.1.0): 114 trên
114 điều đúng, gồm đơn vị, số khối, vị trí, khung bao, thể tích và khe hở từng cặp. Ba tệp bị sửa cố ý (đơn vị thành cm,
đế cao thêm 0,1 mm, bo mạch dời 0,01 mm) đều bị bắt, mã thoát 1. Không có Open CASCADE thì mã thoát 2, nghĩa là chưa kiểm.

Cùng lệnh đó đọc hai gói R2 mẫu của tấm khoan: 49 trên 49 điều đúng, gồm tâm, bán kính, chiều xuyên của tám lỗ. Tệp có
một lỗ dời 0,001 mm (thể tích không đổi), một lỗ to thêm 0,001 mm, hay đơn vị thành cm đều bị bắt.

### Kiểm thử

| Kiểm | Kết quả |
| --- | --- |
| Kernel: `--lib` và bảy tệp test | 1546 + 125 đạt; 3 test bỏ qua là của repo gốc từ trước |
| `apps`: `cargo test --locked` | 144 đạt |
| E2E Chromium | 90 mục đạt, không mục nào bỏ qua |
| Test JavaScript của trang | 5 đạt |
| `demo.mjs` | 56 giây, mọi phụ đề được kiểm trên trang trước khi quay tiếp |

CI của `8967f04`: 29 job đạt. Bốn job `macos-aarch64 (lib 1/2)`, `(lib 2/2)`, `(tests 2/2)` và
`plate-studio (macos-latest)` bị hủy khi **chưa có máy**: `runner_id` 0, 0 bước. Hai job tổng hợp `macos-aarch64 (lib)` và
`(tests)` đỏ vì bốn job đó. Không bấm chạy lại, không đổi workflow.

CI của `c86983e`: máy macOS có lúc được cấp. `plate-studio (macos-latest)` nhận máy arm64 (macOS 26) và **đạt đủ các bước**,
lần đầu ứng dụng này chạy trên macOS: toàn bộ test Rust, 89 mục e2e, kịch bản R1-R2 và hai kịch bản LightDock.
`macos-aarch64 (lib 1/2)` cũng đạt. Ba job kernel macOS còn lại vẫn bị hủy với `runner_id` 0 và 0 bước, nên hai job tổng hợp
vẫn đỏ.

### Màn hình thấp

Lượt soát MORPH ONE chỉ ra một lỗi có sẵn ở trang LightDock: trên điện thoại nằm ngang, bảng phát trace bị thanh dưới che, và
trên màn hình thấp hẹp, hàng nút nằm dưới khung 3D. Đã sửa bằng CSS: phần không vừa thì cuộn được; điện thoại nằm ngang đặt mô
hình cạnh bảng phát. Test e2e mở trang ở 8 cỡ màn hình, từ 360 × 640 tới 1440 × 900, và hỏi từng nút có chạm tới được không;
chạy với CSS cũ thì test này đỏ.

### Link mở lúc trang đang phát

CI Windows của nhánh MORPH ONE chỉ ra một lỗi có sẵn ở trang này: trang ghi mẫu đang xem vào địa chỉ, và có thể ghi đè lên một
link vừa mở trước khi kịp đọc nó. Đo trên Linux, 4000 link mở vào lúc ngẫu nhiên khi trace đang phát: 91 link bị ghi đè, 25 link
không được làm theo. Nay trang đọc link từ chính sự kiện: 87 link bị ghi đè, cả 87 vẫn được làm theo. Trang tấm khoan có cùng
cách đọc nên cũng được sửa. Hai test e2e dựng đúng thứ tự đó; chạy với mã cũ thì đỏ.

### Lệnh tái lập

Linux, từ thư mục `apps`, sau khi dựng LabWired theo README của nó:

```bash
cargo build --release --locked -p cad3d-mcp -p plate-studio
```

```bash
node cad3d-mcp/scenario/labwired.mjs /duong/dan/labwired-core/apps/machlab/mcp/server.mjs labwired-out
```

```bash
node cad3d-mcp/scenario/demo.mjs demo-out
```

Bản Open CASCADE ghi ở dưới đã bị rút khỏi nơi phát hành. Cách cài hiện nay ở [README của `cad3d-mcp`](../apps/cad3d-mcp/README.md#kiểm-thử); hai lệnh cũ giữ lại để biết khi đó đã dùng gì.

```bash
python3 -m venv occ && occ/bin/pip install cadquery-ocp==8.0.1.1.0
```

```bash
occ/bin/python -I cad3d-mcp/scenario/step_check.py demo-out/goi-R2.zip bao-cao-step.json
```

Windows, trong PowerShell. Hai lệnh đầu đã chạy trên máy Windows của GitHub ở vòng 5 (mục F); hai lệnh Open CASCADE chưa
chạy trên Windows:

```powershell
cargo build --release --locked -p cad3d-mcp -p plate-studio
```

```powershell
node cad3d-mcp\scenario\labwired.mjs C:\duong\dan\labwired-core\apps\machlab\mcp\server.mjs labwired-out
```

```powershell
py -3 -m venv occ; occ\Scripts\pip install cadquery-ocp==8.0.1.1.0
```

```powershell
occ\Scripts\python -I cad3d-mcp\scenario\step_check.py demo-out\goi-R2.zip bao-cao-step.json
```

### Còn mở

- Ứng dụng mới chạy trên macOS trong CI, ở `c86983e`; chưa ai chạy trên máy Mac thật.
- Linh kiện chưa được đo; chưa in, chưa lắp.
- Hai mục trong danh sách của PR 1 chờ chủ repo quyết định: xác nhận nguồn gốc mã, và các thư viện của `apps`.

## E. MORPH ONE, một chữ số bảy đoạn, 2026-12-23

Chỉ kiểm chứng logic bảy đoạn và hoạt hình chuyển động theo lệnh. Không có động cơ, lực hay thời gian lật; không cam
kết chế tạo được. `hsa.light-trace/v1` và API LightDock không đổi. Chi tiết: [`apps/morph-one`](../apps/morph-one/README.md).

### Đã có

- Crate `apps/morph-one`: bảy thanh `a` tới `g` là khối độc lập, một khung. Mặt nạ là thứ duy nhất lái thanh; chữ số
  chỉ để ghi chữ và cảnh báo khi khác.
- Hợp đồng `hsa.segment-trace` v1 ở `apps/morph-one/tests/contracts/segment-trace-v1`: schema đóng, bốn fixture (xuôi,
  ngược, hai số 8 liên tiếp, mặt nạ lạ), 45 tệp phải bị từ chối.
- Ba công cụ `cad_create_digit`, `cad_import_segment_trace`, `cad_digit_frame`; `cad_capabilities.segmentTrace` công bố
  schema và phiên bản.
- Trang `digit.html`: kéo mẫu, kéo góc lật, dừng ở góc bất kỳ, vùng quét, chỗ va chạm, cảnh báo mặt nạ lạ.
- Engine của LabWired lái được cả bảy chân. Không cần đổi chân, không có đề xuất đổi hợp đồng.

### Kiểm va chạm

| Điều | Số |
| --- | --- |
| Độ phân giải | 5°, 37 góc mỗi lượt lật, 47 lượt, 1739 tư thế |
| Khe nhỏ nhất, số có sẵn | 0,85 mm giữa hai thanh ở 90°, bằng 0,6·√2 tính tay; 0,77 mm tới khung |
| Ca cố ý, khe 2 mm | tám góc của chữ số chạm nhau, mỗi góc 2/3 mm³, bằng số tính tay |
| Sửa, khe 3,5 mm hay 3,6 mm | hết vướng |

Thử từng góc **chưa chứng minh toàn hành trình**; mọi kết quả đều ghi câu đó. Vùng quét của các thanh tách rời nhau thì
các góc ở giữa cũng không vướng, với hình danh nghĩa.

### Hai máy chủ MCP thật

CAD3D `49d5d3f`, bản release từ cây sạch, sau khi sửa các phát hiện của lượt soát. LabWired chỉ đọc. Lần chạy trước, ở
`7a16d90`, cũng đạt cả năm lệnh.

| LabWired | Lệnh | Kết quả |
| --- | --- | --- |
| `f8b7b28` | `morph.mjs` | đạt, 41 giây: 26 trạng thái, 26 ảnh máy chủ, 26 ảnh trang, đọc từng thanh bằng điểm ảnh |
| `f8b7b28` | `integration:digit --require-real` của LabWired | `passed` |
| `f8b7b28` | `integration:real` của LabWired (đèn) | `passed` |
| `0a0bfdd` | `labwired.mjs` và `integration:real` của LabWired (đèn) | đạt cả hai |

- Trace: xuôi `31cb2bc6…`, ngược `bc55d5f9…`, hai số 8 `1ae99ed8…`; engine `4d3b9306…`, ELF `c074be4e…`, bo `24a71c2c…`.
- Tám thứ đóng thế đều bị bắt. Lật thanh giữa của mẫu 7 rồi tính lại mã băm: CAD3D hiện đúng 61 kèm cảnh báo,
  `lab_verify_segment_trace` chạy lại firmware và báo sai ở mẫu 7.
- Phát lại không đổi phiên bản hay mã nội dung của chữ số.
- Bằng chứng: [`apps/cad3d-mcp/fixtures/morph-one`](../apps/cad3d-mcp/fixtures/morph-one).

### Kiểm thử trên Linux

| Kiểm | Kết quả |
| --- | --- |
| `cargo test --locked` cả workspace | 188 đạt |
| clippy, `cargo fmt --check`, kiểm loại tệp | sạch |
| E2E Chromium | 110 mục đạt, chạy hai lượt đều đạt, không mục nào bỏ qua |
| Test JavaScript của trang | 9 đạt |

### Lệnh tái lập, từ thư mục `apps`

```bash
cargo build --release --locked -p cad3d-mcp -p plate-studio
```

```bash
node cad3d-mcp/scenario/morph.mjs /duong/dan/labwired-core/apps/machlab/mcp/server.mjs morph-out
```

```powershell
node cad3d-mcp\scenario\morph.mjs C:\duong\dan\labwired-core\apps\machlab\mcp\server.mjs morph-out
```

### Link bị trang ghi đè

`plate-studio (windows-latest)` ở `6e27079` đỏ ở mục "what the address says is shown again". Đây là lỗi của trang, tái hiện được trên
Linux: trang ghi địa chỉ chậm tới nửa giây, và ghi đè lên link vừa mở trước khi đọc nó. 4000 link mở vào lúc ngẫu nhiên khi trace
đang phát, đọc trang ngay sau bộ xử lý link của nó:

| Trang | Không theo link, `6e27079` | Không theo link, nay |
| --- | --- | --- |
| chữ số | 165 | 0 (176 lần bị ghi đè) |
| LightDock | 91 | 0 (97 lần bị ghi đè) |

Phần chung với LightDock được sửa ở nhánh của PR 3, xem mục D; đo lại cùng cách ở nhánh đó: 21 trước, 0 sau.

### Còn mở

- `plate-studio (windows-latest)` ở `892db10` đỏ một lần, khác lỗi link ở trên: trang chữ số mở trên thư mục mới không báo soát xong trong 10 giây,
  106 mục khác đạt, 3 mục con của mục đỏ chưa chạy. **Chưa biết nguyên nhân.** Trong các kiểu hỏng đã thử, trang chỉ đứng lại
  như vậy khi một yêu cầu lúc khởi động hỏng, và test khi đó không ghi trang nói gì. Ở `6e27079` mục này đạt trên Windows, nhưng
  một lần đạt chưa chứng minh là đã hết. 375 lần mở trang mới trên Linux khi máy bận đều đạt; ở đây không có Windows để tái hiện. Từ
  commit sau, test ghi lời trang báo, yêu cầu nào hỏng và mã lỗi mạng.
- Chưa có trục, ổ đỡ, cơ cấu lật; chưa in, chưa lắp. Ngoài phạm vi vòng này: bốn chữ số, mạch in, robot.
- Mốc và gói STEP của chữ số, cùng các lệnh trên Windows: làm ở vòng 5, xem mục F.

### Thứ tự merge

PR 1, rồi PR 2, rồi PR 3, rồi MORPH ONE. Nếu PR 3 được squash thì chuyển riêng các commit của nhánh này lên nhánh sạch
từ `main`. Giữ nhánh cha khi còn PR nhắm vào nó.

## F. Vòng 5, Desktop Preview 0.1, 2026-12-24

Mạch Lab làm launcher, `apps/hardware-demo` và ZIP cuối. Phần CAD là hai chương trình Windows, trang 3D và kiểm hình học.

### Nhánh, không mở thêm PR nối vào PR 4

| Nhánh | Từ | Có gì |
| --- | --- | --- |
| `claude/morph-one` | | PR 4. Vòng này thêm hai lần sửa lỗi, `bd8072b` và `3d98521` |
| `claude/cad3d-win-x64` | PR 4 | thư mục Windows, workflow thử nó, `candidate.mjs`. Không đụng mã của hai chương trình |
| `claude/morph-one-show` | `8c0dcbe` | trình chiếu, so khe; dừng ở `db3b628` |
| `claude/morph-one-revisions` | PR 4 và nhánh trình chiếu | mốc, so mốc, STEP tham khảo, các chỗ sửa sau lượt soát |
| `claude/desktop-preview` | gộp các nhánh trên | bản để đóng gói, và mục này |

Khi PR 4 đã vào `main`, `claude/cad3d-win-x64` và `claude/morph-one-revisions` mỗi nhánh mở được một PR riêng từ `main`.

### Hai máy chủ MCP thật

Cặp chuẩn: CAD3D `162f58f4f0bc69036dbf614d76ebfffd72d9e5d4`, LabWired `f8b7b280c481f791867f30719cd15a155d2fcd43`. Hai cây sạch, đường
dẫn có khoảng trắng và dấu tiếng Việt.

| Lượt chạy | Linux, máy làm việc | `ubuntu-24.04` | `windows-2025` |
| --- | --- | --- | --- |
| `labwired.mjs`, hai cấu hình đèn | đạt | đạt | đạt |
| `morph.mjs`, xuôi, ngược, 1 8 8 1: 26 mẫu | đạt | đạt | đạt |
| `morph.mjs` thêm dãy gõ tay 8 0 8 6 1 9 | đạt | đạt | đạt |
| `integration:real`, `integration:digit` của LabWired | đạt | đạt | đạt |
| `labwired.mjs`, `morph.mjs` với `.exe` đã đóng gói | | | đạt |

- Hai cột CI: [lượt 51489861365](https://github.com/vansyson1308/cad3d/actions/runs/51489861365), lặp lại ở
  [51495774766](https://github.com/vansyson1308/cad3d/actions/runs/51495774766). Artifact `hai-mcp-*` giữ `release-candidate.json`, trace, ảnh
  và báo cáo.
- Dãy gõ tay cho mặt nạ 127, 63, 127, 125, 6, 111. `verify_morph.py --full` do QC gửi: đạt trên cả hai thư mục, 26 mặt nạ, 52
  lượt đọc, 52 ảnh.
- Engine dựng ở hai nơi có SHA-256 khác nhau: `0dd74aaa…` trong CI, `1a717451…` ở máy làm việc. Mã engine nằm trong trace nên
  SHA-256 của trace cũng khác. ELF trùng nhau. Không sửa byte nào để cho giống.
- Trong workflow, commit của nhánh cũng được thử thay cho bên CAD của cặp chuẩn (`pair (…, moi)`).

### Khởi động lạnh, đổi link, kéo nhanh

| Phép đo | Kết quả |
| --- | --- |
| 30 lần mở trang chữ số với tiến trình, thư mục và trình duyệt mới, Linux | 0 lần quá 10 giây; giữa 876 ms, lâu nhất 899 ms |
| Như trên, bản chuẩn `162f58f` trên Windows, lượt 51504182217 | **1 trong 30 lần không mở được**; 29 lần kia giữa 916 ms, lâu nhất 1554 ms |
| Bản mới trên Windows, mỗi trang 60 lần, hai lượt [51512690744](https://github.com/vansyson1308/cad3d/actions/runs/51512690744) và [51514495469](https://github.com/vansyson1308/cad3d/actions/runs/51514495469) | 0 trong 360 lần quá 10 giây, lâu nhất 1495 ms; **một lần có yêu cầu bị đứt, trang tự tải lại và sẵn sàng sau 1454 ms** |
| Đổi link khi đang phát, 2500 lần mỗi trang | 0 link bị bỏ; trang ghi đè 49 và 35 lần, đều vẫn làm theo |
| Kéo nhanh mẫu 1 → 11 → 7, câu trả lời về muộn | LightDock 60/60, chữ số 40/40 đúng mẫu 7 |

**Trang treo lúc khởi động lạnh.** Lần đỏ ở `892db10` trên Windows đã lặp lại ở
[lượt 51504182217](https://github.com/vansyson1308/cad3d/actions/runs/51504182217): lần mở thứ 17 có đúng một yêu cầu bị đứt và trang
đứng yên mãi. Làm đứt lần lượt từng yêu cầu của mỗi trang thì dựng lại được: một tệp `.js` không tới là đủ để trang im lặng, không báo
gì. `bd8072b` sửa: trang tự tải lại tối đa hai lần, rồi báo “Chưa tải đủ trang” kèm nút thử lại; câu hỏi chỉ đọc được hỏi lại một
lần; lệnh ghi **không bao giờ** gửi lại. `e2e/lines.test.mjs` làm đứt mọi yêu cầu của cả ba trang.

- Bản chuẩn `162f58f` vẫn có lỗi này. Tải lại trang (F5) là qua.
- Lần bị đứt ở lượt 51514495469: `GET /milestones.js`, `net::ERR_NO_BUFFER_SPACE` sau 12 ms. Trình duyệt không mở được kết nối vì
  Windows báo hết bộ đệm hay hàng đợi cho socket; yêu cầu chưa tới chương trình. Vì sao Windows hết thì **chưa biết**. Lần treo của
  bản chuẩn chưa in lý do nên chỉ có thể đoán là cùng một chuyện.
- Còn gặp lại trên máy Windows của GitHub, thưa và ở địa chỉ bất kỳ: ở
  [lượt 51735048186](https://github.com/vansyson1308/cad3d/actions/runs/51735048186) lệnh mở trang của chính một test bị như vậy, test đỏ
  rồi treo hết 10 phút. Test và kịch bản nay mở lại trang tối đa ba lần, chỉ với đúng lỗi này và có in ra; test đỏ thì kết thúc ngay.
- Hạn 10 giây giữ nguyên.

### Thư mục Windows

Cách dựng và thử: [`apps/packaging`](../apps/packaging/README.md). Đã thử trên máy Windows Server 2025 mới của GitHub, chỉ mang thư mục sang:

- Mười hai phép thử của `check.mjs`: checksum, thư mục ứng dụng chỉ đọc, chạy khi `PATH` chỉ có System32, nơi giữ dự án mới, cổng
  7413 bị chiếm thì sang 7414, chỉ nghe ở `127.0.0.1`, mở lần hai, `cad3d-mcp` thấy đúng dự án đang mở, tắt rồi mở lại, giao diện
  trong chương trình khớp mã nguồn, ba trang không hỏi gì ngoài máy, không để lại tiến trình.
- Một tài khoản Windows không có quyền quản trị, chưa đăng nhập lần nào: mở được, ghi vào `%LOCALAPPDATA%` của chính nó.
- Bộ thử trình duyệt chạy với chính hai tệp `.exe`, 110 mục ở `73b4d96`.
- Trước khi có `crt-static`, chương trình cần `vcruntime140.dll`, thứ Windows mới cài không có.

Ở `73b4d96`, [lượt 51501863370](https://github.com/vansyson1308/cad3d/actions/runs/51501863370) đạt cả chín job: dựng hai thư mục, thử
hai thư mục, engine, và bốn lần nối hai máy chủ MCP trên Linux và Windows.

Chưa thử: Windows 10 hay 11 của người dùng thật, SmartScreen, máy ARM. Hai chương trình chưa ký số.

### MORPH ONE

- Trình chiếu 16:9, nhìn trên và 3/4, nền sáng và tối, phím, giảm chuyển động. Đổi mẫu không đổi góc nhìn. Mọi thanh ở mọi mẫu được
  đọc lại từ **điểm ảnh** trong cả hai góc nhìn và hai nền.
- So khe 2, 3,5 và 3,6 mm: đứng yên, quét từng 5°, bao quét, mỗi cột một loại kết luận.
- Mốc, so mốc, hai client cùng sửa thì bản đến sau không ghi đè, STEP tham khảo ở tư thế đã chọn. Bản cũ hơn không mở được dự án
  chữ số đã có mốc.
- Open CASCADE đọc mười gói từ trace của Mạch Lab, đứng yên và ở 45, 60, 90, 135°: 148 tới 156 điều mỗi gói, đúng cả. Bốn gói sửa
  cố ý (góc, mặt nạ, tên, màu) đều bị bắt.
- Gói mang góc lẻ (12,345678901234°, atan(5/3), 10⁻²⁵⁰°, 179,9999999°) cũng được Open CASCADE đọc đúng: bảy gói, 148 và 156 điều.
- API của bàn làm việc lên số 6. Hai schema trace v1 không đổi.

### Lượt soát độc lập, 2026-12-24

Mười hai chỗ, đã sửa hết, mỗi chỗ có test đỏ với mã cũ hoặc phép thử tương ứng.

| Chỗ sai | Nay |
| --- | --- |
| Lưu mốc có thể ghi số liệu người dùng chưa thấy, nếu AI vừa sửa | mốc chỉ ghi số liệu có lúc mở hộp; khác đi thì báo |
| Lệnh xuất đã bị máy khách hủy vẫn để lại ZIP | không để lại tệp nào |
| Hai lệnh giống nhau gửi cùng lúc: một bên nhận lỗi xung đột | một mốc, một lần xuất, mọi bên cùng câu trả lời |
| `verify` không soát lời công bố, dung sai, tệp thừa, màu thanh, nguồn của tư thế | soát hết; nguồn tư thế ghi rõ là “theo gói”, vì gói không chứa trace |
| `verify` dừng đột ngột khi mã trace trong gói quá ngắn | từ chối gói |
| Góc quá nhỏ cho ra tên tệp quá dài | tên làm tròn tới 0,001°, manifest giữ đủ |
| Đóng hộp xuất giữa chừng thì lúc xong đóng nhầm hộp khác | hộp khác đứng yên, kết quả vẫn được báo |
| So sánh về muộn mở lại hộp đã đóng | bỏ câu trả lời muộn |
| Một khe soát hỏng thì hàng của nó “đang dựng” mãi | hàng đó ghi lỗi, hàng khác vẫn xong |
| Phím trình chiếu chết sau khi bấm ô chọn hay thanh kéo | mỗi loại ô chỉ giữ phím của nó |
| Phím ↑ ↓ lúc đang phát để lại góc lẻ | về độ nguyên trước khi nghiêng |
| `step_check.py` đòi góc trong tên khớp từng ký tự | đọc thành số rồi so |

Một test mới của lượt này treo trên Windows ở lượt 51514495469: nó bấm phím trước khi bộ nghe của chính nó vào chỗ. Dựng lại trên Linux
lúc máy bận: lỡ 7 trong 150 lần; chờ bộ nghe xong rồi mới bấm: 0 trong 150. Chương trình không sai ở đây. Bộ thử trình duyệt trong
workflow Windows nay có hạn 10 phút cho mỗi test.

### Kiểm thử trên Linux

| Bộ thử | Kết quả |
| --- | --- |
| `cargo test --workspace` trong `apps` | 208 đạt, 0 bỏ qua |
| Trình duyệt, 10 tệp | 140 đạt, 0 bỏ qua |
| Đơn vị của trang | 9 đạt |
| clippy với `-D warnings`, `cargo fmt --check` | sạch |

### macOS

Tính tới 03:40 UTC ngày 24/12, trong 77 lần các workflow của bốn PR xin máy macOS và không bị commit sau thay thế, GitHub cấp máy
**12 lần**, cả 12 đều đạt. 65 lần còn lại hủy với `runner_id` 0 và 0 bước: **không lần nào đỏ vì test**. Bốn shard của kernel mỗi
shard đã đạt ít nhất một lần trên máy thật với cùng mã kernel; `plate-studio (macos-latest)` đạt một lần ở
`c86983e`; trang chữ số chưa chạy trên macOS lần nào.

Phương án đã soạn, **chưa áp dụng**: một máy chạy tuần tự đúng bốn shard, bước sau vẫn chạy khi bước trước hỏng, mỗi bước xuất kết
quả riêng. Hai job tổng hợp `macos-aarch64 (lib)` và `macos-aarch64 (tests)` giữ tên và đòi từng kết quả là `success`.

| | Bốn máy, như nay | Một máy |
| --- | --- | --- |
| Phép thử | bốn shard, ví dụ, doc test | như cũ, không bớt |
| Cần để xanh | bốn máy cùng đến | một máy |
| Thời gian khi có máy | 5 tới 9 phút mỗi shard | khoảng 25 tới 30 phút, cộng từ các shard |
| Tên check | sáu | hai tên tổng hợp giữ nguyên; bốn tên shard thành một |
| Chạy lại | từng shard | cả bốn |

`ci.yml` là workflow của kernel gốc, nên đổi hay không là việc của chủ repo. `main` của bản fork không có branch protection; repo gốc
có đòi tên check nào thì từ đây không xem được.

### Việc của chủ repo

- Xác nhận nguồn gốc mã, và cho phép các thư viện của `apps`: hai mục còn trống trong PR 1.
- Dùng hay không phương án macOS một máy; hoặc cấp máy macOS khác.
- Thứ tự nhận PR 1, 2, 3, 4, rồi mới mở PR cho các nhánh ở trên.
- Ký số hai chương trình Windows trước khi đưa cho người ngoài.
- Repo công khai nên ai có tài khoản GitHub cũng tải được artifact của workflow trong 14 ngày.
- Mọi kích thước là số minh họa. Chưa có trục, ổ đỡ, cơ cấu lật; chưa in, chưa lắp.

## G. Vòng 6, từ bản vẽ tới hồ sơ, 2026-12-24

Hai người hay hai AI thay nhau sửa một chi tiết thật, cùng thấy một kết quả, và lấy được hồ sơ kiểm chứng. Mạch Lab giữ ZIP
tích hợp; [`round6-candidate.json`](round6-candidate.json) nói commit này cần gì để đóng gói. Cách dùng:
[`tu-ban-ve-den-ho-so.md`](../apps/cad3d-mcp/docs/tu-ban-ve-den-ho-so.md), ví dụ trong đó được chạy thật bởi `tests/examples.rs`.

### Đã đổi

| Phần | Có gì |
| --- | --- |
| Kho chung | Mã kho để phân biệt hai kho, không phải khóa. Mở cùng lúc thì một chương trình giữ kho, các chương trình khác nối vào. Kill rồi thì client còn lại mở lại được, không trả lời thay cho kho khác |
| Tệp bị sửa từ ngoài | Thành phiên bản kế tiếp, người sửa là `outside`; bản đang cầm nhận `conflict` |
| Công cụ | `startingValues` kể số chưa ai cho; `stored: false` ở đề xuất; so được với đề xuất, có `outdated`; địa chỉ `page` của đúng dự án; mô tả đơn vị, gốc, trục, tâm cụm, bước, phép xoay |
| Hồ sơ | Bản vẽ DXF 1:1 trong gói; nút Mở thư mục; tên mốc; `plate-studio --exports-dir`. Gói cũ và trình kiểm cũ vẫn dùng được với nhau |

So `tools/list` với `ba00340`: 19 công cụ như cũ, chỉ thêm trường, không bỏ hay đổi tên trường nào.

### Lỗi tìm thấy ở `ba00340`, đã sửa kèm test

- `plate-studio` mở đúng lúc một chương trình khác đang mở cùng kho: có lần dừng với lỗi thay vì nối vào, một trong 90 lần mở ba
  chương trình cùng lúc.
- Kill bàn làm việc khi còn lời gọi dở: lời gọi đó đóng luôn bàn làm việc mà chính client vừa mở lại, các đề xuất trong đó mất.
- Kho khác mở ở cổng cũ: lần hỏi `cad_capabilities` đầu tiên nêu nhầm địa chỉ của kho đó. Không lời gọi nào chạy sang, vì khóa khác.
- Chương trình khác phiên bản mở lại kho ở cổng cũ: client nối tiếp mà không so phiên bản.
- Tệp dự án bị thay từ ngoài mà số phiên bản không đổi: lần lưu sau ghi đè lên.

### Phép thử trên Linux

| Phép thử | Kết quả |
| --- | --- |
| `cargo test --workspace` trong `apps` | 225 đạt, 0 bỏ qua |
| Trình duyệt, 12 tệp | 160 đạt, 0 bỏ qua |
| Đơn vị của trang | 9 đạt |
| `drawing.mjs`, HS-06 và một biến thể lệch | đạt; bốn gói: Open CASCADE 50 trên 50, `ezdxf` 30 trên 30 mỗi gói |
| `old-folder.mjs`, kho của `162f58f` trong bản sao | đạt: mở được, bản cũ không ghi đè mốc |
| `labwired.mjs`, `morph.mjs`, thêm dãy 8 0 8 6 1 9; `integration:real`, `integration:digit` của Mạch Lab `add4d81a` | đạt cả năm |
| Gói Linux của Mạch Lab `add4d81a` với bản này: `design.mjs`, `driver.mjs`, không sửa | đạt cả hai |
| Claude Code 2.1.358 đã đăng nhập, chỉ có ảnh HS-06 | đạt: [bản ghi](../apps/cad3d-mcp/fixtures/claude-code/phien-hs06.md) |

Đáp án của HS-06 và biến thể được tính trong test từ công thức đóng, không lấy từ kernel. Test cũng làm sai có chủ ý: dấu Y, bán kính
thay đường kính, tâm cụm, lỗ chạm mép, sát ngưỡng, dời một lỗ mà giữ thể tích rồi tính lại mọi mã băm; đều bị bắt.

### Trên Windows Server 2025 của GitHub

Lượt [51552693324](https://github.com/vansyson1308/cad3d/actions/runs/51552693324), ở `1f16f09`, commit cuối đụng vào mã của hai chương trình. Hai
chương trình được dựng, đóng gói rồi mang sang máy khác để thử.

| Phép thử | Kết quả |
| --- | --- |
| Test Rust của hai chương trình | 149 đạt |
| Trình duyệt, với hai `.exe` đã đóng gói | 159 đạt; 1 bỏ qua, vì không giả được trình quản lý tệp hỏng trên Windows |
| `drawing.mjs` với hai `.exe`, rồi Open CASCADE và `ezdxf` | đạt; 50 trên 50 và 30 trên 30 ở cả hai gói |
| 60 lần mở lạnh mỗi trang | 0 trong 180 lần quá 10 giây, không yêu cầu nào đứt; giữa 1018, 996 và 205 ms, lâu nhất 1490 ms |
| Mở thư mục hồ sơ bằng File Explorer | Explorer mở đúng thư mục, nhưng phép kiểm đọc sai chữ “á” trong địa chỉ cửa sổ nên bước đỏ; đã sửa phép kiểm |

Bước đỏ đó làm bước “người dùng Windows không có quyền quản trị” không chạy ở lượt này. Lượt chạy trên chính commit bàn giao ghi ở tin
bàn giao.

### Chưa có bằng chứng

- Windows 10 hay 11 của người dùng thật, và SmartScreen.
- Phiên Codex đã đăng nhập; hai client AI thật trên cùng một ZIP Windows.
- Chi tiết gia công thật.

### Giới hạn đã biết

Là của vòng 6. Mục H đã bỏ ba trong bốn điều, trừ điều thứ hai.

- Trang tự tạo dự án mẫu “Đổi cụm gá • 01” khi mở một kho trống.
- Chương trình giữ kho tắt thì trang báo mất liên lạc tới khi một chương trình khác mở lại kho.
- Đề xuất nằm trong bộ nhớ: kill thì mất, phải đề xuất lại.
- Nhập bản sao từ tệp mới có cho dự án tấm.

## H. Vòng 7, nguồn của từng số và lời duyệt của người, 2026-12-24

Một client bất kỳ, hoặc chỉ tay người, làm trọn từ bản vẽ tới R1 và R2. Không mốc nào được lưu và không gói nào được xuất khi
chưa có người đối chiếu 13 số. Mạch Lab dựng theo [`round7-contract.json`](round7-contract.json); đóng gói theo
[`round7-candidate.json`](round7-candidate.json). Vì sao làm như vậy: [`luong-ghi.md`](../apps/cad3d-mcp/docs/luong-ghi.md).

### Đã đổi

| Phần | Có gì |
| --- | --- |
| Nguồn số | Mỗi số một trạng thái: được đưa vào, chương trình tự điền, đã sửa, không rõ. Nằm cạnh hình học, không vào mã nội dung |
| Người duyệt | Trang `approve.html`: 13 số, nguồn, ảnh hay mã ảnh, thay đổi so với mốc trước, một nút. Số tự điền phải được xác nhận từng số. Phiên của trình duyệt, kiểm Origin và vé dùng một lần; không công cụ MCP nào duyệt được |
| Chặn ở tầng ghi | Lưu mốc, xuất, gọi lại lần xuất trước, trang, bản nhân, kho đã chuyển chỗ: đều kiểm lại dưới khóa. Lỗi `approval_required`, `stale_approval`, kèm địa chỉ trang duyệt |
| Mốc | Mốc mang bằng chứng duyệt của riêng nó, gói cũng vậy. Mốc cũ là `legacy`, không tự thành đã duyệt |
| Tồn đọng vòng 6 | Kho trống thì để trống, mẫu là một nút. Đề xuất còn sau khi tắt mở, không tự áp dụng. Nhập được bản sao LightDock và chữ số, ID mới, tệp gốc còn nguyên |
| `verify` | Từng dòng của `holes.csv`, `review.svg`, từng mục của manifest phải khớp `project.json`; STEP và DXF có thêm phần lạ thì bị từ chối |
| Xuất xứ hai exe | Manifest ghi commit, công cụ, cờ dựng, lần chạy CI, từng crate với checksum, thư viện liên kết, SHA-256 trước khi ký. Defender quét trước lần chạy đầu tiên |

### Test đỏ trên vòng 6

`unapproved.mjs` với hai chương trình dựng từ nguồn `51fcfc2`: 7 trên 7 đường lưu và xuất để lọt một tấm chưa ai duyệt, ghi ra 4
gói. Với bản này: 0 trên 7, không gói nào.

### Lượt soát độc lập

Một lượt soát riêng thử vượt bước duyệt ở `1136db5`, có tranh chấp, giết tiến trình, đĩa đầy và gói giả. Không đường nào qua MCP hay API của
chương trình lọt được. Nó tìm ra mười lỗi. Chín lỗi đã sửa, mỗi lỗi kèm test:

| Lỗi | Nay |
| --- | --- |
| Agent nói lại một số đúng bằng giá trị cũ sau khi duyệt: mốc lưu ra đã mất hiệu lực duyệt | Mốc giữ nguồn số như lúc người duyệt nhìn thấy |
| Trang ở cổng khác đặt một cookie cùng tên thì không ai duyệt được; mở thẻ thứ hai làm thẻ đầu phải bấm lại; tải trang 64 lần đẩy mất phiên | Phiên đi kèm lần đọc số đầu tiên và dùng chung cho mọi thẻ; cookie lạ bị bỏ qua |
| Ảnh hỏng hoặc đã mất mà vẫn duyệt được | Ảnh chưa hiện thì nút khóa |
| Trang làm tròn 5,0000004 thành 5 | Hiện tới chữ số cuối |
| `verify` từ chối 29 trên 800 gói lành của các bản cũ, vì khe hở hẹp nhất lệch ở chữ số cuối | Mở được cả 800 |
| `verify` dừng đột ngột, hoặc in thêm một dòng người khác viết, với bằng chứng sai dạng | Từ chối |
| Gắn ảnh bị từ chối vì phiên bản cũ mà ảnh vẫn nằm lại trên đĩa | Không ghi gì |
| Hai thư mục tên không phải Unicode bị coi là một kho | Tính theo từng byte của tên |
| Lùi, nói lại một số, rồi tiến: số đó về lại “tự điền” | Giữ là đã nói |

Lỗi thứ mười là giới hạn của cách làm, ghi ở dưới: chương trình của tài khoản khác trên cùng máy.

### Phép thử trên Linux

| Phép thử | Kết quả |
| --- | --- |
| `cargo test --release` trong `apps`, mọi crate | 280 đạt, 0 bỏ qua |
| Trình duyệt, mọi tệp | 183 đạt, 0 bỏ qua |
| `alone.mjs`: một client MCP, client MCP của Codex CLI 0.180.0, chỉ tay; HS-06 và HS-07 kèm ảnh | 6 trên 6 đạt. Không có AI; chương trình bấm nút duyệt thay người |
| Gói R1, R2 của ba cách làm | Open CASCADE 65 trên 65, `ezdxf` 34 trên 34 mỗi gói |
| `tamper.py`, sửa một điều rồi tính lại mọi checksum | 52 trên 52 đúng như ghi trong tệp |
| `old-folder.mjs`, kho của `162f58f` và của `51fcfc2` | đạt cả hai |
| `labwired.mjs`, `morph.mjs` với 8 0 8 6 1 9; `integration:real`, `integration:digit` của Mạch Lab `bd35b2323` | đạt cả bốn |
| Gói Linux của Mạch Lab `bd35b2323` với bản này, `design.mjs`, không sửa | đạt, kể cả nhập tấm, đèn, chữ số từ kho vòng 6 |

Kết quả trên Windows nằm ở lượt `cad3d-win-x64` của chính commit bàn giao, ghi ở tin bàn giao.

### Chưa có bằng chứng

- AI thật đọc bản vẽ trên bản này, cả Claude Code lẫn Codex CLI. Phiên Claude Code của vòng 6 không tính cho vòng này.
- Hai client AI thật trên một gói Windows; Windows 10, 11 của người dùng; tải bằng trình duyệt; SmartScreen.
- Vì sao Chrome cảnh báo ZIP của vòng 6. Hai chương trình chưa ký.
- Chi tiết gia công thật.

### Giới hạn đã biết

- Chương trình nào chạy được lệnh hay điều khiển được trình duyệt với quyền của người dùng thì bấm được nút duyệt. Khi đo AI, chỉ cho
  đọc ảnh và gọi MCP.
- Chương trình của tài khoản khác đang chạy trên cùng máy cũng gửi được điều trang duyệt gửi, dù không đọc được khóa nào trong kho.
  Trang duyệt và mục nói kho nằm ở đâu trên trang đều ghi điều này. Trên máy dùng chung, tắt Plate Studio và trợ lý AI khi rời máy.
- Chương trình bị giết đúng lúc ghi để lại tệp `.tmp-` trong kho. Không ai đọc tệp đó; dự án vẫn là bản ghi trọn gần nhất. Từ sau bản
  7.1, chương trình mở kho kế tiếp dọn tệp của lần chạy đã chắc chắn chấm dứt, xem [`luong-ghi.md`](../apps/cad3d-mcp/docs/luong-ghi.md#tệp-ghi-dở).
  Tệp dở của bản cũ không ghi lần chạy nào làm ra nó, nên vẫn nằm lại.
- Bằng chứng duyệt trong gói không phải chữ ký. Ai làm lại trọn một gói thì tính lại được mã của nó; `verify` nói rõ điều đó.
- Tệp DXF không mang tên lỗ. Đổi chỗ hai lỗ cùng đường kính trong đó cho ra cùng một hình, nên không có gì để bắt. Tên từng lỗ được soát ở
  `holes.csv`, `review.svg` và mặt lỗ trong STEP: đổi ở một trong ba chỗ là bị từ chối. DXF có thêm chữ ghi tên cũng bị từ chối.
- `verify` không thấy: bản phẳng của cạnh trong STEP, giờ xuất và tên chương trình.
- `verify` của LightDock và MORPH ONE nay chặt như của tấm, xem ngay dưới. Còn không thấy: bản phẳng của cạnh trong STEP, ghi chú của mốc,
  giờ tạo, giờ xuất và bản kernel. Các gói này không có chữ ký, nên làm lại trọn một gói cho số liệu khác thì vẫn được nhận.
- Gói MORPH ONE không chứa trace. Không có tệp trace thì chữ số, số mẫu và nguồn chỉ là lời của gói; có tệp đó thì
  `plate-studio verify GÓI.zip TRACE.json` soát được cả ba.
- Vỏ đèn có trụ đỡ chỉ vừa chạm mặt trong của thành: kernel dựng được nhưng không đọc lại tệp STEP của chính nó, nên không xuất được gói.
  LightDock nay báo trước khi dựng, nêu tên trụ và số cần đổi; không tự dời trụ, không nới dung sai. Xem
  [README của LightDock](../apps/lightdock/README.md#trụ-đỡ-sát-thành).
- Chương trình giữ kho tắt thì trang báo mất liên lạc và khóa mọi nút ghi tới khi một chương trình khác mở lại kho. Lúc nối lại, trang
  đọc lại mã, phiên bản và mã nội dung của dự án rồi mới cho ghi, và không tự gửi lại lệnh nào đã mất câu trả lời.

### Siết `verify` của LightDock và MORPH ONE, sau bản 7.1

Mỗi dòng của `tamper.py` sửa một điều trong gói mẫu ở `apps/cad3d-mcp/fixtures`, tính lại mọi checksum, rồi hỏi `verify` và Open CASCADE.

| Gói | Đúng như phải có, chương trình trước | Nay |
| --- | --- | --- |
| LightDock | 26 trên 49 | 49 trên 49 |
| MORPH ONE, kèm một cột `verify` có trace | 27 trên 55 | 55 trên 55 |
| Tấm | 40 trên 40 | 40 trên 40 |

Trước đây lọt: mặt hoặc khối thừa, khối bị dời, STEP không ghi đơn vị dài, tên sản phẩm khác, chú thích lạ, hai tệp trùng tên trong ZIP, tệp
mang tên mốc khác, hai chi tiết đổi tên cho nhau, linh kiện minh họa bị ghi là đã đo; của MORPH ONE thêm mã trace và số mẫu sai. Nay lời từ
chối ghi tên tệp có lỗi. Phần soát chữ của STEP và phần đọc ZIP là một, dùng chung cho cả ba loại.

Gói lành vẫn mở được: 6 gói trong `fixtures`, 10 gói LightDock dựng bằng `162f58f` và `51fcfc2`, 14 gói MORPH ONE dựng bằng `51fcfc2`
(`162f58f` chưa xuất được chữ số). Hơn 1 000 vỏ đèn và 600 chữ số có số liệu ngẫu nhiên, viết ra rồi đọc lại đều đúng.
Định dạng gói, hai schema trace và công cụ MCP giữ nguyên.

## I. Bản cá nhân 7.1

Một người, một máy Windows x64, một trợ lý AI đã đăng nhập sẵn. Dựng từ mã nguồn đã chọn; không phát hành, không ký, không dùng gói
của vòng 6 hay gói cách ly của vòng 7. Hướng dẫn: [`docs/build-ca-nhan.md`](build-ca-nhan.md).

### Đã sửa, mỗi điều có phép thử

| Thấy ở `d00a74f` | Nay |
| --- | --- |
| Client không truyền `LOCALAPPDATA` hay `HOME`, cũng không có `--data-dir`: kho được tạo ngay trong thư mục đang đứng, có thể là mã nguồn | Hai chương trình dừng, nói thiếu biến nào và cách đặt `--data-dir`; không ghi gì |
| Trỏ nhầm kho thì chỉ thấy “không tìm thấy dự án” | `notFound`, `shut`, `notRunning` kèm `workspace` (mã kho, thư mục) và cách sửa; agent được dặn không tạo dự án lần nữa |
| Thiếu `plate-studio` cạnh `cad3d-mcp` mà không ai nói | `recovery` ghi đúng tệp thiếu; `cad_capabilities` có `workbench.app` |
| Không có dòng chẩn đoán nào | stderr ghi bản dựng, kho, tự mở hay nối vào, mã kho, vì sao không mở được. Không có khóa. stdout vẫn chỉ có giao thức |
| `--data-dir` tương đối thành hai kho khi hai client mở ở hai nơi | Vẫn nhận, kèm cảnh báo ghi đường dẫn đầy đủ |
| Clone bằng Git for Windows để mặc định: 744 tệp bị đổi kiểu xuống dòng, mã nguồn kernel in trong `--version` ra số khác, một test đóng gói đỏ | `.gitattributes`. Còn phải clone với `--no-checkout` chừng nào `main` chưa có tệp đó |

Hợp đồng `hsa.plate-approval/v1`, API 7, tên công cụ, mã lỗi và tệp dự án giữ nguyên. Kho của `d00a74f` dùng tiếp, không chuyển đổi.

### Phép thử

`node cad3d-mcp/scenario/personal.mjs` chép hai chương trình vào một thư mục cài có dấu và khoảng trắng, chạy từ thư mục khác, bỏ mọi
biến của người dùng. Ứng dụng trước, client trước, cùng lúc, đóng, giết và mở lại từng bên: mỗi lần `cad_capabilities`,
`cad_list_projects`, trang dự án và `/api/meta` phải cùng một kho. Rồi tấm HS-06 đi từ số tới gói mà `plate-studio verify` nhận, qua
xung đột phiên bản, chưa duyệt, và sửa sau khi duyệt. Không AI nào tham gia; chương trình bấm nút duyệt thay người trên kho tạm.
Thêm `--sdk` thì cả hai client là SDK MCP chính thức; trên Windows, CI chạy cả hai kiểu.

| Trên Windows Server 2025, checkout mới, commit `722e364c`, [lượt chạy](https://github.com/vansyson1308/cad3d/actions/runs/51678583870) | Visual Studio | Rust GNU, không Visual Studio |
| --- | --- | --- |
| Dựng ở `C:\Mã nguồn của tôi\cad 3d` | đạt | đạt |
| 15 bước của `personal.mjs` | đạt | đạt |
| `claude mcp get`: Connected; `codex mcp get`: đúng lệnh | đạt | đạt |
| Test Rust của hai chương trình | đạt | đạt |

Claude Code ở đây chưa đăng nhập: Connected nghĩa là client thật mở được chương trình, không phải một AI đã làm việc.

Bản dựng không có Visual Studio lúc đầu sập trước cả `main`: `ld` của GNU đọc sai thư viện nhập do `llvm-ar` tạo, để mười sáu hàm
của `kernel32` nằm ngoài danh sách mà Windows nạp. Liên kết bằng `rust-lld` thì đúng; cấu hình nằm trong `apps/.cargo/config.toml`.

### Chưa có

- **OWNER_CONNECTED**: chưa có lời gọi công cụ nào từ client của chủ dự án trên máy của chủ dự án.
- **TRIAL**, **PUBLIC**: chưa bắt đầu. Việc để sau có giới hạn rõ nằm ở [`backlog.md`](../apps/plate-studio/docs/backlog.md).

## J. Vòng 7.2, 2026-12-25

Mốc giao cho Mạch Lab là `bb2e5b8cb6cc6799dff623092983e37ce004f59f`, nguyên như đã thử ở mục H. Mọi điều dưới đây nằm **sau** mốc đó, trên
`claude/round7-2`; Mạch Lab không phải chờ. Chủ dự án báo đã mở chạy thử thành công trên máy của mình; ở đây không có số đo nào của lần đó.

### Mốc bàn giao, chạy lại

| Phép thử với đúng `bb2e5b8c` | Kết quả |
| --- | --- |
| Windows và Linux trên GitHub: [51738877465](https://github.com/vansyson1308/cad3d/actions/runs/51738877465), [51756379329](https://github.com/vansyson1308/cad3d/actions/runs/51756379329) | 16 trên 16 job, cả hai lượt |
| `tamper.py`, có Open CASCADE và ezdxf bên cạnh: LightDock, MORPH ONE, tấm | 49 trên 49, 55 trên 55, 40 trên 40 |
| Tấm trên Windows | 52 trên 52: tấm ở đó có lời duyệt nên thêm 12 cách sửa lời duyệt |
| Gói lành của các bản cũ | 30 trên 30 vẫn mở được |
| Phép thử của Mạch Lab `fc10cd91`, mã giữ nguyên, trên Linux: `design.mjs`, `driver.mjs`, `personal.mjs desktop` | đạt |

`ERR_NO_BUFFER_SPACE` là lỗi trình duyệt chưa mở được đường gửi. Phép thử tải lại **chỉ** với lỗi đó, nhiều nhất ba lần nữa, mỗi lần in ra
riêng; lỗi khác giữ nguyên là lỗi. `loads.test.mjs` giữ điều đó.

### Phía gọi `verify`

[`evidence.mjs`](../apps/cad3d-mcp/scenario/evidence.mjs) tách `geometryVerified` khỏi `traceVerified`, và luôn nói cơ cấu chưa kiểm. Thiếu trace là
`INCOMPLETE`, không phải đạt. Lời gọi, mã thoát và JSON thật của mười ca, từ thiếu trace tới sai một bit: [`round7-2-verify.json`](round7-2-verify.json).
Bộ kiểm của Mạch Lab dựa vào mã thoát, câu “Khớp tệp trace đi kèm”, dạng lời từ chối và tên tệp trong `segment-traces/`: cả bốn có test giữ.
`verify` không biết ai làm ra gói. Gói vỏ đèn không ghi trace nào, nên chưa đối chiếu được với tín hiệu đèn.

### Đã sửa, mỗi điều có phép thử

| Thấy ở `bb2e5b8c` | Nay |
| --- | --- |
| Trụ đỡ vừa chạm thành: có ca bị kernel từ chối muộn, có ca lành lại bị từ chối | Tính trước từ số liệu theo dung sai của kernel. Lời báo nêu đúng trụ và số cần duyệt; không tự dời trụ, không nới dung sai. Ca được nhận đọc lại được bằng cả springrep lẫn Open CASCADE |
| Trang tấm đang mở vẫn ghi “Đã lưu” sau khi chương trình giữ kho bị giết | Dải báo mất liên lạc trên cả bốn trang, mọi nút ghi bị khóa |
| Tệp được đặt lại dưới cùng số phiên bản thì số gõ tiếp theo ghi đè nó | Đọc lại mã, phiên bản và mã nội dung rồi mới cho ghi. `cad_undo` qua MCP cũng vậy |
| Địa chỉ cũ nay mở kho khác thì trang vẫn tạo được dự án ở đó | Nói rõ kho nào, và vẫn khóa |
| Lệnh ghi mất câu trả lời bị coi là việc của người khác | Trang đọc lại, nói lệnh đã vào máy, chưa, hay không rõ. Không tự gửi lại |
| Tệp `.tmp-` mồ côi nằm lại mãi | Lần mở kho kế tiếp dọn tệp của lần chạy mà khóa của hệ điều hành chứng minh đã chấm dứt. Không chứng minh được thì để nguyên |
| DXF hoán đổi hai lỗ cùng đường kính | Không phải lỗi bắt được: DXF không mang tên lỗ. `verify` nay nói vậy; tên lỗ được soát ở `holes.csv`, `review.svg` và mặt lỗ trong STEP |

API vẫn là 7. Thêm, không đổi: `run` trong `/api/meta`, tiêu đề `X-Run` tùy chọn với lỗi 409 `restarted`, trường `feature` của phát hiện về trụ đỡ. Kho có thêm
tệp rỗng `app.run-<mã>` khi chương trình đang chạy. Không công cụ MCP nào duyệt được, như trước.

### Phép thử của phần sau mốc

Chạy từ `apps`: `cargo test --release --locked`, `node --test plate-studio/e2e/*.test.mjs`, `node cad3d-mcp/scenario/personal.mjs`, và các kịch bản dưới đây.
Kết quả trên Windows và Linux của GitHub nằm ở lượt `cad3d-win-x64` của chính commit chứa mục này.

| Điều phải giữ | Phép thử |
| --- | --- |
| HS-06 duyệt R1, chỉ đổi chiều dày 6 thành 8 mm, duyệt lại, R1 giữ nguyên | `drawing.mjs`, `alone.mjs` |
| Chỉ nhập tay, chỉ Codex CLI, chỉ một client MCP | `alone.mjs hand`, `codex`, `client` |
| Claude Code đọc cấu hình và mở được chương trình | `claude mcp get` trong lượt Windows; không phải một AI đã làm việc |
| Đèn và chữ số mở lại, kho của bản cũ và ngược lại | `lightdock.mjs`, `morph.mjs`, `old-folder.mjs` |
| Kho chỉ đọc, sai kho, thiếu chương trình, hai client tranh chấp | `cargo test` của `cad3d-mcp`, `personal.mjs`, `together.test.mjs` |
| Chủ kho bị giết, tệp dở, lệnh ghi mất câu trả lời | `owner.test.mjs`, `owner.rs`, `orphans.rs` |

### Thí nghiệm một thanh

Nằm riêng ở `claude/one-bar-bench`, thư mục `experiments/one-bar`, mặc định tắt, không ứng dụng nào gọi tới. Nó xét một thanh có trục và gối đỡ trên khối
danh nghĩa, ở mọi góc của nửa vòng, và đề xuất định dạng thử `morph-cycle-lab/v1`. Mọi kích thước là minh họa, chưa có gì quay thật.

### Chưa có

- Trụ đỡ cao tới gần mép trên của đế, thấp hơn 4,5 tới 5 phần trăm triệu mm: 6 trên 336 ca vẫn chỉ bị chặn ở bước đọc lại. Muốn vào đó phải gõ số
  có từ tám chữ số thập phân; không tệp hỏng nào ra ngoài.
- `cad_undo` đọc rồi mới ghi. Trong vài mili giây ở giữa, tệp bị thay từ ngoài thì chưa được bắt. Đã sửa sau đó, cùng giới hạn còn lại: mục
  [K-undo](#k-undo).
- Kho đặt trên ổ mạng không chia sẻ khóa tệp: chưa thử.
- macOS: chưa chạy được bước nào, như ở mục A.

## K. Vòng 8, dựng chi tiết tự do có tham số, 2026-12-25

Nền là `claude/round7-2` ở `1dd122845b2de3b1b493efca7cc2b3467da16fba`, sau khi chạy lại: [51824381907](https://github.com/vansyson1308/cad3d/actions/runs/51824381907)
đạt 16 trên 16 job trên đúng commit đó. Việc nằm ở `claude/round8-parametric`, không mở PR. Mốc `bb2e5b8c` mà Mạch Lab đang ghim không đổi.

### Có gì mới

| Phần | Ở đâu |
| --- | --- |
| Mô hình khai báo `hsa.parametric-model/v1`: tham số có đơn vị, công thức là cây toán tử, biên dạng, đùn, tròn xoay, cắt, hợp, pattern tròn, phép đặt | [`apps/parametric`](../apps/parametric/README.md), [schema](parametric-model.v1.schema.json) |
| Hợp đồng cho Mạch Lab, mỗi ví dụ do chính chương trình trả lời và có test chạy lại | [`round8-contract.json`](round8-contract.json) |
| Một công cụ mới, `cad_create_model`; phần còn lại là các công cụ `cad_*` đã có | [`apps/cad3d-mcp`](../apps/cad3d-mcp/README.md) |
| Trang **Thiết kế tự do**: cây chi tiết, trục, ẩn hiện từng khối, mặt cắt, trước và sau thay đổi, feature hỏng, bảng duyệt | [`apps/plate-studio`](../apps/plate-studio/README.md) |
| Gói có STEP từng chi tiết, STEP cụm có cấu trúc sản phẩm, BOM, manifest, thiết kế mở lại được | mục “package” của hợp đồng |
| `verify --json` cho cả bốn loại; bản không có `--json` giữ nguyên chữ và mã thoát | hợp đồng, mục “verify” |

Kernel không đổi một dòng nào. Mọi khối trên hình, trong số đo và trong gói là khối của springrep; feature hỏng thì được nêu tên và không có gì đứng thay.

### Nghiệm thu cụm giá đỡ

[`stand.mjs`](../apps/cad3d-mcp/scenario/stand.mjs) đi từ kho trống bằng đúng các công cụ mà trợ lý AI có. Số mong đợi tính trong tệp đó từ công thức của đề,
không nằm trong chương trình. [`assembly_check.py`](../apps/cad3d-mcp/scenario/assembly_check.py) đọc STEP bằng Open CASCADE rồi so với cùng các số.

```bash
node cad3d-mcp/scenario/stand.mjs RA --python DOC/bin/python --seed 8
```

Trên Linux, hạt giống 8. “Open CASCADE” là số điều nó đo lại từ STEP và thấy đúng; không điều nào sai.

| Phép thử | Kết quả | Open CASCADE |
| --- | --- | --- |
| R1: N=5, x=−6, D=20, một lời gọi tạo, rồi duyệt, lưu, xuất | PASS, 3 chi tiết gốc, 7 khối | 143 |
| R2: N=7, x=4, D=24, một đề xuất, xem trước cạnh R1, duyệt lại, lưu, xuất | PASS, 3 chi tiết gốc, 9 khối, ống lót không đổi | 173 |
| Sửa từng tham số một, mỗi lần một đề xuất riêng | PASS, chỉ những gì phụ thuộc nó mới đổi | |
| Tắt rồi mở lại: mốc R1 và ZIP của nó | PASS, trùng từng byte | |
| Vật bất đối xứng, quay rồi mới dịch, góc −30° phải bị bắt | PASS | 49 |
| Ba biến thể theo hạt giống | PASS | 128, 158, 158 |
| Một ống lệch 1 mm theo X, và cả vòng ống lệch 1 mm | bị phát hiện, nêu đúng hai cặp chạm, phần giao khớp công thức; không lưu, không xuất | |
| Đề xuất cũ, vòng tham chiếu, biên dạng hở, tham chiếu không có | bị từ chối kèm mã, kho không đổi | |
| Đưa sai số cho bộ đo: lệch 0,01 mm, 0,01 mm³, sai dấu góc | cả năm đều bị báo | |
| Sửa gói rồi tính lại mọi mã băm, 67 cách, `tamper.py` | 67 trên 67 đúng như phải có | |

Dung sai khai báo trước: 1e-6 mm cho độ dài, 1e-9 tương đối cho thể tích, là phần mất đi khi ghi ra STEP rồi đọc lại. Nó không nói gì về lắp ghép.

### Thử mù: chỉ có lời của công cụ

Một agent AI của môi trường phát triển được giao hai thiết kế mà không tệp nào ở đây có sẵn. Nó chỉ được đọc
những gì server tự nói về mình, và gọi server qua một chương trình gọi hộ. Đó không phải trợ lý AI của chủ dự án.

| Thiết kế | Kết quả |
| --- | --- |
| Ke góc một khối: đế, thành đứng, gân, hai lỗ dài, vòng sáu lỗ; rồi một đề xuất đổi thành tám lỗ, thành cao 80, dày 10 | dựng được ngay lần tạo đầu, 71009,1894 rồi 92434,8360 mm³ |
| Trục bậc, hai gối đỡ chung một chi tiết gốc, puli rãnh chữ V | dựng được ngay lần tạo đầu, bốn khối, 157598,4185 mm³ |

Thể tích, hộp bao, khe hở và phần giao đều khớp số nó tự tính. Nó không thấy số đo nào sai. Lời của công cụ thì có chỗ
làm nó hiểu nhầm, nay đã sửa: dao cắt không chạm khối nay nằm trong `warnings` của đề xuất, và hướng v của mặt phẳng
được nói rõ. Câu báo xung đột vẫn nói “từ một cửa sổ khác” cả khi chỉ là phiên bản cũ: câu đó nằm trong hợp đồng vòng 7 đã
giao, nên giữ nguyên. Hãy đọc mã `conflict`.

Một điều giữ nguyên và nói rõ trong công cụ: các lỗ dính vào nhau hay chạy ra ngoài mép vẫn là khối hợp lệ, nên trạng thái
vẫn là `ready`. Phải so `throughHoles` với số lỗ định làm. Chưa có luật về bề dày thành hay khoảng cách tới mép cho loại này.

### Bài thử của phía Mạch Lab bắt được hai lỗi

**Chi tiết đổi mà báo là không đổi.** Chạy bài thử của Mạch Lab (`tham-so.mjs`, mô hình và công thức do bên đó tự viết) trên một bản trước mốc bàn giao thì hỏng ở
bước đổi riêng `x`: CAD3D xếp giá đỡ vào nhóm chi tiết không đổi, dù các lỗ đã dời chỗ. Lý do: hai bên chỉ được so bằng thể
tích, hộp bao, số lỗ và số lần đặt, mà dời lỗ thì bốn con số đó giữ nguyên. Người duyệt đọc đúng bảng này.

Nay hai khối được so từng mặt, từng cạnh và từng đỉnh. Khác tên feature, khác cách viết công thức hay khác thứ tự dao cắt mà
ra cùng một khối thì vẫn là cùng chi tiết. Mỗi chi tiết trong `difference` có thêm `sameShape`, trang có dòng "Hình dạng: như
cũ, đã đổi". Phép thử: `stand.rs` (`a_hole_that_moves_changes_its_part_though_no_figure_of_it_does`,
`a_part_told_otherwise_and_made_alike_is_the_same`), `model.test.mjs`, kịch bản `stand.mjs`.

**Phiên client 7.2 đang mở mất kho sau khi nâng cấp.** Vòng 8 đã nâng số `api` trong `GET /api/meta` từ 7 lên 8, mà chương
trình đã giao chỉ hỏi tiếp bàn làm việc trả lời đúng số của nó. Phiên cũ vì vậy bị từ chối (`shut`) cho tới khi mở lại. Vòng
này chỉ thêm yêu cầu mới, không đổi yêu cầu cũ nào, nên số trở về 7; loại mới được khai ở `meta.parametric`. Đã chạy
`node cad3d-mcp/scenario/still-open.mjs CŨ MỚI` với chương trình thật của `bb2e5b8c`: phiên cũ đọc, đề xuất, áp dụng, lưu sau
khi người duyệt, lùi và xuất được tấm, đèn và chữ số mà không phải mở lại. Phiên cũ không thấy dự án loại mới và không đụng vào.
Chiều ngược lại vẫn từ chối: chương trình vòng 8 gặp bàn làm việc 7.2 đang mở thì báo phải đóng bản đó, vì bản đó không có
loại mới. Sau khi quay về 7.2, phiên client của vòng 8 còn mở cũng nhận câu trả lời này.

### Thời gian và độ lớn

Đo bằng [`limits.mjs`](../apps/cad3d-mcp/scenario/limits.mjs) trên máy Linux bốn luồng, Xeon 2,30 GHz, mỗi cỡ một lần:

| Cụm | Khối | Mô hình gửi đi | Tạo và soát | Câu trả lời | Đo mọi khối |
| --- | --- | --- | --- | --- | --- |
| Đĩa tám lỗ, tám ống, một pattern | 9 | 1 057 byte | 80 ms | 3 219 byte | 2 ms, 7 310 byte |
| Như trên, 32 ống | 33 | 1 058 byte | 342 ms | 9 660 byte | 2 ms, 20 381 byte |
| Như trên, 64 ống | 65 | 1 059 byte | 853 ms | 18 879 byte | 4 ms, 38 503 byte |
| Như trên, 127 ống | 128 | 1 060 byte | 2 188 ms | 36 306 byte | 6 ms, 73 698 byte |
| Tám lỗ và tám chốt, khai báo từng cái | 9 | 2 344 byte | 82 ms | 2 502 byte | 2 ms, 7 995 byte |
| Như trên, 32 | 33 | 7 966 byte | 486 ms | 5 348 byte | 4 ms, 23 977 byte |
| Như trên, 62 | 63 | 15 022 byte | 1 405 ms | 8 911 byte | 6 ms, 44 006 byte |

`tools/list` dài 69 992 byte, `cad_capabilities` không nêu loại dài 20 060 byte. Quá giới hạn thì bị từ chối trước khi gọi kernel.

### Giới hạn

- **Của kernel:** mô hình tới 1000 mm; hai khối cách nhau dưới 1e-7 mm coi là chạm.
- **Của phần gọi qua MCP:** số tham số, chi tiết, lần đặt, bản sao và độ dài lời gọi, để một câu trả lời còn gửi và đọc được. Có trong `limits`.
- Sweep, fillet và chamfer: kernel có, chưa quảng bá qua MCP vì chưa thử đủ.
- Cụm chỉ có phép đặt. Không khớp, không ràng buộc lắp ghép, không chuyển động, và không câu nào nói về độ bền hay gia công được.

### Trụ đỡ đèn sát mép trên

Ca còn mở từ mục J nay có test giữ: trụ thấp hơn mép 4,6 tới 4,8 phần trăm triệu mm thì tệp vẫn bị chặn ở bước đọc lại, chưa được báo sớm.
Không nới dung sai. Xem `posts.rs` của `lightdock`.

### Chưa có

- **OWNER_CONNECTED**: chưa có lời gọi công cụ nào từ client của chủ dự án trên máy của chủ dự án.
- Trừ bài thử mù ở trên, bên gọi công cụ trong mọi phép thử là một kịch bản, không phải một mô hình AI.
- macOS: chưa chạy được bước nào, như ở mục A.
- Kho trên ổ mạng, FAT hay exFAT: chưa thử.

## Đưa về main

**Mục này là kế hoạch của vòng 11.** Từ CONNECT-07 mã đi theo từng nhóm qua `integration/connect-06`, ghi ở [`connect-07-integration.md`](connect-07-integration.md).

Lúc viết: chưa làm và không tự làm, cần chủ dự án cho phép. `main` là tổ tiên của mọi nhánh từ `claude/round8-parametric` tới `claude/round11-personal`, mỗi nhánh nối tiếp nhánh trước, nên không có gì phải
gỡ xung đột, và nhánh nào cũng đã chứa trọn bốn PR nháp #1 tới #4, `claude/round7-approval` và `claude/round7-2`. Khi được phép:

1. Mở **một** PR nháp vào `main`, từ nhánh mà chủ dự án chọn đóng băng. Không mở thêm PR chồng lên #1 tới #4.
2. Chờ các kiểm tra của `ci.yml` và `plate-studio.yml`. Các job macOS cần GitHub cấp máy; lần gần nhất chúng bị hủy khi chưa chạy bước nào.
3. Chủ dự án tự merge, bằng **merge commit**. Squash thì các commit Mạch Lab đang ghim không còn nằm trong lịch sử của `main`.
4. Giữ mọi nhánh từ `claude/round7-approval` tới `claude/round11-personal` chừng nào còn commit Mạch Lab nào ghim một SHA trên chúng.
5. Đóng các PR đã nằm trọn trong `main`. Rồi sửa tài liệu ở một commit riêng: bỏ `--branch claude/round11-personal`, đổi
   liên kết nhánh trong `README.md` sang `main`.

## K-undo

Mục J còn để mở: `cad_undo` đọc rồi mới ghi, và tệp bị thay từ ngoài ở giữa thì mất. Lỗi này không riêng `cad_undo`: mọi lệnh ghi của tấm, đèn và chữ số
đi cùng một đường, và cả tệp đề xuất.

### Tái hiện

Phép thử đặt một “chương trình khác” vào đúng lúc tệp tạm đã ghi xong và chưa đổi tên, qua `Disk`, không chờ và không may rủi. Trên mã của `731cb7a`:

| Tầng | Trước khi sửa |
| --- | --- |
| `cad_undo` qua MCP | báo thành công, tệp của chương trình kia mất |
| `POST …/step` của tấm, đèn, chữ số | cả ba trả 200, tệp kia mất |
| `Shelf::change` của kho | trả `Ok`, tệp kia mất |

### Nay

- Kho nhớ nguyên các byte đã đọc. Khi bản mới đã nằm trọn trên đĩa và ngay trước khi đổi tên, nó đọc lại tệp đích và so từng byte. Khác, mất hay không đọc được
  thì không ghi: `409 changed_outside`, trường `file` nói vì sao, tệp của chương trình kia còn nguyên.
- Tệp chưa có lúc đọc thì được đặt tên bằng liên kết cứng, không bao giờ đè lên tệp vừa xuất hiện. `approval.key` lần đầu cũng vậy: khóa vừa được chép về cùng kho thì được dùng,
  không bị khóa mới đè.
- Ngay sau khi đổi tên, kho nhìn lại chính tệp vừa bị thay. Có ai vừa viết vào đó thì tệp ấy về lại chỗ cũ và lệnh cũng bị từ chối. Không về được thì nó nằm ở `MÃ.outside-….json`,
  và câu trả lời nêu tên tệp.
- Lần đọc sau nạp tệp đang có trên đĩa thành phiên bản kế tiếp, người sửa là `outside`. Kho, `cad3d-mcp` và trang đều không tự ghi lại; trang đọc lại rồi chờ người bấm.
- Bản bị từ chối không được giữ: chưa ai được báo là đã lưu, và người gọi còn đủ để gửi lại.
- Gói xuất vẫn được giao, kèm `recordedInProject: false`, vì nó làm từ một mốc không đổi.

Thêm, không đổi: mã `changed_outside` với `file` và, khi có, `aside`. Không xóa hay làm mới kho để tránh lỗi.

### Giới hạn

- Đây là phát hiện, không phải khóa. Chương trình không xin khóa mà đặt tệp vào giữa lần đọc lại và lệnh đổi tên liền sau đó thì tệp ấy vẫn mất, không ai biết. Có một phép thử ghi đúng
  giới hạn này. Thư viện chuẩn của Rust không có lệnh “thay nếu vẫn là tệp đó”. Dời tệp cũ đi trước rồi mới xem thì bắt được, nhưng có lúc kho không có tệp nào của dự án: mất điện hay chương
  trình đồng bộ thấy lúc đó thì tệ hơn.
- Trên Linux và macOS, chương trình đã mở tệp cũ từ trước và viết tiếp sau lần nhìn lại thì phần đó mất. Trên Windows, tệp đang bị mở để ghi thường làm lệnh đổi tên hỏng, khi đó không ghi gì.
- Chương trình kia đè lên sau khi ta đã ghi xong thì bản của ta mất. Lần đọc sau nói đó là thay đổi từ ngoài, không lấy lại được.
- Đĩa không có liên kết cứng (FAT, exFAT, vài ổ mạng) thì không có lần nhìn lại, và tệp mới chỉ được kiểm là chưa có. Chưa thử trên đĩa như vậy.

Chép bản sao lưu về thì tắt bàn làm việc và các client trước, như [`build-ca-nhan.md`](build-ca-nhan.md) dặn.

### Phép thử

| Điều cần đúng | Chạy bằng |
| --- | --- |
| Undo của tấm, đèn, chữ số gặp tệp vừa được đặt vào: bị từ chối, tệp kia nguyên từng byte, đọc lại rồi làm lại được | `outside.rs`, cả ở API và ở kho |
| Tệp bị thay, viết đè, cắt cụt, xóa, hay thành thư mục; mọi lệnh ghi; tạo mới; tệp thứ hai tới khi đang nhận tệp thứ nhất | `outside.rs` |
| Viết vào đúng lúc đổi tên: tệp về chỗ cũ, hoặc nằm riêng và còn đó khi mở lại | `outside.rs` |
| Giới hạn còn lại, và nhiều luồng của chính chương trình không bao giờ bị nhầm là người ngoài | `outside.rs` |
| Chương trình bị tắt đúng lúc đổi tên: dự án còn nguyên, tên tạm được dọn | `orphans.rs` |
| `cad_undo` qua MCP báo mã và cách đi tiếp | `owner.rs` của `cad3d-mcp` |
| Trang đọc lại, giữ số đang gõ, và chỉ ghi lại khi người dùng bấm | `answers.test.mjs` |

## L. Vòng 9, khớp cơ khí và kiểm tra chuyển động, 2026-12-26

Nền là `claude/round8-parametric` ở `1ee641896dc4c731adff2a60ca924a8215c6e637` ([51847765550](https://github.com/vansyson1308/cad3d/actions/runs/51847765550), 16 trên 16 job).
Việc nằm ở `claude/round9-motion`, không mở PR. Nhánh vòng 8 không có commit nào thêm. Kernel không đổi một dòng.

### Có gì mới

| Phần | Ở đâu |
| --- | --- |
| Bộ giải động học, tách khỏi hình vẽ: cây khớp, vòng kín phẳng, bậc tự do, khớp thừa, thiếu, mâu thuẫn, kỳ dị; hỏi góc nào cũng được, theo thứ tự nào cũng ra cùng số | [`apps/kinematics`](../apps/kinematics/README.md) |
| Quét va chạm trên cả đoạn, từng cặp, có chứng minh; chỗ nào không chứng minh được thì nói là không | cùng chỗ, `scan` |
| Khối `motion` (`hsa.motion/v1`) và `requirements` (`hsa.requirements/v1`) trong mô hình, tùy chọn, nằm trong cùng mã nội dung | [`apps/parametric`](../apps/parametric/README.md), [schema](parametric-model.v1.schema.json) |
| Ba công cụ mới: `cad_motion_solve`, `cad_motion_scan`, `cad_motion_export`; `cad_preview` nhận góc. Tổng 23 | [`apps/cad3d-mcp`](../apps/cad3d-mcp/README.md) |
| Thanh **Chuyển động**, quét cả hành trình, bảng duyệt có kết quả quét, trục và rãnh trên hình | [`apps/plate-studio`](../apps/plate-studio/README.md) |
| Hồ sơ hành trình: bảng tư thế, phần dư, kết quả quét, STEP từng góc; `verify` giải và quét lại từ đầu | mục “export” của hợp đồng |
| Hợp đồng cho Mạch Lab, mỗi ví dụ do chính chương trình trả lời và có test chạy lại | [`round9-contract.json`](round9-contract.json) |

Số `api` vẫn là 7; chỗ mới được khai ở `meta.motion`. Mô hình không có hai khối mới thì mã nội dung, báo cáo và gói xuất giữ nguyên từng byte.

### Luật duyệt

Mô hình có khớp chỉ duyệt được khi cả khoảng của trục dẫn đã được quét cho **đúng mã nội dung đó** và không còn lỗi. Có chỗ chồng nhau hay khớp vượt giới hạn
thì không duyệt được. Có chỗ chưa chứng minh thì người duyệt thấy bao nhiêu đoạn, bao nhiêu độ, và lời duyệt giữ lại đúng các số đó. MCP không duyệt được.
Kéo thanh góc, chạy, quét không tạo phiên bản, đề xuất hay lời duyệt nào.

### Nghiệm thu

[`motion.mjs`](../apps/cad3d-mcp/scenario/motion.mjs) đi từ kho trống bằng đúng các công cụ mà trợ lý AI có; người duyệt là Chromium bấm trên trang. Số mong đợi là
công thức viết trong kịch bản, không nằm trong chương trình. [`motion_check.py`](../apps/cad3d-mcp/scenario/motion_check.py) đọc hồ sơ bằng Open CASCADE và công thức riêng của nó.

```bash
node cad3d-mcp/scenario/motion.mjs motion-out --python DOC/bin/python --seed 9
```

| Phép thử, hạt giống 9, Linux | Kết quả |
| --- | --- |
| A, hai con trượt: 361 góc nguyên và 37 góc khác, xuôi, ngược, lặp, nhảy | lệch lớn nhất 1,1e-14 mm, RMS 2,0e-15 mm; hành trình 24 và 16 |
| R2: B bán kính 10, pha −15° | X như cũ, hành trình Y 20; R1 còn nguyên từng byte |
| Biến thể theo hạt giống; cả cụm quay, nghiêng và dời | 1,2e-14 mm; 4,8e-14 mm trong hệ của cụm |
| Tay quay, thanh truyền, con trượt lệch tâm | 3,6e-14 mm |
| Quét A cả vòng | 6 trên 6 cặp hở ở mọi góc, khe ít nhất 0,078 tới 0,098 mm |
| B, chốt gặp trụ giữa hai góc không chạm | bắt được từ 1,927 tới 3,073°, chứng kiến ở 2,5°, phần chung 3,92699 mm³, đúng bằng công thức |
| Ba vật cản khác theo hạt giống, lệch khỏi giữa | bắt được cả ba |
| Vật cản cách đường đi 0,001 mm; chạm đúng một điểm | hở; “chưa kết luận”, không nói là hở |
| Bỏ khớp rãnh, thêm khớp mâu thuẫn, vượt hành trình, trục nghiêng, rãnh ngắn, nội dung cũ | mỗi ca một mã, không ca nào có tư thế giả |
| Hồ sơ R1, R2, tay quay | PASS; hồ sơ chẩn đoán của ca va chạm: INCOMPLETE, không bao giờ PASS |
| Đưa sai số cho bộ đo: 0,00002 mm, sai dấu góc | bị báo |

Đây là hình học danh nghĩa trên khớp lý tưởng. Chưa có gì được đo trên vật thật: `physicallyMeasured` luôn là `false`.

### Lượt soát độc lập trước khi chốt

Một lượt soát riêng thử phá bộ giải, phép quét, gói xuất và yêu cầu về lỗ. Mỗi lỗi dưới đây đã sửa và có phép thử:

| Lỗi | Nay |
| --- | --- |
| Hai vòng kín nối tiếp che mất một tư thế kỳ dị | báo `singular` |
| Chi tiết không dựng được bị bỏ khỏi phép quét mà không ai nói | cả hành trình là chưa chứng minh, `withoutSolid` kể tên, không duyệt được |
| Hồ sơ sửa `scan.json` rồi nhận là hết giờ qua được `verify`; hồ sơ hết giờ thật thì bị từ chối | so từng cặp với lần quét lại, hết giờ thật thì vẫn mở được và không bao giờ là PASS |
| Gói xuất có thể chứa một lần quét khác lần người duyệt đã xem | `cad_motion_export` trả `stale_approval`, trang cho duyệt lại, `verify` báo `scan_mismatch` |
| Khớp có giới hạn vắt qua 180° bị báo vượt hành trình khi đặt ở phía bên kia | nhận đúng vòng quay nằm trong giới hạn |
| Hai góc đối xứng cùng khe nhỏ nhất: Linux và Windows nêu hai góc khác nhau | nêu góc nhỏ nhất trong các góc bằng nhau tới 1e-9 mm |
| Thành hình nêm cùn, mở hơn 11°, mỏng hơn mức yêu cầu mà vẫn đạt | hai mặt phẳng không gặp nhau, mở dưới 45°, được so ở đầu mỏng |

Tiếp xúc đã khai chỉ cho phép chồng trong đúng vùng và không sâu hơn `depth` đã khai; độ sâu nêu ra là chặn trên. Sâu hơn hoặc ra ngoài vùng là `overlap`.

### Giới hạn

- Một đầu vào là góc của một khớp quay. Vòng kín phải phẳng; vòng không phẳng bị trả `loop_unsupported`. Không bánh răng, cam, xích, lực, mô-men hay ma sát.
- Chứng minh dựa trên chặn trên đã suy ra cho mặt phẳng, trụ, nón, cầu và xuyến. Mặt khác chỉ được đo, và cặp ấy nói rõ `measuredTriangles`.
- Hai khối chạm nhau mà không chồng luôn là “chưa kết luận” hoặc “chạm”, trừ khi chỗ tiếp xúc đã được khai.
- Hồ sơ STEP ghi một tư thế mỗi tệp. Không tệp STEP nào chứa chuyển động.
- Yêu cầu về lỗ nhận ra lỗ từ hình đã dựng. Trường hợp không chứng minh được thì là chưa đạt nếu mục đó bắt buộc.
- Lỗ xuyên là lỗ mở ở cả hai đầu. Đầu kia mở vào một khoang còn lối ra khác thì vẫn là xuyên. Đáy mỏng không quá 1e-6 mm coi như không có.
- Cặp tiếp xúc có chồng thể tích thì quét chậm hơn hẳn: vài giây tới khoảng 16 giây mỗi vòng trong các ca đã đo. Phép quét chạy nền, có tiến độ và hủy được.
- Ba tay quay thẳng hàng, tùy chỗ đặt, có khi bị báo `joints_contradict` thay vì `singular`. Từ chối là đúng, lý do nêu ra thì sai.
- `verify` không so được tên phiên bản bộ giải, bộ quét và kernel ghi trong `manifest.json` với chương trình đã viết ra hồ sơ. Với lần quét tự nhận là hết giờ, một số mục phụ
  của báo cáo (danh sách đoạn, cách chứng minh) không so được; hồ sơ như vậy không bao giờ là PASS.
- Một cầu vật liệu mỏng 0,01 mm bắc qua miệng lỗ có thể không bị nhận ra khi soát yêu cầu về lỗ.
- `problems` về giới hạn khớp chỉ thử mỗi 5°. Phép quét chứng minh giới hạn riêng, và duyệt cần phép quét ấy.
- Trang mới thử trên Chromium. Chưa thử cảm ứng thật, trình đọc màn hình hay cụm nhiều chi tiết. Ở bề rộng 390 px tên các khớp có thể sát nhau.
- “Trước” trên trang chỉ đổi hình, không đổi số. Vài lý do của kernel còn bằng tiếng Anh. `cad_compare` với `from: "draft"` trả `notFound`.
- Một lần trong CI trang mở mất hơn 30 giây (commit `7dee2b35`). Chưa rõ nguyên nhân, chưa gặp lại.

### Lên bản và quay lại

`old-models.mjs` chạy hai chương trình thật trên cùng một thư mục. Bản vòng 8 gặp dự án có khớp hay yêu cầu về lỗ thì báo `damaged` và không ghi gì; bản vòng 9 mở lại thì
khớp, yêu cầu, mốc và lời duyệt còn đủ. Phiên client vòng 8 còn mở trên bàn làm việc vòng 9 sửa được tham số mà không mất khớp; gửi cả mô hình thiếu khớp thì bị từ chối
(`block_dropped`). `old-folder.mjs` với bản vòng 6 và `still-open.mjs` với bản 7.2 cũng đạt như trước.

### Chưa có

- **OWNER_CONNECTED**: chưa có lời gọi nào từ client của chủ dự án trên máy của chủ dự án.
- Bên gọi công cụ trong mọi phép thử là kịch bản, không phải một mô hình AI.
- macOS chưa chạy được bước nào. Kho trên ổ mạng, FAT hay exFAT chưa thử. Trụ đỡ đèn sát mép và chương trình ngoài không xin khóa: như đã ghi ở mục K và K-undo.
- Quan hệ truyền quay lý tưởng (chiều và tỉ số): tùy chọn trong đề, chưa làm.

### 9.0.2: nguồn của từng tham số và chỗ nào đã dời

Chỉ cho thiết kế tự do; `fieldOrigins` của tấm giữ nguyên.

#### Nay

- Mỗi tham số có `how` (`direct` hoặc `expression`, đọc từ mô hình, không lưu) và `source.by` (`user`, `agent`, `unknown`). Chỉ hai thứ là chứng cứ:
  số gõ rồi áp dụng trên trang, trong phiên của trang, do máy chủ tự ghi (`page`); và lời một chương trình khai kèm chứng cứ bằng chữ (`told`), được
  chép lại như lời nó nói. Không suy từ giá trị, tên client hay ai gửi.
- Nguồn nằm cạnh mô hình trong tệp dự án (`sources`), không có trong mã nội dung, gói xuất hay lần duyệt (từ vòng 10 thì có trong hai thứ sau, xem mục M). Không có nguồn nào thì tệp giữ đúng dạng cũ.
  Mốc, bước hoàn tác và đề xuất đang chờ giữ nguồn của chính trạng thái đó. Nhập từ tệp thì tất cả thành `unknown`.
- Mỗi nguồn giữ luôn giá trị nó nói tới. Chương trình khác đổi số ngay trong tệp thì nguồn cũ không còn dùng cho số mới.
- `difference` có `occurrences`: từng chỗ đặt được thêm, bỏ, dời, xoay, kèm quãng dời và góc xoay; `roundsMoved` cho lỗ hoặc trụ dời chỗ. Trang, `cad_propose` và
  `cad_compare` đều nêu.

#### Giới hạn

- `page` phân biệt trang với công cụ, không phân biệt người với chương trình điều khiển trình duyệt: mức chắc chắn như phiên duyệt. Tệp dự án không có dấu niêm, nên
  chương trình ghi được vào kho thì cũng viết được một nguồn giả.
- Kernel không nói vách tròn nào thành vách nào. `roundsMoved` ghép các vách cùng phía, cùng đường kính, cùng hướng theo quãng ngắn nhất, và chỉ khi số lượng hai bên bằng nhau.
- Các bản của một pattern theo số thứ tự. Thêm một bản có thể làm mọi bản khác đều đổi chỗ.
- Bản cũ (vòng 8) coi tệp có nguồn là `damaged` và để nguyên. Muốn quay về bản cũ thì các dự án đó không mở được cho tới khi có lại bản mới.

#### Phép thử

| Điều cần đúng | Chạy bằng |
| --- | --- |
| Nguồn: mặc định, lời khai, đổi giá trị, hoàn tác, mốc, nhập tệp, từng mã từ chối, trang so với chương trình; lời duyệt cũ, khóa kho, `changed_outside`, mở lại | `sources.rs` của `plate-studio` |
| Ống thứ hai dời 1 mm theo X: thể tích như cũ, báo dời đúng 1 mm | `stand.rs` của `parametric`, `models.rs` của `cad3d-mcp` |
| Trang: nguồn ở cây tham số, đánh dấu số chưa rõ ở bảng duyệt, bảng chỗ đặt đã dời | `model.test.mjs` |
| Bản vòng 8 và bản này trên cùng một thư mục, cả hai chiều | `old-models.mjs` |

## M. Vòng 10, từ đường mong muốn tới cơ cấu một trục

Đang làm trên `claude/round10-inverse`, từ nền `7627a277`. Hợp đồng với Mạch Lab: [`round10-contract.json`](round10-contract.json).

### 10.0: duyệt không phải là đạt

Lỗi tái hiện được bằng test đỏ trên mã vòng 9, nay đã sửa:

| Lỗi | Nay |
| --- | --- |
| Phép quét không chứng minh được một khớp nằm trong giới hạn vẫn được coi là sạch: `verify` cho PASS | tầng `clearance` là INCONCLUSIVE với mã `bounds_unproven`; `verify` trả INCOMPLETE |
| Mốc đã duyệt mà quét chưa chứng minh hết mang nhãn và tên tệp như mốc đã đạt | nhãn riêng, tên tệp có `-CHUA-CHUNG-MINH` |
| Quét một phần hành trình vẫn hiện dấu đạt trên trang | dấu “cần chú ý”, kết luận “chưa kết luận được” |
| Đổi nguồn của một số mà lời duyệt cũ vẫn còn | `stale`, lý do `sourcesChanged` |

Yêu cầu mới, không phải lỗi cũ:

- **Kết luận kỹ thuật** (`conclusion`) tách khỏi lời duyệt: PASS, FAIL, INCONCLUSIVE hoặc BLOCKED, theo tầng `freedom` và `clearance`, kèm mã lý do. Có ở
  `cad_motion_scan`, `cad_motion_export`, trang duyệt, `manifest.json` và `verify`. Chỉ PASS mới được gọi là đạt. Thiếu dữ liệu là BLOCKED, không bao giờ là 0 lỗi.
- **Nguồn số và giả định đi cùng lời duyệt và gói.** Trang duyệt có mục Giả định. Gói dạng mới (`schemaVersion` 2) có `sources.json`; tráo hay sửa rồi tính lại mã thì
  `verify` báo `sources_mismatch`. `page`, `told`, `unknown` giữ nguyên nghĩa.
- **Chỉ mất đúng phần phụ thuộc.** Đổi nguồn: mất lời duyệt, còn kết quả quét. Đổi yêu cầu về lỗ: mất lời duyệt, kết quả quét được nhận lại dưới mã nội dung mới vì không khối
  hay khớp nào đổi. Đổi pha, kích thước, khớp hay khoảng của trục dẫn: mất cả hai.
- **Tương thích.** Gói vòng 8 và 9 mở được và giữ kết luận cũ của chúng. Mốc duyệt từ vòng 9 xuất ra đúng tệp cũ từng byte. Trước lần ghi đầu tiên theo dạng mới, tệp cũ được
  giữ ở `backup/models`; không giữ được thì không ghi.

| Điều cần đúng | Chạy bằng |
| --- | --- |
| Hết giờ giữa hai mẫu sạch, quét một phần, thiếu cặp, thiếu khối, sửa kết luận hoặc nguồn rồi tính lại mã | `journey.rs`, `package.rs`, `conclusion.rs` của `parametric` |
| Đổi nguồn, đổi pha, đổi yêu cầu; sao lưu và phục hồi trên bản sao; kho không giữ được bản cũ | `motion.rs`, `sources.rs` của `plate-studio` |
| Trang: kết luận, giả định, đã duyệt mà chưa đạt | `motion.test.mjs` |
| Chương trình vòng 9 thật và bản này trên cùng một kho, đi và về | `old-yes.mjs` |

### Từ đường tới cơ cấu

Số liệu, chi phí, ngân sách sai số, cách kiểm từng mục và lệnh chạy lại: [`round10-results.md`](round10-results.md). Vì sao dựng như vậy: [`round10-decision.md`](round10-decision.md).

| Lát | Commit | Có gì | CI |
| --- | --- | --- | --- |
| Hợp đồng 10A | `f7f0713c` | schema, đầu vào mẫu tốt và xấu, bản 1 | |
| 10.0 | `e2d72769` | duyệt tách khỏi kết luận, nguồn đi cùng lời duyệt và gói, bản 2 | |
| 1 | `b075bef8` | khớp `cam_roller` và `point_on_plane`, bộ tổng hợp ba cam, chấm theo góc với chặn trên, quét cả cam và con lăn, bản 3 | 51953473262, 16/16 |
| 2 | `8cb7f8f2` | gói có `path-proof.json`, `samples.csv`, `assembly.json`, DXF cam; kiểm độc lập bằng Open CASCADE, bản 4 | 51959329937, 16/16 |
| 3 | commit sau `8cb7f8f2` | trang chồng hai đường, sửa điểm rồi tổng hợp lại, so R1 và R2; cam khít trục và luật `joint_apart`; số tam giác; gói vòng 9 lại mở được, bản 5; giả định `held_fixed`, bản 6 | trong lời bàn giao |

Điều dễ quên:

- **Chữ nằm trong gói là một phần của gói.** `verify` dựng lại từng tệp rồi so. Thêm một vế vào câu giải thích `travel` ở lát 1 đã làm mọi gói vòng 9 bị từ chối, và CI không thấy vì `old-yes.mjs` cần
  chương trình cũ. Nay `parametric/tests/fixtures` có hai gói do chính bản vòng 9 làm ra. Đổi dạng gói thì thêm một gói của dạng cũ vào đó trước.
- **Báo cáo quét được băm** và lời duyệt giữ mã đó. Số đo của lần chạy (giây, tam giác) nằm ở phong bì `scan`, không nằm trong báo cáo.
- `fixed` chỉ là lời khai. Hai khối phải thật sự áp vào nhau, nếu không là `joint_apart`.
- Mục tiêu không được đọc trong bộ giải. `without_the_target_it_goes_as_before` bỏ mục tiêu khỏi mô hình rồi so từng bit.

| Điều cần đúng | Chạy bằng |
| --- | --- |
| Cam và con lăn so với công thức đóng, biên dạng đọc từ khối | `cams.rs`, `walls.rs` của `kinematics`; `cams.rs` của `parametric` |
| Bài chuẩn, đổi pha, bất khả thi, biến thể theo seed | `synthesis/tests` |
| Kho, HTTP, MCP | `path.rs` của `plate-studio`, `round10.rs` của `cad3d-mcp` |
| Trang | `way.test.mjs` |
| Cả đường đi qua MCP thật, duyệt trên trang, xuất, mở nguội, Open CASCADE | `path.mjs`, `path_check.py` |

## N. Vòng 10.1, nguồn từng đoạn và bằng chứng kiểm lại được

Trên `claude/round10-1-proof`, từ nền `e8ae2bde`. Commit chương trình để ghim: `eaaaa94a`; sau nó chỉ có tài liệu. Lab đã kiểm cùng nó ở `ef18ce7e`. Chưa đóng băng, chưa phát hành. Kết quả, bảng trước và sau, giới hạn: [`round10-1-results.md`](round10-1-results.md). Việc trước khi đóng băng: [`freeze-checklist.md`](freeze-checklist.md).

Thay đổi về dạng dữ liệu, tất cả đều đọc được dạng cũ:

| Thứ | Mới | Khi nào |
| --- | --- | --- |
| Nguồn số | `hsa.sources/v2` | khi bản này ghi hay sửa một mục tiêu; mục tiêu ghi từ vòng 10 mà chưa sửa thì vẫn là v1, đúng từng byte |
| Gói | `schemaVersion` 3 | đi cùng `hsa.sources/v2` |
| Tệp dự án trong kho | dạng 3 | như trên; tệp trước đó được giữ ở `backup/models` |
| Báo cáo ghép với Lab | `hsa.path-integration/v2`, `hsa.timed-policy/v1` | do Mạch Lab viết; CAD3D công bố dạng, chính sách và fixture |
| Tóm tắt | `hsa.path-summary/v1` | chỉ trong câu trả lời, không bao giờ nằm trong gói |

Điều dễ quên:

- **Nguồn đi theo trị, không theo chỗ.** Đổi trị ở một chỗ thì chỗ đó thành `unknown`. Chỗ được suy ra từ nó cũng vậy. Đoạn gửi lại mà không có ID thì là đoạn mới.
- **`unproved` khác `broken`.** `broken` luôn có góc và đoạn làm phản ví dụ. `unproved` nghĩa là không góc nào vi phạm mà biên chứng minh không đủ. Đừng gộp, đừng khuyên hạ `levels.clear`.
- **`unchecked: []` không có nghĩa là đã kiểm hết.** Nó chỉ nói về các ngưỡng. Điều không ai kiểm nằm ở `notChecked`, tầng chưa chấm nằm ở `layers`.
- Câu giải thích trong báo cáo quét được băm, kể cả thứ tự các cặp. Đổi thứ tự là làm hỏng lời duyệt cũ, nên chỉ sửa lời mô tả của công cụ.
- Trang đang quét thì trang thứ hai mở chậm khoảng 5 giây. Vòng 10 cũng thế, đã đo; `given.test.mjs` chờ 40 giây.

| Điều cần đúng | Chạy bằng |
| --- | --- |
| Nguồn từng chỗ ở kho, HTTP, gói, nhập, hoàn tác, mở nguội | `target_sources.rs` của `plate-studio` |
| Công cụ, lô góc, câu trả lời gọn, mục tiêu dài | `round10.rs` của `cad3d-mcp` |
| Tóm tắt và hai phía của ngưỡng | `proof.rs` của `synthesis` |
| Trang: ai cho đoạn nào, gõ lại một điểm, màn hẹp | `given.test.mjs` |
| Chương trình vòng 10 thật và bản này trên cùng một kho, đi và về | `old-places.mjs` |
| Sửa gói rồi tính lại mã | `tamper.py` với gói R2 của `path.mjs` |
| Thăm dò đầu ra phụ, không phải cổng | `aux-output.mjs` |

## O. Vòng 11, bản cá nhân

Trên `claude/round11-personal`, từ nền `913135ab`. Kết quả, cách thử và giới hạn: [`round11-results.md`](round11-results.md). Hợp đồng: [`round11-contract.json`](round11-contract.json). Commit được giao
là commit mà Mạch Lab ghim ở `cad-sha.txt`; trang này không ghi SHA của chính nó.

Điều dễ quên:

- **Tệp trong kho và gói không đổi dạng.** Nguồn `mixed` được giữ là lời của agent, với câu chữ theo một khuôn. Bản cũ đọc được và không bao giờ hiểu cả con số là của người dùng.
- **`scope` tính từ khớp, không từ tên.** Chi tiết nào mà bỏ đi thì các khớp còn lại không giữ được đầu công tác, nó mới có phần trong kết quả. Con trượt phụ cưỡi trên chuỗi chính vẫn là `notJudged`.
- **Câu chữ không phải kết luận**, trong `verify`. Nhưng lời duyệt vẫn băm cả báo cáo quét. Lời duyệt theo câu của vòng 10 được nhận vì chương trình viết lại được đúng câu đó; sửa câu trong `proof.rs` thì phải
  giữ đường viết lại này, và hai gói mẫu ở `parametric/tests/fixtures/round10` sẽ đỏ nếu quên.
- **Báo cáo nêu góc thì góc đó có thể khác trên máy khác**, khi nhiều góc tốt như nhau. Trường mới nào như vậy phải thêm vào `parametric/src/chance.rs` với cách kiểm riêng, không nới dung sai trong `alike`.
  Test so với gói mẫu chạy trên cả Linux và Windows sẽ đỏ nếu quên.
- **`unlock` không mở được `would_lose_work`.** Chỉ `branchName` do người dùng chọn.
- `brief` không được bỏ trạng thái, cảnh báo, cặp lỗi, góc tệ nhất hay phần chưa chứng minh. Test trong `brief.rs` giữ điều đó.

| Điều cần đúng | Chạy bằng |
| --- | --- |
| Hạn hoàn thành từng vòng, hai phía, mọi tốc độ; mất một bước lúc đầu công tác đứng yên | `contract11.rs` của `parametric` |
| Phần nào được chấm, tính từ khớp | `scope.rs` của `parametric` |
| Không mất phần thêm tay | `hand.rs` của `synthesis`, `path.rs` của `plate-studio`, `round11.rs` của `cad3d-mcp`, `way.test.mjs` |
| Gói vòng 10 sát ngưỡng | `package.rs` của `synthesis` |
| Gói làm trên hệ điều hành khác, và lựa chọn sai vẫn bị bắt | `journey.rs` của `parametric`, `package.rs` của `synthesis` |
| Đầu ra phụ, cả chuỗi | `aux-output.mjs` |

## P. CONNECT-01, phần CAD

Trên `feature/connect-01-cad`, từ `80f0cbc4`. Không đổi hai chương trình: commit runtime cần dùng vẫn là `80f0cbc4`. Cách chạy, cách đọc kết quả và giới hạn:
[`apps/cad3d-mcp/connect/README.md`](../apps/cad3d-mcp/connect/README.md). Kết quả từng lượt nằm trong gói bàn giao `connect-handoff/v1`, ngoài commit, dựng lại bằng `handoff.mjs`.

Điều dễ quên:

- **Mã kho giống nhau chưa phải cùng kho.** Mã tính từ đường dẫn. So thêm địa chỉ trang trong lúc cả hai bên đang mở.
- **`cpSync` đệ quy của Node 22 trên Windows chết không lời báo** khi đường dẫn có dấu tiếng Việt. Dùng `copyTree` trong `store.mjs`; test chặn dùng lại.
- **Hai lần dựng cùng commit không cho cùng hash.** So bằng commit nguồn, dấu vân tay các tệp trang và hash đo trên chính tệp được giao.
- Chạy trong Wine không phải chạy trên Windows, và tệp kết quả tự ghi điều đó.

Chưa làm được ở đây: Windows thật, bản MSIX, hai tài khoản Windows, phiên thật của Claude và Codex, lớp đứng giữa của Mạch Lab. Workflow `connect.yml` sau đó đã chạy trên máy Windows của GitHub: đạt, xem mục Q.

## Q. CONNECT-02, phần CAD

Trên `feature/connect-02-cad`, từ `076ca5b5`. Lần này chương trình có đổi, trong một commit riêng; các phép kiểm nằm ở các commit sau.

- `cad_capabilities` có thêm `workbench.run`, và trang Plate Studio hiện cùng giá trị ở “Mã phiên”. Đó là mã của lần chạy mà `GET /api/meta` đã có từ trước, nay là 64 bit ngẫu
  nhiên thay cho băm của giờ và PID. Nguồn, vòng đời, mẫu và cách so: [`apps/cad3d-mcp/connect/CONTRACT-FIRST.md`](../apps/cad3d-mcp/connect/CONTRACT-FIRST.md).
- Mô tả công cụ, lỗi `notFound`, trang và tài liệu không còn nói rằng cùng mã kho là cùng dự án. Mã kho tính từ đường dẫn, nên chỉ là gợi ý. Câu cũ trong `round7-contract.json` giữ
  nguyên, vì hợp đồng đó đã đóng.
- `workspace.id`, `api` 7 và các hợp đồng vòng 7 tới 11 không đổi. Bản R11 và bản này dùng chung một kho được, bên nào giữ kho cũng được; bản R11 không báo `workbench.run`.
- Phép kiểm bản 2 có thêm `session.mjs` (cùng phiên hay không), `adapter.mjs` (mười ca cho lớp đứng giữa), `bench.mjs`, `live.mjs` (Studio đang mở) và `trace.mjs` với
  bảng ba chuỗi ánh sáng, cả trong trình duyệt. Mọi ca nằm ở `cases.mjs`, mỗi lượt có profile, và ca nào không được nhắc tới thì cả lượt không đạt.
- `verify.mjs` dừng ngay khi hai chương trình không phải bản mà hợp đồng nói, theo hash, commit hoặc dấu vân tay trang.
- `connect.yml` có thêm hai việc trên Windows: dựng bộ cài và extension theo công thức của Mạch Lab, cài vào hồ sơ của lượt chạy, rồi gọi mọi công cụ qua extension đó. Một việc giữ
  nguyên cặp Mạch Lab đã ghim, một việc thay commit CAD bằng bản mới trong checkout của lượt chạy. Không phải gói của Mạch Lab và không được giữ lại.

Điều dễ quên:

- **Đầu ra của chuỗi ánh sáng thứ hai đọc xuôi hay ngược đều như nhau.** Đảo riêng đầu ra không thử được gì; phải đảo cả trace.
- Gói của Mạch Lab chỉ mang phần ESM của SDK. `wire.mjs` đọc `exports` của SDK thay vì đoán đường dẫn.
- `CROSS_CHECKED` cần đủ: mười ca lớp đứng giữa đạt, không ca nào hỏng, ZIP của bên kia đúng SHA-256 đã báo và chứa đúng hai chương trình vừa chạy.
- Không đưa kết quả của cặp cũ sang cặp mới: gói của Mạch Lab hiện ghim bản R11, nên lượt “as pinned” chỉ nói về bản R11.
- **Edge chạy lần đầu trên một máy hay ngắt phần vẽ 3D của trang.** Trên tám máy Windows mới của GitHub (lượt 52554829542), sáu máy bị ngắt khoảng 1 giây sau khi mở trang và có
  hình lại sau khoảng 1 giây nữa; lần chạy thứ hai không máy nào bị. Trang nói rõ là không có hình rồi tự vẽ lại. T14 chờ việc đó và ghi lại từng lần, T15 thử riêng.
- Đo trên Linux, tắt hẳn tiến trình đồ họa của Chromium và Edge: lần đầu trang có hình lại sau khoảng 1 giây; tắt lần nữa ngay sau đó thì trình duyệt không trả lại trong 15 giây.
  Trang vẫn nói là không có hình, nhưng không bảo người dùng tải lại trang. Nên thêm câu đó khi có lần sửa chương trình sau.
- `5d03620d` hỏng T14 nhiều khả năng vì chuyện trên: cùng dấu hiệu, nhưng lượt đó không ghi lại trạng thái trang. Lời giải thích trong commit `ef78820e`, rằng máy không có card đồ họa
  nên Edge không vẽ được, là sai.
- Lượt 52555314336 hỏng hai ca mà chương trình không sai. P22 trên Windows hỏi "số tiến trình này còn không", trong khi hệ điều hành đã báo tiến trình đó dừng rồi có thể cấp lại
  số ấy cho tiến trình khác; nay phép kiểm tìm theo thư mục thử trong dòng lệnh của mọi tiến trình, nên thấy cả tiến trình cháu. T15 trên Ubuntu hỏng hai lượt liền: ngay sau khi phần vẽ bị ngắt, ảnh chụp ra khung hình trước đó, lần đầu là vỏ hộp,
  lần sau là một dải rộng và thấp đúng cỡ khung thông báo của trang. Ảnh không được giữ lại, nên đây là suy ra từ kích thước; 193 lượt ở đây với cùng bản Chrome không gặp. T15 nay
  không xét ảnh lúc mất hình nữa mà hỏi thẳng trình duyệt, đổi sang mẫu có đèn ngược lại trong lúc đó, rồi đòi hình trở lại đúng mẫu mới: ảnh cũ không thể đạt nhầm.
- Lệnh tổng kiểm của Mạch Lab (`8836de63`) sập khi đọc kết quả v2, vì v2 bỏ `parts[].left` mà v1 có. Đã trả lại. Tệp `--adapter` nhận thêm `"lab": false` cho lớp chỉ chuyển công cụ
  của CAD, và một ca hỏng không còn kéo các ca sau hỏng theo.

Chưa làm được ở đây: bản MSIX, hai tài khoản Windows, máy Windows để bàn, phiên thật của Claude và Codex. Kết quả từng lượt nằm trong gói bàn giao `connect-handoff/v2`, ngoài commit.
