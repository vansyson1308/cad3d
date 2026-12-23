//! Plates through the protocol: the real program at the other end of the official client.

mod common;

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

use common::{Agent, Dir, json_of, page, seen};
use plate_studio::package::verify;
use plate_studio::place::Host;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

#[tokio::test(flavor = "multi_thread")]
async fn the_server_and_its_tools_describe_themselves() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let about = a.about();
    assert_eq!(about["serverInfo"]["name"], "cad3d-mcp");
    let said = about["instructions"].as_str().expect("instructions");
    assert!(said.contains("conflict") && said.contains("certification"));
    let tools = a.tools().await;
    let names: BTreeSet<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    for want in [
        "workbench_status",
        "plate_list_projects",
        "plate_open_project",
        "plate_create_project",
        "plate_edit_draft",
        "plate_undo",
        "plate_evaluate",
        "plate_build",
        "plate_measure",
        "plate_compare_revisions",
        "plate_search_alternatives",
        "plate_save_revision",
        "plate_export_package",
        "plate_preview",
    ] {
        assert!(names.contains(want), "{want} is missing");
    }
    for t in &tools {
        let about = t.description.as_deref().unwrap_or_default();
        assert!(about.len() > 40, "{}: {about}", t.name);
        assert_eq!(t.input_schema["type"], "object", "{}", t.name);
        // A misspelt argument is an error, not something quietly passed over.
        assert_eq!(t.input_schema["additionalProperties"], false, "{}", t.name);
        let h = t.annotations.as_ref().expect("annotations");
        assert_eq!(h.open_world_hint, Some(false), "{}", t.name);
        assert!(h.read_only_hint.is_some(), "{}", t.name);
    }
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plate_goes_from_figures_to_a_checked_package() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = a
        .call(
            "plate_create_project",
            json!({ "name": "Gá cảm biến", "set": {
                "plate.width": 160, "plate.height": 100, "plate.thickness": 12,
                "a.pitchX": 120, "a.pitchY": 60, "a.diameter": 9,
                "b.pitchX": 60, "b.pitchY": 30, "b.diameter": 7,
                "rules.minHoleGap": 5, "rules.minEdgeGap": 8,
                "rules.source": "Xưởng thử", "rules.sample": false,
            }}),
        )
        .await
        .value;
    let id = p["project"].clone();
    assert_eq!(
        (&p["version"], &p["evaluation"]["passes"]),
        (&json!(1), &json!(true))
    );

    // R1, by the name as well as by the id.
    let saved = a
        .call(
            "plate_save_revision",
            json!({ "project": "Gá cảm biến", "version": 1, "name": "Bản đầu", "content_hash": p["evaluation"]["contentHash"] }),
        )
        .await
        .value;
    assert_eq!(saved["revisions"][0]["id"], "R1");

    // B's holes are moved onto A's: the review says which, and by how much.
    let bad = a
        .call(
            "plate_edit_draft",
            json!({ "project": id, "version": saved["version"], "set": { "b.pitchX": 104, "b.pitchY": 60 }, "label": "B rộng hơn" }),
        )
        .await
        .value;
    let e = &bad["evaluation"];
    assert_eq!(e["passes"], false);
    let f = &e["findings"][0];
    // Centres 8 mm apart, radii 4.5 and 3.5: the rims just touch.
    assert_eq!(f["value"], json!(0.0));
    assert_eq!(f["holes"].as_array().map(Vec::len), Some(2));
    let said = a
        .refused(
            "plate_export_package",
            json!({ "project": id, "version": bad["version"], "revision": "R2" }),
        )
        .await;
    assert_eq!(said["code"], "notFound");

    // A what-if changes nothing that is stored.
    let tried = a
        .call(
            "plate_evaluate",
            json!({ "project": id, "set": { "b.pitchX": 66, "b.pitchY": 30 } }),
        )
        .await
        .value;
    assert_eq!(
        (&tried["tried"], &tried["evaluation"]["passes"]),
        (&json!(true), &json!(true))
    );
    let now = a
        .call("plate_open_project", json!({ "project": id }))
        .await
        .value;
    assert_eq!(
        (&now["version"], &now["draft"]["spec"]["b"]["pitchX"]),
        (&bad["version"], &json!(104.0))
    );

    let good = a
        .call(
            "plate_edit_draft",
            json!({ "project": id, "version": now["version"], "set": { "b.pitchX": 66, "b.pitchY": 30 } }),
        )
        .await
        .value;
    let saved = a
        .call(
            "plate_save_revision",
            json!({ "project": id, "version": good["version"], "name": "Bước B 66", "content_hash": good["evaluation"]["contentHash"] }),
        )
        .await
        .value;
    let log = saved["recentChanges"].as_array().expect("a list");
    assert!(log.iter().all(|e| e["by"] == "mcp:a-client"), "{log:?}");
    assert!(log.iter().any(|e| e["what"] == "B rộng hơn"));

    // Measured on the solid: 160 × 100 × 12 less eight cylinders.
    let m = a
        .call("plate_measure", json!({ "project": id, "revision": "R2" }))
        .await
        .value;
    let circle = |d: f64| std::f64::consts::PI * d * d / 4.0;
    let want = 12.0 * (160.0 * 100.0 - 4.0 * circle(9.0) - 4.0 * circle(7.0));
    let volume = m["volumeMm3"].as_f64().expect("a volume");
    assert!(
        (volume / want - 1.0).abs() < 1e-9,
        "{volume} against {want}"
    );
    let b_ne = m["holes"]
        .as_array()
        .expect("holes")
        .iter()
        .find(|h| h["id"] == "B.NE")
        .expect("B.NE");
    assert!((b_ne["x"].as_f64().expect("x") - 33.0).abs() < 1e-6);
    let b = a
        .call("plate_build", json!({ "project": id, "revision": "R2" }))
        .await
        .value;
    assert_eq!(
        (&b["valid"], &b["solid"]["throughHoles"]),
        (&json!(true), &json!(8))
    );

    let c = a
        .call(
            "plate_compare_revisions",
            json!({ "project": id, "from": "R1", "to": "R2" }),
        )
        .await
        .value;
    let moved = c["changes"]["movedHoles"].as_array().expect("moves");
    assert_eq!(moved.len(), 4);
    assert!(moved.iter().all(|m| m["distance"] == json!(3.0)));

    let x = a
        .call(
            "plate_export_package",
            json!({ "project": id, "version": saved["version"], "revision": "R2" }),
        )
        .await
        .value;
    let file = std::path::PathBuf::from(x["file"].as_str().expect("a path"));
    assert_eq!(file.parent(), Some(dir.0.join("data/exports").as_path()));
    let bytes = std::fs::read(&file).expect("the package");
    let opened = verify(&bytes, &Ctx::new()).expect("it holds together");
    assert_eq!(opened.manifest.revision.id, "R2");
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_sees_the_plate_and_not_a_picture_of_something_else() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = a
        .call("plate_create_project", json!({ "name": "Xem" }))
        .await
        .value;
    let sheet = a
        .call("plate_preview", json!({ "project": p["project"] }))
        .await;
    assert_eq!(sheet.pictures.len(), 1);
    let (w, h, share) = seen(&sheet.pictures[0]);
    assert_eq!((w, h), (1000, 750));
    assert!(share > 0.2, "{share}");
    // From the top, the plate less its holes, to scale: 160 × 100 with holes of 9 and 7.
    let look = |set: Value| {
        let a = &a;
        let args = json!({ "project": p["project"], "views": ["top", "iso"], "set": set });
        async move { a.call("plate_preview", args).await }
    };
    let whole = look(json!({})).await;
    let names: Vec<&Value> = whole.value["pictures"]
        .as_array()
        .expect("two")
        .iter()
        .map(|p| &p["view"])
        .collect();
    assert_eq!(names, ["top", "iso"]);
    let bored = look(json!({ "a.diameter": 30 })).await;
    let scale = whole.value["pictures"][0]["pixelsPerMm"]
        .as_f64()
        .expect("a scale");
    let circle = |d: f64| std::f64::consts::PI * d * d / 4.0;
    let want = 4.0 * (circle(30.0) - circle(9.0)) * scale * scale / (1000.0 * 750.0);
    let less = seen(&whole.pictures[0]).2 - seen(&bored.pictures[0]).2;
    assert!((less / want - 1.0).abs() < 0.05, "{less} against {want}");
    assert_ne!(whole.pictures[1], bored.pictures[1]);
    // Straight through a hole of A, the cut face has a gap as wide as the hole.
    let cut = a
        .call(
            "plate_preview",
            json!({ "project": p["project"], "section": { "axis": "y", "at": 30 } }),
        )
        .await;
    assert_eq!(
        (cut.pictures.len(), &cut.value["pictures"][0]["view"]),
        (1, &json!("front"))
    );
    // A layout with no sound solid has no picture.
    let e = a
        .refused(
            "plate_preview",
            json!({ "project": p["project"], "set": { "a.pitchX": 400 } }),
        )
        .await;
    assert_eq!(e["code"], "noShape");
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn neither_the_agent_nor_the_page_writes_over_the_other() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = a
        .call("plate_create_project", json!({ "name": "Chung" }))
        .await
        .value;
    let id = p["project"].as_str().expect("an id").to_string();
    let port = a.port().await;
    let path = format!("/api/projects/{id}");

    // The page opens it, the agent changes it, and the page writes what it held.
    let held = json_of(&page(port, "GET", &path, Value::Null));
    let edited = a
        .call(
            "plate_edit_draft",
            json!({ "project": id, "version": 1, "set": { "plate.width": 180 } }),
        )
        .await
        .value;
    let mut draft = held["project"]["draft"].clone();
    draft["spec"]["plate"]["height"] = json!(120.0);
    let write = |version: &Value, draft: &Value, undo: &Value| {
        let body =
            json!({ "version": version, "draft": draft, "history": { "undo": undo, "redo": [] } });
        page(port, "PUT", &format!("{path}/draft"), body)
    };
    let said = write(&held["version"], &draft, &json!([]));
    assert_eq!(said.status, 409);
    let e = json_of(&said)["error"].clone();
    assert_eq!(
        (&e["code"], &e["current"]),
        (&json!("conflict"), &edited["version"])
    );
    assert_eq!(e["last"]["by"], "mcp:a-client");

    // It opens the project again, and now the agent is the one behind.
    let held = json_of(&page(port, "GET", &path, Value::Null));
    assert_eq!(held["project"]["draft"]["spec"]["plate"]["width"], 180.0);
    let mut draft = held["project"]["draft"].clone();
    let step = json!({ "label": "Chiều cao phôi", "spec": draft["spec"], "locks": draft["locks"], "parent": null });
    draft["spec"]["plate"]["height"] = json!(120.0);
    let said = write(
        &held["version"],
        &draft,
        &json!([held["history"]["undo"][0], step]),
    );
    assert_eq!(said.status, 200);
    for (tool, more) in [
        ("plate_edit_draft", json!({ "set": { "plate.width": 200 } })),
        ("plate_undo", json!({})),
        (
            "plate_save_revision",
            json!({ "name": "x", "content_hash": edited["evaluation"]["contentHash"] }),
        ),
    ] {
        let mut args = json!({ "project": id, "version": edited["version"] });
        args.as_object_mut()
            .expect("an object")
            .extend(more.as_object().expect("an object").clone());
        let e = a.refused(tool, args).await;
        assert_eq!(e["code"], "conflict", "{tool}");
        assert_eq!(
            (&e["last"]["by"], &e["last"]["what"]),
            (&json!("browser"), &json!("Chiều cao phôi"))
        );
        assert!(e["hint"].as_str().is_some_and(|h| h.contains("browser")));
    }
    let now = a
        .call("plate_open_project", json!({ "project": id }))
        .await
        .value;
    let plate = &now["draft"]["spec"]["plate"];
    assert_eq!(
        (&plate["width"], &plate["height"]),
        (&json!(180.0), &json!(120.0))
    );

    // Seen again, it can be stepped back: first the page's step, then the agent's own.
    let one = a
        .call(
            "plate_undo",
            json!({ "project": id, "version": now["version"] }),
        )
        .await
        .value;
    assert_eq!(one["draft"]["spec"]["plate"]["height"], 100.0);
    let two = a
        .call(
            "plate_undo",
            json!({ "project": id, "version": one["version"] }),
        )
        .await
        .value;
    assert_eq!(two["draft"]["spec"]["plate"]["width"], 160.0);
    let e = a
        .refused(
            "plate_undo",
            json!({ "project": id, "version": two["version"] }),
        )
        .await;
    assert_eq!(e["code"], "refused");
    let again = a
        .call(
            "plate_undo",
            json!({ "project": id, "version": two["version"], "redo": true }),
        )
        .await
        .value;
    assert_eq!(again["draft"]["spec"]["plate"]["width"], 180.0);
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_agents_share_a_folder_and_one_goes_on_when_the_other_ends() {
    let dir = Dir::new();
    let first = Agent::start(&dir, "first").await;
    let p = first
        .call("plate_create_project", json!({ "name": "Hai người" }))
        .await
        .value;
    let second = Agent::start(&dir, "second").await;
    let at = |v: &Value| (v["workbench"].clone(), v["servedByThisProcess"].clone());
    let one = at(&first.call("workbench_status", Value::Null).await.value);
    let two = at(&second.call("workbench_status", Value::Null).await.value);
    assert_eq!(
        (&one.0, &one.1, &two.1),
        (&two.0, &json!(true), &json!(false))
    );
    let edit = json!({ "project": p["project"], "version": 1, "set": { "plate.width": 170 } });
    let done = second.call("plate_edit_draft", edit.clone()).await.value;
    let e = first.refused("plate_edit_draft", edit).await;
    assert_eq!(
        (&e["code"], &e["last"]["by"]),
        (&json!("conflict"), &json!("mcp:second"))
    );
    first.stop().await;
    // The page's address stays good: whoever goes on answers at it.
    let now = second
        .call("plate_open_project", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(now["version"], done["version"]);
    let two = at(&second.call("workbench_status", Value::Null).await.value);
    assert_eq!(two, (one.0, json!(true)));
    second.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workbench_already_open_is_joined() {
    let dir = Dir::new();
    let host = Host::open(&dir.0.join("data"), Some(0), None).expect("it opens");
    let a = Agent::start(&dir, "a-client").await;
    let at = a.call("workbench_status", Value::Null).await.value;
    assert_eq!(at["servedByThisProcess"], false);
    assert_eq!(a.port().await, host.port());
    // It starts with the sample every new folder has.
    let list = a.call("plate_list_projects", Value::Null).await.value;
    assert_eq!(list["projects"].as_array().map(Vec::len), Some(1));
    a.stop().await;
    drop(host);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_makes_no_sense_is_refused_and_the_server_goes_on() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = a
        .call("plate_create_project", json!({ "name": "Thử" }))
        .await
        .value;
    let id = &p["project"];
    for (tool, args) in [
        ("plate_edit_draft", json!({ "project": id })),
        (
            "plate_edit_draft",
            json!({ "project": id, "version": 1, "sett": {} }),
        ),
        ("plate_open_project", json!({})),
        (
            "plate_preview",
            json!({ "project": id, "views": ["sideways"] }),
        ),
        ("shell", json!({ "command": "true" })),
    ] {
        let bad = match a.raw(tool, args.clone()).await {
            Err(_) => true,
            Ok(r) => r.is_error == Some(true),
        };
        assert!(bad, "{tool} {args}");
    }
    for (project, code) in [("../../secret", "notFound"), ("p-000000000000", "notFound")] {
        let e = a
            .refused("plate_open_project", json!({ "project": project }))
            .await;
        assert_eq!(e["code"], code, "{project}");
    }
    let e = a
        .refused(
            "plate_edit_draft",
            json!({ "project": id, "version": 1, "set": { "b.pitch": 1 } }),
        )
        .await;
    assert!(
        e["message"]
            .as_str()
            .is_some_and(|m| m.contains("b.pitchX")),
        "{e}"
    );
    let e = a
        .refused("plate_preview", json!({ "project": id, "width": 9000 }))
        .await;
    assert_eq!(e["code"], "buildFailed");
    let now = a
        .call("plate_open_project", json!({ "project": id }))
        .await
        .value;
    assert_eq!(now["version"], 1);
    a.stop().await;
}

/// The program by hand, without any SDK at this end: one JSON message a line and nothing else.
#[test]
fn only_the_protocol_is_written_to_standard_output() {
    let dir = Dir::new();
    let mut c = Command::new(env!("CARGO_BIN_EXE_cad3d-mcp"))
        .arg("--data-dir")
        .arg(dir.0.join("data"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("it starts");
    let mut input = c.stdin.take().expect("piped");
    for m in [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "by hand", "version": "0" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "workbench_status", "arguments": {} } }),
    ] {
        writeln!(input, "{m}").expect("it reads");
    }
    let mut out = c.stdout.take().expect("piped");
    let mut text = String::new();
    let mut part = [0; 4096];
    while text.lines().count() < 2 || !text.ends_with('\n') {
        let n = out.read(&mut part).expect("it writes");
        assert!(n > 0, "it ended early: {text}");
        text += std::str::from_utf8(&part[..n]).expect("text");
    }
    // When its client goes, so does it.
    drop(input);
    assert!(c.wait().expect("it ends").success());
    let all: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("a message"))
        .collect();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(all[1]["id"], 2);
    assert!(all[1]["result"]["structuredContent"]["workbench"].is_string());
}
