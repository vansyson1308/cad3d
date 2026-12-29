# Từ bản vẽ tới hồ sơ, từng lời gọi

Trang này đi trọn một tấm: đọc số trên bản vẽ, dựng, đổi chiều dày, xuất. Mỗi khối dưới đây là tham số thật của
một công cụ và được [một bài test](../tests/examples.rs) gọi đúng theo thứ tự này. `PROJECT`, `VERSION`,
`CONTENT_HASH`, `PROPOSAL` là giá trị lấy từ câu trả lời ngay trước đó.

## Quy ước

| Điều | Là |
|---|---|
| Đơn vị | mm. Góc bằng độ |
| Gốc | Tâm tấm, ở mặt dưới |
| Trục | X sang phải, Y lên trên như trên bản vẽ, Z theo chiều dày từ 0 tới `plate.thickness` |
| `pitchX`, `pitchY` | Bước **toàn phần** giữa hai tâm lỗ, không phải nửa bước |
| `centerX`, `centerY` | Tâm cụm lỗ, đo từ tâm tấm, có dấu. Hai tâm trùng nhau thì là 0 |
| `diameter` | Đường kính, không phải bán kính |
| `rotation` | 0, 90, 180 hoặc 270, ngược chiều kim đồng hồ, quay quanh tâm của chính cụm đó |
| `A.NE`, `B.SW`… | Tên góc của cụm **trước khi quay**, nên mã lỗ luôn theo đúng một con bulông |
| `version` | Số lần dự án này được ghi, bởi bất kỳ ai. Mỗi lần sửa cần số mới nhất |
| `contentHash` | Mã của các con số: số giống nhau thì mã giống nhau |
| `R1`, `R2` | Mốc đã lưu, không đổi được nữa |

Bốn việc khác nhau, chỉ hai việc giữa làm đổi dự án:

| Việc | Công cụ | Sau đó |
|---|---|---|
| Xem trước | `cad_propose`, rồi `cad_preview`, `cad_evaluate`, `cad_compare` | Chưa ghi gì (`stored: false`) |
| Áp dụng | `cad_apply` | Bản nháp đổi, hoàn tác được |
| Duyệt | Không có công cụ. Người dùng tự bấm ở trang `approval.page` | Bản nháp mang ghi nhận duyệt của đúng các số đó |
| Lưu mốc | `cad_save_revision` | Có thêm R1, R2…, mỗi mốc giữ lần duyệt của riêng nó |
| Xuất | `cad_export_verified` | Một tệp ZIP mới trong thư mục hồ sơ, không ghi đè tệp cũ |

Chương trình **không đọc ảnh**. Người hoặc model đọc số ghi trên bản vẽ, không đo điểm ảnh, không đoán số còn
thiếu. Chương trình nhớ từng số đến từ đâu (`fieldOrigins`) và chỉ lưu mốc khi người dùng đã duyệt trong Plate
Studio.

## 1. Đang ở kho nào

```json cad_capabilities
{}
```

`workbench.url` là địa chỉ để người dùng mở trang, `workspace.folder` là thư mục dữ liệu. Hai client, hay client và trang,
đang làm trên cùng các dự án khi cả hai đang mở và cho cùng `workbench.run`, trên trang gọi là **mã phiên**. Mã đó đổi mỗi lần bàn
làm việc mở lại. `workspace.id`, tức **mã kho**, tính từ đường dẫn thư mục: khác nhau là khác đường dẫn, còn giống nhau thì chưa chắc
cùng kho. Hai mã này không phải khóa và không mở được gì.

## 2. Dựng tấm

Bản vẽ ghi tấm 96 × 72, dày 5. Cụm A bốn lỗ Ø5 bước 76 × 52, tâm trùng tâm tấm. Cụm B bốn lỗ Ø3 bước 30 × 22, tâm
lệch trái 6 và lên 4. Hai khoảng cách tối thiểu không có trên bản vẽ nên phải hỏi; ở đây người dùng nói 2 mm.

```json cad_create_plate
{
  "name": "Tấm ví dụ",
  "set": {
    "plate.width": 96, "plate.height": 72, "plate.thickness": 5,
    "a.pitchX": 76, "a.pitchY": 52, "a.diameter": 5, "a.centerX": 0, "a.centerY": 0, "a.rotation": 0,
    "b.pitchX": 30, "b.pitchY": 22, "b.diameter": 3, "b.centerX": -6, "b.centerY": 4, "b.rotation": 0,
    "rules.minHoleGap": 2, "rules.minEdgeGap": 2, "rules.source": "Người dùng nói qua chat", "rules.sample": false
  }
}
```

`startingValues` liệt kê những số **chưa được cho**, đang lấy tạm của tấm khởi đầu. Bản vẽ ghi số nào thì gửi số
đó, kể cả khi nó là 0 hay trùng số khởi đầu: gửi thì `fieldOrigins` ghi `provided`, bỏ ra thì ghi `defaulted` và
trang duyệt bắt người dùng xác nhận từng giá trị. `provided` chỉ nói là có người gửi, không nói đã đọc đúng ảnh. `page` là địa chỉ của đúng dự án này. `project` là mã để người sau mở lại: đổi tên dự
án thì mã vẫn vậy.

## 3. Nhìn và đo

```json cad_preview
{ "project": "PROJECT", "views": ["top", "iso"] }
```

```json cad_evaluate
{ "project": "PROJECT", "measure": true }
```

`measure` dựng khối, đo từng trục và đường kính, ghi STEP rồi đọc lại (`measured.stepReadBack`). So **từng lỗ** với
bản vẽ: đặt lỗ sai chỗ thì thể tích vẫn y nguyên.

## 4. Người dùng duyệt, lưu R1 và xuất

Chưa duyệt thì không lưu được, và không có gì được ghi:

```json cad_save_revision approval_required
{ "project": "PROJECT", "version": VERSION, "contentHash": "CONTENT_HASH", "name": "Theo bản vẽ" }
```

Đưa người dùng địa chỉ `approval.page` (lỗi trên cũng có, ở `page`) kèm bảng số, rồi **dừng lại chờ**. Trên trang đó
họ chọn ảnh bản vẽ hoặc nói rõ là nhập tay, so 13 số, xác nhận từng số chưa ai cho, rồi bấm duyệt. Trợ lý AI không
duyệt thay, không mở hay điều khiển trang đó. Câu “đồng ý” trong khung chat không phải lần duyệt này. Người dùng nói
xong thì đọc lại, `approval.state` phải là `approved`:

```json cad_open
{ "project": "PROJECT" }
```

```json cad_save_revision
{ "project": "PROJECT", "version": VERSION, "contentHash": "CONTENT_HASH", "name": "Theo bản vẽ" }
```

```json cad_export_verified
{ "project": "PROJECT", "revision": "R1", "contentHash": "CONTENT_HASH" }
```

`artifact.file` là đường dẫn trên máy này, `artifact.sha256` là mã của tệp.

## 5. Phiên khác, người khác, chỉ đổi chiều dày

```json cad_list_projects
{}
```

```json cad_open
{ "project": "PROJECT" }
```

Chiều dày luôn khóa. Gọi mà không có `unlock` thì bị từ chối với mã `locked`:

```json cad_propose locked
{ "project": "PROJECT", "version": VERSION, "set": { "plate.thickness": 7 }, "label": "Dày 7 mm" }
```

Người dùng đã yêu cầu đúng thay đổi này, nên nêu tên phần được phép:

```json cad_propose
{ "project": "PROJECT", "version": VERSION, "set": { "plate.thickness": 7 }, "unlock": ["thickness"], "label": "Dày 7 mm" }
```

So với R1 **trước khi áp**. `unchangedHoles` phải đủ tám lỗ:

```json cad_compare
{ "project": "PROJECT", "from": "R1", "proposal": "PROPOSAL" }
```

Người dùng đồng ý thì mới áp:

```json cad_apply
{ "project": "PROJECT", "proposal": "PROPOSAL", "version": VERSION }
```

Lần duyệt của R1 là của R1. Số đã đổi nên phải duyệt lại:

```json cad_save_revision stale_approval
{ "project": "PROJECT", "version": VERSION, "contentHash": "CONTENT_HASH", "name": "Dày 7" }
```

Người dùng duyệt xong ở `approval.page` thì đọc lại, lưu và xuất:

```json cad_open
{ "project": "PROJECT" }
```

```json cad_save_revision
{ "project": "PROJECT", "version": VERSION, "contentHash": "CONTENT_HASH", "name": "Dày 7" }
```

```json cad_export_verified
{ "project": "PROJECT", "revision": "R2", "contentHash": "CONTENT_HASH" }
```

R1 và gói của R1 không đổi một byte.

## 6. Khi bị từ chối

Mọi lỗi có `code`, `message` và `recovery`. Không lỗi nào dưới đây ghi gì, trừ hai lỗi nói rõ trong bảng: `unsure`
và `exportsFolder`.

Dời cụm B cho lỗ chồng lên cụm A. Đề xuất vẫn trả lời, `status` là `noShape`, và `findings` gọi tên đúng cặp lỗ:

```json cad_propose
{ "project": "PROJECT", "version": VERSION, "set": { "b.centerX": 22, "b.centerY": 14 }, "unlock": ["b_pattern"], "label": "Dời B" }
```

Đo một hình như vậy thì không có khối nào để đo:

```json cad_evaluate noShape
{ "project": "PROJECT", "proposal": "PROPOSAL", "measure": true }
```

Hai client cùng sửa từ một phiên bản: người ghi sau nhận `conflict`, đọc lại bằng `cad_open` rồi đề xuất lại:

```json cad_propose conflict
{ "project": "PROJECT", "version": 1, "set": { "b.diameter": 3.2 }, "unlock": ["b_pattern"] }
```

Sai tên tham số:

```json cad_open badArguments
{ "id": "PROJECT" }
```

Sai tên số liệu. `message` liệt kê mọi tên dùng được:

```json cad_propose refused
{ "project": "PROJECT", "version": VERSION, "set": { "plate.depth": 7 } }
```

| `code` | Làm gì |
|---|---|
| `badArguments` | Gọi lại đúng tên và kiểu trong lược đồ của công cụ |
| `refused`, `badFigures` | Sửa số hoặc tên số mà `message` nêu; `cad_capabilities` có miền số |
| `approval_required`, `stale_approval` | Đưa người dùng địa chỉ ở `page`, chờ họ duyệt trong Plate Studio, rồi `cad_open` và gọi lại |
| `locked` | Hỏi người dùng. Được phép thì thêm phần đó vào `unlock` |
| `conflict` | `cad_open`, xem người kia đổi gì, rồi `cad_propose` lại |
| `changed_outside` | Một chương trình khác đổi tệp dự án đúng lúc đang ghi. Báo người dùng, `cad_open`, rồi làm lại từ phiên bản mới nếu vẫn cần. Đừng gọi lại y nguyên |
| `proposalGone` | Không còn đề xuất này: kho chỉ giữ 200 đề xuất mới nhất, kể cả qua lần khởi động lại. `cad_open`, rồi `cad_propose` lại |
| `noShape`, `blocked` | Sửa các `findings`, lưu mốc mới rồi xuất mốc đó |
| `unsure` | Đường truyền đứt sau khi gửi: có thể đã ghi, có thể chưa. Gọi lại y nguyên là an toàn |
| `exportsFolder` | Dự án đã ghi nhận lần xuất, còn tệp chưa ghi được. Báo người dùng xem thư mục hồ sơ, rồi gọi lại |
| `disk`, `diskFull` | Báo người dùng xem chỗ trống và quyền ghi, rồi gọi lại |
| `notRunning` | Máy chủ chỉ đọc mà chưa ai mở bàn làm việc: mở bằng `startCommand` |
