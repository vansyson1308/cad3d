# Dựng CAD3D trên máy của bạn

Hướng dẫn này dựng `cad3d-mcp.exe` và `plate-studio.exe` từ mã nguồn, cho **một người, trên máy Windows x64 của chính người đó**.

**Dùng cùng Mạch Lab thì không cần trang này.** Bắt đầu từ
[Hardware Studio AI trong `labwired-core`](https://github.com/vansyson1308/labwired-core/tree/claude/hardware-studio-r11/apps/hardware-demo):
bộ cài ở đó tự chọn đúng commit CAD3D, tự dựng, tự chạy `cad3d-mcp` với kho của nó và nối Claude Code hoặc
Codex. Bạn không phải mở server thứ hai, không phải tìm tệp exe. Trang này để dùng CAD3D một mình, để kiểm lại phần
dựng, và cho người viết bộ cài.

Không có gói ZIP nào để tải ở đây. Gói của vòng 6 và gói cách ly của vòng 7 không dùng để cài. Chrome, Defender hay
Windows cảnh báo một tệp thì dừng với tệp đó và ghi lại nguyên văn cảnh báo; đừng bỏ qua cảnh báo, đừng tắt bảo vệ.

## Cần có

| Thứ | Để làm gì |
|---|---|
| Windows 10 hoặc 11, 64 bit | |
| [Git for Windows](https://git-scm.com) | Lấy mã nguồn. Để cài đặt mặc định cũng được |
| [rustup](https://rustup.rs) | Tự lấy đúng Rust 1.99.0 ghi trong `rust-toolchain.toml` ở lần dựng đầu |
| Bộ công cụ C++ của Visual Studio (Build Tools là đủ), kèm Windows SDK | Để liên kết chương trình. Trình cài rustup hỏi và hướng dẫn cài |
| Mạng ở lần dựng đầu | Tải thư viện Rust từ crates.io, đúng bản trong `apps/Cargo.lock` |

Không có Visual Studio thì xem [mục dưới](#không-có-visual-studio). Không cần Node, Python hay tài khoản nào để dựng.

## Dựng và đặt vào chỗ ở lâu dài

Mọi lệnh trong trang này là lệnh cho người dùng, gõ được nguyên văn. Chạy lần lượt trong **cùng một** cửa sổ PowerShell:

```powershell
$lab = 'https://raw.githubusercontent.com/vansyson1308/labwired-core/claude/hardware-studio-r11'
$sha = (Invoke-RestMethod "$lab/apps/hardware-demo/package/cad-sha.txt").Trim()
$nguon = "$env:USERPROFILE\Hardware Studio AI\nguon\cad3d"
$cai = "$env:LOCALAPPDATA\Programs\CAD3D\$sha"
$kho = "$env:LOCALAPPDATA\HardwareStudioAI\workspaces\v1\cad"
$sha
```

Dòng cuối phải in ra đúng 40 ký tự; không phải thì dừng. Đó là commit CAD3D mà Mạch Lab đã kiểm cùng, đọc từ tệp duy nhất được quyền chọn
cặp, nên trang này không phải ghi lại một SHA rồi để nó cũ đi. Hãy ghi số đó lại. Muốn dựng một commit khác thì gán thẳng: `$sha = '…'` với đúng 40 ký
tự được giao, đừng ghi tên nhánh.

Bản này là ứng viên nội bộ, mô phỏng, chưa đóng băng và chưa ai xác nhận trên máy chủ dự án. Nó mở được kho của các vòng trước. Dự án nó đã sửa thì bản
cũ hơn có thể không đọc được, nên **sao lưu kho trước**, hoặc đặt `$kho` là một thư mục mới để thử. Quay lại bản cũ: xem [sao lưu và phục hồi](#sao-lưu-và-phục-hồi).

`$kho` ở đây đúng là kho của Hardware Studio AI. Muốn kho riêng thì đặt đường dẫn đầy đủ khác.

```powershell
git clone --no-checkout https://github.com/vansyson1308/cad3d.git "$nguon"
git -C "$nguon" checkout --detach $sha
```

Giữ `--no-checkout`. Clone thường lấy nhánh `main` ra đĩa trước; khi nhánh đó chưa có `.gitattributes`, Git for Windows đổi kiểu xuống dòng
của các tệp mà `git status` không báo; hai bản dựng từ cùng một commit khi ấy in ra hai mã nguồn kernel khác nhau.

```powershell
Set-Location "$nguon\apps"
cargo build --release --locked -p cad3d-mcp -p plate-studio
```

Hai chương trình nằm ở `apps\target\release\cad3d-mcp.exe` và `apps\target\release\plate-studio.exe`. Chép **cả hai** vào
một thư mục, để dựng lại hay xóa mã nguồn không ảnh hưởng tới bản đang dùng:

```powershell
New-Item -ItemType Directory -Force "$cai" | Out-Null
Copy-Item target\release\cad3d-mcp.exe, target\release\plate-studio.exe "$cai"
Get-FileHash "$cai\cad3d-mcp.exe", "$cai\plate-studio.exe" | Format-List Hash, Path
& "$cai\cad3d-mcp.exe" --version
& "$cai\plate-studio.exe" --version
```

Thư mục `apps\target` của mã nguồn chiếm khoảng 800 MB, xóa được sau bước này.

Phần trong ngoặc của hai dòng `--version` phải giống nhau. SHA-256 thì **không** trùng với số của máy khác: tệp exe trên
Windows không dựng lại được giống từng byte. Hãy ghi lại số của chính máy bạn.

## Nối trợ lý AI

Chọn một. Chỉ cần một trợ lý, đã cài và đã đăng nhập bằng tài khoản của bạn. Giữ nguyên nháy quanh `'--'`: PowerShell
nuốt mất `--` trần khi `claude` hay `codex` được cài bằng npm.

Claude Code:

```powershell
claude mcp add --scope user cad3d '--' "$cai\cad3d-mcp.exe" --data-dir "$kho"
claude mcp get cad3d
```

Codex CLI:

```powershell
codex mcp add cad3d '--' "$cai\cad3d-mcp.exe" --data-dir "$kho"
codex mcp get cad3d
```

Claude Code có thể ghi `Not checked (folder not trusted…)` thay cho Connected: mở `claude` ở thư mục đó một lần, trả lời câu hỏi về
thư mục, rồi hỏi lại. Đã nối cũng chỉ có nghĩa là chương trình chạy được. Để chắc là đúng kho, nhờ trợ lý AI:

> Gọi `cad_capabilities` rồi cho tôi `workspace.folder`, `workbench.url` và `workbench.run`.

Mở `workbench.url`: `workbench.run` phải trùng **mã phiên** trên trang của Plate Studio mà bạn dùng. Mã phiên đổi mỗi lần Plate
Studio mở lại, nên so trong lúc cả hai đang mở. Chỉ trùng mã kho thì chưa đủ. Kho mới thì trống: không dự án nào tự sinh ra.

Không phải mở gì thêm: `cad3d-mcp` tự phục vụ trang ở `workbench.url`, và client hay ứng dụng mở sau thì tự nối vào. Muốn
trang còn đó khi trợ lý AI đã tắt, hoặc làm tay, thì mở Plate Studio trên cùng kho:

```powershell
& "$cai\plate-studio.exe" --data-dir "$kho"
```

## Từ kho trống tới gói đã kiểm

Bốn bước này là của bạn, với một trợ lý AI:

1. **Giao bài** bằng lời thường, kèm bản vẽ hay số đo. Mẫu lời nhờ: [`nho-mot-tro-ly-ai.md`](../apps/cad3d-mcp/docs/nho-mot-tro-ly-ai.md). Trợ lý phải dừng ở bản nháp, nói số nào nó
   tự chọn, và đưa địa chỉ trang.
2. **Tự xem và duyệt** trên trang đó. Trang ghi ai đưa số nào, và phần nào **chưa ai chấm**. Không công cụ nào của trợ lý AI bấm thay được.
3. **Lưu mốc và xuất**: bấm trên trang, hoặc nhờ trợ lý AI sau khi đã duyệt. Gói ZIP có STEP nằm ở `exports` trong kho.
4. **Kiểm lại** gói mới nhất. Lệnh dựng lại khối từ số liệu và so từng tệp trong gói; `Gói nguyên vẹn` và mã thoát 0 là đạt:

```powershell
$goi = Get-ChildItem "$kho\exports" -Filter *.zip | Sort-Object LastWriteTime | Select-Object -Last 1
& "$cai\plate-studio.exe" verify $goi.FullName
```

Mã thoát 3 nghĩa là gói đúng nhưng còn điều chưa chứng minh, 1 là không đạt. STEP trong gói mở được bằng phần mềm CAD bạn đang dùng; đơn vị mm.

## Sao lưu và phục hồi

Tắt Hardware Studio AI, Plate Studio và trợ lý AI trước. Kho là một thư mục; chép cả thư mục là đủ, gồm dự án, ảnh bản vẽ,
lời duyệt và các gói đã xuất:

```powershell
$ban = "$env:USERPROFILE\sao-luu-cad3d\$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Force (Split-Path $ban) | Out-Null
Copy-Item -Recurse "$kho" "$ban"
```

Phục hồi vào **đúng đường dẫn cũ**, và giữ bản đang có sang một bên:

```powershell
Rename-Item "$kho" "cad-truoc-phuc-hoi-$(Get-Date -Format yyyyMMdd-HHmmss)"
Copy-Item -Recurse "$ban" "$kho"
```

- Phục hồi đúng đường dẫn thì lời duyệt còn hiệu lực. Sang đường dẫn khác hay máy khác thì dự án và mốc còn nguyên, nhưng
  phải duyệt lại trước khi lưu và xuất: lời duyệt gắn với kho nơi nó được bấm.
- Bản sao lưu có khóa riêng của kho (`approval.key`) và ảnh bản vẽ. Giữ nó như giữ chính kho, đừng gửi đi. Gửi một dự án thì
  dùng **Tải tệp dự án** trên trang.
- Đừng sửa JSON trong kho bằng tay.

## Lên bản mới và quay lại bản cũ

Mỗi commit nằm ở một thư mục riêng dưới `%LOCALAPPDATA%\Programs\CAD3D`, nên bản cũ vẫn còn. Lên bản mới: sao lưu kho, làm lại
phần dựng với `$sha` mới, rồi trỏ client sang thư mục mới. Quay lại: đặt `$cai` về thư mục cũ rồi cũng trỏ lại. Trỏ lại là gỡ
rồi thêm:

```powershell
claude mcp remove --scope user cad3d
claude mcp add --scope user cad3d '--' "$cai\cad3d-mcp.exe" --data-dir "$kho"
```

```powershell
codex mcp remove cad3d
codex mcp add cad3d '--' "$cai\cad3d-mcp.exe" --data-dir "$kho"
```

Mở lại client sau đó. Hãy để ứng dụng và client chạy cùng một bản: hai bản khác số API thì bên mở sau bị từ chối kèm lý do, và
không gì bị ghi. Quay lại bản cũ mà cần đúng trạng thái trước khi lên bản thì phục hồi bản sao lưu.

**Từ vòng 9 quay về vòng 8.** Bản vòng 8 không hiểu ba thứ mới của thiết kế tự do: khớp và chuyển động, yêu cầu về lỗ, và nguồn của
từng tham số. Dự án có một trong ba thứ đó được nó báo là không đọc được; nó để nguyên tệp, không sửa, không xóa. Các dự án khác vẫn
mở như thường. Mở lại bằng bản vòng 9 thì dự án ấy có lại đủ, kể cả mốc và lời duyệt. Đừng gỡ tay phần mới khỏi tệp để ép bản cũ đọc.

**Từ vòng 10 quay về vòng 9.** Bản vòng 10 mở kho của vòng 9 mà không ghi gì, và các mốc đã duyệt xuất ra đúng tệp cũ từng byte. Bản nháp
thì được hỏi duyệt lại một lần, vì lời duyệt nay đi kèm nguồn số và giả định. Chính lần duyệt mới đó đưa tệp dự án sang dạng mà bản vòng 9
không đọc được: nó báo dự án hỏng và để nguyên tệp. Trước khi ghi dạng mới, chương trình tự giữ nguyên tệp ngay trước đó ở
`backup\models\<mã dự án>.v<phiên bản>-<mã tệp>.json` trong kho. Không giữ được thì nó không ghi.

Muốn dùng lại bản vòng 9 với dự án đó: tắt mọi chương trình, sao lưu cả kho như trên, thử trên bản chép trước, rồi chép tệp trong
`backup\models` về `models\<mã dự án>.json`. Dự án trở lại đúng lúc đó, mất những gì làm sau; lời duyệt cũ còn hiệu lực nếu kho vẫn ở
đường dẫn cũ. Các bản giữ lại không tự bị xóa.

**Từ vòng 10.1 quay về vòng 10.** Cũng như trên, chỉ khác ở lúc đổi dạng: tệp dự án sang dạng mới khi bản vòng 10.1 ghi một đường mục tiêu mới hay
sửa một đường đã có, vì khi đó nó ghi ai cho từng chỗ, chỗ nào là mặc định và chỗ nào suy ra. Dự án không có đường mục tiêu, hay có mà chưa sửa, thì
bản vòng 10 vẫn đọc được. Dự án đã sang dạng mới thì bản vòng 10 báo là không đọc được và để nguyên tệp; bản ngay trước đó nằm ở `backup\models`, chép về như trên. Mở kho cũ bằng bản
vòng 10.1 không ghi gì: nguồn cũ được đọc là của cả đường, chưa rõ từng đoạn, và lời duyệt cũ còn nguyên.

**Từ vòng 11 quay về vòng 10.1.** Tệp dự án không đổi dạng: bản vòng 10.1 mở được dự án mà bản vòng 11 đã sửa, kể cả mốc và lời duyệt. Hai điều nó không có:
nó không báo phần nào chưa ai chấm, và tổng hợp lại trên bản đó **xóa phần thêm tay mà không báo trước**. Dự án có phần thêm tay thì đừng tổng hợp lại bằng bản cũ.
Gói xuất từ bản vòng 11 thì kiểm bằng bản vòng 11: bản cũ so cả câu chữ nên có thể từ chối.

## Không có Visual Studio

Rust có bộ công cụ GNU mang đủ mọi thứ trừ một `dlltool` chạy được; `llvm-ar.exe` của chính Rust làm thay khi mang tên
`dlltool.exe`. Trình liên kết là `rust-lld`, đã đặt sẵn trong `apps/.cargo/config.toml`: đừng đổi về trình liên kết GNU, bản dựng ra
khi ấy sập ngay lúc mở. Chạy sau khi lấy mã nguồn, thay cho lệnh `cargo build` ở trên:

```powershell
$bo = '1.99.0-x86_64-pc-windows-gnu'
rustup toolchain install $bo --profile minimal --component llvm-tools
$dll = "$env:LOCALAPPDATA\Programs\CAD3D\dlltool"
New-Item -ItemType Directory -Force "$dll" | Out-Null
Copy-Item "$(rustc "+$bo" --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin\llvm-ar.exe" "$dll\dlltool.exe"
$env:PATH = "$dll;$env:PATH"
Set-Location "$nguon\apps"
cargo "+$bo" build --release --locked -p cad3d-mcp -p plate-studio
```

## Khi có trục trặc

| Thấy | Làm |
|---|---|
| `error: linker 'link.exe' not found` | Thiếu bộ công cụ C++ của Visual Studio, hoặc dùng cách không cần Visual Studio ở trên |
| `Access is denied` hay tệp đang bị dùng khi chép hoặc dựng | Tắt ứng dụng và trợ lý AI đang chạy `cad3d-mcp`, rồi làm lại |
| `claude.ps1` hay `codex.ps1` `cannot be loaded because running scripts is disabled` | Gõ `claude.cmd` hay `codex.cmd` thay cho `claude`, `codex`. Không cần đổi chính sách của máy |
| Client báo không nối được | Chạy `& "$cai\cad3d-mcp.exe" --version`. Chạy được thì xem dòng `cad3d-mcp: …` trong nhật ký của client |
| Dự án có trên trang mà trợ lý AI không thấy | Hai bên ở hai kho. So thư mục rồi mã phiên, đặt lại `--data-dir` |
| `Invoke-RestMethod` báo lỗi, hoặc `$sha` không in ra 40 ký tự | Chưa có mạng, hoặc mạng chặn `raw.githubusercontent.com`. Mở tệp `cad-sha.txt` của Mạch Lab bằng trình duyệt rồi gán `$sha` bằng tay |
| `verify` nói không tìm thấy tệp | Chưa xuất gói nào vào `exports` của `$kho` này, hoặc trợ lý AI đang dùng kho khác |
| Lỗi khác | [Bảng lỗi của `cad3d-mcp`](../apps/cad3d-mcp/README.md#khi-có-trục-trặc) |

## Giới hạn

- Dành cho máy một người dùng. **Không** tuyên bố an toàn trên máy có nhiều tài khoản cùng đăng nhập: xem
  [việc để sau](../apps/plate-studio/docs/backlog.md). Chương trình của tài khoản khác đang chạy cùng lúc gửi được cả lời duyệt.
  Trên máy dùng chung, tắt ứng dụng và trợ lý AI khi rời máy.
- Chương trình đang giữ kho mà tắt ngang thì trang báo mất liên lạc và khóa các nút ghi. Mở lại Plate Studio, trang tự nối lại,
  đọc lại dự án rồi mới cho ghi tiếp. Số đang gõ dở vẫn còn trên trang, nên đừng đóng trang trước khi nối lại.
- Chỉ nghe ở `127.0.0.1`, không gửi gì ra ngoài. Trợ lý AI bạn nối thì có gửi hội thoại và ảnh bạn đưa cho dịch vụ của nó;
  đó là phần của trợ lý ấy.
- Hai exe tự dựng không được ký số.
- “Đạt” chỉ nói hình học danh nghĩa đạt hai ngưỡng đã nhập; không nói lắp vừa, đủ bền, đạt dung sai hay gia công được.

## Đã thử với bộ công cụ nào

Đây là các công cụ mà CI của nhánh `claude/round11-personal` dùng, dựng từ checkout mới trên máy Windows của GitHub, chưa phải trên máy của ai:
[các lượt chạy](https://github.com/vansyson1308/cad3d/actions/workflows/cad3d-win-x64.yml?query=branch%3Aclaude%2Fround11-personal). Lượt của đúng commit bạn cài, với bản của từng công cụ, nằm trong bản kê của Mạch Lab.
Bản khác của các công cụ này có thể vẫn dựng được, chỉ là chưa thử.

| | Visual Studio | Không có Visual Studio |
|---|---|---|
| Máy | Windows Server 2025, 10.0.26100, x64 | như bên |
| Rust | 1.99.0, `x86_64-pc-windows-msvc`, host cùng tên | 1.99.0, `x86_64-pc-windows-gnu`, host cùng tên |
| Trình liên kết | MSVC 14.52.37025, Visual Studio 2026 18.13 | `rust-lld` và `llvm-ar` của chính Rust 1.99.0 |
| Windows SDK | 10.0.26100.0 | không cần |
| Thư viện C | liên kết tĩnh (`+crt-static`): không cần cài VC++ Redistributable | `msvcrt.dll` có sẵn trong Windows |
| Dựng lần đầu, kể cả tải thư viện | khoảng 6 phút | khoảng 5 phút |
| Đường dẫn mã nguồn có dấu và khoảng trắng | được | được |

Cả hai chỉ nhập DLL có sẵn trong Windows, và Defender trên máy đó không báo gì. Điều đó không phải lời bảo đảm cho máy của bạn.
