# cad3d-mcp

Máy chủ [MCP](https://modelcontextprotocol.io) chạy trên máy của bạn, để Claude Code, Codex và các
agent khác thiết kế chi tiết, cụm và cơ cấu [tự do có tham số](../parametric/README.md), tấm chuyển gá, vỏ đèn
[LightDock](../lightdock/README.md) và chữ số bảy đoạn [MORPH ONE](../morph-one/README.md) trong
[Plate Studio](../plate-studio/README.md). Agent đề xuất, xem hình
của chính khối kernel vừa dựng, áp vào đúng phiên bản, lưu mốc rồi xuất hồ sơ đã kiểm. Trình duyệt đang
mở thấy từng thay đổi ngay, biết ai vừa sửa gì, và hoàn tác được.

![AI vừa đổi bước X của B thành 66, trang báo bốn chỗ còn 1,60 mm](fixtures/anh/1-ai-sua.png)

“Đạt” chỉ nói **hình học danh nghĩa** đạt hai ngưỡng đã nhập. Không nói lắp vừa, đủ bền, đạt dung sai hay
gia công được.

**Dùng cùng Mạch Lab thì bắt đầu ở
[Hardware Studio AI](https://github.com/vansyson1308/labwired-core/tree/claude/hardware-studio-r11/apps/hardware-demo).**
Ứng dụng đó tự chạy `cad3d-mcp` trên kho của nó và đưa sẵn lệnh nối cho Claude Code hoặc Codex. Không cần mở server thứ hai,
không cần tự dựng hay tìm tệp exe. Phần dưới dành cho người dùng CAD3D một mình và cho người viết bộ cài.

| | |
|---|---|
| Hai chương trình, luôn đặt cạnh nhau | `apps/target/release/cad3d-mcp` và `apps/target/release/plate-studio`, trên Windows thêm `.exe` |
| Lệnh dựng, từ `apps` | `cargo build --release --locked -p cad3d-mcp -p plate-studio` |
| Giao thức | MCP qua stdio. stdout chỉ có giao thức, chẩn đoán ra stderr |
| Hợp đồng với Mạch Lab | `hsa.plate-approval/v1`: [`docs/round7-contract.json`](../../docs/round7-contract.json); `hsa.parametric-model/v1`: [`docs/round8-contract.json`](../../docs/round8-contract.json); `hsa.motion/v1` và `hsa.requirements/v1`: [`docs/round9-contract.json`](../../docs/round9-contract.json); `hsa.path-target/v1` và `hsa.path-proof/v1`: [`docs/round10-contract.json`](../../docs/round10-contract.json); `hsa.scope/v1`, tổng hợp lại và `hsa.timed-policy/v2`: [`docs/round11-contract.json`](../../docs/round11-contract.json). Chương trình tự khai trong `cad_capabilities` |
| Kho | Thư mục đặt sau `--data-dir`, đường dẫn đầy đủ. Của Hardware Studio AI: `%LOCALAPPDATA%\HardwareStudioAI\workspaces\v1\cad` |
| Windows, sao lưu, quay lại bản cũ | [`docs/build-ca-nhan.md`](../../docs/build-ca-nhan.md) |

Thiếu `plate-studio` thì `cad3d-mcp` vẫn tự phục vụ trang; chỉ lệnh `verify` và việc mở trang bằng tay là cần nó.

## Biên dịch

Trên Windows làm theo [`docs/build-ca-nhan.md`](../../docs/build-ca-nhan.md), từ lấy mã nguồn tới nối trợ lý AI. Trên Linux và
macOS cần Git và Rust cài bằng [rustup](https://rustup.rs). Lấy đúng một commit, không lấy theo tên nhánh
(muốn đúng commit mà Mạch Lab đã kiểm thì xem [cách lấy SHA](../../docs/build-ca-nhan.md#dựng-và-đặt-vào-chỗ-ở-lâu-dài)):

```bash
git clone --no-checkout https://github.com/vansyson1308/cad3d
```

```bash
git -C cad3d checkout --detach 252b58c33276b08f4dc608fe87c7ac3891c3665f
```

```bash
cd cad3d/apps
```

```bash
cargo build --release --locked -p cad3d-mcp -p plate-studio
```

Agent tự bật chương trình này, nên cấu hình phải ghi **đường dẫn đầy đủ**. Các ví dụ dưới dùng `/home/ban`,
`/Users/ban` và `C:\Users\ban`; hãy thay bằng của bạn. Không ghi `--data-dir` thì dùng chung kho với Plate Studio.

## Claude Code

Linux:

```bash
claude mcp add --scope user cad3d -- /home/ban/cad3d/apps/target/release/cad3d-mcp
```

macOS:

```bash
claude mcp add --scope user cad3d -- /Users/ban/cad3d/apps/target/release/cad3d-mcp
```

Windows, trong PowerShell:

```powershell
claude mcp add --scope user cad3d '--' "C:\Users\ban\cad3d\apps\target\release\cad3d-mcp.exe"
```

Nháy quanh `'--'` là cần: PowerShell nuốt mất `--` trần khi `claude` hay `codex` được cài bằng npm.

`--scope user` dùng cho mọi thư mục; bỏ đi thì chỉ dùng cho thư mục đang đứng. Kiểm tra bằng `/mcp` trong
Claude Code: `cad3d` phải ở trạng thái đã kết nối.

## Codex

```bash
codex mcp add cad3d -- /home/ban/cad3d/apps/target/release/cad3d-mcp
```

Lệnh này ghi vào `config.toml` trong `~/.codex` (Windows: `%USERPROFILE%\.codex`). Có thể viết tay; trên
Windows dùng nháy đơn để dấu `\` được giữ nguyên:

```toml
[mcp_servers.cad3d]
command = 'C:\Users\ban\cad3d\apps\target\release\cad3d-mcp.exe'
args = ['--exports-dir', 'C:\Users\ban\Documents\ho-so-gui-xuong']
```

Kiểm tra bằng `codex mcp get cad3d` hoặc `/mcp` trong Codex.

## Tùy chọn

| Tùy chọn | Việc |
|---|---|
| `--data-dir THU_MUC` | Nơi giữ dự án. Mặc định dùng chung với Plate Studio |
| `--exports-dir THU_MUC` | Nơi đặt gói đã xuất. Mặc định là `exports` trong nơi giữ dự án |
| `--port N` | Cổng của bàn làm việc khi chưa ai mở. Mặc định 7413 hoặc cổng trống kế tiếp |
| `--time-limit GIAY` | Một lệnh được chạy bao lâu, 1 đến 3600. Mặc định 120; hết giờ thì kernel dừng |
| `--read-only` | Chỉ xem, đề xuất và chụp hình. Không có công cụ ghi. Cần Plate Studio đang mở |

## Dùng lần đầu

Chỉ cần **một** trợ lý AI, Claude Code hoặc Codex, để đi từ ảnh bản vẽ tới hồ sơ; làm tay cũng đi hết được. Bốn lời nhờ
mẫu, phần việc của người duyệt và cách so hai trợ lý AI cho công bằng ở
[`docs/nho-mot-tro-ly-ai.md`](docs/nho-mot-tro-ly-ai.md).

Nói với agent, ví dụ:

> Dùng cad3d tạo tấm 120 × 80 × 8 mm. Cụm A bước 80 × 50, lỗ 8. Cụm B bước 60 × 40, lỗ 6, cùng tâm. Hai
> ngưỡng 3 mm, chỉ là số minh họa. Lưu thành R1, rồi thử đổi bước X của B thành 66 cho tôi xem hình.

Agent đưa địa chỉ dạng `http://127.0.0.1:7413/`. Địa chỉ đó do chính `cad3d-mcp` phục vụ, nên đóng agent
thì trang dừng. Muốn trang luôn mở, chạy `plate-studio` trước; agent bật sau tự nối vào.

[`fixtures/claude-code/phien.md`](fixtures/claude-code/phien.md) là một phiên thật, từ tạo R1 tới xuất R2.

## Công cụ

| Công cụ | Việc | Ghi |
|---|---|---|
| `cad_capabilities` | Công cụ, miền số, quy ước trục và gốc, các phần khóa được, địa chỉ bàn làm việc, mã phiên, mã kho, bản kernel, điều không kiểm | |
| `cad_list_projects`, `cad_open` | Danh sách; một dự án với địa chỉ trang, phiên bản, mã nội dung, mốc, ai đã sửa gì | |
| `cad_create_plate` | Tạo dự án. `startingValues` nêu những số chưa được cho | ● |
| `cad_evaluate` | Soát bản nháp, một mốc hay một đề xuất; `measure` thì dựng khối, đo, ghi STEP rồi đọc lại | |
| `cad_propose` | Tính thử một thay đổi: mã đề xuất, `baseVersion`, mã nội dung, từng lỗ đi đâu, đạt hay không | |
| `cad_preview` | PNG nhìn từ trên và isometric, có tên lỗ, chỗ lỗi, kích thước, chú thích | |
| `cad_search` | Phương án ứng dụng tự tìm trong những phần được phép đổi | |
| `cad_compare` | So mốc với mốc khác, với bản nháp, hoặc với một đề xuất chưa áp; nêu cả những lỗ không đổi | |
| `cad_apply` | Áp đúng một đề xuất vào đúng phiên bản của nó | ● |
| `cad_undo` | Lùi hoặc tiến một bước | ● |
| `cad_save_revision` | Lưu mốc; mốc không đổi được nữa. Tấm phải được người dùng duyệt trên trang trước | ● |
| `cad_export_verified` | Gói ZIP của một mốc đạt và, với tấm, đã duyệt: đường dẫn, mã artifact, SHA-256. Không trả nội dung STEP | ● |

Tham số thật của từng lời gọi, từ bản vẽ tới gói R2, kèm quy ước đơn vị, trục, bước, phép quay và cách xử lý từng lỗi:
[`docs/tu-ban-ve-den-ho-so.md`](docs/tu-ban-ve-den-ho-so.md).

### Thiết kế tự do có tham số

| Công cụ | Việc | Ghi |
|---|---|---|
| `cad_create_model` | Tạo dự án từ cả một mô hình `hsa.parametric-model/v1` trong một lời gọi: tham số, biên dạng, phép dựng, chỗ đặt | ● |

Các công cụ khác dùng như với tấm:

- `cad_capabilities` có ngữ pháp, giới hạn và mã lỗi ở `projectKinds`, mục `parametric`.
- `cad_open` trả cả mô hình đang có, từng tham số đã tính ra, cùng phiên bản, mã nội dung và trạng thái duyệt.
- `cad_propose` nhận `set` là một nhóm thay đổi nguyên tử theo đường dẫn, ví dụ `{"parameters.N.value": 7, "parameters.D.value": 24}`;
  `null` là bỏ đi. Hoặc nhận `model` để thay cả mô hình. Tối đa 200 chỗ một lần: được hết hoặc không được chỗ nào.
- `cad_evaluate` đo thể tích, hộp bao, số lỗ, khe hở và phần chiếm chung; `pairs` chọn cặp chi tiết cần đo.
- `cad_preview` vẽ sáu hướng nhìn và mặt cắt; `show` chỉ vẽ vài chi tiết, `seeThrough` vẽ trong suốt.
- `cad_save_revision` và `cad_export_verified` đòi người dùng duyệt đúng nội dung trên trang trước, như với tấm. Mô hình có chỗ
  chiếm chung hay phép dựng thất bại thì bị từ chối với mã `blocked`.
- `cad_propose` và `cad_compare` nêu ở `occurrences` từng chỗ đặt được thêm, bỏ, dời hay xoay, dời bao nhiêu mm và xoay bao nhiêu
  độ, kể cả khi thể tích và hộp bao không đổi. Chi tiết có lỗ dời chỗ thì có thêm `roundsMoved`.

Mỗi tham số có nguồn ở `valueOrigins`: số khai thẳng hay công thức (`how`), và ai đưa ra (`source.by`: `user`, `agent`, `unknown`).
`cad_create_model` và `cad_propose` nhận `sources` cho những số có chứng cứ:

```json
{"parameters.D": {"by": "user", "evidence": "tin nhắn đầu: lỗ giữa 22 mm"}}
```

Bàn làm việc chỉ chép lại lời khai này và ghi rõ là lời của chương trình; nó không kiểm được. Số gõ trên trang thì chính máy chủ
ghi nhận, agent không khai thay được. Không có chứng cứ thì là `unknown`, không chặn gì. Đổi giá trị mà không kèm chứng cứ thì
nguồn trở về `unknown`. Khai sai bị từ chối với mã `invalid_sources`. Nguồn không nằm trong mã nội dung, nên không làm mất lần duyệt.

Lỗi `invalid_model` kèm `problems`: mỗi chỗ có mã, đường dẫn, ID, lý do và cách sửa. Khuôn mô hình và ví dụ ở
[`apps/parametric`](../parametric/README.md).

Người dùng cần đúng mấy lỗ, đường kính bao nhiêu, cách mép ít nhất bao nhiêu thì khai trong khối `requirements`. Không khai thì mô
hình có hai lỗ dính nhau vẫn `ready` và chỉ có ghi chú ở `undetermined`. Khai rồi mà sai hoặc không chứng minh được thì trạng thái
là `unmet`: xem được, không duyệt và không xuất được. Cách viết ở `requirementsGrammar` của `cad_capabilities`.

### Khớp và chuyển động

| Công cụ | Việc | Ghi |
|---|---|---|
| `cad_motion_solve` | Tư thế ở các góc bất kỳ của trục dẫn, giải từ khớp đã khai. Không nêu góc thì nói cơ cấu: bậc tự do, khớp thừa, hành trình. `geometry` thử khối ở đúng các góc đó | |
| `cad_motion_scan` | Quét cả đoạn giữa hai góc để tìm chỗ va chạm ở giữa. Chạy nền, có tiến độ, hủy được bằng `cancel` | |
| `cad_motion_export` | Hồ sơ hành trình của mốc đã duyệt: bảng tư thế, phần dư, kết quả quét, STEP từng góc. `diagnostic` xuất nội dung chưa đạt với nhãn chưa đạt | ● |

Khớp là khối `motion` của mô hình, sửa bằng `cad_propose` như mọi phần khác; cách viết ở `motionGrammar`. Hỏi góc, quét và xuất
không đổi gì trong dự án: không có phiên bản, mốc hay lần duyệt nào mới. `cad_preview` nhận `angle` để vẽ một tư thế.

- Mỗi câu trả lời có `contentHash`. Kèm `version` và `contentHash` đang đọc thì dự án đã đổi sẽ bị từ chối (`conflict`,
  `stale_content`) thay vì trả số của nội dung khác. `isDraft: false` trong kết quả quét nghĩa là bản nháp đã đổi từ lúc quét.
- `coverage` chỉ là `continuous` khi mọi cặp chi tiết được chứng minh ở mọi góc của cả khoảng. Khác đi thì `unproved` nói còn bao
  nhiêu đoạn và bao nhiêu độ; đừng gọi đó là không va chạm.
- Người dùng chỉ duyệt được mô hình có khớp sau khi cả khoảng đã được quét cho đúng nội dung đó và không có chỗ chồng nhau.
- Chuyển động là lý tưởng. Không có lực, mô-men, ma sát, độ rơ hay động cơ, và `physicallyMeasured` luôn là `false`.

### Từ đường mong muốn tới cơ cấu

| Công cụ | Việc | Ghi |
|---|---|---|
| `cad_path_synthesize` | Nhận một đường `hsa.path-target/v1` và tìm cơ cấu một trục đi theo nó. Cho `name` thì tạo dự án, cho `project` thì ra một đề xuất như `cad_propose` | ● |
| `cad_path_check` | Giải đường đầu công tác từ khối và khớp, rồi mới so với mục tiêu: lệch bao nhiêu, ở góc nào, cam nào gây ra | |

`cad_motion_solve`, `cad_motion_scan`, `cad_motion_export`, `cad_propose`, `cad_save_revision` và `verify` dùng như với mọi mô hình có khớp. Thứ
tự: tổng hợp, `cad_path_check`, quét cả vòng, người dùng duyệt trên trang, lưu mốc, xuất, `verify`.

- Không làm được thì nói rõ là loại nào. `path_infeasible`: đã chứng minh kiểu cơ cấu này không làm được, kèm đoạn, góc, con số cần và giới hạn bị vượt.
  `search_exhausted`: hết ngân sách mà chưa có, **không** phải là không thể. Chương trình không tự nới giới hạn hay sửa mục tiêu.
- Kết quả có bốn tầng cơ khí là `freedom`, `nominal`, `contact`, `clearance`, mỗi tầng PASS, FAIL, INCONCLUSIVE hoặc BLOCKED. Ba tầng `quantization`, `timing`,
  `stepLoss` luôn BLOCKED ở đây vì không có lệnh động cơ nào; chúng là việc của Mạch Lab.
- `worstMm` là chỗ tệ nhất trong các góc đã thử. `atMostMm` là chặn trên cho mọi góc. Đừng gọi số thứ nhất là số thứ hai.
- `summary` của `cad_path_check` nói lại điều đó cho gọn: mỗi kiểm tra có giới hạn, số tìm được, số chứng minh được, phần còn dư, góc và ID đoạn; mỗi đoạn một
  hàng. `broken` là vi phạm có phản ví dụ, `unproved` là chưa góc nào vi phạm mà phép chứng minh thiếu chỗ. Hai thứ này khác nhau. `brief: true` bỏ phần `proof`.
- `grid: {num, den, count}` trả tọa độ thật của đầu công tác tại từng bước của một vòng trong một lượt gọi, góc nào của vòng nào cũng được. Tọa độ này ra từ khối và
  khớp, không ra từ mục tiêu.
- Độ cao lúc di chuyển nên hơn `levels.clear` vài phần trăm milimét. Bằng đúng mức thì phép chứng minh không có chỗ và kết quả là INCONCLUSIVE; `travel` của
  `cad_path_synthesize` báo trước điều đó. Đừng hạ `levels.clear`: đó là mức người dùng cần giữ.
- `cad_capabilities {"topic": "path"}` và `cad_open` với `brief: true` cho câu trả lời ngắn khi chỉ cần chừng đó.

Ai đưa số nào thì nói theo từng chỗ của mục tiêu, không nói cho cả mục tiêu:

```json
{
  "target.segments.net_AB.kind": { "by": "user", "evidence": "nét AB trong hình" },
  "target.segments.net_AB.xy": { "by": "user", "evidence": "điểm B trong hình" },
  "target.segments.*.to": { "by": "agent", "evidence": "chia đều mỗi đoạn 30 độ" },
  "target.segments.*.kind": { "by": "agent", "evidence": "tự thêm nhấc và hạ giữa các nét" }
}
```

- Mỗi đoạn có bốn chỗ: `kind`, `xy`, `z`, `to`. Ngoài ra có `target.start.angle`, `xy`, `z`, `target.levels.drawing`, `clear`, `target.tolerance.*`, `target.law`,
  `target.turn`. Dấu `*` thay một bước. Chỗ nói riêng đi trước chỗ nói chung.
- Chỗ không ai nhắc tới là `unknown`, chỗ bỏ trống trong mục tiêu là `default`, chỗ suy ra theo luật của khuôn là `derived`. Bàn làm việc tự ghi hai loại sau.
- Lời của trợ lý về người dùng vẫn là lời của trợ lý. `identityVerified` luôn là `false`.
- Đổi một số thì nguồn của số đó mất. Chỉ đổi nguồn (`cad_propose` với `sources` và `set` rỗng) thì lần duyệt của bản nháp hết hiệu lực, còn hình, lần quét và bằng chứng
  giữ nguyên.
- Dự án và gói của vòng 10 chỉ biết nguồn của cả mục tiêu. Chúng vẫn đọc được và được nói đúng như vậy, không ai suy ra từng đoạn.

`plate-studio verify GÓI.zip --json` trả `holds.sources` với `target` là `places`, `whole` hoặc `none`, đếm theo loại và danh sách chỗ chưa rõ; và
`holds.motion.scope` nói phần nào của gói đã được chấm.

- Đổi pha một cam, đổi bán kính con lăn hay đổi một điểm của mục tiêu mà không tổng hợp lại thì tầng `nominal` là FAIL và nói cam nào.
- STEP, DXF và bảng số không nằm trong câu trả lời: `cad_motion_export` trả `artifact` gồm tên tệp và SHA-256, đọc trong gói theo `manifest.json`.

Khuôn, giới hạn, ví dụ và mọi mã lỗi: [`docs/round10-contract.json`](../../docs/round10-contract.json). Mẫu tối thiểu cho một client trong kho trống:
[`scenario/path.mjs`](scenario/path.mjs).

**Người dùng cho kích thước, trợ lý chọn chỗ đặt.** Hai điều đó nằm trong cùng một tọa độ, nên khai từng thành phần thay vì gán cả tọa độ cho người dùng:

```json
{"target.segments.net_AB.xy": {"by": "mixed", "parts": {
  "size": {"by": "user", "evidence": "nét dài 8 mm"},
  "origin": {"by": "agent", "evidence": "đặt giữa mặt làm việc"}}}}
```

Thành phần là `size`, `shape`, `origin`, `direction`, `level`. Cả chỗ được giữ là lời của trợ lý, vì nguyên con số đó không do người dùng cho; trang duyệt và câu trả
lời nêu riêng từng thành phần.

### Phần nào được chấm

Một mô hình có một mục tiêu và một đầu được chấm: điểm đo `target.tool`. `PASS` chỉ nói về đường của điểm đó. Câu trả lời của `cad_path_check`, `cad_path_synthesize`,
`cad_motion_scan`, `cad_motion_export` và `cad_open` luôn có `scope` (`hsa.scope/v1`):

| Trường | Nói gì |
|---|---|
| `judged` | Điểm đo và hệ trục được chấm |
| `chain` | Chi tiết chuyển động mà đầu đó phụ thuộc vào: bỏ một chi tiết thì các khớp còn lại không giữ được đầu |
| `notJudged` | Mọi chi tiết chuyển động khác, như một con trượt phụ thêm tay, kể cả khi nó cưỡi trên con trượt của đường chính. Khối của nó vẫn được quét va chạm; **nó đi đâu thì không ai chấm** |
| `otherProbes` | Điểm đo khác nằm trên các chi tiết của `chain`: không có mục tiêu nào nói về chúng |
| `support` | Từng khớp trượt hay quay, luôn `UNVERIFIED`: không chương trình nào ở đây xét ray, ổ hay gối có đỡ nổi khớp đó. `apartMm` là khe đo được ở tư thế đang đặt, chỉ để xem |
| `assumptions` | Những điều được coi là đúng: khớp lý tưởng, con lăn luôn tựa trên cam, chưa xét lúc về gốc… |
| `machine` | Luôn `NOT_JUDGED`: đầu chính đạt không phải là cả máy đạt |
| `says` | Những điều trên bằng tiếng Việt, để đọc lại cho người dùng |

`setting`, cạnh `scope`, đo trên khối: đầu công tác là điểm nào, trên mặt nào, đường kính bao nhiêu; mặt làm việc ở độ cao nào và **không** có trong mô hình; những gì đứng yên
quanh nó. `cad_capabilities {"topic": "path"}` nói thêm hướng nét, đảo nét, con lăn gắn cứng, và rủi ro khi về gốc: lúc tìm công tắc gốc, trục quay từ chỗ không ai biết, nên
đầu công tác có thể đi xuyên mặt làm việc. Nói điều đó cho người dùng trước khi họ cho máy thật chạy.

### Tổng hợp lại không xóa phần thêm tay

`cad_path_synthesize` với `project` đặt một cơ cấu mới vào chỗ cả mô hình cũ. Mô hình cũ có thứ mà cơ cấu mới không có, như một con trượt phụ, một kích thước sửa tay hay một giới hạn
không được nêu lại, thì lời gọi bị từ chối với `would_lose_work`: không có đề xuất nào, không gì bị ghi, `lost` nêu từng chỗ và `limits` nêu từng giới hạn. `unlock` không vượt qua được.
Thiếu mỗi giới hạn thì gọi lại với giới hạn đó: `was` để giữ, hoặc số khác nếu người dùng muốn. Bề rộng tối đa, đường kính cam và độ cong không đọc lại được từ mô hình cũ; cơ cấu mới vượt quá cơ cấu cũ ở đó
thì `outgrown` nói từ bao nhiêu thành bao nhiêu, và trợ lý phải kể cho người dùng.

Có hai đường đi tiếp, và **người dùng chọn**:

- Giữ dự án cũ, sửa mục tiêu hay cam bằng `cad_propose`.
- Gọi lại với `branchName`: cơ cấu mới thành một dự án mới, còn dự án cũ giữ nguyên bản nháp, mốc và lời duyệt. Dự án mới chưa có lời duyệt nào, và `branchedFrom.leftBehind` kể những gì không đi theo.

### Câu trả lời gọn

`brief: true` ở `cad_open`, `cad_propose`, `cad_apply`, `cad_undo`, `cad_motion_solve`, `cad_motion_scan` và `cad_path_check` bỏ các bảng dài. Trạng thái, cảnh báo, cặp chi tiết có lỗi, góc tệ nhất và phần chưa
chứng minh **không bao giờ** bị bỏ; `leftOut` nêu thứ đã bỏ và lời gọi nào trả nó. `scopeShort` thay cho `scope`, trừ ở `cad_path_check`, nơi luôn có bản đủ. `cad_motion_scan` chia trang các cặp
bằng `offset` và `limit`. `cad_path_check` gọn vẫn nói vì sao một tầng không đạt: `layerCodes`, `whys`, và tối đa 12 chỗ xấu ở `problems` trên tổng `problemsInAll`. `gapAtLeastMm` là **cận dưới đã chứng minh** của khe hở, không phải khe hở đo được; `leastProvedGap` là cặp có cận đó nhỏ nhất.

### Hai trợ lý AI trên cùng một kho

Đặt cùng một `--data-dir`, đường dẫn đầy đủ, cho mọi client và cho `plate-studio`. Client mở trước giữ thư mục, các
client sau tự nối vào; đóng client nào thì phần còn lại vẫn chạy tiếp. Để biết hai bên có cùng kho không, mở cả hai rồi so
**mã phiên**: `workbench.run` của `cad_capabilities` ở mỗi client, và mã phiên trên trang (bấm tên dự án). Cùng mã phiên là cùng
một bàn làm việc, nên cùng kho. Mã phiên sinh ngẫu nhiên mỗi lần bàn làm việc mở, đổi khi mở lại, và `null` khi chưa có ai mở; mã
đọc từ trước không còn giá trị. `workspace.id` (**mã kho**) giống nhau thì chưa đủ: mã đó tính từ đường dẫn, mà hai thư mục khác nhau
có thể mang cùng đường dẫn, như khi Windows cấp AppData riêng cho một ứng dụng của Microsoft Store. Bản cũ không có `run`
thì chưa kết luận được, phải thử bằng một bản nháp. Cách kiểm đầy đủ và cách sửa khi lệch:
[`connect/`](connect/README.md). Hai mã này không phải khóa. Người sau mở lại đúng dự án bằng
`project` (dạng `p-…`) hoặc `page`: mã dự án giữ nguyên khi đổi tên dự án, còn cổng trong `page` có thể đổi sau khi mở lại.

### LightDock và trace ánh sáng

| Công cụ | Việc | Ghi |
|---|---|---|
| `cad_create_lightdock` | Tạo vỏ đèn: đế, nắp, chỗ bo mạch, cửa sổ LED, lỗ cảm biến, lỗ đầu cắm | ● |
| `cad_import_light_trace` | Nhận một trace dạng JSON viết thẳng trong lời gọi, kiểm chặt theo hợp đồng, đối chiếu SHA-256 nếu có | ● |
| `cad_light_frame` | Một mẫu của trace trên khối thật: LED bật hay tắt, ảnh PNG, trạng thái của trace đặt cạnh, địa chỉ trang | |

`cad_open`, `cad_evaluate`, `cad_propose`, `cad_preview`, `cad_apply`, `cad_undo`, `cad_save_revision`,
`cad_compare` và `cad_export_verified` dùng như với tấm. `cad_preview` có thêm `section` để cắt khối. Agent
không đánh dấu được "đã đo trên linh kiện thật": việc đó chỉ làm trên trang.

Trace được giữ nguyên từng byte. Agent dán JSON hay làm mất dấu xuống dòng cuối tệp; kèm `sha256` thì dấu đó được
trả lại đúng như tệp gốc, còn mọi khác biệt khác đều bị từ chối. LED theo đúng `outputs` trong tệp, không tính lại từ `samples`. Tệp viết tay
luôn mang nhãn "Dữ liệu thử". Phát lại không tạo mốc và không đổi STEP.

### MORPH ONE và trace bảy đoạn

| Công cụ | Việc | Ghi |
|---|---|---|
| `cad_create_digit` | Tạo một chữ số: bảy thanh lật và một khung | ● |
| `cad_import_segment_trace` | Nhận một trace `hsa.segment-trace` v1 dạng JSON viết thẳng trong lời gọi, kiểm chặt, đối chiếu SHA-256 nếu có | ● |
| `cad_digit_frame` | Một mẫu của trace trên khối thật: mặt nạ, `segments` từ a tới g, ảnh PNG, địa chỉ trang. Có `turn` thì dừng ở góc đó và nói các thanh chạm gì; `stateOnly` thì bỏ ảnh | |

`cad_open`, `cad_evaluate`, `cad_propose`, `cad_preview` (thêm `swept` để vẽ vùng quét), `cad_apply` và `cad_undo`
dùng như với tấm; `cad_save_revision` và `cad_compare` cũng vậy. Các thanh theo đúng `masks` trong tệp; `digits` chỉ
để ghi chữ và cảnh báo khi hai bên không khớp.

`cad_export_verified` của chữ số cần thêm `stand`, tư thế của bảy thanh trong tệp STEP: `mask` cho một mặt nạ đứng yên,
hoặc `trace` và `sample` cho một mẫu đã nạp, thêm `turn` để dừng giữa đường lật. Tư thế có hai khối chiếm chung chỗ thì
bị từ chối với mã `standMeets`; soát của mốc chưa đạt cũng không xuất. Gói ghi "Mô hình hình học tham khảo" và không
nói gì về in, lắp hay cơ cấu lật.

Mọi lỗi có `code`, `message` và `recovery` nói phải làm gì tiếp. Kết quả là JSON theo `outputSchema`, trừ
`cad_preview`: ảnh đi sau phần chữ, và vài client bỏ mất ảnh khi có thêm nội dung cấu trúc.

Cách ghi, cách chặn ghi đè và vòng đời dự án có sơ đồ ở [`docs/luong-ghi.md`](docs/luong-ghi.md).

## An toàn

- Chỉ nghe ở `127.0.0.1`. Không tài khoản, không gửi dữ liệu ra ngoài.
- Không có công cụ chạy lệnh máy, mở URL hay đọc, ghi tệp tùy ý. Gói chỉ vào thư mục xuất đã cấu hình,
  không ghi đè tệp khác đã có tên đó.
- Chương trình khác trên máy chỉ gọi được các lệnh dành cho agent khi đọc được khóa `app.key` trong nơi giữ
  dự án. Khóa đổi mỗi lần chạy; trên Linux và macOS chỉ tài khoản của bạn đọc được. Trang web không bao giờ
  thấy khóa này.
- Phần đang khóa (bộ lỗ A, bước và đường kính B, hướng B, kích thước phôi, chiều dày, ngưỡng) chỉ đổi được
  khi agent nêu tên phần đó trong `unlock`. Ngoại lệ chưa sửa: `cad_undo` trên tấm và LightDock lùi cả phần đang khóa; lời duyệt tấm
  khi đó thành cũ. Agent được dặn chỉ làm vậy khi bạn cho phép, và việc đó được ghi
  vào danh sách thay đổi. Đây là lời dặn có ghi sổ, không phải ổ khóa: hãy xem danh sách trong **Bản nháp**.
  Quay về một mốc cũ hay hoàn tác không gỡ khóa bạn đang đặt, và mốc cũ khác bản nháp ở phần đang khóa thì
  cũng cần `unlock`.
- Agent của bạn vẫn có công cụ riêng của nó; các giới hạn trên chỉ nói về `cad3d-mcp`.

## Kiểm thử

Từ thư mục `apps`. Test giao thức chạy đúng tệp chương trình như một tiến trình con, bằng client của SDK và
bằng một client viết tay không dùng SDK:

```bash
cargo test --locked -p cad3d-mcp
```

Ca nghiệm thu, từ R1 tới gói R2, chỉ dùng hai chương trình đã biên dịch và Node; ghi lại lời trao đổi, ảnh và
gói vào `scenario-out`:

```bash
node cad3d-mcp/scenario/r1-r2.mjs scenario-out
```

Từ một bản vẽ tới hai gói R1 và R2: ứng dụng đang mở, hai agent thay nhau trên cùng một kho có dấu và khoảng trắng.
Đóng hết rồi mở lại, đổi tên dự án, giết ứng dụng giữa chừng, hai agent sửa từ cùng một phiên bản, dời cụm lỗ cho chồng nhau:

```bash
node cad3d-mcp/scenario/drawing.mjs drawing-out
```

Số trên một bản vẽ khác, viết theo mẫu trong tệp đó, đặt ở tham số thứ hai. Biến `CAD3D_MCP` chỉ tới chương trình muốn thử, ví
dụ tệp trong một gói đã tải; `plate-studio` lấy ở ngay bên cạnh.

Trọn bài đó chỉ bằng một cách làm, như thể không có cách nào khác: một client MCP, client MCP nằm trong Codex CLI, hay chỉ
trang và tay người. Từ kho trống tới R1, đóng hết, phiên mới tìm lại dự án rồi làm R2. Thêm `--lab` thì lấy dãy 808619 từ
Mạch Lab, thêm `--picture` thì người duyệt gắn ảnh. Không AI nào tham gia, nên đạt ở đây chưa nói gì về việc AI đọc đúng bản vẽ:

```bash
node cad3d-mcp/scenario/alone.mjs client alone-out
```

```bash
node cad3d-mcp/scenario/alone.mjs codex alone-out --codex duong/dan/node_modules/@openai/codex/bin/codex.js
```

```bash
node cad3d-mcp/scenario/alone.mjs hand alone-out
```

Mọi đường lưu mốc và xuất gói của một tấm chưa ai duyệt, đường nào lọt thì mã thoát khác 0:

```bash
node cad3d-mcp/scenario/unapproved.mjs
```

Hai chương trình như trên máy của một người: đặt vào thư mục cài có dấu và khoảng trắng, chạy từ một thư mục khác,
ứng dụng mở trước rồi client mở trước, đóng, giết và mở lại từng bên; mọi lần phải cùng một kho và một địa chỉ. Rồi một
tấm đi từ số liệu tới gói mà `plate-studio verify` nhận, qua các ca chưa duyệt, sửa sau khi duyệt và xung đột phiên bản. Phần
duyệt cần Playwright; thêm `--without-browser` thì bỏ phần đó, ghi là chưa chạy, và mã thoát là 3:

```bash
node cad3d-mcp/scenario/personal.mjs target/personal-out
```

Thêm `--sdk` thì cùng kịch bản đó nói với máy chủ qua SDK MCP chính thức, và SDK so từng câu trả lời với khuôn mà công cụ đã khai. SDK
không phải phần của dự án: `npm install --no-save @modelcontextprotocol/sdk` ở một thư mục chứa `scenario`.

Ca LightDock: thu vỏ, thấy vướng, sửa, xuất gói, rồi phát mẫu 1, 6, 11 trên máy chủ và trên trang. Không có
trace thì dùng dữ liệu thử; phần chụp trang cần Playwright:

```bash
node cad3d-mcp/scenario/lightdock.mjs lightdock-out
```

Với hai tệp Mạch Lab xuất, trên Linux, macOS và Windows đều một dòng như sau:

```bash
node cad3d-mcp/scenario/lightdock.mjs lightdock-out --trace cad3d-mcp/fixtures/lightdock/mach-lab/light-40-60.json --before cad3d-mcp/fixtures/lightdock/mach-lab/light-50.json
```

Thêm `--sha256` và `--before-sha256` để đòi đúng mã băm mà báo cáo của Mạch Lab ghi. Kết quả mẫu và nguồn gốc
hai tệp: [`fixtures/lightdock`](fixtures/lightdock), [`fixtures/NOTICE`](fixtures/NOTICE).

Nối **hai máy chủ MCP thật** trong một lần: Mạch Lab chạy firmware, `cad3d-mcp` phát lại. Cần một checkout của
[labwired-core](https://github.com/vansyson1308/labwired-core) đã dựng engine theo README của nó, bản release ở
đây, và Playwright. Thiếu một trong các thứ đó, hay gặp máy chủ đóng thế, lệnh kết thúc bằng mã khác 0:

```bash
node cad3d-mcp/scenario/labwired.mjs /duong/dan/labwired-core/apps/machlab/mcp/server.mjs labwired-out
```

```powershell
node cad3d-mcp\scenario\labwired.mjs C:\duong\dan\labwired-core\apps\machlab\mcp\server.mjs labwired-out
```

Nó đọc 22 trạng thái, 22 ảnh từ máy chủ và 22 ảnh từ trang. Đèn sáng hay tắt được đọc bằng **điểm ảnh** trong
vùng LED, vùng đó tính từ số liệu vỏ chứ không từ nhãn hay JSON ([`led.mjs`](scenario/led.mjs)), rồi so với ảnh
đối chứng ở [`fixtures/lightdock/led`](fixtures/lightdock/led). Nó cũng thử những thứ phải bị bắt: sai mã băm,
sửa một bit, nhầm dự án, sai số mẫu, LED tô cố định một màu. `report.json` ghi SHA hai repo, mã băm engine, ELF,
trace và hai chương trình. Phép thử này không nằm trong CI của repo này: Mạch Lab giữ bản liên thông chính.

Cùng cách đó cho MORPH ONE, cũng với hai máy chủ thật: 26 trạng thái, 26 ảnh từ máy chủ và 26 ảnh từ trang, đọc
**từng thanh** bằng điểm ảnh ([`bars.mjs`](scenario/bars.mjs)); dừng ở 90°, một ca va chạm cố ý rồi sửa, các tệp
giả và tám kiểu ảnh hay câu trả lời sai phải bị bắt:

```bash
node cad3d-mcp/scenario/morph.mjs /duong/dan/labwired-core/apps/machlab/mcp/server.mjs morph-out
```

Ngoài ba dãy cố định, nó gửi thêm một dãy như người dùng vừa gõ, mặc định `8,0,8,6,1,9`, rồi đọc cả hai phía như trên.
Đặt dãy khác ở tham số thứ ba, ví dụ `morph-out 3,1,4,1,5`. Kết quả của dãy này nằm riêng ở mục `typed` trong `report.json`.

Kết quả mẫu: [`fixtures/morph-one`](fixtures/morph-one).

Cụm giá đỡ tĩnh, từ kho trống tới gói của hai mốc: sửa từng tham số, ống lệch 1 mm, biên dạng hở, vòng tham chiếu, đề xuất cũ, một chi
tiết bất đối xứng được quay rồi dịch, và vài biến thể sinh từ một seed được in ra. Số mong đợi tính ngay trong tệp kịch bản từ đề bài.
`--python` chỉ tới Python có Open CASCADE (cách cài ở dưới) để đọc lại từng tệp STEP; thiếu nó hay thiếu trình duyệt thì mã
thoát là 3:

```bash
node cad3d-mcp/scenario/stand.mjs stand-out --python occ/bin/python --seed 8
```

Đọc tệp STEP của một gói, LightDock, tấm khoan hay MORPH ONE, bằng **kernel khác**, Open CASCADE (mã nguồn mở), rồi so
với số trong gói và với công thức tính tay: đơn vị, số khối, vị trí, khung bao, thể tích, thêm khe hở từng cặp của
LightDock, tâm, bán kính, chiều xuyên của từng lỗ trên tấm, hay góc, màu mặt và mọi góc khối của từng thanh chữ số. Không cài được Open CASCADE thì mã thoát là 2, nghĩa là chưa kiểm:

```bash
python3.13 -m venv occ && occ/bin/pip install --require-hashes --no-deps --only-binary :all: -r cad3d-mcp/scenario/requirements.txt
```

```bash
occ/bin/python -I cad3d-mcp/scenario/step_check.py lightdock-out/goi-R2.zip bao-cao-step.json
```

Gói của thiết kế tự do có trình đọc riêng, xem cả cấu trúc lắp ráp: mấy product, mỗi lần đặt trỏ tới product nào, quay và dịch ra
sao. Số tính tay đưa vào bằng một tệp JSON, khuôn ở đầu [`assembly_check.py`](scenario/assembly_check.py):

```bash
occ/bin/python -I cad3d-mcp/scenario/assembly_check.py stand-out/goi.zip so-tinh-tay.json bao-cao.json
```

Bản vẽ DXF của một gói tấm khoan đọc bằng `ezdxf` (mã nguồn mở, đã có trong `requirements.txt`), rồi so đơn vị, hai lớp, vòng bao và tám vòng tròn với
`project.json` và `holes.csv`. Lệch chỗ nào thì mã thoát là 1; thiếu `ezdxf` hoặc gói không có bản vẽ thì là 2:

```bash
occ/bin/python -I cad3d-mcp/scenario/dxf_check.py scenario-out/package.zip
```

Thử xem gói bị sửa có bị bắt không, dù checksum đã được tính lại: [`tamper.py`](scenario/tamper.py) lấy một gói tấm
khoan có bản vẽ, mỗi lần sửa một chỗ (đổi tâm hai lỗ, đổi đơn vị, bề dày, đường kính, lời trong manifest, tệp thừa,
tệp trùng tên) rồi hỏi `plate-studio verify`, Open CASCADE và `ezdxf`. Nó in bảng ai bắt được gì. Mã thoát là 1 khi
bảng khác với điều ghi sẵn trong tệp, kể cả khi một gói thật bị từ chối:

```bash
python3 -I cad3d-mcp/scenario/tamper.py cad3d-mcp/fixtures/hs-06/goi-R1.zip target/release/plate-studio occ/bin/python occ/bin/python
```

Gói LightDock và MORPH ONE cũng vậy, không cần `ezdxf`. Gói chữ số cần tệp trace mà tư thế được lấy ra:

```bash
python3 -I cad3d-mcp/scenario/tamper.py cad3d-mcp/fixtures/lightdock/goi-R2.zip target/release/plate-studio occ/bin/python
```

```bash
python3 -I cad3d-mcp/scenario/tamper.py cad3d-mcp/fixtures/morph-one/goi-R1_mask127-63_60deg.zip target/release/plate-studio occ/bin/python cad3d-mcp/fixtures/morph-one/segment-tu-nhap.json
```

Gói hành trình của một đường đi thì hỏi xem ai đưa số nào có bị sửa không: góc do trợ lý chọn mà ghi thành của người dùng,
chỗ bị bỏ, chỗ của một đoạn không có, số khác với `target.json`. Hàng cuối của bảng nói phần không ai bắt được: sửa người
đưa số rồi tính lại mọi mã, vì gói không có chữ ký:

```bash
python3 -I cad3d-mcp/scenario/tamper.py path-out/Hai-net-mot-truc_R2-motion.zip target/release/plate-studio
```

Ứng dụng khác gọi `verify` thế nào thì xem [`evidence.mjs`](scenario/evidence.mjs), chỉ dùng Node. Nó gọi hai lượt, đi theo mã
thoát chứ không theo lời: lượt đầu soát hình học, lượt sau thêm đúng tệp trace gốc của chữ số. Kết quả là JSON có
`geometryVerified`, `traceVerified` và danh sách điều chưa kiểm:

```bash
node cad3d-mcp/scenario/evidence.mjs target/release/plate-studio cad3d-mcp/fixtures/morph-one/goi-R1_mask127-63_60deg.zip cad3d-mcp/fixtures/morph-one/segment-tu-nhap.json --link cad3d-mcp/fixtures/morph-one/lien-ket-trace.json
```

| Mã thoát | Nghĩa |
| --- | --- |
| 0 | Mọi điều gói khẳng định đã được đối chiếu |
| 1 | Có chỗ bị từ chối: hình học, trace hoặc tệp liên kết |
| 2 | Chưa kiểm được gì: thiếu chương trình, thiếu tệp |
| 3 | Hình học đúng, nhưng gói có ghi trace mà không ai đưa tệp, hoặc loại gói này không đối chiếu được với trace. **Không phải đạt** |

`lien-ket-trace.json` (`hsa.trace-link`, tạo bằng `--make-link`) nằm cạnh gói, ghi SHA-256 của từng byte gói và trace, cùng dự án, mốc, loại
và số mẫu. Gói và trace không đổi vì nó. Không tệp nào ở đây có chữ ký, nên không điều gì nói ai đã làm ra chúng. Kết quả thật của mười
ca, chạy bằng commit `bb2e5b8c`: [`docs/round7-2-verify.json`](../../docs/round7-2-verify.json).

Quay demo LightDock khoảng một phút, làm bằng chuột và phím trên trang thật; mỗi câu phụ đề được kiểm trên trang
trước khi quay tiếp:

```bash
node cad3d-mcp/scenario/demo.mjs demo-out
```

Demo MORPH ONE cũng quay như vậy. Quay xong, từng thanh ở mọi mẫu được đọc lại từ điểm ảnh, nhìn từ trên và nhìn
chếch; một thanh sai mặt là không có video. Trace đi kèm là dãy 8, 0, 8, 6, 1, 9 gõ tay, do Mạch Lab xuất:

```bash
node cad3d-mcp/scenario/morph-demo.mjs morph-demo-out
```

Hai agent và một tab cùng sửa một dự án, trong Chromium (cài Playwright như ở README của Plate Studio):

```bash
node --test plate-studio/e2e/together.test.mjs
```

Ba agent và một trang, mỗi bên một tiến trình, chung một thư mục: mở cùng lúc, thay nhau sửa, rồi bên đang phục vụ bị đóng,
bị giết giữa lúc ghi, hay đứt đường truyền:

```bash
node --test plate-studio/e2e/three.test.mjs
```

Thư mục của bản cũ mở bằng bản mới, rồi quay lại bản cũ. Không mốc nào được mất, và bản cũ không được ghi đè lên chữ số
đã có mốc; mất gì thì mã thoát khác 0. Cần cả hai bản đã biên dịch:

```bash
node cad3d-mcp/scenario/old-folder.mjs duong/dan/ban-cu/cad3d-mcp target/release/cad3d-mcp old-folder-out
```

Thư mục có dự án thiết kế tự do đã ghi nguồn số, có khớp hay có yêu cầu về lỗ, qua lại giữa bản cũ (từ vòng 8) và bản mới: bản cũ
báo `damaged`, không ghi đè, và không gửi lại được một mô hình đã rơi mất khớp:

```bash
node cad3d-mcp/scenario/old-models.mjs duong/dan/ban-cu/cad3d-mcp target/release/cad3d-mcp old-models-out
```

Thư mục có đường đã duyệt của vòng 10, nơi nguồn chỉ được ghi cho cả đường, trong tay bản mới ghi nguồn từng chỗ: bản mới đọc mà không ghi byte
nào, lần duyệt và gói cũ vẫn đúng, không đoạn nào bị gán cho người dùng; bản cũ không ghi đè lên nguồn từng chỗ và mở lại được bản sao để bên cạnh. Dự án thứ hai
đi đúng bằng độ cao phải giữ: bản cũ khuyên hạ mức đó trong chính báo cáo mà người ta đã duyệt, bản mới nói khác, mà lần duyệt và gói vẫn giữ nguyên.
Bản cũ là `cad3d-mcp` của `e8ae2bde`:

```bash
node cad3d-mcp/scenario/old-places.mjs duong/dan/ban-cu/cad3d-mcp target/release/cad3d-mcp old-places-out
```

Lên từ vòng 10.1 rồi quay về, với một dự án có đầu ra phụ thêm tay: bản mới đọc mà không ghi byte nào, R1 xuất ra đúng tệp cũ; nó lưu thêm R2, có một chỗ
nguồn `mixed`; bản cũ đọc được kho đó và coi chỗ ấy là của AI, và mở lại được bản sao đúng từng byte. Bản cũ là `cad3d-mcp` của `eaaaa94a`:

```bash
node cad3d-mcp/scenario/old-aux.mjs duong/dan/ban-cu/cad3d-mcp target/release/cad3d-mcp old-aux-out
```

Phiên client của vòng 7.2 còn mở trong lúc bản mới tiếp quản thư mục: phiên đó phải làm tiếp được với tấm, đèn và chữ số
mà không mở lại. Hai tham số là hai thư mục, mỗi thư mục có `plate-studio` và `cad3d-mcp` của một bản, bản cũ từ
`bb2e5b8c` trở đi:

```bash
node cad3d-mcp/scenario/still-open.mjs duong/dan/ban-cu target/release
```

Khớp và chuyển động, từ kho trống tới hồ sơ hành trình: hai con trượt trên một trục, chốt gặp trụ giữa hai góc không va chạm, tay quay
thanh truyền, và các ca phải bị từ chối. Số mong đợi là công thức viết trong chính kịch bản, và mỗi hồ sơ được đọc lại bằng Open CASCADE khi
có `--python`, tức là Python có Open CASCADE như ở phần đọc STEP phía trên. `--seed` chọn biến thể, vật cản và các góc không nguyên:

```bash
node cad3d-mcp/scenario/motion.mjs motion-out --python duong/dan/python --seed 9
```

Từ một đường mong muốn tới cơ cấu, trong kho trống: tổng hợp, chấm, quét, duyệt trên trang, xuất, mở lạnh, đổi pha từng cam, dời một điểm thành R2, các bài
phải bị từ chối, và đường khác theo `--seed`. Có `--python` thì gói được đọc lại bằng Open CASCADE và một bộ giải viết riêng trong
[`path_check.py`](scenario/path_check.py), không dùng chung dòng nào với chương trình:

```bash
node cad3d-mcp/scenario/path.mjs path-out --python duong/dan/python --seed 77123
```

Một đầu ra phụ thêm tay trên cùng trục: đĩa lệch tâm đẩy một con trượt. Vị trí của nó được so với công thức ở 360 góc đều và các góc lẻ theo `--seed`, gói được mở lạnh và đọc lại, rồi bỏ riêng ray và
gối. Đầu phụ phải hiện là chưa chấm ở mọi câu trả lời, và tổng hợp lại phải bị từ chối chứ không xóa nó:

```bash
node cad3d-mcp/scenario/aux-output.mjs aux-out --python duong/dan/python --seed 11
```

Trong hai kịch bản này, nút duyệt do **một chương trình đóng vai người** bấm, trên kho tạm. Đó là diễn tập, không phải lời duyệt của ai.

Kết quả mẫu nằm ở [`fixtures/r1-r2`](fixtures/r1-r2). Số mong đợi trong các ca này được tính từ kích thước
của tấm, không lấy từ phần mềm khác.

## Đã thử tới đâu

| Client | Hệ | Kết quả |
|---|---|---|
| Claude Code 2.1.357 | Linux | Phiên trò chuyện thật: AI tự chọn công cụ, tạo R1, đổi 66, bị chặn xuất, xoay B, lưu và xuất R2 |
| Claude Code 2.1.358 | Linux | Từ ảnh HS-06 tới R1; tắt hết, phiên mới mở theo ID, chỉ đổi dày 6 thành 8 mm, xuất R2. [Bản ghi](fixtures/claude-code/phien-hs06.md) |
| Claude Code 2.1.357 | Linux | Phiên LightDock: tự thấy đế vướng bo mạch 76,8 mm³ ở vỏ 70 mm, dời bo, xuất R2, đọc trace thật của Mạch Lab. [Bản ghi](fixtures/claude-code/phien-lightdock.md) |
| Codex CLI 0.180.0 | Linux | Thêm bằng lệnh ở trên, kết nối, thấy đủ 13 công cụ của lúc đó (chưa có ba công cụ LightDock), gọi thật tới bước xuất. **Chưa có phiên AI** vì máy thử không đăng nhập Codex |
| Codex CLI 0.180.0, chưa đăng nhập | Linux; Windows theo CI | Client MCP bên trong nó đi trọn từ kho trống tới R2, lúc máy chủ có 19 công cụ (nay là 25). **Không có AI**: số do kịch bản đưa |
| Client của SDK Rust, client viết tay | Linux; Windows và macOS theo CI của từng bản | Test tự động |

Lệnh cấu hình trên máy Windows và macOS thật chưa có ai thử. Tệp STEP của hai loại gói đã
được đọc bằng springrep và Open CASCADE, chưa bằng phần mềm nào khác.

## Khi có trục trặc

| Thấy | Làm |
|---|---|
| Agent báo không kết nối được | Chạy `cad3d-mcp --version` bằng đúng đường dẫn trong cấu hình |
| Không thấy dự án đang có trên trang (`notFound`), hoặc `cad_list_projects` thiếu | Client này đang dùng kho khác. So `workspace.folder` trong câu trả lời với thư mục trên trang; lệch thì đặt đúng thư mục sau `--data-dir` trong cấu hình của client và mở lại client. Thư mục và mã kho giống nhau mà vẫn thiếu thì so `workbench.run` của `cad_capabilities` với mã phiên trên trang: khác nhau là hai kho cùng đường dẫn, xem [`connect/`](connect/README.md) |
| `shut` | Không mở được kho. `workspace.folder` nói kho nào, `recovery` nói cách sửa: sai đường dẫn, chương trình khác đang giữ, hay hai chương trình không cùng một bản dựng |
| `notRunning` với `--read-only` | Mở Plate Studio bằng lệnh ghi trong `startCommand`. Thiếu `plate-studio` cạnh `cad3d-mcp` thì `recovery` ghi đúng tệp cần có và lệnh dựng |
| `there is no folder to keep projects in` | Client không truyền `LOCALAPPDATA` (Windows) hay `HOME`. Đặt `--data-dir` với đường dẫn đầy đủ |
| `conflict` | Có người sửa trước. Agent đọc lại rồi đề xuất lại; không gì bị ghi đè |
| `timeout` | Lời gọi quá `--time-limit` và đã dừng, chưa ghi gì. Gọi lại như cũ là an toàn; hay hết giờ thì tăng `--time-limit`. **Trừ khi xuất hồ sơ**: dự án có thể đã tăng một phiên bản và ghi tên hồ sơ trong danh sách dù chưa có tệp; gọi lại thì có tệp. [Lỗi còn mở](docs/luong-ghi.md#còn-mở) |
| `unsure` | Không biết chắc lệnh ghi đã xong chưa. Agent xem `cad_list_projects` hay `cad_open` trước khi gọi lại |
| Đã hủy một lệnh ghi mà vẫn thấy bản nháp | Lệnh hủy tới sau khi đã ghi. Không có gì bị tự xóa. [Rút lại một lời gọi](docs/luong-ghi.md#rút-lại-một-lời-gọi) |
| `changed_outside` | Một chương trình khác, như chương trình đồng bộ, đổi tệp dự án đúng lúc đang ghi. Chưa ghi gì, tệp kia còn nguyên; agent đọc lại rồi làm lại nếu vẫn cần. Có `aside` thì bản kia nằm ở tệp tên đó trong kho. Gặp nhiều lần thì đưa kho ra khỏi thư mục đang được đồng bộ. [Cách kiểm và giới hạn](docs/luong-ghi.md#tệp-bị-đổi-đúng-lúc-đang-ghi) |
| `would_lose_work` | Tổng hợp lại sẽ xóa thứ đã thêm hay sửa tay; chưa có gì đổi. `lost` nêu từng chỗ, `limits` nêu giới hạn cần gọi lại. [Hai cách đi tiếp](#tổng-hợp-lại-không-xóa-phần-thêm-tay) |
| `path_infeasible`, `search_exhausted` | Đã chứng minh là không làm được, và mới hết số lượt thử: hai điều khác nhau. Câu trả lời nêu đoạn, góc và giới hạn bị vượt. Đổi mục tiêu hay giới hạn là việc của người dùng |
| `invalid_sources` | Khai nguồn sai khuôn; không gì bị ghi. `problems` nêu chỗ và cách viết. Kích thước của người dùng mà gốc do AI chọn thì dùng `mixed` |
| Trạng thái `INCONCLUSIVE` | Chưa góc nào vi phạm, nhưng phép chứng minh thiếu chỗ. Thường do độ cao di chuyển đúng bằng `levels.clear`: nâng độ cao, đừng hạ `levels.clear` |
| Khớp `UNVERIFIED` | Không phải lỗi. Chương trình không xét được ray, ổ hay gối có đỡ khớp đó; người làm phải tự xem |
| `verify` báo `otherWords` | Gói do bản cũ xuất: số liệu đúng, chỉ khác câu chữ. Không đổi kết luận |
| `verify` báo `otherChoices` | Gói làm trên máy có thư viện toán khác: giữa nhiều góc tốt như nhau nó nêu góc khác. Từng chỗ đã được kiểm lại và đúng. Không đổi kết luận |
| Xin duyệt lại hành trình (`path_changed`) sau khi chép kho sang máy khác hay cập nhật hệ điều hành | Lời duyệt gắn với từng chữ số của báo cáo quét, và máy mới có thể tính khác ở chữ số cuối. Mở mốc trên trang, xem lại rồi duyệt |
| `proposalGone` | Không còn đề xuất này: kho giữ 200 đề xuất mới nhất, kể cả qua lần khởi động lại. Agent đọc lại rồi đề xuất lại |
| Biên dịch lại trên Windows báo tệp đang bị dùng | Thoát agent rồi biên dịch lại |

Chương trình ghi chẩn đoán ra **stderr**, mỗi dòng bắt đầu bằng `cad3d-mcp: `: bản dựng, kho đang dùng, bàn làm việc
tự mở hay nối vào, mã kho, và vì sao không mở được. Không có khóa nào trong đó. stdout chỉ có giao thức MCP. Client giữ
các dòng này trong nhật ký của nó.

Giấy phép như springrep: MIT hoặc Apache-2.0.
