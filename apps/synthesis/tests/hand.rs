//! What a new mechanism would take away of the one that is there: all that somebody put there by
//! hand, and nothing of what the program itself wrote.

mod common;

use common::*;
use parametric::model::Model;
use parametric::target::Target;
use serde_json::{Value, json};
use synthesis::{BUDGET, Limits, Lost, by_hand, synthesize};

fn limits(v: Value) -> Limits {
    Limits::read(&v).unwrap_or_else(|p| panic!("{p:#?}"))
}

fn with(rows: &[Row], l: &Limits) -> Model {
    let t = read(&target(rows, 0.0, 2.0));
    synthesize(&t, l, BUDGET[0]).expect("it is found").model
}

/// `m` with `change` made in what it says.
fn changed(m: &Model, change: impl FnOnce(&mut Value)) -> Model {
    let mut v = m.value();
    change(&mut v);
    Model::read(&v).unwrap_or_else(|p| panic!("{p:#?}"))
}

/// The strokes with the end of the first drawn a little higher.
fn moved() -> Vec<Row> {
    let mut rows = two_strokes();
    rows[2].1[1] = 1.5;
    rows
}

fn places(l: &Lost) -> Vec<(&str, &str)> {
    let all = l.kept.iter().map(|k| (k.path.as_str(), k.how));
    all.collect()
}

#[test]
fn what_the_program_wrote_is_nobodys() {
    let usual = Limits::usual();
    let (old, new) = (with(&two_strokes(), &usual), with(&moved(), &usual));
    assert_ne!(old, new);
    assert!(by_hand(&old, &new, &[], &usual).is_empty());
    assert!(by_hand(&old, &old, &[], &usual).is_empty());
    // Ways of other shapes and sizes, among them some that go other ways round the cams.
    for seed in [3, 11, 202_611] {
        let old = with(&any_way(seed), &usual);
        let lost = by_hand(&old, &new, &[], &usual);
        assert!(lost.is_empty(), "{seed}: {lost:?}");
    }
}

#[test]
fn a_target_written_into_the_old_mechanism_does_not_make_it_somebodys() {
    let usual = Limits::usual();
    let (old, new) = (with(&two_strokes(), &usual), with(&moved(), &usual));
    let typed = changed(&old, |v| v["target"] = new.value()["target"].clone());
    let was: &Target = old.target.as_ref().expect("it has one");
    assert!(by_hand(&typed, &new, &[was], &usual).is_empty());
    // Without what it was made for nothing shows whose the walls are, and they count as somebody's.
    let lost = by_hand(&typed, &new, &[], &usual);
    assert!(!lost.is_empty());
}

#[test]
fn each_thing_that_was_put_there_is_named() {
    let usual = Limits::usual();
    let (old, new) = (with(&two_strokes(), &usual), with(&moved(), &usual));
    let mine = changed(&old, |v| {
        v["parts"]["bell"] = v["parts"]["roller"].clone();
        let at = v["occurrences"]["roller_x"]["place"].clone();
        v["occurrences"]["bell_1"] = json!({ "part": "bell", "place": at });
        v["parts"]["shaft"]["features"]["bar"]["from"] = json!(-35);
        v["parameters"]["phase_y"]["value"] = json!(10);
        v["motion"]["probes"]["elbow"] = json!({ "on": "slide_x", "in": "khung" });
        v["motion"]["contacts"]
            .as_object_mut()
            .expect("contacts")
            .remove("axle_z");
    });
    let lost = by_hand(&mine, &new, &[], &usual);
    let all = [
        ("motion.contacts.axle_z", "removed"),
        ("motion.probes.elbow", "added"),
        ("occurrences.bell_1", "added"),
        ("parameters.phase_y.value", "changed"),
        ("parts.bell", "added"),
        ("parts.shaft.features.bar.from", "changed"),
    ];
    assert_eq!(places(&lost), all);
    assert_eq!(lost.limits, []);
    // What the new one has as well is not lost.
    let same = changed(&new, |v| {
        v["parts"]["shaft"]["features"]["bar"]["from"] = json!(-35)
    });
    assert_eq!(places(&by_hand(&mine, &same, &[], &usual)), all[..5]);
}

#[test]
fn a_limit_it_was_made_to_is_not_dropped_without_a_word() {
    let told = limits(json!({ "camThicknessMm": 8, "gapMm": 2, "pressureAngleDeg": 28 }));
    let usual = Limits::usual();
    let old = with(&two_strokes(), &told);
    let lost = by_hand(&old, &with(&moved(), &usual), &[], &usual);
    assert_eq!(places(&lost), []);
    let of: Vec<_> = lost
        .limits
        .iter()
        .map(|f| (f.limit, f.was, f.now))
        .collect();
    assert_eq!(
        of,
        [
            ("camThicknessMm", 8.0, 6.0),
            ("gapMm", 2.0, 1.5),
            ("pressureAngleDeg", 28.0, 30.0)
        ]
    );
    // Said again, or said otherwise, it is the caller's word.
    assert!(by_hand(&old, &with(&moved(), &told), &[], &told).is_empty());
    let other = limits(json!({ "camThicknessMm": 6, "gapMm": 1.5, "pressureAngleDeg": 30 }));
    assert!(by_hand(&old, &with(&moved(), &other), &[], &other).is_empty());
}

/// What `now`, made for the strokes, loses to a mechanism for the strokes moved, both to limits as
/// they were told: what was put there by hand, the limits that show, and what is past the old one.
fn dropped(then: Value, now: Value) -> (Vec<String>, Vec<&'static str>, Vec<&'static str>) {
    let (then, now) = (limits(then), limits(now));
    let old = with(&two_strokes(), &then);
    let lost = by_hand(&old, &with(&moved(), &now), &[], &now);
    let kept = lost.kept.iter().map(|k| k.path.clone()).collect();
    let limits = lost.limits.iter().map(|f| f.limit).collect();
    (
        kept,
        limits,
        lost.outgrown.iter().map(|o| o.limit).collect(),
    )
}

/// A radius that only a limit can have brought about, and a wall finer than the usual one.
#[test]
fn a_limit_that_shows_in_what_was_chosen_is_not_dropped_either() {
    // The strokes moved bend otherwise, so how sharp the wall is may be told, and is no loss.
    let nothing_lost = |then: &Value| {
        let (kept, of, _) = dropped(then.clone(), then.clone());
        assert_eq!((kept, of), (vec![], vec![]), "{then}");
    };
    for (then, shows) in [
        (json!({ "rollerRadiusMm": [7, 8] }), "rollerRadiusMm"),
        (json!({ "baseRadiusMm": [40, 60] }), "baseRadiusMm"),
        (json!({ "profileMm": 0.0005 }), "profileMm"),
    ] {
        let (kept, of, _) = dropped(then.clone(), json!({}));
        assert_eq!((kept, of), (vec![], vec![shows]), "{then}");
        nothing_lost(&then);
    }
    // How sharp a wall may bulge shows in how large the cams are. Said again it explains that.
    let sharp = json!({ "curvatureMm": 30 });
    let (kept, of, more) = dropped(sharp.clone(), json!({}));
    assert_eq!((kept, of), (vec![], vec!["baseRadiusMm"]));
    assert_eq!(more, ["curvatureMm"]);
    nothing_lost(&sharp);
    // The radius that follows from a roller goes with it.
    let (_, of, _) = dropped(
        json!({ "rollerRadiusMm": [7, 8] }),
        json!({ "rollerRadiusMm": [5, 5] }),
    );
    assert_eq!(of, [""; 0]);
    let both = json!({ "rollerRadiusMm": [7, 7], "baseRadiusMm": [40, 60] });
    let (_, of, _) = dropped(both, json!({}));
    assert_eq!(of, ["rollerRadiusMm", "baseRadiusMm"]);
}

/// A wall was drawn as finely as was asked then, and not as is asked now.
#[test]
fn walls_that_were_drawn_finer_or_coarser_are_nobodys() {
    for (then, now) in [
        (json!({}), json!({ "profileMm": 0.0005 })),
        (
            json!({ "profileMm": 0.0005 }),
            json!({ "profileMm": 0.0007 }),
        ),
        (
            json!({ "profileMm": 0.00083 }),
            json!({ "profileMm": 0.0005 }),
        ),
        (json!({ "profileMm": 0.02 }), json!({})),
    ] {
        let (kept, of, _) = dropped(then.clone(), now.clone());
        assert_eq!((kept, of), (vec![], vec![]), "{then} {now}");
    }
    // One that somebody drew over is theirs, however fine it was.
    let fine = limits(json!({ "profileMm": 0.0005 }));
    let usual = Limits::usual();
    let mine = changed(&with(&two_strokes(), &fine), |v| {
        let wall = &mut v["parts"]["cam_x"]["profiles"]["disc"]["loops"]["wall"]["path"];
        let x = wall["segments"][3]["arc"]["to"][0]
            .as_f64()
            .expect("a place");
        wall["segments"][3]["arc"]["to"][0] = json!(x + 0.001);
    });
    let lost = by_hand(&mine, &with(&moved(), &usual), &[], &usual);
    assert_eq!(lost.kept.len(), 1, "{:?}", lost.kept);
    assert!(
        lost.kept[0]
            .path
            .starts_with("parts.cam_x.profiles.disc.loops.wall")
    );
}

/// How large it may be shows nowhere, so what grew is told with both figures.
#[test]
fn a_mechanism_that_grows_is_told_where_nobody_said_how_far_it_may() {
    let usual = Limits::usual();
    let small = with(
        &two_strokes(),
        &limits(json!({ "roomMm": [150, 100, 100] })),
    );
    let mut rows = two_strokes();
    for row in &mut rows {
        row.1[0] *= 1.5;
    }
    let big = with(&rows, &usual);
    let lost = by_hand(&small, &big, &[], &usual);
    assert!(lost.is_empty(), "{lost:?}");
    let room = &lost.outgrown[0];
    assert_eq!((room.limit, room.was.len()), ("roomMm", 3));
    assert!(
        room.was[0] <= 150.0 && room.now[0] > room.was[0],
        "{room:?}"
    );
    assert!(lost.outgrown.iter().any(|o| o.limit == "camDiameterMm"));
    // What was said of now is no question, and what shrinks is none either.
    let told = limits(json!({ "roomMm": [500, 500, 500], "camDiameterMm": 200, "curvatureMm": 1 }));
    assert_eq!(
        by_hand(&small, &with(&rows, &told), &[], &told).outgrown,
        []
    );
    assert_eq!(by_hand(&big, &small, &[], &usual).outgrown, []);
}

/// The models in two packages of round 10 whose targets were made stricter after the mechanism was.
#[test]
fn a_mechanism_of_an_old_package_is_as_it_was_made() {
    let usual = Limits::usual();
    for name in ["open-by-3e-7-r1-motion.zip", "over-by-4e-9-diagnostic.zip"] {
        let path = format!("../parametric/tests/fixtures/round10/{name}");
        let file = std::fs::File::open(path).expect("the package");
        let mut zip = zip::ZipArchive::new(file).expect("a package");
        let file = zip.by_name("project.json").expect("its project");
        let v: Value = serde_json::from_reader(file).expect("JSON");
        let old = Model::read(&v["model"]).unwrap_or_else(|p| panic!("{p:#?}"));
        let lost = by_hand(&old, &with(&moved(), &usual), &[], &usual);
        assert!(lost.is_empty(), "{name}: {lost:?}");
    }
}

#[test]
fn words_that_the_program_wrote_before_are_nobodys() {
    let usual = Limits::usual();
    let (old, new) = (with(&two_strokes(), &usual), with(&moved(), &usual));
    let before = changed(&old, |v| {
        for axis in ["x", "y", "z"] {
            let t = format!(
                "Con lăn {} khít trên chốt; nó tự quay quanh trục mình không đổi hình",
                axis.to_uppercase()
            );
            v["motion"]["joints"][format!("axle_{axis}")]["title"] = json!(t);
        }
    });
    assert!(by_hand(&before, &new, &[], &usual).is_empty());
}

#[test]
fn a_model_no_program_made_is_all_somebodys() {
    let usual = Limits::usual();
    let v = json!({
        "schema": "hsa.parametric-model/v1",
        "parts": { "disc": {
            "profiles": { "round": { "loops": { "edge": { "circle": { "center": [0, 0], "diameter": 8 } } } } },
            "features": { "made": { "op": "extrude", "profile": "round", "to": 3 } },
            "body": "made"
        } },
        "occurrences": { "one": { "part": "disc" } }
    });
    let mine = Model::read(&v).unwrap_or_else(|p| panic!("{p:#?}"));
    let lost = by_hand(&mine, &with(&two_strokes(), &usual), &[], &usual);
    let named = places(&lost);
    for path in ["occurrences.one", "parts.disc"] {
        assert!(named.contains(&(path, "added")), "{named:?}");
    }
}
