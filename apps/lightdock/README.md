# LightDock

Vỏ đèn báo để bàn, dựng thành **khối thật** bằng springrep, và phần phát lại trạng thái LED từ một lần mô
phỏng firmware. Đây là thư viện; mở nó bằng trang **LightDock** của [Plate Studio](../plate-studio/README.md)
hoặc cho agent dùng qua [`cad3d-mcp`](../cad3d-mcp/README.md).

![Lỗ đầu cắm hẹp quá, đế và đầu cắm cùng chiếm 57,6 mm³](../cad3d-mcp/fixtures/anh/4-lightdock-vuong.png)

## Không nói gì

Kích thước bo mạch, đầu cắm, LED và cảm biến có sẵn là **số minh họa**, không lấy từ bản vẽ hay phép đo nào.
Tên bo trong tệp trace không cho biết kích thước lắp đặt. Khi nào bạn đo linh kiện thật thì đánh dấu "Đã đo
trên linh kiện thật"; agent không đánh dấu thay được. Agent được phép đổi kích thước một linh kiện thì linh kiện
đó trở lại là số minh họa. Cách đo và ô nào ghi số nào: [`docs/do-linh-kien.md`](docs/do-linh-kien.md).

"Không thấy chỗ vướng" chỉ nói các khối danh nghĩa không giao nhau và đạt khoảng cách đã nhập. LightDock
không kết luận in được, lắp vừa, đủ bền hay an toàn điện. Danh sách đầy đủ nằm ở `notChecked` trong mọi kết quả.

## Hình và quy ước

Đơn vị mm. Gốc ở tâm mặt dưới của đế; x sang phải, y ra sau, z lên trên. Không chi tiết nào bị xoay: điểm
trong cụm = điểm của chi tiết + `origin`.

| ID | Là gì | Vào STEP riêng |
|---|---|---|
| `base` | Đế: vỏ, bốn trụ đỡ, lỗ đầu cắm ở thành phải | có |
| `lid` | Nắp: tấm, gờ lọt lòng, cửa sổ LED, lỗ cảm biến | có |
| `board` | Khoảng bo mạch chiếm, một khối hộp | chỉ trong cụm |
| `plug` | Khoảng đầu cắm chiếm khi đã cắm | chỉ trong cụm |
| `status_led` | LED, gắn với chân **PB5** | chỉ trong cụm |
| `light_sensor` | Cảm biến, gắn với **ADC0** | chỉ trong cụm |

## Kiểm những gì

- **Giao nhau**: mọi cặp trong sáu khối. Kernel lấy phần chung của hai khối rồi đo thể tích của nó. Hai khối chỉ
  chạm mặt không bị tính là vướng.
- **Chỗ tựa**: bo mạch phải chạm trụ đỡ; đầu cắm, LED và cảm biến phải chạm bo mạch. Khối nào lơ lửng thì bị
  chặn. LED hay cảm biến nhô khỏi mép bo mạch thì chỉ được nhắc.
- **Khe hở**: gờ nắp tới thành, bo mạch tới thành, đầu cắm tới mép lỗ, và mọi cặp không chạm nhau. Đo trên khối.
- **Đường tháo thẳng**: nhấc nắp lên, rút đầu cắm sang phải, nhấc bo mạch lên. Kernel đẩy khối thẳng theo hướng
  đó và tìm chỗ chạm đầu tiên, trên lưới tia 0,1 mm: vật mỏng hơn 0,1 mm có thể lọt giữa hai tia (`cellMm`).
- **STEP**: đọc lại từng tệp, không sửa. Đế và nắp phải có đúng một khối khớp số liệu; tệp cả cụm phải có đủ sáu
  khối, đúng chỗ và đúng thể tích.
- **Thể tích và khung bao** của đế, nắp được so với công thức tính riêng từ số liệu.

Trong ca nghiệm thu, thu vỏ từ 80 còn 70 mm làm thành phải ăn vào bo mạch 76,8 mm³, đúng bằng số tính tay từ
kích thước. Dời bo mạch 5 mm thì hết vướng. Lỗ đầu cắm 9 mm thay vì 14 mm che đầu cắm 57,6 mm³.

## Trụ đỡ sát thành

Trụ đứng rời thành là một hình trụ trọn, trụ bị thành cắt là một hình trụ vát phẳng: tệp STEP giữ được cả hai.
Trụ **vừa chạm** thành thì hai mặt chỉ gặp nhau dọc một đường, đế tự chạm chính nó ở đó và bộ đọc STEP chặt không
nhận lại. LightDock tính trước chỗ này từ số liệu, bằng công thức, và báo `noShape` trước khi dựng hay xuất. Mỗi
trụ bị báo riêng, có tên (`feature`: `post.NE`, `post.NW`, `post.SW`, `post.SE`) và số cần đổi để bạn duyệt: dời
bo mạch bao nhiêu, hoặc nới vỏ bao nhiêu. LightDock không tự dời trụ, không tự đổi cỡ trụ, không nới dung sai.

Khoảng bị từ chối tính theo dung sai của kernel, 10⁻⁷ mm (`springrep::tol::LINEAR`). Khe âm là trụ ăn vào thành.

| Trụ ở đâu | Bị từ chối khi | Vì sao |
|---|---|---|
| Thành phẳng | khe từ −2 đến 1 lần dung sai | gần hơn một dung sai thì kernel coi là một đường; vát nông hơn hai lần thì không phân biệt được với đường đó |
| Góc bo của lòng đế | khe từ −2 đến 10 lần dung sai | bộ đọc chặt coi cạnh cách mặt tròn dưới 10 lần dung sai là chạm |
| Thành cắt gần hết trụ | phần còn lại, hoặc khe hở còn lại sau trụ ở góc bo, dày tới 2 lần dung sai | quá mỏng để thành khối |
| Mép vát cạnh một mép đứng khác | cách mép lỗ đầu cắm hoặc góc vuông tới 10 lần dung sai mà không trùng; cách chỗ góc bo bắt đầu tới √(4 · bán kính · dung sai), tức 0,0012 mm với góc bo 3,6 mm | hai mép không trùng mà cũng không tách rõ |

Ngoài các khoảng đó, trụ rời hay ăn vào thành đều dựng và đọc lại được. Góc bo của lòng đế dưới 0,1 mm
(`springrep::tol::RESOLVED`) thì mép vát nằm trên cả đoạn bo đều bị từ chối. Hàng cuối của bảng từ chối rộng hơn mức
cần, nhiều ca trong đó vẫn đọc lại được; nhưng trụ đã ăn vào thành thì bo mạch cũng vướng thành, nên đằng nào cũng
không xuất được. Các khoảng này rút ra từ dung sai và được thử trên số ngẫu nhiên sát thành, không phải một chứng minh:
ca lọt qua thì bước dựng hoặc bước đọc lại vẫn chặn, không có tệp hỏng nào ra ngoài.

## Trace ánh sáng

[`tests/contracts/light-trace-v1`](tests/contracts/light-trace-v1/README.md) giữ hợp đồng, schema, tệp golden và
các tệp phải bị từ chối. Mạch Lab là bên duy nhất xuất trace thật; LightDock chỉ đọc và **phát lại đúng
`outputs`**. Đây là phát lại tín hiệu, không phải đồng mô phỏng. Phát lại không tạo mốc, không đổi STEP.

## Demo 60 giây

Mở trang LightDock bên cạnh Claude Code đã nối `cad3d` (xem [cách nối](../cad3d-mcp/README.md)).

| Giây | Làm | Nói |
|---|---|---|
| 0 | Nhờ agent: "Tạo vỏ đèn LightDock với số có sẵn, lưu R1." | "Vỏ 80 mm, khối thật. Số linh kiện là minh họa." |
| 10 | "Thu vỏ còn 70 mm, áp vào bản nháp." Bấm dòng **Đế vướng Bo mạch** trên trang. | "Kernel đo: thành đế ăn vào bo mạch 76,8 mm³. Nút xuất đã khóa." |
| 25 | "Dời bo mạch cho hết vướng, giữ vỏ 70 mm, lưu R2 rồi xuất." | "Đo lại: không giao nhau, hở 1,1 mm. STEP đọc lại khớp mới có gói." |
| 40 | Trên trang, **Nạp tệp trace…**: `light-50.json`, rồi `light-40-60.json`; chọn 50/50 ở ô **So với**. | "Đây là kết quả firmware mô phỏng của Mạch Lab." |
| 45 | Bấm **Phát lại**, dừng ở mẫu 4. | "Một ngưỡng thì đèn đổi 10 lần. Hai ngưỡng thì đổi 2 lần." |
| 55 | Chỉ nhãn dưới đồ thị. | "Phát lại một lần mô phỏng, chưa phải mạch thật." |

Hai tệp trace nằm ở [`cad3d-mcp/fixtures/lightdock/mach-lab`](../cad3d-mcp/fixtures/lightdock/mach-lab).

Không cần agent, [`demo.mjs`](../cad3d-mcp/scenario/demo.mjs) tự làm một bản 45–60 giây trên trang và quay lại:
mở vỏ, thu 70 mm và chỉ chỗ vướng, sửa, thử lỗ đầu cắm 9 mm, hai trace ở mẫu 7, rồi nắp và gói R2.

## Kiểm thử

```bash
cargo test --locked -p lightdock
```

Số mong đợi là công thức viết trong test, không lấy từ phần mềm khác. Giấy phép: MIT hoặc Apache-2.0.
