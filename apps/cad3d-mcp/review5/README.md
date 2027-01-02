# Bộ kiểm bản 5: lệnh hủy, và firmware thật tới tận hình

Bản này **đứng cạnh** bản 4 ([`../review4`](../review4)), không thay. Bản 4 còn nguyên từng byte: mã băm bộ chạy của nó vẫn là
`b70a7a2f4ae6281b95bc397ec9c4991530aae2630368039af9a4dc7d421b056d`, và 408 ca bắt buộc của nó vẫn phải chạy riêng.

| | Hỏi gì | Ca |
|---|---|---|
| Phần `cancel` | Hủy một lời gọi thì có còn gì được ghi không, và có ai được báo sai không | K01–K15 |
| Phần `firmware` | Đèn trong hình có đúng là do ELF nằm trong gói của Mạch Lab sinh ra không | E01–E12 |

Không cần tài khoản, không cần mạng, không cài thêm gì. Chỉ dùng kho thử của chính nó.

## Chạy

Với một bộ cài đã giải nén (`$cai`) và plugin của nó (`$plugin`), `$kiem` là thư mục `apps\cad3d-mcp` của bộ kiểm:

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\review5\review.mjs" --package "$cai" --temp $env:TEMP --out "$env:TEMP\review-v5" --plugin "$plugin\claude\hardware-ai-studio" --plugin "$plugin\antigravity\hardware-ai-studio" --plugin "$plugin\openai\hardware-ai-studio" --plugin "D:\Hardware-AI-Studio.mcpb" --approved "$kiem\review4\approved.json"
```

Rồi đọc lại bằng cổng độc lập. Cổng đếm lại từ đầu, không tin lời bộ chạy:

```powershell
& "$cai\ung-dung\app\node\node.exe" "$kiem\review5\gate.mjs" --run "$env:TEMP\review-v5"
```

Với riêng hai chương trình CAD, chưa nằm trong gói nào:

```bash
node review5/review.mjs --programs THƯ_MỤC_CÓ_HAI_CHƯƠNG_TRÌNH --sha COMMIT --temp THƯ_MỤC_TẠM --out THƯ_MỤC_KẾT_QUẢ --part cancel
```

| Tham số | Để làm gì |
|---|---|
| `--only direct,stdio,codex,mcpb,claude-plugin,codex-plugin,antigravity` | Chỉ những cột này. Còn lại ghi `NOT_RUN` |
| `--part cancel,firmware` | Chỉ phần này |
| `--times N` | Số lần cho mỗi mốc thời gian, mặc định 6 |
| `--runtime before\|after` | Chỉ cho bản CAD không có tên trong [`runtimes.json`](runtimes.json). Bản có tên thì theo tệp đó, nói khác đi là hỏng |
| `--playwright`, `--browser` | Cho E12. Không có thì E12 là `NOT_RUN` |

| Mã thoát | Nghĩa |
|---|---|
| 0 | Mọi ca được hỏi đều đạt |
| 1 | Có ca hỏng, hoặc tệp kết quả không đúng dạng |
| 3 | Có ca chưa chạy, hoặc bản CAD là bản **đã biết là có lỗi** (`KNOWN_FAULT`) |
| 2 | Gọi sai |

## Trước và sau khi sửa

[`runtimes.json`](runtimes.json) nói bản CAD nào chưa có bản sửa. [`profiles.json`](profiles.json) nói ở bản đó ca nào hỏng và bằng đúng mã lỗi nào. Bản cũ hỏng đúng như
thế thì cột ra `KNOWN_FAULT`, mã thoát 3, **không bao giờ là `PASS`**. Hỏng vì mã khác, hay ca khác hỏng, là `FAIL`.

## Các tệp

| Tệp | Việc |
|---|---|
| [`review.mjs`](review.mjs) | Lệnh chính |
| [`cancel.mjs`](cancel.mjs), [`sweep.mjs`](sweep.mjs), [`order.mjs`](order.mjs), [`between.mjs`](between.mjs) | Các ca hủy. `between.mjs` đứng giữa hai chương trình và ghi giờ từng yêu cầu tới, để thứ tự là số đo chứ không phải suy đoán |
| [`firmware.mjs`](firmware.mjs) | Các ca firmware |
| [`gate.mjs`](gate.mjs) | Cổng độc lập |
| [`gather.mjs`](gather.mjs) | Gom nhiều lượt của bản 4 và bản 5 thành một bảng theo hệ điều hành và đường nối. Hai gói cùng nhãn mà khác byte thì từ chối gộp |
| [`pin.mjs`](pin.mjs) | Ghi thành phần một gói tới từng mã băm, rồi so lại trước khi dùng và sau khi cài |
| [`GATES.md`](GATES.md) | Ca nào thay ca nào, 408 và 411, ba chặn cũ của A |
| [`KNOWN-LIMITS.md`](KNOWN-LIMITS.md) | Những gì vẫn chưa hết |

## Gom nhiều lượt

```bash
node review5/gather.mjs --run KẾT_QUẢ_1 KẾT_QUẢ_2 --components components.json --out matrix.json --table matrix.md
```

Đúng một bản dựng cho mỗi bảng. Nhãn `0.1.0-<lab>-<cad>` chỉ nói nguồn, không nói tệp: ba bản dựng của CONNECT-04 mang cùng nhãn mà là ba gói khác nhau. Gặp vậy lệnh dừng với `SAME_LABEL`, mã
thoát 1. `--separate` cho liệt kê cạnh nhau, vẫn không cộng.

## Bộ kiểm này không nói gì về

- Ứng dụng AI thật đã đăng nhập: `clientVerified` luôn là `NOT_RUN`.
- Windows desktop: chạy trên Linux hay máy chủ CI thì kết quả là của Linux hay của máy chủ CI.
- Chữ ký, và việc được phép phát hành.
