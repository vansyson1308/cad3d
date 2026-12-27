//! Parts designed freely, through the real program and the official client: made, changed, approved
//! by a person, saved, handed over and read back, and refused where they do not hold together.

mod common;

use std::f64::consts::PI;

use common::person::{self, Person};
use common::{Agent, Dir, page, seen};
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

fn part<'a>(e: &'a Value, id: &str) -> &'a Value {
    let all = e["parts"].as_array().expect("a list");
    all.iter().find(|p| p["id"] == id).expect("the part")
}

/// The content of a model, however it is written: what may be left out says the same.
fn content(m: &Value) -> String {
    let m = parametric::model::Model::read(m).unwrap_or_else(|p| panic!("{p:?}"));
    m.content_hash()
}

fn number(v: &Value) -> f64 {
    v.as_f64().expect("a number")
}

/// Holds an evaluation of the stand to the figures of the task.
fn stands(e: &Value, n: u32, x: f64, d: f64) {
    let holes = PI * ((d / 2.0).powi(2) + f64::from(n) * 4.2 * 4.2);
    for (id, count, volume) in [
        ("bracket", 1, (14800.0 - 72.0 - holes) * 8.0),
        ("flange", 1, (PI * 38.0 * 38.0 - holes) * 6.0),
        ("sleeve", n, PI * 12.0 * 14.0),
    ] {
        let p = part(e, id);
        assert_eq!(p["quantity"], count);
        let got = number(&p["measures"]["volumeMm3"]);
        assert!((got - volume).abs() < 1e-9 * volume, "{id}: {got} {volume}");
    }
    let all = e["occurrences"].as_array().expect("a list");
    assert_eq!(all.len(), n as usize + 2);
    for k in 1..=n {
        let a = (13.0 + 360.0 / f64::from(n) * f64::from(k - 1)).to_radians();
        let at = [x + 29.0 * a.cos(), 3.0 + 29.0 * a.sin(), 0.0];
        let id = format!("sleeve.{k}");
        let o = all.iter().find(|o| o["id"] == id.as_str()).expect(&id);
        for (i, want) in at.iter().enumerate() {
            assert!((number(&o["origin"][i]) - want).abs() < 1e-9, "{o}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn from_nothing_to_two_revisions_and_their_packages() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let made = begun(&a, "Giá đỡ thử", &fixture("stand-r1")).await;
    let id = made["project"].as_str().expect("an id").to_string();
    assert_eq!(
        (&made["kind"], &made["status"]),
        (&json!("parametric"), &json!("ready"))
    );
    assert_eq!(made["already"], false);
    stands(&made["evaluation"], 5, -6.0, 20.0);
    // The model comes only with cad_open, whole.
    assert!(made["draft"].get("model").is_none());
    let open = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(
        content(&open["draft"]["model"]),
        content(&fixture("stand-r1"))
    );
    assert_eq!(open["contentHash"], content(&fixture("stand-r1")));
    assert_eq!(open["figures"]["pitch"], 72);
    let again = begun(&a, "Giá đỡ thử", &fixture("stand-r1")).await;
    assert_eq!(
        (&again["project"], &again["already"]),
        (&made["project"], &json!(true))
    );

    let save = |name: &str, p: &Value| json!({ "project": id, "version": p["version"], "name": name, "contentHash": p["contentHash"] });
    let e = a.refused("cad_save_revision", save("Năm lỗ", &open)).await;
    assert_eq!(e["code"], "approval_required");
    let at = e["page"].as_str().expect("an address");
    assert!(
        at.starts_with("http://127.0.0.1:") && at.contains(&format!("model.html#project={id}")),
        "{at}"
    );
    let now = a.approved(&id, None).await;
    assert_eq!(now["approval"]["state"], "approved");
    let one = a
        .call("cad_save_revision", save("Năm lỗ", &now))
        .await
        .value;
    assert_eq!(one["revision"], "R1");
    let export = |r: &str, p: &Value| {
        let all = p["revisions"].as_array().expect("a list");
        let hash = &all.iter().find(|x| x["id"] == r).expect("saved")["contentHash"];
        json!({ "project": id, "revision": r, "contentHash": hash })
    };
    let first = a
        .call("cad_export_verified", export("R1", &one))
        .await
        .value;
    assert_eq!(first["bom"].as_array().map(Vec::len), Some(3));
    let quantities: Vec<&Value> = first["bom"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|b| &b["quantity"])
        .collect();
    assert_eq!(quantities, [1, 1, 5]);

    // Three figures, one proposal; seen before it is made.
    let set = json!({ "parameters.N.value": 7, "parameters.x.value": 4, "parameters.D.value": 24 });
    let args = json!({ "project": id, "version": one["version"].as_u64().unwrap() + 1, "set": set, "label": "Bảy lỗ" });
    let q = a.call("cad_propose", args).await.value;
    stands(&q["evaluation"], 7, 4.0, 24.0);
    assert_eq!(q["difference"]["changesInAll"], 3);
    assert_eq!(q["difference"]["unchangedParts"], json!([]));
    let sleeve = q["difference"]["parts"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|p| p["id"] == "sleeve")
        .expect("it has more copies");
    assert_eq!(sleeve["before"]["volumeMm3"], sleeve["after"]["volumeMm3"]);
    let look =
        json!({ "project": id, "proposal": q["proposal"], "views": ["iso", "top"], "width": 700 });
    let shown = a.call("cad_preview", look).await;
    assert_eq!(shown.pictures.len(), 2);
    for p in &shown.pictures {
        let (w, h, share) = seen(p);
        assert_eq!((w, h), (700, 660));
        assert!(share > 0.05, "{share}");
    }
    let cut = json!({ "project": id, "proposal": q["proposal"], "section": { "axis": "y", "at": 3 }, "seeThrough": ["flange"], "show": ["bracket", "flange", "sleeve.1"], "width": 700 });
    assert_eq!(a.call("cad_preview", cut).await.pictures.len(), 1);
    let args = json!({ "project": id, "proposal": q["proposal"], "version": q["baseVersion"] });
    let now = a.call("cad_apply", args.clone()).await.value;
    assert_eq!(now["approval"]["state"], "stale");
    assert_eq!(
        a.call("cad_apply", args).await.value["applied"]["already"],
        true
    );
    let e = a.refused("cad_save_revision", save("Bảy lỗ", &now)).await;
    assert_eq!(e["code"], "stale_approval");
    let now = a.approved(&id, None).await;
    let two = a
        .call("cad_save_revision", save("Bảy lỗ", &now))
        .await
        .value;
    let second = a
        .call("cad_export_verified", export("R2", &two))
        .await
        .value;
    assert_eq!(second["bom"][2]["quantity"], 7);
    let d = a
        .call(
            "cad_compare",
            json!({ "project": id, "from": "R1", "to": "R2" }),
        )
        .await
        .value;
    assert_eq!(
        (&d["from"]["occurrences"], &d["to"]["occurrences"]),
        (&json!(7), &json!(9))
    );

    // Another run of the program finds both, and packs the first again to the byte.
    a.stop().await;
    let a = Agent::start(&dir, "phiên khác").await;
    let list = a.call("cad_list_projects", Value::Null).await.value;
    let line = &list["projects"][0];
    assert_eq!(
        (&line["project"], &line["kind"], &line["revisions"]),
        (&json!(id), &json!("parametric"), &json!(2))
    );
    let now = a
        .call("cad_open", json!({ "project": "Giá đỡ thử" }))
        .await
        .value;
    let again = a
        .call("cad_export_verified", export("R1", &now))
        .await
        .value;
    assert_eq!(again["artifact"]["sha256"], first["artifact"]["sha256"]);
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_of_another_shape_is_measured_where_it_stands() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let made = begun(&a, "Tay đòn", &fixture("lever")).await;
    let id = &made["project"];
    let turned: Vec<&Value> = made["evaluation"]["occurrences"]
        .as_array()
        .expect("a list")
        .iter()
        .filter(|o| !o["rotation"].is_null())
        .collect();
    assert!(!turned.is_empty(), "nothing is turned");
    let whole = a
        .call("cad_evaluate", json!({ "project": id, "measure": true }))
        .await
        .value;
    assert_eq!(content(&whole["model"]), content(&fixture("lever")));
    assert!(whole["evaluation"]["parts"][0]["measures"]["rounds"].is_array());
    let names: Vec<&Value> = whole["evaluation"]["occurrences"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|o| &o["id"])
        .collect();
    let args = json!({ "project": id, "pairs": [[names[0], names[1]]] });
    let pair = &a.call("cad_evaluate", args).await.value["measuredPairs"][0];
    assert_eq!(&pair["a"], names[0]);
    let args = json!({ "project": id, "pairs": [["none", names[1]]] });
    assert_eq!(
        a.refused("cad_evaluate", args).await["code"],
        "no_such_placed"
    );
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_does_not_hold_together_is_refused_with_its_place() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let mut open = fixture("stand-r1");
    open["parts"]["bracket"]["profiles"]["outline"]["loops"] = json!({ "o": { "path": { "start": [0, 0], "segments": [{ "line": [9, 0] }, { "line": [9, 9] }] } } });
    let e = a
        .refused("cad_create_model", json!({ "name": "Hở", "model": open }))
        .await;
    assert_eq!(e["code"], "invalid_model");
    let p = &e["problems"][0];
    assert_eq!(
        (&p["code"], &p["object"]["id"]),
        (&json!("profile_open"), &json!("outline"))
    );
    let list = a.call("cad_list_projects", Value::Null).await.value;
    assert_eq!(list["projects"], json!([]), "nothing was stored");

    let made = begun(&a, "Giá đỡ thử", &fixture("stand-r1")).await;
    let id = &made["project"];
    let propose = |set: Value| json!({ "project": id, "version": 1, "set": set });
    let round =
        json!({ "parameters.x.value": { "param": "y" }, "parameters.y.value": { "param": "x" } });
    let e = a.refused("cad_propose", propose(round)).await;
    assert_eq!(
        (&e["code"], &e["problems"][0]["code"]),
        (&json!("invalid_model"), &json!("reference_cycle"))
    );
    let many = a
        .refused(
            "cad_propose",
            propose(json!({ "parameters.N.value": 129, "parameters.N.max": null })),
        )
        .await;
    assert_eq!(many["problems"][0]["code"], "limit_exceeded");

    // An older proposal, after the project went on.
    let old = a
        .call("cad_propose", propose(json!({ "parameters.N.value": 6 })))
        .await
        .value;
    let new = a
        .call("cad_propose", propose(json!({ "parameters.N.value": 8 })))
        .await
        .value;
    let apply = |q: &Value| json!({ "project": id, "proposal": q["proposal"], "version": q["baseVersion"] });
    a.call("cad_apply", apply(&new)).await;
    assert_eq!(
        a.refused("cad_apply", apply(&old)).await["code"],
        "conflict"
    );

    // One sleeve moved by a millimetre: it is looked at, and goes no further.
    let args = json!({ "project": id, "version": 2, "set": { "occurrences.sleeve.place.0.translate.0": { "add": [{ "param": "x" }, { "param": "ring" }, { "mm": 1 }] } } });
    let q = a.call("cad_propose", args).await.value;
    assert_eq!(
        q["status"], "interference",
        "{}",
        q["evaluation"]["problems"]
    );
    let now = a.call("cad_apply", apply(&q)).await.value;
    let save = json!({ "project": id, "version": now["version"], "name": "Lỗi", "contentHash": now["contentHash"] });
    let e = a.refused("cad_save_revision", save).await;
    assert_eq!(
        (&e["code"], &e["problems"][0]["code"]),
        (&json!("blocked"), &json!("interference"))
    );
    let draft = json!({ "project": id, "revision": "draft", "contentHash": now["contentHash"] });
    assert_eq!(
        a.refused("cad_export_verified", draft).await["code"],
        "blocked"
    );
    let person = Person::at(a.port().await);
    assert!(person.look(id.as_str().unwrap(), None)["ticket"].is_null());

    // What belongs to another kind is told so and not left out in silence.
    let plate = a
        .call("cad_create_plate", json!({ "name": "Tấm" }))
        .await
        .value;
    let p = &plate["project"];
    for (tool, args) in [
        (
            "cad_propose",
            json!({ "project": p, "version": 1, "model": fixture("lever") }),
        ),
        (
            "cad_propose",
            json!({ "project": p, "version": 1, "unlockPaths": ["parameters.D"] }),
        ),
        (
            "cad_propose",
            json!({ "project": id, "version": 3, "unlock": ["thickness"], "set": {} }),
        ),
        (
            "cad_evaluate",
            json!({ "project": p, "pairs": [["a", "b"]] }),
        ),
        ("cad_preview", json!({ "project": p, "show": ["a"] })),
    ] {
        assert_eq!(
            a.refused(tool, args.clone()).await["code"],
            "badRequest",
            "{tool} {args}"
        );
    }
    assert_eq!(
        a.refused("cad_search", json!({ "project": id })).await["code"],
        "platesOnly"
    );
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_user_holds_needs_their_word() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let made = begun(&a, "Giá đỡ thử", &fixture("stand-r1")).await;
    let id = made["project"].as_str().expect("an id");
    let locks = json!({ "version": 1, "locks": ["parameters.D"] });
    let said = page(
        a.port().await,
        "PUT",
        &format!("/api/models/{id}/locks"),
        locks,
    );
    assert_eq!(said.status, 200, "{}", person::json_of(&said));
    let set = json!({ "parameters.D.value": 24 });
    let e = a
        .refused(
            "cad_propose",
            json!({ "project": id, "version": 2, "set": set }),
        )
        .await;
    assert_eq!(
        (&e["code"], &e["locked"]),
        (&json!("locked"), &json!(["parameters.D"]))
    );
    assert!(
        e["recovery"].as_str().unwrap().contains("unlockPaths"),
        "{e}"
    );
    let args = json!({ "project": id, "version": 2, "set": set, "unlockPaths": ["parameters.D"] });
    let q = a.call("cad_propose", args).await.value;
    assert_eq!(q["opened"], json!(["parameters.D"]));
    let now = a
        .call(
            "cad_apply",
            json!({ "project": id, "proposal": q["proposal"], "version": 2 }),
        )
        .await
        .value;
    let e = a
        .refused(
            "cad_undo",
            json!({ "project": id, "version": now["version"] }),
        )
        .await;
    assert_eq!(e["code"], "stepLocked");
    a.stop().await;
}

/// How long the answers are, so that a change that makes them grow is seen.
#[tokio::test(flavor = "multi_thread")]
async fn answers_stay_short_however_many_copies_there_are() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let long = |v: &Value| v.to_string().len();
    let tools = serde_json::to_string(&a.tools().await).expect("JSON").len();
    let can = a.call("cad_capabilities", Value::Null).await.value;
    let of_models = can["projectKinds"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|k| k["kind"] == "parametric")
        .expect("told");
    let made = begun(&a, "Giá đỡ thử", &fixture("stand-r1")).await;
    let id = &made["project"];
    let set = json!({ "parameters.N.value": 12 });
    let q = a
        .call(
            "cad_propose",
            json!({ "project": id, "version": 1, "set": set }),
        )
        .await
        .value;
    let open = a.call("cad_open", json!({ "project": id })).await.value;
    let whole = a
        .call("cad_evaluate", json!({ "project": id, "measure": true }))
        .await
        .value;
    println!(
        "tools/list {tools} B, cad_capabilities {} B of which parametric {} B, cad_create_model {} B, cad_propose to 12 copies {} B, cad_open {} B, cad_evaluate with measure {} B",
        long(&can),
        long(of_models),
        long(&made),
        long(&q),
        long(&open),
        long(&whole)
    );
    assert!(long(&made) < 8_000, "{}", long(&made));
    assert!(long(&q) < 14_000, "{}", long(&q));
    // A third of it is the codes, and a third what joints and requirements are written like. What
    // there is of cams and of the way of a tool stands together, for who asks for that.
    // What is easily taken for something else, which round 11 asked to be told, is held to a length of
    // its own, and all else to the one it had before.
    let of_paths = long(&of_models["path"]);
    let mistaken = long(&of_models["path"]["conventions"]);
    assert!(mistaken < 1_900, "{mistaken}");
    assert!(of_paths - mistaken < 7_000, "{of_paths}, {mistaken}");
    assert!(long(of_models) - of_paths < 20_000, "{}", long(of_models));
    a.stop().await;
}

/// What a program says of who gave a figure goes through as what it said, and is known until the
/// figure changes.
#[tokio::test(flavor = "multi_thread")]
async fn who_gave_a_figure_is_told_as_far_as_there_is_something_to_show() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let model = fixture("stand-r1");
    let sources = json!({ "parameters.D": { "by": "user", "evidence": "tin nhắn đầu: lỗ 20 mm" } });
    let args = json!({ "name": "Giá đỡ thử", "model": model, "sources": sources });
    let made = a.call("cad_create_model", args).await.value;
    let id = &made["project"];
    let source =
        |v: &Value, id: &str| v["valueOrigins"][format!("parameters.{id}")]["source"].clone();
    let d = source(&made, "D");
    assert_eq!(
        (&d["by"], &d["evidence"]["kind"], &d["evidence"]["words"]),
        (
            &json!("user"),
            &json!("told"),
            &json!("tin nhắn đầu: lỗ 20 mm")
        )
    );
    assert_eq!(source(&made, "N"), json!({ "by": "unknown" }));
    let pitch = &made["valueOrigins"]["parameters.pitch"];
    assert_eq!(
        (&pitch["how"], &pitch["uses"]),
        (&json!("expression"), &json!(["N"]))
    );
    // Asked for once more it is the same project, as it was.
    let args = json!({ "name": "Giá đỡ thử", "model": model });
    let again = a.call("cad_create_model", args).await.value;
    assert_eq!((&again["already"], &again["project"]), (&json!(true), id));
    assert_eq!(source(&again, "D"), d);

    // Every tool that shows a model tells the same.
    let open = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(open["valueOrigins"], made["valueOrigins"]);
    let e = a.call("cad_evaluate", json!({ "project": id })).await.value;
    assert_eq!(e["valueOrigins"], made["valueOrigins"]);

    let sources = json!({ "parameters.N": { "by": "agent", "evidence": "đủ cho tải" } });
    let set = json!({ "parameters.N.value": 6, "parameters.D.value": 22 });
    let args = json!({ "project": id, "version": 1, "set": set, "sources": sources });
    let q = a.call("cad_propose", args).await.value;
    assert_eq!(source(&q, "D"), json!({ "by": "unknown" }));
    assert_eq!(source(&q, "N")["evidence"]["words"], "đủ cho tải");
    assert!(
        q["warnings"].to_string().contains("lời chương trình khai"),
        "{q}"
    );
    let args = json!({ "project": id, "proposal": q["proposal"], "version": 1 });
    let now = a.call("cad_apply", args).await.value;
    assert_eq!(source(&now, "N")["evidence"]["version"], 2);

    for (said, code) in [
        (
            json!({ "parameters.none": { "by": "user", "evidence": "có nói" } }),
            "no_such_parameter",
        ),
        (
            json!({ "parameters.D": { "by": "user" } }),
            "evidence_required",
        ),
        (
            json!({ "parameters.D": { "by": "user", "evidence": { "kind": "page", "version": 2 } } }),
            "bad_source",
        ),
    ] {
        let args = json!({ "project": id, "version": 2, "sources": said });
        let e = a.refused("cad_propose", args).await;
        assert_eq!(
            (&e["code"], &e["problems"][0]["code"]),
            (&json!("invalid_sources"), &json!(code))
        );
        assert!(
            e["recovery"]
                .as_str()
                .is_some_and(|r| r.contains("Leave out what you cannot show")),
            "{e}"
        );
    }
    let open = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(open["version"], 2);

    // A plate has a way of its own.
    let plate = a
        .call("cad_create_plate", json!({ "name": "Tấm" }))
        .await
        .value;
    let args = json!({ "project": plate["project"], "version": 1, "sources": { "parameters.D": { "by": "user", "evidence": "có nói" } } });
    let e = a.refused("cad_propose", args).await;
    assert_eq!(e["code"], "badRequest");
    assert!(plate["valueOrigins"].is_null() && plate["fieldOrigins"].is_object());
    a.stop().await;
}

/// The first acceptance of the diff of places: a tube a millimetre further along X leaves every
/// volume as it is.
#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_only_stands_elsewhere_is_told_with_how_far() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let tube = |d: f64| json!({ "circle": { "diameter": d } });
    let mut model = json!({
        "schema": "hsa.parametric-model/v1",
        "parameters": { "gap": { "kind": "length", "value": 40 } },
        "parts": { "tube": {
            "profiles": { "ring": { "loops": { "out": tube(20.0), "bore": tube(12.0) } } },
            "features": { "body": { "op": "extrude", "profile": "ring", "to": 30 } },
            "body": "body",
        } },
        "occurrences": {
            "first": { "part": "tube" },
            "second": { "part": "tube", "place": [{ "translate": [{ "param": "gap" }, 0, 0] }] },
        },
    });
    let made = begun(&a, "Hai ống", &model).await;
    let id = &made["project"];
    let volume = PI * (100.0 - 36.0) * 30.0 * 2.0;
    let total = |e: &Value| number(&e["evaluation"]["assembly"]["volumeMm3"]);
    assert!((total(&made) - volume).abs() < 1e-9 * volume);
    let args = json!({ "project": id, "version": 1, "set": { "parameters.gap.value": 41 } });
    let q = a.call("cad_propose", args).await.value;
    assert_eq!(total(&q), total(&made));
    let d = &q["difference"];
    assert_eq!(
        (&d["parts"], &d["unchangedParts"]),
        (&json!([]), &json!(["tube"]))
    );
    let moved = json!([{
        "id": "second", "part": "tube", "change": "moved",
        "before": { "origin": [40.0, 0.0, 0.0] }, "after": { "origin": [41.0, 0.0, 0.0] },
        "movedMm": 1.0, "turnedDeg": 0.0,
    }]);
    assert_eq!(d["occurrences"], moved);
    let now = a.approved(id.as_str().expect("an id"), None).await;
    let args = json!({ "project": id, "version": now["version"], "name": "Một", "contentHash": now["contentHash"] });
    let kept = a.call("cad_save_revision", args).await.value;
    let set = json!({ "parameters.gap.value": 41 });
    let args = json!({ "project": id, "version": kept["version"], "set": set });
    let q = a.call("cad_propose", args).await.value;
    let args = json!({ "project": id, "from": "R1", "proposal": q["proposal"] });
    let c = a.call("cad_compare", args).await.value;
    assert_eq!(c["changes"]["occurrences"], moved);

    // However many there are the answer stays short, and says how many it leaves out.
    model["occurrences"]["second"]["pattern"] = json!({
        "count": 60, "step": 6, "axis": { "origin": [0, 0, 0], "direction": [0, 0, 1] },
    });
    model["parameters"]["gap"]["value"] = json!(400);
    let made = begun(&a, "Nhiều ống", &model).await;
    let args =
        json!({ "project": made["project"], "version": 1, "set": { "parameters.gap.value": 401 } });
    let q = a.call("cad_propose", args).await.value;
    let d = &q["difference"];
    assert_eq!(d["occurrences"].as_array().map(Vec::len), Some(40));
    assert_eq!(d["occurrencesInAll"], 60);
    for o in d["occurrences"].as_array().expect("a list") {
        assert!((number(&o["movedMm"]) - 1.0).abs() < 1e-9, "{o}");
    }
    a.stop().await;
}
