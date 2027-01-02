//! Plates through the protocol: the real program at the other end of the official client.

mod common;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Agent, Dir, json_of, page, seen};
use parametric::model::SCHEMA;

use plate_studio::http::Door;
use plate_studio::key::Key;
use plate_studio::package::verify;
use plate_studio::place::{Host, Own, Shut, url};
use plate_studio::server::{API, PROGRAM};
use plate_studio::store::{RealDisk, Store, place};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

/// Opens the workbench of `dir` in this process, at this port and no other.
fn workbench(dir: &Dir, port: u16) -> Result<Host, Shut> {
    let port = Some(port);
    Host::open(
        &dir.data(),
        Own {
            port,
            ..Own::default()
        },
    )
}

const READERS: [&str; 13] = [
    "cad_capabilities",
    "cad_list_projects",
    "cad_open",
    "cad_evaluate",
    "cad_propose",
    "cad_preview",
    "cad_compare",
    "cad_motion_solve",
    "cad_motion_scan",
    "cad_path_check",
    "cad_search",
    "cad_light_frame",
    "cad_digit_frame",
];
const WRITERS: [&str; 12] = [
    "cad_create_plate",
    "cad_create_model",
    "cad_create_lightdock",
    "cad_import_light_trace",
    "cad_create_digit",
    "cad_import_segment_trace",
    "cad_apply",
    "cad_undo",
    "cad_save_revision",
    "cad_export_verified",
    "cad_motion_export",
    "cad_path_synthesize",
];

async fn proposed(a: &Agent, project: &Value, version: &Value, set: Value, unlock: Value) -> Value {
    let args = json!({ "project": project, "version": version, "set": set, "unlock": unlock });
    a.call("cad_propose", args).await.value
}

async fn applied(a: &Agent, p: &Value) -> Value {
    let args =
        json!({ "project": p["project"], "proposal": p["proposal"], "version": p["baseVersion"] });
    a.call("cad_apply", args).await.value
}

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
    assert_eq!(names, READERS.into_iter().chain(WRITERS).collect());
    for t in &tools {
        let about = t.description.as_deref().unwrap_or_default();
        assert!(about.len() > 40, "{}: {about}", t.name);
        assert_eq!(t.input_schema["type"], "object", "{}", t.name);
        // A misspelt argument is an error, not something quietly passed over.
        assert_eq!(t.input_schema["additionalProperties"], false, "{}", t.name);
        let h = t.annotations.as_ref().expect("annotations");
        assert_eq!(h.open_world_hint, Some(false), "{}", t.name);
        let writes = WRITERS.contains(&t.name.as_ref());
        assert_eq!(h.read_only_hint, Some(!writes), "{}", t.name);
        assert_eq!(
            t.output_schema.is_some(),
            !["cad_preview", "cad_light_frame", "cad_digit_frame"].contains(&t.name.as_ref()),
            "{}",
            t.name
        );
    }
    let can = a.call("cad_capabilities", Value::Null).await.value;
    let listed = can["tools"].as_array().expect("tools");
    let told: BTreeSet<&str> = listed.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(told, names);
    assert_eq!(can["workbench"]["open"], true);
    // The key that lets it in is for nobody else to see.
    let key = Key::left(&dir.data()).expect("a key");
    assert!(!can.to_string().contains(&key));
    a.stop().await;
    assert!(Key::left(&dir.data()).is_none(), "the key outlives the run");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_only_reads_opens_nothing_and_changes_nothing() {
    let dir = Dir::new();
    let a = Agent::with(&dir, "reader", &["--read-only"]).await;
    let can = a.call("cad_capabilities", Value::Null).await.value;
    assert_eq!(
        (&can["readOnly"], &can["workbench"]["open"]),
        (&json!(true), &json!(false))
    );
    let e = a.refused("cad_list_projects", Value::Null).await;
    assert_eq!(e["code"], "notRunning");
    let start = e["startCommand"].as_str().expect("a command");
    assert!(
        start.contains("plate-studio") && start.contains("--data-dir"),
        "{start}"
    );
    assert!(!dir.data().exists(), "it made the folder");

    let host = workbench(&dir, 0).expect("it opens");
    let made = json!({ "kind": "sample" });
    let got = page(host.port(), "POST", "/api/projects", made);
    assert_eq!(got.status, 201);
    let names: BTreeSet<String> = a.tools().await.iter().map(|t| t.name.to_string()).collect();
    assert_eq!(names, READERS.iter().map(|n| n.to_string()).collect());
    let list = a.call("cad_list_projects", Value::Null).await.value;
    let id = list["projects"][0]["project"].clone();
    let q = proposed(
        &a,
        &id,
        &json!(1),
        json!({ "b.rotation": 90 }),
        json!(["b_rotation"]),
    )
    .await;
    for tool in WRITERS {
        assert!(
            a.raw(
                tool,
                json!({ "project": id, "version": 1, "proposal": q["proposal"] })
            )
            .await
            .is_err(),
            "{tool}"
        );
    }
    assert_eq!(
        a.call("cad_open", json!({ "project": id })).await.value["version"],
        1
    );
    a.stop().await;
    // It ends without taking the workbench along.
    assert_eq!(
        page(host.port(), "GET", "/api/meta", Value::Null).status,
        200
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_designs_a_plate_from_nothing_to_a_package() {
    let dir = Dir::new();
    let out = dir.0.join("cho xưởng");
    let a = Agent::with(
        &dir,
        "a-client",
        &["--exports-dir", out.to_str().expect("a path")],
    )
    .await;
    let begin = json!({ "name": "Gá cảm biến", "set": {
        "plate.width": 160, "plate.height": 100, "plate.thickness": 12,
        "a.pitchX": 120, "a.pitchY": 60, "a.diameter": 9,
        "b.pitchX": 60, "b.pitchY": 30, "b.diameter": 7,
        "rules.minHoleGap": 5, "rules.minEdgeGap": 8,
        "rules.source": "Xưởng thử", "rules.sample": false,
    }});
    let p = a.call("cad_create_plate", begin.clone()).await.value;
    let id = p["project"].clone();
    assert_eq!(
        (&p["version"], &p["status"], &p["already"]),
        (&json!(1), &json!("meetsRules"), &json!(false))
    );
    // Said again, as after an answer that was lost.
    let again = a.call("cad_create_plate", begin).await.value;
    assert_eq!((&again["project"], &again["already"]), (&id, &json!(true)));

    // R1, by the name as well as by the id.
    let refused =
        json!({ "project": id, "version": 1, "name": "Bản đầu", "contentHash": p["contentHash"] });
    let e = a.refused("cad_save_revision", refused).await;
    assert_eq!(e["code"], "approval_required");
    let id_text = id.as_str().expect("an id");
    let p = a.approved(id_text, None).await;
    let save = json!({ "project": "Gá cảm biến", "version": p["version"], "name": "Bản đầu", "contentHash": p["contentHash"] });
    let saved = a.call("cad_save_revision", save.clone()).await.value;
    assert_eq!(saved["revision"], "R1");
    let again = a.call("cad_save_revision", save).await.value;
    assert_eq!(
        (&again["revision"], &again["already"]),
        (&json!("R1"), &json!(true))
    );
    assert_eq!(again["version"], saved["version"]);

    // B's holes are moved onto A's: the review says which, and by how much.
    let bad = proposed(
        &a,
        &id,
        &saved["version"],
        json!({ "b.pitchX": 104, "b.pitchY": 60 }),
        json!(["b_pattern"]),
    )
    .await;
    assert_eq!(bad["status"], "noShape");
    let f = &bad["evaluation"]["findings"][0];
    // Centres 8 mm apart, radii 4.5 and 3.5: the rims just touch.
    assert_eq!(f["value"], json!(0.0));
    assert_eq!(f["holes"].as_array().map(Vec::len), Some(2));

    let good = proposed(
        &a,
        &id,
        &saved["version"],
        json!({ "b.pitchX": 66 }),
        json!(["b_pattern"]),
    )
    .await;
    applied(&a, &good).await;
    let now = a.approved(id_text, None).await;
    let saved = a
        .call(
            "cad_save_revision",
            json!({ "project": id, "version": now["version"], "name": "Bước B 66", "contentHash": good["contentHash"] }),
        )
        .await
        .value;
    let log = saved["recentChanges"].as_array().expect("a list");
    // The approvals are the person's, and all the rest is the agent's.
    for e in log {
        let yes = e["what"].as_str().is_some_and(|w| w.starts_with("Duyệt"));
        let by = if yes { "browser" } else { "mcp:a-client" };
        assert_eq!(e["by"], by, "{log:?}");
    }

    // Measured on the solid: 160 × 100 × 12 less eight cylinders.
    let m = a
        .call(
            "cad_evaluate",
            json!({ "project": id, "revision": "R2", "measure": true }),
        )
        .await
        .value["measured"]
        .clone();
    let circle = |d: f64| std::f64::consts::PI * d * d / 4.0;
    let want = 12.0 * (160.0 * 100.0 - 4.0 * circle(9.0) - 4.0 * circle(7.0));
    for part in [&m, &m["stepReadBack"]] {
        let volume = part["volumeMm3"].as_f64().expect("a volume");
        assert!(
            (volume / want - 1.0).abs() < 1e-9,
            "{volume} against {want}"
        );
        assert_eq!(part["throughHoles"], 8);
        let holes = part["holes"].as_array().expect("holes");
        let ne = holes.iter().find(|h| h["id"] == "B.NE").expect("B.NE");
        assert!((ne["x"].as_f64().expect("x") - 33.0).abs() < 1e-6);
    }

    let c = a
        .call(
            "cad_compare",
            json!({ "project": id, "from": "R1", "to": "R2" }),
        )
        .await
        .value;
    let moved = c["changes"]["movedHoles"].as_array().expect("moves");
    assert_eq!(moved.len(), 4);
    assert!(moved.iter().all(|m| m["distance"] == json!(3.0)));

    let args = json!({ "project": id, "revision": "R2", "contentHash": good["contentHash"] });
    let x = a.call("cad_export_verified", args.clone()).await.value;
    let artifact = &x["artifact"];
    let file = std::path::PathBuf::from(artifact["file"].as_str().expect("a path"));
    assert_eq!(file.parent(), Some(out.as_path()));
    let bytes = std::fs::read(&file).expect("the package");
    let opened = verify(&bytes, &Ctx::new()).expect("it holds together");
    assert_eq!(opened.manifest.revision.id, "R2");
    assert_eq!(artifact["bytes"], json!(bytes.len()));
    assert!(
        !x.to_string().contains("ISO-10303"),
        "the STEP text is in the answer"
    );
    let again = a.call("cad_export_verified", args).await.value;
    assert_eq!(
        (&again["artifact"], &again["version"]),
        (artifact, &x["version"])
    );
    assert_eq!(std::fs::read_dir(&out).expect("the folder").count(), 1);
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_sees_the_plate_and_not_a_picture_of_something_else() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = a
        .call("cad_create_plate", json!({ "name": "Xem" }))
        .await
        .value;
    let id = &p["project"];
    let whole = a.call("cad_preview", json!({ "project": id })).await;
    let names: Vec<&Value> = whole.value["pictures"]
        .as_array()
        .expect("two")
        .iter()
        .map(|p| &p["view"])
        .collect();
    assert_eq!(names, ["top", "iso"]);
    assert_eq!(whole.value["contentHash"], p["contentHash"]);
    let (w, h, share) = seen(&whole.pictures[0]);
    assert_eq!((w, h), (1000, 900));
    assert!(share > 0.2, "{share}");
    // A's holes at 30 mm in place of 9, from the top: as much less of the plate is seen, to scale.
    // The names beside the holes and the legend take a little of either picture.
    let q = proposed(
        &a,
        id,
        &json!(1),
        json!({ "a.diameter": 30 }),
        json!(["a_pattern"]),
    )
    .await;
    let bored = a
        .call(
            "cad_preview",
            json!({ "project": id, "proposal": q["proposal"] }),
        )
        .await;
    assert_eq!(bored.value["contentHash"], q["contentHash"]);
    let scale = whole.value["pictures"][0]["pixelsPerMm"]
        .as_f64()
        .expect("a scale");
    let circle = |d: f64| std::f64::consts::PI * d * d / 4.0;
    let want = 4.0 * (circle(30.0) - circle(9.0)) * scale * scale / f64::from(w * h);
    let less = seen(&whole.pictures[0]).2 - seen(&bored.pictures[0]).2;
    assert!((less / want - 1.0).abs() < 0.05, "{less} against {want}");
    assert_ne!(whole.pictures[1], bored.pictures[1]);
    // Straight through two holes of A, the cut face is looked at.
    let cut = a
        .call(
            "cad_preview",
            json!({ "project": id, "section": { "axis": "y", "at": 30 } }),
        )
        .await;
    assert_eq!(
        (cut.pictures.len(), &cut.value["pictures"][0]["view"]),
        (1, &json!("front"))
    );
    // A layout with no sound solid has no picture, and neither has one that is gone.
    let q = proposed(
        &a,
        id,
        &json!(1),
        json!({ "a.pitchX": 400 }),
        json!(["a_pattern"]),
    )
    .await;
    let look = json!({ "project": id, "proposal": q["proposal"] });
    assert_eq!(a.refused("cad_preview", look).await["code"], "noShape");
    let look = json!({ "project": id, "proposal": "q-0000000000000000" });
    assert_eq!(a.refused("cad_preview", look).await["code"], "proposalGone");
    let look = json!({ "project": id, "width": 9000 });
    assert_eq!(a.refused("cad_preview", look).await["code"], "badRequest");
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn neither_an_agent_nor_the_page_writes_over_the_other() {
    let dir = Dir::new();
    let (a, b) = (
        Agent::start(&dir, "one").await,
        Agent::start(&dir, "two").await,
    );
    let p = a
        .call("cad_create_plate", json!({ "name": "Chung" }))
        .await
        .value;
    let id = p["project"].as_str().expect("an id").to_string();
    let port = a.port().await;
    assert_eq!(b.port().await, port, "two workbenches on one folder");
    let path = format!("/api/projects/{id}");
    let write = |version: &Value, draft: &Value, undo: Value| {
        let history = json!({ "undo": undo, "redo": [] });
        let body = json!({ "version": version, "draft": draft, "history": history });
        page(port, "PUT", &format!("{path}/draft"), body)
    };

    // Both agents and the page read version 1. The first agent is the quickest.
    let held = json_of(&page(port, "GET", &path, Value::Null));
    let wide = json!({ "plate.width": 180 });
    let one = proposed(
        &a,
        &p["project"],
        &json!(1),
        wide.clone(),
        json!(["plate_size"]),
    )
    .await;
    let two = proposed(
        &b,
        &p["project"],
        &json!(1),
        json!({ "plate.height": 140 }),
        json!(["plate_size"]),
    )
    .await;
    let done = applied(&a, &one).await;
    let args = json!({ "project": id, "proposal": two["proposal"], "version": 1 });
    let e = b.refused("cad_apply", args.clone()).await;
    assert_eq!(
        (&e["code"], &e["current"], &e["last"]["by"]),
        (&json!("conflict"), &done["version"], &json!("mcp:one"))
    );
    assert!(
        e["recovery"]
            .as_str()
            .is_some_and(|h| h.contains("mcp:one"))
    );
    let mut draft = held["project"]["draft"].clone();
    draft["spec"]["plate"]["height"] = json!(120.0);
    let said = write(&held["version"], &draft, json!([]));
    assert_eq!(said.status, 409);
    assert_eq!(json_of(&said)["error"]["last"]["by"], "mcp:one");

    // The page opens it again and changes it, and now both agents are behind.
    let held = json_of(&page(port, "GET", &path, Value::Null));
    let mut draft = held["project"]["draft"].clone();
    let step = json!({ "label": "Chiều cao phôi", "spec": draft["spec"], "locks": draft["locks"], "parent": null });
    draft["spec"]["plate"]["height"] = json!(120.0);
    let said = write(
        &held["version"],
        &draft,
        json!([held["history"]["undo"][0], step]),
    );
    assert_eq!(said.status, 200);
    for (tool, more) in [
        ("cad_propose", json!({ "set": wide })),
        ("cad_undo", json!({})),
        (
            "cad_save_revision",
            json!({ "name": "x", "contentHash": done["contentHash"] }),
        ),
    ] {
        let mut args = json!({ "project": id, "version": done["version"] });
        args.as_object_mut()
            .expect("an object")
            .extend(more.as_object().expect("an object").clone());
        let e = a.refused(tool, args).await;
        assert_eq!(e["code"], "conflict", "{tool}");
        assert_eq!(
            (&e["last"]["by"], &e["last"]["what"]),
            (&json!("browser"), &json!("Chiều cao phôi"))
        );
    }
    let now = b.call("cad_open", json!({ "project": id })).await.value;
    let plate = &now["draft"]["spec"]["plate"];
    assert_eq!(
        (&plate["width"], &plate["height"]),
        (&json!(180.0), &json!(120.0))
    );

    // Seen again, it can be stepped back: first the page's step, then the agent's own.
    let undo =
        |v: &Value, redo: bool| json!({ "project": id, "version": v["version"], "redo": redo });
    let one = b.call("cad_undo", undo(&now, false)).await.value;
    assert_eq!(one["draft"]["spec"]["plate"]["height"], 100.0);
    let two = b.call("cad_undo", undo(&one, false)).await.value;
    assert_eq!(two["draft"]["spec"]["plate"]["width"], 160.0);
    assert_eq!(
        b.refused("cad_undo", undo(&two, false)).await["code"],
        "refused"
    );
    let on = b.call("cad_undo", undo(&two, true)).await.value;
    assert_eq!(on["draft"]["spec"]["plate"]["width"], 180.0);

    // The one that served the workbench ends, and the other goes on at the same address.
    a.stop().await;
    let still = b.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(still["version"], on["version"]);
    assert_eq!(b.port().await, port);
    // Its proposals are still there, and as late as they were; what was applied is still known.
    let e = b.refused("cad_apply", args).await;
    assert_eq!(
        (&e["code"], &e["current"]),
        (&json!("conflict"), &on["version"])
    );
    let args = json!({ "project": id, "proposal": one_id(&done), "version": 1 });
    let twice = b.call("cad_apply", args).await.value;
    assert_eq!(twice["applied"]["already"], true);
    assert_eq!(twice["version"], on["version"]);
    b.stop().await;
}

fn one_id(done: &Value) -> Value {
    done["applied"]["proposal"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workbench_already_open_is_joined() {
    let dir = Dir::new();
    let host = workbench(&dir, 0).expect("it opens");
    let a = Agent::start(&dir, "a-client").await;
    let at = a.call("cad_capabilities", Value::Null).await.value;
    assert_eq!(at["workbench"]["servedByThisProcess"], false);
    assert_eq!(a.port().await, host.port());
    // Nothing is in a new folder that nobody put there, and what is made there is in both.
    let list = a.call("cad_list_projects", Value::Null).await.value;
    assert_eq!(list["projects"], json!([]));
    let made = json!({ "kind": "sample" });
    let got = page(host.port(), "POST", "/api/projects", made);
    assert_eq!(got.status, 201);
    let list = a.call("cad_list_projects", Value::Null).await.value;
    assert_eq!(list["projects"].as_array().map(Vec::len), Some(1));
    a.stop().await;
    assert_eq!(
        page(host.port(), "GET", "/api/meta", Value::Null).status,
        200
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn another_folder_at_the_address_of_a_workbench_that_is_gone_is_neither_asked_nor_named() {
    for killed in [false, true] {
        let (dir, elsewhere) = (Dir::new(), Dir::new());
        let host = workbench(&dir, 0).expect("it opens");
        let (port, key) = (host.port(), Key::left(&dir.data()).expect("a key"));
        let a = Agent::start(&dir, "a-client").await;
        let made = a.call("cad_create_plate", json!({ "name": "Ở đây" })).await;
        assert_eq!(a.port().await, port);
        drop(host);
        if killed {
            // One that is killed takes nothing back.
            std::fs::write(dir.data().join("app.key"), key).expect("written");
        }
        let other = workbench(&elsewhere, port).expect("the port is free");
        let at = a.call("cad_capabilities", Value::Null).await.value;
        assert_ne!(
            at["workbench"]["url"],
            url(other.port()),
            "killed: {killed}"
        );
        assert_eq!(at["workbench"]["servedByThisProcess"], true);
        let id = &made.value["project"];
        let open = a.call("cad_open", json!({ "project": id })).await.value;
        assert_eq!(open["name"], "Ở đây");
        a.stop().await;
    }
}

/// What a client is told whose workbench gave way to one that says `more` of itself, and what that
/// one was asked.
async fn after_another(more: Value) -> (Value, Vec<String>) {
    let dir = Dir::new();
    let host = workbench(&dir, 0).expect("it opens");
    let port = host.port();
    let a = Agent::start(&dir, "a-client").await;
    assert_eq!(a.port().await, port);
    drop(host);
    // A page or a program still being answered as it closes keeps it a moment longer.
    let until = Instant::now() + Duration::from_secs(10);
    let _store = loop {
        match Store::open(&dir.data(), Box::new(RealDisk)) {
            Ok(s) => break s,
            Err(e) => assert!(Instant::now() < until, "the folder is free: {e:?}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let door = Arc::new(Door::open(port).expect("the port is free"));
    Key::new()
        .expect("a key")
        .leave(&dir.data())
        .expect("written");
    let mut meta = json!({ "program": PROGRAM, "place": place(&dir.data()), "schemaVersion": 1 });
    for (k, v) in more.as_object().expect("an object") {
        meta[k] = v.clone();
    }
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (own_door, heard) = (Arc::clone(&door), Arc::clone(&asked));
    let other = std::thread::spawn(move || {
        own_door.each(move |mut line| {
            let Ok(head) = line.head() else { return };
            heard.lock().expect("whole").push(head.path);
            line.answer(200, &[], meta.to_string().as_bytes(), true);
        });
    });
    let e = a.refused("cad_list_projects", Value::Null).await;
    a.stop().await;
    door.shut();
    other.join().expect("it ends");
    let asked = asked.lock().expect("whole").clone();
    (e, asked)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_of_another_version_that_opens_the_folder_later_is_not_asked() {
    // One of another line of requests, and one of round 7, which knows no declared models.
    for other in [
        json!({ "api": API - 1, "parametric": SCHEMA }),
        json!({ "api": API }),
    ] {
        let (e, asked) = after_another(other).await;
        assert_eq!(e["code"], "shut", "{e}");
        assert_eq!(asked, ["/api/meta"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_makes_no_sense_is_refused_and_the_server_goes_on() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "a-client").await;
    let p = a
        .call("cad_create_plate", json!({ "name": "Thử" }))
        .await
        .value;
    let id = &p["project"];
    for (tool, args) in [
        ("cad_propose", json!({ "project": id })),
        (
            "cad_propose",
            json!({ "project": id, "version": 1, "sett": {} }),
        ),
        (
            "cad_propose",
            json!({ "project": id, "version": "1", "set": {} }),
        ),
        (
            "cad_propose",
            json!({ "project": id, "version": 1, "unlock": ["all"] }),
        ),
        ("cad_open", json!({})),
        (
            "cad_preview",
            json!({ "project": id, "views": ["sideways"] }),
        ),
        // There is no way to say where a file goes.
        (
            "cad_export_verified",
            json!({ "project": id, "revision": "R1", "contentHash": "", "file": "/tmp/x" }),
        ),
        ("shell", json!({ "command": "true" })),
    ] {
        let bad = match a.raw(tool, args.clone()).await {
            Err(_) => true,
            Ok(r) => r.is_error == Some(true),
        };
        assert!(bad, "{tool} {args}");
    }
    for project in ["../../secret", "p-000000000000"] {
        let e = a.refused("cad_open", json!({ "project": project })).await;
        assert_eq!(e["code"], "notFound", "{project}");
    }
    let e = a
        .refused(
            "cad_propose",
            json!({ "project": id, "version": 1, "set": { "b.pitch": 1 } }),
        )
        .await;
    assert!(
        e["message"]
            .as_str()
            .is_some_and(|m| m.contains("b.pitchX")),
        "{e}"
    );
    let now = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(now["version"], 1);
    a.stop().await;
}
