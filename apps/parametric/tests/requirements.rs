//! What a model says its shapes are for: that a hole is told by the wall that goes round it and not
//! by its round faces, that a model that asks for nothing is what it was, and that one that asks
//! passes only where what it asks for was shown. Every figure expected is worked out here from the
//! figures of the drawing.

mod common;

use std::io::{Cursor, Read, Write};

use common::{codes, json_of, made, model, near, set, stand};
use lightdock::spec::sha256_hex;
use parametric::edit::edited;
use parametric::model::Model;
use parametric::package::{Evidence, Saved, package, verify};
use parametric::problem::Problem;
use parametric::requirements::MAX_WALLS;
use parametric::resolve::resolve;
use parametric::review::Examined;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const NOW: &str = "2026-12-26T08:00:00Z";

/// A round of diameter `d` about `x`, `y`.
fn circle(x: f64, y: f64, d: f64) -> Value {
    json!({ "o": { "circle": { "center": [x, y], "diameter": d } } })
}

/// A slot along X about `x`, `y`: `w` wide and `l` from end to end.
fn slot(x: f64, y: f64, w: f64, l: f64) -> Value {
    let (h, r) = ((l - w) / 2.0, w / 2.0);
    json!({ "o": { "path": { "start": [x - h, y - r], "segments": [
        { "line": [x + h, y - r] },
        { "arc": { "center": [x + h, y], "turn": 180 } },
        { "line": [x - h, y + r] },
        { "arc": { "center": [x - h, y], "turn": 180 } },
    ] } } })
}

fn rectangle(x: [f64; 2], y: [f64; 2]) -> Value {
    json!({ "o": { "polygon": [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]] } })
}

/// A plate of `size` about the origin, its bottom at height nothing, with the tools cut out of it:
/// each its id, its outline and from where to where it runs along Z.
fn plate(size: [f64; 3], tools: &[(&str, Value, [f64; 2])]) -> Value {
    let [w, d, h] = size.map(|v| v / 2.0);
    let mut v = json!({
        "schema": "hsa.parametric-model/v1",
        "parts": { "p": {
            "profiles": { "plate": { "loops": rectangle([-w, w], [-d, d]) } },
            "features": {
                "plate": { "op": "extrude", "profile": "plate", "to": 2.0 * h },
                "holed": { "op": "cut", "from": "plate", "tools": [] },
            },
            "body": "holed",
        } },
        "occurrences": { "p": { "part": "p" } },
    });
    let p = &mut v["parts"]["p"];
    for (id, loops, [from, to]) in tools {
        p["profiles"][*id] = json!({ "loops": loops });
        p["features"][*id] = json!({ "op": "extrude", "profile": id, "from": from, "to": to });
        let all = p["features"]["holed"]["tools"].as_array_mut().unwrap();
        all.push(json!(id));
    }
    v
}

/// `m` asking for `holes` and `walls`.
fn asking(m: &Value, holes: Value, walls: Value) -> Value {
    let mut m = m.clone();
    m["requirements"] = json!({ "schema": "hsa.requirements/v1", "holes": holes, "walls": walls });
    m
}

/// `m` asking for one thing of its holes.
fn hole(m: &Value, asked: Value) -> Examined {
    let mut asked = asked;
    asked["part"] = json!("p");
    of(&asking(m, json!({ "h": asked }), json!({})))
}

/// `m` asking that nothing of it be thinner than `least`.
fn wall(m: &Value, least: f64) -> Examined {
    let asked = json!({ "w": { "part": "p", "least": least } });
    of(&asking(m, json!({}), asked))
}

fn of(v: &Value) -> Examined {
    made(&model(v))
}

/// The state of a requirement, by its group and its id.
fn state(e: &Examined, id: &str) -> String {
    let all = &e.facts()["requirements"];
    let one = [&all["holes"][id], &all["walls"][id]];
    let one = one.into_iter().find(|v| !v.is_null()).expect("it is told");
    one["state"].as_str().unwrap().into()
}

fn blocking(e: &Examined) -> Vec<(&'static str, &str)> {
    let all = e.problems.iter().filter(|p| p.is_error());
    all.map(|p| (p.code, p.path.as_str())).collect()
}

/// It passes, and `h` was shown to be met.
#[track_caller]
fn met(e: &Examined) {
    assert!(e.passes(), "{:#?}", e.problems);
    assert_eq!((e.status(), state(e, "h").as_str()), ("ready", "met"));
}

/// It is held back by just this one problem, which is given back.
#[track_caller]
fn held<'a>(e: &'a Examined, code: &str, path: &str) -> &'a Problem {
    assert_eq!(blocking(e), [(code, path)], "{:#?}", e.problems);
    assert!(!e.passes());
    assert_eq!(e.status(), "unmet");
    let p = e.problems.iter().find(|p| p.is_error()).unwrap();
    assert!(!p.reason.is_empty() && !p.remedy.is_empty());
    assert_eq!(p.object.kind, "requirement");
    p
}

#[track_caller]
fn figure(v: &Value, due: f64) {
    near(
        v.as_f64().unwrap_or_else(|| panic!("{v} is no figure")),
        due,
        1e-6,
    );
}

/// Through all of a plate 8 thick.
const ALL: [f64; 2] = [-1.0, 9.0];

#[test]
fn a_model_that_asks_for_nothing_is_what_it_was() {
    // Made and saved by the program of round 8, which knew nothing of any of this.
    let old = include_bytes!("fixtures/stand-r1-round8.zip");
    assert!(verify(old, &Ctx::new()).is_ok());
    let e = made(&stand());
    assert_eq!(
        e.content_hash,
        "22551e212875236ef730bdf83513ca4daf05b572a8f8268fafba2a8a8e273113"
    );
    assert_eq!((e.status(), e.problems.len()), ("ready", 0));
    let facts = e.facts();
    assert!(facts.get("requirements").is_none() && facts.get("undetermined").is_none());
    // Five holes and a bore, each its own: there is nothing to remark on either.
    assert_eq!(e.report()["undetermined"], json!([]));
    assert!(e.report().get("requirements").is_none());
}

#[test]
fn two_tools_at_one_place_are_one_hole() {
    let six = || circle(0.0, 0.0, 6.0);
    let m = plate([40.0, 30.0, 8.0], &[("a", six(), ALL), ("b", six(), ALL)]);
    let e = of(&m);
    assert_eq!(e.status(), "ready");
    assert_eq!(
        codes(&e.undetermined),
        [("hole_count_wrong", "parts.p.features.b")]
    );

    let of_all = |count: Value| {
        let mut asked = json!({ "feature": "holed", "kind": "through_hole", "diameter": 6 });
        asked["count"] = count;
        asked
    };
    let e = hole(&m, of_all(json!(2)));
    let p = held(&e, "hole_count_wrong", "requirements.holes.h.count");
    assert_eq!(
        (&p.details["expected"], &p.details["found"]),
        (&json!(2), &json!(1))
    );
    assert_eq!(
        p.details["atOnePlace"],
        json!([[{ "feature": "a" }, { "feature": "b" }]])
    );
    // Two tools are two holes unless it is said that they make one.
    let mut unsaid = of_all(json!(1));
    unsaid.as_object_mut().unwrap().remove("count");
    held(
        &hole(&m, unsaid),
        "hole_count_wrong",
        "requirements.holes.h",
    );
    met(&hole(&m, of_all(json!(1))));
    // Of two that ought to stand apart one is in its place, and the other is not.
    let mut apart = of_all(json!(2));
    apart["at"] = json!([[0, 0, 0], [9, 0, 0]]);
    let e = hole(&m, apart.clone());
    let p = held(&e, "hole_misplaced", "requirements.holes.h.at");
    assert_eq!(p.details["holesInAll"], json!(1));
    figure(&p.details["holes"][0]["offMm"], 9.0);
    // Two of a wrong size at one place are one hole, and that is of a wrong size.
    let mut wide = of_all(json!(1));
    wide["diameter"] = json!(7);
    held(
        &hole(&m, wide),
        "hole_diameter_wrong",
        "requirements.holes.h.diameter",
    );

    // The same hole told of by two requirements, each by a tool of its own.
    let one = |f: &str| json!({ "part": "p", "feature": f, "kind": "through_hole" });
    let e = of(&asking(
        &m,
        json!({ "x": one("a"), "y": one("b") }),
        json!({}),
    ));
    assert_eq!(
        blocking(&e),
        [
            ("hole_count_wrong", "requirements.holes.x"),
            ("hole_count_wrong", "requirements.holes.y")
        ]
    );
}

/// Holes of 8 every 45° on a circle of 10: neighbours are 20·sin 22.5° = 7.654 apart, so they run
/// into each other.
fn ring(count: u32, step: f64) -> Value {
    let mut m = plate([40.0, 40.0, 8.0], &[("one", circle(10.0, 0.0, 8.0), ALL)]);
    m["parameters"] = json!({ "n": { "kind": "count", "value": count } });
    let f = &mut m["parts"]["p"]["features"];
    f["ring"] = json!({
        "op": "circular_pattern", "of": "one", "axis": { "direction": [0, 0, 1] },
        "count": { "param": "n" }, "step": step,
    });
    f["holed"]["tools"] = json!(["ring"]);
    m
}

#[test]
fn holes_that_run_together_are_not_the_holes_asked_for() {
    let m = ring(2, 45.0);
    let e = of(&m);
    assert_eq!((e.status(), e.problems.len()), ("ready", 0));
    // Two round faces are there all the same.
    assert_eq!(e.parts[0].measures.as_ref().unwrap().cylinder_faces, 2);
    assert_eq!(
        codes(&e.undetermined),
        [("holes_merged", "parts.p.features.ring")]
    );

    let asked = json!({ "feature": "ring", "kind": "through_hole", "count": { "param": "n" } });
    let e = hole(&m, asked.clone());
    let p = held(&e, "holes_merged", "requirements.holes.h");
    let both = json!([{ "feature": "ring", "copy": 1 }, { "feature": "ring", "copy": 2 }]);
    assert_eq!(p.details["holesInAll"], 2);
    for (k, h) in p.details["holes"].as_array().unwrap().iter().enumerate() {
        assert_eq!((&h["copy"], &h["with"]), (&json!(k + 1), &both));
    }
    // Asked for by their places alone, they are found out just so.
    let at =
        json!({ "kind": "through_hole", "at": [[10, 0, 0], [50_f64.sqrt(), 50_f64.sqrt(), 0]] });
    held(&hole(&m, at), "holes_merged", "requirements.holes.h");
    // Of a part looked through as a whole there are none.
    let e = hole(
        &m,
        json!({ "kind": "through_hole", "count": 2, "diameter": 8 }),
    );
    let p = held(&e, "hole_count_wrong", "requirements.holes.h.count");
    assert_eq!(p.details["found"], 0);
    assert_eq!(p.details["notHoles"].as_array().unwrap().len(), 2);

    // Far enough round, 20·sin 30° = 10 apart, they are two, with 2 between.
    let mut asked = asked;
    asked["edge"] = json!(2);
    let e = hole(&ring(2, 60.0), asked);
    met(&e);
    let f = &e.facts()["requirements"]["holes"]["h"]["found"];
    assert_eq!(f["count"], 2);
    figure(&f["holes"][0]["nearest"]["gapMm"], 2.0);
}

#[test]
fn a_cut_that_misses_or_stops_short_is_no_way_through() {
    let asked = |kind: &str| json!({ "feature": "a", "kind": kind });
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(40.0, 0.0, 6.0), ALL)]);
    assert_eq!(of(&m).status(), "ready");
    held(
        &hole(&m, asked("through_hole")),
        "hole_missing",
        "requirements.holes.h",
    );

    // From 3 up: 3 are left below it.
    let m = plate(
        [40.0, 30.0, 8.0],
        &[("a", circle(0.0, 0.0, 6.0), [3.0, 9.0])],
    );
    let e = of(&m);
    assert_eq!(e.status(), "ready");
    assert_eq!(
        codes(&e.undetermined),
        [("hole_not_through", "parts.p.features.a")]
    );
    let e = hole(&m, asked("through_hole"));
    let p = held(&e, "hole_not_through", "requirements.holes.h.kind");
    figure(&p.details["holes"][0]["leftMm"], 3.0);
    met(&hole(&m, asked("blind_hole")));
    // With the floor told of, nothing is left open.
    assert!(hole(&m, asked("blind_hole")).undetermined.is_empty());

    // One that goes through has no floor, and one that a bore runs across has a way out of it.
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(0.0, 0.0, 6.0), ALL)]);
    let path = "requirements.holes.h.kind";
    held(&hole(&m, asked("blind_hole")), "hole_not_blind", path);
    let mut m = plate(
        [40.0, 30.0, 8.0],
        &[
            ("a", circle(0.0, 0.0, 6.0), [2.0, 9.0]),
            ("across", circle(0.0, 5.0, 3.0), [-30.0, 30.0]),
        ],
    );
    m["parts"]["p"]["profiles"]["across"]["plane"] = json!({ "normal": [1, 0, 0], "x": [0, 1, 0] });
    held(&hole(&m, asked("blind_hole")), "hole_not_blind", path);

    // A hole wholly within a wider one on its axis has no wall of its own left.
    let m = plate(
        [40.0, 30.0, 8.0],
        &[
            ("a", circle(0.0, 0.0, 6.0), ALL),
            ("b", circle(0.0, 0.0, 9.0), ALL),
        ],
    );
    let e = hole(&m, asked("through_hole"));
    let p = held(&e, "hole_missing", "requirements.holes.h");
    figure(&p.details["holes"][0]["insideDiameterMm"], 9.0);
}

#[test]
fn a_hole_that_runs_out_over_the_edge_is_no_hole_though_its_wall_is_there() {
    // The edge is at 20, the axis at 18, the radius 3: the wall is open where cos a > 2/3.
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(18.0, 0.0, 6.0), ALL)]);
    let e = of(&m);
    assert_eq!((e.status(), e.problems.len()), ("ready", 0));
    let found = e.parts[0].measures.as_ref().unwrap();
    assert_eq!((found.cylinder_faces, found.rounds[0].side), (1, "hole"));
    assert_eq!(
        codes(&e.undetermined),
        [("hole_breaks_edge", "parts.p.features.a")]
    );

    let asked = json!({ "feature": "a", "kind": "through_hole", "diameter": 6 });
    let e = hole(&m, asked.clone());
    let p = held(&e, "hole_breaks_edge", "requirements.holes.h");
    let h = &p.details["holes"][0];
    figure(&h["openDeg"], 2.0 * (2.0_f64 / 3.0).acos().to_degrees());
    figure(&h["point"][0], 20.0);
    figure(&h["point"][1].as_f64().unwrap().abs().into(), 5_f64.sqrt());

    // Half a hundredth inside it is whole; the wall is as thin as that, and that is told.
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(16.995, 0.0, 6.0), ALL)]);
    met(&hole(&m, asked.clone()));
    let mut asked = asked;
    asked["edge"] = json!(1);
    let e = hole(&m, asked);
    let p = held(&e, "wall_too_thin", "requirements.holes.h.edge");
    figure(&p.details["holes"][0]["nearest"]["gapMm"], 0.005);

    // Out of the edge at the top alone, over a step, it is none either.
    let m = plate(
        [40.0, 30.0, 8.0],
        &[
            ("a", circle(9.0, 0.0, 6.0), ALL),
            ("step", rectangle([11.0, 21.0], [-20.0, 20.0]), [5.0, 9.0]),
        ],
    );
    assert_eq!(of(&m).status(), "ready");
    let e = hole(&m, json!({ "feature": "a", "kind": "through_hole" }));
    held(&e, "hole_breaks_edge", "requirements.holes.h");
}

#[test]
fn a_slot_is_a_slot_and_a_round_hole_is_not() {
    let m = plate([40.0, 30.0, 8.0], &[("a", slot(2.0, 1.0, 6.0, 16.0), ALL)]);
    assert!(of(&m).undetermined.is_empty());
    let asked = |w: f64, l: f64, x: f64| json!({ "feature": "a", "kind": "slot", "diameter": w, "length": l, "at": [[x, 1, 4]] });
    let e = hole(&m, asked(6.0, 16.0, 2.0));
    met(&e);
    let h = &e.facts()["requirements"]["holes"]["h"]["found"]["holes"][0];
    figure(&h["lengthMm"], 16.0);
    figure(&h["diameterMm"], 6.0);
    let path = |f: &str| format!("requirements.holes.h.{f}");
    held(
        &hole(&m, asked(5.0, 16.0, 2.0)),
        "slot_wrong",
        &path("diameter"),
    );
    held(
        &hole(&m, asked(6.0, 15.0, 2.0)),
        "slot_wrong",
        &path("length"),
    );
    held(
        &hole(&m, asked(6.0, 16.0, 2.01)),
        "hole_misplaced",
        &path("at"),
    );
    // To the edge of the plate along Y it is 15 − 1 − 3, along X 20 − 2 − 8.
    let mut near = asked(6.0, 16.0, 2.0);
    near["edge"] = json!(10);
    met(&hole(&m, near.clone()));
    near["edge"] = json!(10.001);
    held(&hole(&m, near), "wall_too_thin", &path("edge"));

    // Each asked for as the other.
    let e = hole(&m, json!({ "feature": "a", "kind": "through_hole" }));
    held(&e, "slot_wrong", &path("kind"));
    let e = hole(&m, json!({ "kind": "through_hole", "at": [[2, 1, 0]] }));
    held(&e, "slot_wrong", &path("kind"));
    let round = plate([40.0, 30.0, 8.0], &[("a", circle(2.0, 1.0, 6.0), ALL)]);
    let e = hole(&round, json!({ "feature": "a", "kind": "slot" }));
    held(&e, "slot_wrong", &path("kind"));

    // Two rounds and what is between them make the very same slot. Two rounds alone do not.
    let ends = |more: bool| {
        let mut all = vec![
            ("a", circle(-3.0, 1.0, 6.0), ALL),
            ("b", circle(7.0, 1.0, 6.0), ALL),
        ];
        if more {
            all.push(("c", rectangle([-3.0, 7.0], [-2.0, 4.0]), ALL));
        }
        plate([40.0, 30.0, 8.0], &all)
    };
    let mut asked = asked(6.0, 16.0, 2.0);
    asked["feature"] = json!("holed");
    met(&hole(&ends(true), asked.clone()));
    // Wherever along it the point is nearest one of the rounds, it is the middle that counts.
    for x in [2.4, 1.6] {
        let mut off = asked.clone();
        off["at"] = json!([[x, 1, 0]]);
        let e = hole(&ends(true), off);
        let p = held(&e, "hole_misplaced", &path("at"));
        figure(&p.details["holes"][0]["offMm"], 0.4);
    }
    let e = hole(
        &ends(true),
        json!({ "feature": "a", "kind": "through_hole" }),
    );
    held(&e, "holes_merged", "requirements.holes.h");
    assert!(!hole(&ends(false), asked).passes());

    // Two cutters of it at one place make one, and one was asked for of each.
    let twice = plate(
        [40.0, 30.0, 8.0],
        &[
            ("a", slot(2.0, 1.0, 6.0, 16.0), ALL),
            ("b", slot(2.0, 1.0, 6.0, 16.0), ALL),
        ],
    );
    let e = hole(&twice, json!({ "feature": "holed", "kind": "slot" }));
    held(&e, "hole_count_wrong", "requirements.holes.h");

    // One with a floor is what was asked for only where that is said.
    let m = plate(
        [40.0, 30.0, 8.0],
        &[("a", slot(0.0, 0.0, 6.0, 16.0), [5.0, 9.0])],
    );
    let e = hole(&m, json!({ "feature": "a", "kind": "slot" }));
    held(&e, "hole_not_through", &path("kind"));
    met(&hole(
        &m,
        json!({ "feature": "a", "kind": "slot", "through": false }),
    ));
}

#[test]
fn the_material_that_is_left_is_held_to_the_figure() {
    // The bore ends at x + 3 and the plate at 20.
    let m = |x: f64| plate([40.0, 30.0, 8.0], &[("a", circle(x, 0.0, 6.0), ALL)]);
    let asked = json!({ "feature": "a", "kind": "through_hole", "edge": 2 });
    met(&hole(&m(15.0), asked.clone()));
    let e = hole(&m(15.001), asked.clone());
    let p = held(&e, "wall_too_thin", "requirements.holes.h.edge");
    let h = &p.details["holes"][0];
    figure(&h["nearest"]["gapMm"], 1.999);
    figure(&h["nearest"]["span"][1][0], 20.0);
    assert_eq!(h["feature"], "a");

    // Asked of the whole part, and not of a hole.
    let e = wall(&m(15.0), 2.0);
    assert_eq!((e.status(), state(&e, "w").as_str()), ("ready", "met"));
    let e = wall(&m(15.001), 2.0);
    let p = held(&e, "wall_too_thin", "requirements.walls.w.least");
    figure(&p.details["nearest"]["gapMm"], 1.999);
    let e = wall(&m(15.001), 1.999);
    assert_eq!(state(&e, "w"), "met");

    // Between two holes, 8 from axis to axis.
    let two = |x: f64| {
        let all = [
            ("a", circle(0.0, 0.0, 6.0), ALL),
            ("b", circle(x, 0.0, 6.0), ALL),
        ];
        plate([40.0, 30.0, 8.0], &all)
    };
    met(&hole(&two(8.0), asked.clone()));
    let e = hole(&two(7.999), asked.clone());
    held(&e, "wall_too_thin", "requirements.holes.h.edge");
    assert_eq!(state(&wall(&two(8.0), 2.0), "w"), "met");
    assert_eq!(state(&wall(&two(7.999), 2.0), "w"), "failed");

    // A boss on the plate 1 from the hole takes no material from beside it, and what goes in under
    // it and out over its near side does not either.
    let mut m = m(0.0);
    let p = &mut m["parts"]["p"];
    p["profiles"]["boss"] = json!({ "loops": circle(9.0, 0.0, 10.0) });
    p["features"]["boss"] = json!({ "op": "extrude", "profile": "boss", "from": 8, "to": 14 });
    p["features"]["both"] = json!({ "op": "union", "of": ["holed", "boss"] });
    p["body"] = json!("both");
    met(&hole(&m, asked.clone()));

    // Under the floor of a blind hole.
    let m = plate(
        [40.0, 30.0, 8.0],
        &[("a", circle(0.0, 0.0, 6.0), [1.5, 9.0])],
    );
    let blind = |edge: f64| json!({ "feature": "a", "kind": "blind_hole", "edge": edge });
    met(&hole(&m, blind(1.5)));
    let e = hole(&m, blind(1.501));
    held(&e, "wall_too_thin", "requirements.holes.h.edge");
    // The plate itself, of which no hole has a say.
    let e = wall(
        &plate([40.0, 30.0, 8.0], &[("a", circle(0.0, 0.0, 6.0), ALL)]),
        8.0,
    );
    assert_eq!(state(&e, "w"), "met");
    let e = wall(
        &plate([40.0, 30.0, 8.0], &[("a", circle(0.0, 0.0, 6.0), ALL)]),
        8.001,
    );
    held(&e, "wall_too_thin", "requirements.walls.w.least");
}

#[test]
fn a_wall_that_grows_thicker_one_way_is_as_thin_as_its_thin_end() {
    // Seen along Y: flat below, its top rising by so many degrees from `end` high.
    let wedge = |deg: f64, end: f64| {
        let mut m = plate([40.0, 30.0, 8.0], &[]);
        let high = end + 40.0 * deg.to_radians().tan();
        let mut outline = vec![[0.0, 0.0], [40.0, 0.0], [40.0, high]];
        if end > 0.0 {
            outline.push([0.0, end]);
        }
        let p = &mut m["parts"]["p"];
        p["profiles"]["plate"] = json!({ "loops": { "o": { "polygon": outline } } });
        p["features"].as_object_mut().unwrap().remove("holed");
        p["body"] = json!("plate");
        m
    };
    for deg in [3.0, 10.0, 15.0, 30.0, 44.0] {
        let e = wall(&wedge(deg, 0.2), 1.0);
        let p = held(&e, "wall_too_thin", "requirements.walls.w.least");
        println!("{deg}: {}", p.details);
        figure(
            &e.facts()["requirements"]["walls"]["w"]["found"]["nearest"]["gapMm"],
            0.2,
        );
        assert_eq!(state(&wall(&wedge(deg, 1.2), 1.0), "w"), "met", "{deg}");
    }
    // An edge is no wall, whatever its angle, nor are the two sides of a chamfer.
    for m in [wedge(30.0, 0.0), wedge(45.0, 0.2), wedge(60.0, 0.2)] {
        assert_eq!(state(&wall(&m, 1.0), "w"), "met");
    }
}

#[test]
fn a_hole_of_another_size_or_elsewhere_is_not_the_one() {
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(5.0, 2.0, 6.0), ALL)]);
    let path = |f: &str| format!("requirements.holes.h.{f}");
    for from in [json!({ "feature": "a" }), json!({})] {
        let asked = |d: f64, x: f64| {
            let mut v = from.clone();
            v["kind"] = json!("through_hole");
            v["diameter"] = json!(d);
            v["at"] = json!([[x, 2, 0]]);
            v
        };
        met(&hole(&m, asked(6.0, 5.0)));
        let e = hole(&m, asked(6.01, 5.0));
        let p = held(&e, "hole_diameter_wrong", &path("diameter"));
        let h = &p.details["holes"][0];
        figure(&h["expectedMm"], 6.01);
        figure(&h["foundMm"], 6.0);
        let e = hole(&m, asked(6.0, 5.01));
        let p = held(&e, "hole_misplaced", &path("at"));
        figure(&p.details["holes"][0]["offMm"], 0.01);
        // As much is let pass where that is said.
        let mut wide = asked(6.0, 5.01);
        wide["tolerance"] = json!(0.011);
        met(&hole(&m, wide));
    }
    // Where there is nothing near the point there is no hole that is out of place.
    let e = hole(&m, json!({ "kind": "through_hole", "at": [[-10, 0, 0]] }));
    held(&e, "hole_missing", "requirements.holes.h");
    // A square turn from the way it was to go.
    let e = hole(
        &m,
        json!({ "feature": "a", "kind": "through_hole", "axis": [1, 0, 0] }),
    );
    let p = held(&e, "hole_misplaced", &path("axis"));
    figure(&p.details["holes"][0]["tiltDeg"], 90.0);
    // Neither a number that its own places gainsay.
    let e = hole(
        &m,
        json!({ "kind": "through_hole", "count": 2, "at": [[5, 2, 0]] }),
    );
    held(&e, "requirement_invalid", &path("count"));
}

/// A block with a channel of 20 along Y down to `floor`, and a pin of 6 along X through it at 12.
fn fork(floor: f64) -> Value {
    let mut m = plate(
        [40.0, 30.0, 20.0],
        &[
            (
                "channel",
                rectangle([-10.0, 10.0], [-20.0, 20.0]),
                [floor, 21.0],
            ),
            ("pin", circle(0.0, 12.0, 6.0), [-30.0, 30.0]),
        ],
    );
    m["parts"]["p"]["profiles"]["pin"]["plane"] = json!({ "normal": [1, 0, 0], "x": [0, 1, 0] });
    m
}

#[test]
fn a_bore_in_several_round_faces_is_one_hole() {
    // Its two cheeks 5 apart from the pin at the top and 5 from it at the least.
    let m = fork(5.0);
    let e = hole(
        &m,
        json!({
            "feature": "pin", "kind": "through_hole", "count": 1, "diameter": 6,
            "at": [[0, 0, 12]], "axis": [1, 0, 0], "edge": 5,
        }),
    );
    met(&e);
    let rounds = &e.parts[0].measures.as_ref().unwrap();
    assert_eq!(rounds.cylinder_faces, 2);
    let h = &e.facts()["requirements"]["holes"]["h"]["found"];
    assert_eq!(
        (&h["count"], &h["holes"][0]["faces"]),
        (&json!(1), &json!(2))
    );
    // Where the channel comes down to the axis alone, the wall below runs on from cheek to cheek.
    let e = hole(
        &fork(12.0),
        json!({ "feature": "pin", "kind": "through_hole" }),
    );
    met(&e);
    let h = &e.facts()["requirements"]["holes"]["h"];
    assert_eq!(h["found"]["holes"][0]["windows"], 1);

    // Drilled from both faces to the middle.
    let both = [
        ("up", circle(0.0, 0.0, 6.0), [-1.0, 4.0]),
        ("down", circle(0.0, 0.0, 6.0), [4.0, 9.0]),
    ];
    let m = plate([40.0, 30.0, 8.0], &both);
    met(&hole(
        &m,
        json!({ "kind": "through_hole", "count": 1, "diameter": 6 }),
    ));
    met(&hole(
        &m,
        json!({ "feature": "holed", "kind": "through_hole", "count": 1 }),
    ));

    // A web of 2 left between them, and neither goes through.
    let mut web = both;
    web[0].2 = [-1.0, 3.0];
    web[1].2 = [5.0, 9.0];
    let m = plate([40.0, 30.0, 8.0], &web);
    let e = hole(&m, json!({ "feature": "holed", "kind": "through_hole" }));
    let p = held(&e, "hole_not_through", "requirements.holes.h.kind");
    assert_eq!(p.details["holesInAll"], 2);
    met(&hole(
        &m,
        json!({ "feature": "holed", "kind": "blind_hole", "count": 2, "edge": 2 }),
    ));

    // The wider mouth of a stepped hole is no second one, and what is through is the narrow part.
    let step = [
        ("a", circle(0.0, 0.0, 6.0), ALL),
        ("b", circle(0.0, 0.0, 12.0), [5.0, 9.0]),
    ];
    let m = plate([40.0, 30.0, 8.0], &step);
    met(&hole(&m, json!({ "kind": "through_hole", "count": 1 })));
    let e = hole(
        &m,
        json!({ "feature": "a", "kind": "through_hole", "at": [[0, 0, 0]] }),
    );
    met(&e);
}

/// A tube along X, 40 long and turned: 12 inside and 20 outside, with `cross` cut out of it along Z
/// at 20, 5 wide, from `from` up.
fn tube(from: f64) -> Value {
    json!({
        "schema": "hsa.parametric-model/v1",
        "parts": { "p": {
            "profiles": {
                "wall": { "loops": rectangle([0.0, 40.0], [6.0, 10.0]) },
                "cross": {
                    "plane": { "origin": [20, 0, 0], "normal": [0, 0, 1], "x": [1, 0, 0] },
                    "loops": circle(0.0, 0.0, 5.0),
                },
            },
            "features": {
                "tube": { "op": "revolve", "profile": "wall", "axis": { "direction": [1, 0] } },
                "cross": { "op": "extrude", "profile": "cross", "from": from, "to": 12 },
                "holed": { "op": "cut", "from": "tube", "tools": ["cross"] },
            },
            "body": "holed",
        } },
        "occurrences": { "p": { "part": "p" } },
    })
}

#[test]
fn holes_of_a_turned_part_and_along_other_axes() {
    let bore = json!({
        "feature": "tube", "kind": "through_hole", "diameter": 12, "at": [[7, 0, 0]], "axis": [1, 0, 0],
    });
    let cross = json!({
        "feature": "cross", "kind": "through_hole", "diameter": 5, "at": [[20, 0, 0]], "axis": [0, 0, 1],
    });
    // Across both walls, and through one of them.
    for (from, faces) in [(-12.0, 2), (0.0, 1)] {
        let m = tube(from);
        met(&hole(&m, bore.clone()));
        let e = hole(&m, cross.clone());
        met(&e);
        let h = &e.facts()["requirements"]["holes"]["h"]["found"]["holes"][0];
        assert_eq!(h["faces"], faces);
        // Its wall is 10 − 6 everywhere, by round faces against each other.
        assert_eq!(state(&wall(&m, 4.0), "w"), "met");
        assert_eq!(state(&wall(&m, 4.001), "w"), "failed");
    }
    // At a mouth in a round face the material runs out to nothing, so there is no least of it, and
    // that is said.
    let mut edge = cross;
    edge["edge"] = json!(1);
    let e = hole(&tube(0.0), edge);
    held(&e, "requirement_unproven", "requirements.holes.h");
    assert_eq!(state(&e, "h"), "unproven");
}

#[test]
fn what_cannot_be_told_is_not_told_as_met() {
    // Into a hollow that has no other way out: through the wall, and through nothing else.
    let mut m = plate(
        [40.0, 30.0, 20.0],
        &[
            ("hollow", rectangle([-10.0, 10.0], [-8.0, 8.0]), [5.0, 15.0]),
            ("vent", circle(0.0, 0.0, 4.0), [10.0, 21.0]),
        ],
    );
    let asked = |kind: &str| json!({ "feature": "vent", "kind": kind });
    let e = hole(&m, asked("through_hole"));
    held(&e, "requirement_unproven", "requirements.holes.h");
    // With one more way out it is a hole through a wall like any other.
    m["parts"]["p"]["profiles"]["way"] = json!({ "loops": circle(5.0, 0.0, 4.0) });
    let f = &mut m["parts"]["p"]["features"];
    f["way"] = json!({ "op": "extrude", "profile": "way", "from": -1, "to": 10 });
    f["holed"]["tools"] = json!(["hollow", "vent", "way"]);
    met(&hole(&m, asked("through_hole")));

    // A part that was not made has no holes to look at. That it was not made comes first.
    let mut m = plate([40.0, 30.0, 8.0], &[("a", circle(0.0, 0.0, 6.0), ALL)]);
    m["parts"]["p"]["profiles"]["a"] = json!({ "loops": rectangle([-30.0, 30.0], [-1.0, 1.0]) });
    let e = hole(&m, json!({ "feature": "a", "kind": "through_hole" }));
    assert_eq!(
        (e.status(), state(&e, "h").as_str()),
        ("failed", "unproven")
    );
    assert!(codes(&e.problems).contains(&("requirement_unproven", "requirements.holes.h")));
}

#[test]
fn a_change_of_a_parameter_leaves_the_requirements_true() {
    let mut v = json_of(include_str!("fixtures/stand-r1.json"));
    let ring = |part: &str| {
        json!({
            "part": part, "feature": "bolt_ring", "kind": "through_hole",
            "count": { "param": "N" }, "diameter": { "param": "bolt" }, "edge": 4.8,
        })
    };
    v["requirements"] = json!({
        "schema": "hsa.requirements/v1",
        "holes": {
            "bracket": ring("bracket"),
            // 38 to the edge, less 29 to the axis and 4.2 to the wall.
            "flange": ring("flange"),
            "center": {
                "part": "bracket", "feature": "bore_tool", "kind": "through_hole",
                "diameter": { "param": "D" }, "at": [[{ "param": "x" }, { "param": "y" }, 0]],
            },
        },
        "walls": { "sleeve": { "part": "sleeve", "least": 2 } },
    });
    let five = model(&v);
    let count = |e: &Examined| {
        let all = &e.facts()["requirements"]["holes"];
        [
            &all["bracket"]["found"]["count"],
            &all["flange"]["found"]["count"],
        ]
        .map(Value::clone)
    };
    let e = made(&five);
    assert_eq!((e.status(), count(&e)), ("ready", [json!(5), json!(5)]));
    let seven = edited(&five, &set(&[("parameters.N.value", json!(7))])).unwrap();
    let e = made(&seven);
    assert_eq!((e.status(), count(&e)), ("ready", [json!(7), json!(7)]));
    // The figure asked for is what fails when it is a hair more.
    let to = set(&[("requirements.holes.flange.edge", json!(4.801))]);
    let e = made(&edited(&seven, &to).unwrap());
    let p = held(&e, "wall_too_thin", "requirements.holes.flange.edge");
    assert_eq!(p.details["holesInAll"], 7);
    figure(&p.details["holes"][0]["nearest"]["gapMm"], 4.8);
    // Asked for by a number that does not follow, five are not seven.
    let to = set(&[("requirements.holes.flange.count", json!(5))]);
    let e = made(&edited(&seven, &to).unwrap());
    held(&e, "hole_count_wrong", "requirements.holes.flange.count");
}

#[test]
fn what_is_not_required_is_remarked_on_and_bars_nothing() {
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(18.0, 0.0, 6.0), ALL)]);
    let asked = json!({ "feature": "a", "kind": "through_hole", "required": false });
    let e = hole(&m, asked);
    assert_eq!((e.status(), e.passes()), ("ready", true));
    assert_eq!(state(&e, "h"), "failed");
    let p: Vec<_> = e.cautions().collect();
    assert_eq!((p.len(), p[0].code), (1, "hole_breaks_edge"));
}

#[test]
fn a_part_in_the_way_of_another_comes_before_what_is_asked_of_it() {
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(18.0, 0.0, 6.0), ALL)]);
    let asked = json!({ "h": { "part": "p", "feature": "a", "kind": "through_hole" } });
    let mut m = asking(&m, asked, json!({}));
    m["occurrences"]["q"] = json!({ "part": "p", "place": [{ "translate": [5, 0, 0] }] });
    assert_eq!(of(&m).status(), "interference");
    m["occurrences"]["q"]["place"][0]["translate"] = json!([60, 0, 0]);
    assert_eq!(of(&m).status(), "unmet");
}

#[test]
fn a_remark_says_how_to_have_it_judged() {
    for (tool, from_to, code, then) in [
        (
            circle(0.0, 0.0, 6.0),
            [3.0, 9.0],
            "hole_not_through",
            "ready",
        ),
        (circle(18.0, 0.0, 6.0), ALL, "hole_breaks_edge", "unmet"),
        (circle(40.0, 0.0, 6.0), ALL, "hole_missing", "unmet"),
    ] {
        let m = plate([40.0, 30.0, 8.0], &[("a", tool, from_to)]);
        let e = of(&m);
        let [p] = e.undetermined.as_slice() else {
            panic!("{:#?}", e.undetermined);
        };
        assert_eq!((p.code, p.is_error()), (code, false));
        assert_eq!((p.object.kind, p.object.id.as_str()), ("feature", "a"));
        // It stands beside the problems and not among them, and in nothing that is saved.
        assert!(!e.problems.iter().any(|p| p.code == code));
        assert_eq!(e.report()["undetermined"][0]["code"], code);
        assert!(!e.facts().to_string().contains(code));
        let add = p.details["declare"].as_object().unwrap();
        let add = add.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let e = made(&edited(&model(&m), &add).unwrap());
        assert_eq!(e.status(), then);
        assert!(e.undetermined.is_empty(), "{:#?}", e.undetermined);
    }
}

#[test]
fn a_package_carries_what_was_asked_and_shown() {
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(0.0, 0.0, 6.0), ALL)]);
    let asked = json!({ "feature": "a", "kind": "through_hole", "diameter": 6, "edge": 5 });
    let packed = |v: &Value, d: f64| {
        let mut v = v.clone();
        v["requirements"]["holes"]["h"]["diameter"] = json!(d);
        let m = model(&v);
        let s = Saved {
            project: "Tấm thử".into(),
            revision: "R1".into(),
            name: "Bản đầu".into(),
            note: String::new(),
            created_at: NOW.into(),
            content_hash: m.content_hash(),
            model: m.value(),
        };
        let yes = Evidence::new(&s.project, "R1", &s.content_hash, 3, NOW);
        package(&Ctx::new(), &s, &yes, None, NOW)
    };
    let mut part = asked;
    part["part"] = json!("p");
    let m = asking(
        &m,
        json!({ "h": part }),
        json!({ "w": { "part": "p", "least": 8 } }),
    );
    let p = packed(&m, 6.0).unwrap_or_else(|e| panic!("{e}"));
    assert!(verify(&p.bytes, &Ctx::new()).is_ok());
    let read = |name: &str| -> Value {
        let mut z = zip::ZipArchive::new(Cursor::new(&p.bytes)).unwrap();
        let mut text = String::new();
        z.by_name(name).unwrap().read_to_string(&mut text).unwrap();
        json_of(&text)
    };
    let told = &read("review.json")["requirements"];
    assert_eq!(
        (&told["holes"]["h"]["state"], &told["walls"]["w"]["state"]),
        (&json!("met"), &json!("met"))
    );
    let manifest = read("manifest.json");
    let line = manifest["checks"].as_array().unwrap();
    let line = line
        .iter()
        .find(|c| c["kind"] == "requirements")
        .expect("a line of its own");
    assert_eq!(
        (&line["holds"], &line["required"], &line["requiredMet"]),
        (&json!(true), &json!(2), &json!(2))
    );

    // One that is not as asked is no package at all.
    assert!(packed(&m, 6.5).is_err());
    // Nor does one open whose answer was put otherwise.
    let mut files = Vec::new();
    let mut z = zip::ZipArchive::new(Cursor::new(&p.bytes)).unwrap();
    for k in 0..z.len() {
        let mut f = z.by_index(k).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        files.push((f.name().unwrap().into_owned(), data));
    }
    let at = files.iter().position(|f| f.0 == "review.json").unwrap();
    let mut told: Value = serde_json::from_slice(&files[at].1).unwrap();
    told["requirements"]["holes"]["h"]["expected"]["edgeMm"] = json!(6);
    files[at].1 = serde_json::to_vec_pretty(&told).unwrap();
    let sum = json!(sha256_hex(&files[at].1));
    let long = json!(files[at].1.len());
    let at = files.iter().position(|f| f.0 == "manifest.json").unwrap();
    let mut m: Value = serde_json::from_slice(&files[at].1).unwrap();
    let mut listed = m["files"].as_array_mut().unwrap().iter_mut();
    let line = listed.find(|f| f["path"] == "review.json").unwrap();
    (line["sha256"], line["bytes"]) = (sum, long);
    files[at].1 = serde_json::to_vec_pretty(&m).unwrap();
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(&data).unwrap();
    }
    assert!(verify(&z.finish().unwrap().into_inner(), &Ctx::new()).is_err());
}

#[test]
fn what_is_asked_has_to_say_something_and_of_something_there() {
    let m = plate([40.0, 30.0, 8.0], &[("a", circle(0.0, 0.0, 6.0), ALL)]);
    let no = |holes: Value, walls: Value| -> Vec<(&'static str, String)> {
        let v = asking(&m, holes, walls);
        let all = match Model::read(&v) {
            Ok(m) => resolve(&m).expect_err("it is refused"),
            Err(p) => p,
        };
        all.iter().map(|p| (p.code, p.path.clone())).collect()
    };
    let one = |v: Value| {
        let mut full = json!({ "part": "p", "kind": "through_hole", "feature": "a" });
        for (k, v) in v.as_object().unwrap() {
            full[k] = v.clone();
        }
        json!({ "h": full })
    };
    let at = |f: &str| format!("requirements.holes.h.{f}");
    for (wrong, code, path) in [
        (json!({ "part": "q" }), "reference_missing", "part"),
        (json!({ "feature": "q" }), "reference_missing", "feature"),
        (
            json!({ "count": { "param": "q" } }),
            "reference_missing",
            "count",
        ),
        (json!({ "count": 0 }), "requirement_invalid", "count"),
        (json!({ "diameter": 0 }), "requirement_invalid", "diameter"),
        (json!({ "edge": -1 }), "requirement_invalid", "edge"),
        (
            json!({ "tolerance": 2 }),
            "requirement_invalid",
            "tolerance",
        ),
        (json!({ "axis": [0, 0, 0] }), "axis_invalid", "axis"),
        (
            json!({ "diameter": { "deg": 3 } }),
            "unit_mismatch",
            "diameter",
        ),
        (json!({ "length": 9 }), "field_unknown", "length"),
        (json!({ "kind": "notch" }), "type_wrong", "kind"),
        (json!({ "required": 1 }), "type_wrong", "required"),
        (json!({ "at": [] }), "type_wrong", "at"),
        (
            json!({ "kind": "slot", "diameter": 6, "length": 6 }),
            "requirement_invalid",
            "length",
        ),
    ] {
        assert_eq!(
            no(one(wrong.clone()), json!({})),
            [(code, at(path))],
            "{wrong}"
        );
    }
    let bare = json!({ "h": { "part": "p", "kind": "through_hole" } });
    assert_eq!(
        no(bare, json!({})),
        [("requirement_invalid", "requirements.holes.h".to_string())]
    );
    let gone = json!({ "w": { "part": "q", "least": 2 } });
    assert_eq!(
        no(json!({}), gone),
        [("reference_missing", "requirements.walls.w.part".to_string())]
    );
    let many: serde_json::Map<String, Value> = (0..=MAX_WALLS)
        .map(|k| (format!("w{k}"), json!({ "part": "p", "least": 2 })))
        .collect();
    assert_eq!(
        no(json!({}), Value::Object(many)),
        [("limit_exceeded", "requirements.walls".to_string())]
    );

    // A tool that is in the part only as copies of it, and one that cuts nothing round.
    let mut r = ring(2, 60.0);
    let e = hole(&r, json!({ "feature": "one", "kind": "through_hole" }));
    let p = held(&e, "requirement_invalid", "requirements.holes.h.feature");
    assert!(p.reason.contains("“ring”"), "{}", p.reason);
    r["parts"]["p"]["profiles"]["one"]["loops"] = rectangle([9.0, 11.0], [-1.0, 1.0]);
    let e = hole(&r, json!({ "feature": "ring", "kind": "through_hole" }));
    held(&e, "requirement_invalid", "requirements.holes.h.feature");
}

/// Rounds thrown at a plate that stands askew, each told by plain figures of circles and lines: it
/// is met just where it lies clear of the rim and of the others, and otherwise fails for the reason
/// the figures give. What is left beside it is the least of the same figures.
#[test]
fn holes_thrown_at_a_plate_come_out_as_their_figures_say() {
    let mut seed = 20_261_226_u64;
    let mut next = |low: f64, high: f64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        // To a tenth of a thousandth, so that the figures of the model are these.
        let part = (seed >> 33) as f64 / (1_u64 << 31) as f64;
        ((low + (high - low) * part) * 1e4).round() / 1e4
    };
    let (w, d, h) = (30.0, 22.0, 9.0);
    let mut told = std::collections::BTreeMap::new();
    let (mut tried, mut whole) = (0, 0);
    while tried < 150 {
        let turn = next(-80.0, 80.0).to_radians();
        let at = [next(-40.0, 40.0), next(-40.0, 40.0), next(-40.0, 40.0)];
        let holes: Vec<[f64; 4]> = (0..3)
            .map(|_| {
                let floor = if next(0.0, 1.0) < 0.3 {
                    next(1.0, 5.0)
                } else {
                    -1.0
                };
                [next(-15.0, 15.0), next(-11.0, 11.0), next(1.5, 4.5), floor]
            })
            .collect();
        // How far each is from the rim, and from each other: below nothing where they meet.
        let rim = |a: &[f64; 4]| (w / 2.0 - a[0].abs() - a[2]).min(d / 2.0 - a[1].abs() - a[2]);
        let from = |a: &[f64; 4], b: &[f64; 4]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let gap = |a: &[f64; 4], b: &[f64; 4]| from(a, b) - a[2] - b[2];
        let within = |a: &[f64; 4], b: &[f64; 4]| b[2] - a[2] - from(a, b);
        let others = |k: usize| {
            holes
                .iter()
                .enumerate()
                .filter(move |x| x.0 != k)
                .map(|x| x.1)
        };
        // A hair either way is a case of its own, as is one inside another.
        let plain = (0..3).all(|k| {
            let a = &holes[k];
            let clear = |b| gap(a, b).abs() > 0.01 && within(a, b) < -0.01 && within(b, a) < -0.01;
            rim(a).abs() > 0.01 && others(k).all(clear)
        });
        if !plain {
            continue;
        }
        tried += 1;
        let ids = ["a", "b", "c"];
        let tools: Vec<_> = holes
            .iter()
            .zip(ids)
            .map(|(a, id)| (id, circle(a[0], a[1], 2.0 * a[2]), [a[3], h + 1.0]))
            .collect();
        let mut m = plate([w, d, h], &tools);
        let (n, y) = (
            [0.0, turn.sin(), turn.cos()],
            [0.0, turn.cos(), -turn.sin()],
        );
        let plane = json!({ "origin": at, "normal": n, "x": [1, 0, 0] });
        for id in ["plate", "a", "b", "c"] {
            m["parts"]["p"]["profiles"][id]["plane"] = plane.clone();
        }
        let asked: serde_json::Map<String, Value> = holes
            .iter()
            .zip(ids)
            .map(|(a, id)| {
                // With the way across to the normal by the right hand.
                let place = [0, 1, 2].map(|k| at[k] + [a[0], 0.0, 0.0][k] + a[1] * y[k]);
                let kind = if a[3] > 0.0 {
                    "blind_hole"
                } else {
                    "through_hole"
                };
                let v = json!({
                    "part": "p", "feature": id, "kind": kind, "diameter": 2.0 * a[2],
                    "at": [place], "axis": n, "tolerance": 1e-5, "edge": 1e-3,
                });
                (id.to_string(), v)
            })
            .collect();
        // Where all three are whole, the thinnest of the plate is the least left beside any of them,
        // or it is the plate itself.
        let all = (0..3).map(|k| {
            let a = &holes[k];
            let least = others(k).map(|b| gap(a, b)).fold(rim(a), f64::min);
            if a[3] > 0.0 { least.min(a[3]) } else { least }
        });
        let thinnest = all.fold(h, f64::min);
        let walls = json!({
            "met": { "part": "p", "least": thinnest },
            "failed": { "part": "p", "least": thinnest + 1e-3 },
        });
        let walls = if thinnest > 0.0 { walls } else { json!({}) };
        let e = of(&asking(&m, Value::Object(asked), walls));
        for (id, w) in e.facts()["requirements"]["walls"].as_object().unwrap() {
            assert_eq!(w["state"], json!(id), "{holes:?} {thinnest}: {w:#}");
            whole += 1;
        }
        if e.status() == "failed" {
            // Cut in two. There is nothing to ask of it.
            continue;
        }
        let facts = e.facts();
        for (k, id) in ids.iter().enumerate() {
            let a = &holes[k];
            let answer = &facts["requirements"]["holes"][*id];
            let alone = others(k).all(|b| gap(a, b) > 0.0);
            let (due, codes) = match (rim(a) > 0.0, alone) {
                (true, true) => ("met", vec![]),
                (true, false) => ("failed", vec!["holes_merged", "hole_breaks_edge"]),
                (false, true) => ("failed", vec!["hole_breaks_edge"]),
                (false, false) => ("failed", vec!["hole_breaks_edge", "holes_merged"]),
            };
            let why = format!("{holes:?} {id}: {answer:#}");
            assert_eq!(answer["state"], due, "{why}");
            for c in answer["problems"].as_array().unwrap() {
                assert!(codes.contains(&c.as_str().unwrap()), "{why}");
            }
            if due == "met" {
                let least = others(k).map(|b| gap(a, b)).fold(rim(a), f64::min);
                let least = if a[3] > 0.0 { least.min(a[3]) } else { least };
                figure(&answer["found"]["holes"][0]["nearest"]["gapMm"], least);
            }
            *told.entry((due, codes.first().copied())).or_insert(0) += 1;
        }
    }
    // Every sort of them came up, and often.
    assert!(
        told.len() == 3 && told.values().all(|n| *n > 30),
        "{told:?}"
    );
    assert!(whole > 20, "{whole}");
}
