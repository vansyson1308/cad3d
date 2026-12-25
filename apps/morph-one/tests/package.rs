//! What is handed over of a digit, against positions worked out here by hand: a bar that has turned
//! by an angle, and which way round.

use lightdock::archive::{FileEntry, MANIFEST, Packed, Unpacked, listed, zipped};
use morph_one::build::{Digit, Failure, TRAY, digit};
use morph_one::package::{PackageError, REFERENCE, Saved, is_package, package, verify};
use morph_one::review::examine;
use morph_one::spec::{DigitSpec, SEGMENTS, content_hash};
use morph_one::stand::{Side, Stand};
use morph_one::step::{BAR, assembly, part, verify_assembly, verify_part};
use morph_one::trace;
use serde_json::{Value, json};
use springrep::{ctx::Ctx, math::Vec3, measure, step, topo::Brep};

#[path = "../../lightdock/tests/chance/mod.rs"]
mod chance;

use chance::Chance;

const UP: &[u8] = include_bytes!("contracts/segment-trace-v1/fixture-0-9-0.json");

fn with(change: impl FnOnce(&mut DigitSpec)) -> DigitSpec {
    let mut d = DigitSpec::start();
    change(&mut d);
    d
}

fn made(d: &DigitSpec) -> Digit {
    digit(&Ctx::new(), d).expect("made")
}

/// Stopped `turn` degrees on the way from `before` to `mask`.
fn stopped(before: u8, mask: u8, turn: f64) -> Stand {
    Stand {
        before,
        turn_degrees: turn,
        ..Stand::rest(mask)
    }
}

/// The body called `id` in a STEP file of the whole, and its colour.
fn body(text: &str, id: &str) -> (Brep, [f64; 3], String) {
    let file = step::read(text.as_bytes(), "digit").expect("it reads");
    let k = file.bodies.iter().position(|b| b.instance == [id]);
    let k = k.unwrap_or_else(|| panic!("no {id}"));
    let b = &file.bodies[k];
    let colour = b.colour.expect("a colour");
    (file.body(k).0, colour, b.name.clone().expect("a name"))
}

fn has(b: &Brep, p: [f64; 3]) -> bool {
    let p = Vec3::new(p[0], p[1], p[2]);
    b.vertex_ids()
        .any(|v| (b.vertex(v).point - p).norm() < 1e-9)
}

#[test]
fn every_bar_stands_in_the_file_at_its_own_angle_and_the_right_way_round() {
    let (ctx, d) = (Ctx::new(), DigitSpec::start());
    // From 8 to 1 by 60°: b and c stay, the others turn from their light side.
    let s = stopped(127, 6, 60.0);
    assert_eq!(s.angles(), [60.0, 0.0, 0.0, 60.0, 60.0, 60.0, 60.0]);
    let text = assembly(&ctx, &d, &made(&d), &s, "digit").expect("written");
    // 40 long and 3,6 from each corner: the digit is a grid of 47,2. The widest edges of a bar are
    // 15 from its middle, for its tips are pointed at 45° and it is 10 wide.
    let (c, sn) = (0.5, 3f64.sqrt() / 2.0);
    let (a, colour, name) = body(&text, "a");
    // Turned about +x, what was up comes to the reader: (y, z) to (y c - z s, y s + z c).
    assert!(has(
        &a,
        [15.0, 47.2 + 5.0 * c - 3.0 * sn, 5.0 * sn + 3.0 * c]
    ));
    assert!(!has(
        &a,
        [15.0, 47.2 + 5.0 * c + 3.0 * sn, 3.0 * c - 5.0 * sn]
    ));
    assert!((measure::volume(&a) - 2100.0).abs() < 1e-6);
    assert_eq!(name, "a (60 deg, light side out)");
    assert!(colour[0] > 0.9 && colour[2] < 0.2, "{colour:?}");
    // f lies along y: turned about +y, what was to the left comes to the reader.
    let (f, ..) = body(&text, "f");
    let (x, z) = (-5.0, 3.0);
    assert!(has(
        &f,
        [-23.6 + x * c + z * sn, 23.6 + 15.0, z * c - x * sn]
    ));
    // At rest, on: as drawn. One corner of b is 5 right of its axis.
    let (b, _, name) = body(&text, "b");
    assert!(has(&b, [23.6 + 5.0, 23.6 + 15.0, 3.0]));
    assert_eq!(name, "b (0 deg, light side out)");
    let (tray, ..) = body(&text, TRAY);
    // 2,4 of wall round 60,4 by 107,6; 7 from the axes to the floor, and 2,4 of floor.
    assert!(has(&tray, [32.6, 56.2, -9.4]));
}

#[test]
fn a_bar_that_is_off_is_told_from_one_that_is_on_though_the_solid_is_the_same() {
    let (ctx, d) = (Ctx::new(), DigitSpec::start());
    let made = made(&d);
    let write = |s: &Stand| assembly(&ctx, &d, &made, s, "digit").expect("written");
    let (eight, one) = (Stand::rest(127), Stand::rest(6));
    let text = write(&one);
    let ((_, on, _), (_, off, name)) = (body(&text, "b"), body(&text, "a"));
    assert!(on[0] > 0.9 && off[0] < 0.3, "{on:?} {off:?}");
    assert_eq!(name, "a (180 deg, dark side out)");
    assert!(verify_assembly(&ctx, text.as_bytes(), &d, &made, &one, "digit").is_ok());
    for other in [eight, stopped(6, 127, 1e-7), stopped(6, 7, 180.0)] {
        let back = verify_assembly(&ctx, text.as_bytes(), &d, &made, &other, "digit");
        assert!(matches!(back, Err(Failure::Mismatch { .. })), "{other:?}");
    }
    let edge = stopped(0, 127, 90.0);
    assert!((0..7).all(|k| Side::at(edge.angles()[k]) == Side::Edge));
    let text = write(&edge);
    assert_eq!(body(&text, "g").2, "g (90 deg, on edge)");
    let back = verify_assembly(&ctx, text.as_bytes(), &d, &made, &edge, "digit").expect("agrees");
    assert_eq!(back.solids, 8);
}

#[test]
fn a_bar_of_the_other_colour_is_not_taken_though_it_lies_and_is_named_right() {
    let (ctx, d) = (Ctx::new(), DigitSpec::start());
    let s = Stand::rest(6);
    let made = made(&d);
    let text = assembly(&ctx, &d, &made, &s, "digit").expect("written");
    let held = |text: &str| verify_assembly(&ctx, text.as_bytes(), &d, &made, &s, "digit");
    assert!(held(&text).is_ok());
    // The two sides' colours, exchanged in the file.
    let (on, off) = (body(&text, "b").1, body(&text, "a").1);
    let list = |c: [f64; 3]| {
        let mut lines = text.lines().filter(|l| l.contains("COLOUR_RGB"));
        let of = |l: &str| {
            let (_, all) = l.split_once("'',").expect("a name");
            let (all, _) = all.split_once(')').expect("an end");
            all.to_string()
        };
        let same = |all: &String| {
            let v = all.split(',').map(|x| x.trim().parse::<f64>());
            v.zip(c).all(|(a, b)| a.is_ok_and(|a| (a - b).abs() < 1e-9))
        };
        lines
            .find_map(|l| Some(of(l)).filter(same))
            .expect("it is there")
    };
    let (on, off) = (list(on), list(off));
    let swapped = text.replace(&on, "@").replace(&off, &on).replace('@', &off);
    assert_ne!(swapped, text);
    let Err(Failure::Mismatch { reasons, .. }) = held(&swapped) else {
        panic!("taken")
    };
    assert!(reasons.iter().all(|r| r.contains("màu")), "{reasons:?}");
    assert_eq!(reasons.len(), 7);
}

#[test]
fn an_angle_of_any_length_makes_a_name_a_folder_can_hold() {
    let ctx = Ctx::new();
    let d = saved(DigitSpec::start());
    for (turn, tag) in [
        (1e-250, "0deg"),
        (59.036_243_467_926_48, "59.036deg"),
        (179.999_999, "180deg"),
    ] {
        let s = stopped(127, 0, turn);
        let one = package(&ctx, &d, &s, NOW).expect("packed");
        assert_eq!(one.file_name, format!("Chu-so_R1_mask127-0_{tag}.zip"));
        // The name rounds; what is inside does not.
        let back = verify(&one.bytes, &ctx).expect("whole");
        assert_eq!(back.manifest.stand, s);
    }
}

#[test]
fn a_file_is_of_the_part_it_says_and_of_no_other() {
    let (ctx, d) = (Ctx::new(), DigitSpec::start());
    let made = made(&d);
    let bar = part(&ctx, &made, BAR).expect("written");
    let tray = part(&ctx, &made, TRAY).expect("written");
    let read = |text: &str, d: &DigitSpec, id: &str| {
        let made = digit(&ctx, d).expect("made");
        verify_part(&ctx, text.as_bytes(), d, &made, id)
    };
    for (id, text) in [(BAR, &bar), (TRAY, &tray)] {
        let back = read(text, &d, id).expect("agrees");
        assert_eq!(back.solids, 1);
        assert!(back.largest_deviation_mm < 1e-9);
    }
    assert!(read(&bar, &d, TRAY).is_err());
    assert!(read(&tray, &d, BAR).is_err());
    // Wider by a tenth and thinner to match, the volume of the tray's floor is what it was.
    assert!(read(&bar, &with(|d| d.bar.length += 1e-4), BAR).is_err());
    assert!(read(&tray, &with(|d| d.tray.depth += 1e-4), TRAY).is_err());
}

/// Whatever the figures and the angle are, the files of a digit are found to be of it.
#[test]
fn digits_of_many_figures_read_back_as_they_were_made() {
    let ctx = Ctx::new();
    let mut by = Chance(20_261_225);
    for _ in 0..40 {
        let d = with(|d| {
            let (b, t) = (&mut d.bar, &mut d.tray);
            let bar = [&mut b.length, &mut b.width, &mut b.thickness, &mut b.gap];
            let tray = [&mut t.side, &mut t.depth, &mut t.wall, &mut t.floor];
            for v in bar.into_iter().chain(tray) {
                *v = by.near(*v).max(1.0);
            }
        });
        let turn = match by.below(4.0) as u8 {
            0 => 90.0,
            1 => by.below(180.0).round(),
            _ => by.below(180.0),
        };
        let s = stopped(by.below(128.0) as u8, by.below(128.0) as u8, turn);
        let made = made(&d);
        let whole = assembly(&ctx, &d, &made, &s, "digit").expect("written");
        let back = verify_assembly(&ctx, whole.as_bytes(), &d, &made, &s, "digit");
        assert!(back.is_ok(), "{back:?}: {s:?} {d:?}");
        for id in [BAR, TRAY] {
            let text = part(&ctx, &made, id).expect("written");
            let back = verify_part(&ctx, text.as_bytes(), &d, &made, id);
            assert!(back.is_ok(), "{back:?}: {id} {d:?}");
        }
    }
}

fn saved(d: DigitSpec) -> Saved {
    Saved {
        project: "Chữ số".into(),
        revision: "R1".into(),
        name: "Bản đầu".into(),
        note: String::new(),
        created_at: "2026-12-24T00:00:00Z".into(),
        content_hash: content_hash(&d),
        spec: d,
    }
}

const NOW: &str = "2026-12-24T01:00:00Z";

/// The files of a package and its manifest.
fn opened(bytes: &[u8]) -> (Vec<Packed>, Value) {
    let files = Unpacked::new(bytes).expect("a ZIP");
    let m: Value = files.json(MANIFEST).expect("a manifest");
    let entries: Vec<FileEntry> = serde_json::from_value(m["files"].clone()).expect("entries");
    let one = |f: FileEntry| {
        let data = files.get(&f.path).expect("it is there").to_vec();
        (f.path, f.holds, data)
    };
    (entries.into_iter().map(one).collect(), m)
}

#[test]
fn a_package_says_of_each_bar_how_it_stands_and_what_was_checked() {
    let ctx = Ctx::new();
    let t = trace::read(UP).expect("a trace");
    // The second sample is a 1 after a 0: a, d, e and f go dark, 45° on their way.
    let sha = "ab".repeat(32);
    let s = Stand::of(&trace::name(&sha), &sha, &t, 2, 45.0).expect("a sample");
    assert_eq!((s.before, s.mask), (63, 6));
    let one = package(&ctx, &saved(DigitSpec::start()), &s, NOW).expect("packed");
    let two = package(&ctx, &saved(DigitSpec::start()), &s, NOW).expect("packed");
    assert_eq!(one.bytes, two.bytes);
    assert_eq!(one.file_name, "Chu-so_R1_mask63-6_45deg.zip");
    assert!(is_package(&one.bytes) && !is_package(b"PK"));
    let back = verify(&one.bytes, &ctx).expect("whole");
    assert_eq!(back.saved, saved(DigitSpec::start()));
    let holds: Vec<&str> = back.read_back.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(holds, [BAR, TRAY, "assembly"]);

    let m = one.manifest;
    assert_eq!((m.unit.as_str(), m.label.as_str()), ("mm", REFERENCE));
    let of = m.stand.of.as_ref().expect("from a sample");
    assert_eq!((of.sample, of.digit), (2, 1));
    let bars = m.elements.as_array().expect("elements");
    let ids: Vec<&str> = bars.iter().filter_map(|b| b["id"].as_str()).collect();
    assert_eq!(ids[..7], SEGMENTS);
    assert_eq!(ids[7..], [TRAY]);
    let told = |k: usize, name: &str| bars[k][name].clone();
    let angles: Vec<Value> = (0..7).map(|k| told(k, "angleDegrees")).collect();
    // g was dark at 0 and stays so.
    let turned = [45.0, 0.0, 0.0, 45.0, 45.0, 45.0, 180.0].map(|a| json!(a));
    assert_eq!(angles, turned);
    // Off as the pins have it, though its light side is still the one to be seen.
    assert_eq!(
        (told(0, "on"), told(0, "sideToReader"), told(0, "pin")),
        (json!(false), json!("light"), json!("PD2"))
    );
    assert_eq!(told(2, "on"), json!(true));
    let kinds = m.checks.as_array().expect("checks");
    let of = |kind: &str| kinds.iter().find(|c| c["kind"] == kind).expect("a check");
    assert_eq!(of("steps")["stepDegrees"], 5.0);
    // Beside a bar lying along the wall there is 1,6 at rest. At 60°, the step nearest the angle
    // its corner reaches the furthest at, 5 sin + 3 cos of its 5 + 1,6 are taken.
    let reached = 5.0 * 3f64.sqrt() / 2.0 + 1.5;
    let least = of("steps")["leastGapMm"].as_f64().expect("a gap");
    assert!((least - (6.6 - reached)).abs() < 1e-9, "{least}");
    assert_eq!(
        of("stand")["covers"].as_str().map(|c| c.contains("một")),
        Some(true)
    );
    assert!(!m.not_checked.is_empty());
}

#[test]
fn a_package_with_anything_changed_is_not_taken() {
    let ctx = Ctx::new();
    let s = Stand::rest(127);
    let one = package(&ctx, &saved(DigitSpec::start()), &s, NOW).expect("packed");
    let (files, manifest) = opened(&one.bytes);
    let again = |files: &[Packed], m: &Value| zipped(files, m).expect("a ZIP");
    assert!(verify(&again(&files, &manifest), &ctx).is_ok());
    for k in 0..files.len() {
        let mut other = files.clone();
        let half = other[k].2.len() / 2;
        other[k].2[half] ^= 1;
        let why = verify(&again(&other, &manifest), &ctx).expect_err("altered");
        assert!(why[0].contains(&files[k].0), "{why:?}");
    }
    // The manifest has no checksum: what it says is found out again.
    type Change = fn(&mut Value);
    let sample = |sha: &str, digit: u8, n: usize| json!({ "trace": "s-0a0a0a0a0a0a0a0a", "sha256": sha, "source": "fixture", "sample": n, "digit": digit });
    let whole = "0a".repeat(32);
    let mut named = manifest.clone();
    named["stand"]["of"] = sample(&whole, 9, 1);
    assert!(verify(&again(&files, &named), &ctx).is_ok());
    for of in [
        sample("abc", 8, 1),
        sample(&"é".repeat(32), 8, 1),
        sample(&whole.to_uppercase(), 8, 1),
        sample(&whole, 10, 1),
        sample(&whole, 8, 0),
        sample(&whole, 8, 25),
        sample(&"0b".repeat(32), 8, 1),
    ] {
        named["stand"]["of"] = of.clone();
        assert!(verify(&again(&files, &named), &ctx).is_err(), "{of}");
    }
    let lies: [(&str, Change); 13] = [
        ("statement", |m| m["statement"] = json!("In được.")),
        ("length", |m| m["lengthToleranceMm"] = json!(1.0)),
        ("volume", |m| m["volumeToleranceRelative"] = json!(1e-3)),
        ("angle", |m| m["elements"][0]["angleDegrees"] = json!(180.0)),
        ("state", |m| m["elements"][1]["on"] = json!(false)),
        ("name", |m| m["elements"][2]["id"] = json!("h")),
        ("label", |m| m["label"] = json!("Bản để in")),
        ("unit", |m| m["unit"] = json!("inch")),
        ("covers", |m| {
            m["checks"][1]["covers"] = json!("Mọi góc đều hở.")
        }),
        ("least gap", |m| m["checks"][1]["leastGapMm"] = json!(2.0)),
        ("not checked", |m| m["notChecked"] = json!([])),
        ("stand", |m| m["stand"]["mask"] = json!(63)),
        ("no stand", |m| m["stand"]["turnDegrees"] = json!(200.0)),
    ];
    for (what, lie) in lies {
        let mut m = manifest.clone();
        lie(&mut m);
        assert!(verify(&again(&files, &m), &ctx).is_err(), "{what}");
    }
    // More than belongs in it, though the manifest lists it all.
    let bar = files[0].clone();
    for (name, holds, why) in [
        ("thêm.txt", None, "không thuộc gói này"),
        ("Chu-so_khác.step", Some("other"), "không thuộc gói này"),
        ("Chu-so_bar-2.step", Some(BAR), "đúng một tệp STEP của bar"),
        ("project.json", None, "đúng một tệp project.json"),
    ] {
        let mut more = manifest.clone();
        let extra: Packed = (name.into(), holds.map(String::from), bar.2.clone());
        let list = more["files"].as_array_mut().expect("files");
        list.push(json!(listed(std::slice::from_ref(&extra))[0]));
        let mut all = files.clone();
        if name != "project.json" {
            all.push(extra);
        }
        let said = verify(&again(&all, &more), &ctx).expect_err(name).join(" ");
        assert!(said.contains(why), "{name}: {said}");
    }
    // The file of another stand under this one's name, with every checksum put right.
    let d = DigitSpec::start();
    let other = assembly(&ctx, &d, &made(&d), &Stand::rest(6), "Chu-so_R1_mask127");
    let other = other.expect("written");
    let mut swapped = files;
    let k = swapped
        .iter()
        .position(|f| f.1.as_deref() == Some("assembly"));
    swapped[k.expect("the whole")].2 = other.into_bytes();
    let mut m = manifest;
    m["files"] = json!(listed(&swapped));
    let why = verify(&again(&swapped, &m), &ctx).expect_err("another stand");
    assert!(why[0].contains("cả cụm"), "{why:?}");
}

#[test]
fn nothing_is_handed_over_of_a_digit_that_fails_or_of_bars_that_meet() {
    let ctx = Ctx::new();
    let eight = Stand::rest(127);
    // Clear at rest, and into each other on the way.
    let near = saved(with(|d| d.bar.gap = 2.0));
    match package(&ctx, &near, &eight, NOW) {
        Err(PackageError::Blocked(f)) => assert!(f.iter().any(|f| f.code == "turnCollision")),
        other => panic!("{other:?}"),
    }
    let mut altered = saved(DigitSpec::start());
    altered.spec.bar.gap = 3.7;
    let e = package(&ctx, &altered, &eight, NOW);
    assert!(matches!(e, Err(PackageError::Altered)));

    // A corner of a bar reaches 5 sin t + 3 cos t below its axis, the most at atan(5/3), 59.04°,
    // which no step of 5° hits: a floor between that and what 60° reaches passes the review. A
    // stand at that angle is in the floor all the same, and is not handed over.
    let reach = |t: f64| 5.0 * t.to_radians().sin() + 3.0 * t.to_radians().cos();
    let (at_60, most) = (reach(60.0), f64::hypot(5.0, 3.0));
    let deep = at_60 + (most - at_60) / 8.0;
    let d = with(|d| (d.tray.depth, d.rules.min_gap) = (deep, 0.0));
    assert!(examine(&ctx, &d).expect("examined").passes());
    let worst = f64::atan2(5.0, 3.0).to_degrees();
    match package(&ctx, &saved(d.clone()), &stopped(127, 0, worst), NOW) {
        Err(PackageError::Meet(f)) => {
            assert_eq!((f.len(), f[0].code), (7, "standCollision"));
            assert_eq!(f[0].elements, ["a", TRAY]);
        }
        other => panic!("{other:?}"),
    }
    assert!(package(&ctx, &saved(d), &eight, NOW).is_ok());
}

#[test]
fn work_that_is_stopped_says_so() {
    let ctx = Ctx::new();
    ctx.cancel();
    let e = package(&ctx, &saved(DigitSpec::start()), &Stand::rest(0), NOW);
    assert!(matches!(e, Err(PackageError::Kernel(Failure::Canceled))));
}
