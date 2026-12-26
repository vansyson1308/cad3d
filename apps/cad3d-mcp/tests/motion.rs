//! How a mechanism is asked to move, through the real program and the official client: solved where
//! its joints settle it, and told what is wrong where they do not. What is expected comes from the
//! circle each pin runs on, worked out here and nowhere in the programs.

mod common;

use common::{Agent, Dir};
use serde_json::{Value, json};

fn fixture(name: &str) -> Value {
    let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../parametric/tests/fixtures/");
    let text = std::fs::read_to_string(format!("{at}{name}.json")).expect("a fixture");
    serde_json::from_str(&text).expect("JSON")
}

async fn begun(a: &Agent, name: &str, model: &Value) -> Value {
    let args = json!({ "name": name, "model": model });
    a.call("cad_create_model", args).await.value
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("a number: {v}"))
}

/// The code of a pose, put together as the contract says.
fn code_of(content_hash: &str, angle: f64) -> String {
    plate_studio::model::sha256_hex(format!("hsa.pose/v1\n{content_hash}\n{angle:.9}").as_bytes())
}

/// Where the probe `id` is, in the axes it is asked in.
fn at(pose: &Value, id: &str) -> [f64; 3] {
    let all = pose["probes"].as_array().expect("probes");
    let p = all.iter().find(|p| p["id"] == id).expect("the probe");
    let v = if p["at"].is_null() {
        &p["world"]
    } else {
        &p["at"]
    };
    [0, 1, 2].map(|k| number(&v[k]))
}

/// Holds one pose to the two circles: x of slide A and y of slide B.
fn on_the_circles(pose: &Value, (rb, pb): (f64, f64)) -> f64 {
    let t = number(&pose["angle"]);
    let x = 12.0 * t.to_radians().cos();
    let y = rb * (t + pb).to_radians().sin();
    let off = (at(pose, "slot_a")[0] - x)
        .abs()
        .max((at(pose, "slot_b")[1] - y).abs());
    assert!(off < 1e-9, "{t}: {pose}");
    off
}

#[tokio::test(flavor = "multi_thread")]
async fn any_angle_is_solved_from_the_joints() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let made = begun(&a, "Hai con trượt", &fixture("two-slides")).await;
    assert_eq!(
        made["status"], "ready",
        "{}",
        made["evaluation"]["problems"]
    );
    let id = &made["project"];
    println!("{:#}", made["evaluation"]["motion"]);
    // The mechanism alone: one freedom, and none once the shaft is at an angle.
    let alone = a.call("cad_motion_solve", json!({ "project": id })).await;
    println!("{:#}", alone.value);
    let v = alone.value;
    assert_eq!(v["mechanism"]["freedom"]["withoutDriver"], 1);
    assert_eq!(v["mechanism"]["freedom"]["withDriver"], 0);
    assert_eq!(v["states"]["kinematicSolved"], true);
    assert_eq!(v["states"]["geometryVerified"], false);
    assert_eq!(v["states"]["physicallyMeasured"], false);
    assert_eq!(v["poses"], json!([]));
    // In any order, a second time the same.
    let asked = [90.0, 0.0, 270.0, 180.0, 360.0, 13.37, 90.0, 299.5];
    let args = json!({ "project": id, "angles": asked, "version": made["version"], "contentHash": made["contentHash"] });
    let v = a.call("cad_motion_solve", args).await.value;
    let poses = v["poses"].as_array().expect("poses");
    assert_eq!(poses.len(), asked.len());
    let hash = made["contentHash"].as_str().expect("a hash");
    for (p, want) in poses.iter().zip(asked) {
        assert_eq!(p["angle"], want);
        assert_eq!(p["poseHash"], json!(code_of(hash, want)));
        assert!(p.get("parts").is_none());
        on_the_circles(p, (8.0, 30.0));
    }
    assert_eq!(poses[0], poses[6]);
    let args = json!({ "project": id, "angles": [30], "transforms": true, "geometry": true });
    let v = a.call("cad_motion_solve", args).await.value;
    println!("{:#}", v["poses"]);
    assert_eq!(v["states"]["geometryVerified"], true);
    assert_eq!(v["states"]["pathCoverage"], "none");
    assert_eq!(v["poses"][0]["parts"].as_array().expect("parts").len(), 4);
    // The whole turn by a range, page by page, with the summary over all of it.
    let args = json!({ "project": id, "range": { "from": 0, "to": 360, "step": 1 }, "limit": 100, "offset": 300 });
    let v = a.call("cad_motion_solve", args).await.value;
    assert_eq!(
        v["asked"],
        json!({ "count": 361, "offset": 300, "given": 61, "next": null })
    );
    println!("{:#}", v["summary"]);
    for (p, want) in v["poses"].as_array().expect("poses").iter().zip(300..) {
        assert_eq!(p["angle"], f64::from(want));
        on_the_circles(p, (8.0, 30.0));
    }
    // A picture of it is of the pose that was told, and says so.
    let args = json!({ "project": id, "angle": 13.37, "width": 480 });
    let shown = a.call("cad_preview", args).await.value;
    assert_eq!(shown["poseHash"], poses[5]["poseHash"]);
    // Asking wrote nothing.
    let open = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(open["version"], made["version"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_asked_is_told_before_anything_is_worked_out() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let made = begun(&a, "Hai con trượt", &fixture("two-slides")).await;
    let still = begun(&a, "Giá đỡ", &fixture("stand-r1")).await;
    let id = &made["project"];
    for (code, args) in [
        ("no_motion", json!({ "project": still["project"] })),
        ("conflict", json!({ "project": id, "version": 7 })),
        (
            "stale_content",
            json!({ "project": id, "contentHash": "0" }),
        ),
        (
            "angle_out_of_range",
            json!({ "project": id, "angles": [361] }),
        ),
        (
            "angle_out_of_range",
            json!({ "project": id, "angles": [30, -0.001] }),
        ),
        (
            "limit_exceeded",
            json!({ "project": id, "range": { "from": 0, "to": 360, "step": 0.05 } }),
        ),
        (
            "limit_exceeded",
            json!({ "project": id, "range": { "from": 0, "to": 360, "step": 10 }, "geometry": true }),
        ),
        (
            "limit_exceeded",
            json!({ "project": id, "range": { "from": 0, "to": 360, "step": 1 }, "limit": 50, "transforms": true }),
        ),
        (
            "badRequest",
            json!({ "project": id, "range": { "from": 0, "to": 360, "step": 0 } }),
        ),
        (
            "badRequest",
            json!({ "project": id, "angles": [1], "range": { "from": 0, "to": 360, "step": 1 } }),
        ),
    ] {
        let e = a.refused("cad_motion_solve", args.clone()).await;
        println!("{args}\n  {e}");
        assert_eq!(e["code"], code, "{args}: {e}");
    }
    // A program that knows no joints cannot take them away without a word.
    let mut without = fixture("two-slides");
    without.as_object_mut().expect("a model").remove("motion");
    let args = json!({ "project": id, "version": made["version"], "model": without });
    let e = a.refused("cad_propose", args).await;
    println!("{e}");
    assert_eq!(
        (&e["code"], &e["missing"]),
        (&json!("block_dropped"), &json!(["motion"]))
    );
    without["motion"] = Value::Null;
    let args = json!({ "project": id, "version": made["version"], "model": without });
    let p = a.call("cad_propose", args).await.value;
    println!("{:#}", p["difference"]["changes"]);
}
