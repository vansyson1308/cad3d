//! The stand of a bracket, a flange and N sleeves, held to figures worked out from the task's own
//! text: volumes, axes of every hole, where every sleeve stands, and what is refused.

mod common;

use std::collections::BTreeMap;

use common::*;
use parametric::diff::compare;
use parametric::edit::edited;
use parametric::model::Model;
use parametric::review::{Contact, Examined, Round};
use serde_json::{Value, json};

fn hold(e: &Examined, n: u32, x: f64, d: f64, first: f64) {
    assert!(e.passes(), "{:#?}", e.problems);
    assert!(e.problems.is_empty(), "{:#?}", e.problems);
    // Three parts, N + 2 solids standing, and a list of 1 + 1 + N.
    let counts: Vec<(&str, usize)> = e
        .parts
        .iter()
        .map(|p| (p.id.as_str(), p.quantity))
        .collect();
    assert_eq!(
        counts,
        [("bracket", 1), ("flange", 1), ("sleeve", n as usize)]
    );
    assert_eq!(e.placed().len(), n as usize + 2);
    let room = e.room().unwrap();
    for (is, due) in (room.max - room.min)
        .to_array()
        .into_iter()
        .zip([148.0, 100.0, 14.0])
    {
        near(is, due, 1e-6);
    }
    for (id, due) in volumes(n, d) {
        let m = e.part(id).unwrap().measures.as_ref().unwrap();
        near(m.volume_mm3 / due, 1.0, 1e-9);
    }
    // One way through for the bore and one for each bolt; a sleeve has one.
    let through = |id: &str| e.part(id).unwrap().measures.as_ref().unwrap().through_holes;
    assert_eq!(
        [through("bracket"), through("flange"), through("sleeve")],
        [u64::from(n) + 1, u64::from(n) + 1, 1]
    );
    // Every hole's own axis, in both parts, where the flange stands.
    for (id, at, height) in [("bracket", [0.0, 0.0], 8.0), ("flange", [x, 3.0], 6.0)] {
        let rounds = &e.part(id).unwrap().measures.as_ref().unwrap().rounds;
        let holes: Vec<&Round> = rounds.iter().filter(|r| r.side == "hole").collect();
        assert_eq!(holes.len(), n as usize + 1);
        let find = |c: [f64; 2], d: f64| {
            holes.iter().any(|r| {
                (r.diameter_mm - d).abs() < 1e-9
                    && (r.through[0] + at[0] - c[0]).hypot(r.through[1] + at[1] - c[1]) < 1e-9
                    && r.direction == [0.0, 0.0, 1.0]
                    && (r.span[1] - r.span[0] - height).abs() < 1e-9
            })
        };
        assert!(find([x, 3.0], d), "{id}: the bore");
        for k in 1..=n {
            assert!(find(hole(n, x, first, k), 8.4), "{id}: hole {k}");
        }
    }
    // Sleeve k stands on hole k, from the ground up.
    for k in 1..=n {
        let p = e
            .placed()
            .iter()
            .find(|p| p.id == format!("sleeve.{k}"))
            .unwrap();
        let [a, b] = hole(n, x, first, k);
        near(p.to.t.x, a, 1e-9);
        near(p.to.t.y, b, 1e-9);
        near(p.to.t.z, 0.0, 0.0);
    }
    // The flange lies on the bracket; each sleeve is 0.2 mm off both.
    let pairs = &e.assembly.as_ref().unwrap().pairs;
    let of = |a: &str, b: &str| pairs.iter().find(|p| p.a == a && p.b == b).unwrap();
    assert_eq!(of("bracket", "flange").contact, Contact::Touching);
    for k in 1..=n {
        for body in ["bracket", "flange"] {
            let p = of(body, &format!("sleeve.{k}"));
            assert_eq!(p.contact, Contact::Apart);
            near(p.gap_mm.unwrap(), 0.2, 1e-6);
        }
    }
}

#[test]
fn r1_and_r2_come_to_the_figures_of_the_task() {
    let r1 = made(&stand());
    hold(&r1, 5, -6.0, 20.0, 13.0);
    let r2 = made(&stand_of(7, 4.0, 24.0, 13.0));
    hold(&r2, 7, 4.0, 24.0, 13.0);
    let sleeve = |e: &Examined| e.part("sleeve").unwrap().measures.clone().unwrap();
    assert_eq!(sleeve(&r1), sleeve(&r2));
}

#[test]
fn one_figure_at_a_time_changes_what_hangs_on_it() {
    for (n, x, d) in [(7, -6.0, 20.0), (5, 4.0, 20.0), (5, -6.0, 24.0)] {
        hold(&made(&stand_of(n, x, d, 13.0)), n, x, d, 13.0);
    }
}

/// Figures no one chose: from the seed in the test's name, by Knuth's linear congruential generator
/// (The Art of Computer Programming, volume 2, 3.3.4, the MMIX one).
/// Of each part, whether it is told to be the same, and whether its solid is.
fn told(a: &Model, b: &Model) -> BTreeMap<String, (bool, bool)> {
    let d = compare((a, &made(a)), (b, &made(b)));
    let each = d["parts"].as_array().unwrap().iter();
    each.map(|p| {
        let is = |k: &str| p[k].as_bool().unwrap();
        (
            p["id"].as_str().unwrap().into(),
            (is("same"), is("sameShape")),
        )
    })
    .collect()
}

#[test]
fn a_hole_that_moves_changes_its_part_though_no_figure_of_it_does() {
    let r1 = stand();
    let changed = |to: &Model| {
        let all = told(&r1, to).into_iter();
        all.filter(|p| p.1 != (true, true)).collect::<Vec<_>>()
    };
    let is = |id: &str, same, shape| (id.to_string(), (same, shape));
    let bracket = || is("bracket", false, false);
    let flange = || is("flange", false, false);

    let moved = stand_of(5, 3.5, 20.0, 13.0);
    let d = compare((&r1, &made(&r1)), (&moved, &made(&moved)));
    let of = |k: &str| {
        (
            d["parts"][0]["before"][k].clone(),
            d["parts"][0]["after"][k].clone(),
        )
    };
    assert_eq!(d["parts"][0]["id"], "bracket");
    for k in ["throughHoles", "bboxMin", "bboxMax", "quantity"] {
        let (was, now) = of(k);
        assert_eq!(was, now, "{k}");
    }
    let (was, now) = of("volumeMm3");
    assert!((was.as_f64().unwrap() - now.as_f64().unwrap()).abs() < 1e-6);
    assert_eq!(changed(&moved), [bracket()]);

    // The holes turn about the middle, which leaves even the moments of the parts as they were.
    assert_eq!(
        changed(&stand_of(5, -6.0, 20.0, 41.0)),
        [bracket(), flange()]
    );
    assert_eq!(
        changed(&stand_of(5, -6.0, 25.0, 13.0)),
        [bracket(), flange()]
    );
    // One sleeve more is the same sleeve once more.
    let more = [bracket(), flange(), is("sleeve", false, true)];
    assert_eq!(changed(&stand_of(6, -6.0, 20.0, 13.0)), more);
}

#[test]
fn a_part_told_otherwise_and_made_alike_is_the_same() {
    let r1 = stand();
    let mut v = r1.value();
    // Other names, another formula for the same figure, a feature nothing uses, tools the other
    // way round.
    let part = &mut v["parts"]["bracket"];
    let text = part.to_string();
    let tools = part["features"][part["body"].as_str().unwrap()]["tools"].clone();
    assert!(tools.as_array().is_some_and(|t| t.len() > 1), "{text}");
    let mut turned = tools.as_array().unwrap().clone();
    turned.reverse();
    let body = part["body"].as_str().unwrap().to_string();
    part["features"][&body]["tools"] = json!(turned);
    let features = part["features"].as_object_mut().unwrap();
    let last = features.remove(&body).unwrap();
    features.insert("finished".into(), last);
    let slab = features
        .values()
        .find(|f| f["op"] == "extrude")
        .unwrap()
        .clone();
    features.insert("spare".into(), slab);
    part["body"] = json!("finished");
    v["parameters"]["D"]["value"] = json!({ "mul": [{ "mm": 10 }, 2] });
    let other = model(&v);
    assert_ne!(other.content_hash(), r1.content_hash());
    for (id, is) in told(&r1, &other) {
        assert_eq!(is, (true, true), "{id}");
    }
}

#[test]
fn variants_of_seed_20261226() {
    let mut s = 20_261_226u64;
    let mut next = || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (s >> 33) as f64 / (1u64 << 31) as f64
    };
    for n in [4, 6, 8, 4, 6, 8] {
        let tenth = |v: f64| (v * 10.0).round() / 10.0;
        let (x, d) = (tenth(-8.0 + 16.0 * next()), tenth(16.0 + 10.0 * next()));
        let first = tenth(14.0 + 300.0 * next());
        println!("N={n} x={x} D={d} first={first}");
        hold(&made(&stand_of(n, x, d, first)), n, x, d, first);
    }
}

#[test]
fn a_sleeve_moved_by_a_millimetre_is_found_and_bars_the_export() {
    // Sleeve 2 is left out of the pattern and put by hand, 1 mm along x from its hole.
    let [a, b] = hole(5, -6.0, 13.0, 2);
    let to = set(&[
        ("occurrences.sleeve.pattern.skip", json!([2])),
        (
            "occurrences.stray",
            json!({ "part": "sleeve", "place": [{ "translate": [a + 1.0, b, 0] }] }),
        ),
    ]);
    let m = edited(&stand(), &to).unwrap();
    let e = made(&m);
    assert_eq!(e.status(), "interference");
    assert!(!e.passes());
    let hits: Vec<_> = e.errors().collect();
    assert_eq!(hits.len(), 2, "{hits:#?}");
    // The sleeve of radius 4 stands 1 mm off a hole of radius 4.2: what of it is outside the hole,
    // by the area two discs share.
    let (r, q, c) = (4.0f64, 4.2f64, 1.0f64);
    let part = |r: f64, q: f64| {
        let d = (c * c + r * r - q * q) / (2.0 * c);
        r * r * (d / r).acos() - d * (r * r - d * d).sqrt()
    };
    let both = part(r, q) + part(q, r);
    let out = std::f64::consts::PI * r * r - both;
    for (body, height) in [("bracket", 8.0), ("flange", 6.0)] {
        let p = hits
            .iter()
            .find(|p| p.details["a"] == body || p.details["b"] == body)
            .unwrap();
        assert_eq!(
            (p.code, p.path.as_str()),
            ("interference", "occurrences.stray")
        );
        near(
            p.details["sharedMm3"].as_f64().unwrap() / (out * height),
            1.0,
            1e-7,
        );
    }
}

/// The stand with sleeve 2 put by hand, `off` from its hole.
fn second(off: [f64; 3]) -> Model {
    let [a, b] = hole(5, -6.0, 13.0, 2);
    let at = [a + off[0], b + off[1], off[2]];
    let to = set(&[
        ("occurrences.sleeve.pattern.skip", json!([2])),
        (
            "occurrences.second",
            json!({ "part": "sleeve", "place": [{ "translate": at }] }),
        ),
    ]);
    edited(&stand(), &to).unwrap()
}

/// What is told of the placed parts of `b` against those of `a`, by name.
fn elsewhere(a: &Model, b: &Model) -> (Value, BTreeMap<String, Value>) {
    let d = compare((a, &made(a)), (b, &made(b)));
    let all = d["occurrences"].as_array().unwrap().iter();
    let all = all.map(|o| (o["id"].as_str().unwrap().to_string(), o.clone()));
    (d.clone(), all.collect())
}

#[test]
fn a_sleeve_moved_by_a_millimetre_is_told_though_no_volume_changed() {
    let (was, now) = (second([0.0; 3]), second([1.0, 0.0, 0.0]));
    let whole = |m: &Model| made(m).report()["assembly"]["volumeMm3"].as_f64().unwrap();
    // As much as before to the bit: the very same solids are added up.
    assert_eq!(whole(&was).to_bits(), whole(&now).to_bits());
    let due: f64 = volumes(5, 20.0)
        .iter()
        .map(|(id, v)| if *id == "sleeve" { 5.0 * v } else { *v })
        .sum();
    near(whole(&now) / due, 1.0, 1e-9);

    let (d, all) = elsewhere(&was, &now);
    assert!(
        d["parts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["same"] == true)
    );
    assert_eq!(all.keys().collect::<Vec<_>>(), ["second"]);
    let one = &all["second"];
    assert_eq!(
        (&one["part"], &one["change"]),
        (&json!("sleeve"), &json!("moved"))
    );
    near(one["movedMm"].as_f64().unwrap(), 1.0, 1e-12);
    assert_eq!(one["turnedDeg"].as_f64(), Some(0.0));
    let [a, b] = hole(5, -6.0, 13.0, 2);
    for (side, x) in [("before", a), ("after", a + 1.0)] {
        assert_eq!(one[side]["origin"], json!([x, b, 0.0]), "{side}");
        assert_eq!(
            one[side]["rotation"],
            json!([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
        );
    }
    // Neither is anything told where nothing is elsewhere.
    assert!(elsewhere(&was, &was).1.is_empty());
}

#[test]
fn what_is_new_gone_or_turned_among_the_placed_is_told_by_its_name() {
    let r1 = stand();
    // Out of the pattern and put by hand in the very same hole: another name is another thing.
    let (_, all) = elsewhere(&r1, &second([0.0; 3]));
    assert_eq!(all.keys().collect::<Vec<_>>(), ["second", "sleeve.2"]);
    assert_eq!(
        (&all["second"]["change"], &all["second"]["before"]),
        (&json!("added"), &Value::Null)
    );
    assert_eq!(
        (&all["sleeve.2"]["change"], &all["sleeve.2"]["after"]),
        (&json!("removed"), &Value::Null)
    );

    // The ring of holes turned by 10 degrees: each sleeve goes along a chord of its circle and is
    // turned as much, the holes of both plates go the same way, and the bore stays.
    let (d, all) = elsewhere(&r1, &stand_of(5, -6.0, 20.0, 23.0));
    let chord = 2.0 * 29.0 * 5.0f64.to_radians().sin();
    let names: Vec<String> = (1..=5).map(|k| format!("sleeve.{k}")).collect();
    assert_eq!(all.keys().cloned().collect::<Vec<_>>(), names);
    for (id, o) in &all {
        assert_eq!(o["change"], "moved", "{id}");
        near(o["movedMm"].as_f64().unwrap(), chord, 1e-9);
        near(o["turnedDeg"].as_f64().unwrap(), 10.0, 1e-9);
    }
    for k in [0, 1] {
        let p = &d["parts"][k];
        let moved = p["roundsMoved"].as_array().unwrap();
        assert_eq!(moved.len(), 5, "{}", p["id"]);
        for r in moved {
            assert_eq!(r["side"], "hole");
            near(r["diameterMm"].as_f64().unwrap(), 8.4, 1e-9);
            near(r["distanceMm"].as_f64().unwrap(), chord, 1e-9);
        }
    }
    assert!(d["parts"][2].get("roundsMoved").is_none());

    // A part turned where it stands: by half a turn, where a sine alone would tell of none.
    for by in [180.0, 0.001, 135.0] {
        let turn = json!([
            { "rotate": { "axis": [0, 0, 1], "angle": by } },
            { "translate": [{ "param": "x" }, { "param": "y" }, { "param": "base" }] },
        ]);
        let to = edited(&r1, &set(&[("occurrences.flange.place", turn)])).unwrap();
        let (_, all) = elsewhere(&r1, &to);
        assert_eq!(all.keys().collect::<Vec<_>>(), ["flange"]);
        assert_eq!(all["flange"]["change"], "turned");
        assert_eq!(all["flange"]["movedMm"].as_f64(), Some(0.0));
        near(all["flange"]["turnedDeg"].as_f64().unwrap(), by, 1e-9);
    }
    // The same name may be of another part afterwards.
    let to = edited(&r1, &set(&[("occurrences.flange.part", json!("sleeve"))])).unwrap();
    let (_, all) = elsewhere(&r1, &to);
    assert_eq!(
        (
            &all["flange"]["change"],
            &all["flange"]["partBefore"],
            &all["flange"]["part"]
        ),
        (&json!("otherPart"), &json!("flange"), &json!("sleeve"))
    );
}

#[test]
fn holes_that_moved_are_told_with_how_far_and_from_where() {
    let r1 = stand();
    let to = stand_of(5, -5.0, 20.0, 13.0);
    let d = compare((&r1, &made(&r1)), (&to, &made(&to)));
    // The bracket holds all six of them, and every one goes 1 mm along x; the flange goes with them.
    let bracket = &d["parts"][0];
    for side in ["before", "after"] {
        let v = bracket[side]["volumeMm3"].as_f64().unwrap();
        near(v / volumes(5, 20.0)["bracket"], 1.0, 1e-9);
    }
    let moved = bracket["roundsMoved"].as_array().unwrap();
    assert_eq!(moved.len(), 6);
    for r in moved {
        near(r["distanceMm"].as_f64().unwrap(), 1.0, 1e-9);
        assert_eq!(r["direction"], json!([0.0, 0.0, 1.0]));
        for (i, by) in [1.0, 0.0, 0.0].into_iter().enumerate() {
            let at = |k: &str| r[k][i].as_f64().unwrap();
            near(at("after") - at("before"), by, 1e-9);
        }
    }
    assert_eq!(d["parts"][1]["same"], true);
    let all = d["occurrences"].as_array().unwrap();
    assert_eq!(all.len(), 6);
    for o in all {
        near(o["movedMm"].as_f64().unwrap(), 1.0, 1e-9);
    }

    // With one hole more nothing says which became which, and no pair is made up; the bore is still
    // one of one.
    let to = stand_of(6, -5.0, 20.0, 13.0);
    let d = compare((&r1, &made(&r1)), (&to, &made(&to)));
    let moved = d["parts"][0]["roundsMoved"].as_array().unwrap();
    assert_eq!(moved.len(), 1);
    near(moved[0]["diameterMm"].as_f64().unwrap(), 20.0, 1e-9);
    assert!(d["parts"][1].get("roundsMoved").is_none());
}

#[test]
fn a_pattern_of_many_goes_as_far_as_the_limits_say() {
    let to = set(&[
        ("parameters.N.max", json!(200)),
        ("parameters.N.value", json!(16)),
        ("parameters.bolt.value", json!(8.4)),
    ]);
    // Holes of 8.4 on a ring of 29: at 16 they are 11.3 mm apart and still stand clear.
    hold(&made(&edited(&stand(), &to).unwrap()), 16, -6.0, 20.0, 13.0);
    let to = set(&[
        ("parameters.N.max", json!(200)),
        ("parameters.N.value", json!(129)),
    ]);
    let e = made(&edited(&stand(), &to).unwrap());
    assert_eq!(e.status(), "invalid");
    assert!(
        e.errors().all(|p| p.code == "limit_exceeded"),
        "{:#?}",
        e.problems
    );
}
