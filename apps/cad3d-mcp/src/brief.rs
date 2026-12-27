//! Answers that were asked to be short. What may be left out is a long table, and never a status, a
//! warning, a pair of parts that fails, the worst angle or that something is not proved. What was
//! left out is named, each with the call that gives it.

use serde_json::{Map, Value, json};

use crate::tools::{array, only};

/// What was left out, and how to get it.
fn left(what: &str, call: &str) -> Value {
    json!({ "what": what, "call": call })
}

/// Of `hsa.scope/v1` the ids alone and what it says to the user.
fn scope(v: &Value) -> Value {
    if !v.is_object() {
        return Value::Null;
    }
    let ids = |list: &str, key: &str| -> Value {
        array(&v[list]).iter().map(|one| one[key].clone()).collect()
    };
    json!({
        "judged": v["judged"],
        "notJudged": ids("notJudged", "part"),
        "unverifiedJoints": ids("support", "joint"),
        "assumptions": ids("assumptions", "code"),
        "machine": v["machine"],
        "says": v["says"],
    })
}

/// Puts the short of the scope that `out` has in its place.
fn with_short_scope(out: &mut Value, more: &mut Vec<Value>) {
    let Some(v) = out.as_object_mut().and_then(|o| o.remove("scope")) else {
        return;
    };
    if v.is_object() {
        out["scopeShort"] = scope(&v);
        more.push(left(
            "scope: for each unverified joint its two parts and how far apart they stand, and the chain from the shaft to the tool",
            "cad_path_check",
        ));
    }
}

/// What is wrong with a model, open or not looked at in it. Of what was asked of its holes and walls
/// those that are met say nothing that the status does not.
fn review(e: &Value) -> Value {
    let mut kept = only(e, &["blocking", "problems", "undetermined"]);
    for sort in ["holes", "walls"] {
        let all = e["requirements"][sort].as_object().into_iter().flatten();
        let open: Map<String, Value> = all
            .filter(|(_, r)| r["state"] != "met")
            .map(|(id, r)| (id.clone(), r.clone()))
            .collect();
        if !open.is_empty() {
            kept["requirementsOpen"][sort] = open.into();
        }
    }
    kept
}

/// A project: what changes when a person approves it, saves it or steps back.
pub fn project(out: &mut Value) {
    let e = &out["evaluation"];
    out["evaluation"] = review(e);
    if let Some(all) = out.as_object_mut() {
        all.retain(|k, _| !["valueOrigins", "targetSources"].contains(&k.as_str()));
    }
    let mut more = vec![left(
        "the model, what was measured of each part, and who gave each value",
        "cad_open without brief",
    )];
    with_short_scope(out, &mut more);
    out["leftOut"] = json!(more);
}

/// What a proposal, or a step that was taken, comes to: the change and what is wrong with it.
pub fn changed(out: &mut Value) {
    let mut kept = review(&out["evaluation"]);
    if out["evaluation"]["motion"].is_object() {
        kept["motion"] = out["evaluation"]["motion"].clone();
    }
    out["evaluation"] = kept;
    let told = |key: &str, out: &Value| out[key].as_array().map_or(0, Vec::len);
    let of_user = array(&out["targetSources"])
        .iter()
        .filter(|r| r["by"] == "user");
    let places = |r: &Value| array(&r["places"]).len();
    let count = of_user.map(places).sum::<usize>();
    let unknown = array(&out["targetSources"])
        .iter()
        .find(|r| r["by"] == "unknown")
        .map(|r| r["places"].clone());
    let mut more = vec![left(
        "what was measured of each part and where each stands",
        "cad_evaluate",
    )];
    if told("targetSources", out) > 0 {
        out["targetSourcesInShort"] = json!({ "byUser": count, "unknown": unknown });
        if let Some(all) = out.as_object_mut() {
            all.remove("targetSources");
        }
        more.push(left(
            "targetSources: who gave each place of the target, in which words",
            "cad_evaluate",
        ));
    }
    out["leftOut"] = json!(more);
}

/// Poses, each with where the probes are and without the joints that are as they may be.
pub fn solved(out: &mut Value) {
    out["mechanism"] = only(
        &out["mechanism"],
        &["kinematicSolved", "driver", "freedom", "placedAngle"],
    );
    let one = |p: &Value| {
        let mut short = p.clone();
        let fine = p["solved"] == true && p["limits"] == "within";
        let Some(o) = short.as_object_mut() else {
            return short;
        };
        for k in ["leastSingularValue", "rotationError", "residualDeg"] {
            o.remove(k);
        }
        if fine {
            o.remove("joints");
        }
        if let Some(all) = o.get_mut("probes") {
            *all = array(all)
                .iter()
                .map(|p| match p["in"].is_string() {
                    true => only(p, &["id", "in", "at"]),
                    false => p.clone(),
                })
                .collect();
        }
        if let Some(near) = o.get_mut("geometry").and_then(|g| g.get_mut("near")) {
            let meets = |p: &&Value| p["contact"] != "apart";
            *near = array(near).iter().filter(meets).cloned().collect();
        }
        short
    };
    out["poses"] = array(&out["poses"]).iter().map(one).collect();
    out["leftOut"] = json!([left(
        "each joint with its travel and its value at each pose, declared contacts, and the gaps of parts that stand apart. A pose that is unsolved or has a joint past its limit still tells its joints",
        "cad_motion_solve without brief",
    )]);
}

/// The pairs of a scan that are settled and fine.
fn is_fine(pair: &Value) -> bool {
    ["clear", "contact"].contains(&pair["status"].as_str().unwrap_or_default())
}

/// A scan. `pairs` are all there are: those that are not fine are told whole, at most `limit` from
/// `offset` on, and of the others how many there are and the one with the least proved gap.
pub fn scanned(out: &mut Value, pairs: &[Value], offset: usize, limit: usize) {
    let mut more = Vec::new();
    if out["result"].is_object() {
        let open: Vec<&Value> = pairs.iter().filter(|p| !is_fine(p)).collect();
        let given: Vec<&Value> = open.iter().skip(offset).take(limit).copied().collect();
        let next = offset + given.len();
        let gap = |p: &&Value| p["gapAtLeastMm"].as_f64();
        let clear = pairs.iter().filter(|p| p["status"] == "clear");
        let least = clear
            .filter(|p| gap(p).is_some())
            .min_by(|a, b| gap(a).partial_cmp(&gap(b)).expect("both are numbers"));
        let r = &mut out["result"];
        r["pairs"] = json!(given);
        r["pairsGiven"] = json!({
            "only": "those that are neither clear nor in a declared contact",
            "ofThese": open.len(), "offset": offset, "given": given.len(),
            "next": (next < open.len()).then_some(next),
        });
        r["leastProvedGap"] = least.map_or(Value::Null, |p| {
            let mut one = only(p, &["a", "b", "gapAtLeastMm"]);
            one["is"] = json!("a lower bound that holds at every angle scanned, never told as more than 1; the real gap is this or more");
            one
        });
        // Of a joint within its bounds there is nothing to do.
        let held = |j: &&Value| {
            let b = j["bounds"].as_str().unwrap_or_default();
            !["none", "within"].contains(&b)
        };
        let joints = array(&r["joints"]);
        let open: Vec<Value> = joints.iter().filter(held).cloned().collect();
        r["jointsInAll"] = json!(joints.len());
        r["joints"] = json!(open);
        if r["way"].is_object() {
            let layers = r["way"]["layers"].as_object().into_iter().flatten();
            let each: Map<String, Value> = layers
                .map(|(k, l)| (k.clone(), l["status"].clone()))
                .collect();
            let mut way = only(&r["way"], &["targetSha256", "worst", "unproved"]);
            way["layers"] = each.into();
            r["way"] = way;
        }
        if let Some(o) = r.as_object_mut() {
            o.remove("work");
        }
        more.push(left(
            "each pair that is clear or in a declared contact, each joint within its bounds, and the checks of the way",
            "cad_motion_scan with this scan and without brief; cad_path_check for the way",
        ));
    }
    with_short_scope(out, &mut more);
    out["leftOut"] = json!(more);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scan of 5 pairs in which each thing that must never be hidden is there once.
    #[test]
    fn what_is_wrong_or_open_stays_in_a_short_answer() {
        let pair = |a: &str, status: &str, gap: Value| json!({ "a": a, "b": "x", "status": status, "gapAtLeastMm": gap, "witness": 12.5 });
        let pairs = [
            pair("o", "overlap", Value::Null),
            pair("i", "inconclusive", Value::Null),
            pair("t", "touching", Value::Null),
            pair("c", "contact", Value::Null),
            pair("k", "clear", json!(0.09)),
            pair("l", "clear", json!(1.0)),
        ];
        let joint = |id: &str, bounds: &str| json!({ "joint": id, "bounds": bounds });
        let whole = json!({
            "conclusion": { "status": "FAIL" },
            "result": {
                "coverage": "partial", "proved": false, "verdict": "overlap",
                "unproved": { "degrees": 3 }, "problems": [1], "noPose": [2], "withoutSolid": ["p"],
                "notChecked": ["n"], "counts": { "pairs": 6 }, "work": {},
                "joints": [joint("a", "none"), joint("b", "within"), joint("c", "past"), joint("d", "unproved")],
                "way": { "layers": { "nominal": { "status": "FAIL", "codes": ["path_off"] } }, "worst": { "at": { "angle": 45.6 } }, "unproved": { "degrees": 1 }, "cams": [] },
            },
            "scope": { "judged": { "tool": "t" }, "notJudged": [{ "part": "aux", "probes": [] }], "support": [{ "joint": "g", "status": "UNVERIFIED" }], "assumptions": [{ "code": "ideal_joints" }], "machine": "NOT_JUDGED", "says": ["…"] },
        });
        let mut out = whole.clone();
        scanned(&mut out, &pairs, 0, 2);
        let r = &out["result"];
        for k in [
            "coverage",
            "proved",
            "verdict",
            "unproved",
            "problems",
            "noPose",
            "withoutSolid",
            "notChecked",
            "counts",
        ] {
            assert_eq!(r[k], whole["result"][k], "{k}");
        }
        assert_eq!(out["conclusion"], whole["conclusion"]);
        assert_eq!(r["pairs"], json!(pairs[..2]));
        assert_eq!(r["pairsGiven"]["ofThese"], 3);
        assert_eq!(r["pairsGiven"]["next"], 2);
        assert_eq!(r["leastProvedGap"]["a"], "k");
        assert_eq!(
            r["joints"],
            json!([joint("c", "past"), joint("d", "unproved")])
        );
        assert_eq!(r["way"]["layers"], json!({ "nominal": "FAIL" }));
        assert_eq!(r["way"]["worst"], whole["result"]["way"]["worst"]);
        assert_eq!(r["way"]["unproved"], whole["result"]["way"]["unproved"]);
        let s = &out["scopeShort"];
        assert_eq!(s["notJudged"], json!(["aux"]));
        assert_eq!(s["unverifiedJoints"], json!(["g"]));
        assert_eq!(s["machine"], "NOT_JUDGED");
        assert!(out["leftOut"].as_array().is_some_and(|l| l.len() == 2));
        // The rest of those that are open come by the next offset.
        let mut out = whole.clone();
        scanned(&mut out, &pairs, 2, 2);
        assert_eq!(out["result"]["pairs"], json!([pairs[2]]));
        assert!(out["result"]["pairsGiven"]["next"].is_null());
    }

    #[test]
    fn a_pose_past_a_limit_or_without_a_solution_tells_its_joints() {
        let pose = |solved: bool, limits: &str| {
            json!({
                "angle": 1, "solved": solved, "limits": limits, "joints": [1], "residualMm": 0,
                "problem": "p", "leastSingularValue": 1,
                "probes": [{ "id": "t", "in": "f", "at": [1, 2, 3], "world": [4, 5, 6] }],
                "geometry": { "clear": false, "near": [{ "a": "a", "contact": "apart" }, { "a": "b", "contact": "overlap" }] },
            })
        };
        let mut out = json!({
            "mechanism": { "joints": [1], "freedom": 1 }, "status": "ready", "summary": { "unsolved": 1 },
            "problems": [1], "notChecked": [2],
            "poses": [pose(true, "within"), pose(true, "exceeded"), pose(false, "within")],
        });
        solved(&mut out);
        let joints = |k: usize| out["poses"][k]["joints"].clone();
        assert_eq!(
            [joints(0), joints(1), joints(2)],
            [Value::Null, json!([1]), json!([1])]
        );
        assert_eq!(
            out["poses"][0]["probes"],
            json!([{ "id": "t", "in": "f", "at": [1, 2, 3] }])
        );
        assert_eq!(
            out["poses"][0]["geometry"],
            json!({ "clear": false, "near": [{ "a": "b", "contact": "overlap" }] })
        );
        for (k, v) in [
            ("problems", json!([1])),
            ("notChecked", json!([2])),
            ("summary", json!({ "unsolved": 1 })),
        ] {
            assert_eq!(out[k], v);
        }
    }

    #[test]
    fn a_short_project_keeps_its_warnings_and_what_is_not_met() {
        let mut out = json!({
            "status": "unmet", "approval": 1,
            "evaluation": { "blocking": true, "problems": [1], "undetermined": [2], "parts": [3],
                "requirements": { "schema": "s", "holes": { "a": { "state": "met" }, "b": { "state": "unproven", "why": "w" } }, "walls": { "c": { "state": "met" } } } },
            "valueOrigins": {}, "targetSources": [],
        });
        project(&mut out);
        let e = &out["evaluation"];
        assert_eq!(e["undetermined"], json!([2]));
        assert_eq!(
            e["requirementsOpen"],
            json!({ "holes": { "b": { "state": "unproven", "why": "w" } } })
        );
        assert!(e["parts"].is_null() && out["valueOrigins"].is_null());
    }
}
