# Thư mục CAD3D cho Windows x64

Dựng hai chương trình `plate-studio.exe` và `cad3d-mcp.exe` thành một thư mục chạy được ở máy không cài gì. Launcher và
ZIP cuối của Hardware Studio do Mạch Lab làm; ở đây chỉ có phần CAD.

## Trong thư mục có gì

| Tệp | Có gì |
|---|---|
| `plate-studio.exe`, `cad3d-mcp.exe` | Hai chương trình cùng một lần dựng. Mọi tệp giao diện nằm sẵn bên trong, không chép kèm gì |
| `HUONG-DAN.txt`, `CO-LENH.txt` | Cách dùng, và mọi cờ do chính chương trình in ra |
| `giay-phep/` | Giấy phép của springrep, của thư viện chuẩn Rust và của từng thư viện Rust có mã trong chương trình |
| `manifest.json` | Commit và cây mã, công cụ và cờ dựng, lần chạy CI, từng crate với checksum, hai chương trình trước khi ký, SHA-256 từng tệp |
| `SHA256SUMS` | SHA-256 của mọi tệp, kể cả `manifest.json` |

Phần C runtime nằm trong chương trình (`-C target-feature=+crt-static`, đặt ở [`../.cargo/config.toml`](../.cargo/config.toml)),
nên máy nhận không cần cài thêm gói Visual C++. Commit cũ hơn chưa có tệp đó thì đặt biến `RUSTFLAGS` trước khi dựng.

Hai chương trình chưa ký số.

## Dựng lại, trong PowerShell

Cần Git, Node 22 và Rust cài bằng [rustup](https://rustup.rs) cùng bộ công cụ biên dịch C++ của nó. Các lệnh dưới không cần
quyền quản trị và chạy được trong thư mục có khoảng trắng và dấu tiếng Việt.

Lấy mã, giữ nguyên dấu xuống dòng như trong Git, vì tệp giao diện được nhúng từng byte:

```powershell
git clone -c core.autocrlf=false https://github.com/vansyson1308/cad3d "Mã nguồn CAD3D"
```

```powershell
Set-Location "Mã nguồn CAD3D"
```

```powershell
git checkout --detach 3f1e703133b2e40cdf8e2d333e3e048a9fb2b90d
```

```powershell
Push-Location apps; cargo build --release --locked -p cad3d-mcp -p plate-studio; Pop-Location
```

```powershell
node apps/packaging/pack.mjs . "..\cad3d-win-x64"
```

`pack.mjs` dừng, không ghi gì, khi cây mã khác commit, khi một thư viện thiếu giấy phép, khi chương trình cần thư viện mà
Windows không có sẵn, có một section vừa ghi được vừa chạy được, có byte thừa sau section cuối, hay đã mang chữ ký. Nó xem cả
hai tệp xong mới gọi chúng với `--version` và `--help`.

Các công cụ ở đây có bài thử riêng, trên những chương trình nhỏ do bài thử tự làm. CI chạy chúng trên Linux, macOS và Windows:

```powershell
node --test (Get-ChildItem apps\packaging\tests\*.test.mjs).FullName
```

## Thử như người vừa nhận

Trình duyệt thử đặt ở thư mục cha, để cây mã vẫn đúng như commit:

```powershell
Push-Location ..; npm install --no-save playwright@1.63.0; npx playwright install chromium; Pop-Location
```

```powershell
node apps/packaging/check.mjs "..\cad3d-win-x64" "..\kiem-tra" .
```

Phép thử chép thư mục sang chỗ có khoảng trắng và dấu, khóa ghi, dùng nơi giữ dự án mới, chiếm cổng 7413, mở lần hai, tắt
rồi mở lại, mở ba trang trong Chromium và chặn mọi yêu cầu ra ngoài máy. Một bước hỏng là mã thoát khác 0.

[`cad3d-win-x64.yml`](../../.github/workflows/cad3d-win-x64.yml) làm các bước này trên máy Windows mới của GitHub, thêm một tài khoản
Windows không có quyền quản trị, 30 lần mở lạnh, cả bộ thử trình duyệt, một bản vẽ thành hai gói R1 và R2, nút mở thư mục với File Explorer thật,
test Rust của hai chương trình, và hai máy chủ MCP thật cùng Mạch Lab.

Bên đóng gói dựa vào năm hợp đồng, mỗi cái có test giữ: [tấm và lời duyệt](../../docs/round7-contract.json), [thiết kế tự do](../../docs/round8-contract.json),
[chuyển động và yêu cầu](../../docs/round9-contract.json), [đường mong muốn](../../docs/round10-contract.json), [phạm vi được chấm và tổng hợp lại](../../docs/round11-contract.json). [`round7-candidate.json`](../../docs/round7-candidate.json) là ghi chép của mốc vòng 7, không phải của bản này.

## Hai commit đứng cạnh nhau

[`candidate.mjs`](candidate.mjs) ghi `release-candidate.json` cho một cặp checkout: SHA đầy đủ của hai bên, hệ điều hành, công cụ,
SHA-256 của chương trình, engine, ELF và từng trace, kết quả từng lượt chạy, và điều gì không chạy kèm lý do. Tệp nằm
ngoài hai cây mã.

## Truy nguyên một cảnh báo

Mục này cho người tìm vì sao trình duyệt hay phần mềm diệt virus cảnh báo một gói có hai chương trình này. Nó chỉ ghi
điều đọc được trong mã hoặc trong tệp. Nguyên nhân của cảnh báo đã gặp thì chưa ai biết, và không dòng nào dưới đây nói
đó là báo nhầm.

Đừng mở tệp đang bị cảnh báo, đừng gỡ dấu tải từ mạng, đừng tắt bảo vệ. Bản dựng mới chỉ chạy thử trong môi trường
riêng, sau khi đã đối chiếu nguồn, thành phần và kết quả quét.

### Tệp trong tay có phải tệp CI đã dựng

Lấy `manifest.json` từ artifact `cad3d-win-x64` của đúng lần chạy, đừng lấy tệp nằm trong gói đang nghi. `origin.run`
ghi lần chạy, `commit` và `tree` ghi mã nguồn. Rồi so từng tệp:

```powershell
(Get-Content .\manifest.json -Raw -Encoding UTF8 | ConvertFrom-Json).programs | ForEach-Object { "$($_.beforeSigning)  $($_.name)" }
Get-FileHash .\plate-studio.exe, .\cad3d-mcp.exe | Format-List Hash, Path
```

Ký số làm SHA-256 của tệp đổi. Khi đó so `imageSha256`, là SHA-256 của phần mà chữ ký bao lấy, nên trước và sau khi ký
phải như nhau. Lệnh này chỉ đọc tệp, không chạy nó, và in ra cùng những mục như `programs[].file` trong manifest:

```powershell
node apps/packaging/pe.mjs "D:\Tệp cần xem\plate-studio.exe"
```

`imageSha256` tính theo tài liệu Authenticode Microsoft công bố; mới thử với tệp do bài thử tự làm, chưa đối chiếu với
tệp ký thật.

Nếu hai chương trình khớp mà gói vẫn bị cảnh báo, phần còn lại của gói (launcher, tệp nén, tệp của bên khác) cần xem
riêng.

### Hai chương trình làm gì trên máy

Cột bên phải ghi tệp và hàm. [`tests/claims.test.mjs`](tests/claims.test.mjs) giữ phần mạng, tiến trình và crate
đúng khi mã đổi.

| Việc | Ở đâu trong mã |
|---|---|
| Nghe một cổng TCP, chỉ ở `127.0.0.1`: cổng lần trước của thư mục dữ liệu, không thì 7413, nếu bận thì chín cổng kế tiếp rồi một cổng trống bất kỳ. `cad3d-mcp` cũng mở nó khi chưa có bàn làm việc nào | `Door::open` trong `apps/plate-studio/src/http.rs`, gọi từ `place.rs`; `apps/cad3d-mcp/src/link.rs` |
| Gọi ra mạng: chỉ tới chính cổng đó ở `127.0.0.1`, để hỏi chương trình kia hoặc tự đánh thức | `ask` và `Door` trong `http.rs` |
| `plate-studio` mở trình duyệt mỗi lần khởi động, trừ khi có `--no-open`: chạy `System32\rundll32.exe url.dll,FileProtocolHandler http://127.0.0.1:CỔNG/` của Windows, gọi bằng đường dẫn đủ | `browser` trong `desk.rs`, gọi từ `main.rs` |
| Khi người dùng bấm “Mở thư mục hồ sơ” trên trang: chạy `explorer.exe "THƯ_MỤC"` của Windows, gọi bằng đường dẫn đủ, chỉ với thư mục hồ sơ đã đặt lúc khởi động | `folder` trong `desk.rs`, gọi từ `open_exports` trong `server.rs` |
| Ghi vào `%LOCALAPPDATA%\plate-studio` hoặc thư mục ở `--data-dir`: `app.lock`, `app.port`, `app.key` (khóa ngẫu nhiên, mới mỗi lần mở), `approval.key` (khóa niêm phong lần duyệt), `app.run-MÃ` (tệp rỗng, có khi đang mở kho), các tệp JSON trong `projects`, `docks`, `digits`, `traces`, `segment-traces`, `proposals`, và ảnh bản vẽ người dùng chọn trong `images`. Mỗi tệp ghi vào tên tạm `….tmp-MÃ-SỐ` rồi mới đổi tên; tệp bị thay có thêm một liên kết cứng tạm, cũng tên kiểu đó, cho tới khi thay xong. Rất hiếm khi có `….outside-MÃ.json`: bản của một chương trình khác viết vào đúng lúc đó mà không đặt về chỗ cũ được. Lúc mở kho, xóa tệp tạm của lần chạy trước đã chắc chắn chấm dứt | `place.rs`, `store.rs`, `key.rs`, `shelf.rs`, `traces.rs`, `proposal.rs`, `source.rs`, `halves.rs` |
| Ghi hồ sơ ZIP vào `exports` trong thư mục đó, hoặc thư mục ở `--exports-dir`. Luôn là tệp mới, không đè tệp khác | `exports.rs` |
| `plate-studio demo THƯ_MỤC`, chỉ khi gõ lệnh đó, ghi vào thư mục được nêu | `demo` trong `terminal.rs` |
| Trang giao diện, tức HTML và JavaScript, nằm nguyên văn trong tệp chương trình | `ASSETS` trong `server.rs` |

Tên tệp không có thư mục là của `apps/plate-studio/src`. Tiến trình con chỉ có hai loại trên.

Những điều chúng không làm, và cách tự kiểm:

- **Không tải gì, không tự cập nhật.** Không có lời gọi mạng nào khác hai dòng trên, và `apps/Cargo.lock` không có crate
  HTTP client, TLS hay tự cập nhật nào. Trang đặt `Content-Security-Policy: default-src 'self'` (trong `server.rs`), và
  `check.mjs` chặn đứng nếu trang hỏi ra ngoài máy.
- **Không đụng registry, không tự chạy cùng Windows, không cài dịch vụ.** Mã của kho không có lời gọi nào như thế.
  Bảy trong mười gốc mã ghi `#![forbid(unsafe_code)]`; ba crate `kinematics`, `parametric`, `synthesis` chưa ghi dòng đó, và phép thử
  giữ cho mọi tệp của chúng không có `unsafe` nào. Vì vậy muốn gọi thẳng Windows phải qua một crate. Khóa không có crate nào lo
  riêng việc đó, và `windows-sys` không bật phần `Registry`, `Services` hay `Shell`, xem bằng `cargo tree -e features`.
  Đối chiếu với tệp thật: `programs[].file.imports` phải không có hàm `Reg…`, `CreateService…`, `ShellExecute…`. Bản
  dựng thử trên Linux cho `x86_64-pc-windows-gnu` không có hàm nào như thế.
- **Không xin quyền quản trị.** Chương trình con chỉ mở bằng `Command` thường, không có `runas`. Trong tệp,
  `file.resources` cho biết có manifest hay không.
- **Không nén, không mã hóa tệp chương trình.** `pack.mjs` chép nguyên tệp cargo để lại (`pack.mjs`); độ hỗn loạn và
  quyền từng section nằm ở `file.sections`.

Trong bảng import, `CreateProcessW` là để chạy hai lệnh ở trên. Bảng cũng có hàm mà thư viện chuẩn Rust và các crate mang
theo, dù mã ở đây không gọi tới, như `getaddrinfo`. Hàm lấy lúc chạy qua `GetProcAddress` thì không hiện trong bảng.

Chạy thử trên Linux dưới `strace`, mỗi chương trình tạo một dự án: chỉ có cổng ở `127.0.0.1`, không tiến trình con nào
khi có `--no-open`, và chỉ ghi trong `--data-dir`. Trên Windows, `check.mjs` hỏi hệ điều hành và chỉ thấy địa chỉ
`127.0.0.1`.

### Trong tệp có gì

`programs[]` của manifest ghi, đọc từ chính tệp, không phải từ lời của chương trình:

- `file.signature`, `file.resources.versionInfo`, `file.protections`, `file.stamp`, `file.debug`, `file.overlay`: chữ
  ký, thông tin phiên bản, ASLR, DEP và CFG, lúc liên kết, tệp ký hiệu, byte thừa.
- `builtFrom.home`, `builtFrom.checkout`: số lần tên thư mục riêng và thư mục mã của máy dựng có trong tệp. Rust ghi
  đường dẫn mã nguồn vào các câu báo lỗi, nên hai số này khác không; với bản CI đó là thư mục của máy GitHub.
- `origin.crates`: mọi crate mà lần dựng lấy, với nguồn và `checksum` trong `Cargo.lock`. `linked` là có mã trong hai
  chương trình, `whileBuilding` là chỉ chạy lúc dựng. Danh sách `libraries` cũ rộng hơn: nó có cả thứ chỉ bài thử dùng,
  như `process-wrap`, không có trong chương trình.
- Phần C runtime không nằm trong `Cargo.lock`: nó từ bộ công cụ C++ của máy dựng. `file.linker` là phiên bản trình liên
  kết, `origin.run.image` là ảnh máy GitHub.

### Máy dựng đã quét gì

Mỗi lần chạy để lại artifact `quet-cad3d-win-x64`, một tệp JSON của [`scan.mjs`](scan.mjs): Microsoft Defender với phiên
bản, bộ chữ ký, cách đặt và mã thoát, trên hai chương trình trước khi có gì chạy chúng, trên thư mục, và trên ZIP như
khi tải về từ GitHub. Trước mỗi lần, nó phải tìm ra tệp thử EICAR đặt sẵn, nếu không thì không được tính.

- `threatFound`: có phát hiện, job hỏng. Hai lần quét đầu đứng trước bước giao, nên khi đó không có thư mục nào được giao;
  lần quét ZIP phải đứng sau, vì GitHub tạo ZIP lúc giao.
- `noThreatFound`: Defender không thấy gì, với bộ chữ ký đó, vào lúc đó. Không phải lời bảo đảm.
- `notScanned`: chưa quét được, kèm lý do. Không phải là đạt. Lần chạy vẫn đi tiếp, vì máy đó dùng một lần, không giữ
  khóa nào và tự dựng ra hai tệp; nhưng thư mục ấy phải được quét ở nơi khác trước khi ai mở nó.

Máy GitHub không dựng lại được SmartScreen, bước kiểm của trình duyệt khi tải, uy tín của tệp hay của người ký, và phần
tra cứu đám mây có thể đang tắt (`scanner.cloudReporting`). Vì thế một bản quét sạch không cho biết trình duyệt sẽ nói
gì, và không giải thích được cảnh báo đã gặp. ZIP của Mạch Lab là tệp khác, cần quét riêng.

### Dựng lại từ cùng commit

Làm như mục “Dựng lại” ở trên, với `git checkout` đúng `commit` trong manifest, rồi kiểm `git rev-parse "HEAD^{tree}"`
bằng `tree` và `rustc -vV` bằng `toolchain`. `tree` khớp thì mọi tệp mã đều khớp, kể cả `apps/Cargo.lock`. Số ở
`origin.lockfile.sha256` tính trên tệp như kho giữ nó; git trên Windows có thể đổi cách xuống dòng, nên `Get-FileHash` ở
đó có thể ra số khác. Cargo tự đối chiếu mỗi crate tải về với `checksum` trong khóa.

### Hai lần dựng cùng commit có cho cùng một tệp không

Chỉ khi dựng ở cùng thư mục, và trên Windows cả khi đó cũng không. Đã thử ở commit `f8f377f`, Rust 1.99.0, trên một máy
Linux, cùng một lệnh dựng cả hai chương trình:

| Đổi gì giữa hai lần | Kết quả |
|---|---|
| Không gì cả, dựng lại từ đầu, chương trình cho Linux | Giống nhau từng byte |
| Thư mục chứa mã, dựng từ đầu, chương trình cho Linux | Khác nhau |
| Không gì cả, chỉ biên dịch và liên kết lại hai chương trình, cho `x86_64-pc-windows-gnu` | Khác ở hai chỗ trong header: lúc liên kết và checksum của header |
| Thư mục chứa mã, cho `x86_64-pc-windows-gnu` | Khác nhau, cả cỡ tệp |

Hai nguyên nhân thấy được:

- **Đường dẫn.** springrep và các ứng dụng là crate nằm trên đĩa, nên cargo tính mã băm của chúng từ cả thư mục. Mã băm
  ấy nằm trong tên hàm và quyết định thứ tự các phần khi liên kết. Bỏ mã băm đi thì tên hàm của hai bản giống hệt nhau;
  crate lấy từ crates.io giữ nguyên mã băm. Đường dẫn của mã và của kho crate cũng nằm nguyên văn trong tệp, ở các câu
  báo lỗi.
- **Lúc liên kết**, trình liên kết ghi vào header của tệp Windows.

Dựng riêng một chương trình, chỉ với `-p plate-studio`, cũng cho tệp khác: cargo chọn feature của crate, như của
`serde_json`, theo mọi gói được dựng cùng lúc.

Vì vậy SHA-256 của bản tự dựng khác bản CI thì chưa nói lên điều gì, cả về an toàn lẫn về sửa đổi. Để biết tệp trong tay
có phải tệp CI không, so với `beforeSigning` hoặc `imageSha256` như ở trên. Bản CI dùng trình liên kết MSVC; chưa thử
dựng nó hai lần. Lần dựng ở đây không thêm cờ nào để ép hai bản giống nhau.
