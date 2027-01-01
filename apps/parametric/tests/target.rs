//! What a target says, held to closed forms worked out here, and every way it can be wrong.

mod common;

use common::json_schema::fits;
use common::put;
use parametric::target::{LAW, SEGMENTS, Target, law, limits};
use serde_json::{Value, json};

const TWO: &str = include_str!("fixtures/round10/two-strokes.target.json");
const BAD: &str = include_str!("fixtures/round10/bad-targets.json");

fn two() -> Value {
    serde_json::from_str(TWO).expect("JSON")
}

fn schema() -> Value {
    let at = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/path-target.v1.schema.json"
    );
    serde_json::from_str(&std::fs::read_to_string(at).expect("the schema")).expect("JSON")
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1e-12)
}

#[test]
fn the_ends_the_middles_and_the_dwells_are_where_the_table_says() {
    let t = Target::alone(&two()).expect("a target");
    let rows = [
        (0.0, [-4.0, -2.0, 2.5]),
        (30.0, [-4.0, -2.0, 0.0]),
        (60.0, [-2.0, 2.0, 0.0]),
        (90.0, [0.0, 1.0, 0.0]),
        (120.0, [0.0, 1.0, 2.5]),
        (150.0, [1.0, -1.0, 2.5]),
        (180.0, [1.0, -1.0, 0.0]),
        (210.0, [4.0, 1.0, 0.0]),
        (240.0, [4.0, 1.0, 2.5]),
        (330.0, [-4.0, -2.0, 2.5]),
    ];
    for (k, (a, at)) in rows.into_iter().enumerate() {
        let w = t.at(a);
        assert!(near(w.at, at), "{a}: {w:?}");
        assert_eq!((w.segment, w.rate), (k, [0.0; 3]), "at rest at {a}");
        // The law is odd about its middle, so half the angle is half the way.
        let (b, to) = rows.get(k + 1).copied().unwrap_or((360.0, rows[0].1));
        let half = std::array::from_fn(|i| (at[i] + to[i]) / 2.0);
        assert!(near(t.at((a + b) / 2.0).at, half));
    }
    // A quarter into it s is 10/64 − 15/256 + 6/1024 = 106/1024, and s′ = 30·9/256.
    let w = t.at(37.5);
    let s = 106.0 / 1024.0;
    assert!(near(w.at, [-4.0 + 2.0 * s, -2.0 + 4.0 * s, 0.0]));
    let d = 30.0 * 9.0 / 256.0 / 30.0;
    assert!(near(w.rate, [2.0 * d, 4.0 * d, 0.0]));
    // Any turn is the first over again.
    for a in [-323.0, 37.0, 397.0, 1117.0] {
        assert!(near(t.at(a).at, t.at(37.0).at), "{a}");
    }
}

#[test]
fn the_law_is_at_rest_at_both_ends_and_its_rates_are_those_of_its_way() {
    assert_eq!(law(0.0), [0.0, 0.0, 0.0]);
    assert_eq!(law(1.0), [1.0, 0.0, 0.0]);
    for k in 1..100 {
        let (u, h) = (f64::from(k) / 100.0, 1e-5);
        let [_, d, e] = law(u);
        let [a, b] = [law(u - h), law(u + h)];
        assert!(((b[0] - a[0]) / (2.0 * h) - d).abs() < 1e-8);
        assert!(((b[1] - a[1]) / (2.0 * h) - e).abs() < 1e-7);
    }
}

#[test]
fn it_is_written_in_one_form_and_that_is_what_its_code_is_of() {
    let t = Target::alone(&two()).expect("a target");
    let again: Value = serde_json::from_slice(&t.bytes()).expect("JSON");
    assert_eq!(Target::alone(&again).expect("a target"), t);
    assert_eq!(again, t.value());
    assert_eq!(t.sha256(), springrep_sha(&t.bytes()));
    // What was left out is what is written.
    let mut less = two();
    for path in ["levels", "tolerance"] {
        put(&mut less, path, &Value::Null);
    }
    assert_eq!(Target::alone(&less).expect("a target").sha256(), t.sha256());
    // Anything else is another target.
    let mut other = two();
    put(&mut other, "segments.2.at", &json!([0, 1.000001, 0]));
    put(&mut other, "segments.3.at", &json!([0, 1.000001, 2.5]));
    assert_ne!(
        Target::alone(&other).expect("a target").sha256(),
        t.sha256()
    );
}

fn springrep_sha(bytes: &[u8]) -> String {
    lightdock::spec::sha256_hex(bytes)
}

#[test]
fn a_turn_may_begin_at_any_angle() {
    let mut v = two();
    put(&mut v, "start.angle", &json!(-15.5));
    for (k, s) in two()["segments"]
        .as_array()
        .expect("segments")
        .iter()
        .enumerate()
    {
        let to = s["to"].as_f64().expect("an angle") - 15.5;
        put(&mut v, &format!("segments.{k}.to"), &json!(to));
    }
    let (t, u) = (Target::alone(&two()).unwrap(), Target::alone(&v).unwrap());
    for a in [0.0, 14.2, 44.4, 200.0, 359.9] {
        assert!(near(t.at(a).at, u.at(a - 15.5).at), "{a}");
    }
}

#[test]
fn whatever_is_wrong_is_told_by_its_code_and_its_place() {
    let bad: Value = serde_json::from_str(BAD).expect("JSON");
    for case in bad["cases"].as_array().expect("cases") {
        let mut v = two();
        for (path, to) in case["set"].as_object().expect("a set") {
            put(&mut v, path, to);
        }
        let found = Target::alone(&v).expect_err("it is refused");
        let found: Vec<Value> = found.iter().map(|p| json!([p.code, p.path])).collect();
        assert_eq!(json!(found), case["due"], "{}", case["name"]);
    }
}

#[test]
fn no_number_that_is_none_gets_in() {
    // JSON has no way to write these: what a program sends for them is null, or not JSON at all.
    let mut v = two();
    v["segments"][0]["to"] = json!(f64::NAN);
    assert_eq!(Target::alone(&v).unwrap_err()[0].code, "type_wrong");
    assert!(serde_json::from_str::<Value>(&TWO.replace("2.5]},", "1e999]},")).is_err());
    let mut many = two();
    many["segments"] = json!(vec![two()["segments"][0].clone(); SEGMENTS[1] + 1]);
    assert_eq!(Target::alone(&many).unwrap_err()[0].code, "limit_exceeded");
}

#[test]
fn its_schema_takes_what_is_read_and_refuses_what_has_the_wrong_shape() {
    let s = schema();
    let ok = |v: &Value| fits(&s, &s, v);
    assert!(ok(&two()));
    assert!(ok(&Target::alone(&two()).unwrap().value()));
    // These are wrong in what they say and not in their shape; the program judges them.
    let shaped = [
        "angleGoesBack",
        "noLength",
        "drawsAndLifts",
        "travelsDown",
        "liftsTooLittle",
        "notAWholeTurn",
        "endsElsewhere",
        "sameIdTwice",
        "clearBelowDrawing",
    ];
    let bad: Value = serde_json::from_str(BAD).expect("JSON");
    for case in bad["cases"].as_array().expect("cases") {
        let mut v = two();
        for (path, to) in case["set"].as_object().expect("a set") {
            put(&mut v, path, to);
        }
        let name = case["name"].as_str().expect("a name");
        assert_eq!(ok(&v), shaped.contains(&name), "{name}");
    }
    let l = limits();
    let at = |p: &str| s.pointer(p).expect("it is there").clone();
    assert_eq!(at("/properties/law/const"), LAW);
    assert_eq!(at("/properties/segments/minItems"), l["segmentsFromTo"][0]);
    assert_eq!(at("/properties/segments/maxItems"), l["segmentsFromTo"][1]);
    assert_eq!(at("/$defs/segment/properties/kind/enum"), l["kinds"]);
    assert_eq!(at("/$defs/coordinate/maximum"), l["farthestMm"]);
    assert_eq!(at("/$defs/near/minimum"), l["toleranceMmFromTo"][0]);
    assert_eq!(
        at("/$defs/near/maximum").as_f64(),
        l["toleranceMmFromTo"][1].as_f64()
    );
}
