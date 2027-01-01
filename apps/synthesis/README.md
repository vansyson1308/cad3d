# Bộ tổng hợp cơ cấu cam

Nhận một đường đầu công tác cần đi, `hsa.path-target/v1`, và tìm một cơ cấu một trục đưa đầu công tác đi theo nó. Kết quả là một mô hình
tham số bình thường, có khối và khớp như mọi mô hình khác, với mục tiêu đặt bên cạnh.

## Ai biết gì

```
mục tiêu ──► synthesis ──► mô hình: khối + khớp ──► parametric::walk ──► bảng vị trí đầu công tác
    │                                                                        │
    └───────────────────────────► parametric::proof ◄────────────────────────┘
```

- `synthesis` là chỗ **duy nhất** đọc mục tiêu để dựng ra thứ gì đó. Nó không nói cơ cấu đi thế nào.
- Bộ giải chỉ có khối đã dựng, khớp và góc trục. Biên dạng cam được đọc lại từ mặt của khối, không từ bảng hành trình.
- `proof` chỉ có bảng vị trí và mục tiêu, không biết gì về cơ cấu. Tổng hợp sai thì lộ ra ở đây.

## Cơ cấu

Ba cam đĩa trên một trục, mỗi cam một tầng.

| Đi theo | Nhờ đâu |
|---|---|
| X | cam dưới cùng đẩy bàn trượt X trong dẫn hướng của đế |
| Y | cam thứ hai đẩy bàn trượt Y; tay của nó có chốt đi trong rãnh của bàn mang, bàn mang trượt dọc thanh ray ở đầu bàn trượt X |
| Z | cam thứ ba đẩy nêm có rãnh nghiêng 45°; rãnh nâng tấm đỡ, cần dụng cụ treo trên tấm bằng vai và trượt trong bàn mang |

Bàn mang đi cả X lẫn Y, cần dụng cụ đi theo bàn mang và thêm Z. Không chi tiết nào được bảo đi đâu ngoài trục cam; một bậc tự do ấy do bộ giải
xác nhận, không do bộ tổng hợp khai.

**Chỗ gắn**: lỗ của mỗi cam khít trên trục, lỗ của mỗi con lăn khít trên chốt của bàn trượt, không có khe. Khe `playMm` chỉ ở chỗ có trượt hoặc
quay: ổ trục, dẫn hướng, rãnh. Sáu chỗ gắn này được khai là vùng tiếp xúc, và tầng `contact` của bằng chứng đo hai khối có áp vào nhau thật; cách
nhau thì là `joint_apart`. Khít tới đâu thì đủ kéo cam đi, hay cần thêm then hoặc vít, không được xét. Pha của từng cam đổi được riêng.

**Con lăn không lăn trong mô hình này**: ba khớp `axle_x`, `axle_y`, `axle_z` là `fixed`, tức con lăn gắn cứng vào chốt và là một vật tì tròn lý tưởng
trượt không ma sát trên cam. Nó tròn và đồng tâm với chốt nên quay hay không thì đường của đầu công tác vẫn vậy, và chỉ điều đó được dùng. Nó có quay
tự do được không, khe trong ổ, ma sát và mòn đều chưa mô phỏng; đừng gọi chỗ này là ổ lăn đã kiểm.

**Giả thiết về tiếp xúc**: con lăn được coi là luôn tựa trên cam và cần dụng cụ luôn tựa trên tấm (`kept: ideal_return`). Mô hình không có
lò xo, không tính lực hồi vị, lực kẹt hay độ bền. Nhanh quá thì con lăn thật có thể rời cam; chương trình không biết điều đó.

## Tổng hợp lại một cơ cấu đã sửa tay

Bộ tổng hợp viết ra cả mô hình, nên đặt kết quả vào chỗ mô hình cũ có thể làm mất thứ người ta đã thêm. [`hand.rs`](src/hand.rs) dựng lại cơ cấu mà bộ tổng hợp đã làm cho mục tiêu cũ với giới hạn cũ,
rồi so với mô hình đang có: cái gì được thêm, bị đổi hay bị bỏ bằng tay. Có một chỗ như vậy, hay một giới hạn cũ không được nêu lại, thì lời gọi bị từ chối với `would_lose_work` kèm danh sách. Người
dùng chọn: giữ dự án cũ, hoặc đặt cơ cấu mới thành dự án khác.

Mô hình không ghi nó được làm theo giới hạn nào, nên phải đọc lại từ hình:

| Giới hạn | Đọc lại bằng gì |
|---|---|
| `camThicknessMm`, `gapMm`, `playMm`, `pressureAngleDeg` | con số nằm sẵn trong mô hình |
| `profileMm` | chỗ các cung của biên dạng nối nhau: biên dạng cũ vẽ mịn hơn biên dạng mới thì hỏi |
| `rollerRadiusMm`, `baseRadiusMm` | tìm lại cho mục tiêu cũ mà không nêu gì; bán kính đang có khác kết quả đó thì hỏi |
| `roomMm`, `camDiameterMm`, `curvatureMm` | **không đọc lại được**. Cơ cấu mới vượt quá cơ cấu cũ thì được kể ở `outgrown`; lời gọi không bị chặn |

Một bán kính khác thường có thể do giới hạn khác, như `curvatureMm`, sinh ra. Nêu lại giới hạn đó cũng đủ.

Bộ này tìm cơ cấu cho **một** đầu công tác. Đầu ra phụ trên cùng trục phải tự vẽ và tự khai, và không được chấm.

## Tìm thế nào

1. Từ bảng mục tiêu ra hành trình của từng cam theo góc.
2. Thử các cặp (bán kính nhỏ nhất của đường tâm con lăn, bán kính con lăn) theo bước 1 mm và 0,5 mm, từ nhỏ tới lớn. Mỗi phương án phải giữ góc
   áp lực, bán kính cong lồi, đường kính cam, chỗ cho trục, hộp chứa.
3. Biên dạng được vẽ bằng các cặp cung tiếp tuyến, sai lệch so với biên dạng đúng không quá `profileMm`. Góc áp lực được xét lại trên biên dạng
   **đã vẽ**, có tính độ nghiêng của cung.

| Trả lời | Nghĩa |
|---|---|
| có mô hình | kèm số phương án đã thử, giá trị nào do ai chọn |
| `path_infeasible` | không cơ cấu nào của kiểu này làm được trong giới hạn; nêu đoạn, góc, cam, con số cần có. Chương trình nói là đã chứng minh; xem ngoại lệ dưới bảng |
| `search_exhausted` | đã thử hết ngân sách mà chưa có; **không** phải là không thể; nêu phương án gần nhất và giới hạn bị vượt |
| `invalid_limits` | giới hạn viết sai, chưa thử gì |

**Ngoại lệ, bản `434e8225` chưa sửa:** khi giới hạn bị vượt là `roomMm` hay `camDiameterMm`, chương trình mới xét con lăn **nhỏ nhất** của khoảng cho phép, mà con lăn lớn hơn
có khi cần ít chỗ hơn. Con lăn 4 tới 8 mm trong hộp 75 mm bị trả lời là không thể, đúng 6 mm thì làm được. Gặp câu này với hai giới hạn ấy thì thử lại với `rollerRadiusMm` hẹp, lớn dần.

Giới hạn, đơn vị và giá trị mặc định: `cad_capabilities` → `path.limits.synthesis`. Bán kính con lăn, khe và kích thước mặc định là lựa chọn của chương
trình, không phải khuyến nghị kỹ thuật.

## Nguồn

R. L. Norton, *Cam Design and Manufacturing Handbook*, 2nd ed. (Industrial Press 2009), chương 7: hai đường, góc áp lực, bán kính cong.
K. M. Bolton, *Biarc curves*, Computer-Aided Design 7 (1975) 89–92.

## Kiểm

`cargo test --release -p synthesis`. Đường khác theo seed: `SEEDS=100-120 cargo test --release -p synthesis --test any -- --nocapture`.
