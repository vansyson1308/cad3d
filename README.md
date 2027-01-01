# Hardware Studio AI: CAD3D

Phần này nói về ứng dụng thiết kế xây trên kernel springrep trong repo này. Giới thiệu gốc của
[springrep](#springrep) nằm ngay bên dưới, giữ nguyên.

CAD3D để bạn giao một bài thiết kế nhỏ cho Claude Code hoặc Codex trên chính máy mình: tấm khoan hai cụm lỗ, vỏ đèn
LightDock, hay chữ số bảy đoạn MORPH ONE. Trợ lý AI đề xuất và cho xem hình của khối thật, bạn duyệt số trên trang, rồi
chương trình lưu mốc và xuất hồ sơ STEP, DXF đã tự kiểm. Trợ lý AI không tự duyệt được.

**Bắt đầu từ Mạch Lab, không phải từ đây.** Mở
[Hardware Studio AI trong `labwired-core`](https://github.com/vansyson1308/labwired-core/tree/claude/hardware-studio-demo/apps/hardware-demo):
ứng dụng ở đó chọn đúng commit CAD3D, tự chạy CAD3D với kho của nó và đưa sẵn lệnh nối cho **một** trợ lý AI. Bạn không cần
chạy server thứ hai.

| Muốn | Xem |
|---|---|
| Dựng CAD3D trên máy mình, nối trợ lý AI, sao lưu, quay lại bản cũ | [`docs/build-ca-nhan.md`](https://github.com/vansyson1308/cad3d/blob/claude/round7-approval/docs/build-ca-nhan.md) |
| Giao bài cho trợ lý AI, duyệt số | [`nho-mot-tro-ly-ai.md`](https://github.com/vansyson1308/cad3d/blob/claude/round7-approval/apps/cad3d-mcp/docs/nho-mot-tro-ly-ai.md) |
| Máy chủ MCP: công cụ, tùy chọn, lỗi | [`apps/cad3d-mcp`](https://github.com/vansyson1308/cad3d/blob/claude/round7-approval/apps/cad3d-mcp/README.md) |
| Bàn làm việc và hồ sơ xuất ra | [`apps/plate-studio`](https://github.com/vansyson1308/cad3d/blob/claude/round7-approval/apps/plate-studio/README.md) |
| Luật cho agent | [`AGENTS.md`](https://github.com/vansyson1308/cad3d/blob/claude/round7-approval/AGENTS.md) |
| Hợp đồng `hsa.plate-approval/v1` với Mạch Lab | [`docs/round7-contract.json`](https://github.com/vansyson1308/cad3d/blob/722e364c94152e11e545f2a4bf0257655f45578c/docs/round7-contract.json) |

**Nhánh nào có gì.** `main` chỉ có kernel springrep. Toàn bộ ứng dụng nằm ở nhánh công việc
[`claude/round7-approval`](https://github.com/vansyson1308/cad3d/tree/claude/round7-approval), chưa được đưa về `main`: việc đó chờ chủ dự án cho phép,
[cách làm đã ghi sẵn](https://github.com/vansyson1308/cad3d/blob/claude/round7-approval/docs/hardware-studio-progress.md#đưa-về-main).

**Bản đi cùng nhau.** Đừng ghép hai nhánh mới nhất với nhau. Chọn một commit Lab, rồi dùng đúng commit CAD3D ghi trong
`apps/hardware-demo/package/cad-sha.txt` của commit đó:

| Mạch Lab | CAD3D | |
|---|---|---|
| [`ae5ec00c`](https://github.com/vansyson1308/labwired-core/tree/ae5ec00ca1f80f5450fe98c6258b37389534cd78) | [`d00a74f0`](https://github.com/vansyson1308/cad3d/tree/d00a74f0e853962c9279cf63812d5aa567ff0f5a) | Bản của vòng 7 |
| [`2d51c4c2`](https://github.com/vansyson1308/labwired-core/tree/2d51c4c2f21708ffeae76be0484551d4006eed92) | [`722e364c`](https://github.com/vansyson1308/cad3d/tree/722e364c94152e11e545f2a4bf0257655f45578c) | Bản cá nhân của vòng 7.1. Bộ cài của Lab đã [chạy trọn trên Windows](https://github.com/vansyson1308/labwired-core/actions/runs/51692328061), một lần chỉ có Claude Code và một lần chỉ có Codex |

**Riêng tư và giới hạn.** CAD3D chỉ nghe ở `127.0.0.1`, không tài khoản, không gửi gì ra ngoài; dự án là tệp trên máy bạn. Trợ lý
AI bạn nối thì gửi hội thoại và ảnh bạn đưa cho dịch vụ của nó. Bản này dành cho máy một người dùng, chưa được ký số, và chưa phải
bản phát hành. “Đạt” chỉ nói hình học danh nghĩa đạt hai ngưỡng đã nhập, không nói lắp vừa, đủ bền, đạt dung sai hay gia công được.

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
