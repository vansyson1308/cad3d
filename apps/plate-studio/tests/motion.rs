//! A mechanism over the server's own door: its whole way scanned, stopped and scanned again, a yes
//! that asks for that scan and keeps what it showed, and the way handed over as files.

mod common;

use std::time::{Duration, Instant};

use common::person::Person;
use common::{Dir, Got, Running};
use plate_studio::store::{Act, RealDisk, Store};
use plate_studio::verdict::{Verdict, verdict};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

fn slides() -> Value {
    let text = include_str!("../../parametric/tests/fixtures/two-slides.json");
    serde_json::from_str(text).expect("JSON")
}

fn post() -> Value {
    let text = include_str!("../../parametric/tests/fixtures/post-between.json");
    serde_json::from_str(text).expect("JSON")
}

struct Project<'a>(&'a Running, String);

impl<'a> Project<'a> {
    fn new(s: &'a Running, name: &str, model: Value) -> Project<'a> {
        let body = json!({ "name": name, "model": model });
        let got = s.program("mcp:thử", "1", "POST", "models", &body);
        assert_eq!(got.status, 201, "{}", got.json());
        Project(s, got.json()["id"].as_str().expect("an id").into())
    }

    fn post(&self, what: &str, body: &Value) -> Got {
        let path = format!("models/{}/{what}", self.1);
        self.0.program("mcp:thử", "1", "POST", &path, body)
    }

    fn ok(&self, what: &str, body: &Value) -> Value {
        let got = self.post(what, body);
        assert!(got.status < 300, "{what}: {}", got.json());
        got.json()
    }

    fn refused(&self, what: &str, body: &Value) -> (u16, String) {
        let got = self.post(what, body);
        (got.status, got.code())
    }

    fn open(&self) -> Value {
        self.0.get(&format!("/api/models/{}", self.1)).json()
    }

    /// The scan of all of the draft's way, waited for.
    fn scanned(&self) -> Value {
        let body = json!({ "wait": { "seconds": 25 } });
        let mut at = self.ok("motion/scan", &body);
        let until = Instant::now() + Duration::from_secs(100);
        while at["scan"]["state"] != "done" {
            assert!(Instant::now() < until, "{}", at["scan"]);
            let id = at["scan"]["id"].as_str().expect("an id").to_string();
            at = self.ok(&format!("motion/scan/{id}"), &json!({ "seconds": 25 }));
        }
        at
    }

    fn change(&self, set: &Value) -> Value {
        let v = self.open()["version"].clone();
        let q = self.ok("propose", &json!({ "version": v, "set": set }));
        let q = &q["proposal"];
        let yes = json!({ "proposal": q["id"], "version": q["baseVersion"] });
        self.ok("apply", &yes)
    }

    fn approve(&self) -> (Value, u16) {
        let person = Person::at(self.0.port);
        let sheet = person.look(&self.1, None);
        let said = person.press(&sheet);
        (sheet, said.status)
    }

    fn save(&self, name: &str) -> Got {
        let now = self.open();
        let body =
            json!({ "version": now["version"], "name": name, "contentHash": now["contentHash"] });
        self.post("revisions", &body)
    }
}

#[test]
fn a_yes_to_a_mechanism_is_given_with_its_whole_way_scanned_and_keeps_what_that_showed() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = Project::new(&s, "Hai con trượt", slides());
    // Nobody has scanned it: the page says so and has no button.
    let (sheet, status) = p.approve();
    assert_eq!(sheet["path"]["why"], "path_unchecked");
    assert!(sheet["ticket"].is_null(), "{sheet}");
    assert!(status >= 400);
    assert_eq!(p.save("Chưa duyệt").code(), "approval_required");

    // A part of the way is not all of it.
    let half = json!({ "from": 0, "to": 180, "wait": { "seconds": 25 } });
    let half = p.ok("motion/scan", &half);
    assert_eq!(half["result"]["coverage"], "partial", "{half}");
    assert_eq!(half["result"]["proved"], true);
    let c = &half["conclusion"];
    assert_eq!(c["status"], "INCONCLUSIVE");
    let codes = json!(["path_part_only"]);
    assert_eq!(c["layers"]["clearance"]["codes"], codes, "{c}");
    assert_eq!(p.approve().0["path"]["conclusion"]["status"], "BLOCKED");
    assert_eq!(p.approve().0["path"]["why"], "path_unchecked");

    let before = p.open()["version"].clone();
    let found = p.scanned();
    assert_eq!(found["isDraft"], true);
    assert_eq!(found["result"]["coverage"], "continuous");
    assert_eq!(found["result"]["verdict"], "clear");
    assert_eq!(found["result"]["counts"]["pairs"], 6);
    assert_eq!(found["conclusion"]["status"], "PASS");
    assert_eq!(p.open()["version"], before, "a scan writes nothing");
    // Asked again it is the same one.
    assert_eq!(p.scanned()["scan"]["id"], found["scan"]["id"]);
    // Past the last pair there is nothing to give, however far past it.
    for far in [6, usize::MAX] {
        let past = p.ok("motion/scan", &json!({ "wait": { "offset": far } }));
        assert_eq!(past["result"]["pairs"], json!([]), "{far}");
    }

    let (sheet, status) = p.approve();
    assert_eq!((status, &sheet["path"]["why"]), (200, &Value::Null));
    let r1 = p.save("Mốc đầu");
    assert_eq!(r1.status, 201, "{}", r1.json());
    let hash = found["contentHash"].clone();
    let named = json!({ "revision": "R1", "contentHash": hash });
    // The still package tells which pose it holds, and the yes in it which way was seen.
    let still = p.post("export", &named);
    assert_eq!(still.status, 200, "{}", still.code());
    let (how, said) = verdict(&still.body, None, &Ctx::new());
    assert_eq!(how, Verdict::Pass, "{said:#}");
    assert_eq!(said["holds"]["parts"]["stillAssembly"], false);
    assert_eq!(said["holds"]["parts"]["pose"]["angle"], 0.0);
    let seen = &said["holds"]["parts"]["wayWhenApproved"];
    assert_eq!(seen["conclusion"], "PASS", "{said:#}");

    let mut ask = named.clone();
    ask["steps"] = json!([0, 90, 137.5]);
    let way = p.post("motion/export", &ask);
    assert_eq!(way.status, 200, "{}", way.code());
    let first = way.body.clone();
    let (how, said) = verdict(&way.body, None, &Ctx::new());
    assert_eq!(how, Verdict::Pass, "{said:#}");
    assert_eq!(said["kind"], "motion");
    let way = &said["holds"]["motion"];
    assert_eq!(
        (&way["angles"], &way["approved"]),
        (&json!(361), &json!(true))
    );
    assert_eq!(way["states"]["physicallyMeasured"], false);
    assert_eq!(way["conclusion"]["status"], "PASS");
    assert_eq!(way["sourcesSha256"].as_str().map(str::len), Some(64));

    // Another figure is another content: neither the yes nor the scan is of it.
    p.change(&json!({ "parameters.RB.value": 10 }));
    let now = p.open();
    assert_ne!(now["contentHash"], hash);
    assert_eq!(p.approve().0["path"]["why"], "path_unchecked");
    assert_eq!(p.save("Vội").code(), "stale_approval");
    let id = found["scan"]["id"].as_str().unwrap();
    let old = p.ok(&format!("motion/scan/{id}"), &json!({}));
    assert_eq!(
        (&old["isDraft"], &old["revisions"]),
        (&json!(false), &json!(["R1"]))
    );
    let mixed = json!({ "revision": "R1", "contentHash": now["contentHash"] });
    assert_eq!(p.refused("motion/export", &mixed).0, 409);
    // The first is as it was, to the byte.
    let once_more = p.post("motion/export", &ask);
    assert_eq!(once_more.status, 200, "{}", once_more.code());
    assert!(once_more.body == first, "R1 is another file now");
}

#[test]
fn what_is_changed_ends_what_depends_on_it_and_no_more() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = Project::new(&s, "Hai con trượt", slides());
    let first = p.scanned();
    assert_eq!(p.approve().1, 200);
    let state = || p.open()["approval"]["state"].clone();
    // Who gave a figure is part of what the person was shown, and no part of the motion: the yes is
    // gone and the scan is not.
    let who = json!({ "parameters.RB": { "by": "user", "evidence": "tin nhắn" } });
    let body = json!({ "version": p.open()["version"], "sources": who });
    let q = p.ok("propose", &body);
    p.ok(
        "apply",
        &json!({ "proposal": q["proposal"]["id"], "version": q["proposal"]["baseVersion"] }),
    );
    assert_eq!(state(), "stale");
    let (sheet, status) = p.approve();
    assert_eq!((status, &sheet["path"]["why"]), (200, &Value::Null));
    assert_eq!(sheet["path"]["scan"]["id"], first["scan"]["id"]);
    // What is asked of a hole is content, so the yes is gone. Nothing moves otherwise for it: what
    // was found is told of the new content, under its own code.
    p.change(&json!({ "requirements": {
        "schema": "hsa.requirements/v1",
        "holes": { "bore": {
            "part": "frame", "kind": "through_hole", "feature": "bore", "count": 1,
            "diameter": { "mm": 10.2 },
        } },
    } }));
    let now = p.open();
    assert_ne!(now["contentHash"], first["contentHash"]);
    assert_eq!(state(), "stale");
    let (sheet, status) = p.approve();
    assert_eq!((status, &sheet["path"]["why"]), (200, &Value::Null));
    let found = &sheet["path"]["result"];
    assert_eq!(found["contentHash"], now["contentHash"]);
    assert_ne!(sheet["path"]["scan"]["id"], first["scan"]["id"]);
    // A pin on another side of its wheel moves otherwise. Nothing found of the first is told of it.
    p.change(&json!({ "parameters.PB.value": 45 }));
    assert_eq!(state(), "stale");
    let sheet = p.approve().0;
    assert_eq!(sheet["path"]["why"], "path_unchecked");
    assert_eq!(sheet["path"]["conclusion"]["status"], "BLOCKED");
    assert!(sheet["ticket"].is_null());
}

#[test]
fn a_yes_given_on_another_scan_is_asked_for_anew() {
    let dir = Dir::new();
    let (id, hash) = {
        let s = Running::plain(&dir);
        let p = Project::new(&s, "Hai con trượt", slides());
        p.scanned();
        assert_eq!(p.approve().1, 200);
        assert_eq!(p.save("Mốc đầu").status, 201);
        (p.1.clone(), p.open()["contentHash"].clone())
    };
    // The yes to R1 as another program would have taken it down, that proved less of the way.
    let store = Store::open(&dir.0, Box::new(RealDisk)).unwrap();
    let f = store.models.load(&id).unwrap();
    let r1 = Some("R1");
    let act = Act::new("trang", "Duyệt");
    let was = store.models.change(&id, f.version, &act, |f| {
        let mut seen = f
            .revision("R1")
            .unwrap()
            .approval
            .clone()
            .unwrap()
            .path
            .unwrap();
        let same = f.approve(
            &store.approvals,
            r1,
            "2026-12-26T01:00:00Z",
            Some(seen.clone()),
        );
        assert!(same.is_err(), "it has that yes already");
        seen.unproved_intervals = 3;
        seen.report_sha256 = "0".repeat(64);
        f.approve(&store.approvals, r1, "2026-12-26T01:00:00Z", Some(seen))
    });
    was.unwrap();
    drop(store);

    let s = Running::plain(&dir);
    let p = Project(&s, id);
    let ask = json!({ "revision": "R1", "contentHash": hash, "steps": [90] });
    let barred = p.refused("motion/export", &ask);
    assert_eq!(barred, (409, "stale_approval".to_string()));
    // The person is shown what is found now and can say yes to that, once.
    let person = Person::at(s.port);
    let sheet = person.look(&p.1, r1);
    assert_eq!(sheet["approval"]["state"], "approved");
    assert_eq!(sheet["path"]["why"], "path_changed");
    assert_eq!(person.press(&sheet).status, 200);
    let sheet = person.look(&p.1, r1);
    assert_eq!(sheet["path"]["why"], Value::Null);
    let got = p.post("motion/export", &ask);
    assert_eq!(got.status, 200, "{}", got.code());
    let (how, said) = verdict(&got.body, None, &Ctx::new());
    assert_eq!(how, Verdict::Pass, "{said:#}");
}

#[test]
fn an_overlap_between_two_harmless_ends_bars_the_yes() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = Project::new(&s, "Chốt qua trụ", post());
    assert_eq!(p.open()["evaluation"]["status"], "ready");
    let found = p.scanned();
    let r = &found["result"];
    assert_eq!(r["verdict"], "overlap", "{r}");
    let hit = &r["pairs"][0];
    let seen = &hit["overlaps"][0]["witness"];
    let seen = seen.as_f64().expect("an angle");
    // Two circles of 0.5 mm, one on a ring of 100 mm: they meet while the chord is under 1 mm.
    let half = 2.0 * (0.5f64 / 100.0).asin().to_degrees();
    assert!((seen - 2.5).abs() <= half, "{seen}");
    let (sheet, status) = p.approve();
    assert_eq!(sheet["path"]["why"], "path_barred");
    assert!(sheet["ticket"].is_null() && status >= 400);
    let hash = p.open()["contentHash"].clone();
    let bare = json!({ "contentHash": hash });
    assert_eq!(
        p.refused("motion/export", &bare),
        (422, "notSaved".to_string())
    );
    let ask = json!({ "contentHash": hash, "diagnostic": true, "steps": [2.5] });
    let got = p.post("motion/export", &ask);
    assert_eq!(got.status, 200, "{}", got.code());
    let (how, said) = verdict(&got.body, None, &Ctx::new());
    assert_eq!(how, Verdict::Incomplete, "{said:#}");
    assert_eq!(said["problems"][0]["code"], "diagnostic_only");
    assert_eq!(said["geometryVerified"], false);
    // Broken, it is no diagnostic one either.
    let mut bytes = got.body.clone();
    let n = bytes.len() / 2;
    bytes[n] ^= 0x55;
    assert_eq!(verdict(&bytes, None, &Ctx::new()).0, Verdict::Fail);
}

#[test]
fn a_scan_is_stopped_and_started_and_none_is_taken_for_another() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = Project::new(&s, "Hai con trượt", slides());
    let q = Project::new(&s, "Bản khác", slides());
    let hash = p.open()["contentHash"].clone();
    for (body, due) in [
        (json!({ "contentHash": "0" }), (409, "stale_content")),
        (json!({ "version": 9 }), (409, "conflict")),
        (json!({ "from": -1 }), (422, "range_invalid")),
        (json!({ "from": 90, "to": 90 }), (422, "range_invalid")),
        (json!({ "wait": { "seconds": 60 } }), (400, "badRequest")),
        (json!({ "wait": { "limit": 1000 } }), (400, "badRequest")),
        (json!({ "tolerance": 1 }), (400, "badRequest")),
    ] {
        assert_eq!(p.refused("motion/scan", &body), (due.0, due.1.into()));
    }
    let begun = p.ok("motion/scan", &json!({}));
    let id = begun["scan"]["id"].as_str().expect("an id").to_string();
    assert!(begun["result"].is_null() || begun["scan"]["state"] == "done");
    // It is this project's, though the other has the same model.
    let of = format!("motion/scan/{id}");
    assert_eq!(q.refused(&of, &json!({})), (404, "scan_gone".into()));
    let gone = q.refused(&format!("{of}/cancel"), &json!({}));
    assert_eq!(gone, (404, "scan_gone".into()));
    let stopped = p.ok(&format!("{of}/cancel"), &json!({}));
    let state = stopped["scan"]["state"].as_str().expect("a state");
    assert!(["canceled", "done"].contains(&state), "{state}");
    if state == "canceled" {
        assert!(stopped["result"].is_null());
        let still = p.ok(&of, &json!({ "seconds": 1 }));
        assert_eq!(still["scan"]["state"], "canceled");
        assert_eq!(p.approve().0["path"]["why"], "path_unchecked");
    }
    // Started anew it goes through, while the draft goes on under it.
    let again = p.ok("motion/scan", &json!({}));
    p.change(&json!({ "parameters.RB.value": 9 }));
    let id = again["scan"]["id"].as_str().expect("an id");
    let done = p.ok(&format!("motion/scan/{id}"), &json!({ "seconds": 25 }));
    assert_eq!(done["scan"]["state"], "done", "{}", done["scan"]);
    assert_eq!(
        (&done["contentHash"], &done["isDraft"]),
        (&hash, &json!(false))
    );
    assert_eq!(p.approve().0["path"]["why"], "path_unchecked");
    assert_eq!(
        p.refused("motion/scan/s-0", &json!({})),
        (404, "scan_gone".into())
    );
}

#[test]
fn a_scan_can_be_asked_for_by_the_page_and_by_no_strange_one() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = Project::new(&s, "Hai con trượt", slides());
    let path = format!("/api/models/{}/motion/scan", p.1);
    let got = s.post(&path, &json!({ "wait": { "seconds": 25 } }));
    assert_eq!(got.status, 200, "{}", got.json());
    let id = got.json()["scan"]["id"]
        .as_str()
        .expect("an id")
        .to_string();
    let look = s.get(&format!("{path}/{id}"));
    assert_eq!(look.json()["scan"]["id"], json!(id));
    let person = Person::at(s.port);
    let sheet = person.look(&p.1, None);
    assert_eq!(sheet["path"]["scan"]["id"], json!(id), "{sheet}");
    assert_eq!(person.press(&sheet).status, 200);
}
