//! MORPH ONE digits and segment traces over the server's own door. Expected volumes and gaps are
//! worked out here from the figures; the masks are those of the contract's own table.

mod common;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{Dir, FullDisk, Got, Running};
use lightdock::spec::sha256_hex;
use plate_studio::kernel::Springrep;
use serde_json::{Value, json};

const TABLE: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-0-9-0.json");
const BACK: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-0-9-0-reversed.json");
const ODD: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-odd-mask.json");
const REFUSED: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/rejected.json");
const LIGHT: &str =
    include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-50-50.json");

const DIGITS: [u8; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0];
const MASKS: [u8; 11] = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111, 63];

struct Agent<'a>(&'a Running, String);

impl<'a> Agent<'a> {
    fn new(s: &'a Running) -> Agent<'a> {
        let got = say(s, "digits", json!({ "name": "Chữ số" }));
        assert_eq!(got.status, 201, "{}", String::from_utf8_lossy(&got.body));
        let id = got.json()["id"].as_str().expect("an id").to_string();
        assert!(id.starts_with("m-"));
        Agent(s, id)
    }

    fn post(&self, what: &str, body: Value) -> Got {
        say(self.0, &format!("digits/{}/{what}", self.1), body)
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

    fn propose(&self, version: u64, set: Value) -> Value {
        self.ok("propose", json!({ "version": version, "set": set }))
    }

    fn apply(&self, p: &Value) -> Value {
        let p = &p["proposal"];
        let body = json!({ "proposal": p["id"], "version": p["baseVersion"] });
        self.ok("apply", body)
    }
}

fn say(s: &Running, path: &str, body: Value) -> Got {
    s.program("mcp:thử", "1", "POST", path, &body)
}

fn bring(s: &Running, text: &str) -> Value {
    let sha = sha256_hex(text.as_bytes());
    let got = say(s, "segment-traces", json!({ "text": text, "sha256": sha }));
    assert!(got.status < 300, "{}", String::from_utf8_lossy(&got.body));
    got.json()
}

fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .expect("the folder")
        .map(|e| {
            let e = e.expect("an entry");
            let name = e.file_name().into_string().expect("a plain name");
            (name, std::fs::read(e.path()).expect("the file"))
        })
        .collect();
    all.sort();
    all
}

fn codes(evaluation: &Value) -> Vec<&str> {
    let all = evaluation["findings"].as_array().expect("a list");
    all.iter().filter_map(|f| f["code"].as_str()).collect()
}

#[test]
fn bars_set_too_close_run_into_each_other_and_set_apart_they_turn_free() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let start = s.get(&format!("/api/digits/{}", a.1)).json();
    assert_eq!(start["evaluation"]["status"], "meetsRules");
    let motion = &start["evaluation"]["motion"];
    assert_eq!(
        (&motion["stepDegrees"], &motion["positions"]),
        (&json!(5.0), &json!(37))
    );
    let was = files(&dir.0.join("digits"));

    // Two bars that meet at a corner reach 3 to each side of their axes as they stand on edge, half
    // of 6, and their sloping ends lie 2 back from the line between them. What lies past that line
    // on both sides is a wedge of (2/3)(3-2)^3.
    let q = a.propose(1, json!({ "bar.gap": 2 }));
    assert_eq!(q["proposal"]["status"], "breaksRules");
    let found = q["evaluation"]["findings"].as_array().expect("a list");
    let hits: Vec<&Value> = found
        .iter()
        .filter(|f| f["code"] == "turnCollision")
        .collect();
    assert_eq!(hits.len(), 8, "eight corners where two bars meet");
    for h in &hits {
        assert!((h["value"].as_f64().expect("mm3") - 2.0 / 3.0).abs() < 1e-6);
    }
    // Of each pair one line, and with it how often and between which angles any way of turning them
    // brought them together: at a corner from 45 to 135, though one of the two ways only from 70.
    let worst = q["evaluation"]["motion"]["worst"]
        .as_array()
        .expect("a list");
    let first = worst
        .iter()
        .find(|w| (&w["a"], &w["b"]) == (&json!("a"), &json!("b")));
    let every = &first.expect("the first corner")["everyWay"];
    assert_eq!(
        (worst.len(), &every["fromToDegrees"], &every["hits"]),
        (10, &json!([45.0, 135.0]), &json!(28))
    );
    assert_eq!(files(&dir.0.join("digits")), was, "it wrote something");
    let now = a.apply(&q);
    assert_eq!(
        (&now["version"], &now["undo"]),
        (&json!(2), &json!([q["proposal"]["label"]]))
    );
    // Asked again it says when it was done, and does nothing.
    assert_eq!(a.apply(&q)["applied"]["already"], true);

    let q = a.propose(2, json!({ "bar.gap": 3.6 }));
    let codes = codes(&q["evaluation"]);
    assert!(!codes.contains(&"turnCollision") && !codes.contains(&"turnClearance"));
    let now = a.apply(&q);
    assert_eq!(now["evaluation"]["status"], "meetsRules");
    assert_eq!(now["contentHash"], start["contentHash"]);
    let least = now["evaluation"]["leastGapMm"].as_f64().expect("mm");
    assert!(least > 0.5, "{least}");

    // Back and forward again.
    let back = a.ok("step", json!({ "version": 3, "forward": false }));
    assert_eq!(back["draft"]["spec"]["bar"]["gap"], json!(2.0));
    let on = a.ok("step", json!({ "version": 4, "forward": true }));
    assert_eq!(on["contentHash"], start["contentHash"]);
}

#[test]
fn a_trace_shows_its_own_masks_and_playing_it_writes_nothing() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let t = bring(&s, TABLE);
    let code = sha256_hex(TABLE.as_bytes());
    assert_eq!(
        (&t["id"], &t["label"], &t["unlikeDigits"]),
        (
            &json!(format!("s-{}", &code[..16])),
            &json!("Dữ liệu thử"),
            &json!([])
        )
    );
    assert_eq!(bring(&s, TABLE)["already"], true);
    let kept = files(&dir.0.join("segment-traces"));
    assert_eq!((kept.len(), kept[0].1.as_slice()), (1, TABLE.as_bytes()));

    let was = files(&dir.0.join("digits"));
    let frame = |trace: &Value, sample: usize, more: Value| {
        let mut b = json!({ "trace": trace["id"], "sample": sample });
        let all = more.as_object().expect("an object").clone();
        b.as_object_mut().expect("an object").extend(all);
        a.ok("frame", b)
    };
    for (text, back) in [(TABLE, false), (BACK, true)] {
        let t = bring(&s, text);
        for i in 0..11 {
            let k = if back { 10 - i } else { i };
            let f = frame(&t, i + 1, json!({}));
            assert_eq!(
                (&f["sample"], &f["frame"]["digit"], &f["mask"]),
                (&json!(i + 1), &json!(DIGITS[k]), &json!(MASKS[k]))
            );
            let bits: Vec<bool> = (0..7).map(|b| MASKS[k] >> b & 1 == 1).collect();
            assert_eq!(f["segments"], json!(bits));
            assert_eq!((&f["met"], &f["notes"]), (&Value::Null, &json!([])));
        }
    }

    // 0 to 1 darkens a, d, e and f: they stop where they are told to, and nothing is hit there.
    let f = frame(&t, 2, json!({ "turn": 60 }));
    assert_eq!(f["frame"]["changed"], "adef");
    let angles: Vec<f64> = serde_json::from_value(f["angles"].clone()).expect("seven");
    assert_eq!(angles, [60.0, 0.0, 0.0, 60.0, 60.0, 60.0, 180.0]);
    assert_eq!(f["met"], json!([]));

    // What was sent and what was seen part ways here, and it is what was seen that is shown.
    let odd = bring(&s, ODD);
    assert_eq!(odd["unlikeDigits"], json!([2]));
    let f = frame(&odd, 2, json!({}));
    assert_eq!((&f["frame"]["digit"], &f["mask"]), (&json!(7), &json!(39)));
    assert_eq!(
        f["segments"],
        json!([true, true, true, false, false, true, false])
    );
    assert_eq!(f["notes"].as_array().map(Vec::len), Some(1));

    for n in [0, 12] {
        let b = json!({ "trace": t["id"], "sample": n });
        assert_eq!(a.refused("frame", b), (422, "noSample".into()));
    }
    for turn in [json!(-1), json!(181)] {
        let b = json!({ "trace": t["id"], "sample": 2, "turn": turn });
        assert_eq!(a.refused("frame", b), (400, "badRequest".into()));
    }
    let b = json!({ "trace": "s-0000000000000000", "sample": 1 });
    assert_eq!(a.refused("frame", b), (404, "traceNotFound".into()));
    assert_eq!(files(&dir.0.join("digits")), was, "playing wrote something");
}

#[test]
fn a_stop_on_the_way_shows_what_the_bars_run_into_there() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let q = a.propose(1, json!({ "bar.gap": 2 }));
    let t = bring(&s, TABLE);
    // From 7, which lights a, b and c, to 8: d, e, f and g turn together. At a right angle d meets
    // e, e meets g and f meets g; f and a do not, for a lies flat.
    let at = |turn: f64| {
        let b = json!({
            "trace": t["id"], "sample": 9, "turn": turn, "rooms": true,
            "proposal": q["proposal"]["id"],
        });
        a.ok("frame", b)
    };
    let hits = at(90.0)["met"].clone();
    let named: Vec<[&str; 2]> = hits
        .as_array()
        .expect("a list")
        .iter()
        .map(|h| [&h["a"], &h["b"]].map(|v| v.as_str().expect("a name")))
        .collect();
    assert_eq!(named, [["d", "e"], ["e", "g"], ["f", "g"]]);
    for h in hits.as_array().expect("a list") {
        assert!((h["sharedMm3"].as_f64().expect("mm3") - 2.0 / 3.0).abs() < 1e-6);
        assert!(h["mesh"]["triangles"].as_u64().expect("a count") > 0);
    }
    for rest in [0.0, 180.0] {
        assert_eq!(at(rest)["met"], json!([]), "at {rest}");
    }
    // Drawn, the picture says so too, and it is of the proposal, which is not applied.
    let b = json!({
        "trace": t["id"], "sample": 9, "turn": 90, "views": ["top"],
        "proposal": q["proposal"]["id"],
    });
    let f = a.ok("frame", b);
    assert_eq!(f["met"].as_array().map(Vec::len), Some(3));
    let legend = f["legend"].to_string();
    assert!(legend.contains("NOT APPLIED") || f["of"] == q["proposal"]["id"]);
    assert_eq!(s.get(&format!("/api/digits/{}", a.1)).json()["version"], 1);
}

/// Nothing found and nothing looked at are two answers.
#[test]
fn what_makes_no_shape_is_not_said_to_run_into_nothing() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let t = bring(&s, TABLE);
    // The floor would stand in the bars, which are 3 thick each way.
    let q = a.propose(1, json!({ "tray.depth": 2 }));
    assert_eq!(q["proposal"]["status"], "noShape");
    let b = json!({
        "trace": t["id"], "sample": 2, "turn": 90, "proposal": q["proposal"]["id"],
    });
    let f = a.ok("frame", b);
    assert_eq!((&f["mask"], &f["met"]), (&json!(6), &Value::Null));
    let notes = f["notes"].to_string();
    assert!(
        notes.contains("chưa biết các thanh có đụng nhau"),
        "{notes}"
    );
    let sound = a.ok(
        "frame",
        json!({ "trace": t["id"], "sample": 2, "turn": 90 }),
    );
    assert_eq!((&sound["met"], &sound["notes"]), (&json!([]), &json!([])));
}

#[test]
fn every_file_outside_the_contract_is_refused_by_name_and_none_is_kept() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let cases: Value = serde_json::from_str(REFUSED).expect("a list");
    let cases = cases.as_array().expect("a list");
    assert!(cases.len() > 40);
    for c in cases {
        let text = c["file"].as_str().expect("a file");
        let got = say(&s, "segment-traces", json!({ "text": text }));
        assert_eq!(
            (got.status, json!(got.code())),
            (422, c["code"].clone()),
            "{}",
            c["name"]
        );
    }
    let sha = sha256_hex(BACK.as_bytes());
    let got = say(
        &s,
        "segment-traces",
        json!({ "text": TABLE, "sha256": sha }),
    );
    assert_eq!((got.status, got.code().as_str()), (422, "traceAltered"));
    // A light trace is no segment trace, nor the other way round.
    let got = say(&s, "segment-traces", json!({ "text": LIGHT }));
    assert_eq!(got.status, 422);
    let got = say(&s, "traces", json!({ "text": TABLE }));
    assert_eq!(got.status, 422);
    assert!(files(&dir.0.join("segment-traces")).is_empty());
    assert!(files(&dir.0.join("traces")).is_empty());

    // Altered on disk, it is not played.
    let id = bring(&s, TABLE)["id"].as_str().expect("an id").to_string();
    let path = dir.0.join("segment-traces").join(format!("{id}.json"));
    std::fs::write(&path, TABLE.replace("[63,6,", "[63,7,")).expect("written");
    let got = s.get(&format!("/api/segment-traces/{id}"));
    assert_eq!((got.status, got.code().as_str()), (422, "damaged"));
}

#[test]
fn the_least_gap_is_the_users_and_a_digit_is_no_part_to_be_made() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let set = json!({ "rules.minGap": 0.2 });
    let b = json!({ "version": 1, "set": set });
    assert_eq!(a.refused("propose", b), (423, "locked".into()));
    let b = json!({ "version": 1, "set": set, "unlock": ["rules"] });
    let q = a.ok("propose", b);
    assert_eq!(q["proposal"]["opened"], json!(["rules"]));
    a.apply(&q);
    // The user's own page needs no word but its own, and a program cannot step over what it did.
    let b = json!({ "version": 2, "set": { "rules.minGap": 0.3 } });
    let q = s.post(&format!("/api/digits/{}/propose", a.1), &b).json();
    let b = json!({ "proposal": q["proposal"]["id"], "version": 2 });
    s.post(&format!("/api/digits/{}/apply", a.1), &b);
    let b = json!({ "version": 3, "forward": false });
    assert_eq!(a.refused("step", b.clone()), (423, "stepLocked".into()));
    assert_eq!(s.post(&format!("/api/digits/{}/step", a.1), &b).status, 200);

    for what in ["revisions", "export", "compare"] {
        assert_eq!(a.refused(what, json!({})), (422, "notForDigits".into()));
    }
    let b = json!({ "version": 1, "set": { "bar.gap": 3 } });
    assert_eq!(a.refused("propose", b), (409, "conflict".into()));
    let b = json!({ "version": 4, "set": { "bar.gap": 300 } });
    assert_eq!(a.refused("propose", b), (422, "badFigures".into()));
    let b = json!({ "version": 4, "set": { "bar.colour": 3 } });
    assert_eq!(a.refused("propose", b).0, 422);
    for id in ["m-000000000000", "d-000000000000", "../app"] {
        let got = s.get(&format!("/api/digits/{id}"));
        assert_eq!(got.status, 404, "{id}");
    }
    // Asked again for the same one it is that one; another by that name is refused.
    let again = |set: Value| say(&s, "digits", json!({ "name": "Chữ số", "set": set }));
    let got = again(json!({}));
    assert_eq!((got.status, &got.json()["id"]), (200, &json!(a.1)));
    let got = again(json!({ "bar.gap": 4 }));
    assert_eq!((got.status, got.code().as_str()), (409, "nameTaken"));
    let list = s.get("/api/digits").json();
    assert_eq!(list["digits"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_picture_is_of_the_mask_asked_for_and_the_meshes_of_every_part() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let look = |mask: Value| {
        let b = json!({ "views": ["top"], "mask": mask, "width": 640, "height": 900 });
        a.post("preview", b)
    };
    let (one, eight) = (look(json!(6)).json(), look(json!(127)).json());
    assert_ne!(one["pictures"][0]["sha256"], eight["pictures"][0]["sha256"]);
    assert_eq!(one["contentHash"], eight["contentHash"]);
    assert_eq!(look(Value::Null).json()["mask"], 127);
    assert_eq!(look(json!(128)).status, 400);

    let v = a.ok("look", json!({}));
    let names: Vec<&String> = v["meshes"].as_object().expect("the parts").keys().collect();
    assert_eq!(names, ["dark", "light", "swept", "tray"]);
    let elements = v["evaluation"]["elements"].as_array().expect("a list");
    let ids: Vec<&Value> = elements.iter().map(|e| &e["id"]).collect();
    assert_eq!(ids, ["a", "b", "c", "d", "e", "f", "g", "tray"]);
    let along: Vec<&Value> = elements[..7].iter().map(|e| &e["axis"]["along"]).collect();
    assert_eq!(along, ["x", "y", "y", "x", "y", "y", "x"]);
}

#[test]
fn a_full_disk_leaves_digits_and_segment_traces_as_they_were() {
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let disk = Box::new(FullDisk(Arc::clone(&full)));
    let s = Running::start(&dir, Arc::new(Springrep), disk);
    let a = Agent::new(&s);
    let was = files(&dir.0.join("digits"));
    let q = a.propose(1, json!({ "bar.gap": 4 }));
    full.store(true, Ordering::SeqCst);
    let p = &q["proposal"];
    let b = json!({ "proposal": p["id"], "version": 1 });
    assert_eq!(a.refused("apply", b.clone()), (507, "diskFull".into()));
    let got = say(&s, "segment-traces", json!({ "text": TABLE }));
    assert_eq!((got.status, got.code().as_str()), (507, "diskFull"));
    assert_eq!(files(&dir.0.join("digits")), was);
    assert!(files(&dir.0.join("segment-traces")).is_empty());
    full.store(false, Ordering::SeqCst);
    assert_eq!(a.ok("apply", b)["version"], 2);
}
