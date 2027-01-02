# CONNECT-06, phần CAD: đọc trước tiên

| | |
|---|---|
| Runtime CAD | **`434e8225242078968154bdcf076fdc466168b58c`**, không đổi ở vòng này |
| Bộ kiểm bản 5, đã đóng băng | `3fe64f72aa12e648cfbb086ba5eb520147de12a3`, nhánh `feature/connect-05-cancel` |
| Vòng 06 | nhánh `feature/connect-06-cad-proof`: chỉ bộ kiểm, bằng chứng, tài liệu |
| PR xem xét | <https://github.com/vansyson1308/cad3d/pull/5>, bản nháp, so 05+06 với 04. Để đọc, không để merge vào 04 |
| Phát hành | `RC_INTERNAL`. TRIAL và PUBLIC đóng |

## Kết quả

Hai gói mà bên Mạch Lab định bàn giao, đọc từ nhật ký thô ở CI của họ và xác nhận theo mã băm. Mỗi cột đứng riêng, không cộng.

| | Linux | Windows Server |
|---|---|---|
| Gói ZIP, SHA-256 | `d8974398a72a0f60ef80d43935fe5843616fb95808ee55f39ce735c465da0eae` | `0bcf340908c44eff5eb97ca22b4df999273f49157c0f106dd3428094fcd936e0` |
| v4 cố định, X08 | 408/408, 3/3 | 408/408, 3/3 |
| v5 | 168/168 | 168/168 |
| v6 | 82/82 | 82/82 |
| Mức cao nhất đã đạt | `B_REVIEWED_REPORT` | `B_REVIEWED_REPORT` |
| Bên CAD chạy lại trên cùng tệp | chưa | chưa |
| Chữ ký | chưa có | chưa có |

Bên CAD cũng tự dựng gói từ cùng nguồn và chạy ba bộ trên cả hai hệ, cùng đạt. Đó là tệp khác, mã băm khác, mức `SOURCE_PINNED`.

Xem [`results/KET-QUA.md`](results/KET-QUA.md): từng hệ, từng gói, từng tuyến, kèm URL của lượt chạy. Số ở đó do [`report.mjs`](report.mjs) tính lại từ từng ca. Bản máy đọc cũng nằm trong thư mục ấy.

## Đọc nhanh từng việc

| Việc | Ở đâu |
|---|---|
| Lỗi hủy sớm: năm thời điểm, hai thứ tự bị ép, số lần theo từng mốc | [`README.md`](README.md), mục "Lỗi hủy" |
| Mất câu trả lời sau khi đã ghi | `README.md`, mục "Mất câu trả lời" |
| Từ firmware tới màn hình, và trang phát lại của bên Mạch Lab | `README.md`, mục "Từ ELF tới màn hình" |
| Bốn thành phần của bên Mạch Lab | [`verdict/KET-LUAN.md`](verdict/KET-LUAN.md) |
| Mười ca A01–A10 được thay bằng gì | [`A01-A10.md`](A01-A10.md) |
| Đường về `main` | [`VE-MAIN.md`](VE-MAIN.md) |

## Chạy lại

Đứng ở `apps/cad3d-mcp` của một bản checkout sạch, Node 22.24.0. Không cần tài khoản, không cần mạng, chỉ dùng kho thử trong thư mục tạm bạn nêu.

Bộ đọc báo cáo, cùng một mẫu đạt và hai mươi mẫu phải bị từ chối:

```bash
node proof6/samples.mjs --check
```

Xác nhận một gói do bên Mạch Lab dựng, từ nhật ký thô của một job:

```bash
node proof6/confirm.mjs --expect expect.json --log NHAT_KY_JOB --out xac-nhan.json
```

Hai thứ tự hủy trước và ghi trước, đứng ở `apps`:

```bash
cargo test --release --locked -p plate-studio --test order -- --show-output --test-threads 1
```

Các ca của vòng này trên một gói đã giải nén. Bốn `--plugin` là ba thư mục plugin và tệp `.mcpb`:

```bash
node proof6/prove.mjs --package GOI --package-sha256 SHA_CUA_ZIP --temp TAM --out RA --plugin CLAUDE --plugin ANTIGRAVITY --plugin OPENAI --plugin TIEN_ICH.mcpb --approved proof6/verdict/approved.json --playwright PLAYWRIGHT
```

Mã thoát: 0 đủ và đạt, 1 có hỏng, 3 còn ca chưa chạy. **3 không phải là đạt.**

## Quay lại

Ghim lại `de5f00f595e10316ffdb23b2a177d6b7601e3614` rồi dựng gói mới. Kho dữ liệu của hai bản giống nhau nên không phải chuyển gì. Lỗi hủy sớm khi đó trở lại. Kết quả của gói này không dùng cho gói kia.

## Rủi ro còn lại

- **Node 22.24.0 có lỗi V8 làm máy chủ Mạch Lab tự sập**, hiếm và không đoán trước. Đã gặp một lần trên Windows Server ở CI của bên CAD; client nhận lỗi ngay, không có số giả. Nguồn Lab từ `c8e550c1` tránh lỗi này; gói dựng từ nguồn trước đó phải coi là còn lỗi. Đo trước và sau: [`results/KET-QUA.md`](results/KET-QUA.md), mục 2.
- **Mất điện đúng lúc ghi.** Nội dung tệp được đẩy xuống đĩa trước khi có tên, nhưng thư mục thì không. Chưa chứng minh cái tên còn lại sau khi mất điện.
- **Hai phiên của cùng một client** tạo cùng dự án, cùng tên, cùng nội dung, mà câu trả lời của một bên bị mất: chỉ có một dự án và đúng nội dung, nhưng không nói được phiên nào đã ghi. Không có gì bị làm hai lần.
- **`cad3d-mcp` cũ đi với bàn làm việc mới**, hoặc ngược lại: chạy được, nhưng lỗi hủy sớm còn nguyên.
- **Trang phát lại** của bên Mạch Lab so bản ghi với chính nó. Bản ghi bị giả đồng bộ thì trang không tự biết.
- Mỗi kết quả chỉ nói về đúng một tệp có đúng mã băm đó. Tệp đã ký là tệp mới, phải chạy lại.

## Chưa chạy

| Việc | Trạng thái | Cần gì |
|---|---|---|
| Ứng dụng AI đang đăng nhập (Claude, Codex, Antigravity) | NOT_RUN | Người có tài khoản, trên máy của mình |
| Windows 11, bản Store, Cowork | NOT_RUN | Máy thật. Windows Server trên CI không thay được |
| Chữ ký | BLOCKED | Chưa có chứng thư |
| Chạy lại trên **cùng tệp** do bên Mạch Lab dựng (`B_RERAN_SAME_BYTES`) | NOT_RUN | Một đường chuyển riêng tư cho gói. Không đưa gói lên CI công khai để lấy mức này |
| Đo trên bo mạch thật | NOT_RUN | Bài firmware chạy trong bộ mô phỏng |
| N8 | HISTORICAL / NOT_RETESTED | Không có bản gốc. Kiểm tra khe hở và chuyển động không tự chứng minh đủ liên kết truyền lực |
| macOS cho phần kết nối | không thuộc phạm vi | |
