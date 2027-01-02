# Bộ kiểm bản 3: thử từng đường nối

Một lệnh nhận bộ cài đã giải nén và các plugin của nó, tự cài vào một hồ sơ thử, rồi thử **từng đường nối riêng**: STDIO trực tiếp, tệp MCPB, Claude plugin,
Codex STDIO, Codex plugin, Antigravity. Mỗi đường một cột, một `result.json`. Cột này đạt không nói gì về cột khác, và còn cột nào chưa chạy thì không có kết luận chung.

Không cần tài khoản, không cần mạng, không cài thêm gì. Chạy bằng Node có sẵn trong bộ cài. Không mở kho thật, không đọc và không sửa cấu hình thật của Claude hay Codex.

**Bộ này chỉ là phép kiểm.** Nó không đổi chương trình CAD nào. Bản CAD để ghim vẫn là `de5f00f595e10316ffdb23b2a177d6b7601e3614`.

## Một lệnh cho A

`$cai` là bộ cài đã giải nén, có `bo-cai` và `ung-dung`. `$kiem` là thư mục `connect-review/v3`.

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\verify\review\review.mjs" --package "$cai" --temp $env:TEMP --out "$env:TEMP\review-v3" --plugin "D:\Hardware-AI-Studio.mcpb" --plugin "D:\claude-plugin"
```

`--plugin` lặp lại được, mỗi host một cái; nhận tệp `.mcpb` hoặc thư mục. Bộ kiểm tự nhận ra host. Khi thư mục hợp với hơn một host thì viết `--plugin codex-plugin=D:\thu-muc`.

**Lần đầu, plugin chưa được chạy.** Lệnh in ra mã băm của plugin và đúng câu lệnh sẽ chạy, rồi dừng ở `NOT_APPROVED`, mã thoát 3. Đọc, thấy đúng thì chạy lại vào một thư mục `--out`
mới, thêm `--approve MÃ-BĂM`. Đổi một byte của plugin là phải duyệt lại. Trong CI thì ghi sẵn vào tệp, dạng ở [`approved-launchers.schema.json`](approved-launchers.schema.json):

```json
{ "schema": "hsa.approved-launchers/v1", "plugins": [{ "path": "claude-plugin", "host": "claude-plugin", "sha256": "…64 ký tự…" }] }
```

| Tham số | Để làm gì |
|---|---|
| `--package`, `--temp`, `--out` | Bắt buộc. `--out` phải trống: kết quả hai lượt không bao giờ trộn vào nhau |
| `--plugin`, `--approve`, `--approved` | Như trên |
| `--only stdio,codex` | Chỉ những cột này. Phần còn lại ghi `NOT_RUN` |
| `--old-package THƯ-MỤC` | Bộ cài của cặp R11, để thử R11 thiếu `workbench.run`, nâng cấp và quay lại. **Đóng mọi `cad3d-mcp` khác trên máy**: bộ cài từ chối quay lại khi còn một tiến trình như vậy |
| `--contract cad-contract.json` | Dừng ngay nếu bộ cài không chứa đúng commit CAD trong hợp đồng của v2 |
| `--playwright THƯ-MỤC`, `--browser msedge` | Thêm phần trang trong trình duyệt, gồm ca mất phần vẽ 3D rồi được trả lại, và ca không bao giờ được trả lại |
| `--limit GIÂY` | Hạn của mỗi phần, mặc định 900. Quá hạn là hỏng |
| `--stand-in` | Đánh dấu plugin của lượt này là bản thế để tập. Cột đó không bao giờ được tính là đã chạy |

| Mã thoát | Nghĩa |
|---|---|
| 0 | Mọi cột được yêu cầu đều đạt |
| 1 | Có phần hỏng |
| 3 | Có phần chưa chạy hoặc chưa duyệt, không phần nào hỏng |
| 2 | Gọi sai |

Mã 0 **không có nghĩa là mọi host đều đạt**: đọc `open` và `overall` trong `summary.json`. `overall` chỉ là `PASS` khi cả sáu cột đã chạy với đồ thật.

## Lệnh khởi chạy nào được nhận

Bộ kiểm không chạy lệnh tùy ý lấy từ manifest. Chỉ có ba dạng, xem [`launcher.mjs`](launcher.mjs):

- `package-node`: Node chạy một tệp `.mjs`, `.cjs` hoặc `.js` nằm trong chính plugin. Bộ kiểm dùng Node của bộ cài.
- `installed-cad`, `installed-lab`: chương trình do bộ cài vừa cài, đúng mã băm trong `SHA256SUMS`, trên kho của hồ sơ thử.

Bị từ chối, mã `LAUNCHER_NOT_APPROVED`: shell, `npx`, địa chỉ mạng, tệp nằm ngoài plugin hoặc đi ra bằng liên kết, tham số cho Node chạy mã trong dòng lệnh, biến môi trường đổi cách nạp mã.

## Kết quả

| Tệp | Là gì |
|---|---|
| `summary.json` | Mọi cột cạnh nhau, cột còn để mở, mã băm của chính bộ kiểm. Dạng: [`review-summary.schema.json`](review-summary.schema.json) |
| `<host>/result.json` | Một cột: lệnh đã chạy, tiến trình, mã băm danh sách công cụ, từng ca. Dạng: [`review-result.schema.json`](review-result.schema.json) |
| `v2/result.json` | Bộ 97 ca của v2 trên cùng bộ cài |
| `trang/drawing.json` | Phần trang trong trình duyệt |

`directoryRules` trong mỗi cột là những điều tài liệu của nhà cung cấp yêu cầu mà đọc được từ tệp: `MEETS`, `LACKS`, `PERSON` (phải có người xem). Nó **không tính vào kết quả** và không
phải lời duyệt của ai.

`startedBy` luôn là `runner`. Đó không phải Claude, Codex hay Antigravity có người đăng nhập; phần đó ở [`TEST-CARDS.md`](TEST-CARDS.md).

Một ca vắng mặt trong báo cáo là `MISSING`, không bao giờ là đạt. Quá hạn, tiến trình chết giữa lệnh, mã thoát 0 mà không có kết quả, kết quả rỗng, mã thoát và kết quả nói hai điều: đều là hỏng và
có mã riêng, kèm cách xử lý, ở [`trouble.mjs`](trouble.mjs).

## Các lệnh khác

| Lệnh | Ra gì |
|---|---|
| `matrix.mjs --out THƯ-MỤC --result TÊN=result.json …` | `MATRIX.md`, `matrix.json`: từng yêu cầu ứng với ca nào, và vì sao 76, 81, 84 là ba danh sách khác nhau |
| `dataflow.mjs --programs … --lab … --node … --temp … --out …` | `dataflow.json`, `TOOLS.md`: từng công cụ trả gì, để lại gì. Đọc cùng [`DATA-FLOW.md`](DATA-FLOW.md) |
| `evidence.mjs --package … --temp … --out …` | Ảnh và JSON từng giai đoạn cho reviewer, có `manifest.json`. Đọc cùng [`REVIEWER-GUIDE.md`](REVIEWER-GUIDE.md) |
| `node --test "tests/*.test.mjs"` | Test của chính bộ kiểm: những thứ phải bị từ chối |

`tests/rehearse.mjs` làm ra plugin thế để tập. **Đừng đưa chúng cho ai như plugin thật.**
