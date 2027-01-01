# Hardware Studio AI: CAD3D

Phần này nói về ứng dụng thiết kế xây trên kernel springrep trong repo này. Giới thiệu gốc của
[springrep](#springrep) nằm ngay bên dưới, giữ nguyên.

CAD3D để bạn giao một bài thiết kế nhỏ cho Claude Code hoặc Codex trên chính máy mình. Trợ lý AI đề xuất và cho xem hình của khối
thật, **bạn duyệt trên trang**, rồi chương trình lưu mốc và xuất hồ sơ STEP đã tự kiểm. Trợ lý AI không tự duyệt được.

| Làm được | Mức |
|---|---|
| Tấm khoan hai cụm lỗ, vỏ đèn LightDock, chữ số bảy đoạn MORPH ONE | Dùng được |
| Chi tiết và cụm tham số bất kỳ, yêu cầu về lỗ và thành, khớp cơ khí lý tưởng, quét va chạm cả hành trình | Dùng được, trong [giới hạn đã ghi](apps/parametric/README.md#giới-hạn) |
| Từ đường mà **một** đầu công tác cần đi, tìm cơ cấu cam **một** trục, chấm đường giải ra với đường mong muốn | Dùng được; đây là phần duy nhất được chấm |
| Thêm tay một đầu ra phụ trên cùng trục | Thử nghiệm: xem, quét và xuất được, **không** được chấm, và câu trả lời luôn nói vậy |

Không làm: nhiều đầu công tác cùng được chấm, lực, mô-men, ma sát, độ rơ, dung sai, độ bền, khả năng gia công. Chưa có gì được đo trên vật thật.

## Bắt đầu

**Bắt đầu từ Mạch Lab, không phải từ đây.** Mở
[Hardware Studio AI trong `labwired-core`](https://github.com/vansyson1308/labwired-core/tree/claude/hardware-studio-r11/apps/hardware-demo):
bộ cài ở đó chọn đúng commit CAD3D, tự dựng, tự chạy CAD3D với kho của nó và nối **một** trợ lý AI. Bạn không cần chạy server thứ
hai, không cần Python, không cần tải gói nào từ trang Actions.

Dùng CAD3D một mình thì theo [`docs/build-ca-nhan.md`](docs/build-ca-nhan.md): cả đường gồm dựng từ một SHA, nối một trợ lý AI vào kho trống,
tự duyệt, xuất STEP, kiểm lại gói, sao lưu và quay lại bản cũ. Từ kho trống tới gói đã kiểm chỉ có bốn bước của bạn:

1. Nhờ trợ lý AI bằng lời thường, kèm bản vẽ hay số đo. Số nào bạn không cho thì nó phải nói là nó chọn.
2. Mở địa chỉ `http://127.0.0.1:…` mà nó đưa, xem khối, số và phần **chưa ai chấm**, rồi bấm **Duyệt**.
3. Nhờ nó lưu mốc và xuất, hoặc tự bấm trên trang. Gói ZIP có STEP nằm trong thư mục `exports` của kho.
4. Kiểm lại gói bằng `plate-studio verify GÓI.zip`.

Các đường dẫn trong bảng là của chính commit bạn đang đọc:

| Muốn | Xem |
|---|---|
| Dựng CAD3D trên máy mình, nối trợ lý AI, sao lưu, quay lại bản cũ | [`docs/build-ca-nhan.md`](docs/build-ca-nhan.md) |
| Giao bài cho trợ lý AI, duyệt | [`nho-mot-tro-ly-ai.md`](apps/cad3d-mcp/docs/nho-mot-tro-ly-ai.md) |
| Máy chủ MCP: công cụ, tùy chọn, [lỗi và cách sửa](apps/cad3d-mcp/README.md#khi-có-trục-trặc) | [`apps/cad3d-mcp`](apps/cad3d-mcp/README.md) |
| Bàn làm việc và hồ sơ xuất ra | [`apps/plate-studio`](apps/plate-studio/README.md) |
| Cụm chi tiết tham số, yêu cầu về lỗ, khớp và chuyển động | [`apps/parametric`](apps/parametric/README.md) |
| Từ đường mong muốn tới cơ cấu một trục | [`apps/synthesis`](apps/synthesis/README.md) |
| Bộ giải động học, miền hỗ trợ và cách chứng minh | [`apps/kinematics`](apps/kinematics/README.md) |
| Vòng 11 đã thử gì, còn thiếu gì | [`docs/round11-results.md`](docs/round11-results.md); trước đó: [vòng 10.1](docs/round10-1-results.md), [vòng 10](docs/round10-results.md) |
| Các bản đã đổi gì | [Nhật ký thay đổi](docs/hardware-studio-progress.md#nhật-ký-thay-đổi) |
| Luật cho agent sửa mã | [`AGENTS.md`](AGENTS.md) |
| Việc phải xong trước khi chốt bản | [`docs/freeze-checklist.md`](docs/freeze-checklist.md) |
| Hợp đồng với Mạch Lab | [Vòng 11](docs/round11-contract.json): phạm vi được chấm, tổng hợp lại, chấm theo đồng hồ. Vẫn còn hiệu lực: [duyệt tấm](docs/round7-contract.json), [mô hình tham số](docs/round8-contract.json), [chuyển động và yêu cầu](docs/round9-contract.json), [đường mong muốn và ai đưa số nào](docs/round10-contract.json) |

Lệnh trong `docs/build-ca-nhan.md` là cho người dùng. Lệnh trong các mục **Kiểm thử** là cho người sửa mã và cho CI: chúng cần Node, có mục cần Python với
Open CASCADE, và chỉ chạy trên kho tạm.

**Bản nào chạy được.** Hai chương trình của bản hiện nay dựng từ commit
[`3f1e7031`](https://github.com/vansyson1308/cad3d/tree/3f1e703133b2e40cdf8e2d333e3e048a9fb2b90d); mọi thứ thêm sau đó là phép kiểm và tài liệu. Hãy
dựng từ một SHA, đừng từ tên nhánh. Bản này là ứng viên nội bộ, chưa phát hành. Mã về `main` theo từng nhóm qua `integration/connect-06`:
[việc đó làm thế nào](docs/connect-07-integration.md).

**Bản đi cùng nhau.** Đừng ghép hai nhánh mới nhất với nhau. Mạch Lab là nơi duy nhất chọn cặp: lấy một commit Lab, rồi dùng đúng commit CAD3D ghi trong
[`apps/hardware-demo/package/cad-sha.txt`](https://github.com/vansyson1308/labwired-core/blob/claude/hardware-studio-r11/apps/hardware-demo/package/cad-sha.txt)
của chính commit đó. Vì vậy ở đây chỉ ghi các cặp đã xong, và không ghi SHA của Lab cho bản đang đọc. Bản cũ hơn có thể không đọc được dự án có phần mới của vòng sau:

| Mạch Lab | CAD3D | |
|---|---|---|
| ghi trong `cad-sha.txt` của nhánh `claude/hardware-studio-r11` | SHA ghi trong chính tệp đó | **Vòng 11, bản nên dùng.** Ứng viên nội bộ trong mô phỏng, chưa ai xác nhận trên máy chủ dự án, chưa chốt. Chưa có bản sửa hủy sớm của `434e8225` và hai bản sửa tới `3f1e7031`; gói có các bản sửa đó do các vòng CONNECT dựng, chưa giao cho người dùng |
| [`ef18ce7e`](https://github.com/vansyson1308/labwired-core/tree/ef18ce7ec27bdb4e2036ea9f6530feb09eab7345) | [`eaaaa94a`](https://github.com/vansyson1308/cad3d/tree/eaaaa94a93a7a8c2e8084ee118b93682aa8b8633) | Vòng 10.1. Còn các lỗi mà vòng 11 sửa, đáng kể nhất: xung cuối vòng đến trễ mà đầu đứng yên thì vẫn được gọi là đạt; tổng hợp lại xóa phần thêm tay không báo trước; hồ sơ hành trình làm trên Linux có thể bị `verify` trên Windows từ chối oan |
| [`b8e77fdb`](https://github.com/vansyson1308/labwired-core/tree/b8e77fdb997fd4cb78945d3d2ad97c61a48d79e2) | [`e8ae2bde`](https://github.com/vansyson1308/cad3d/tree/e8ae2bdeeb4cbfe3747f501568bdaf694f5b9a7a) | Vòng 10. Từ đường mong muốn tới cơ cấu. Phần chấm theo đồng hồ của Lab ở bản này có thể gọi một lần chạy sai độ cao là đạt |
| [`ebd8803d`](https://github.com/vansyson1308/labwired-core/tree/ebd8803df77f19732e8b12c89035b798795f3c97) | [`7627a277`](https://github.com/vansyson1308/cad3d/tree/7627a2774b43c6f652308255710e2e666381e238) | Vòng 9, đã nghiệm thu ở mức mô phỏng. Khớp cơ khí và quét va chạm |
| [`723732f8`](https://github.com/vansyson1308/labwired-core/tree/723732f86bcd7bb41684a09328f5e0adcf26f331) | [`1ee64189`](https://github.com/vansyson1308/cad3d/tree/1ee641896dc4c731adff2a60ca924a8215c6e637) | Vòng 8, đã kiểm độc lập. Lắp ráp tĩnh, chưa có khớp |

Đang có dự án cần giữ thì **sao lưu kho trước** khi lên bản: [cách sao lưu, lên bản và quay lại](docs/build-ca-nhan.md#sao-lưu-và-phục-hồi). Các cặp của vòng 7 trở về
trước còn trong lịch sử của [tài liệu tiến độ](docs/hardware-studio-progress.md), không dùng để cài bản mới.

**Riêng tư và giới hạn.** CAD3D chỉ nghe ở `127.0.0.1`, không tài khoản, không gửi gì ra ngoài; dự án là tệp trên máy bạn. Trợ lý
AI bạn nối thì gửi hội thoại và ảnh bạn đưa cho dịch vụ của nó. Bản này dành cho máy Windows x64 một người dùng, chưa được ký số, và chưa phải
bản phát hành. macOS chưa được thử. “Đạt” chỉ nói hình học danh nghĩa đạt những gì đã khai, không nói lắp vừa, đủ bền, đạt dung sai hay gia công được.
Chuyển động là chuyển động lý tưởng của các khớp đã khai: con lăn được coi là luôn tựa trên cam, không có lò xo hay lực hồi vị.

Kernel do [springcraft-ai](https://github.com/springcraft-ai/springrep) viết. Kernel và các ứng dụng ở đây cùng theo giấy phép
MIT hoặc Apache-2.0.

# springrep

[![crates.io](https://img.shields.io/crates/v/springrep.svg)](https://crates.io/crates/springrep)
[![docs.rs](https://docs.rs/springrep/badge.svg)](https://docs.rs/springrep)
[![MIT or Apache-2.0 licensed](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/springcraft-ai/springrep#licence)

An exact boundary-representation (B-rep) geometry kernel, in safe Rust with no dependencies.

springrep builds solids from exact analytic and swept surfaces. Every operation returns a solid
that passes the validity checker, or an error.

- **Build:** extrude, revolve and sweep planar profiles, along a path or a helix.
- **Combine:** union, intersection and difference, or imprint planar and curved contacts between
  separate parts, with partial or full glue for parts known to share no material.
- **Finish:** chamfers and fillets, of one size or varying along an edge, shells and drafts.
- **Measure:** area, volume, mass properties, bounding boxes, closest distances and ray crossings,
  from the exact geometry.
- **Exchange:** read and write STEP AP214, and make watertight triangle meshes for display.
- **History:** every face carries the names of the operations that made it, so a later operation
  selects faces and edges by name.

## Example

A plate with a filleted bore through it:

```rust
use springrep::{
    blend::fillet,
    boolean::difference,
    math::{Frame, Vec2, Vec3},
    measure,
    profile::Profile,
    step,
    sweep::extrude,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X)?;
    let below = Frame::new(Vec3::new(0.0, 0.0, -1.0), Vec3::Z, Vec3::X)?;

    let plate = extrude(&Profile::rect(Vec2::ZERO, 60.0, 40.0), &base, 8.0, "plate")?;
    let bore = extrude(&Profile::circle(Vec2::ZERO, 12.0), &below, 10.0, "bore")?;

    let part = difference(&plate, &bore)?;
    let part = fillet(&part, &[("plate.end", "bore.side")], 1.5, "round")?;

    println!("volume {:.3} mm³", measure::volume(&part));
    println!("area   {:.3} mm²", measure::area(&part));
    let text = step::write(&part, "bracket")?;
    println!("{} faces, {} bytes of STEP", part.face_count(), text.len());
    Ok(())
}
```

More examples are in [`examples/`](https://github.com/springcraft-ai/springrep/tree/main/examples).
Run one with `cargo run --example bracket`.

## Installation

```toml
[dependencies]
springrep = "2"
```

## Documentation

- API reference: <https://docs.rs/springrep>
- Website: <https://springcraft-ai.github.io/springrep/>
- [Design](https://github.com/springcraft-ai/springrep/blob/main/doc/design.md): the
  representation, the tolerance policy, the validity rules, the history rules and the module map.

## Contributing

Read [CONTRIBUTING.md](https://github.com/springcraft-ai/springrep/blob/main/.github/CONTRIBUTING.md)
before you open an issue or a pull request.

## Licence

springrep is under either the MIT licence or the Apache License, Version 2.0, at your option:
[LICENSE-MIT](https://github.com/springcraft-ai/springrep/blob/main/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/springcraft-ai/springrep/blob/main/LICENSE-APACHE).
