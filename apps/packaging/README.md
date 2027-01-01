# Thư mục CAD3D cho Windows x64

Dựng hai chương trình `plate-studio.exe` và `cad3d-mcp.exe` thành một thư mục chạy được ở máy không cài gì. Launcher và
ZIP cuối của Hardware Studio do Mạch Lab làm; ở đây chỉ có phần CAD.

## Trong thư mục có gì

| Tệp | Có gì |
|---|---|
| `plate-studio.exe`, `cad3d-mcp.exe` | Hai chương trình cùng một lần dựng. Mọi tệp giao diện nằm sẵn bên trong, không chép kèm gì |
| `HUONG-DAN.txt`, `CO-LENH.txt` | Cách dùng, và mọi cờ do chính chương trình in ra |
| `giay-phep/` | Giấy phép của springrep, của thư viện chuẩn Rust và của từng thư viện Rust có mã trong chương trình |
| `manifest.json` | Commit, công cụ dựng, thư viện Windows mỗi chương trình cần, thư viện Rust, SHA-256 từng tệp |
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
git checkout claude/round6-shared-projects
```

```powershell
Push-Location apps; cargo build --release --locked -p cad3d-mcp -p plate-studio; Pop-Location
```

```powershell
node apps/packaging/pack.mjs . "..\cad3d-win-x64"
```

`pack.mjs` dừng, không ghi gì, khi cây mã khác commit, khi một thư viện thiếu giấy phép, hay khi chương trình cần thư viện
mà Windows không có sẵn.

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

Bên đóng gói cần gì ở commit này: [`docs/round6-candidate.json`](../../docs/round6-candidate.json).

## Hai commit đứng cạnh nhau

[`candidate.mjs`](candidate.mjs) ghi `release-candidate.json` cho một cặp checkout: SHA đầy đủ của hai bên, hệ điều hành, công cụ,
SHA-256 của chương trình, engine, ELF và từng trace, kết quả từng lượt chạy, và điều gì không chạy kèm lý do. Tệp nằm
ngoài hai cây mã.
