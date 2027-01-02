//! The dock's solids and what is found of them, against figures worked out by hand.

use std::f64::consts::PI;
use std::io::{Cursor, Read, Write};

use lightdock::build::{
    BASE, BOARD, Dock, ELEMENTS, Element, Failure, LED, LID, PLUG, SENSOR, dock,
};
use lightdock::package::{PackageError, Saved, files_read_back, is_package, package, verify};
use lightdock::posts::touches;
use lightdock::review::{Examined, Facts, examine, slide};
use lightdock::spec::{DockSpec, FIGURES, content_hash, sha256_hex};
use lightdock::step::{assembly, part, verify_assembly, verify_part};
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use springrep::math::{Frame, Vec3};
use springrep::overlap::Body;
use springrep::step::{self, ReadOptions};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

mod chance;

use chance::Chance;

fn changed(change: impl FnOnce(&mut DockSpec)) -> DockSpec {
    let mut d = DockSpec::start();
    change(&mut d);
    d
}

fn seen(d: &DockSpec) -> Examined {
    examine(&Ctx::new(), d).expect("examined")
}

fn made(e: &Examined) -> (&Dock, &Facts) {
    let m = e.made.as_ref().expect("a shape");
    (&m.0, &m.1)
}

fn codes(e: &Examined) -> Vec<(&'static str, Vec<&'static str>)> {
    e.blocking().map(|f| (f.code, f.elements.clone())).collect()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

#[test]
fn the_starting_dock_is_as_drawn_by_hand() {
    let d = DockSpec::start();
    let e = seen(&d);
    assert_eq!((e.status(), e.passes()), ("meetsRules", true));
    let (dock, facts) = made(&e);
    let volume = |id| dock.get(id).measures.volume_mm3;
    // 80 × 50 with corners of 6, less a room of 75.2 × 45.2 with corners of 3.6 above a floor of
    // 2.4, less 14 × 10 through a wall of 2.4, and four posts of 3 across and 5 tall.
    let round = |w: f64, h: f64, r: f64| w * h - (4.0 - PI) * r * r;
    let posts = 4.0 * PI * 1.5 * 1.5 * 5.0;
    let base = round(80.0, 50.0, 6.0) * 26.0 - round(75.2, 45.2, 3.6) * 23.6 - 336.0 + posts;
    near(volume(BASE), base);
    let lip = round(74.6, 44.6, 3.3) - round(71.4, 41.4, 1.7);
    let holes = PI * (3.0 * 3.0 + 2.0 * 2.0);
    near(
        volume(LID),
        (round(80.0, 50.0, 6.0) - holes) * 2.4 + lip * 4.0,
    );
    near(volume(BOARD), 45.0 * 18.0 * 8.0);
    near(volume(PLUG), 30.0 * 12.0 * 8.0);
    near(volume(LED), PI * 6.25 * 12.0);
    near(volume(SENSOR), PI * 6.25 * 9.0);
    // Where each stands: floor 2.4, posts 5, board 8.
    let origin = |id: &str| dock.get(id).at.to_array();
    assert_eq!(origin(BASE), [0.0, 0.0, 0.0]);
    assert_eq!(origin(LID), [0.0, 0.0, 26.0]);
    assert_eq!(origin(BOARD), [14.0, 0.0, 7.4]);
    assert_eq!(origin(PLUG), [36.5, 0.0, 11.4]);
    assert_eq!(origin(LED), [0.0, 0.0, 15.4]);
    assert_eq!(origin(SENSOR), [28.0, 0.0, 15.4]);
    let gap = |a, b| {
        let p = facts.pairs.iter().find(|p| (p.a, p.b) == (a, b));
        p.expect("every pair").gap_mm
    };
    assert_eq!(facts.pairs.len(), ELEMENTS.len() * (ELEMENTS.len() - 1) / 2);
    near(gap(LID, BOARD), 22.0 - 15.4);
    near(gap(LID, LED), 0.5);
    near(gap(LID, SENSOR), 26.0 - 24.4);
    // The plug's lower corner from the post under the board's corner.
    near(gap(BASE, PLUG), 1.5f64.hypot(1.5) - 1.5);
    let side = |id| facts.gaps.iter().find(|g| g.id == id).expect(id).gap_mm;
    near(side("lid_lip"), 0.3);
    near(side("board_wall"), 37.6 - 36.5);
    near(side("plug_opening"), 1.0);
    let clear = facts.ways.iter().all(|w| w.clear && w.hits.is_empty());
    assert!(clear, "{:?}", facts.ways);
}

#[test]
fn a_covered_plug_is_found_by_measuring_and_gone_once_uncovered() {
    // The opening is 8 wide and the plug 12: two strips of 2 × 8 through a wall of 2.4.
    let e = seen(&changed(|d| d.opening.width = 8.0));
    assert_eq!(codes(&e), [("interference", vec![BASE, PLUG])]);
    let f = e.blocking().next().expect("a finding");
    near(f.value.expect("a volume"), 2.0 * 2.0 * 8.0 * 2.4);
    let [lo, hi] = f.span.expect("where it is");
    for (is, want) in lo.iter().chain(&hi).zip([37.6, -6.0, 7.4, 40.0, 6.0, 15.4]) {
        near(*is, want);
    }
    let (_, facts) = made(&e);
    let out = facts
        .ways
        .iter()
        .find(|w| w.id == "plug_out")
        .expect("the way");
    assert!(!out.clear);
    assert_eq!((out.hits[0].element, out.hits[0].after_mm), (BASE, 0.0));
    // Wide enough to pass and not to spare: 0.3 on each side of the 0.5 asked for.
    let e = seen(&changed(|d| d.opening.width = 12.6));
    assert_eq!(codes(&e), [("clearance", vec![BASE, PLUG])]);
    near(
        e.blocking().next().and_then(|f| f.value).expect("a gap"),
        0.3,
    );
    // Put right.
    let e = seen(&changed(|d| d.opening.width = 13.0));
    assert!(e.passes(), "{:?}", codes(&e));
}

#[test]
fn a_lower_shell_runs_into_the_sensor_and_then_the_board() {
    // At 20 the lid lies from 20 to 22.4, with a hole of 4 over a sensor of 5 that reaches 24.4.
    let e = seen(&changed(|d| d.shell.height = 20.0));
    assert_eq!(codes(&e), [("interference", vec![LID, SENSOR])]);
    let shared = PI * (2.5 * 2.5 - 2.0 * 2.0) * 2.4;
    near(
        e.blocking().next().and_then(|f| f.value).expect("a volume"),
        shared,
    );
    // At 19 the lip reaches down to 15, into the board and the plug below 15.4.
    let e = seen(&changed(|d| d.shell.height = 19.0));
    let (_, facts) = made(&e);
    let of = |b| {
        let p = facts.pairs.iter().find(|p| (p.a, p.b) == (LID, b));
        p.and_then(|p| p.shared_mm3).expect("shared room")
    };
    // The lip's right side runs from 35.7 to 37.3; the board ends and the plug begins at 36.5.
    near(of(BOARD), 0.8 * 18.0 * 0.4);
    near(of(PLUG), 0.8 * 12.0 * 0.4);
    let lid = facts
        .ways
        .iter()
        .find(|w| w.id == "lid_off")
        .expect("the way");
    let stops: Vec<&str> = lid.hits.iter().map(|h| h.element).collect();
    assert_eq!(stops, [BOARD, PLUG, SENSOR]);
}

#[test]
fn a_move_stops_at_what_stands_in_its_way_and_at_the_right_distance() {
    let ctx = Ctx::new();
    let made = dock(&ctx, &DockSpec::start()).expect("made");
    let body = |id| Body::new(made.get(id).placed.as_ref().clone()).expect("meshed");
    let lid = body(LID);
    // A shelf 5 above the lid's top, and one beside its way.
    let shelf = |x: f64| {
        let f = Frame::new(Vec3::new(x, 0.0, 28.4 + 5.0), Vec3::Z, Vec3::X).expect("a frame");
        let b = springrep::ctx::primitive::cylinder(&ctx, &f, 10.0, 3.0, "shelf").expect("made");
        Body::new(b).expect("meshed")
    };
    let (over, beside) = (shelf(20.0), shelf(60.0));
    let past = [(BOARD, &over), (PLUG, &beside)];
    let hits = slide(&ctx, &[(LID, &lid)], &past, Vec3::Z, &[]).expect("tried");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].element, BOARD);
    assert!(
        (hits[0].after_mm - 5.0).abs() < 0.05,
        "{}",
        hits[0].after_mm
    );
    // Down, the lid rests on the rim already.
    let base = body(BASE);
    let hits = slide(&ctx, &[(LID, &lid)], &[(BASE, &base)], -Vec3::Z, &[]).expect("tried");
    assert_eq!(hits.len(), 1);
    assert!(hits[0].after_mm < 0.05);
}

#[test]
fn figures_that_make_no_shape_are_told_before_the_kernel_is_asked() {
    let status = |d: &DockSpec| {
        let e = seen(d);
        assert!(e.made.is_none() && !e.passes());
        let first = e.findings[0].figures.first().copied().unwrap_or_default();
        (e.status(), first)
    };
    for (d, want) in [
        (
            changed(|d| d.shell.corner = 25.0),
            ("noShape", "shell.corner"),
        ),
        (
            changed(|d| d.shell.width = 60.0),
            ("noShape", "lid.sensorHole"),
        ),
        (
            changed(|d| d.shell.height = 6.0),
            ("noShape", "lid.lipDepth"),
        ),
        (changed(|d| d.opening.z = 7.0), ("noShape", "opening.y")),
        (changed(|d| d.opening.y = 15.0), ("noShape", "opening.y")),
        (changed(|d| d.sensor.x = -9.0), ("noShape", "lid.ledWindow")),
        (changed(|d| d.mount.post = 9.0), ("noShape", "mount.post")),
        // The right posts end at 14 + 22.5 = 36.5, where the cavity of a base 77.8 wide does.
        (changed(|d| d.shell.width = 77.8), ("noShape", "mount.x")),
        // The floor and the posts come to 12.4 in a base 12 tall.
        (
            changed(|d| {
                (d.shell.height, d.lid.lip_depth, d.mount.standoff) = (12.0, 1.0, 10.0);
                (d.opening.z, d.opening.height) = (7.0, 4.0);
            }),
            ("noShape", "mount.standoff"),
        ),
        (
            changed(|d| d.shell.wall = f64::NAN),
            ("badFigures", "shell.wall"),
        ),
        (
            changed(|d| d.board.length = 0.0),
            ("badFigures", "board.length"),
        ),
        (
            changed(|d| d.rules.source = "x".repeat(161)),
            ("badFigures", "rules.source"),
        ),
    ] {
        assert_eq!(status(&d), want);
    }
    assert_eq!(
        codes(&seen(&changed(|d| d.lid.lip_width = 1.0))),
        [("thinWall", vec![LID])]
    );
    assert_eq!(
        codes(&seen(&changed(|d| d.lid.gap = 0.1))),
        [("clearance", vec![LID, BASE])]
    );
}

#[test]
fn a_board_wider_than_the_base_is_built_and_shown_to_clash() {
    // The posts run into the walls: the solids are still made, and nothing is worked out for them
    // by a formula that no longer holds.
    let d = changed(|d| d.board.width = 48.0);
    assert_eq!(d.base_volume(), None);
    let e = seen(&d);
    let (dock, _) = made(&e);
    assert_eq!(dock.get(BASE).measures.expected_volume_mm3, None);
    assert!(codes(&e).contains(&("interference", vec![BASE, BOARD])));
}

#[test]
fn parts_side_by_side_at_round_figures_share_nothing() {
    // The LED stands in the lid's window with half a millimetre round it, or three and more from
    // the base's wall, however the figures fall on the edges of the solids' meshes.
    for (depth, floor, height) in [(30.0, 2.0, 28.0), (30.1, 2.0, 28.0), (50.0, 2.0, 28.0)] {
        let d = changed(|d| {
            (d.shell.depth, d.shell.floor, d.shell.height) = (depth, floor, height);
            (d.mount.standoff, d.opening.z) = (3.0, 9.0);
        });
        let e = seen(&d);
        assert_eq!(codes(&e), [], "depth {depth}");
        assert!(made(&e).1.ways.iter().all(|w| w.clear));
    }
}

#[test]
fn a_part_that_lies_on_nothing_is_found_by_measuring() {
    // The board stands 77.5 to 122.5 along x and the base ends at 40; the LED and the sensor are
    // where they were, over the base.
    let d = changed(|d| (d.mount.x, d.led.x, d.sensor.x) = (100.0, -114.0, -86.0));
    let e = seen(&d);
    let loose = |a, b| ("loose", vec![a, b]);
    let all = codes(&e);
    for want in [loose(BASE, BOARD), loose(BOARD, LED), loose(BOARD, SENSOR)] {
        assert!(all.contains(&want), "{want:?} is not in {all:?}");
    }
    let f = e.blocking().find(|f| f.elements == [BASE, BOARD]);
    near(f.and_then(|f| f.value).expect("a gap"), 77.5 - 40.0);
    // The plug beside the board: its near side at 16 − 6 = 10, the board's at 9.
    let e = seen(&changed(|d| d.plug.y = 16.0));
    assert!(codes(&e).contains(&loose(BOARD, PLUG)), "{:?}", codes(&e));
    // The LED half over the edge still stands on the board, and that is said.
    let e = seen(&changed(|d| d.led.y = 9.0));
    let said = e.findings.iter().find(|f| f.code == "offBoard");
    assert!(said.expect("said").message.contains("2,5 mm"));
    assert!(!codes(&e).iter().any(|c| c.0 == "loose"));
}

#[test]
fn a_corner_as_round_as_the_wall_and_the_gap_are_thick_is_sharp_within() {
    // 2.7 − 2.4 − 0.3 is 1.1e-16 in floating point, and no arc.
    for corner in [2.7, 2.7 + 1e-4, 2.8] {
        let d = changed(|d| d.shell.corner = corner);
        let e = seen(&d);
        assert!(e.passes(), "{corner}: {:?}", codes(&e));
    }
    assert_eq!(changed(|d| d.shell.corner = 2.7).lip().corner, 0.0);
}

#[test]
fn a_plug_that_touches_the_wall_from_within_cannot_come_out() {
    // It ends where the wall begins, at 36.5 + 1.1 = 37.6, and is wider than the opening.
    let d = changed(|d| {
        (d.rules.min_clearance, d.plug.reach, d.plug.width) = (0.0, 1.1, 20.0);
    });
    let e = seen(&d);
    assert_eq!(codes(&e), [("wayBlocked", vec![PLUG, BASE])]);
}

#[test]
fn a_wall_ends_the_posts_it_meets() {
    let base = |width: f64| {
        let d = changed(|d| d.shell.width = width);
        let e = seen(&d);
        let (dock, _) = made(&e);
        let m = dock.get(BASE).measures.clone();
        assert_eq!((m.bbox_min[0], m.bbox_max[0]), (-width / 2.0, width / 2.0));
        (d, m.volume_mm3)
    };
    let free = |d: &DockSpec, posts: f64| {
        let s = &d.shell;
        d.outside().area() * s.height
            - d.cavity().area() * (s.height - s.floor)
            - s.wall * d.opening.width * d.opening.height
            + posts
    };
    let round = PI * 1.5 * 1.5;
    // The two right posts have their middles at 14 + 22.5 − 1.5 = 35. At 70 wide the wall begins at
    // 32.6: neither has anything left within.
    let (d, v) = base(70.0);
    assert_eq!(d.base_volume(), Some(free(&d, 2.0 * round * 5.0)));
    assert!((v - free(&d, 2.0 * round * 5.0)).abs() < 1e-6);
    // At 75.8 it begins at 35.5 and takes the part of each circle past half a millimetre.
    let (d, v) = base(75.8);
    assert_eq!(d.base_volume(), None);
    let taken = 1.5f64.powi(2) * (0.5f64 / 1.5).acos() - 0.5 * (1.5f64.powi(2) - 0.25).sqrt();
    let want = free(&d, (4.0 * round - 2.0 * taken) * 5.0);
    assert!((v - want).abs() < 1e-6, "{v} against {want}");
    // And all along as the wall comes through them, with a round corner of the cavity too.
    // Narrower than 69 the lid's lip would meet the sensor's hole.
    for k in 0..20 {
        base(69.0 + 0.56 * f64::from(k));
    }
}

#[test]
fn unmeasured_parts_and_sample_rules_are_always_told() {
    let has = |d: &DockSpec, code: &str| seen(d).findings.iter().any(|f| f.code == code);
    let d = DockSpec::start();
    assert!(has(&d, "notMeasured") && has(&d, "sampleRules"));
    let all = changed(|d| {
        d.measured.board = true;
        d.measured.plug = true;
        d.measured.led = true;
        d.measured.sensor = true;
        d.rules.sample = false;
    });
    assert!(!has(&all, "notMeasured") && !has(&all, "sampleRules"));
    let one = changed(|d| d.measured.board = true);
    let e = seen(&one);
    let f = e
        .findings
        .iter()
        .find(|f| f.code == "notMeasured")
        .expect("told");
    assert_eq!(f.elements, [PLUG, LED, SENSOR]);
}

#[test]
fn every_file_reads_back_as_the_part_it_is_for_and_no_other() {
    let ctx = Ctx::new();
    let d = DockSpec::start();
    let made = dock(&ctx, &d).expect("made");
    let base = part(&ctx, made.get(BASE)).expect("written");
    let lid = part(&ctx, made.get(LID)).expect("written");
    for (id, text) in [(BASE, &base), (LID, &lid)] {
        let back = verify_part(&ctx, text.as_bytes(), &d, made.get(id)).expect("agrees");
        assert!(back.largest_deviation_mm <= 1e-6);
    }
    let mismatch = |r: Result<_, Failure>| matches!(r, Err(Failure::Mismatch { .. }));
    assert!(mismatch(verify_part(
        &ctx,
        base.as_bytes(),
        &d,
        made.get(LID)
    )));
    // The window a tenth to the side leaves the volume and the box as they were.
    let moved = changed(|d| d.led.x += 0.1);
    let other = dock(&ctx, &moved).expect("made");
    assert!(mismatch(verify_part(
        &ctx,
        lid.as_bytes(),
        &moved,
        other.get(LID)
    )));
    let whole = assembly(&ctx, &d, &made, "LightDock").expect("written");
    let held = |text: &str, d, made| verify_assembly(&ctx, text.as_bytes(), d, made, "LightDock");
    let back = held(&whole, &d, &made).expect("agrees");
    assert_eq!(back.solids, 6);
    assert!(whole.contains("illustrative envelope, not measured"));
    assert!(held(&whole, &moved, &other).is_err());
    assert!(held(&lid, &d, &made).is_err());
}

/// Whatever the figures are, the files of a dock that can be made are found to be of it: reading back
/// is strict of what is changed, not of what is odd.
#[test]
fn docks_of_many_figures_read_back_as_they_were_made() {
    const DOCKS: usize = 40;
    let ctx = Ctx::new();
    let read = |d: &DockSpec, made: &Dock| {
        let back = files_read_back(&ctx, d, made, "dock");
        assert_eq!(back.unwrap_or_else(|why| panic!("{why:?}: {d:?}")).len(), 3);
    };
    // Posts that run into the wall end in one plane with the opening's lower side, where the face
    // has the names of both.
    let d = changed(|d| {
        d.shell.width = 71.4;
        d.shell.wall = 1.0;
        d.mount.standoff = 4.0;
        d.mount.y = -1.0;
    });
    let made = dock(&ctx, &d).expect("made");
    let base = &made.get(BASE).part;
    assert!(base.face_ids().any(|f| base.face(f).names.len() == 2));
    read(&d, &made);

    let mut by = Chance(20_261_225);
    let (mut all, mut tried) = (0, 0);
    while all < DOCKS {
        tried += 1;
        assert!(tried < 3 * DOCKS, "only {all} of {tried} can be made");
        let mut v = serde_json::to_value(DockSpec::start()).expect("JSON");
        for (path, _, (low, high)) in FIGURES {
            let (group, name) = path.split_once('.').expect("a path");
            if by.below(1.0) < 0.4 {
                let to = by.near(v[group][name].as_f64().expect("a figure"));
                v[group][name] = json!(to.clamp(low, high));
            }
        }
        if by.below(4.0) < 1.0 {
            v["shell"]["corner"] = json!(0.0);
        }
        let d: DockSpec = serde_json::from_value(v).expect("a dock");
        let Ok(made) = dock(&ctx, &d) else { continue };
        // A post that only just touches a wall is a solid the kernel makes and does not take back,
        // which its figures tell beforehand.
        let taken = |e: &Element| {
            let text = part(&ctx, e).expect("written");
            let options = ReadOptions::default().strict(true);
            let file = step::read_with(text.as_bytes(), "step", &options);
            file.expect("it reads").rejected.is_empty()
        };
        if made.elements.iter().all(taken) {
            read(&d, &made);
            all += 1;
        } else {
            assert!(!touches(&d).is_empty(), "not told of {d:?}");
        }
    }
}

fn saved(d: DockSpec) -> Saved {
    Saved {
        project: "Đèn báo".into(),
        revision: "R1".into(),
        name: "Bản đầu".into(),
        note: String::new(),
        created_at: "2026-12-23T00:00:00Z".into(),
        content_hash: content_hash(&d),
        spec: d,
    }
}

const NOW: &str = "2026-12-23T01:00:00Z";

#[test]
fn a_package_holds_what_it_says_and_is_the_same_each_time() {
    let ctx = Ctx::new();
    let s = saved(DockSpec::start());
    let one = package(&ctx, &s, NOW).expect("packed");
    let two = package(&ctx, &s, NOW).expect("packed");
    assert_eq!(one.bytes, two.bytes);
    assert!(is_package(&one.bytes) && !is_package(b"PK"));
    let back = verify(&one.bytes, &ctx).expect("whole");
    assert_eq!(back.saved, s);
    let holds: Vec<&str> = back.read_back.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(holds, [BASE, LID, "assembly"]);
    // A letter changed in any file is noticed, though the archive is whole again around it.
    let files = unpacked(&one.bytes);
    assert_eq!(files.len(), one.manifest.files.len() + 1);
    assert!(verify(&packed(&files), &ctx).is_ok());
    for k in 0..files.len() {
        let mut other = files.clone();
        let (name, data) = &mut other[k];
        let at = match name.as_str() {
            // What the manifest says a file is, not when it was made.
            "manifest.json" => {
                let sum = one.manifest.files[0].sha256.as_bytes();
                let found = data.windows(sum.len()).position(|w| w == sum);
                found.expect("a checksum")
            }
            _ => data.len() / 2,
        };
        data[at] = if data[at] == b'0' { b'1' } else { b'0' };
        assert!(verify(&packed(&other), &ctx).is_err(), "{}", other[k].0);
    }
    // A bit turned over anywhere in the archive is noticed, or it is one that says nothing of what
    // is in it, such as the hour of an entry.
    for k in (0..one.bytes.len()).step_by(one.bytes.len() / 40) {
        let mut b = one.bytes.clone();
        b[k] ^= 1;
        if let Ok(o) = verify(&b, &ctx) {
            assert_eq!((o.manifest, o.saved), (back.manifest.clone(), s.clone()));
        }
    }
}

/// `one` with `file` altered and every checksum put right again.
fn altered(one: &[u8], file: &str, change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut files = unpacked(one);
    let mut whole = |name: &str, change: &mut dyn FnMut(&mut Value)| {
        let data = files.iter_mut().find(|f| f.0 == name).expect("a file");
        let mut v = serde_json::from_slice(&data.1).expect("JSON");
        change(&mut v);
        data.1 = serde_json::to_vec(&v).expect("JSON");
        data.1.clone()
    };
    let mut change = Some(change);
    let new = whole(file, &mut |v| change.take().expect("once")(v));
    whole("manifest.json", &mut |m| {
        let all = m["files"].as_array_mut().expect("files");
        let entry = all.iter_mut().find(|f| f["path"] == file);
        let entry = entry.expect("it is listed");
        entry["bytes"] = json!(new.len());
        entry["sha256"] = json!(sha256_hex(&new));
    });
    packed(&files)
}

fn nudged(v: &mut Value) {
    match v {
        Value::Number(n) if n.is_f64() => {
            let x = n.as_f64().expect("a number");
            *v = json!(x * (1.0 + 1e-13) + 1e-13);
        }
        Value::Array(all) => all.iter_mut().for_each(nudged),
        Value::Object(all) => all.values_mut().for_each(nudged),
        _ => {}
    }
}

#[test]
fn a_package_from_a_machine_that_rounds_otherwise_is_whole_and_an_altered_one_is_not() {
    let ctx = Ctx::new();
    let s = saved(DockSpec::start());
    let one = package(&ctx, &s, NOW).expect("packed").bytes;
    for file in ["elements.json", "review.json"] {
        let other = altered(&one, file, nudged);
        assert!(verify(&other, &ctx).is_ok(), "{file}");
    }
    // The lip runs along the wall, 0.3 from it all the way: on its straight right side too.
    let elsewhere = altered(&one, "review.json", |v| {
        let gap = &mut v["gaps"][0];
        assert_eq!(gap["id"], "lid_lip");
        let far = gap["gapMm"].as_f64().expect("a gap");
        gap["span"] = json!([[37.3, 1.0, 26.0], [37.3 + far, 1.0, 26.0]]);
    });
    assert!(verify(&elsewhere, &ctx).is_ok());

    type Change = fn(&mut Value);
    let lies: [(&str, Change); 9] = [
        ("elements.json", |v| {
            let x = &mut v["elements"][0]["measures"]["volumeMm3"];
            *x = json!(x.as_f64().expect("a volume") * (1.0 + 1e-8));
        }),
        ("elements.json", |v| {
            v["elements"][0]["measures"]["faces"] = json!(30)
        }),
        ("elements.json", |v| {
            v["elements"][2]["size"] = json!("measured")
        }),
        ("elements.json", |v| {
            v["elements"].as_array_mut().expect("elements").pop();
        }),
        ("review.json", |v| {
            let x = &mut v["gaps"][0]["gapMm"];
            *x = json!(x.as_f64().expect("a gap") + 1e-4);
        }),
        ("review.json", |v| v["gaps"][0]["span"][1][2] = json!(25.0)),
        ("review.json", |v| v["gaps"][0]["span"] = json!("gần")),
        ("review.json", |v| v["findings"] = json!([])),
        ("review.json", |v| v["ways"][0]["note"] = json!("đủ bền")),
    ];
    for (k, (file, lie)) in lies.into_iter().enumerate() {
        let why = verify(&altered(&one, file, lie), &ctx).expect_err("a lie");
        assert!(why.len() == 1 && why[0].starts_with(file), "{k}: {why:?}");
    }
}

#[test]
fn what_the_manifest_of_a_package_says_is_found_out_again() {
    let ctx = Ctx::new();
    let one = package(&ctx, &saved(DockSpec::start()), NOW).expect("packed");
    // Its checksums cover every other file, and none covers it.
    let with = |change: &dyn Fn(&mut Value)| {
        let mut files = unpacked(&one.bytes);
        let m = files.iter_mut().find(|f| f.0 == "manifest.json");
        let m = m.expect("a manifest");
        let mut v = serde_json::from_slice(&m.1).expect("JSON");
        change(&mut v);
        m.1 = serde_json::to_vec(&v).expect("JSON");
        packed(&files)
    };
    assert!(verify(&with(&|_| {}), &ctx).is_ok());
    type Change = fn(&mut Value);
    let lies: [(&str, Change); 9] = [
        ("statement", |m| m["statement"] = json!("In được.")),
        ("unit", |m| m["unit"] = json!("inch")),
        ("cautions", |m| m["cautions"] = json!([])),
        ("not checked", |m| m["notChecked"] = json!([])),
        ("deviation", |m| m["largestDeviationMm"] = json!(0.5)),
        ("length", |m| m["lengthToleranceMm"] = json!(1.0)),
        ("volume", |m| m["volumeToleranceRelative"] = json!(1e-3)),
        ("a file twice", |m| {
            let f = m["files"][0].clone();
            m["files"].as_array_mut().expect("files").push(f);
        }),
        ("a STEP file of nothing", |m| {
            m["files"][0]["holds"] = json!(null)
        }),
    ];
    for (what, lie) in lies {
        assert!(verify(&with(&lie), &ctx).is_err(), "{what}");
    }
}

fn unpacked(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = ZipArchive::new(Cursor::new(bytes)).expect("a ZIP");
    let count = z.len();
    let read = |k| {
        let mut f = z.by_index(k).expect("it is there");
        let name = f.name().expect("a name").into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).expect("it unpacks");
        (name, data)
    };
    (0..count).map(read).collect()
}

fn packed(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        z.start_file(name.as_str(), SimpleFileOptions::default())
            .expect("a file");
        z.write_all(data).expect("written");
    }
    z.finish().expect("a ZIP").into_inner()
}

#[test]
fn what_breaks_a_rule_is_not_packed() {
    let ctx = Ctx::new();
    let bad = saved(changed(|d| d.opening.width = 8.0));
    match package(&ctx, &bad, NOW) {
        Err(PackageError::Blocked(f)) => assert_eq!(f[0].code, "interference"),
        other => panic!("{other:?}"),
    }
    let mut altered = saved(DockSpec::start());
    altered.spec.shell.height = 30.0;
    let e = package(&ctx, &altered, NOW);
    assert!(matches!(e, Err(PackageError::Altered)));
}

#[test]
fn work_that_is_stopped_says_so() {
    let ctx = Ctx::new();
    ctx.cancel();
    let e = examine(&ctx, &DockSpec::start());
    assert_eq!(e.err(), Some(Failure::Canceled));
}
