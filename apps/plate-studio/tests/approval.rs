//! Where the figures of a plate came from, who said yes to them, and that nothing is saved as a
//! revision or packed without that yes, whichever way it is asked for.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::person::{Person, json_of};
use common::{Dir, FullDisk, Got, Running};
use plate_studio::kernel::Springrep;
use plate_studio::origins::FIGURES;
use plate_studio::store::{RealDisk, Store};
use serde_json::{Map, Value, json};

/// Thirteen figures of a drawing. Four of them are what the program would have put there itself:
/// the centre of A, 0 and 0, and two pitches of 60.
fn drawing() -> Map<String, Value> {
    let all = [
        140.0, 90.0, 6.0, 100.0, 60.0, 6.0, 0.0, 0.0, 60.0, 36.0, 4.0, 5.0, 3.0,
    ];
    FIGURES
        .into_iter()
        .zip(all)
        .map(|(path, v)| (path.to_string(), json!(v)))
        .collect()
}

fn without(path: &str) -> Map<String, Value> {
    let mut all = drawing();
    all.remove(path).expect("one of the figures");
    all
}

/// Asks as the program `who` does.
fn tool(s: &Running, who: &str, path: &str, body: &Value) -> Got {
    s.program(&format!("mcp:{who}"), "1", "POST", path, body)
}

fn good(got: &Got) -> Value {
    let said = String::from_utf8_lossy(&got.body);
    assert!(got.status < 300, "{}: {said}", got.status);
    got.json()
}

/// The package an export hands over.
fn packed(got: Got) -> Vec<u8> {
    let said = String::from_utf8_lossy(&got.body);
    assert_eq!(got.status, 200, "{said}");
    assert_eq!(got.header("Content-Type"), Some("application/zip"));
    got.body
}

fn create(s: &Running, name: &str, set: &Map<String, Value>) -> Value {
    good(&tool(
        s,
        "a",
        "projects",
        &json!({ "name": name, "set": set }),
    ))
}

fn open(s: &Running, id: &str) -> Value {
    s.get(&format!("/api/projects/{id}")).json()
}

fn id_of(p: &Value) -> &str {
    p["id"].as_str().expect("an id")
}

/// What `cad_save_revision` sends of the project as it is now.
fn save(s: &Running, id: &str, name: &str) -> Got {
    let now = open(s, id);
    let body = json!({ "version": now["version"], "contentHash": now["approval"]["contentHash"], "name": name });
    tool(s, "a", &format!("projects/{id}/revisions"), &body)
}

fn export(s: &Running, id: &str, revision: &str) -> Got {
    let now = open(s, id);
    let states = now["revisionStates"].as_array().expect("states");
    let one = states
        .iter()
        .find(|r| r["id"] == revision)
        .expect("it is there");
    let body = json!({ "revision": revision, "contentHash": one["approval"]["contentHash"] });
    tool(s, "a", &format!("projects/{id}/export"), &body)
}

/// Puts forward and applies `set`.
fn change(s: &Running, id: &str, set: &Value) -> Value {
    let version = open(s, id)["version"].clone();
    let all = json!([
        "a_pattern",
        "b_pattern",
        "b_rotation",
        "thickness",
        "plate_size",
        "rules"
    ]);
    let ask = json!({ "version": version, "set": set, "unlock": all });
    let p = good(&tool(s, "a", &format!("projects/{id}/propose"), &ask))["proposal"].clone();
    let yes = json!({ "proposal": p["id"], "version": version });
    good(&tool(s, "a", &format!("projects/{id}/apply"), &yes))
}

/// The files of a folder with what is in them, but for what is new in every run.
fn files(dir: &Dir) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for part in ["projects", "exports"] {
        let Ok(all) = std::fs::read_dir(dir.0.join(part)) else {
            continue;
        };
        for e in all {
            let path = e.expect("an entry").path();
            out.push((
                path.display().to_string(),
                std::fs::read(&path).expect("a file"),
            ));
        }
    }
    out.sort();
    out
}

/// That `got` is refused with `status` and `code`, and tells where a person can go.
fn barred(got: &Got, status: u16, code: &str) -> Value {
    assert_eq!((got.status, got.code()), (status, code.into()));
    let e = got.json()["error"].clone();
    let page = e["page"].as_str().expect("the page to go to");
    assert!(page.starts_with("approve.html#project="), "{page}");
    e
}

// Where the figures came from.

#[test]
fn a_figure_given_at_the_starting_value_is_told_from_one_left_out() {
    let dir = Dir::new();
    let (id, one_out);
    {
        let s = Running::plain(&dir);
        let p = create(&s, "Đủ 13 số", &drawing());
        for path in FIGURES {
            assert_eq!(p["fieldOrigins"][path], "provided", "{path}");
        }
        assert_eq!(p["approval"]["toConfirm"], json!([]));
        id = id_of(&p).to_string();
        // Left out one at a time, each is the one that is told of, at whatever value it has.
        for path in FIGURES {
            let p = create(&s, &format!("Thiếu {path}"), &without(path));
            let origins = p["fieldOrigins"].as_object().expect("a map");
            let not_given: Vec<&String> = origins
                .iter()
                .filter(|o| o.1 != "provided")
                .map(|o| o.0)
                .collect();
            assert_eq!(not_given, [path]);
            assert_eq!(p["fieldOrigins"][path], "defaulted");
            assert_eq!(p["approval"]["toConfirm"], json!([path]));
        }
        // The same plate in the end: 0 left out, and 0 given.
        let p = create(&s, "Thiếu tâm", &without("a.centerX"));
        assert_eq!(p["figures"], open(&s, &id)["figures"]);
        assert_eq!(
            p["approval"]["contentHash"],
            open(&s, &id)["approval"]["contentHash"]
        );
        one_out = id_of(&p).to_string();
        // Null is no figure and no way to leave one out: nothing is made of it.
        let mut none = drawing();
        none.insert("a.centerX".into(), Value::Null);
        let before = files(&dir);
        let got = tool(&s, "a", "projects", &json!({ "name": "Rỗng", "set": none }));
        assert_eq!(got.status, 422, "{}", got.json());
        assert_eq!(files(&dir), before);
    }
    // Another run of the program and another client read the same.
    let s = Running::plain(&dir);
    let read = |who: &str, id: &str| {
        good(&s.program(who, "1", "GET", &format!("projects/{id}"), &Value::Null))
    };
    for (id, says) in [(&id, "provided"), (&one_out, "defaulted")] {
        let (a, b) = (read("mcp:một", id), read("mcp:hai", id));
        assert_eq!(a["fieldOrigins"], b["fieldOrigins"]);
        assert_eq!(a["fieldOrigins"]["a.centerX"], says);
        assert_eq!(a["fieldOrigins"], open(&s, id)["fieldOrigins"]);
    }
}

#[test]
fn a_change_is_told_and_a_step_back_takes_it_back() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Sửa rồi hoàn tác", &without("a.pitchY"));
    let id = id_of(&p);
    let origin = |p: &Value, path: &str| {
        p["fieldOrigins"][path]
            .as_str()
            .map(String::from)
            .expect("told")
    };
    // Naming the figure left out at the value it has is to give it. The plate is as it was, so
    // there is no step to take back.
    let p = change(&s, id, &json!({ "a.pitchY": 60 }));
    assert_eq!(origin(&p, "a.pitchY"), "edited");
    assert_eq!(p["approval"]["toConfirm"], json!([]));
    assert_eq!(p["history"]["undo"], json!([]));
    // To name it once more says nothing new.
    let ask = json!({ "version": p["version"], "set": { "a.pitchY": 60 } });
    let got = tool(&s, "a", &format!("projects/{id}/propose"), &ask);
    assert_eq!((got.status, got.code()), (422, "noChange".into()));

    // The page's own step back: it sends the draft and the steps as they are then.
    let back = |p: &Value, from: &str, to: &str| {
        let mut h = p["history"].clone();
        let step = h[from]
            .as_array_mut()
            .expect("steps")
            .pop()
            .expect("a step");
        let mut draft = p["project"]["draft"].clone();
        let here = json!({ "label": step["label"], "spec": draft["spec"], "locks": draft["locks"], "parent": draft["parent"] });
        h[to].as_array_mut().expect("steps").push(here);
        (draft["spec"], draft["locks"], draft["parent"]) = (
            step["spec"].clone(),
            step["locks"].clone(),
            step["parent"].clone(),
        );
        let body = json!({ "version": p["version"], "draft": draft, "history": h });
        good(&s.send("PUT", &format!("/api/projects/{id}/draft"), &body));
        open(&s, id)
    };
    let p = change(&s, id, &json!({ "plate.thickness": 8 }));
    assert_eq!(origin(&p, "plate.thickness"), "edited");
    let p = back(&p, "undo", "redo");
    assert_eq!(origin(&p, "plate.thickness"), "provided");
    assert_eq!(origin(&p, "a.pitchY"), "edited", "given before that step");
    let p = back(&p, "redo", "undo");
    assert_eq!(origin(&p, "plate.thickness"), "edited");
    // The same step by the programs' own way.
    let ask = json!({ "version": p["version"], "forward": false });
    let p = good(&tool(&s, "a", &format!("projects/{id}/step"), &ask));
    assert_eq!(origin(&p, "plate.thickness"), "provided");
}

/// A step that was undone keeps a figure given since, where it has the same value.
#[test]
fn a_figure_given_after_a_step_back_is_given_in_the_step_ahead() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Lùi rồi nói", &without("a.pitchY"));
    let id = id_of(&p);
    change(&s, id, &json!({ "plate.thickness": 8 }));
    change(&s, id, &json!({ "a.pitchY": 62 }));
    let step = |forward: bool| {
        let ask = json!({ "version": open(&s, id)["version"], "forward": forward });
        let p = good(&tool(&s, "a", &format!("projects/{id}/step"), &ask));
        p["fieldOrigins"].clone()
    };
    step(false);
    step(false);
    let p = change(&s, id, &json!({ "a.pitchY": 60, "a.centerX": 0 }));
    assert_eq!(p["fieldOrigins"]["a.pitchY"], "edited");
    let ahead = step(true);
    assert_eq!(
        (&ahead["a.pitchY"], &ahead["plate.thickness"]),
        (&json!("edited"), &json!("edited"))
    );
    assert_eq!(ahead["a.pitchX"], "provided");
    assert_eq!(step(true)["a.centerX"], "edited");
}

#[test]
fn a_project_stored_before_origins_were_says_it_does_not_know() {
    let dir = Dir::new();
    let id = {
        let s = Running::plain(&dir);
        id_of(&s.only_project()).to_string()
    };
    // As round 6 wrote it: the same file without what came with approvals.
    let path = dir.projects().remove(0);
    let mut old: Value =
        serde_json::from_slice(&std::fs::read(&path).expect("a file")).expect("JSON");
    let whole = old.as_object_mut().expect("an object");
    whole.remove("trail").expect("what is new");
    let history = whole["history"].as_object_mut().expect("the steps");
    history.remove("format").expect("what is new");
    for side in ["undo", "redo"] {
        for step in old["history"][side].as_array_mut().expect("steps") {
            step.as_object_mut().expect("a step").remove("origins");
        }
    }
    let kept = serde_json::to_vec(&old).expect("JSON");
    std::fs::write(&path, &kept).expect("written");

    let s = Running::plain(&dir);
    let p = open(&s, &id);
    for path in FIGURES {
        assert_eq!(p["fieldOrigins"][path], "unknown");
        assert_eq!(p["revisionStates"][0]["fieldOrigins"][path], "unknown");
    }
    assert_eq!(p["approval"]["state"], "pending");
    assert_eq!(p["revisionStates"][0]["approval"]["state"], "legacy");
    barred(&export(&s, &id, "R1"), 403, "approval_required");
    assert_eq!(
        std::fs::read(&path).expect("a file"),
        kept,
        "looking at it changes nothing"
    );
    // A person may approve the old revision, and confirms every figure of it to do so.
    let person = Person::at(s.port);
    let sheet = person.look(&id, Some("R1"));
    assert_eq!(
        sheet["approval"]["toConfirm"].as_array().map(Vec::len),
        Some(13)
    );
    assert_eq!(person.press(&sheet).status, 200);
    packed(export(&s, &id, "R1"));
    assert_eq!(
        open(&s, &id)["approval"]["state"],
        "pending",
        "the draft is not approved by it"
    );
}

// Nothing is saved or packed without the yes.

#[test]
fn an_unapproved_draft_is_looked_at_and_never_saved_or_packed() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Chưa duyệt", &drawing());
    let id = id_of(&p);
    let look = json!({ "views": ["top"], "width": 320, "height": 240 });
    good(&tool(&s, "a", &format!("projects/{id}/preview"), &look));
    good(&tool(
        &s,
        "a",
        &format!("projects/{id}/evaluate"),
        &json!({ "build": true }),
    ));

    let before = files(&dir);
    let e = barred(&save(&s, id, "Bản đầu"), 403, "approval_required");
    assert_eq!(
        (&e["state"], &e["reason"], &e["project"], &e["of"]),
        (
            &json!("pending"),
            &json!("never"),
            &json!(id),
            &json!("draft")
        )
    );
    // The way of the page itself.
    let now = open(&s, id);
    let body = json!({ "version": now["version"], "draft": now["project"]["draft"], "history": now["history"], "name": "Bản đầu", "contentHash": now["approval"]["contentHash"] });
    barred(
        &s.post(&format!("/api/projects/{id}/revisions"), &body),
        403,
        "approval_required",
    );
    // The sample's revision was approved by nobody either, whoever asks.
    let list = s.get("/api/projects").json();
    let sample = list["projects"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|q| q["id"] != id)
        .expect("it");
    let sample = id_of(sample);
    let e = barred(&export(&s, sample, "R1"), 403, "approval_required");
    assert_eq!((&e["state"], &e["of"]), (&json!("legacy"), &json!("R1")));
    let r = &open(&s, sample)["project"]["revisions"][0];
    let body = json!({ "version": 1, "revision": "R1", "contentHash": r["contentHash"] });
    barred(
        &s.post(&format!("/api/projects/{sample}/export"), &body),
        403,
        "approval_required",
    );
    assert_eq!(files(&dir), before, "a refusal writes nothing");
}

#[test]
fn the_yes_goes_with_the_revision_and_not_with_the_next_one() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Hai mốc", &drawing());
    let id = id_of(&p);
    let p = s.approve(id, None);
    assert_eq!(p["approval"]["state"], "approved");
    let given = p["approval"]["approvedAt"].clone();
    let p = good(&save(&s, id, "Bản đầu"));
    let r1 = p["revisionStates"][0]["approval"].clone();
    // Saving is a write of its own, and the yes is still to what was looked at.
    assert_eq!(
        (&r1["state"], &r1["approvedAt"]),
        (&json!("approved"), &given)
    );
    assert_eq!(p["approval"]["state"], "approved", "the draft is as it was");
    let zip = packed(export(&s, id, "R1"));

    let p = change(&s, id, &json!({ "plate.thickness": 8 }));
    assert_eq!(
        (&p["approval"]["state"], &p["approval"]["reason"]),
        (&json!("stale"), &json!("edited"))
    );
    assert_eq!(p["revisionStates"][0]["approval"], r1, "R1 keeps its own");
    let e = barred(&save(&s, id, "Dày 8"), 409, "stale_approval");
    assert_eq!(e["contentHash"], p["approval"]["contentHash"]);
    // R1 can still be packed, and it is the same package.
    assert!(packed(export(&s, id, "R1")) == zip, "another package");

    // The figures of R1 again are a new design: whoever put them back may have meant something.
    let p = change(&s, id, &json!({ "plate.thickness": 6 }));
    assert_eq!(p["approval"]["contentHash"], r1["contentHash"]);
    assert_eq!(p["approval"]["state"], "stale");
    change(&s, id, &json!({ "plate.thickness": 8 }));
    s.approve(id, None);
    let p = good(&save(&s, id, "Dày 8"));
    assert_eq!(p["revisionStates"][1]["approval"]["state"], "approved");
    assert_eq!(p["revisionStates"][0]["approval"], r1);
    packed(export(&s, id, "R2"));
}

#[test]
fn a_new_name_or_a_note_is_no_new_design() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Tên cũ", &drawing());
    let id = id_of(&p);
    let p = s.approve(id, None);
    let body = json!({ "version": p["version"], "name": "Tên mới" });
    let p = good(&s.send("PUT", &format!("/api/projects/{id}/name"), &body));
    assert_eq!(
        (&p["project"]["name"], &p["approval"]["state"]),
        (&json!("Tên mới"), &json!("approved"))
    );
    // The rules a plate is examined by are part of what was looked at.
    let p = change(&s, id, &json!({ "rules.minHoleGap": 2 }));
    assert_eq!(p["approval"]["state"], "stale");
}

// The page of approval.

#[test]
fn only_the_page_itself_can_say_yes() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Ai được duyệt", &drawing());
    let id = id_of(&p);
    let person = Person::at(s.port);
    let sheet = person.look(id, None);
    let before = files(&dir);
    let yes = json!({ "ticket": sheet["ticket"], "confirmed": {}, "manual": true });
    let path = format!("/api/projects/{id}/approval");
    let host = format!("Host: 127.0.0.1:{}", s.port);
    let origin = format!("Origin: http://127.0.0.1:{}", s.port);
    let cookie = format!("Cookie: {}", person.cookie());
    let kind = "Content-Type: application/json";
    let key = format!("Authorization: Bearer {}", s.key);
    let send = |head: &[&str]| {
        let got = s.raw(&format!("POST {path}"), head, yes.to_string().as_bytes());
        (got.status, got.code())
    };
    let no = |code: &str| (403, code.to_string());
    // No session, a made-up one, no origin, that of another page or port, a page of another site
    // that a browser lets through, and a program with the key.
    let invented = format!("Cookie: approve-{}={}", s.port, "0".repeat(64));
    assert_eq!(send(&[&host, kind, &origin]), no("notThePage"));
    assert_eq!(send(&[&host, kind, &origin, &invented]), no("notThePage"));
    assert_eq!(send(&[&host, kind, &cookie]), no("notThePage"));
    assert_eq!(send(&[&host, kind, &cookie, &key]), no("notThePage"));
    for other in [
        "Origin: http://evil.example",
        "Origin: http://127.0.0.1:1",
        "Origin: null",
    ] {
        assert_eq!(send(&[&host, kind, &cookie, other]).0, 403, "{other}");
    }
    for site in ["cross-site", "same-site", "none"] {
        let site = format!("Sec-Fetch-Site: {site}");
        assert_eq!(
            send(&[&host, kind, &cookie, &origin, &site]).0,
            403,
            "{site}"
        );
    }
    // A form of another page can send no JSON, and what a form sends is not taken for it.
    let form = "Content-Type: text/plain";
    assert!(send(&[&host, form, &cookie, &origin]).0 >= 400);
    // The programs' own addresses know of no approval at all.
    for what in ["approval", "approval/sheet"] {
        let got = tool(&s, "a", &format!("projects/{id}/{what}"), &yes);
        assert_eq!(got.status, 404, "{what}");
    }
    assert_eq!(files(&dir), before);
    // The page itself, once: a ticket is good for one press.
    assert_eq!(person.press(&sheet).status, 200);
    let again = person.press(&sheet);
    assert_eq!(
        (again.status, &json_of(&again)["error"]["code"]),
        (409, &json!("ticketSpent"))
    );
    // A session is this run's, and its cookie is out of reach of scripts and other sites. Only the
    // page's own question for a sheet gives one, and only to a browser that has none.
    let page = s.raw("GET /approve.html", &[&host], b"");
    assert_eq!((page.status, page.header("Set-Cookie")), (200, None));
    assert!(!String::from_utf8_lossy(&page.body).contains(&s.key[..16]));
    let ask = format!("POST {path}/sheet");
    let sheet = |head: &[&str]| s.raw(&ask, head, b"{}");
    for head in [&[&host, kind][..], &[&host, kind, &cookie]] {
        let got = sheet(head);
        assert_eq!((got.status, got.code()), no("notThePage"));
        assert_eq!(got.header("Set-Cookie"), None);
    }
    let first = sheet(&[&host, kind, &origin]);
    let given = first.header("Set-Cookie").expect("a session");
    assert!(
        given.contains("HttpOnly") && given.contains("SameSite=Strict"),
        "{given}"
    );
    let known = sheet(&[&host, kind, &origin, &cookie]);
    assert_eq!((known.status, known.header("Set-Cookie")), (200, None));
}

/// A person at work is not to be kept from it by who opens pages, on this port or on another.
#[test]
fn the_session_of_a_page_outlives_what_others_open() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Nhiều trang", &drawing());
    let id = id_of(&p);
    let person = Person::at(s.port);
    let sheet = person.look(id, None);
    // The page once more in another tab, and as often as a program likes.
    let host = format!("Host: 127.0.0.1:{}", s.port);
    for way in ["GET", "HEAD"] {
        for _ in 0..70 {
            s.raw(&format!("{way} /approve.html"), &[&host], b"");
        }
    }
    person.look(id, None);
    // A page of another port has set a cookie of the same name, for a longer path: it comes first.
    let two = format!("approve-{}=x; {}", s.port, person.cookie());
    let yes = json!({ "ticket": sheet["ticket"], "confirmed": {}, "manual": true });
    let got = s.raw(
        &format!("POST /api/projects/{id}/approval"),
        &[
            &host,
            "Content-Type: application/json",
            &format!("Origin: http://127.0.0.1:{}", s.port),
            &format!("Cookie: {two}"),
        ],
        yes.to_string().as_bytes(),
    );
    assert_eq!(good(&got)["approval"]["state"], "approved");
}

#[test]
fn a_yes_to_figures_that_changed_meanwhile_counts_for_nothing() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Đổi giữa chừng", &drawing());
    let id = id_of(&p);
    let person = Person::at(s.port);
    let sheet = person.look(id, None);
    assert_eq!(sheet["figures"]["plate.thickness"], 6.0);
    // Another client has its change made after the page was loaded and before the press.
    let p = change(&s, id, &json!({ "plate.thickness": 8 }));
    let said = person.press(&sheet);
    assert_eq!(
        (said.status, &json_of(&said)["error"]["code"]),
        (409, &json!("conflict"))
    );
    let now = open(&s, id);
    assert_eq!(
        (&now["version"], &now["approval"]["state"]),
        (&p["version"], &json!("pending"))
    );
    // There and back again: the figures are those on the page, the design is not.
    let sheet = person.look(id, None);
    change(&s, id, &json!({ "plate.thickness": 7 }));
    change(&s, id, &json!({ "plate.thickness": 8 }));
    assert_eq!(person.press(&sheet).status, 409);
    assert_eq!(person.press(&person.look(id, None)).status, 200);
    // Of two pages that show the same, the second finds the work done.
    change(&s, id, &json!({ "plate.thickness": 9 }));
    let other = Person::at(s.port);
    let (a, b) = (person.look(id, None), other.look(id, None));
    assert_eq!(
        (person.press(&a).status, other.press(&b).status),
        (200, 409)
    );
}

#[test]
fn a_figure_nobody_gave_is_confirmed_by_its_value_or_not_approved() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Thiếu bước Y của A", &without("a.pitchY"));
    let id = id_of(&p);
    let person = Person::at(s.port);
    let press = |confirmed: Value, manual: bool| {
        let sheet = person.look(id, None);
        let said = person.send(
            id,
            "approval",
            &json!({ "ticket": sheet["ticket"], "confirmed": confirmed, "manual": manual }),
        );
        (said.status, json_of(&said))
    };
    let (status, e) = press(json!({ "a.pitchY": 60 }), false);
    assert_eq!((status, &e["error"]["code"]), (422, &json!("noSource")));
    for wrong in [
        json!({}),
        json!({ "a.pitchY": 61 }),
        json!({ "a.pitchX": 100 }),
    ] {
        let (status, e) = press(wrong, true);
        assert_eq!((status, &e["error"]["code"]), (422, &json!("unconfirmed")));
        assert_eq!(e["error"]["toConfirm"], json!(["a.pitchY"]));
    }
    let now = open(&s, id);
    assert_eq!(
        (&now["version"], &now["source"]["kind"]),
        (&json!(1), &json!("none")),
        "a refusal says nothing of the source"
    );
    let (status, p) = press(json!({ "a.pitchY": 60 }), true);
    assert_eq!(status, 200, "{p}");
    assert_eq!(p["source"]["kind"], "manual");
    // Where it came from is not made over: a person confirmed a default.
    assert_eq!(p["fieldOrigins"]["a.pitchY"], "defaulted");
    // The next design asks no second time for the same value, and does for another.
    let p = change(&s, id, &json!({ "plate.thickness": 8 }));
    assert_eq!(p["approval"]["toConfirm"], json!([]));
}

/// A picture of `width` × `height` as far as its head tells.
fn picture(width: u32, height: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(width.to_be_bytes());
    png.extend(height.to_be_bytes());
    png.extend([8, 2, 0, 0, 0, 0, 0, 0, 0]);
    png
}

fn base64(bytes: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bits: Vec<u8> = bytes
        .iter()
        .flat_map(|b| (0..8).rev().map(move |k| b >> k & 1))
        .collect();
    let six = |c: &[u8]| c.iter().fold(0, |n, b| n << 1 | b) << (6 - c.len());
    let mut out: String = bits
        .chunks(6)
        .map(|c| SET[usize::from(six(c))] as char)
        .collect();
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

#[test]
fn another_drawing_asks_for_another_yes() {
    let dir = Dir::new();
    let (id, one, two) = {
        let s = Running::plain(&dir);
        let p = create(&s, "Có bản vẽ", &drawing());
        let id = id_of(&p).to_string();
        let link = |image: &[u8]| {
            let body = json!({ "version": open(&s, &id)["version"], "image": base64(image) });
            s.send("PUT", &format!("/api/projects/{id}/source"), &body)
        };
        let (one, two) = (picture(800, 600), picture(801, 600));
        let p = good(&link(&one));
        assert_eq!(
            (&p["source"]["kind"], &p["source"]["width"]),
            (&json!("drawing"), &json!(800))
        );
        let p = s.approve(&id, None);
        let version = p["version"].clone();
        assert_eq!(p["approval"]["source"], p["source"]);
        good(&save(&s, &id, "Bản đầu"));
        // The very same picture once more is no change, whatever its file is called.
        assert_eq!(good(&link(&one))["approval"]["state"], "approved");
        assert!(version.as_u64() < open(&s, &id)["version"].as_u64());
        let p = good(&link(&two));
        assert_eq!(
            (&p["approval"]["state"], &p["approval"]["reason"]),
            (&json!("stale"), &json!("sourceChanged"))
        );
        let r1 = &p["revisionStates"][0]["approval"];
        assert_eq!(
            (&r1["state"], &r1["source"]["width"]),
            (&json!("approved"), &json!(800))
        );
        // Refused for its version, it leaves no picture behind.
        let images = || std::fs::read_dir(dir.0.join("images")).map_or(0, Iterator::count);
        let body = json!({ "version": 1, "image": base64(&picture(802, 600)) });
        let before = images();
        let got = s.send("PUT", &format!("/api/projects/{id}/source"), &body);
        assert_eq!(
            (got.status, got.code(), images()),
            (409, "conflict".into(), before)
        );
        // What is no picture is not taken, by its first bytes and not by its name.
        for bad in [&b"%PDF-1.7 a drawing"[..], b"", &one[..20]] {
            let got = link(bad);
            assert_eq!((got.status, got.code()), (422, "badImage".into()));
        }
        (id, one, two)
    };
    // Both are there in the next run, and only by their codes.
    let s = Running::plain(&dir);
    let p = open(&s, &id);
    for (of, bytes) in [
        (&p["source"], &two),
        (&p["revisionStates"][0]["approval"]["source"], &one),
    ] {
        let got = s.get(&format!(
            "/api/images/{}",
            of["sha256"].as_str().expect("a code")
        ));
        assert_eq!((got.status, &got.body), (200, bytes));
        assert_eq!(got.header("Content-Type"), Some("image/png"));
    }
    for path in ["../app.key", "..%2Fapp.key", &"0".repeat(64), "x"] {
        assert_eq!(s.get(&format!("/api/images/{path}")).status, 404, "{path}");
    }
}

// What was approved stays what was approved.

/// Given again at the value it has, a figure is no other: the yes stands, and so does what it says.
#[test]
fn a_figure_given_again_after_the_yes_takes_nothing_from_it() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Nói lại số cũ", &without("a.pitchY"));
    let id = id_of(&p);
    s.approve(id, None);
    let p = change(&s, id, &json!({ "a.pitchY": 60 }));
    assert_eq!(
        (&p["approval"]["state"], &p["fieldOrigins"]["a.pitchY"]),
        (&json!("approved"), &json!("edited"))
    );
    let p = good(&save(&s, id, "Bản đầu"));
    let r1 = &p["revisionStates"][0];
    assert_eq!(
        (&r1["approval"]["state"], &r1["fieldOrigins"]["a.pitchY"]),
        (&json!("approved"), &json!("defaulted")),
        "as the person saw it"
    );
    packed(export(&s, id, "R1"));
}

#[test]
fn a_yes_does_not_come_along_to_a_copy_a_file_or_another_folder() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = create(&s, "Bản gốc", &without("a.pitchY"));
    let id = id_of(&p);
    s.approve(id, None);
    good(&save(&s, id, "Bản đầu"));
    let nobody = |p: &Value, origin: &str| {
        assert_eq!(p["approval"]["state"], "pending");
        assert_eq!(p["revisionStates"][0]["approval"]["state"], "legacy");
        assert_eq!(p["revisionStates"][0]["fieldOrigins"]["a.pitchY"], origin);
        barred(&export(&s, id_of(p), "R1"), 403, "approval_required");
    };
    let twin = good(&s.post(&format!("/api/projects/{id}/duplicate"), &json!({})));
    nobody(&twin, "defaulted");
    let file = s.post(
        &format!("/api/projects/{id}/file"),
        &json!({ "draft": p["project"]["draft"] }),
    );
    let host = format!("Host: 127.0.0.1:{}", s.port);
    let kind = "Content-Type: application/json";
    nobody(
        &good(&s.raw("POST /api/projects/import", &[&host, kind], &file.body)),
        "unknown",
    );
    // A file that claims an approval brings none: nothing of the sort is read from it.
    let mut claims: Value = serde_json::from_slice(&file.body).expect("JSON");
    claims["trail"] = json!({ "approval": { "state": "approved" } });
    let got = s.raw(
        "POST /api/projects/import",
        &[&host, kind],
        claims.to_string().as_bytes(),
    );
    if got.status < 300 {
        nobody(&got.json(), "unknown");
    }

    // The whole folder, copied while the program is away.
    let there = Dir::new();
    drop(s);
    std::fs::create_dir(there.0.join("projects")).expect("made");
    for from in dir.projects() {
        let to = there
            .0
            .join("projects")
            .join(from.file_name().expect("a name"));
        std::fs::copy(&from, to).expect("copied");
    }
    std::fs::copy(dir.0.join("approval.key"), there.0.join("approval.key")).expect("copied");
    let s = Running::plain(&there);
    let p = open(&s, id);
    let r1 = &p["revisionStates"][0]["approval"];
    assert_eq!(
        (&r1["state"], &r1["reason"]),
        (&json!("stale"), &json!("movedStore"))
    );
    barred(&export(&s, id, "R1"), 409, "stale_approval");
    barred(&save(&s, id, "Ở nhà mới"), 409, "stale_approval");
    // A person here can say yes to it again.
    s.approve(id, Some("R1"));
    packed(export(&s, id, "R1"));
}

/// What a record says, changed.
type Read = fn(&Value) -> Value;

#[test]
fn a_record_changed_by_hand_is_told_from_one_written_here() {
    let dir = Dir::new();
    let id = {
        let s = Running::plain(&dir);
        let p = create(&s, "Bị sửa tay", &without("a.pitchY"));
        let id = id_of(&p).to_string();
        s.approve(&id, None);
        good(&save(&s, &id, "Bản đầu"));
        packed(export(&s, &id, "R1"));
        id
    };
    let path = dir.0.join("projects").join(format!("{id}.json"));
    let kept = std::fs::read(&path).expect("a file");
    let whole: Value = serde_json::from_slice(&kept).expect("JSON");
    let r1 = "/trail/revisions/R1";
    let other = |v: &Value| json!(format!("{}0", &v.as_str().expect("a text")[1..]));
    let cases: [(&str, String, Read); 6] = [
        ("the time", format!("{r1}/approval/approvedAt"), |_| {
            json!("2020-01-01T00:00:00Z")
        }),
        ("the design", format!("{r1}/approval/designVersion"), |v| {
            json!(v.as_u64().expect("a number") + 1)
        }),
        (
            "what was confirmed",
            format!("{r1}/approval/confirmed"),
            |_| json!({}),
        ),
        ("the source", format!("{r1}/approval/source/id"), |_| {
            json!("manual-00000000")
        }),
        (
            "the origins kept with it",
            format!("{r1}/fieldOrigins/a.pitchY"),
            |_| json!("provided"),
        ),
        ("the seal", format!("{r1}/approval/seal"), |_| {
            json!("0".repeat(64))
        }),
    ];
    for (what, at, change) in cases {
        let mut v = whole.clone();
        let one = v.pointer_mut(&at).unwrap_or_else(|| panic!("no {at}"));
        *one = change(one);
        std::fs::write(&path, v.to_string()).expect("written");
        let s = Running::plain(&dir);
        let now = &open(&s, &id)["revisionStates"][0]["approval"];
        assert_eq!(
            (&now["state"], &now["reason"]),
            (&json!("stale"), &json!("altered")),
            "{what}"
        );
        // Not even the package made while all was well is given again.
        barred(&export(&s, &id, "R1"), 409, "stale_approval");
    }
    // The approval of one revision put in the place of another's, or of another project's.
    let mut v = whole.clone();
    v["trail"]["revisions"]["R1"]["approval"]["revision"] = Value::Null;
    v["trail"]["revisions"]["R1"]["approval"]["seal"] = whole["trail"]["approval"]["seal"].clone();
    std::fs::write(&path, v.to_string()).expect("written");
    assert_eq!(
        open(&Running::plain(&dir), &id)["revisionStates"][0]["approval"]["state"],
        "stale"
    );
    // Figures changed under a code that is changed with them are found by the codes of the file.
    let mut v = whole.clone();
    let code = &mut v["project"]["revisions"][0]["contentHash"];
    *code = other(code);
    std::fs::write(&path, v.to_string()).expect("written");
    let s = Running::plain(&dir);
    assert!(
        s.get(&format!("/api/projects/{id}")).status >= 400,
        "a project that does not fit itself is not opened"
    );
    drop(s);
    std::fs::write(&path, &kept).expect("written");
    packed(export(&Running::plain(&dir), &id, "R1"));
}

#[test]
fn a_full_disk_leaves_the_approval_as_it_was() {
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let s = Running::start(
        &dir,
        Arc::new(Springrep),
        Box::new(FullDisk(Arc::clone(&full))),
    );
    let p = create(&s, "Đĩa đầy", &drawing());
    let id = id_of(&p);
    let person = Person::at(s.port);
    let sheet = person.look(id, None);
    full.store(true, Ordering::SeqCst);
    let said = person.press(&sheet);
    assert!(said.status >= 500, "{}", said.status);
    assert_eq!(open(&s, id)["approval"]["state"], "pending");
    full.store(false, Ordering::SeqCst);
    barred(&save(&s, id, "Bản đầu"), 403, "approval_required");
    let p = s.approve(id, None);
    full.store(true, Ordering::SeqCst);
    assert!(save(&s, id, "Bản đầu").status >= 500);
    let now = open(&s, id);
    assert_eq!(
        (&now["version"], &now["project"]["revisions"]),
        (&p["version"], &json!([]))
    );
    assert_eq!(
        now["approval"]["state"], "approved",
        "the yes was on the disk before"
    );
    full.store(false, Ordering::SeqCst);
    good(&save(&s, id, "Bản đầu"));
    packed(export(&s, id, "R1"));
    // What was half written is not taken for a project, now or in the next run.
    drop(s);
    let s = Running::plain(&dir);
    assert_eq!(
        open(&s, id)["revisionStates"][0]["approval"]["state"],
        "approved"
    );
    assert!(
        s.get("/api/projects").json()["projects"]
            .as_array()
            .expect("a list")
            .iter()
            .all(|p| p["problem"].is_null())
    );
}

#[test]
fn a_new_folder_is_empty_until_somebody_makes_something() {
    let dir = Dir::new();
    let store = Store::open(&dir.0, Box::new(RealDisk)).expect("the store opens");
    assert!(store.list().expect("a list").is_empty());
}
