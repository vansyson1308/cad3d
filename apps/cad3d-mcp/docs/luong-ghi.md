# Ai ghi, ghi thế nào, và vì sao không ai ghi đè ai

Tài liệu này mô tả mã đang chạy trong `apps/plate-studio/src` và `apps/cad3d-mcp/src`.

## Một chủ duy nhất của thư mục dữ liệu

`Store::open` giữ khóa tệp `app.lock` suốt đời tiến trình. Tiến trình thứ hai không mở được cùng thư mục.
`cad3d-mcp` vì vậy có đúng hai đường:

- Chưa ai mở: nó tự mở thư mục và phục vụ bàn làm việc ngay trong tiến trình của nó. Đóng client MCP thì
  phần này dừng theo.
- Đã có người mở (Plate Studio hay một `cad3d-mcp` khác): nó đọc cổng trong `app.port`, khóa trong `app.key`
  rồi gọi qua loopback. Nó không bao giờ dừng tiến trình không phải của mình.

Hai tiến trình mở cùng lúc thì bên đến sau chờ bên kia mở xong, tối đa 10 giây. Khóa còn cho biết vẫn là lần chạy
đó: khóa đổi hay không còn thì `cad3d-mcp` tìm lại từ đầu, dù cổng cũ vẫn có ai trả lời. Đó có thể là một thư mục khác
hay một phiên bản khác.

Khi chủ biến mất, lần gọi sau thử lại hai đường trên. Lệnh ghi đang dở mà mất câu trả lời thì trả mã `unsure`:
gọi lại đúng lệnh đó là an toàn, vì các lệnh ghi nhận ra lần làm trước (bảng ở dưới).

```mermaid
flowchart LR
    Tab["Tab trình duyệt<br/>web/session.js"] -->|"/api/projects/…<br/>kiểm Host và Origin"| Door
    A["Claude Code"] -->|STDIO| MA["cad3d-mcp"]
    B["Codex"] -->|STDIO| MB["cad3d-mcp"]
    MA -->|"/api/client/…<br/>khóa của lần chạy"| Door
    MB -->|"/api/client/…<br/>khóa của lần chạy"| Door
    subgraph Owner["Tiến trình giữ app.lock"]
      Door["Door: 127.0.0.1"] --> App["App: định tuyến, soát đầu vào"]
      App --> Kernel["Hàng đợi kernel<br/>springrep"]
      App --> Store["Store: phiên bản, lịch sử"]
      Store --> Feed["Feed: ai vừa đổi gì"]
    end
    Store -->|"ghi tệp tạm rồi đổi tên"| Disk[("projects/ID.json")]
    Feed -.->|"/api/changes/MARK<br/>chờ tới khi có tin"| Tab
```

## Cửa vào

| | Trang web | Chương trình (`cad3d-mcp`) |
|---|---|---|
| Đường | `/api/…` | `/api/client/…` |
| Nhận ra bằng | `Host` đúng `127.0.0.1:cổng` hoặc `localhost:cổng`, `Origin` cùng nơi khi ghi | Như trang web, thêm `Authorization: Bearer` với khóa trong `app.key` |
| Tên trong danh sách thay đổi | `browser` | `mcp:` cộng tên client tự khai lúc `initialize` |

Khóa tạo mới mỗi lần chạy từ bộ sinh ngẫu nhiên của hệ điều hành, so theo thời gian không đổi, xóa khi tắt.
Không câu trả lời nào chứa khóa và nhật ký không in khóa.

## Một thay đổi của agent

```mermaid
sequenceDiagram
    participant AI as Agent
    participant M as cad3d-mcp
    participant W as Bàn làm việc
    participant T as Tab trình duyệt
    AI->>M: cad_open
    M->>W: GET projects/ID
    W-->>AI: version 4, contentHash, khóa
    AI->>M: cad_propose version 4, set, unlock
    W-->>AI: q-…, baseVersion 4, từng lỗ, đạt hay không
    Note over W: dự án chưa đổi gì; đề xuất nằm riêng trong proposals/
    AI->>M: cad_preview q-…
    W-->>AI: PNG và JSON cùng contentHash
    alt không ai sửa ở giữa
        AI->>M: cad_apply q-…, version 4
        W-->>AI: version 5, một bước hoàn tác
        W-->>T: tin: mcp:… vừa đổi, trang cập nhật
    else tab đã lưu trước
        T->>W: PUT draft, version 4 thành 5
        AI->>M: cad_apply q-…, version 4
        W-->>AI: 409 conflict, ai vừa sửa gì, chưa ghi gì
    end
```

Dự án LightDock đi đúng các bước này qua `docks/ID` thay cho `projects/ID`, trong thư mục riêng. Một đề xuất
của tấm không áp được vào LightDock và ngược lại. Trace ánh sáng nằm ngoài dự án: nhận vào chỉ thêm một tệp
trong `traces/`, đặt tên theo SHA-256, nên phát lại không làm đổi `version` hay `contentHash` của dự án nào.

Tệp dự án cũng có thể bị đổi từ bên ngoài khi bàn làm việc đang mở: một chương trình đồng bộ, hay ai đó chép bản
sao lưu đè lên. Bàn làm việc nhớ phiên bản cuối nó đã nói với mọi người và nội dung của phiên bản đó. Tệp mang số
phiên bản cũ mà nội dung khác thì được ghi nhận thành phiên bản kế tiếp, người sửa là `outside`; ai còn cầm phiên
bản trước nhận `conflict` như thường, và thay đổi bên ngoài không bị ghi đè.

Đề xuất chưa áp nằm trong `proposals/`, mỗi loại dự án một tệp, giữ 200 đề xuất mới nhất. Chương trình tắt hay
bị giết rồi mở lại thì đề xuất vẫn còn, và vẫn chỉ `cad_apply` mới áp nó. Lúc đọc lại, mục nào không khớp mã của
chính nó thì bị bỏ; tệp không đọc được thì được để riêng, không bị ghi đè. Áp vẫn cần đúng `version`, và bản
nháp phải đúng là bản đã dùng để lập đề xuất: chép một bản sao lưu về có thể ra cùng số phiên bản mà số liệu khác,
khi đó câu trả lời là `conflict`. Đĩa đầy thì đề xuất vẫn dùng được cho tới khi chương trình tắt, và `warnings` nói
điều đó.

## Vòng đời một dự án

```mermaid
stateDiagram-v2
    [*] --> Nhap: cad_create_plate, hoặc tạo trên trang
    Nhap --> DeXuat: cad_propose
    DeXuat --> Nhap: cad_apply đúng version, version tăng 1
    DeXuat --> [*]: không áp, dự án không đổi gì
    Nhap --> Nhap: sửa trên trang, cad_undo
    Nhap --> Moc: cad_save_revision với contentHash đã xem
    Moc --> Nhap: sửa tiếp, mốc giữ nguyên
    Moc --> Goi: cad_export_verified khi đạt mọi ngưỡng
    Moc --> Moc: chưa đạt thì blocked, không có tệp
    Goi --> [*]: ZIP, SHA-256, đọc lại STEP khớp
    Nhap: Bản nháp
    DeXuat: Đề xuất q-…
    Moc: Mốc R1, R2, … không đổi nữa
    Goi: Gói đã kiểm
```

## Phiên bản và mã

- `version` tăng một mỗi lần ghi xuống đĩa. Lệnh ghi nào cũng phải nêu số đã đọc; khác thì `409 conflict`, kèm
  số hiện tại và lần sửa cuối.
- `contentHash` là SHA-256 của số liệu viết theo thứ tự cố định (`plate-studio/spec@1`). Đề xuất, ảnh PNG, mốc
  và gói đều mang mã này, nên đối chiếu được là cùng một hình.
- Mã đề xuất tính từ mọi điều nó nói: dự án, phiên bản gốc, số liệu sẽ có, ghi chú và tên bước. Hỏi lại y như
  vậy thì ra cùng mã.
- Xuất một mốc không cần bản nháp đứng yên, vì mốc không đổi. Lần xuất vẫn được ghi vào dự án.

## Gọi lại không làm hai lần

| Lệnh | Nhận ra lần trước bằng | Trả về |
|---|---|---|
| `cad_create_plate` | tên và cùng số liệu ban đầu | dự án đã có, `already: true` |
| `cad_apply` | mã đề xuất ghi trong lịch sử | trạng thái hiện tại, `already: true` |
| `cad_save_revision` | một mốc cùng tên, cùng mã nội dung | mốc đó, `already: true` |
| `cad_export_verified` | lần xuất đã ghi của mốc | cùng tệp, cùng SHA-256 |

`cad_undo` là lệnh ghi duy nhất không thuộc bảng này: gọi lại là lùi thêm một bước, nên phải nêu `version`, và
gọi lại với số cũ thì bị từ chối.

## Trang đang mở

Trang giữ một kết nối chờ `GET /api/changes/MARK` khi đang hiện. Có tin về dự án đang mở:

- Trang không có gì chưa lưu: nhận bản mới, không tải lại trang, báo ai vừa làm gì.
- Bản nháp trên đĩa vẫn như lúc trang đọc (nơi khác chỉ lưu mốc, xuất hay đổi tên): trang đi tiếp, kể cả khi
  đang sửa dở.
- Cả hai cùng sửa: trang giữ nguyên việc đang làm, ngừng tự lưu và cho chọn **So sánh**, **Nhân bản**, **Đưa
  lên trên** hoặc **Mở bản mới nhất**. Ô đang gõ dở cũng tính là việc đang làm.

![So sánh bản ở trang với bản AI vừa lưu](../fixtures/anh/2-so-sanh.png)
