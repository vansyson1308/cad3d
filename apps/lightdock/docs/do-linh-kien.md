# Đo linh kiện và thay số minh họa

Bo mạch, đầu cắm, LED và cảm biến có sẵn trong LightDock là **số minh họa**. Trang này chỉ cách đo linh kiện
thật và ghi số của bạn vào. Đừng lấy số từ ảnh bán hàng hay từ tên bo: cùng một tên có nhiều nhà làm, mỗi nơi
một kích thước.

## Cần gì

- Thước cặp đọc tới 0,1 mm hoặc mịn hơn. Kẹp vào vật có bề dày biết trước để chắc thước về đúng 0.
- Bo mạch **đã hàn đủ linh kiện**, và đúng sợi cáp sẽ dùng.
- Giấy ghi. Mỗi kích thước đo ba lần ở ba chỗ, ghi cả ba, dùng **số lớn nhất** cho bề ngoài của linh kiện.

Rút điện trước khi đo. Đừng để mỏ thước kim loại chạm mạch đang có điện.

## Gốc đo

Đặt bo mạch nằm ngang, đầu cắm quay sang **phải**. Tâm bo mạch là giao của hai đường chéo mép bo. Mọi vị trí
"trên bo" tính từ tâm đó: x dương sang phải, y dương ra sau, z dương lên trên từ **mặt dưới của khoảng bo mạch**.

```text
                 sau (+y)
        ┌──────────────────────┐
        │                      │
        │   LED    +    cảm    │═══ đầu cắm → phải (+x)
        │               biến   │
        └──────────────────────┘
                trước (−y)          + là tâm bo mạch
```

## Đo gì, ghi vào ô nào

| Nhóm | Ô | Đo thế nào |
|---|---|---|
| Bo mạch | Dài, Rộng | Mép ngoài tới mép ngoài, kể cả phần nhô khỏi mép (trừ đầu cắm) |
| | Cao | Từ điểm thấp nhất dưới bo, kể cả chân hàn, tới mặt trên của linh kiện cao nhất, **trừ** LED và cảm biến |
| Đầu cắm | Rộng, Cao | Vỏ nhựa của đầu **cáp**, không phải ổ cắm trên bo |
| | Dài | Cắm hết cỡ, đo từ mép phải của khoảng bo mạch ra tới chỗ cáp bắt đầu uốn được |
| | Y trên bo | Từ tâm bo mạch tới tâm đầu cáp |
| | Z trên bo | Từ điểm thấp nhất dưới bo tới tâm đầu cáp |
| LED | Ø | Chỗ rộng nhất, thường là vành ở chân |
| | Cao | Từ mặt trên của khoảng bo mạch (ô Cao ở trên) tới đỉnh LED |
| | X, Y trên bo | Từ tâm bo mạch tới tâm LED |
| Cảm biến | như LED | như LED |

LightDock coi mỗi linh kiện là một khối hộp hoặc trụ chứa trọn nó. Bo có linh kiện nhô hẳn ở một góc thì khối
hộp sẽ lớn hơn thật; đó là phía an toàn, đừng thu nhỏ để "vừa".

Hai đại lượng dễ nhầm: **Cao** của bo mạch gồm cả chân hàn ở mặt dưới, nên trụ đỡ chạm vào khối hộp chứ không
phải vào mặt bo thật. Muốn trụ đỡ đúng chỗ thì cắt chân hàn sát, hoặc tự kiểm trụ có tránh chân hàn không:
LightDock không biết chân hàn ở đâu.

## Ghi vào LightDock

1. Mở trang **LightDock**, lưu một mốc với số cũ để còn so.
2. Gõ số đo vào nhóm **Bao hình bo mạch**, **Bao hình đầu cắm**, **LED**, **Cảm biến**. Trang soát lại ngay sau
   mỗi số và chỉ chỗ vướng, nếu có.
3. Đo đủ mọi ô của một nhóm rồi mới đánh dấu **Đã đo trên linh kiện thật** ở nhóm đó. Còn một ô chưa đo thì để
   trống dấu này.
4. Sửa vỏ cho tới khi hết chỗ chưa đạt. Đừng sửa số linh kiện để hết báo lỗi: số đó giờ là của vật thật.
5. Ghi ngưỡng của bạn ở **Khoảng cách yêu cầu**, rồi bỏ dấu **Đây là ngưỡng minh họa**.
6. Bấm **Áp dụng**, lưu mốc mới.

Trong gói xuất, linh kiện đã đo mang `"size": "measured"` ở `elements.json` và tên `(envelope)` trong STEP cả
cụm. Linh kiện chưa đo vẫn là `"illustrative"` và `(illustrative envelope, not measured)`.

## AI sửa thì sao

- AI **không đánh dấu được** "Đã đo". Yêu cầu của nó bị từ chối với mã `measuredIsTheUsers`.
- Kích thước linh kiện mặc định bị khóa với AI. Khi bạn cho phép và AI đổi một số, linh kiện đó **trở lại là số
  minh họa**, dù trước đó bạn đã đánh dấu. Đo lại rồi tự đánh dấu.
- AI đọc số đo từ ảnh hay tài liệu thì đó vẫn là số chưa đo.

## Đánh dấu "Đã đo" không nói gì

Dấu này chỉ nói **ai đó đã đo**, không nói đo đúng. LightDock không tính sai số thước, dung sai của lô linh kiện,
độ co khi in hay độ cong của vỏ. Hãy in thử, lắp thử, rồi mới làm nhiều.
