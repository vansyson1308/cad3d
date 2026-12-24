//! MORPH ONE digits and segment traces through the protocol: the real program at the other end of
//! the official client. The masks are the contract's own table, and what a picture shows is told
//! from its pixels.

mod common;

use common::{Agent, Dir, json_of, page};
use serde_json::{Value, json};

const TABLE: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-0-9-0.json");
const EIGHTS: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-two-eights.json");
const ODD: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-odd-mask.json");
const REFUSED: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/rejected.json");

const MASKS: [u8; 11] = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111, 63];

async fn made(a: &Agent) -> Value {
    let args = json!({ "name": "MORPH ONE" });
    a.call("cad_create_digit", args).await.value
}

async fn brought(a: &Agent, text: &str) -> Value {
    let sha = plate_studio::model::sha256_hex(text.as_bytes());
    let args = json!({ "json": text, "sha256": sha });
    a.call("cad_import_segment_trace", args).await.value
}

/// How many pixels of a picture are of the light side's colour or a shade of it.
fn lit(file: &[u8]) -> f64 {
    let mut r = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .expect("a PNG");
    let mut all = vec![0; r.output_buffer_size().expect("a size")];
    r.next_frame(&mut all).expect("a picture");
    let amber = |p: &&[u8]| p[0] > 150 && p[0] > p[2].saturating_add(90);
    all.chunks(3).filter(amber).count() as f64
}

#[tokio::test(flavor = "multi_thread")]
async fn a_segment_trace_turns_the_bars_it_names_and_changes_nothing() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let can = a.call("cad_capabilities", Value::Null).await.value;
    assert_eq!(
        (
            &can["segmentTrace"]["schema"],
            &can["segmentTrace"]["version"]
        ),
        (&json!("hsa.segment-trace"), &json!(1))
    );
    // The light trace's own contract is as it was.
    assert_eq!(
        (&can["lightTrace"]["schema"], &can["lightTrace"]["version"]),
        (&json!("hsa.light-trace"), &json!(1))
    );
    let kinds = can["projectKinds"].as_array().expect("kinds");
    let kind = kinds
        .iter()
        .find(|k| k["kind"] == "digit")
        .expect("a digit");
    assert_eq!(
        kind["figures"]["bar.gap"]["range"].as_array().map(Vec::len),
        Some(2)
    );

    let p = made(&a).await;
    assert_eq!(
        (&p["already"], &p["status"]),
        (&json!(false), &json!("meetsRules"))
    );
    assert_eq!(made(&a).await["already"], true);
    // Beside the sample plate, which may have been stored in the same second.
    let list = a.call("cad_list_projects", Value::Null).await.value;
    let all = list["projects"].as_array().expect("projects");
    let here = all.iter().find(|x| x["project"] == p["project"]);
    assert_eq!(here.expect("the digit")["kind"], "digit");

    let t = brought(&a, TABLE).await;
    assert_eq!(
        (&t["label"], &t["already"]),
        (&json!("Dữ liệu thử"), &json!(false))
    );
    assert_eq!(
        t["content"],
        serde_json::from_str::<Value>(TABLE).expect("JSON")
    );
    let frame = async |trace: &Value, sample: usize, more: Value| {
        let mut args =
            json!({ "project": p["project"], "trace": trace["trace"], "sample": sample });
        let all = more.as_object().expect("an object").clone();
        args.as_object_mut().expect("an object").extend(all);
        a.call("cad_digit_frame", args).await
    };
    let whole = lit(&frame(&t, 9, json!({})).await.pictures[0]);
    for (i, mask) in MASKS.iter().enumerate() {
        let f = frame(&t, i + 1, json!({ "stateOnly": i % 3 != 0 })).await;
        let bits: Vec<bool> = (0..7).map(|b| mask >> b & 1 == 1).collect();
        assert_eq!(
            (&f.value["sample"], &f.value["mask"], &f.value["segments"]),
            (&json!(i + 1), &json!(mask), &json!(bits))
        );
        assert_eq!(f.value["contentHash"], p["contentHash"]);
        if i % 3 != 0 {
            assert!(f.pictures.is_empty());
            continue;
        }
        // Seven bars of one size: each lit one is a seventh of an eight.
        let share = lit(&f.pictures[0]) / whole;
        let want = f64::from(mask.count_ones()) / 7.0;
        assert!(
            (share - want).abs() < 0.03,
            "sample {}: {share} for {want}",
            i + 1
        );
    }

    // Two eights in a row: nothing turns between them, and yet they are two samples.
    let two = brought(&a, EIGHTS).await;
    let eights = two["content"]["digits"].as_array().expect("digits");
    let first = eights
        .windows(2)
        .position(|w| w[0] == 8 && w[1] == 8)
        .expect("a pair");
    let f = frame(&two, first + 2, json!({ "stateOnly": true, "turn": 90 }))
        .await
        .value;
    assert_eq!(
        (&f["mask"], &f["frame"]["changed"]),
        (&json!(127), &json!(""))
    );

    // The mask is what the firmware did, not what the digit should look like.
    let odd = brought(&a, ODD).await;
    assert_eq!(odd["unlikeDigits"], json!([2]));
    let f = frame(&odd, 2, json!({})).await;
    assert_eq!(
        (&f.value["frame"]["digit"], &f.value["mask"]),
        (&json!(7), &json!(39))
    );
    assert!(f.value["notes"][0].as_str().expect("words").contains("39"));
    let share = lit(&f.pictures[0]) / whole;
    assert!((share - 4.0 / 7.0).abs() < 0.03, "{share}");

    let args = json!({ "project": p["project"], "trace": t["trace"], "sample": 2, "turn": 60, "stateOnly": true });
    let f = a.call("cad_digit_frame", args).await.value;
    assert_eq!((&f["met"], &f["turn"]), (&json!([]), &json!(60.0)));
    let page_ = f["page"].as_str().expect("an address");
    assert!(page_.contains("digit.html#project=") && page_.ends_with("&sample=2&turn=60"));

    let now = a
        .call("cad_open", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(
        (&now["version"], &now["contentHash"]),
        (&p["version"], &p["contentHash"])
    );
    assert_eq!(now["traces"].as_array().map(Vec::len), Some(3));
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn bars_that_run_into_each_other_are_seen_and_set_apart() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = made(&a).await;
    let put = async |p: &Value, gap: f64| {
        let args =
            json!({ "project": p["project"], "version": p["version"], "set": { "bar.gap": gap } });
        a.call("cad_propose", args).await.value
    };
    let done = async |q: &Value| {
        let args = json!({ "project": q["project"], "proposal": q["proposal"], "version": q["baseVersion"] });
        a.call("cad_apply", args).await.value
    };
    let q = put(&p, 2.0).await;
    assert_eq!(q["status"], "breaksRules");
    let hits: Vec<&Value> = q["evaluation"]["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|f| f["code"] == "turnCollision")
        .collect();
    assert_eq!(hits.len(), 8);
    let bad = done(&q).await;
    let q_bad = q;
    // On edge a bar reaches 3 past its axis and its end lies 2 back from the line between two:
    // the wedge past that line on both sides is (2/3)(3-2)^3.
    let t = brought(&a, TABLE).await;
    let args = json!({ "project": p["project"], "trace": t["trace"], "sample": 9, "turn": 90 });
    let f = a.call("cad_digit_frame", args).await;
    let met = f.value["met"].as_array().expect("a list").clone();
    assert_eq!(met.len(), 3);
    for m in &met {
        assert!((m["sharedMm3"].as_f64().expect("mm3") - 2.0 / 3.0).abs() < 1e-6);
    }
    assert_eq!(f.pictures.len(), 1);

    let q = put(&bad, 3.6).await;
    assert_eq!(q["status"], "meetsRules");
    let good = done(&q).await;
    assert_eq!(good["contentHash"], p["contentHash"]);
    let e = json!({ "project": p["project"], "measure": true });
    let e = a.call("cad_evaluate", e).await.value;
    assert_eq!(e["measured"]["elements"].as_array().map(Vec::len), Some(8));
    let motion = &e["evaluation"]["motion"];
    assert_eq!(
        (&motion["stepDegrees"], &motion["positions"]),
        (&json!(5.0), &json!(37))
    );
    // Each pair once, by the way of turning it that went worst, with what all ways gave.
    let pairs = motion["pairs"].as_array().expect("pairs");
    assert_eq!((pairs.len(), motion["worst"].is_null()), (10, true));
    assert!(pairs.iter().all(|r| r["everyWay"]["tried"] == 4 * 37));
    let collided = &q_bad["evaluation"]["motion"]["pairs"][0];
    assert_eq!(
        (&collided["hits"], &collided["everyWay"]["fromToDegrees"]),
        (&json!(19), &json!([45.0, 135.0]))
    );
    let look = json!({ "project": p["project"], "views": ["top", "iso"], "swept": true });
    assert_eq!(a.call("cad_preview", look).await.pictures.len(), 2);

    // The user's page and the agent look at one project.
    let said = json_of(&page(a.port().await, "GET", "/api/digits", Value::Null));
    assert_eq!(said["digits"][0]["version"], good["version"]);
    let back = json!({ "project": p["project"], "version": good["version"] });
    assert_eq!(
        a.call("cad_undo", back).await.value["status"],
        "breaksRules"
    );
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_not_there_and_what_is_no_segment_trace_is_refused_by_name() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = made(&a).await;
    let id = &p["project"];
    let hash = &p["contentHash"];
    let t = brought(&a, TABLE).await;
    let dock = a
        .call("cad_create_lightdock", json!({ "name": "Đèn" }))
        .await
        .value;
    let at = |project: &Value, trace: &Value, sample: usize| json!({ "project": project, "trace": trace, "sample": sample });
    for (tool, args, code) in [
        (
            "cad_save_revision",
            json!({ "project": id, "version": 1, "name": "R", "contentHash": "0".repeat(64) }),
            "refused",
        ),
        (
            "cad_export_verified",
            json!({ "project": id, "revision": "draft", "contentHash": hash }),
            "notSaved",
        ),
        (
            "cad_export_verified",
            json!({ "project": dock["project"], "revision": "R1", "contentHash": hash, "stand": { "mask": 1 } }),
            "badRequest",
        ),
        (
            "cad_compare",
            json!({ "project": id, "from": "R1" }),
            "notFound",
        ),
        (
            "cad_evaluate",
            json!({ "project": id, "revision": "R1" }),
            "notFound",
        ),
        (
            "cad_preview",
            json!({ "project": id, "revision": "R1" }),
            "notFound",
        ),
        (
            "cad_propose",
            json!({ "project": id, "version": 1, "fromRevision": "R1" }),
            "notFound",
        ),
        ("cad_search", json!({ "project": id }), "platesOnly"),
        (
            "cad_preview",
            json!({ "project": id, "width": 1429 }),
            "badRequest",
        ),
        (
            "cad_digit_frame",
            json!({ "project": id, "trace": t["trace"], "sample": 1, "width": 1429 }),
            "badRequest",
        ),
        (
            "cad_preview",
            json!({ "project": id, "seeThrough": ["tray"] }),
            "badRequest",
        ),
        (
            "cad_preview",
            json!({ "project": dock["project"], "swept": true }),
            "badRequest",
        ),
        (
            "cad_propose",
            json!({ "project": id, "version": 1, "set": { "rules.minGap": 0.1 } }),
            "locked",
        ),
        ("cad_digit_frame", at(id, &t["trace"], 0), "noSample"),
        ("cad_digit_frame", at(id, &t["trace"], 12), "noSample"),
        (
            "cad_digit_frame",
            at(id, &json!("s-0000000000000000"), 1),
            "traceNotFound",
        ),
        (
            "cad_digit_frame",
            at(&dock["project"], &t["trace"], 1),
            "digitsOnly",
        ),
        (
            "cad_digit_frame",
            at(&json!("khong-co"), &t["trace"], 1),
            "notFound",
        ),
        ("cad_light_frame", at(id, &t["trace"], 1), "docksOnly"),
        (
            "cad_import_segment_trace",
            json!({ "json": TABLE, "sha256": "0".repeat(64) }),
            "traceAltered",
        ),
        (
            "cad_import_light_trace",
            json!({ "json": TABLE }),
            "traceSchema",
        ),
    ] {
        let e = a.refused(tool, args.clone()).await;
        assert_eq!(e["code"], code, "{tool} {args}");
        assert!(e["recovery"].is_string(), "{tool}");
    }
    let cases: Value = serde_json::from_str(REFUSED).expect("a list");
    for c in cases.as_array().expect("a list") {
        let args = json!({ "json": c["file"] });
        let e = a.refused("cad_import_segment_trace", args).await;
        assert_eq!(e["code"], c["code"], "{}", c["name"]);
    }
    let now = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!((&now["version"], &now["contentHash"]), (&json!(1), hash));
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_widest_picture_offered_is_drawn() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let (p, t) = (made(&a).await, brought(&a, TABLE).await);
    let wide = |png: &[u8]| u32::from_be_bytes(png[16..20].try_into().expect("four"));
    let args = json!({ "project": p["project"], "width": 1428, "views": ["top"] });
    let look = a.call("cad_preview", args).await;
    let args = json!({ "project": p["project"], "trace": t["trace"], "sample": 1, "width": 1428 });
    let frame = a.call("cad_digit_frame", args).await;
    assert_eq!([&look, &frame].map(|g| wide(&g.pictures[0])), [1428, 1428]);
    // What the tool offers is what it takes.
    let tools = a.tools().await;
    let tool = tools.iter().find(|t| t.name == "cad_digit_frame");
    let shape = serde_json::to_value(&tool.expect("the tool").input_schema).expect("JSON");
    assert_eq!(shape["properties"]["width"]["maximum"], 1428);
    a.stop().await;
}

/// A program may change a held figure the user opened to it, but not step back over it, and it is
/// told a way that there is.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_keeps_a_digit_goes_back_to_it_and_hands_it_over_standing_as_chosen() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let (p, t) = (made(&a).await, brought(&a, TABLE).await);
    let id = &p["project"];
    let open = async || a.call("cad_open", json!({ "project": id })).await.value;
    let keep = async |name: &str| {
        let now = open().await;
        let args = json!({ "project": id, "version": now["version"], "name": name, "contentHash": now["contentHash"] });
        a.call("cad_save_revision", args).await.value
    };
    let change = async |more: Value| {
        let mut args = json!({ "project": id, "version": open().await["version"] });
        let all = args.as_object_mut().expect("an object");
        all.extend(more.as_object().expect("an object").clone());
        let q = a.call("cad_propose", args).await.value;
        let args = json!({ "project": id, "proposal": q["proposal"], "version": q["baseVersion"] });
        (a.call("cad_apply", args).await.value, q)
    };
    let r1 = keep("Khe 3,6").await;
    assert_eq!(
        (&r1["revision"], &r1["already"]),
        (&json!("R1"), &json!(false))
    );
    let first = &r1["revisions"][0]["contentHash"];
    // 2 mm: they meet on the way. The revision is kept and marked, and not handed over.
    let (_, q) = change(json!({ "set": { "bar.gap": 2 }, "note": "Thử khe hẹp" })).await;
    assert_eq!(q["elements"].as_array().map(Vec::len), Some(6));
    let r2 = keep("Khe 2").await;
    assert_eq!(r2["revisions"][1]["status"], "breaksRules");
    assert_eq!(r2["revisions"][1]["note"], "Thử khe hẹp");
    let export = |r: &str, hash: &Value, stand: Value| json!({ "project": id, "revision": r, "contentHash": hash, "stand": stand });
    let bad = export(
        "R2",
        &r2["revisions"][1]["contentHash"],
        json!({ "mask": 127 }),
    );
    let e = a.refused("cad_export_verified", bad).await;
    assert_eq!(e["code"], "blocked");
    let args = json!({ "project": id, "from": "R1", "to": "R2" });
    let c = a.call("cad_compare", args).await.value;
    assert_eq!(c["changes"]["changes"][0]["path"], "bar.gap");
    assert_eq!(
        (&c["from"]["failing"], &c["to"]["status"]),
        (&json!([]), &json!("breaksRules"))
    );
    let (back, _) = change(json!({ "fromRevision": "R1" })).await;
    assert_eq!(
        (&back["contentHash"], &back["draft"]["parent"]),
        (first, &json!("R1"))
    );
    let args = json!({ "project": id, "revision": "R2", "measure": true });
    let seen = a.call("cad_evaluate", args).await.value;
    assert_eq!(
        (&seen["of"], &seen["status"]),
        (&json!("R2"), &json!("breaksRules"))
    );
    assert_eq!(seen["measured"]["stepReadBack"]["assembly"]["solids"], 8);

    // From 1 to 2 by 60°, as the frame shows it and as the files have it.
    let args = json!({ "project": id, "revision": "R1", "trace": t["trace"], "sample": 3, "turn": 60, "stateOnly": true });
    let frame = a.call("cad_digit_frame", args).await.value;
    assert_eq!((&frame["of"], &frame["met"]), (&json!("R1"), &json!([])));
    assert!(
        frame["page"].is_null(),
        "only the draft can be opened there"
    );
    let none = json!({ "project": id, "revision": "R1", "contentHash": first });
    let e = a.refused("cad_export_verified", none).await;
    assert_eq!(e["code"], "badRequest");
    let args = export(
        "R1",
        first,
        json!({ "trace": t["trace"], "sample": 3, "turn": 60 }),
    );
    let out = a.call("cad_export_verified", args.clone()).await.value;
    assert_eq!(
        (&out["verified"], &out["label"]),
        (&json!(true), &json!("Mô hình hình học tham khảo"))
    );
    let elements = out["elements"].as_array().expect("elements");
    assert_eq!(elements.len(), 8);
    for (k, e) in elements[..7].iter().enumerate() {
        assert_eq!(e["angleDegrees"], frame["angles"][k], "{k}");
        assert_eq!(e["on"], frame["segments"][k], "{k}");
    }
    assert_eq!(out["stand"]["of"]["sha256"], t["sha256"]);
    let kinds: Vec<&Value> = out["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .map(|c| &c["kind"])
        .collect();
    assert_eq!(kinds, ["stand", "steps", "sweptRooms", "stepReadBack"]);
    let file = std::path::Path::new(out["artifact"]["file"].as_str().expect("a file"));
    assert_eq!(
        file.file_name().and_then(|n| n.to_str()),
        Some("MORPH-ONE_R1_mask6-91_60deg.zip")
    );
    let bytes = std::fs::read(file).expect("it is there");
    assert_eq!(
        out["artifact"]["sha256"],
        plate_studio::model::sha256_hex(&bytes)
    );
    let again = a.call("cad_export_verified", args).await.value;
    assert_eq!(again["artifact"], out["artifact"]);
    let now = open().await;
    assert_eq!(now["exports"].as_array().map(Vec::len), Some(1));
    assert_eq!(now["exports"][0]["stand"]["turnDegrees"], 60.0);
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_step_that_is_the_users_is_refused_with_a_way_to_go_on() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = made(&a).await;
    let put = async |p: &Value, gap: f64| {
        let args = json!({ "project": p["project"], "version": p["version"], "set": { "rules.minGap": gap }, "unlock": ["rules"] });
        let q = a.call("cad_propose", args).await.value;
        let args = json!({ "project": q["project"], "proposal": q["proposal"], "version": q["baseVersion"] });
        a.call("cad_apply", args).await.value
    };
    let now = put(&p, 0.2).await;
    let back = json!({ "project": p["project"], "version": now["version"] });
    let e = a.refused("cad_undo", back).await;
    assert_eq!(
        (&e["code"], &e["locked"]),
        (&json!("stepLocked"), &json!(["rules"]))
    );
    let way = e["recovery"].as_str().expect("words");
    assert!(
        way.contains("workbench") && way.contains("cad_propose") && !way.contains("repeat"),
        "{way}"
    );
    // And the way is there.
    let was = put(&now, 0.5).await;
    assert_eq!(was["contentHash"], p["contentHash"]);
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_only_reads_plays_what_is_there() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let (p, t) = (made(&a).await, brought(&a, TABLE).await);
    // It serves no workbench of its own: it looks at the one that is open.
    let b = Agent::with(&dir, "a-reader", &["--read-only"]).await;
    let names: Vec<String> = b.tools().await.iter().map(|t| t.name.to_string()).collect();
    assert!(names.iter().any(|n| n == "cad_digit_frame"));
    for gone in ["cad_create_digit", "cad_import_segment_trace"] {
        assert!(names.iter().all(|n| n != gone), "{gone}");
    }
    let args = json!({ "project": p["project"], "trace": t["trace"], "sample": 4 });
    let f = b.call("cad_digit_frame", args).await;
    assert_eq!((&f.value["mask"], f.pictures.len()), (&json!(79), 1));
    b.stop().await;
    a.stop().await;
}
