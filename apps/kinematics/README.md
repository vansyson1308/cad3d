# Bộ giải động học

Cho biết từng chi tiết của một cơ cấu đứng ở đâu khi trục dẫn ở một góc. Đầu vào chỉ có các chi tiết, các khớp giữa chúng và góc
của trục dẫn. Trong thư viện không có bảng tọa độ, không có công thức nghiệm của một cơ cấu cụ thể nào và không biết gì về hình
vẽ. [`parametric`](../parametric/README.md) đọc khối `motion` của mô hình rồi đưa vào đây.

## Kết quả nói gì và không nói gì

Đây là **chuyển động lý tưởng**: khớp không có độ rơ, chi tiết không biến dạng, không có lực, ma sát, khối lượng hay động cơ.
Chốt nằm đúng trên đường giữa rãnh là một quan hệ toán học, không phải bằng chứng chốt lắp vừa rãnh. Chưa có gì được đo trên vật
thật.

## Miền hỗ trợ

| Khớp | Giữ lại | Còn đi được |
|---|---|---|
| `fixed` | hai chi tiết như khi đặt | không |
| `revolute` | gốc trùng gốc, trục trùng trục | một góc |
| `prismatic` | không quay, chỉ trượt dọc trục | một hành trình |
| `pin_in_slot` | trục chốt trên đường giữa rãnh | một hành trình và một góc |

- Đúng **một đầu vào**: góc của một khớp quay, tối đa 3600°.
- **Chuỗi hở** từ phần đứng yên đi được trong không gian. **Vòng kín phải phẳng**: mọi trục quay của vòng song song, mọi hướng trượt
  vuông góc với chúng. Vòng không phẳng bị trả `loop_unsupported`, không được giải như thể nó phẳng.
- Chưa có bánh răng, cam, xích, ràng buộc tiếp xúc hay lực.

## Cách giải

1. Từ phần đứng yên lập một cây khớp; mỗi khớp trong cây có góc hoặc hành trình riêng. Khớp ngoài cây cho phương trình khép vòng:
   hai phương trình cho khớp quay phẳng, một cho chốt trong rãnh.
2. Phương trình được giải bằng phép lặp Newton, bắt đầu từ tư thế đã đặt, đi từng bước tối đa 5° để ở lại đúng nhánh lắp. Các bước này
   cố định, nên hỏi góc nào, theo thứ tự nào cũng ra cùng một số.
3. Bậc tự do đọc từ giá trị kỳ dị của hệ phương trình, có và không có trục dẫn. Chi tiết chưa bị ràng buộc thì được nêu tên và
   **không có tư thế**; không bậc nào bị khóa ở 0 thay cho người khai.

Mỗi tư thế kèm phần còn lại của từng khớp (mm và độ), giá trị khớp, phần vượt giới hạn và khoảng cách tới chỗ kỳ dị.

| Trường hợp | Nói gì |
|---|---|
| Trục dẫn chưa quyết định hết | khớp nào còn tự do |
| Khớp mâu thuẫn nhau | khớp nào lệch và lệch bao nhiêu |
| Cơ cấu không tới được một góc | góc cuối còn tới được |
| Kỳ dị | góc gần nhất mà cơ cấu có thể rẽ hai hướng |
| Khớp thừa nhưng không mâu thuẫn | vẫn giải, kèm tên khớp thừa |
| Chỗ đặt không khớp với khai báo | khớp nào, lệch bao nhiêu; không tự dời chi tiết |

## Giữa hai góc

`enclose` chứng minh điều đúng trên **cả một khoảng góc**, không chỉ ở các góc đã thử: có đúng một tư thế trên nhánh đang xét, mỗi khớp
đi trong khoảng nào, mỗi điểm đi xa tối đa bao nhiêu. Phép chứng minh dùng số học khoảng và toán tử Krawczyk. Khoảng nào không chứng
minh được thì nói là không, không suy ra từ hai đầu.

## Nguồn thuật toán

E. J. Haug, *Computer Aided Kinematics and Dynamics of Mechanical Systems* (1989). P. E. Nikravesh, *Computer-Aided Analysis of
Mechanical Systems* (1988). E. L. Allgower, K. Georg, *Introduction to Numerical Continuation Methods* (SIAM 2003). R. E. Moore,
R. B. Kearfott, M. J. Cloud, *Introduction to Interval Analysis* (SIAM 2009). R. Krawczyk, Computing 4 (1969).

## Thử

```bash
cd apps && cargo test --release --locked -p kinematics
```
