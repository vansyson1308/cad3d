# Mã phiên của bàn làm việc: hợp đồng gửi trước cho phía Studio

Tài liệu này nói trước tên trường, mẫu và cách so, để hai phía làm song song. Bản đầy đủ là `cad-contract.json`, schema 2.

## Vì sao

`workspace.id` (trên trang là **mã kho**) là 16 ký tự đầu của SHA-256 đường dẫn thư mục dữ liệu. Hai thư mục khác nhau mang cùng
đường dẫn thì cùng mã. Windows làm đúng như vậy khi cấp AppData riêng cho một ứng dụng của Microsoft Store. Cổng trong
`workbench.url` thì được dùng lại sau khi bàn làm việc trước đóng. Vì vậy mã kho, thư mục hay cổng, riêng từng thứ, không kết luận
được là cùng kho.

## Trường mới

| Ở đâu | Trường | Bản R11 `80f0cbc4` | Bản mới |
|---|---|---|---|
| `cad_capabilities`, `structuredContent` | `workbench.run` | không có | chuỗi 16 ký tự `0-9a-f`, hoặc `null` khi chưa ai mở kho |
| `GET {workbench.url}api/meta` | `run` | có, 12 ký tự `0-9a-f` | có, 16 ký tự `0-9a-f` |
| Trang Plate Studio, bấm tên dự án | “Mã phiên” | không có | cùng giá trị |

Tên thống nhất là `run`. Coi giá trị là một chuỗi, chỉ so bằng nhau; đừng dựa vào độ dài.

- **Nguồn.** Tiến trình giữ kho đọc 64 bit ngẫu nhiên của hệ điều hành một lần, sau khi khóa được `app.lock`. Không tính từ PID, giờ,
  đường dẫn, cổng hay khóa. (Ở R11 nó là băm của giờ và PID, vẫn so được.)
- **Vòng đời.** Giữ nguyên tới khi tiến trình đó kết thúc. Mở lại, hay tiến trình khác tiếp quản kho, là mã khác. Mọi client nối vào
  cùng một bàn làm việc nhận cùng một mã: `cad3d-mcp` không tự sinh, nó hỏi bàn làm việc ngay trong lần gọi đó và chỉ trả mã
  cùng với địa chỉ của đúng tiến trình đã trả lời.
- **Không nằm ở đâu khác.** Không ghi vào dự án, không ghi vào thư mục dữ liệu. Tệp `app.run-*` trong kho là chuyện khác, đừng đọc.
- **Không cấp quyền.** Ai trên máy cũng hỏi được. Nó không thay khóa `app.key`, không mở được gì. Đừng đọc hay so `app.key`.
- `workspace.id`, `api` 7, các hợp đồng vòng 7 tới 11 giữ nguyên. Schema của `cad_capabilities` không đóng, bộ đọc cũ bỏ qua trường lạ.

## Mẫu

```json
{
  "workbench": {
    "open": true,
    "url": "http://127.0.0.1:7413/",
    "run": "ab470c20fe87e5a5",
    "servedByThisProcess": false
  },
  "workspace": { "id": "293b50e4515fb93a", "folder": "D:\\Kho thử\\cad" }
}
```

`GET http://127.0.0.1:7413/api/meta` cùng lúc đó:

```json
{ "program": "plate-studio", "api": 7, "place": "293b50e4515fb93a", "run": "ab470c20fe87e5a5" }
```

## So thế nào

Đọc Studio, đọc client, rồi đọc lại Studio, cả ba lúc hai bên đang mở. Không dùng giá trị đã lưu. Studio đọc mã phiên từ đúng địa chỉ
mà nó đang phục vụ; không gửi yêu cầu tới địa chỉ khác `127.0.0.1` chỉ vì một câu trả lời nêu ra.

| Thấy | Kết quả |
|---|---|
| Hai mã phiên bằng nhau, hai địa chỉ gốc cùng cổng, hai mã kho đúng như mong đợi | `SAME` |
| Hai mã phiên khác nhau, và lần đọc Studio thứ hai vẫn như lần đầu | `MISMATCH`: hai kho, không mở thêm kho nào |
| Thiếu `run` ở một bên, một bên chưa mở kho, Studio vừa mở lại giữa hai lần đọc, địa chỉ không phải của bàn làm việc, hay các bằng chứng trái nhau | `UNKNOWN`: “Chưa xác minh”, đề nghị thử bằng một bản nháp |

- Địa chỉ gốc là `http://127.0.0.1:CỔNG`. Đường dẫn, tham số và phần sau `#` bị bỏ trước khi so. `localhost` được coi là
  `127.0.0.1`, vì bàn làm việc nhận cả hai tên. `[::1]` là `UNKNOWN`: bàn làm việc chỉ nghe IPv4. Tên khác, `https`, hay có tên
  người dùng trong địa chỉ cũng là `UNKNOWN`, và không bao giờ được gọi tới.
- Hai phía cùng mở mà địa chỉ gốc khác cổng, với bản R11 không có `run`, là hai tiến trình đang giữ hai khóa: `MISMATCH`. Cùng cổng và
  cùng mã kho mà thiếu `run` vẫn là `UNKNOWN`.
- Sau khi bàn làm việc mở lại, bằng chứng cũ hết hiệu lực: đọc lại mã phiên, rồi mở lại dự án và so mã dự án, phiên bản, `contentHash`.

## Chạy

Lệnh không đổi so với R11. Dòng vào và ra là MCP, mỗi dòng một thông điệp JSON; không cần biến môi trường, chạy từ thư mục nào cũng được.

```json
{ "command": "<gói>\\app\\cad3d\\cad3d-mcp.exe", "args": ["--data-dir", "<kho>\\cad", "--exports-dir", "<kho>\\cad\\exports"] }
```

Thêm `--read-only` để chỉ xem, `--port N` để chọn cổng, `--time-limit GIÂY` để đặt hạn mỗi lời gọi.
