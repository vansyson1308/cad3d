# Bộ kiểm bản 4: từng đường nối, đích thật, và thứ thật sự tới AI

Một lệnh nhận bộ cài đã giải nén cùng plugin của nó, tự cài vào một hồ sơ thử, rồi thử **từng đường nối riêng**. Mỗi đường một cột, một `result.json`. Cột này đạt không nói gì về cột khác.

Không cần tài khoản, không cần mạng, không cài thêm gì: chạy bằng Node có sẵn trong bộ cài. Không mở kho thật, không đọc và không sửa cấu hình thật hay `PATH` thật.

**Bộ này chỉ là phép kiểm.** Nó không đổi chương trình CAD nào. Bản CAD để ghim vẫn là `de5f00f595e10316ffdb23b2a177d6b7601e3614`. Bản 2 ([`../connect`](../connect)) và bản 3 ([`../review`](../review)) còn nguyên từng byte.

## Khác bản 3 ở đâu

| Bản 3 | Bản 4 |
|---|---|
| Chỉ nhận lệnh nằm trong plugin | Nhận thêm lệnh đồng hành `hardware-ai-studio-mcp` của bản cài, và mục nối thẳng qua `relay.mjs` |
| Gọi chương trình bằng đường dẫn đầy đủ | Tự tìm lệnh theo đúng tên trong manifest như host làm, rồi so tệp tìm được với biên nhận của gói: đường dẫn, mã băm, người ký nếu có |
| So câu trả lời với máy chủ gốc | Hai phép so: `A03-native` từng byte; `A03-agent` với đáp án tính lại từ bảng [`hsa.agent-view.v1`](agent-view/CONTRACT.md) |
| Runner tự nói đạt hay hỏng | [`gate.mjs`](gate.mjs) đọc lại kết quả bằng luật riêng. Tệp rỗng, ca vắng, ca trùng, tổng lệch đều là hỏng |

## Một lệnh

`$cai` là bộ cài đã giải nén, có `bo-cai` và `ung-dung`. `$kiem` là thư mục `apps\cad3d-mcp` của bộ kiểm. `$plugin` là chỗ `apps/connect/plugins/dung.mjs` của A ghi ra.

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\review4\review.mjs" --package "$cai" --temp $env:TEMP --out "$env:TEMP\review-v4" --plugin "$plugin\claude\hardware-ai-studio" --plugin "$plugin\antigravity\hardware-ai-studio" --plugin "$plugin\openai\hardware-ai-studio" --plugin "D:\Hardware-AI-Studio.mcpb" --approved "$kiem\review4\approved.json"
```

Rồi đọc lại bằng cổng độc lập:

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\review4\gate.mjs" --run "$env:TEMP\review-v4"
```

[`approved.json`](approved.json) giữ mã băm của ba plugin và tiện ích dựng từ commit `f341869fd741e3a8dfb8b326d788374d69f62df3` của A, xuống dòng kiểu LF. Byte khác đi, kể cả chỉ khác xuống dòng, thì plugin
**không được chạy**: lệnh in ra mã băm và đúng câu lệnh sẽ chạy, rồi dừng ở `NOT_APPROVED`, mã thoát 3. Đọc, thấy đúng thì chạy lại vào `--out` mới với `--approve MÃ-BĂM`.

| Tham số | Để làm gì |
|---|---|
| `--package`, `--temp`, `--out` | Bắt buộc. `--out` phải trống |
| `--package-sha256` | SHA-256 của ZIP bộ cài, ghi vào kết quả để cổng so lại |
| `--plugin [HOST=]…` | Thư mục hoặc `.mcpb`, lặp lại được. Thư mục hợp với hơn một host thì ghi rõ, như `codex-plugin=D:\thu-muc` |
| `--approve`, `--approved` | Như trên |
| `--only claude-plugin,mcpb` | Chỉ những cột này. Phần còn lại ghi `NOT_RUN` |
| `--old-package THƯ-MỤC` | Bộ cài trước, để thử nâng cấp và quay lại. Lặp lại được: một bản CONNECT-03 và một bản của cặp R11. **Đóng mọi `cad3d-mcp` khác trên máy**: bộ cài từ chối quay lại khi còn một tiến trình như vậy |
| `--claude CHƯƠNG-TRÌNH` | Chương trình `claude` thật, để nó tự tìm và mở plugin. Không đăng nhập, không hỏi mô hình nào |
| `--playwright THƯ-MỤC`, `--browser msedge` | Thêm phần trang, gồm ca mất phần vẽ 3D rồi được trả lại và ca không bao giờ được trả lại |
| `--contract`, `--limit`, `--stand-in` | Như bản 3. Cột chạy bằng plugin thế không bao giờ được tính là đã chạy |

| Mã thoát | `review.mjs` | `gate.mjs` |
|---|---|---|
| 0 | Mọi cột được yêu cầu đều đạt | Mọi cột được hỏi đạt đủ ca bắt buộc |
| 1 | Có phần hỏng | Có ca hỏng, hoặc tệp kết quả không đúng dạng |
| 3 | Có phần chưa chạy hoặc chưa duyệt | Không ca nào hỏng, nhưng còn ca bắt buộc chưa chạy |
| 2 | Gọi sai | Gọi sai |

Thiếu `--claude` hay `--old-package` thì các ca cần chúng là `NOT_RUN` và cổng trả 3. Danh sách ca bắt buộc của mỗi cột nằm cố định trong [`profiles.json`](profiles.json): lượt chạy thiếu đồ không được đo bằng danh sách dễ hơn.

## Các cột

| Cột | Đường nối | Ca bắt buộc | Công cụ |
|---|---|---|---|
| `claude-plugin` | Plugin Claude, Code và Cowork dùng chung một tệp | 63 | 39 |
| `antigravity` | Plugin Antigravity | 61 | 39 |
| `codex-plugin` | Plugin Codex, chỉ thử cục bộ | 62 | 39 |
| `mcpb` | Tiện ích cho Claude Desktop, tab Chat | 50 | 39 |
| `codex` | Mục nối thẳng trong cấu hình Codex | 46 | 38 |
| `stdio` | Mục nối thẳng của Claude | 46 | 38 |
| `trang` | Trang trong trình duyệt | 4 | |
| `v2` | Bộ 97 ca của bản 2, không sửa byte nào | 76 | |

39 là 25 của CAD, 13 của Mạch Lab và 1 báo tình trạng. Chỉ còn 1 là đúng **chỉ khi** cùng một ứng dụng đã nối bằng cách khác (`X16`, `X18`). Ứng dụng khác đã nối thẳng thì plugin vẫn phải đủ 39 (`X17`).

Đường dẫn có dấu và khoảng trắng, tên trùng, `PATH` cũ, lệnh mất, lệnh sai byte, tham số lạ và biên nhận sai là `R01`–`R12`. Tên trùng là một tệp vô hại đặt trong thư mục tạm; `PATH` thật không bị chạm tới. Trên Windows, `R01` đọc cả chữ ký của lệnh: chưa ký thì ghi là chưa ký, ký rồi thì tên nhà phát hành phải trùng với tên mà `phat-hanh.json` của gói nêu, khác là `SIGNATURE_NOT_AS_TOLD`; chữ ký hỏng là `SIGNATURE_NOT_GOOD`; không đọc được thì ca không đạt. Phép so này chỉ cho biết gói nói đúng về mình: tên đó có đúng là nhà phát hành hay không thì người đọc xác nhận.

## Bốn loại lỗi, không lẫn vào nhau

| Loại | Nghĩa | Ví dụ |
|---|---|---|
| `CONTRACT` | Manifest gọi thứ không được phép | shell, `npx`, địa chỉ mạng, tham số lạ, đi ra ngoài plugin |
| `CONFIG` | Manifest đúng, máy này chưa đúng | chưa cài, `PATH` còn cũ, tệp khác byte |
| `HOST` | Ứng dụng không có ở đây | chưa kết luận gì |
| `REVIEW` | Có thể bị danh mục giữ lại để xem | plugin cần một ứng dụng cài ngoài |

## Những gì lượt chạy này không nói

- **Ứng dụng thật có người đăng nhập**: bộ kiểm tự mở máy chủ (`startedBy: "runner"`). `C01` cho chương trình `claude` thật mở plugin, nhưng không có ai đăng nhập. Phần còn lại ở [`CLIENT-CARDS.md`](CLIENT-CARDS.md).
- **Cowork**: chạy trong máy ảo riêng, có thể không thấy bản cài trên máy chính. Cột `claude-plugin` không phải bằng chứng cho Cowork.
- **Claude Desktop bản MSIX**: ứng dụng có thể bị chuyển `LOCALAPPDATA` sang vùng riêng. `X15` luôn là `NOT_RUN` ở đây; dùng bước S14 trong thẻ.
- **Windows desktop**: CI là Windows Server, Wine là Wine. Kết quả ghi rõ `platform`, `wine`, `ci`.

## Nhập bằng chứng từ máy khác

`clients.mjs` gộp lượt chạy của hai bên, thẻ người dùng đã điền và quyết định của chủ dự án thành một bảng: mỗi dòng một ứng dụng trên một hệ điều hành, mỗi cột một điều được phép nói.
Không cột nào suy ra từ cột khác. Viết một tệp sổ, đường dẫn trong đó tính từ chỗ của chính tệp:

```json
{
  "schema": "hsa.cad-connect-client-ledger/v1",
  "package": { "zipSha256": "…SHA-256 ZIP của A…", "statedBy": "A", "kind": "partner-zip" },
  "probe": { "runner": "…runner trong handover.json…", "contract": "c5d8ce79a512ce72caa33e5b67b37f6fd9a9c85ec865e62a5031393a0f498557" },
  "runs": [{ "folder": "review-v4", "by": "A", "url": "https://github.com/…/actions/runs/…" }],
  "evidence": ["the-claude-code.json"],
  "decisions": []
}
```

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\review4\clients.mjs" --ledger so.json --out bang
```

- `CROSS_CHECKED` chỉ có khi gói do A nêu, bộ kiểm đúng mã băm trong `probe`, và lượt chạy qua cổng.
- `runner` trong `probe` và trong `summary.json` băm mọi tệp có tiếng nói trong kết luận: chương trình, danh sách ca, schema, hợp đồng và phép chấm. Không gồm tài liệu, test, ví dụ và `approved.json`.
- `CLIENT_VERIFIED` chỉ có khi thẻ đủ bước, đúng gói, có người đăng nhập.
- Kết quả của gói khác vẫn được liệt kê, ghi `stale`, và không nói gì cho gói này.
- Một thư mục `runs` mà tệp đã bị sửa tay cho đẹp vẫn phải qua `gate.mjs` lần nữa.

## Các tệp khác

| Tệp | Là gì |
|---|---|
| [`agent-view/`](agent-view/CONTRACT.md) | Hợp đồng `hsa.agent-view.v1`, bảng cho máy đọc, ví dụ gốc và mong đợi |
| [`oracle.mjs`](oracle.mjs), [`faults.mjs`](faults.mjs) | Tính đáp án và chấm, không dùng hàm lọc nào của A; mười hai chỗ hỏng cố ý mà phép chấm phải thấy (`V05`) |
| [`clean.mjs`](clean.mjs) | Bỏ tên, thư mục và khóa khỏi kết quả trước khi ghi; giữ các từ cố định của chính bộ kiểm, kể cả khi tài khoản máy trùng tên với một từ đó |
| [`MAPPING.md`](MAPPING.md), [`mapping.json`](mapping.json) | Ca nào của bản 2 và 3 thành ca nào ở đây, vì sao tách |
| [`DATA-FLOW-v4.md`](DATA-FLOW-v4.md) | Dữ liệu nào nằm ở đâu, ai nhận, giữ bao lâu, chỗ chưa biết |
| [`KNOWN-LIMITS.md`](KNOWN-LIMITS.md), [`limits/`](limits/limits.mjs) | Những gì chương trình không kiểm, và phép thử cho thấy điều đó |
| [`CLIENT-CARDS.md`](CLIENT-CARDS.md), [`clients.mjs`](clients.mjs) | Thẻ cho từng ứng dụng thật, và cách gộp bằng chứng thành bảng tình trạng |
| [`*.schema.json`](review-result.schema.json) | Dạng của mọi tệp kết quả |

Test của chính bộ kiểm:

```bash
node --test tests/*.test.mjs
```
