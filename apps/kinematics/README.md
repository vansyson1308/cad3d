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
| `cam_roller` | trục con lăn cách biên dạng cam đúng một bán kính | góc cam và góc con lăn |
| `point_on_plane` | một điểm trong một mặt phẳng | hai hành trình trong mặt, mọi góc |

- Đúng **một đầu vào**: góc của một khớp quay, tối đa 3600°. Trục quay mãi (`endless`) có hai đầu cách nhau 360° và phải về đúng tư thế cũ.
- **Chuỗi hở** từ phần đứng yên đi được trong không gian. **Vòng kín phải phẳng**: mọi trục quay của vòng song song, mọi hướng trượt
  vuông góc với chúng. Vòng không phẳng bị trả `loop_unsupported`, không được giải như thể nó phẳng.
- **Cam đĩa**: biên dạng là một vòng đoạn thẳng và cung, đọc từ khối đã dựng ở cao độ của khớp. Con lăn được coi là luôn tựa (`ideal_return`):
  đó là giả thiết hình học, không phải kết luận về lực ép.
- Chưa có bánh răng, xích hay lực.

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

## Quét va chạm trên cả đoạn

`scan` xét **mọi cặp** chi tiết trên cả đoạn góc, và nói về từng cặp; không cặp nào bị bỏ qua mà không nêu.

- Mỗi khối được bọc bằng lưới tam giác có kèm chặn trên cho phần mặt thật nằm ngoài tam giác. Với mặt phẳng, trụ, nón, cầu và xuyến, chặn đó
  là chứng minh. Với mặt khác nó chỉ được đo rồi nhân đôi, và cặp ấy ghi `measuredTriangles`.
- Trên mỗi khoảng góc, khoảng cách ít nhất giữa hai lưới được chặn dưới bằng chuyển động lớn nhất mà `enclose` chứng minh. Chặn dưới dương thì cả khoảng
  là hở. Không thì hỏi khối đúng của kernel, hoặc chia đôi khoảng.
- Có thể tích chung ở một góc thì cặp là `overlap`: hai đầu đoạn chồng được khép lại bằng chia đôi, kèm góc chứng kiến và thể tích chung đo bằng khối đúng.
- Khoảng nào hết giờ, hết lượt hỏi hay ngắn tới mức tối thiểu mà chưa xong thì là `inconclusive`, cộng vào phần chưa chứng minh. Hai khối chạm nhau
  đúng một lúc luôn rơi vào đây: không phép chia nào chứng minh được khe hở bằng không.
- Chỗ tiếp xúc có chủ đích phải khai thành vùng (`contacts`), kèm độ sâu cho phép. Phần chung được xét từng mảnh: nằm trọn trong vùng và không sâu quá mức khai
  thì là `contact`, độ sâu được nêu là một chặn trên; sâu hơn, hoặc thò ra ngoài vùng, thì là `overlap`. Có khớp nối hai chi tiết thì **không** bỏ cả cặp.
- Chặn độ sâu dựa trên việc hai mặt ép vào nhau quay về phía nhau. Nơi không có chặn nào (thí dụ phần chung hình chữ L ôm một góc) thì là `inconclusive`.
  Cặp có phần chung trong vùng khai tốn lâu hơn nhiều: vài giây tới hơn mười giây cho một vòng, so với vài phần trăm giây của cặp hở.
- Nhiều góc cùng cho một khe ít nhất (cơ cấu đối xứng) thì góc nhỏ nhất được nêu, sai khác dưới 1e-9 mm coi là bằng nhau. Góc chứng kiến và góc vượt giới hạn cũng theo luật đó,
  để máy nào cũng nêu cùng một góc.

Kết quả nói về hình học danh nghĩa trên khớp lý tưởng. Không câu nào trong đó là “an toàn”.

## Cam và con lăn

- `cam` biết khoảng cách từ một điểm, hay từ cả một hộp, tới biên dạng. Đường tâm con lăn không được vẽ ở đâu cả: nó là chỗ cách biên dạng một bán kính.
- `wall` đọc biên dạng từ khối, và chứng minh con lăn với cam **chỉ** có thể gặp nhau ở chỗ con lăn tựa. Khối không đúng kiểu ấy thì cặp được quét như mọi cặp khác.
- `push` cho góc áp lực và tốc độ của một điểm, ở một góc và trên cả một khoảng.

## Nguồn thuật toán

Cam: R. L. Norton, *Cam Design and Manufacturing Handbook*, 2nd ed. (Industrial Press 2009), chương 7. Khoảng cách tới một tập không trơn:
F. H. Clarke, *Optimization and Nonsmooth Analysis* (Wiley 1983), định lý 2.3.7 và 2.5.6.

Quét: B. Mirtich, *Impulse-based Dynamic Simulation of Rigid Body Systems* (Berkeley 1996); M. Tang, Y. J. Kim, D. Manocha, C2A (ICRA 2009);
X. Zhang, S. Redon, M. Lee, Y. J. Kim (SIGGRAPH 2007). Giải và chứng minh:

E. J. Haug, *Computer Aided Kinematics and Dynamics of Mechanical Systems* (1989). P. E. Nikravesh, *Computer-Aided Analysis of
Mechanical Systems* (1988). E. L. Allgower, K. Georg, *Introduction to Numerical Continuation Methods* (SIAM 2003). R. E. Moore,
R. B. Kearfott, M. J. Cloud, *Introduction to Interval Analysis* (SIAM 2009). R. Krawczyk, Computing 4 (1969).

## Thử

```bash
cd apps && cargo test --release --locked -p kinematics
```
