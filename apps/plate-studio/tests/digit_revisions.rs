//! Revisions of a digit and what is handed over of them, over the server's own door.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{Dir, FullDisk, Got, Running};
use lightdock::spec::sha256_hex;
use morph_one::package::{REFERENCE, verify};
use plate_studio::kernel::Springrep;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const TABLE: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-0-9-0.json");
/// A digit as the program stored it before there were revisions.
const BEFORE: &str = include_str!("common/digit-before-revisions.json");

/// A program at work on one digit.
#[derive(Clone)]
struct Agent<'a> {
    at: &'a Running,
    name: &'static str,
    id: String,
}

impl<'a> Agent<'a> {
    fn new(at: &'a Running) -> Agent<'a> {
        let name = "mcp:thử";
        let got = at.program(name, "1", "POST", "digits", &json!({ "name": "Chữ số" }));
        assert_eq!(got.status, 201, "{}", String::from_utf8_lossy(&got.body));
        let id = got.json()["id"].as_str().expect("an id").to_string();
        Agent { at, name, id }
    }

    fn post(&self, what: &str, body: Value) -> Got {
        let path = format!("digits/{}/{what}", self.id);
        self.at.program(self.name, "1", "POST", &path, &body)
    }

    fn ok(&self, what: &str, body: Value) -> Value {
        let got = self.post(what, body);
        assert!(got.status < 300, "{}", String::from_utf8_lossy(&got.body));
        got.json()
    }

    fn refused(&self, what: &str, body: Value) -> (u16, String) {
        let got = self.post(what, body);
        (got.status, got.code())
    }

    fn now(&self) -> Value {
        self.at.get(&format!("/api/digits/{}", self.id)).json()
    }

    /// Changes figures, held ones too.
    fn change(&self, set: Value) -> Value {
        let version = &self.now()["version"];
        let b = json!({ "version": version, "set": set, "unlock": ["rules"] });
        self.apply(&self.ok("propose", b)).json()
    }

    fn apply(&self, q: &Value) -> Got {
        let p = &q["proposal"];
        let body = json!({ "proposal": p["id"], "version": p["baseVersion"] });
        self.post("apply", body)
    }

    fn keep(&self, name: &str) -> Value {
        let now = self.now();
        let b =
            json!({ "version": now["version"], "name": name, "contentHash": now["contentHash"] });
        self.ok("revisions", b)
    }

    /// Asks for revision `r` standing as `stand`.
    fn pack(&self, r: &str, stand: Value) -> Got {
        let now = self.now();
        let all = now["revisions"].as_array().expect("revisions").iter();
        let hash = all
            .filter(|x| x["id"] == r)
            .map(|x| x["contentHash"].clone())
            .next_back()
            .unwrap_or(json!("không có"));
        let b = json!({ "revision": r, "contentHash": hash, "stand": stand });
        self.post("export", b)
    }
}

fn trace(s: &Running) -> String {
    let b = json!({ "text": TABLE });
    let got = s.program("mcp:thử", "1", "POST", "segment-traces", &b);
    got.json()["id"].as_str().expect("an id").into()
}

#[test]
fn a_revision_is_kept_compared_gone_back_to_and_handed_over_as_it_stands() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let b = json!({ "version": 1, "note": "Khe theo số đo đầu tiên" });
    let q = a.ok("propose", b);
    assert_eq!(q["proposal"]["label"], "Ghi chú");
    // A note is no step to go back over.
    let now = a.apply(&q).json();
    assert_eq!((&now["version"], &now["undo"]), (&json!(2), &json!([])));
    let first = a.keep("Khe 3,6");
    assert_eq!(
        first["saved"],
        json!({ "revision": "R1", "already": false })
    );
    let r1 = &first["revisions"][0];
    assert_eq!(
        (&r1["note"], &r1["status"], &r1["by"]),
        (
            &json!("Khe theo số đo đầu tiên"),
            &json!("meetsRules"),
            &json!("mcp:thử")
        )
    );
    assert_eq!(first["draft"]["parent"], "R1");
    assert_eq!(first["draft"]["note"], "");
    // Asked again for the same one it is that one, and the version asked at no longer matters.
    let b = json!({ "version": 1, "name": "Khe 3,6", "contentHash": r1["contentHash"] });
    let got = a.post("revisions", b);
    assert_eq!(
        (got.status, &got.json()["saved"]["already"]),
        (200, &json!(true))
    );

    let now = a.change(json!({ "bar.gap": 5 }));
    a.keep("Khe 5");
    let v = a.ok("compare", json!({ "from": "R1", "to": "R2" }));
    assert_eq!(v["changes"].as_array().map(Vec::len), Some(1));
    let c = &v["changes"][0];
    assert_eq!(
        (&c["path"], &c["from"], &c["to"]),
        (&json!("bar.gap"), &json!(3.6), &json!(5.0))
    );
    // Two gaps lie between neighbours: the grid grows by 2,8, and g is where it was.
    let moved = v["elements"].as_array().expect("the bars moved");
    assert_eq!(moved.len(), 6);
    assert_eq!(moved[0]["id"], "a");
    assert!((moved[0]["distance"].as_f64().expect("mm") - 2.8).abs() < 1e-9);
    assert_eq!(
        a.ok("compare", json!({ "from": "R2" }))["changes"],
        json!([])
    );
    let gone = a.refused("compare", json!({ "from": "R9" }));
    assert_eq!(gone, (404, "notFound".into()));

    // Back to R1: a step like any other, which can be taken back.
    let q = a.ok("propose", json!({ "version": 5, "from": "R1" }));
    assert_eq!(q["proposal"]["label"], "Sửa tiếp từ R1");
    let back = a.apply(&q).json();
    assert_eq!(back["contentHash"], r1["contentHash"]);
    assert_eq!(back["draft"]["parent"], "R1");
    let undone = a.ok("step", json!({ "version": 6 }));
    assert_eq!(undone["contentHash"], now["contentHash"]);
    assert_eq!(undone["draft"]["parent"], "R2");
    let look = |b: Value| a.ok("evaluate", b);
    let seen = look(json!({ "revision": "R1", "build": true }));
    assert_eq!(
        (&seen["of"], &seen["contentHash"]),
        (&json!("R1"), &r1["contentHash"])
    );
    let solids = |id: &str| seen["stepReadBack"][id]["solids"].clone();
    assert_eq!(
        (solids("bar"), solids("tray"), solids("assembly")),
        (json!(1), json!(1), json!(8))
    );
    let shot = json!({ "revision": "R1", "views": ["top"], "width": 320, "height": 450 });
    assert_eq!(a.ok("preview", shot)["of"], "R1");

    // Handed over 60° into the change from 1 to 2, though the present figures are others.
    let t = trace(&s);
    let stand = json!({ "trace": t, "sample": 3, "turn": 60 });
    let got = a.pack("R1", stand.clone());
    assert_eq!(got.status, 200, "{}", String::from_utf8_lossy(&got.body));
    let named = got
        .header("content-disposition")
        .expect("a name")
        .to_string();
    assert!(named.contains("Chu-so_R1_mask6-91_60deg.zip"), "{named}");
    let o = verify(&got.body, &Ctx::new()).expect("whole");
    assert_eq!(
        (o.saved.revision.as_str(), o.manifest.label.as_str()),
        ("R1", REFERENCE)
    );
    assert_eq!(o.saved.note, "Khe theo số đo đầu tiên");
    let of = o.manifest.stand.of.as_ref().expect("a sample");
    assert_eq!(
        (of.sha256.as_str(), of.digit),
        (sha256_hex(TABLE.as_bytes()).as_str(), 2)
    );
    // From 6 to 91 b stays on, c goes off, a, d, e and g come on, f stays off.
    assert_eq!(
        o.manifest.stand.angles(),
        [120.0, 0.0, 60.0, 120.0, 120.0, 180.0, 120.0]
    );
    // The same again is the same package, noted once. Another stand is another.
    let again = a.pack("R1", stand);
    assert!(
        again.body == got.body,
        "packed again, it is another package"
    );
    assert_eq!(a.now()["exports"].as_array().map(Vec::len), Some(1));
    let other = a.pack("R1", json!({ "mask": 91 }));
    assert!(other.body != got.body);
    let now = a.now();
    let last = &now["exports"][1];
    assert_eq!(
        (
            &last["fileName"],
            &last["stand"]["mask"],
            &last["packageSha256"]
        ),
        (
            &json!("Chu-so_R1_mask91.zip"),
            &json!(91),
            &json!(sha256_hex(&other.body))
        )
    );
    let version = other.header("x-project-version").map(String::from);
    assert_eq!(version, Some(now["version"].to_string()));
    assert_eq!(
        now["log"]
            .as_array()
            .and_then(|l| l.last())
            .map(|l| &l["what"]),
        Some(&json!("Xuất STEP tham khảo R1"))
    );
}

#[test]
fn the_same_call_made_at_once_makes_one_revision_and_one_export() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let now = a.now();
    let at_once = |what: &str, body: Value| -> Vec<Got> {
        let path = format!("digits/{}/{what}", a.id);
        std::thread::scope(|scope| {
            let one = |k| {
                let (path, body, s) = (path.clone(), body.clone(), &s);
                let run = format!("cùng-{k}");
                scope.spawn(move || s.program("mcp:thử", &run, "POST", &path, &body))
            };
            let all = ["1", "2", "3"].map(one);
            all.map(|t| t.join().expect("an answer")).into()
        })
    };
    let hash = now["contentHash"].clone();
    let freeze = json!({ "version": now["version"], "name": "Cùng lúc", "contentHash": hash });
    let got = at_once("revisions", freeze);
    let said = |g: &Got| String::from_utf8_lossy(&g.body).into_owned();
    let all: Vec<String> = got.iter().map(said).collect();
    assert_eq!(got.iter().filter(|g| g.status == 201).count(), 1, "{all:?}");
    for g in &got {
        assert!(g.status < 300 && g.json()["saved"]["revision"] == "R1");
    }
    let now = a.now();
    assert_eq!(now["revisions"].as_array().map(Vec::len), Some(1));

    let ask = json!({ "revision": "R1", "contentHash": hash, "stand": { "mask": 91 } });
    let got = at_once("export", ask);
    for g in &got {
        assert_eq!((g.status, &g.body), (200, &got[0].body));
    }
    let later = a.now();
    assert_eq!(later["exports"].as_array().map(Vec::len), Some(1));
    let version = |v: &Value| v["version"].as_u64().expect("a version");
    assert_eq!(version(&later), version(&now) + 1);
}

#[test]
fn nothing_goes_out_that_is_not_saved_sound_and_standing_free() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let t = trace(&s);
    let eight = || json!({ "mask": 127 });
    let no = |r: &str, stand: Value| {
        let got = a.pack(r, stand);
        (got.status, got.code())
    };
    assert_eq!(no("draft", eight()), (422, "notSaved".into()));
    assert_eq!(no("R1", eight()), (404, "notFound".into()));
    a.keep("Đầu");
    let wrong = json!({ "revision": "R1", "contentHash": "ab", "stand": eight() });
    assert_eq!(a.refused("export", wrong), (409, "wrongContent".into()));
    for (stand, code) in [
        (json!(null), (400, "badRequest")),
        (json!({}), (400, "badRequest")),
        (json!({ "mask": 128 }), (400, "badRequest")),
        (json!({ "mask": 6, "turn": 30 }), (400, "badRequest")),
        (
            json!({ "mask": 6, "trace": t, "sample": 1 }),
            (400, "badRequest"),
        ),
        (json!({ "trace": t }), (400, "badRequest")),
        (
            json!({ "trace": t, "sample": 2, "turn": 181 }),
            (400, "badRequest"),
        ),
        (json!({ "trace": t, "sample": 12 }), (422, "noSample")),
        (
            json!({ "trace": "s-0000000000000000", "sample": 1 }),
            (404, "traceNotFound"),
        ),
    ] {
        let got = no("R1", stand.clone());
        assert_eq!((got.0, got.1.as_str()), code, "{stand}");
    }
    assert_eq!(a.now()["exports"], json!([]));

    // 2 mm at the corners: the bars meet as they turn. It is kept, and does not go out even at rest.
    a.change(json!({ "bar.gap": 2 }));
    assert_eq!(a.keep("Khe hẹp")["revisions"][1]["status"], "breaksRules");
    assert_eq!(no("draft", eight()), (422, "blocked".into()));
    let got = a.pack("R2", eight());
    assert_eq!((got.status, got.code().as_str()), (422, "blocked"));
    let error = &got.json()["error"];
    assert_eq!(error["findings"][0]["code"], "turnCollision");

    // A floor that the angles tried just miss: free at 60°, touched at atan(5/3).
    let reach = |t: f64| 5.0 * t.to_radians().sin() + 3.0 * t.to_radians().cos();
    let (at_60, most) = (reach(60.0), f64::hypot(5.0, 3.0));
    let depth = at_60 + (most - at_60) / 8.0;
    let now = a.change(json!({ "bar.gap": 3.6, "tray.depth": depth, "rules.minGap": 0 }));
    assert_eq!(now["evaluation"]["status"], "meetsRules");
    a.keep("Đáy sát");
    let worst = f64::atan2(5.0, 3.0).to_degrees();
    let on_the_way = |turn: f64| json!({ "trace": t, "sample": 2, "turn": turn });
    let got = a.pack("R3", on_the_way(worst));
    assert_eq!((got.status, got.code().as_str()), (422, "standMeets"));
    assert_eq!(
        got.json()["error"]["findings"][0]["elements"],
        json!(["a", "tray"])
    );
    assert_eq!(a.now()["exports"], json!([]));
    assert_eq!(a.pack("R3", on_the_way(60.0)).status, 200);
}

#[test]
fn of_two_programs_the_one_that_has_not_seen_the_other_is_stopped() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let b = Agent {
        name: "mcp:khác",
        ..a.clone()
    };
    let seen = a.now();
    let (hash, set) = (
        seen["contentHash"].clone(),
        |gap: f64| json!({ "version": 1, "set": { "bar.gap": gap } }),
    );
    let (one, two) = (a.ok("propose", set(4.0)), b.ok("propose", set(5.0)));
    assert_eq!(a.apply(&one).status, 200);
    // Neither its change nor a milestone of what it saw goes over the other's.
    let got = b.apply(&two);
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    assert_eq!(got.json()["error"]["last"]["by"], "mcp:thử");
    let late = json!({ "version": 1, "name": "Của b", "contentHash": hash });
    assert_eq!(b.refused("revisions", late), (409, "conflict".into()));
    // The version of now with the content of before is no better.
    let mixed = json!({ "version": 2, "name": "Của b", "contentHash": hash });
    assert_eq!(b.refused("revisions", mixed).0, 422);
    assert_eq!(b.now()["revisions"], json!([]));
    b.keep("Của b");
    // Both at once: each is handed the package, and both are noted.
    std::thread::scope(|on| {
        let both = [(&a, 127), (&b, 6)]
            .map(|(x, m)| on.spawn(move || x.pack("R1", json!({ "mask": m })).status));
        assert_eq!(both.map(|t| t.join().expect("done")), [200, 200]);
    });
    let now = b.now();
    let by: Vec<&Value> = now["exports"]
        .as_array()
        .expect("exports")
        .iter()
        .map(|x| &x["by"])
        .collect();
    assert!(
        by.len() == 2 && by.contains(&&json!("mcp:thử")) && by.contains(&&json!("mcp:khác")),
        "{by:?}"
    );
}

#[test]
fn revisions_are_there_after_a_restart_and_an_altered_one_is_not_opened() {
    let dir = Dir::new();
    let (id, hash) = {
        let s = Running::plain(&dir);
        let a = Agent::new(&s);
        let kept = a.keep("Đầu");
        a.change(json!({ "bar.gap": 4 }));
        (a.id.clone(), kept["contentHash"].clone())
    };
    {
        let s = Running::plain(&dir);
        let f = s.get(&format!("/api/digits/{id}")).json();
        assert_eq!(
            (&f["version"], &f["draft"]["parent"]),
            (&json!(3), &json!("R1"))
        );
        assert_eq!(f["revisions"][0]["contentHash"], hash);
        assert_eq!(f["draft"]["spec"]["bar"]["gap"], 4.0);
    }
    let path = dir.0.join("digits").join(format!("{id}.json"));
    let text = std::fs::read_to_string(&path).expect("the file");
    let (head, tail) = text.split_at(text.find("\"revisions\"").expect("revisions"));
    let bad = format!("{head}{}", tail.replacen("\"gap\": 3.6", "\"gap\": 3.7", 1));
    assert_ne!(bad, text);
    std::fs::write(&path, bad).expect("written");
    let s = Running::plain(&dir);
    let got = s.get(&format!("/api/digits/{id}"));
    assert_eq!((got.status, got.code().as_str()), (422, "damaged"));
    assert!(s.get("/api/digits").json()["digits"][0]["problem"].is_string());
}

#[test]
fn a_digit_stored_before_there_were_revisions_opens_and_goes_on() {
    let dir = Dir::new();
    let path = dir.0.join("digits").join("m-758b22942bec.json");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    std::fs::write(&path, BEFORE).expect("written");
    let s = Running::plain(&dir);
    let f = s.get("/api/digits/m-758b22942bec").json();
    assert_eq!((&f["version"], &f["revisions"]), (&json!(2), &json!([])));
    assert_eq!(f["undo"], json!(["Khe từ mũi thanh tới góc = 4"]));
    assert_eq!(std::fs::read_to_string(&path).expect("the file"), BEFORE);
    let a = Agent {
        at: &s,
        name: "mcp:thử",
        id: "m-758b22942bec".into(),
    };
    a.ok("step", json!({ "version": 2 }));
    // Until something is kept of it, the file has nothing the program before would not know.
    let known =
        |v: &Value| -> Vec<String> { v.as_object().expect("a file").keys().cloned().collect() };
    let read = || -> Value {
        serde_json::from_slice(&std::fs::read(&path).expect("the file")).expect("JSON")
    };
    let was: Value = serde_json::from_str(BEFORE).expect("JSON");
    assert_eq!(known(&read()), known(&was));
    assert_eq!(known(&read()["redo"][0]), known(&was["undo"][0]));
    assert_eq!(a.keep("Đầu")["saved"]["revision"], "R1");
    assert_eq!(a.pack("R1", json!({ "mask": 0 })).status, 200);
}

#[test]
fn a_full_disk_keeps_no_revision_and_holds_no_package_back() {
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let disk = Box::new(FullDisk(Arc::clone(&full)));
    let s = Running::start(&dir, Arc::new(Springrep), disk);
    let a = Agent::new(&s);
    let now = a.keep("Đầu");
    let changed = a.change(json!({ "bar.gap": 4 }));
    full.store(true, Ordering::SeqCst);
    let b = json!({ "version": changed["version"], "name": "Sau", "contentHash": changed["contentHash"] });
    assert_eq!(a.refused("revisions", b), (507, "diskFull".into()));
    // The files are good whether or not the disk took the note of them.
    let got = a.pack("R1", json!({ "mask": 127 }));
    assert_eq!(
        (got.status, got.header("x-project-version")),
        (200, Some("0"))
    );
    assert!(verify(&got.body, &Ctx::new()).is_ok());
    let after = a.now();
    assert_eq!(
        (&after["revisions"], &after["exports"]),
        (&now["revisions"], &json!([]))
    );
}
