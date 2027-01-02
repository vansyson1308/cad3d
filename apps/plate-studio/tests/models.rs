//! Declared models over the server's own door: from an empty folder to a package, changed, approved
//! and refused. What each part must hold is worked out here from the text of the task.

mod common;

use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::person::{Person, json_of};
use common::{Dir, FullDisk, Got, Running};
use parametric::package::{Refused, verify};
use plate_studio::kernel::Springrep;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const STAND: &str = include_str!("../../parametric/tests/fixtures/stand-r1.json");
const LEVER: &str = include_str!("../../parametric/tests/fixtures/lever.json");

fn stand() -> Value {
    serde_json::from_str(STAND).expect("JSON")
}

struct Agent<'a>(&'a Running, String);

fn say(s: &Running, path: &str, body: &Value) -> Got {
    s.program("mcp:thử", "1", "POST", path, body)
}

fn text(got: &Got) -> String {
    String::from_utf8_lossy(&got.body).into_owned()
}

impl<'a> Agent<'a> {
    fn new(s: &'a Running, name: &str, model: Value) -> Agent<'a> {
        let got = say(s, "models", &json!({ "name": name, "model": model }));
        assert_eq!(got.status, 201, "{}", text(&got));
        let id = got.json()["id"].as_str().expect("an id").to_string();
        assert!(id.starts_with("a-"));
        Agent(s, id)
    }

    fn post(&self, what: &str, body: Value) -> Got {
        say(self.0, &format!("models/{}/{what}", self.1), &body)
    }

    fn ok(&self, what: &str, body: Value) -> Value {
        let got = self.post(what, body);
        assert!(got.status < 300, "{}", text(&got));
        got.json()
    }

    fn refused(&self, what: &str, body: Value) -> (u16, String) {
        let got = self.post(what, body);
        (got.status, got.code())
    }

    fn open(&self) -> Value {
        let got = self.0.get(&format!("/api/models/{}", self.1));
        assert_eq!(got.status, 200, "{}", text(&got));
        got.json()
    }

    fn propose(&self, version: u64, set: Value) -> Value {
        self.ok("propose", json!({ "version": version, "set": set }))
    }

    fn apply(&self, p: &Value) -> Value {
        let p = &p["proposal"];
        let body = json!({ "proposal": p["id"], "version": p["baseVersion"] });
        self.ok("apply", body)
    }

    /// The present model, saved as a revision after a person has approved it.
    fn save(&self, name: &str) -> Value {
        self.0.approve(&self.1, None);
        let now = self.open();
        let body =
            json!({ "version": now["version"], "name": name, "contentHash": now["contentHash"] });
        self.ok("revisions", body)
    }

    fn export(&self, now: &Value, revision: &str) -> Got {
        let all = now["revisions"].as_array().expect("a list");
        let r = all.iter().find(|r| r["id"] == revision).expect("saved");
        let body = json!({ "revision": revision, "contentHash": r["contentHash"] });
        self.post("export", body)
    }
}

fn near(a: &Value, b: f64, relative: f64) {
    let a = a.as_f64().expect("a number");
    assert!((a - b).abs() <= relative * b.abs(), "{a} is not {b}");
}

/// The three parts and the seven or nine solids, as the task has them.
fn holds(evaluation: &Value, n: u32, d: f64) {
    let part = |id: &str| {
        let all = evaluation["parts"].as_array().expect("a list");
        all.iter()
            .find(|p| p["id"] == id)
            .expect("the part")
            .clone()
    };
    let holes = PI * ((d / 2.0).powi(2) + f64::from(n) * 4.2 * 4.2);
    for (id, quantity, volume) in [
        ("bracket", 1, (14800.0 - 72.0 - holes) * 8.0),
        ("flange", 1, (PI * 38.0 * 38.0 - holes) * 6.0),
        ("sleeve", n, PI * 12.0 * 14.0),
    ] {
        let p = part(id);
        assert_eq!(p["quantity"], quantity, "{id}");
        near(&p["measures"]["volumeMm3"], volume, 1e-9);
    }
    assert_eq!(part("bracket")["measures"]["throughHoles"], n + 1);
    assert_eq!(part("flange")["measures"]["throughHoles"], n + 1);
    assert_eq!(evaluation["assembly"]["solids"], n + 2);
    assert_eq!(evaluation["status"], "ready");
}

#[test]
fn from_an_empty_folder_to_two_packages_that_do_not_touch_each_other() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let start = a.open();
    holds(&start["evaluation"], 5, 20.0);
    assert_eq!(
        (&start["approval"]["state"], &start["designVersion"]),
        (&json!("pending"), &json!(1))
    );

    // Nothing is saved before a person said yes, whoever asks.
    let body = json!({ "version": 1, "name": "Năm lỗ", "contentHash": start["contentHash"] });
    let got = a.post("revisions", body.clone());
    assert_eq!(
        (got.status, got.code().as_str()),
        (403, "approval_required")
    );
    let e = &got.json()["error"];
    assert_eq!(
        e["page"],
        format!("model.html#project={}&approve=draft", a.1)
    );
    let got = s.post(&format!("/api/models/{}/revisions", a.1), &body);
    assert_eq!(
        (got.status, got.code().as_str()),
        (403, "approval_required")
    );

    let saved = a.save("Năm lỗ");
    assert_eq!(
        saved["saved"],
        json!({ "revision": "R1", "already": false })
    );
    let one = a.export(&saved, "R1");
    assert_eq!(one.status, 200, "{}", text(&one));
    let opened = verify(&one.body, &Ctx::new()).expect("it reads back");
    assert_eq!(opened.manifest.revision, "R1");
    assert_eq!(opened.examined.placed().len(), 7);

    // One change of three figures, put forward, looked at, and only then made.
    let q = a.propose(
        a.open()["version"].as_u64().expect("a version"),
        json!({ "parameters.N.value": 7, "parameters.x.value": 4, "parameters.D.value": 24 }),
    );
    holds(&q["evaluation"], 7, 24.0);
    let d = &q["proposal"]["difference"];
    assert_eq!(d["changesInAll"], 3);
    assert_eq!(
        (&d["before"]["occurrences"], &d["after"]["occurrences"]),
        (&json!(7), &json!(9))
    );
    assert_eq!(a.open()["draft"]["model"], start["draft"]["model"]);
    let now = a.apply(&q);
    assert_eq!(
        (&now["approval"]["state"], &now["approval"]["reason"]),
        (&json!("stale"), &json!("edited"))
    );
    let body =
        json!({ "version": now["version"], "name": "Bảy lỗ", "contentHash": now["contentHash"] });
    assert_eq!(a.refused("revisions", body), (409, "stale_approval".into()));
    let saved = a.save("Bảy lỗ");
    assert_eq!(saved["saved"]["revision"], "R2");
    let two = a.export(&saved, "R2");
    assert_eq!(two.status, 200, "{}", text(&two));
    let opened = verify(&two.body, &Ctx::new()).expect("it reads back");
    assert_eq!(opened.examined.placed().len(), 9);

    // The first is still there to the byte, also after the program was opened again.
    let again = a.export(&saved, "R1");
    assert!(again.body == one.body, "R1 changed");
    let id = a.1.clone();
    drop(s);
    let s = Running::plain(&dir);
    let a = Agent(&s, id);
    let now = a.open();
    assert_eq!(now["draft"]["parent"], "R2");
    assert!(a.export(&now, "R1").body == one.body, "R1 changed");
    assert!(a.export(&now, "R2").body == two.body, "R2 changed");
    holds(&now["evaluation"], 7, 24.0);
}

#[test]
fn a_change_of_anything_ends_the_approval_and_so_does_taking_it_back() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    for (path, to) in [
        ("parameters.D.value", json!(21)),
        ("parameters.N.value", json!({ "add": [3, 3] })),
        (
            "occurrences.flange.place",
            json!([{ "translate": [{ "param": "x" }, { "param": "y" }, 8.5] }]),
        ),
        (
            "occurrences.spare",
            json!({ "part": "sleeve", "place": [{ "translate": [60, 0, 20] }] }),
        ),
    ] {
        let now = s.approve(&a.1, None);
        assert_eq!(now["approval"]["state"], "approved");
        let version = now["version"].as_u64().expect("a version");
        let q = a.propose(version, json!({ path: to }));
        let now = a.apply(&q);
        let at = &now["approval"];
        assert_eq!(
            (&at["state"], &at["reason"]),
            (&json!("stale"), &json!("edited")),
            "{path}"
        );
        let back = a.ok("step", json!({ "version": now["version"] }));
        assert_eq!(back["contentHash"], at_hash(&q), "{path}");
        assert_eq!(back["approval"]["state"], "stale", "{path}");
    }
    // A note is no other design.
    let now = s.approve(&a.1, None);
    let q = a.ok(
        "propose",
        json!({ "version": now["version"], "note": "Ghi thêm" }),
    );
    assert_eq!(a.apply(&q)["approval"]["state"], "approved");
}

/// The content a proposal was made from.
fn at_hash(q: &Value) -> Value {
    q["proposal"]["baseContentHash"].clone()
}

#[test]
fn only_the_page_approves_and_only_what_it_showed() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    // A program has no such address, with the key or without the page's headers.
    let sheet = json!({ "revision": null });
    assert_eq!(
        a.refused("approval/sheet", sheet.clone()),
        (404, "notFound".into())
    );
    let bare = s.post(&format!("/api/models/{}/approval/sheet", a.1), &sheet);
    assert_eq!((bare.status, bare.code().as_str()), (403, "notThePage"));

    let person = Person::at(s.port);
    let seen = person.look(&a.1, None);
    assert_eq!(seen["contentHash"], a.open()["contentHash"]);
    // The draft goes on while the person reads: their yes is to what they saw, and that is gone.
    let q = a.propose(1, json!({ "parameters.D.value": 22 }));
    a.apply(&q);
    let said = person.press(&seen);
    assert_eq!(
        (said.status, &json_of(&said)["error"]["code"]),
        (409, &json!("conflict"))
    );
    // A ticket is good once.
    let said = person.press(&seen);
    assert_eq!(
        (said.status, &json_of(&said)["error"]["code"]),
        (409, &json!("ticketSpent"))
    );
    let seen = person.look(&a.1, None);
    assert_eq!(person.press(&seen).status, 200);
    assert_eq!(a.open()["approval"]["state"], "approved");
    // The ticket of one project is none of another.
    let b = Agent::new(&s, "Tay đòn", serde_json::from_str(LEVER).expect("JSON"));
    let mut other = person.look(&a.1, None);
    other["project"] = json!(b.1);
    assert_eq!(person.press(&other).status, 409);
    assert_eq!(b.open()["approval"]["state"], "pending");
}

#[test]
fn an_approval_is_of_its_folder_and_its_project_and_is_not_written_by_hand() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let saved = a.save("Năm lỗ");
    let id = a.1.clone();
    drop(s);

    let file = |d: &Dir| d.0.join("models").join(format!("{id}.json"));
    let was: Value = serde_json::from_slice(&std::fs::read(file(&dir)).expect("the file")).unwrap();
    // The same record under another content.
    let mut other = was.clone();
    other["model"]["parameters"]["D"]["value"] = json!(23);
    let hash = parametric::model::Model::read(&other["model"])
        .expect("a model")
        .content_hash();
    other["approval"]["contentHash"] = json!(hash);
    std::fs::write(file(&dir), other.to_string()).expect("written");
    let s = Running::plain(&dir);
    let now = Agent(&s, id.clone()).open();
    assert_eq!(
        (&now["approval"]["state"], &now["approval"]["reason"]),
        (&json!("stale"), &json!("altered"))
    );
    drop(s);

    // A revision that was changed by hand is not opened at all.
    let mut other = was.clone();
    other["revisions"][0]["model"]["parameters"]["D"]["value"] = json!(23);
    std::fs::write(file(&dir), other.to_string()).expect("written");
    let s = Running::plain(&dir);
    let got = s.get(&format!("/api/models/{id}"));
    assert_eq!((got.status, got.code().as_str()), (422, "damaged"));
    drop(s);

    // The whole folder's file in another folder: what was approved there is not approved here.
    let there = Dir::new();
    std::fs::create_dir(there.0.join("models")).expect("made");
    std::fs::write(file(&there), was.to_string()).expect("written");
    let s = Running::plain(&there);
    let a = Agent(&s, id);
    let got = a.export(&saved, "R1");
    assert_eq!((got.status, got.code().as_str()), (409, "stale_approval"));
    assert_eq!(got.json()["error"]["reason"], "movedStore");
    // It can be approved here too, and then handed over.
    s.approve(&a.1, Some("R1"));
    assert_eq!(a.export(&saved, "R1").status, 200);
}

#[test]
fn parts_that_share_room_are_shown_and_neither_approved_nor_saved_nor_exported() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let q = a.propose(
        1,
        json!({
            "occurrences.sleeve.pattern.skip": [5],
            "occurrences.moved": {
                "part": "sleeve",
                "place": [{ "translate": [
                    { "add": [{ "param": "x" }, { "mm": 1 }, { "mul": [{ "param": "ring" }, { "cos": [{ "add": [{ "param": "first" }, { "mul": [4, { "param": "pitch" }] }] }] }] }] },
                    { "add": [{ "param": "y" }, { "mul": [{ "param": "ring" }, { "sin": [{ "add": [{ "param": "first" }, { "mul": [4, { "param": "pitch" }] }] }] }] }] },
                    0
                ] }]
            }
        }),
    );
    let e = &q["evaluation"];
    assert_eq!(
        (&e["status"], &e["pairs"]["interfering"]),
        (&json!("interference"), &json!(2))
    );
    let first = &e["problems"][0];
    assert_eq!(
        (
            &first["code"],
            &first["object"]["kind"],
            &first["object"]["id"]
        ),
        (
            &json!("interference"),
            &json!("occurrence"),
            &json!("moved")
        )
    );
    let now = a.apply(&q);
    let body =
        json!({ "version": now["version"], "name": "Lỗi", "contentHash": now["contentHash"] });
    let got = a.post("revisions", body);
    assert_eq!((got.status, got.code().as_str()), (422, "blocked"));
    assert_eq!(got.json()["error"]["problems"][0]["code"], "interference");
    let got = a.post(
        "export",
        json!({ "revision": "draft", "contentHash": now["contentHash"] }),
    );
    assert_eq!((got.status, got.code().as_str()), (422, "blocked"));
    let person = Person::at(s.port);
    let sheet = person.look(&a.1, None);
    assert_eq!(sheet["ticket"], Value::Null, "nothing to approve");
}

#[test]
fn an_older_proposal_is_refused_and_one_is_made_once() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let first = a.propose(1, json!({ "parameters.N.value": 7 }));
    let second = a.propose(1, json!({ "parameters.N.value": 6 }));
    let now = a.apply(&first);
    assert_eq!(now["version"], 2);
    // The same word again does nothing more.
    let again = a.apply(&first);
    assert_eq!(
        (&again["version"], &again["applied"]["already"]),
        (&json!(2), &json!(true))
    );
    // The other was made from what is no longer there.
    let body = json!({ "proposal": second["proposal"]["id"], "version": 1 });
    let got = a.post("apply", body);
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    assert_eq!(got.json()["error"]["current"], 2);
    let look = a.ok("evaluate", json!({ "proposal": second["proposal"]["id"] }));
    assert_eq!(look["madeFromVersion"], 1);
    let body = json!({ "version": 1, "set": { "parameters.N.value": 8 } });
    assert_eq!(a.refused("propose", body), (409, "conflict".into()));
    // And after a restart the first is still known as done.
    let id = a.1.clone();
    drop(s);
    let s = Running::plain(&dir);
    let a = Agent(&s, id);
    assert_eq!(a.apply(&first)["applied"]["already"], json!(true));
    assert_eq!(a.open()["version"], 2);
}

#[test]
fn what_does_not_add_up_is_refused_whole_with_each_place_named() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let was = a.open();
    let of = |set: Value| {
        let got = a.post("propose", json!({ "version": 1, "set": set }));
        assert_eq!(
            (got.status, got.code().as_str()),
            (422, "invalid_model"),
            "{}",
            text(&got)
        );
        let v = got.json();
        let all = v["error"]["problems"].as_array().expect("a list").clone();
        for p in &all {
            for field in ["code", "path", "reason", "remedy"] {
                assert!(p[field].as_str().is_some_and(|t| !t.is_empty()), "{p}");
            }
        }
        let first = &all[0];
        let told = |v: &Value| v.as_str().unwrap_or_default().to_string();
        (
            told(&first["code"]),
            told(&first["object"]["kind"]),
            told(&first["object"]["id"]),
        )
    };
    let is = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    let open = json!({ "loops": { "o": { "path": { "start": [0, 0], "segments": [{ "line": [9, 0] }, { "line": [9, 9] }] } } } });
    assert_eq!(
        of(json!({ "parts.bracket.profiles.outline": open })),
        is("profile_open", "profile", "outline")
    );
    assert_eq!(
        of(
            json!({ "parameters.x.value": { "param": "y" }, "parameters.y.value": { "param": "x" } })
        ),
        is("reference_cycle", "parameter", "x")
    );
    assert_eq!(
        of(json!({ "parameters.N.value": 5.5 })),
        is("count_not_whole", "parameter", "N")
    );
    // A good change beside a bad one is not made either.
    assert_eq!(
        of(json!({ "parameters.D.value": 22, "parts.sleeve.body": "none" })),
        is("reference_missing", "part", "sleeve")
    );
    assert_eq!(a.open(), was);
    let got = say(
        &s,
        "models",
        &json!({ "name": "Khác", "model": { "schema": "v0" } }),
    );
    assert_eq!((got.status, got.code().as_str()), (422, "invalid_model"));
}

#[test]
fn what_the_user_locks_a_program_changes_only_on_their_word() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let locks = json!({ "version": 1, "locks": ["parameters.D", "parts.sleeve"] });
    let path = format!("models/{}/locks", a.1);
    assert_eq!(s.program("mcp:thử", "1", "PUT", &path, &locks).status, 404);
    let got = s.send("PUT", &format!("/api/{path}"), &locks);
    assert_eq!(got.status, 200, "{}", text(&got));
    let strange = json!({ "version": 2, "locks": ["parameters.none"] });
    assert_eq!(s.send("PUT", &format!("/api/{path}"), &strange).status, 422);

    let set = json!({ "parameters.D.value": 24, "parameters.N.value": 7 });
    let got = a.post("propose", json!({ "version": 2, "set": set }));
    assert_eq!((got.status, got.code().as_str()), (423, "locked"));
    assert_eq!(got.json()["error"]["locked"], json!(["parameters.D"]));
    a.propose(2, json!({ "parameters.N.value": 7 }));
    let body = json!({ "version": 2, "set": set, "unlock": ["parameters.D"] });
    let q = a.ok("propose", body);
    assert_eq!(q["proposal"]["opened"], json!(["parameters.D"]));
    a.apply(&q);
    // Taking back what is locked is the user's as well.
    assert_eq!(
        a.refused("step", json!({ "version": 3 })),
        (423, "stepLocked".into())
    );
    let got = s.post(
        &format!("/api/models/{}/step", a.1),
        &json!({ "version": 3 }),
    );
    assert_eq!(got.status, 200);
}

/// Nothing bars it, and still nobody means a hole that is not there: the proposal says so in words.
#[test]
fn a_cut_that_meets_nothing_is_among_the_warnings_of_the_proposal() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let fair = a.propose(1, json!({ "parameters.N.value": 7 }));
    assert_eq!(fair["proposal"]["warnings"], json!([]));

    let q = a.propose(1, json!({ "parameters.ring.value": 200 }));
    assert_eq!(q["evaluation"]["status"], "ready");
    let said: Vec<&str> = q["proposal"]["warnings"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for part in ["bracket", "flange"] {
        let of = format!("parts.{part}.features.holed.tools.");
        let one = said.iter().find(|w| w.starts_with(&of)).expect("told");
        assert!(
            one.contains("bolt_ring") && one.contains("không cắt gì"),
            "{one}"
        );
        // Only the middle hole is left in it.
        let all = q["evaluation"]["parts"].as_array().expect("a list");
        let p = all.iter().find(|p| p["id"] == part).expect("the part");
        assert_eq!(p["measures"]["throughHoles"], 1);
    }
}

#[test]
fn it_is_looked_at_measured_and_compared_without_a_write() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Tay đòn", serde_json::from_str(LEVER).expect("JSON"));
    let file = dir.0.join("models").join(format!("{}.json", a.1));
    let was = std::fs::read(&file).expect("the file");
    let now = a.open();
    let ids: Vec<&str> = now["evaluation"]["occurrences"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|o| o["id"].as_str())
        .collect();
    let v = a.ok("evaluate", json!({ "measure": [[ids[0], ids[1]]] }));
    let m = &v["measured"][0];
    assert_eq!((&m["a"], &m["b"]), (&json!(ids[0]), &json!(ids[1])));
    assert!(
        ["touching", "apart"].contains(&m["contact"].as_str().expect("how they meet")),
        "{m}"
    );
    let body = json!({ "measure": [["nothing", ids[0]]] });
    assert_eq!(a.refused("evaluate", body), (422, "no_such_placed".into()));

    let look = json!({ "views": ["iso", "front"], "cut": { "axis": "y", "at": 0 } });
    let v = a.ok(
        "preview",
        json!({ "look": look, "width": 640, "height": 480 }),
    );
    assert_eq!(v["pictures"].as_array().map(Vec::len), Some(2));
    assert_eq!(v["notDrawn"], json!([]));
    let v = a.ok("look", json!({}));
    let parts = v["meshes"]["parts"].as_array().expect("a list");
    assert_eq!(
        parts.len(),
        now["evaluation"]["parts"].as_array().expect("a list").len()
    );
    assert_eq!(
        std::fs::read(&file).expect("the file"),
        was,
        "it wrote something"
    );
}

#[test]
fn a_part_that_cannot_be_made_is_named_and_nothing_stands_in_for_it() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    // The ring is cut from itself: nothing is left.
    let q = a.propose(1, json!({ "parts.flange.features.holed.tools": ["ring"] }));
    let e = &q["evaluation"];
    assert_eq!(e["status"], "failed", "{}", e["problems"]);
    let first = &e["problems"][0];
    assert_eq!(
        (&first["object"]["kind"], &first["severity"]),
        (&json!("feature"), &json!("error"))
    );
    let id = &q["proposal"]["id"];
    let look = json!({ "views": ["top"] });
    let v = a.ok(
        "preview",
        json!({ "proposal": id, "look": look, "width": 640, "height": 480 }),
    );
    let gone = v["notDrawn"].as_array().expect("a list");
    assert!(!gone.is_empty());
    let v = a.ok("look", json!({ "proposal": id }));
    let there = v["meshes"]["parts"].as_array().expect("a list");
    for g in gone {
        assert!(there.iter().all(|p| p["part"] != *g), "{g} is drawn");
    }
}

#[test]
fn a_file_opens_again_as_another_project_that_nobody_approved() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let saved = a.save("Năm lỗ");
    let path = format!("/api/models/{}/file", a.1);
    let got = s.get(&path);
    assert_eq!(got.status, 200);
    let of_a_program = s.program(
        "mcp:thử",
        "1",
        "GET",
        &format!("models/{}/file", a.1),
        &Value::Null,
    );
    assert_eq!(of_a_program.status, 404);
    let file = got.json();
    let new = s.post("/api/models/import", &file);
    assert_eq!(new.status, 201, "{}", text(&new));
    let new = new.json();
    assert_ne!(new["id"], a.1.as_str());
    assert_eq!(new["contentHash"], saved["contentHash"]);
    assert_eq!(new["approval"]["state"], "pending");
    assert_eq!(new["revisions"][0]["approval"]["state"], "legacy");
    let b = Agent(&s, new["id"].as_str().expect("an id").into());
    assert_eq!(b.export(&new, "R1").code(), "approval_required");
    // One that was changed on the way is refused, and so is another page's file.
    let mut bad = file.clone();
    bad["revisions"][0]["contentHash"] = json!("0".repeat(64));
    assert_eq!(s.post("/api/models/import", &bad).status, 422);
    assert_eq!(s.post("/api/digits/import", &file).status, 422);
}

#[test]
fn a_full_disk_leaves_what_was_there_and_the_same_call_works_later() {
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let disk = Box::new(FullDisk(Arc::clone(&full)));
    let s = Running::start(&dir, Arc::new(Springrep), disk);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let q = a.propose(1, json!({ "parameters.N.value": 7 }));
    let body = json!({ "proposal": q["proposal"]["id"], "version": 1 });
    full.store(true, Ordering::SeqCst);
    assert_eq!(a.refused("apply", body.clone()), (507, "diskFull".into()));
    assert_eq!(a.open()["version"], 1);
    full.store(false, Ordering::SeqCst);
    assert_eq!(a.ok("apply", body)["version"], 2);
}

#[test]
fn a_package_with_one_byte_changed_is_told_by_its_code() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s, "Giá đỡ thử", stand());
    let saved = a.save("Năm lỗ");
    let mut bytes = a.export(&saved, "R1").body;
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    match verify(&bytes, &Ctx::new()) {
        Err(Refused::Faults(all)) => assert_eq!(all[0].code, "archive_unreadable"),
        other => panic!("{:?}", other.map(|_| "it was taken")),
    }
}
