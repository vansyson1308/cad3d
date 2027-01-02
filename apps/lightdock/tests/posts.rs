//! A post beside the wall of the base: clear of it, cut by it, or so near to only touching it that
//! no sound solid comes of the two. The distances are told in the kernel's own tolerance, and every
//! volume is worked out here from the figures.

use std::f64::consts::PI;

use lightdock::build::{BASE, Failure, dock};
use lightdock::package::{PackageError, Saved, files_read_back, package, verify};
use lightdock::posts::{How, Wall, touches, ways};
use lightdock::review::{Finding, Severity, examine, figures};
use lightdock::spec::{DockSpec, content_hash};
use lightdock::step::part;
use springrep::ctx::Ctx;
use springrep::step::{self, ReadOptions};
use springrep::tol::LINEAR;

#[allow(dead_code)]
mod chance;

use chance::Chance;

/// The starting dock with its board's middle at `x`, `y`, and the lamp and the sensor still under the
/// lid's middle.
fn board_at(x: f64, y: f64) -> DockSpec {
    let mut d = DockSpec::start();
    at(&mut d, x, y);
    d
}

fn at(d: &mut DockSpec, x: f64, y: f64) {
    (d.mount.x, d.mount.y) = (x, y);
    (d.led.x, d.sensor.x) = (-x - 10.0, -x + 10.0);
    (d.led.y, d.sensor.y) = (-y, -y);
}

/// The board as far to each side as leaves its posts `gap` from the wall there. The room is 75.2 by
/// 45.2, the board 45 by 18, and a post ends where the board does.
const SIDES: [(&str, Wall, [&str; 2]); 4] = [
    ("right", Wall::Right, ["NE", "SE"]),
    ("left", Wall::Left, ["NW", "SW"]),
    ("back", Wall::Back, ["NE", "NW"]),
    ("front", Wall::Front, ["SW", "SE"]),
];

fn beside(wall: Wall, gap: f64) -> DockSpec {
    let (x, y) = ((75.2 - 45.0) / 2.0 - gap, (45.2 - 18.0) / 2.0 - gap);
    match wall {
        Wall::Right => board_at(x, 0.0),
        Wall::Left => board_at(-x, 0.0),
        Wall::Back => board_at(0.0, y),
        _ => board_at(0.0, -y),
    }
}

/// The findings that say a post is too near, by the post.
fn named(d: &DockSpec) -> Vec<Finding> {
    let all = figures(d).into_iter();
    all.filter(|f| f.feature.is_some()).collect()
}

fn names(d: &DockSpec) -> Vec<String> {
    let all = named(d).into_iter();
    all.map(|f| f.feature.expect("a feature")).collect()
}

/// The base less its posts: 80 by 50 with corners of 6, less a room with corners of 3.6 above a floor
/// of 2.4, less 14 by 10 through a wall of 2.4.
fn empty() -> f64 {
    let round = |w: f64, h: f64, r: f64| w * h - (4.0 - PI) * r * r;
    round(80.0, 50.0, 6.0) * 26.0 - round(75.2, 45.2, 3.6) * 23.6 - 336.0
}

/// Makes `d`, writes its three files and reads them back strictly. Gives the volume of the base.
fn read_back(ctx: &Ctx, d: &DockSpec, what: &str) -> f64 {
    let made = dock(ctx, d).unwrap_or_else(|why| panic!("{what}: {why:?}"));
    let files = files_read_back(ctx, d, &made, "dock");
    assert_eq!(
        files.unwrap_or_else(|why| panic!("{what}: {why:?}")).len(),
        3
    );
    made.get(BASE).measures.volume_mm3
}

/// Whether a base can be made and its file read back, asked of the kernel alone.
fn taken(ctx: &Ctx, d: &DockSpec) -> bool {
    let Ok(made) = dock(ctx, d) else { return false };
    let text = part(ctx, made.get(BASE)).expect("written");
    let options = ReadOptions::default().strict(true);
    let file = step::read_with(text.as_bytes(), "step", &options).expect("it reads");
    file.rejected.is_empty()
}

#[test]
fn a_post_clear_of_a_flat_wall_or_cut_by_it_reads_back_and_one_between_is_named() {
    let ctx = Ctx::new();
    // Refused from two tolerances inside the wall to one short of it; the ends are a tenth off, as
    // the figures add up to no more than so many digits.
    for (side, wall, two) in SIDES {
        for n in [-1.9, -1.0, -0.5, 0.0, 0.5, 0.9] {
            let d = beside(wall, n * LINEAR);
            assert_eq!(
                names(&d),
                two.map(|p| format!("post.{p}")),
                "{side} {n} tolerances"
            );
            let all = touches(&d);
            assert!(all.iter().all(|t| t.wall == wall && t.how == How::Touches));
        }
        for n in [-0.5, 0.0, 0.5] {
            assert!(!taken(&ctx, &beside(wall, n * LINEAR)), "{side} {n}");
        }
        let mut gaps: Vec<f64> = [2.0, 10.0, 100.0]
            .map(|n| n * LINEAR + 1e-9)
            .iter()
            .flat_map(|g| [*g, -g])
            .collect();
        gaps.extend([1e-3, -1e-3, 0.05, -0.05, 1.0, -1.0]);
        for gap in gaps {
            let d = beside(wall, gap);
            assert_eq!(names(&d), [""; 0], "{side} {gap}");
            // Two of the four posts are cut to less than a circle, by a line 1.5 + gap from the middle.
            let (r, to) = (1.5, 1.5 + gap);
            let off = if gap < 0.0 {
                r * r * f64::acos(to / r) - to * f64::sqrt(r * r - to * to)
            } else {
                0.0
            };
            let due = empty() + (4.0 * PI * r * r - 2.0 * off) * 5.0;
            let base = read_back(&ctx, &d, &format!("{side} {gap}"));
            assert!((base - due).abs() < 1e-6, "{side} {gap}: {base}, not {due}");
        }
    }
}

#[test]
fn a_post_in_a_round_corner_is_refused_as_near_as_a_strict_read_takes_for_touching() {
    let ctx = Ctx::new();
    let corners = [
        ("NE", 1.0, 1.0),
        ("NW", -1.0, 1.0),
        ("SW", -1.0, -1.0),
        ("SE", 1.0, -1.0),
    ];
    for (post, sx, sy) in corners {
        // On the corner's own diagonal, from the middle of its arc of 3.6: as far as leaves the post
        // of 1.5 `gap` from it.
        let toward = |gap: f64| {
            let q = (3.6 - 1.5 - gap) / f64::sqrt(2.0);
            let (x, y) = (37.6 - 3.6 + q - 21.0, 22.6 - 3.6 + q - 7.5);
            board_at(sx * x, sy * y)
        };
        for n in [-1.9, 0.0, 0.9, 2.0, 9.9] {
            let d = toward(n * LINEAR);
            assert_eq!(names(&d), [format!("post.{post}")], "{post} {n}");
            assert_eq!(touches(&d)[0].wall, Wall::Corner(post));
        }
        assert!(!taken(&ctx, &toward(0.0)));
        for gap in [-1e-2, -1e-5, -2.1 * LINEAR, 10.1 * LINEAR, 1e-5, 1e-2] {
            let d = toward(gap);
            assert_eq!(names(&d), [""; 0], "{post} {gap}");
            // What of the post the arc leaves is where two circles both are.
            let (r, c, q) = (1.5f64, 3.6f64, 3.6 - 1.5 - gap);
            let (a, b) = (
                (q * q + r * r - c * c) / 2.0 / q,
                (q * q + c * c - r * r) / 2.0 / q,
            );
            let left = if gap < 0.0 {
                r * r * f64::acos(a / r) + c * c * f64::acos(b / c) - q * f64::sqrt(r * r - a * a)
            } else {
                PI * r * r
            };
            let due = empty() + (3.0 * PI * r * r + left) * 5.0;
            let base = read_back(&ctx, &d, &format!("{post} {gap}"));
            assert!((base - due).abs() < 1e-6, "{post} {gap}: {base}, not {due}");
        }
    }
}

#[test]
fn a_post_at_two_walls_is_named_whatever_the_other_wall_does() {
    let sharp = |right: f64, back: f64| {
        let mut d = beside(Wall::Right, right);
        d.shell.corner = 0.0;
        at(&mut d, 15.1 - right, 13.6 - back);
        d
    };
    // It touches both.
    let d = sharp(0.0, 0.0);
    assert_eq!(names(&d), ["post.NE", "post.NW", "post.SE"]);
    let both = &named(&d)[0];
    assert_eq!(both.title, "Trụ đỡ NE vừa chạm thành phải và thành sau");
    // No figure is enough by itself, and two together are.
    assert!(
        both.message
            .contains("dời bo mạch sang trái ít nhất 0,5 mm")
    );
    assert!(
        both.message
            .contains(" và dời bo mạch ra trước ít nhất 0,5 mm")
    );
    // It is well into one wall and only touches the other.
    for (d, two) in [
        (sharp(-0.5, 0.0), ["post.NE", "post.NW"]),
        (sharp(0.0, -0.5), ["post.NE", "post.SE"]),
    ] {
        assert_eq!(names(&d), two);
        assert!(!taken(&Ctx::new(), &d));
    }
    // Clear of both, cut by both, and one of each.
    for (right, back) in [(1e-5, 1e-5), (-0.5, -0.4), (1e-5, -0.5), (-0.5, 1e-5)] {
        let d = sharp(right, back);
        assert_eq!(names(&d), [""; 0], "{right} {back}");
        read_back(&Ctx::new(), &d, &format!("{right} {back}"));
    }
}

#[test]
fn a_post_of_which_the_wall_leaves_a_sliver_is_named() {
    let ctx = Ctx::new();
    // The right posts all but in the wall: of the 3 across, this much is left in the room.
    let left = |thick: f64| beside(Wall::Right, thick - 3.0);
    let d = left(1.5 * LINEAR);
    assert_eq!(names(&d), ["post.NE", "post.SE"]);
    assert!(touches(&d).iter().all(|t| t.how == How::Sliver));
    assert!(!taken(&ctx, &d));
    for thick in [3.0 * LINEAR, 1e-3] {
        assert_eq!(names(&left(thick)), [""; 0]);
        read_back(&ctx, &left(thick), "a thin post");
    }
    // Cut 0.9 from its middle a post of 3 ends 1.2 to each side along the wall, where 1.5 of the board's
    // edge is 7.5: at 6.3 and 8.7. A side of the opening just beside the first is not one with it.
    let window = |off: f64| {
        let mut d = beside(Wall::Right, -0.6);
        d.opening.width = 2.0 * (6.3 + off);
        d
    };
    assert_eq!(names(&window(5.0 * LINEAR)), ["post.NE", "post.SE"]);
    for off in [0.0, 1e-5, -1e-5, 0.1, -0.1] {
        assert_eq!(names(&window(off)), [""; 0], "{off}");
        read_back(&ctx, &window(off), "a post at the opening's side");
    }
}

#[test]
fn a_finding_says_which_post_and_which_figure_to_change() {
    // The right posts end at 14 + 22.5 = 36.5, where the room of a base 77.8 wide does. The board is
    // to stand 0.5 off: 0.5 to the left, or half a millimetre more on either side of the room.
    let mut d = DockSpec::start();
    d.shell.width = 77.8;
    let e = examine(&Ctx::new(), &d).expect("examined");
    assert!(e.made.is_none(), "told before anything is made");
    assert_eq!(e.status(), "noShape");
    let f = &e.findings[0];
    assert_eq!((f.code, f.severity), ("shape", Severity::Geometry));
    assert_eq!(f.title, "Trụ đỡ NE vừa chạm thành phải");
    assert_eq!(f.elements, [BASE]);
    assert_eq!(f.feature.as_deref(), Some("post.NE"));
    assert_eq!(f.figures, ["mount.x", "shell.width"]);
    assert_eq!((f.value, f.limit), (Some(0.0), Some(0.5)));
    assert_eq!(f.span, Some([[36.5, 7.5, 2.4], [36.5, 7.5, 7.4]]));
    for part in [
        "dời bo mạch sang trái ít nhất 0,5 mm (“Tâm bo mạch, X” tối đa 13,5)",
        "nới vỏ rộng thêm ít nhất 1 mm (“Vỏ, rộng” từ 78,8)",
        "chưa đổi số nào",
    ] {
        assert!(f.message.contains(part), "{}", f.message);
    }
    assert_eq!(names(&d), ["post.NE", "post.SE"]);

    // Across the whole room the board can go nowhere, and only a wider base helps.
    let mut d = board_at(0.0, 0.0);
    d.board.length = 75.2;
    assert_eq!(names(&d).len(), 4);
    let only = ways(&d, |_| true);
    assert_eq!(only.len(), 1);
    assert_eq!((only[0][0].path, only[0][0].to), ("shell.width", 81.0));
}

#[test]
fn what_a_finding_asks_for_is_enough_and_no_more_than_needed() {
    let mut by = Chance(72);
    let mut told = 0;
    for _ in 0..300 {
        let mut d = DockSpec::start();
        d.shell.width = 60.0 + by.below(60.0);
        d.shell.depth = 40.0 + by.below(40.0);
        d.shell.corner = by.below(18.0).max(2.0);
        d.mount.post = 1.0 + by.below(5.0);
        d.rules.min_clearance = by.below(2.0).floor() * by.below(1.0);
        let (sx, sy) = (
            if by.below(2.0) < 1.0 { 1.0 } else { -1.0 },
            if by.below(2.0) < 1.0 { 1.0 } else { -1.0 },
        );
        let room = d.cavity();
        let (far, high) = (room.width / 2.0 - 22.5, room.depth / 2.0 - 9.0);
        let (c, r) = (room.corner, d.mount.post / 2.0);
        match by.below(3.0) as u8 {
            0 => at(&mut d, sx * far, 0.0),
            1 => at(&mut d, 0.0, sy * high),
            _ if c > r => {
                let turn = by.below(PI / 2.0);
                let (x, y) = ((c - r) * turn.cos() - c + r, (c - r) * turn.sin() - c + r);
                at(&mut d, sx * (far + x), sy * (high + y));
            }
            _ => at(&mut d, sx * far, sy * high),
        }
        if touches(&d).is_empty() {
            continue;
        }
        let asked = d.rules.min_clearance.max(1e-3);
        let gaps = |d: &DockSpec| {
            let (m, room) = (&d.mount, d.cavity());
            [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                .map(|(x, y)| room.round_room(m.x + x * 22.5, m.y + y * 9.0, 0.0))
        };
        let near: Vec<usize> = (0..4)
            .filter(|&i| touches(&d).iter().any(|t| t.post == d.posts()[i].0))
            .collect();
        for way in ways(&d, |_| true) {
            let turned = |more: f64| {
                let mut to = d.clone();
                for c in &way {
                    let v = c.to + more * c.by.signum();
                    match c.path {
                        "mount.x" => to.mount.x = v,
                        "mount.y" => to.mount.y = v,
                        "shell.width" => to.shell.width = v,
                        _ => to.shell.depth = v,
                    }
                }
                to
            };
            let clear = |d: &DockSpec| near.iter().all(|&i| gaps(d)[i] >= asked - 1e-9);
            assert!(touches(&turned(0.0)).is_empty() && clear(&turned(0.0)));
            assert!(!clear(&turned(-2e-3)), "{way:?} is more than {d:?} needs");
            told += 1;
        }
    }
    assert!(told > 300, "only {told}");
}

#[test]
fn a_dock_is_refused_before_it_is_made_and_exported_as_soon_as_it_can_be() {
    let ctx = Ctx::new();
    let export = |gap: f64| {
        let mut d = beside(Wall::Right, gap);
        // Both on the board, and under the lid.
        (d.led.x, d.sensor.x) = (-14.0, 5.0);
        d.rules.min_clearance = 0.0;
        let saved = Saved {
            project: "Đèn báo".into(),
            revision: "R1".into(),
            name: "Bản đầu".into(),
            note: String::new(),
            created_at: "2026-12-23T00:00:00Z".into(),
            content_hash: content_hash(&d),
            spec: d,
        };
        package(&ctx, &saved, "2026-12-23T01:00:00Z")
    };
    for gap in [0.0, 0.5 * LINEAR, -0.5 * LINEAR] {
        let Err(PackageError::Blocked(why)) = export(gap) else {
            panic!("{gap} went out");
        };
        let of: Vec<_> = why.iter().map(|f| f.feature.as_deref()).collect();
        assert_eq!(of, [Some("post.NE"), Some("post.SE")]);
    }
    // Two tolerances off it is as good as any other.
    for gap in [2.0 * LINEAR, 10.0 * LINEAR, 1e-3] {
        let made = export(gap).unwrap_or_else(|why| panic!("{gap}: {why:?}"));
        verify(&made.bytes, &ctx).unwrap_or_else(|why| panic!("{gap}: {why:?}"));
    }
}

/// Whatever the review lets through beside a wall is made, written and read back.
#[test]
fn posts_near_the_wall_by_chance_are_refused_or_read_back() {
    let ctx = Ctx::new();
    let mut by = Chance(20_261_226);
    let (mut refused, mut read) = (0, 0);
    while refused + read < 80 {
        let mut d = DockSpec::start();
        d.shell.width = (700.0 + by.below(300.0)).round() / 10.0;
        d.shell.depth = 45.0 + by.below(25.0);
        d.shell.corner = [0.0, 6.0, by.below(16.0)][by.below(3.0) as usize];
        d.shell.wall = (10.0 + by.below(20.0)).round() / 10.0;
        d.mount.post = [3.0, 1.0 + by.below(6.0)][by.below(2.0) as usize];
        let (room, r) = (d.cavity(), d.mount.post / 2.0);
        let (hw, hd, c) = (room.width / 2.0, room.depth / 2.0, room.corner);
        // From half a tolerance to a hundredth of a millimetre, on both sides.
        let gap = LINEAR / 2.0 * 10f64.powf(by.below(5.3));
        let gap = if by.below(2.0) < 1.0 { gap } else { -gap };
        let some = |by: &mut Chance, half: f64| (by.below(2.0) - 1.0) * (half - c - r).max(0.0);
        let (x, y) = match by.below(4.0) as u8 {
            0 => (hw - r - gap, some(&mut by, hd)),
            1 => (some(&mut by, hw), hd - r - gap),
            2 if c > r + 0.1 => {
                let (q, turn) = (c - r - gap, 0.05 + by.below(PI / 2.0 - 0.1));
                (hw - c + q * turn.cos(), hd - c + q * turn.sin())
            }
            _ => (hw - r - gap, hd - r - gap * (0.5 + by.below(3.0))),
        };
        let (sx, sy) = (
            if by.below(2.0) < 1.0 { 1.0 } else { -1.0 },
            if by.below(2.0) < 1.0 { 1.0 } else { -1.0 },
        );
        at(&mut d, sx * (x - 22.5 + r), sy * (y - 9.0 + r));
        let bad = figures(&d);
        if bad
            .iter()
            .any(|f| !f.severity.keeps() && f.feature.is_none())
        {
            continue;
        }
        if bad.iter().all(|f| f.severity.keeps()) {
            read_back(&ctx, &d, &serde_json::to_string(&d).expect("JSON"));
            read += 1;
        } else {
            refused += 1;
        }
    }
    assert!(refused >= 5 && read >= 50, "{refused} and {read}");
}

/// Open since round 7.2, and kept here as it is: the top of a post that the wall cuts, half a
/// tolerance under the rim, makes a solid of which the file has a curve that no dock has. It is not
/// named before it is made, as a post near a wall is; the read of the file stops it. No tolerance is
/// widened for it: what this holds is that it never goes out, and how narrow the band is.
#[test]
fn a_post_top_half_a_tolerance_under_the_rim_is_stopped_when_its_file_is_read() {
    let ctx = Ctx::new();
    let topped = |wall, under: f64| {
        let mut d = beside(wall, -0.3);
        d.mount.standoff = d.shell.height - d.shell.floor - under;
        assert_eq!(names(&d), [""; 0]);
        d
    };
    let read = |d: &DockSpec| {
        let made = dock(&ctx, d).expect("made");
        files_read_back(&ctx, d, &made, "dock").map(|files| files.len())
    };
    for (side, wall, _) in SIDES {
        for under in [4.6e-8, 4.7e-8, 4.8e-8] {
            let why = read(&topped(wall, under)).expect_err("no file of it goes out");
            assert!(
                matches!(&why, Failure::Mismatch { stage, .. } if stage.contains(BASE)),
                "{side} {under}: {why:?}"
            );
        }
        for under in [0.0, 1e-8, 4e-8, 6e-8, LINEAR, 2.0 * LINEAR, 1e-3] {
            let files = read(&topped(wall, under));
            assert_eq!(files.expect("as good as any other"), 3, "{side} {under}");
        }
    }
}
