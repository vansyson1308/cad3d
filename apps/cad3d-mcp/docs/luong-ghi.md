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
gọi lại đúng lệnh đó là an toàn, vì các lệnh ghi nhận ra lần làm trước (bảng ở dưới). `cad3d-mcp` không tự gửi lại lệnh ghi
nào đã tới nơi. Chủ mới giữ đúng `version` như chủ cũ, nên lệnh lập trên phiên bản cũ nhận `conflict`.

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

## Tệp ghi dở

Mỗi tệp được ghi vào một tên tạm rồi đổi tên, nên tệp dự án luôn là một bản trọn. Chương trình bị giết giữa chừng để lại
tệp tạm. Chủ kế tiếp của thư mục dọn nó, và chỉ khi chứng minh được đủ các điều sau:

- Nó đang giữ `app.lock`.
- Mỗi lần chạy có một mã ngẫu nhiên và giữ khóa tệp `app.run-MÃ` suốt đời. Lấy được khóa của tệp đó nghĩa là hệ điều hành đã
  đóng lần chạy ấy. Không dựa vào số tiến trình hay đồng hồ.
- Tên tệp tạm đúng từng chữ với tên mà mã này đặt trong thư mục ấy: `TÊN.tmp-MÃ-SỐ`, với `MÃ` là của lần chạy đã chấm dứt.
- Nó là tệp thường, không phải liên kết, nằm ngay trong kho hay trong thư mục con chương trình tạo ra, và thư mục đó cũng không phải liên kết.

Thiếu một điều thì để nguyên: tệp của người dùng có tên na ná, tệp tạm của bản cũ không ghi mã, tệp đang bị chương trình khác
giữ. `cad3d-mcp --read-only` không mở thư mục nên không xóa gì.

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
bản trước nhận `conflict` như thường. Còn khi tệp bị đổi đúng lúc đang ghi thì xem mục dưới.

### Tệp bị đổi đúng lúc đang ghi

`app.lock` chỉ chặn chương trình có xin khóa. Chương trình đồng bộ hay người chép bản sao lưu thì không xin, nên có thể thay tệp sau
khi bàn làm việc đã đọc và trước khi nó ghi. Mọi lệnh ghi, không riêng `cad_undo`, đi qua một chỗ (`Part::write` trong `shelf.rs`):

1. Nhớ nguyên các byte vừa đọc.
2. Ghi trọn bản mới vào tệp tạm, đẩy xuống đĩa.
3. Đọc lại tệp đích, so từng byte với bước 1. Khác, mất, hay không đọc được thì **không ghi**: trả `409 changed_outside`, tệp của chương
   trình kia còn nguyên, tệp tạm của mình bị xóa.
4. Giống thì đổi tên tệp tạm thành tệp đích, rồi nhìn lại tệp vừa bị thay qua một liên kết cứng tạm. Có ai vừa viết tiếp vào nó thì đặt nó về chỗ cũ
   và cũng trả `changed_outside`.

Tệp chưa có lúc đọc (dự án mới, trace, ảnh, tệp đề xuất đầu tiên) thì đặt tên bằng liên kết cứng, cách này không bao giờ đè lên tệp đã có.

| `file` trong câu trả lời | Nghĩa là |
|---|---|
| `changed` | Tệp đã là bản khác. Chưa ghi gì |
| `missing` | Tệp đã bị xóa hay dời đi. Chưa ghi gì, và không tự tạo lại |
| `unreadable` | Không đọc lại được nên không biết. Chưa ghi gì |
| `aside` | Bản của chương trình kia không về lại chỗ cũ được. Nó nằm ở tệp ghi trong trường `aside`, tên `MÃ-DỰ-ÁN.outside-….json`, cùng thư mục |

Cách đi tiếp luôn là đọc lại rồi làm lại nếu vẫn cần. Chương trình không tự làm lại: lần đọc sau nạp tệp đang có trên đĩa thành phiên bản kế tiếp, nên số
phiên bản cũ cũng không dùng được nữa. Bản mới bị từ chối thì không được giữ, vì chưa ai được báo là đã lưu, và người gọi còn nguyên thứ để gửi lại: trang giữ số đang gõ,
đề xuất vẫn trong `proposals/`, bước hoàn tác vẫn trong dự án. Tệp `outside-…` chỉ có ở trường hợp cuối bảng. Tên của nó là mã nội dung nên một nội dung chỉ có một
tệp; bước dọn tệp tạm không đụng tới, muốn bỏ thì người dùng tự xóa.

Xuất gói thì khác một điểm: gói làm từ một mốc không đổi nên vẫn được giao, còn `recordedInProject` là `false`.

**Giới hạn.** Đây không phải khóa. Tệp được đặt vào giữa lần đọc lại ở bước 3 và lệnh đổi tên ngay sau đó thì vẫn bị thay mà không ai biết; hai lệnh đó liền nhau, nhưng
không có gì của thư viện chuẩn gộp chúng làm một. Chương trình mở tệp cũ từ trước rồi mới viết tiếp sau bước 4 cũng vậy, trên Linux và macOS. Đĩa không có liên kết cứng thì
không có lần nhìn lại ở bước 4, và tệp mới chỉ được kiểm là chưa có rồi mới đổi tên. Muốn chép bản sao lưu về cho chắc thì tắt bàn làm việc và các client trước.

### Rút lại một lời gọi

Client hủy (`notifications/cancelled`) hay lời gọi hết giờ (`--time-limit`) thì `cad3d-mcp` báo bàn làm việc rút lời gọi đó lại, trên
một kết nối khác. Hai kết nối có thể tới theo thứ tự bất kỳ, nên có hai quy tắc:

1. **Bàn làm việc biết lời gọi trước khi nhận nội dung.** `cad3d-mcp` gửi phần đầu của yêu cầu với `Expect: 100-continue`. Bàn làm việc
   ghi nhận lời gọi rồi mới trả `100`. Lúc đó `cad3d-mcp` hỏi lần nữa lời gọi còn cần không; không cần thì đóng kết nối, nội dung không
   bao giờ được gửi. Vì vậy lệnh rút tới sớm tới đâu cũng không lạc.
2. **Việc ghi chỉ được chốt một lần**, khi tệp mới đã nằm trọn cạnh tệp cũ và sắp nhận tên. Lệnh rút tới trước lúc đó: không gì được
   ghi, tệp tạm bị xóa. Tới sau: thay đổi ở lại, và không ai được báo là chưa ghi. Hỏi trước khi bắt đầu, trước và sau khi xếp hàng ở kernel, rồi
   lần cuối ở chỗ chốt.

| Bàn làm việc trả lời lệnh rút | Nghĩa là |
|---|---|
| `canceled: true`, `state: "stopped"` | Lời gọi đó không ghi gì, bây giờ hay về sau. Rút lần nữa vẫn trả như vậy |
| `canceled: false`, `state: "committed"` | Đã tới lúc ghi. Câu trả lời của chính lời gọi nói kết quả |
| `canceled: false`, `state: "unknown"` | Không có lời gọi nào tên đó đang chạy: đã xong, chưa từng tới, hay là của client khác |

Mã không ai dùng thì không được nhớ lại, nên không chồng chất và không chặn nhầm lời gọi về sau. Lời gọi được quên cùng lúc với kết nối của nó,
kể cả khi client biến mất giữa chừng. Tên lời gọi gồm tên client và một mã riêng cho từng lần gọi của từng tiến trình `cad3d-mcp`: hai
phiên dùng cùng số JSON-RPC không rút nhầm của nhau.

Theo giao thức MCP, lời gọi đã hủy không có câu trả lời, dù đã ghi hay chưa. Sau khi hủy một lệnh ghi, gọi `cad_list_projects` hay `cad_open`
để biết chắc. Nhật ký của `cad3d-mcp`, ở stderr, có một dòng khi lời gọi bị hủy sau lúc đã ghi hay đã xong; đó là để dò lỗi, không thay cho việc xem lại.
Lời gọi **hết giờ** thì có câu trả lời: `timeout` là không ghi gì, còn đã ghi thì trả đúng kết quả, hoặc `unsure` khi kết quả không về kịp.

Rút lời gọi không dừng những thứ sau: lượt quét `cad_motion_scan` đã chạy nền (có `cancel` riêng), và phần đọc của một lời gọi chỉ đọc
mà lệnh rút tới trước nó. Client tắt đột ngột không phải là hủy: bản nháp hoặc có trọn vẹn, hoặc không có.

### Đề xuất chưa áp

Đề xuất chưa áp nằm trong `proposals/`, mỗi loại dự án một tệp, giữ 200 đề xuất mới nhất. Chương trình tắt hay
bị giết rồi mở lại thì đề xuất vẫn còn, và vẫn chỉ `cad_apply` mới áp nó. Lúc đọc lại, mục nào không khớp mã của
chính nó thì bị bỏ; tệp không đọc được thì được để riêng, không bị ghi đè. Tệp đó bị thay khi bàn làm việc đang mở thì các đề xuất
đọc được trong nó được nhận thêm vào trước lần ghi kế tiếp. Áp vẫn cần đúng `version`, và bản
nháp phải đúng là bản đã dùng để lập đề xuất: chép một bản sao lưu về có thể ra cùng số phiên bản mà số liệu khác,
khi đó câu trả lời là `conflict`. Đĩa đầy thì đề xuất vẫn dùng được cho tới khi chương trình tắt, và `warnings` nói
điều đó.

## Lời duyệt của người

Bản nháp của một tấm chỉ thành mốc, và mốc của nó chỉ được đóng gói, khi có người đã đối chiếu 13 số với nguồn và bấm duyệt
trên trang `approve.html` của bàn làm việc. LightDock và chữ số không có bước này.

```mermaid
sequenceDiagram
    participant AI as Agent, hoặc trang
    participant W as Bàn làm việc
    participant P as Trang duyệt
    participant N as Người
    AI->>W: lưu mốc
    W-->>AI: 403 approval_required, địa chỉ trang duyệt, chưa ghi gì
    N->>P: mở trang của đúng dự án
    P->>W: đọc số, nguồn, ảnh
    W-->>P: phiên của trình duyệt này, và một vé cho đúng version, số liệu và nguồn đang hiện
    N->>P: đối chiếu, xác nhận từng số tự điền, bấm duyệt
    P->>W: vé, trong phiên của trang, cùng Origin
    Note over W: dưới khóa ghi: vé còn đúng thì ghi lời duyệt,<br/>có gì vừa đổi thì từ chối và trang đọc lại
    AI->>W: lưu mốc
    Note over W: cùng khóa ghi: kiểm lại lời duyệt, rồi mốc nhận bản riêng của nó
    W-->>AI: R1
```

- Lời duyệt gắn với kho, dự án, mã nội dung, phiên bản thiết kế và nguồn. Sửa số rồi sửa về như cũ, đổi ảnh, hay chép kho
  sang chỗ khác đều làm nó thôi hiệu lực: `stale_approval`. Đổi tên, lưu mốc và xuất thì không.
- Mốc giữ lời duyệt riêng của nó. Bản nháp đi tiếp thì R1 vẫn là R1 đã duyệt, và lời duyệt của R1 không dùng được cho R2.
- Mốc lưu từ trước vòng 7, từ bản nhân hay từ tệp nhập vào thì không có lời duyệt: `legacy`. Muốn đóng gói thì người duyệt chính mốc đó.
- Không công cụ MCP nào duyệt được và không câu trả lời nào mang vé hay phiên của trang. Lời duyệt trong tệp dự án có dấu tính bằng
  `approval.key`, nên bản ghi bị sửa tay hay chép từ dự án khác không được tính.
- Giới hạn: chương trình chạy lệnh hay điều khiển trình duyệt với quyền của người dùng thì làm được mọi việc người dùng làm, kể cả
  bấm nút này. Chương trình của tài khoản khác đang chạy trên cùng máy cũng gửi được điều trang gửi, vì bàn làm việc nghe ở
  `127.0.0.1` và trình duyệt không có gì để phân biệt, dù nó không đọc được `app.key` hay `approval.key`. Trên máy dùng chung với
  người không được duyệt, hãy tắt bàn làm việc khi rời máy.
- Trang hiện số tới chữ số cuối. Ảnh không mở được thì nút duyệt khóa lại, vì không có gì để đối chiếu.

## Vòng đời một dự án

```mermaid
stateDiagram-v2
    [*] --> Nhap: cad_create_plate, hoặc tạo trên trang
    Nhap --> DeXuat: cad_propose
    DeXuat --> Nhap: cad_apply đúng version, version tăng 1
    DeXuat --> [*]: không áp, dự án không đổi gì
    Nhap --> Nhap: sửa trên trang, cad_undo
    Nhap --> Moc: cad_save_revision với contentHash đã xem, tấm thì phải được người duyệt
    Moc --> Nhap: sửa tiếp, mốc giữ nguyên
    Moc --> Goi: cad_export_verified khi đạt mọi ngưỡng, tấm thì mốc phải có lời duyệt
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
gọi lại với số cũ thì bị từ chối. Trước khi lùi, `cad3d-mcp` đọc lại dự án: nếu `version` vẫn thế mà `contentHash` khác bản nó đã
báo cho agent thì trả `conflict`, chưa ghi gì.

## Còn mở

Ba chỗ mà bản `434e8225` chưa giữ đúng điều nói ở trên. Tìm thấy khi đọc lại trước lúc tích hợp; sửa thì phải dựng và kiểm lại chương trình, nên
ghi ở đây thay vì sửa ngay.

- **Xuất hồ sơ mà hết giờ hoặc bị hủy ở đoạn cuối.** Bàn làm việc ghi lần xuất vào dự án trước, `cad3d-mcp` ghi tệp ZIP sau. Bị ngắt ở giữa thì ZIP
  được gỡ đi nhưng dự án vẫn tăng một phiên bản và vẫn liệt kê hồ sơ đó, còn câu trả lời là `timeout`. Bản vẽ không đổi. Gọi lại đúng lệnh xuất đó thì có tệp.
  Thư mục hồ sơ không ghi được cũng để lại một dòng như vậy.
- **Tắt ngang đúng lúc đang ghi ZIP.** Tệp hồ sơ được ghi thẳng dưới tên thật, nên mất điện hay bị giết ở giữa thì để lại một ZIP cụt. `verify` từ chối nó.
  Lần xuất sau ra tệp tên có thêm `-2`.
- **Lệnh rút trùng lúc một nơi khác xuất cùng hồ sơ.** Hai nơi xuất ra cùng byte thì dùng chung một tệp; bên bị rút có thể gỡ tệp mà bên kia vừa được báo.
  Chỉ thử ra được khi gọi riêng hàm đó, chưa thấy trong chương trình đang chạy.

Mất điện ngay sau khi đổi tên tệp thì tên mới có còn hay không: chưa chứng minh. Nội dung được đẩy xuống đĩa, thư mục thì không.

## Trang đang mở

Trang giữ một kết nối chờ `GET /api/changes/MARK` khi đang hiện. Có tin về dự án đang mở:

- Trang không có gì chưa lưu: nhận bản mới, không tải lại trang, báo ai vừa làm gì.
- Bản nháp trên đĩa vẫn như lúc trang đọc (nơi khác chỉ lưu mốc, xuất hay đổi tên): trang đi tiếp, kể cả khi
  đang sửa dở.
- Cả hai cùng sửa: trang giữ nguyên việc đang làm, ngừng tự lưu và cho chọn **So sánh**, **Nhân bản**, **Đưa
  lên trên** hoặc **Mở bản mới nhất**. Ô đang gõ dở cũng tính là việc đang làm.

![So sánh bản ở trang với bản AI vừa lưu](../fixtures/anh/2-so-sanh.png)

Mỗi lần chạy của bàn làm việc có một mã, `run` trong `GET /api/meta`. Trang gửi mã đó kèm mọi lệnh ghi, trong `X-Run`. Bàn làm
việc đã được mở lại thì từ chối lệnh mang mã cũ với `409 restarted`, chưa ghi gì, và trang đọc lại dự án trước. Lệnh không có
`X-Run` được xử lý như trước nay. Mất liên lạc thì trang khóa các nút ghi cho tới khi đọc lại xong; kho ở địa chỉ đó là kho khác
thì vẫn khóa. Câu trả lời của một lệnh ghi bị mất thì trang không gửi lại, mà đọc lại rồi nói lệnh đó đã vào máy hay chưa.
