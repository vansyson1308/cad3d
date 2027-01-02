//! A run of the shaft held to a target by the clock, for the tests of every form of the policy. It
//! goes another way than the closed forms that the fixtures were worked out by.

#![allow(dead_code)]

use parametric::target::{Kind, Target};
use serde_json::{Map, Value, json};

use super::round10::fixture;

/// How the limit of the policy's check `c` and what `t` asks for come together.
pub fn limit(name: &str, c: &Value, t: &Value) -> Option<f64> {
    let own = c["limit"].as_f64()?;
    let Some((group, field)) = c["of"].as_str().and_then(|p| p.split_once('.')) else {
        return Some(own);
    };
    let asked = t[group][field].as_f64().expect("a stored target has it");
    Some(match name {
        "zClear" => asked.max(own + t["levels"]["drawing"].as_f64().expect("a level")),
        _ => asked.min(own),
    })
}

/// Of which kinds of segments a check is said, where it is not said of all.
pub fn said_of(check: &str) -> Option<&'static [&'static str]> {
    match check {
        "zDrawing" => Some(&["draw"]),
        "zClear" => Some(&["travel"]),
        "xyLifting" => Some(&["lift", "lower"]),
        _ => None,
    }
}

/// What one run comes to, in the order it is looked at: greatest or least so far, with the angle.
struct Worst {
    value: f64,
    angle: f64,
}

impl Worst {
    fn most(&mut self, v: f64, angle: f64) {
        if v > self.value + 1e-12 {
            (self.value, self.angle) = (v, angle);
        }
    }
}

/// The times of the steps of `run`, microseconds, and where the model of the drive is after each.
pub fn steps(run: &Value) -> Vec<(f64, i64)> {
    let int = |v: &Value| v.as_i64().unwrap_or(0);
    let n = int(&run["stepsPerTurn"]) * int(&run["turns"]) - int(&run["missing"]);
    let beat = run["cycleUs"].as_f64().unwrap() / run["stepsPerTurn"].as_f64().unwrap();
    let late = |k: i64| -> i64 {
        let of = run["moved"].as_array().into_iter().flatten();
        let of = of.filter(|m| (int(&m["from"])..=int(&m["to"])).contains(&k));
        of.map(|m| int(&m["byUs"])).sum()
    };
    let lost = |k: i64| match run["lost"]["after"].as_i64() {
        Some(after) if k >= after => int(&run["lost"]["steps"]),
        _ => 0,
    };
    // With wholeUs a step is told in the whole microsecond before it.
    let told = |us: f64| match run["wholeUs"] == true {
        true => us.floor(),
        false => us,
    };
    let at = |k: i64| told(run["startUs"].as_f64().unwrap() + k as f64 * beat) + late(k) as f64;
    (1..=n).map(|k| (at(k), k - lost(k))).collect()
}

/// A run held to `t` by the clock, not by closed forms: each stretch in which the shaft stands and one
/// segment is wanted is looked at at eight times and both its ends, and the mean is taken by the
/// quadrature of Gauss and Legendre with five points (Abramowitz and Stegun, Handbook of Mathematical
/// Functions, 1964, table 25.4), which has no error for the squares of these ways, of degree ten in
/// time, once each stretch is cut in sixteen, one as long as a whole segment too: what is left is below 1e-12.
pub fn judged(t: &Target, run: &Value) -> Map<String, Value> {
    const PARTS: u32 = 16;
    const NODES: [(f64, f64); 3] = [
        (0.0, 128.0 / 225.0),
        (0.538_469_310_105_683, 0.478_628_670_499_366_5),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let n = |k: &str| run[k].as_f64().expect("a figure");
    let (start, cycle, turns) = (n("startUs"), n("cycleUs"), n("turns"));
    let all = steps(run);
    let end = start + turns * cycle;
    let zero = run["zeroDeg"].as_f64().unwrap_or(t.phase);
    // The model of the drive may stand off that angle before the first step.
    let ahead = run["ahead"].as_i64().unwrap_or(0);
    let angle = |k: i64| zero + (k + ahead) as f64 * 360.0 / n("stepsPerTurn");
    let ideal = |us: f64| 360.0 * (us - start) / cycle;
    let mut cuts: Vec<f64> = vec![start, end];
    cuts.extend(all.iter().map(|s| s.0).filter(|us| *us < end));
    for turn in -1..=turns as i32 {
        let to = |s: &parametric::target::Segment| {
            start + cycle * ((s.to - zero) / 360.0 + f64::from(turn))
        };
        cuts.extend(t.segments.iter().map(to));
    }
    cuts.retain(|us| (start..=end).contains(us));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let none = || Worst {
        value: 0.0,
        angle: 0.0,
    };
    let (mut xy, mut z, mut low, mut up) = (none(), none(), none(), none());
    let mut clear = Worst {
        value: f64::NEG_INFINITY,
        angle: 0.0,
    };
    let (mut sum, mut next, mut here) = (0.0, 0, 0);
    for two in cuts.windows(2) {
        let (a, b) = (two[0], two[1]);
        while next < all.len() && all[next].0 <= a + 1e-6 {
            here = all[next].1;
            next += 1;
        }
        let p = t.at(angle(here)).at;
        // Which segment is wanted is asked in the middle: at an end it could be either.
        let middle = zero + ideal((a + b) / 2.0);
        let s = &t.segments[t.at(t.within(middle)).segment];
        let turn = ((middle - t.phase) / 360.0).floor() * 360.0;
        let wanted = |us: f64| s.at(zero + ideal(us) - turn).0;
        for k in 0..=9 {
            let us = a + (b - a) * f64::from(k) / 9.0;
            let w = wanted(us);
            let off = (p[0] - w[0]).hypot(p[1] - w[1]);
            xy.most(off, ideal(us));
            z.most((p[2] - w[2]).abs(), ideal(us));
            match s.kind {
                Kind::Draw => low.most((p[2] - t.drawing).abs(), ideal(us)),
                Kind::Lift | Kind::Lower => up.most(off, ideal(us)),
                Kind::Travel => clear.most(-p[2], ideal(us)),
                Kind::Dwell => {}
            }
        }
        for part in 0..PARTS {
            let long = (b - a) / f64::from(PARTS);
            let from = a + long * f64::from(part);
            for (x, weight) in NODES {
                for x in if x == 0.0 { vec![x] } else { vec![-x, x] } {
                    let w = wanted(from + long * (1.0 + x) / 2.0);
                    sum += weight * long / 2.0 * ((p[0] - w[0]).powi(2) + (p[1] - w[1]).powi(2));
                }
            }
        }
    }
    let first = t.at(angle(0)).at;
    let mut closing = none();
    let mut astray = all.len() as f64 != turns * n("stepsPerTurn");
    for k in 1..=turns as usize {
        let us = start + k as f64 * cycle;
        let sent = all.iter().filter(|s| s.0 <= us + 1e-6).count();
        let by = if sent > 0 { all[sent - 1].1 } else { 0 };
        let due = k as f64 * n("stepsPerTurn");
        astray |= (sent as f64 - due).abs() > 1.0;
        astray |= 2.0 * (by as f64 - due).abs() > n("stepsPerTurn");
        let p = t.at(angle(by)).at;
        let d: f64 = (0..3).map(|c| (p[c] - first[c]).powi(2)).sum();
        closing.most(d.sqrt(), ideal(us));
    }
    let of = |w: Worst| json!({ "value": w.value, "angleDeg": w.angle });
    let mut out = Map::new();
    out.insert("xyMax".into(), of(xy));
    out.insert("zMax".into(), of(z));
    out.insert("zDrawing".into(), of(low));
    out.insert("xyLifting".into(), of(up));
    out.insert(
        "zClear".into(),
        json!({ "value": -clear.value, "angleDeg": clear.angle }),
    );
    out.insert("closing".into(), of(closing));
    out.insert(
        "xyRms".into(),
        json!({ "value": (sum / (end - start)).sqrt() }),
    );
    let whole = all.len() as i64 / run["stepsPerTurn"].as_i64().unwrap();
    out.insert("turns".into(), json!({ "value": whole }));
    out.insert("order".into(), json!({ "astray": astray }));
    let has = |of: &[&str]| t.segments.iter().any(|s| of.contains(&s.kind.name()));
    out.retain(|check, _| said_of(check).is_none_or(has));
    out
}

/// The target that a case of the fixtures is about: the exercise, or the one that stands in it whole.
pub fn target_of(case: &Value) -> Target {
    let mut v = match &case["target"]["whole"] {
        Value::Null => fixture("two-strokes.target.json"),
        whole => whole.clone(),
    };
    if let Some(phase) = case["target"]["phase"].as_f64() {
        v["start"]["angle"] = json!(phase);
        for s in v["segments"].as_array_mut().unwrap() {
            s["to"] = json!(s["to"].as_f64().unwrap() + phase);
        }
    }
    if let Some(mm) = case["target"].get("xyMax") {
        v["tolerance"]["xyMax"] = mm.clone();
    }
    Target::alone(&v).expect("a target")
}
