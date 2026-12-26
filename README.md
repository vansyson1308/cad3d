# Hardware Studio AI: CAD3D

Phần này nói về ứng dụng thiết kế xây trên kernel springrep trong repo này. Giới thiệu gốc của
[springrep](#springrep) nằm ngay bên dưới, giữ nguyên.

CAD3D để bạn giao một bài thiết kế nhỏ cho Claude Code hoặc Codex trên chính máy mình: tấm khoan hai cụm lỗ, vỏ đèn
LightDock, chữ số bảy đoạn MORPH ONE, một cụm chi tiết tham số bất kỳ có khớp cơ khí, hay một đường mà đầu công tác cần đi để tìm
ra cơ cấu cam một trục. Trợ lý AI đề xuất và cho xem hình
của khối thật, bạn duyệt trên trang, rồi chương trình lưu mốc và xuất hồ sơ STEP đã tự kiểm. Trợ lý AI không tự duyệt được.

**Bắt đầu từ Mạch Lab, không phải từ đây.** Mở
[Hardware Studio AI trong `labwired-core`](https://github.com/vansyson1308/labwired-core/tree/claude/hardware-studio-r10-1/apps/hardware-demo):
ứng dụng ở đó chọn đúng commit CAD3D, tự chạy CAD3D với kho của nó và đưa sẵn lệnh nối cho **một** trợ lý AI. Bạn không cần
chạy server thứ hai.

Các đường dẫn trong bảng là của chính commit bạn đang đọc:

| Muốn | Xem |
|---|---|
| Dựng CAD3D trên máy mình, nối trợ lý AI, sao lưu, quay lại bản cũ | [`docs/build-ca-nhan.md`](docs/build-ca-nhan.md) |
| Giao bài cho trợ lý AI, duyệt | [`nho-mot-tro-ly-ai.md`](apps/cad3d-mcp/docs/nho-mot-tro-ly-ai.md) |
| Máy chủ MCP: công cụ, tùy chọn, lỗi | [`apps/cad3d-mcp`](apps/cad3d-mcp/README.md) |
| Bàn làm việc và hồ sơ xuất ra | [`apps/plate-studio`](apps/plate-studio/README.md) |
| Cụm chi tiết tham số, yêu cầu về lỗ, khớp và chuyển động | [`apps/parametric`](apps/parametric/README.md) |
| Từ đường mong muốn tới cơ cấu một trục | [`apps/synthesis`](apps/synthesis/README.md), [kết quả vòng 10.1](docs/round10-1-results.md), [số liệu vòng 10](docs/round10-results.md) |
| Bộ giải động học, miền hỗ trợ và cách chứng minh | [`apps/kinematics`](apps/kinematics/README.md) |
| Luật cho agent | [`AGENTS.md`](AGENTS.md) |
| Việc phải xong trước khi chốt bản | [`docs/freeze-checklist.md`](docs/freeze-checklist.md) |
| Hợp đồng với Mạch Lab | [Duyệt tấm](docs/round7-contract.json), [mô hình tham số](docs/round8-contract.json), [chuyển động và yêu cầu](docs/round9-contract.json), [đường mong muốn, ai đưa số nào, chấm theo đồng hồ](docs/round10-contract.json) |

**Nhánh nào có gì.** `main` chỉ có kernel springrep. Các ứng dụng nằm ở nhánh công việc: vòng 8 ở
[`claude/round8-parametric`](https://github.com/vansyson1308/cad3d/tree/claude/round8-parametric), vòng 9 (khớp cơ khí và kiểm tra
chuyển động) ở [`claude/round9-motion`](https://github.com/vansyson1308/cad3d/tree/claude/round9-motion), vòng 10 (từ đường mong
muốn tới cơ cấu) ở [`claude/round10-inverse`](https://github.com/vansyson1308/cad3d/tree/claude/round10-inverse), vòng 10.1 (nguồn của từng đoạn,
câu trả lời gọn, bằng chứng kiểm lại được) ở [`claude/round10-1-proof`](https://github.com/vansyson1308/cad3d/tree/claude/round10-1-proof). Chưa nhánh
nào được đưa về `main`: việc đó chờ chủ dự án cho phép, [cách làm đã ghi sẵn](docs/hardware-studio-progress.md#đưa-về-main).

**Bản đi cùng nhau.** Đừng ghép hai nhánh mới nhất với nhau. Mạch Lab là nơi duy nhất chọn cặp: lấy một commit Lab, rồi dùng đúng commit CAD3D ghi trong
[`apps/hardware-demo/package/cad-sha.txt`](https://github.com/vansyson1308/labwired-core/blob/claude/hardware-studio-r10-1/apps/hardware-demo/package/cad-sha.txt)
của chính commit đó. Vì vậy ở đây chỉ ghi các cặp đã xong, và không ghi SHA của Lab cho bản đang đọc. Bản cũ hơn không đọc được dự án có phần mới của vòng sau:

| Mạch Lab | CAD3D | |
|---|---|---|
| [`723732f8`](https://github.com/vansyson1308/labwired-core/tree/723732f86bcd7bb41684a09328f5e0adcf26f331) | [`1ee64189`](https://github.com/vansyson1308/cad3d/tree/1ee641896dc4c731adff2a60ca924a8215c6e637) | Vòng 8, đã kiểm độc lập. Lắp ráp tĩnh, chưa có khớp |
| [`ebd8803d`](https://github.com/vansyson1308/labwired-core/tree/ebd8803df77f19732e8b12c89035b798795f3c97) | [`7627a277`](https://github.com/vansyson1308/cad3d/tree/7627a2774b43c6f652308255710e2e666381e238) | Vòng 9, đã nghiệm thu ở mức mô phỏng. Khớp cơ khí và quét va chạm |
| [`b8e77fdb`](https://github.com/vansyson1308/labwired-core/tree/b8e77fdb997fd4cb78945d3d2ad97c61a48d79e2) | [`e8ae2bde`](https://github.com/vansyson1308/cad3d/tree/e8ae2bdeeb4cbfe3747f501568bdaf694f5b9a7a) | Vòng 10. Từ đường mong muốn tới cơ cấu. Phần chấm theo đồng hồ của Lab ở bản này có thể gọi một lần chạy sai độ cao là đạt; vòng 10.1 sửa |
| ghi trong `cad-sha.txt` của nhánh `claude/hardware-studio-r10-1` | nhánh `claude/round10-1-proof` | Vòng 10.1. Ứng viên nội bộ trong mô phỏng, chưa ai xác nhận trên máy chủ dự án, chưa chốt. Chỉ tính là đi cùng nhau khi Lab đã kiểm đúng SHA đó |

Điểm bắt đầu là cặp mà nhánh `claude/hardware-studio-r10-1` của Lab ghim. Đang có dự án cần giữ thì sao lưu kho trước khi lên bản, hoặc ở lại cặp đang
dùng: [cách sao lưu, lên bản và quay lại](docs/build-ca-nhan.md#sao-lưu-và-phục-hồi). Các cặp của vòng 7 trở về trước còn trong lịch sử của
[tài liệu tiến độ](docs/hardware-studio-progress.md), không dùng để cài bản mới.

**Riêng tư và giới hạn.** CAD3D chỉ nghe ở `127.0.0.1`, không tài khoản, không gửi gì ra ngoài; dự án là tệp trên máy bạn. Trợ lý
AI bạn nối thì gửi hội thoại và ảnh bạn đưa cho dịch vụ của nó. Bản này dành cho máy một người dùng, chưa được ký số, và chưa phải
bản phát hành. “Đạt” chỉ nói hình học danh nghĩa đạt những gì đã khai, không nói lắp vừa, đủ bền, đạt dung sai hay gia công được.
Chuyển động là chuyển động lý tưởng của các khớp đã khai: không có lực, mô-men, ma sát hay độ rơ, và chưa có gì được đo trên vật thật.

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
