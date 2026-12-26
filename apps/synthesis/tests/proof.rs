//! The proof of the way: that it says of the task of the round what this test finds by itself, and
//! that it is no pass as soon as a cam is turned, a roller is another, or a line of the table is gone.

mod common;
#[path = "../../parametric/tests/common/json_schema.rs"]
mod json_schema;
#[path = "../../parametric/tests/common/round10.rs"]
mod round10;

use std::sync::OnceLock;

use common::*;
use parametric::conclusion::Status;
use parametric::model::Model;
use parametric::proof::{Checked, Round, What, at, check, judge, rows as rows_of};
use parametric::review::{Examined, examine};
use parametric::sweep::{Limits as Time, sweep};
use parametric::walk::Table;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

fn model() -> &'static Value {
    static MADE: OnceLock<Value> = OnceLock::new();
    MADE.get_or_init(|| made(&two_strokes()).model.value())
}

/// The model of the task with some places changed, and what is found of it.
fn found(changes: &[(&str, Value)]) -> (Examined, Checked) {
    let mut v = model().clone();
    for (path, to) in changes {
        *v.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = to.clone();
    }
    let m = Model::read(&v).unwrap_or_else(|p| panic!("{p:#?}"));
    let e = examine(&Ctx::new(), &m).expect("nobody stops it");
    let c = check(&Ctx::new(), &e).unwrap_or_else(|p| panic!("{p:?}"));
    (e, c)
}

fn proof(c: &Checked, scan: &Value) -> Value {
    let round = Round {
        project: "two-strokes",
        ..Round::default()
    };
    let p = c.proof(scan, &round).expect("there is a target");
    assert!(round10::shaped("hsa.path-proof/v1", &p), "{p:#}");
    assert_eq!(round10::proof_breaks(&p), None);
    p
}

fn figure(p: &Value, check: &str, name: &str) -> f64 {
    let v = &p["checks"][check][name];
    v.as_f64().unwrap_or_else(|| panic!("{check}.{name}: {v}"))
}

#[test]
fn the_task_is_proved_and_the_proof_says_what_is_found_without_it() {
    let rows = two_strokes();
    let (e, c) = found(&[]);
    let s = study(&e);
    let none = proof(&c, &Value::Null);
    // Without a scan nothing is known of what runs into what, so it is no pass.
    assert_eq!(none["status"], "BLOCKED");
    assert_eq!(
        none["layers"]["clearance"]["codes"],
        json!(["path_unchecked"])
    );
    let swept = sweep(&Ctx::new(), &e, (0.0, 360.0), Time::default()).unwrap();
    let scan = swept.whole_report();
    let p = proof(&c, &scan);
    assert_eq!(p["status"], "PASS", "{:#}", p["layers"]);
    assert_eq!(p["problems"], json!([]));
    assert!(swept.conclusion().passes());
    assert_eq!(scan["way"]["layers"]["nominal"]["status"], "PASS");
    assert_eq!(swept.way.as_ref().unwrap().told(), c.told());
    for name in ["quantization", "timing", "stepLoss"] {
        assert_eq!(p["layers"][name]["status"], "BLOCKED");
    }
    for w in What::ALL {
        assert_eq!(p["checks"][w.name()]["status"], "PASS", "{}", w.name());
    }
    // The table is what the joints come to, and has every angle it has to have.
    let table = Table::read(c.table.as_ref().unwrap()).unwrap();
    assert_eq!(table.rows.len(), rows_of(rows.len() - 1));
    for r in table.rows.iter().step_by(97) {
        let there = reached(s, r.angle);
        assert!((0..3).all(|k| (there[k] - r.at[k]).abs() <= 1e-9), "{r:?}");
    }
    let grid = &p["samples"]["grid"];
    assert_eq!((&grid["count"], &grid["step"]), (&json!(3600), &json!(0.1)));
    assert!(p["samples"]["odd"].as_u64().unwrap() >= 100);
    assert_eq!(p["samples"]["ends"], 30);
    assert_eq!(p["samples"]["turns"], 3);
    // The worst of the even grid and the ends, by the table of the task alone.
    let ends = rows
        .iter()
        .skip(1)
        .flat_map(|r| [r.0 - 1e-6, r.0, r.0 + 1e-6]);
    let tried = (0..3600).map(|k| f64::from(k) / 10.0).chain(ends);
    let (mut most, mut sum) = ([0.0_f64; 2], 0.0);
    for (k, a) in tried.enumerate() {
        let [xy, z] = off(&rows, s, a);
        most = [most[0].max(xy), most[1].max(z)];
        sum += if k < 3600 { xy * xy } else { 0.0 };
    }
    assert!(figure(&p, "xyMax", "worstMm") >= most[0] - 1e-8);
    assert!(figure(&p, "zMax", "worstMm") >= most[1] - 1e-8);
    let rms = (sum / 3600.0).sqrt();
    assert!((figure(&p, "xyRms", "worstMm") - rms).abs() < 1e-8);
    // What is proved between them holds at angles nobody named, and is not far above.
    let mut d = Dice::new(11);
    let (xy, z) = (
        figure(&p, "xyMax", "atMostMm"),
        figure(&p, "zMax", "atMostMm"),
    );
    let clear = figure(&p, "zClear", "atMostMm");
    let fastest = |n: &str| p["fastest"][n].as_f64().unwrap();
    let mut seen = [0.0_f64; 2];
    for _ in 0..1500 {
        let a = d.within(0.0, 360.0);
        let is = off(&rows, s, a);
        assert!(is[0] <= xy && is[1] <= z, "{a}: {is:?}");
        let there = reached(s, a);
        if (120.0..150.0).contains(&a) || (240.0..330.0).contains(&a) {
            assert!(there[2] >= clear, "{a}");
        }
        let on = reached(s, a + 1e-3);
        let goes = [
            (on[0] - there[0]).hypot(on[1] - there[1]),
            (on[2] - there[2]).abs(),
        ];
        seen = [0, 1].map(|k| seen[k].max(goes[k] / 1e-3));
    }
    assert!(xy < 0.02 && z < 0.02, "{xy} {z}");
    let told = [fastest("xyMmPerDeg"), fastest("zMmPerDeg")];
    assert!(
        (0..2).all(|k| seen[k] <= told[k] + 1e-6 && told[k] < 1.2 * seen[k]),
        "{seen:?} {told:?}"
    );
    // The worst is a place that can be opened.
    let w = &p["worst"]["at"];
    let opened = at(&e, &[w["angle"].as_f64().unwrap()]).unwrap();
    assert_eq!(opened[0].1["poseHash"], w["poseHash"]);
}

/// One cam alone turned on the shaft: every format still holds, and the way is another.
#[test]
fn a_cam_that_is_turned_ten_degrees_is_found_out_and_named() {
    let rows = two_strokes();
    for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
        let (e, c) = found(&[(&format!("/parameters/phase_{axis}/value"), json!(10))]);
        let p = proof(&c, &Value::Null);
        assert_eq!(p["status"], "FAIL");
        assert_eq!(p["layers"]["nominal"]["status"], "FAIL");
        assert_eq!(p["layers"]["nominal"]["codes"], json!(["path_off_target"]));
        assert_eq!(p["layers"]["freedom"]["status"], "PASS");
        let check = if k < 2 { "xyMax" } else { "zMax" };
        let w = &p["checks"][check];
        assert_eq!(w["status"], "FAIL");
        // As far off as this test finds it at the angle that is named.
        let a = w["at"]["angle"].as_f64().unwrap();
        let is = off(&rows, study(&e), a)[k / 2];
        assert!(
            (is - figure(&p, check, "worstMm")).abs() < 1e-6 && is > 0.5,
            "{is}"
        );
        let problems = p["problems"].as_array().unwrap();
        let of = |q: &&Value| q["details"]["check"] == check;
        let q = problems.iter().find(of).expect("it is told");
        assert_eq!(q["details"]["cams"][0]["cam"], format!("cam_{axis}"));
        let by = q["details"]["cams"][0]["offMm"].as_f64().unwrap().abs();
        assert!((by - is).abs() < 1e-3, "{by} {is}");
        assert!(
            q["reason"]
                .as_str()
                .unwrap()
                .contains(&format!("cam_{axis}"))
        );
        assert!(q["path"].as_str().unwrap().starts_with("target.segments."));
        // Nor does a scan of the whole way let it through.
        if k == 0 {
            let s = sweep(&Ctx::new(), &e, (0.0, 360.0), Time::default()).unwrap();
            assert_eq!(s.conclusion().status(), Status::Fail);
            assert!(s.seen().is_none());
        }
    }
}

#[test]
fn what_the_solids_do_not_bear_out_is_no_contact() {
    // A roller that is told to be another than it is.
    let (_, c) = found(&[("/motion/joints/push_x/radius", json!(3.9))]);
    assert_eq!(c.rolling.layer.status, Status::Fail);
    assert!(c.rolling.layer.codes.contains(&"cam_roller_unfit"));
    // All rollers larger, solids and joints alike: it rolls well, and goes another way.
    let (_, c) = found(&[("/parameters/roller_r/value", json!(4.2))]);
    assert_eq!(c.nominal.as_ref().unwrap().0.status, Status::Fail);
    assert!(!c.rolling.layer.codes.contains(&"cam_roller_unfit"));
    // A limit that is stricter than the cams are.
    let (_, c) = found(&[("/parameters/pressure_max/value", json!(25))]);
    assert_eq!(c.nominal.as_ref().unwrap().0.status, Status::Pass);
    assert_eq!(c.rolling.layer.codes, ["pressure_angle_exceeded"]);
}

/// A joint that holds two parts together carries nothing where their solids stand apart.
#[test]
fn what_is_held_together_has_to_touch() {
    for (part, profile, joint, between) in [
        ("cam_y", "disc", "key_y", ["shaft", "cam_y"]),
        ("roller", "ring", "axle_x", ["slide_x", "roller_x"]),
    ] {
        let bore = format!("/parts/{part}/profiles/{profile}/loops/bore/circle/diameter");
        let is = model().pointer(&bore).and_then(Value::as_f64).unwrap();
        let (_, c) = found(&[(&bore, json!(is + 0.2))]);
        // It goes the same way still: nothing but this tells of it.
        assert_eq!(c.nominal.as_ref().unwrap().0.status, Status::Pass);
        assert_eq!(c.rolling.layer.codes, ["joint_apart"], "{}", c.rolling.why);
        let p = proof(&c, &Value::Null);
        assert_eq!(p["status"], "FAIL");
        let of = |q: &&Value| q["details"]["joint"] == joint;
        let q = p["problems"].as_array().unwrap().iter().find(of).unwrap();
        assert_eq!(q["path"], format!("motion.joints.{joint}"));
        assert_eq!(q["details"]["between"], json!(between));
        // Two round faces about one axis, the one 0.1 mm larger.
        let mm = q["details"]["apartMm"].as_f64().unwrap();
        assert!((mm - 0.1).abs() < 1e-6, "{mm}");
    }
}

/// The same way held to a tolerance that no angle breaks and that the bounds do not reach.
#[test]
fn what_is_not_proved_between_the_angles_is_not_passed() {
    let (_, c) = found(&[("/target/tolerance/xyMax", json!(0.002))]);
    let p = proof(&c, &Value::Null);
    assert!(figure(&p, "xyMax", "worstMm") <= 0.002);
    assert_eq!(p["checks"]["xyMax"]["status"], "INCONCLUSIVE");
    assert_eq!(p["layers"]["nominal"]["status"], "INCONCLUSIVE");
    assert_eq!(p["layers"]["nominal"]["codes"], json!(["target_unproven"]));
}

/// The least height set to the very height it travels at: no angle is lower, and between the angles
/// only a little less is proved. It says how much was proved, of what limit, and what to do.
#[test]
fn a_least_height_as_high_as_the_travel_is_left_open_and_says_by_how_much() {
    let (_, c) = found(&[("/target/levels/clear", json!(2.5))]);
    let p = proof(&c, &Value::Null);
    let check = &p["checks"]["zClear"];
    assert_eq!(check["status"], "INCONCLUSIVE", "{check}");
    assert_eq!(p["layers"]["nominal"]["codes"], json!(["target_unproven"]));
    let bound = figure(&p, "zClear", "atMostMm");
    assert!(bound < 2.5 && bound > 2.49, "{bound}");
    let told = c.told();
    let why = told["layers"]["nominal"]["why"].as_str().expect("words");
    let proved = format!("{bound:.6}").replace('.', ",");
    for part in [proved.trim_end_matches('0'), "2,5 mm", "levels.clear"] {
        assert!(why.contains(part), "{part} in {why}");
    }
}

#[test]
fn a_table_that_lacks_an_angle_stands_for_no_turn() {
    let (e, c) = found(&[]);
    let t = e.model.target.as_ref().unwrap();
    let text = c.table.as_ref().unwrap();
    let without = |gone: &dyn Fn(usize, &str) -> bool| {
        let left = text.lines().enumerate().filter(|(k, l)| !gone(*k, l));
        let left: Vec<&str> = left.map(|l| l.1).collect();
        judge(t, &Table::read(&(left.join("\n") + "\n")).unwrap()).missing
    };
    assert_eq!(without(&|_, _| false), Vec::<String>::new());
    for (name, missing) in [
        ("one of the grid", without(&|k, _| k == 1800)),
        (
            "one side of an end",
            without(&|_, l| l.starts_with("60.000001,")),
        ),
        ("the odd ones", without(&|_, l| l.ends_with(",odd"))),
        (
            "the last turn",
            without(&|_, l| l.ends_with(",turn") && l.parse_angle() > 700.0),
        ),
    ] {
        assert_eq!(missing.len(), 1, "{name}: {missing:?}");
    }
    // One figure that is another is a fault at that angle.
    let line = text.lines().position(|l| l.starts_with("45.5,")).unwrap();
    let mut all: Vec<String> = text.lines().map(String::from).collect();
    let mut cells: Vec<String> = all[line].split(',').map(String::from).collect();
    cells[1] = format!("{:.9}", cells[1].parse::<f64>().unwrap() + 0.2);
    all[line] = cells.join(",");
    let j = judge(t, &Table::read(&(all.join("\n") + "\n")).unwrap());
    let f = &j.found[What::XyMax as usize];
    assert!(f.worst.unwrap() > 0.19 && f.at.unwrap().angle == 45.5);
}

trait Angle {
    fn parse_angle(&self) -> f64;
}

impl Angle for str {
    fn parse_angle(&self) -> f64 {
        self.split(',').next().unwrap().parse().unwrap()
    }
}
