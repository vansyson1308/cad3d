//! Who gave what of a wanted way, where not one alone gave it: the user a few strokes, the program
//! the angles, the lifts between them and the way back. Told as one figure the whole of it was the
//! user's as soon as any of it was.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use common::person::{Person, json_of};
use common::{Dir, Got, Running};
use plate_studio::verdict::verdict;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const TWO_STROKES: &str =
    include_str!("../../parametric/tests/fixtures/round10/two-strokes.target.json");
const ONE_CAM: &str = include_str!("../../parametric/tests/fixtures/round10/one-cam.json");

fn target() -> Value {
    serde_json::from_str(TWO_STROKES).expect("JSON")
}

fn post(s: &Running, path: &str, body: &Value) -> Got {
    s.program("mcp:thử", "1", "POST", path, body)
}

fn ok(s: &Running, path: &str, body: &Value) -> Value {
    let got = post(s, path, body);
    let text = String::from_utf8_lossy(&got.body).into_owned();
    assert!(got.status < 300, "{path}: {} {text}", got.status);
    got.json()
}

/// What the user of the exercise said: five points and three strokes. The rest is the program's.
fn mixed() -> Value {
    let user = |words: &str| json!({ "by": "user", "evidence": words });
    let agent = |words: &str| json!({ "by": "agent", "evidence": words });
    json!({
        "target.segments.*.kind": agent("chèn nhấc, sang, hạ giữa các nét và đoạn về đầu"),
        "target.segments.*.to": agent("chia đều 30 độ một đoạn, về đầu 90 độ"),
        "target.segments.*.z": agent("nhấc 2,5 mm cho dư so với mức an toàn"),
        "target.start.angle": agent("chọn 0 độ"),
        "target.start.xy": user("điểm A(-4; -2)"),
        "target.start.z": agent("bắt đầu khi đang nhấc"),
        "target.segments.net_AB.kind": user("nét AB"),
        "target.segments.net_BC.kind": user("nét BC"),
        "target.segments.net_DE.kind": user("nét DE"),
        "target.segments.net_AB.xy": user("điểm B(-2; 2)"),
        "target.segments.net_BC.xy": user("điểm C(0; 1)"),
        "target.segments.sang_D.xy": user("điểm D(1; -1)"),
        "target.segments.net_DE.xy": user("điểm E(4; 1)"),
    })
}

fn by<'a>(origins: &'a Value, place: &str) -> &'a str {
    origins[place]["source"]["by"]
        .as_str()
        .unwrap_or("(không có dòng nào)")
}

#[test]
fn strokes_of_the_user_and_angles_of_the_program_are_told_apart() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let ask = json!({ "target": target(), "name": "Hai nét", "sources": mixed() });
    let made = ok(&s, "models/synthesize", &ask);
    let o = &made["valueOrigins"];
    assert_eq!(by(o, "target.segments.net_AB.xy"), "user");
    assert_eq!(by(o, "target.segments.net_AB.to"), "agent");
    assert_eq!(by(o, "target.segments.nhac_C.kind"), "agent");
    assert_eq!(by(o, "target.segments.nhac_C.z"), "agent");
}

/// The words that were right in round 10 for a table the user sent, sent for one the program made up:
/// nothing of a single angle or of an added lift may come out as the user's.
#[test]
fn a_word_on_the_whole_target_says_nothing_of_a_segment() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let said = json!({ "target": { "by": "user", "evidence": "người dùng đưa ba nét" } });
    let ask = json!({ "target": target(), "name": "Hai nét", "sources": said });
    let made = ok(&s, "models/synthesize", &ask);
    let o = &made["valueOrigins"];
    for place in [
        "segments.net_AB.to",
        "segments.nhac_C.kind",
        "segments.net_AB.xy",
    ] {
        assert_eq!(by(o, &format!("target.{place}")), "unknown", "{place}");
    }
}

/// A project, and a program at it.
struct On<'a> {
    s: &'a Running,
    id: String,
    file: PathBuf,
}

impl<'a> On<'a> {
    /// One cam with `target`, which it does not keep to: that takes no search, and who gave what is
    /// told of it all the same.
    fn one_cam(s: &'a Running, dir: &Dir, target: Value, sources: &Value) -> On<'a> {
        let mut model: Value = serde_json::from_str(ONE_CAM).expect("JSON");
        model["target"] = named(target);
        let body = json!({ "name": "Một cam", "model": model, "sources": sources });
        let made = ok(s, "models", &body);
        On::at(s, dir, made["id"].as_str().expect("an id"))
    }

    /// What is found for the target of the exercise.
    fn found(s: &'a Running, dir: &Dir, sources: &Value) -> On<'a> {
        let ask = json!({ "target": target(), "name": "Hai nét", "sources": sources });
        let made = ok(s, "models/synthesize", &ask);
        On::at(s, dir, made["id"].as_str().expect("an id"))
    }

    fn at(s: &'a Running, dir: &Dir, id: &str) -> On<'a> {
        let file = dir.0.join("models").join(format!("{id}.json"));
        let id = id.into();
        On { s, id, file }
    }

    fn post(&self, what: &str, body: &Value) -> Got {
        post(self.s, &format!("models/{}/{what}", self.id), body)
    }

    fn ok(&self, what: &str, body: &Value) -> Value {
        ok(self.s, &format!("models/{}/{what}", self.id), body)
    }

    fn open(&self) -> Value {
        self.s.get(&format!("/api/models/{}", self.id)).json()
    }

    fn origins(&self) -> Value {
        self.open()["valueOrigins"].clone()
    }

    fn proposed(&self, more: &Value) -> Value {
        let mut body = json!({ "version": self.open()["version"] });
        for (k, v) in more.as_object().expect("an object") {
            body[k] = v.clone();
        }
        self.ok("propose", &body)
    }

    fn change(&self, more: &Value) -> Value {
        let q = self.proposed(more);
        self.ok("apply", &apply(&q))
    }

    /// Puts another target in the place of the one there is.
    fn retarget(&self, target: Value, sources: &Value) -> Value {
        self.change(&json!({ "set": { "target": named(target) }, "sources": sources }))
    }

    fn step(&self, forward: bool) {
        let v = self.open()["version"].clone();
        self.ok("step", &json!({ "version": v, "forward": forward }));
    }

    fn save(&self, name: &str) -> Value {
        let now = self.open();
        let body =
            json!({ "version": now["version"], "name": name, "contentHash": now["contentHash"] });
        self.ok("revisions", &body)
    }

    /// The scan of the whole way of the draft, waited for.
    fn scanned(&self) -> Value {
        let mut now = self.ok("motion/scan", &json!({ "wait": { "seconds": 20 } }));
        for _ in 0..20 {
            if now["scan"]["state"] == "done" {
                return now["scan"].clone();
            }
            let id = now["scan"]["id"].as_str().expect("an id").to_string();
            now = self.ok(&format!("motion/scan/{id}"), &json!({ "seconds": 20 }));
        }
        panic!("no end of the scan: {}", now["scan"]);
    }

    fn stored(&self) -> Value {
        serde_json::from_slice(&fs::read(&self.file).expect("the file")).expect("JSON")
    }
}

fn apply(q: &Value) -> Value {
    json!({ "proposal": q["proposal"]["id"], "version": q["proposal"]["baseVersion"] })
}

/// `target` with the names the one cam has for its frame and its tool.
fn named(mut target: Value) -> Value {
    target["frame"] = json!("frame");
    target["tool"] = json!("roller");
    target
}

/// The places of the target that `who` is told to have given, without the word they all begin with.
fn of<'a>(origins: &'a Value, who: &str) -> BTreeSet<&'a str> {
    let all = origins.as_object().expect("told of each").iter();
    let theirs = all.filter(|(_, o)| o["source"]["by"] == who);
    theirs
        .filter_map(|(k, _)| k.strip_prefix("target."))
        .collect()
}

fn set<'a>(all: &[&'a str]) -> BTreeSet<&'a str> {
    all.iter().copied().collect()
}

fn refused(got: &Got) -> Vec<(String, String)> {
    assert_eq!((got.status, got.code()), (422, "invalid_sources".into()));
    let all = got.json()["error"]["problems"]
        .as_array()
        .expect("problems")
        .clone();
    let text = |v: &Value| v.as_str().expect("words").to_string();
    all.iter()
        .map(|p| (text(&p["code"]), text(&p["path"])))
        .collect()
}

/// The exercise as it was meant: who gave what of all 52 places, and the rest by the rules.
#[test]
fn every_place_is_told_and_what_follows_by_the_rules_is_nobodys_choice() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::one_cam(&s, &dir, target(), &mixed());
    let o = a.origins();
    assert_eq!(
        of(&o, "user"),
        set(&[
            "start.xy",
            "segments.net_AB.kind",
            "segments.net_AB.xy",
            "segments.net_BC.kind",
            "segments.net_BC.xy",
            "segments.net_DE.kind",
            "segments.net_DE.xy",
            "segments.sang_D.xy",
        ])
    );
    // The lifts, the travel and the way back are the program's own, and so is every angle.
    for id in [
        "ha_A", "nhac_C", "sang_D", "ha_D", "nhac_E", "ve_A", "dung_A",
    ] {
        assert_eq!(by(&o, &format!("target.segments.{id}.kind")), "agent");
    }
    let ends = |p: &&&str| p.ends_with(".to");
    assert_eq!(of(&o, "agent").iter().filter(ends).count(), 9);
    // Nobody spoke of the limits, nor of where the way back ends.
    let open = of(&o, "unknown");
    assert!(open.contains("levels.clear") && open.contains("tolerance.closing"));
    assert!(open.contains("segments.ve_A.xy"), "{open:?}");
    assert_eq!(open.len(), 2 + 6 + 1);
    assert_eq!(of(&o, "default"), set(&["law", "turn"]));
    let source = |p: &str| o[format!("target.{p}")]["source"].clone();
    let rule =
        |from: &str| json!({ "by": "derived", "from": [from], "evidence": { "kind": "rule" } });
    assert_eq!(source("segments.ha_A.xy"), rule("target.start.xy"));
    assert_eq!(source("segments.net_AB.z"), rule("target.levels.drawing"));
    assert_eq!(source("segments.dung_A.to"), rule("target.start.angle"));
    // A word that is the program's is told as such, with when it was noted.
    let told = source("start.xy");
    assert_eq!(told["evidence"]["kind"], "told");
    assert_eq!(told["evidence"]["words"], "điểm A(-4; -2)");
    assert_eq!(told["evidence"]["version"], 1);
    let whole = &o["target"]["source"];
    assert_eq!(whole, &json!({ "by": "unknown" }));
}

/// What was not written in the target was given by nobody, and nobody can say it was.
#[test]
fn what_was_left_out_is_by_default_and_not_the_users() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let mut t = target();
    t.as_object_mut().unwrap().remove("tolerance");
    t["levels"] = json!({ "drawing": 0 });
    let user = json!({ "by": "user", "evidence": "bảng của đề" });
    let mut model: Value = serde_json::from_str(ONE_CAM).expect("JSON");
    model["target"] = named(t.clone());
    for path in ["target.levels.clear", "target.tolerance.*"] {
        let mut body = json!({ "name": "Một cam", "model": model });
        body["sources"][path] = user.clone();
        let got = post(&s, "models", &body);
        let due = ("value_left_out".to_string(), format!("sources.{path}"));
        assert_eq!(refused(&got), [due]);
    }
    let a = On::one_cam(&s, &dir, t, &json!({ "target.*": user, "target": user }));
    let o = a.origins();
    let due = [
        "law",
        "levels.clear",
        "tolerance.closing",
        "tolerance.xyLifting",
        "tolerance.xyMax",
        "tolerance.xyRms",
        "tolerance.zDrawing",
        "tolerance.zMax",
        "turn",
    ];
    assert_eq!(of(&o, "default"), set(&due));
    assert_eq!(by(&o, "target.levels.drawing"), "user");
    assert_eq!(of(&o, "unknown"), set(&[]));
}

/// Every place goes by the id of its segment, so nothing is handed on by where a row stands.
#[test]
fn a_segment_keeps_its_source_by_its_id_and_a_changed_place_loses_it() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::one_cam(&s, &dir, target(), &mixed());
    let none = json!({});

    // One point is another: that place is of nobody known, and no other lost its own.
    let was = a.origins();
    let mut t = target();
    t["segments"][1]["at"] = json!([-2, 1.5, 0]);
    let q = a.proposed(&json!({ "set": { "target": named(t.clone()) } }));
    let minded = q["proposal"]["warnings"].to_string();
    assert!(minded.contains("target.segments.net_AB.xy"), "{minded}");
    a.ok("apply", &apply(&q));
    let now = a.origins();
    let mut lost = of(&was, "user");
    assert!(lost.remove("segments.net_AB.xy"));
    assert_eq!(of(&now, "user"), lost);
    assert_eq!(by(&now, "target.segments.net_AB.xy"), "unknown");
    // What follows from it by the rules still does.
    assert_eq!(of(&now, "agent"), of(&was, "agent"));

    // Back again, and forward: each state has the sources it had.
    a.step(false);
    assert_eq!(of(&a.origins(), "user"), of(&was, "user"));
    a.step(true);
    assert_eq!(of(&a.origins(), "user"), lost);
    a.step(false);

    // Two strokes change places. Each is still the stroke it was, at another angle.
    let mut t = target();
    let rows = t["segments"].as_array_mut().unwrap();
    rows.swap(1, 2);
    (rows[1]["to"], rows[2]["to"]) = (json!(60), json!(90));
    rows[3]["at"] = json!([-2, 2, 2.5]);
    a.retarget(t, &none);
    let o = a.origins();
    for id in ["net_AB", "net_BC"] {
        assert_eq!(by(&o, &format!("target.segments.{id}.xy")), "user");
        assert_eq!(by(&o, &format!("target.segments.{id}.to")), "unknown");
    }
    assert_eq!(by(&o, "target.segments.ha_A.to"), "agent");
    a.step(false);

    // One is cut in two. The piece with a new id has nothing of what was said of the whole stroke.
    let mut t = target();
    let rows = t["segments"].as_array_mut().unwrap();
    rows.insert(
        1,
        json!({ "id": "net_AM", "kind": "draw", "to": 45, "at": [-3, 0, 0] }),
    );
    a.retarget(t.clone(), &none);
    let o = a.origins();
    for field in ["kind", "xy", "to"] {
        assert_eq!(
            by(&o, &format!("target.segments.net_AM.{field}")),
            "unknown"
        );
        assert_ne!(
            by(&o, &format!("target.segments.net_AB.{field}")),
            "unknown"
        );
    }
    // And two are made one again: the id that went has nothing left behind.
    let rows = t["segments"].as_array_mut().unwrap();
    drop(rows.remove(1));
    let said = json!({ "target.segments.net_AM.kind": { "by": "agent", "evidence": "chia đôi" } });
    let body = json!({
        "version": a.open()["version"],
        "set": { "target": named(t.clone()) },
        "sources": said,
    });
    let orphan = refused(&a.post("propose", &body));
    assert_eq!(
        orphan,
        [(
            "no_such_parameter".into(),
            "sources.target.segments.net_AM.kind".into()
        )]
    );
    a.retarget(t, &none);
    let o = a.origins();
    assert!(!o.to_string().contains("net_AM"));
    assert!(!a.stored()["sources"].to_string().contains("net_AM"));
    assert_eq!(of(&o, "user"), of(&was, "user"));
}

/// Sent again without ids, nothing shows that the third row is the segment that was third.
#[test]
fn rows_without_ids_have_nothing_of_the_rows_before() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let bare = |to: Option<f64>| {
        let mut t = target();
        for row in t["segments"].as_array_mut().unwrap() {
            row.as_object_mut().unwrap().remove("id");
        }
        if let Some(to) = to {
            t["segments"][8]["to"] = json!(to);
        }
        t
    };
    let said = json!({
        "target.segments.s2.xy": { "by": "user", "evidence": "điểm B" },
        "target.segments.*.to": { "by": "agent", "evidence": "tự chia" },
        "target.start.xy": { "by": "user", "evidence": "điểm A" },
    });
    let a = On::one_cam(&s, &dir, bare(None), &said);
    assert_eq!(by(&a.origins(), "target.segments.s2.xy"), "user");
    // The same target sent again is the same, whether or not its rows are named.
    let same = json!({ "version": 1, "set": { "target": named(bare(None)) } });
    let got = a.post("propose", &same);
    assert_eq!((got.status, got.code()), (422, "noChange".into()));
    // Another, by one angle: of no row is anything known, and of the start still.
    a.retarget(bare(Some(320.0)), &json!({}));
    let o = a.origins();
    assert_eq!(of(&o, "user"), set(&["start.xy"]));
    assert_eq!(of(&o, "agent"), set(&[]));
    // With the ids it has by now, one angle is one angle.
    a.step(false);
    a.change(&json!({ "set": { "target.segments.8.to": 320 } }));
    let o = a.origins();
    assert_eq!(of(&o, "user"), set(&["start.xy", "segments.s2.xy"]));
    assert_eq!(of(&o, "agent").len(), 8);
    assert_eq!(by(&o, "target.segments.s9.to"), "unknown");
}

#[test]
fn what_a_program_derived_is_unknown_as_soon_as_what_it_came_from_is_another() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let from = |p: &str, words: &str| json!({ "by": "derived", "from": [p], "evidence": words });
    let said = json!({
        "target.segments.ve_A.xy": from("target.start.xy", "về điểm đầu"),
        "target.start.z": from("target.segments.nhac_C.z", "bắt đầu ở độ cao sang nét"),
        "target.segments.nhac_C.z": { "by": "agent", "evidence": "cho dư" },
    });
    let a = On::one_cam(&s, &dir, target(), &said);
    let o = a.origins();
    let source = &o["target.segments.ve_A.xy"]["source"];
    assert_eq!(source["by"], "derived");
    assert_eq!(source["from"], json!(["target.start.xy"]));
    assert_eq!(source["evidence"]["words"], "về điểm đầu");
    // The height of one lift is another. The start had it from there, and has not any more.
    a.change(&json!({ "set": { "target.segments.3.at": [0, 1, 3], "target.segments.4.at": [1, -1, 3] } }));
    let o = a.origins();
    assert_eq!(by(&o, "target.start.z"), "unknown");
    assert_eq!(by(&o, "target.segments.ve_A.xy"), "derived");
    a.step(false);
    assert_eq!(by(&a.origins(), "target.start.z"), "derived");

    // Nothing follows from itself, whichever way round.
    let round =
        json!({ "target.segments.nhac_C.z": from("target.segments.dung_A.z", "bằng lúc về") });
    let body = json!({ "version": a.open()["version"], "sources": round });
    let all = refused(&a.post("propose", &body));
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].0, "source_circle");
}

#[test]
fn what_is_wrong_with_what_a_program_says_is_told_place_by_place() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::one_cam(&s, &dir, target(), &json!({}));
    let (u, g) = (
        json!({ "by": "user", "evidence": "bảng của đề" }),
        json!({ "by": "agent", "evidence": "tự chọn" }),
    );
    let derived = |from: Value| json!({ "by": "derived", "from": from, "evidence": "suy ra" });
    let cases = [
        (
            json!({ "target.segments.net_XY.to": u }),
            "no_such_parameter",
        ),
        (
            json!({ "target.segments.net_AB.at": u }),
            "no_such_parameter",
        ),
        (json!({ "target.segments.1.xy": u }), "no_such_parameter"),
        (json!({ "target.segments.*.at": u }), "no_such_parameter"),
        (json!({ "parameters.*": u }), "no_such_parameter"),
        (json!({ "target.frame": u }), "no_such_parameter"),
        (
            json!({ "target.start.z": { "by": "default", "evidence": "x" } }),
            "bad_source",
        ),
        (
            json!({ "target.start.z": { "by": "unknown" } }),
            "bad_source",
        ),
        (
            json!({ "target.start.z": derived(json!([])) }),
            "bad_source",
        ),
        (
            json!({ "target.start.z": derived(json!(["target.start.zz"])) }),
            "no_such_parameter",
        ),
        (
            json!({ "target.start.z": derived(json!(["target.start.z"])) }),
            "source_circle",
        ),
        (
            json!({ "target.start.z": derived(json!(["target"])) }),
            "no_such_parameter",
        ),
        (
            json!({ "parameters.phase": derived(json!(["target.start.angle"])) }),
            "bad_source",
        ),
        (
            json!({ "target.start.z": { "by": "user" } }),
            "evidence_required",
        ),
        (
            json!({ "target.start.z": { "by": "user", "evidence": "C:\\Users\\ten\\de.docx" } }),
            "evidence_sensitive",
        ),
        (
            json!({ "target.segments.net_AB.*": u, "target.segments.*.to": g }),
            "source_clash",
        ),
    ];
    for (sources, due) in cases {
        let got = a.post("propose", &json!({ "version": 1, "sources": sources }));
        let all = refused(&got);
        assert_eq!(all.len(), 1, "{sources}: {all:?}");
        assert_eq!(all[0].0, due, "{sources}");
        let first = &got.json()["error"]["problems"][0];
        assert!(!first["remedy"].as_str().expect("words").is_empty());
    }
    // The refusal names what there is, and the place itself settles what two lines leave open.
    let got = a.post(
        "propose",
        &json!({ "version": 1, "sources": { "target.segments.net_XY.to": u } }),
    );
    let fix = got.json()["error"]["problems"][0]["remedy"].to_string();
    assert!(fix.contains("ha_A, net_AB, net_BC"), "{fix}");
    let settled = json!({
        "target.segments.net_AB.*": u,
        "target.segments.*.to": g,
        "target.segments.net_AB.to": u,
        "target.*": g,
    });
    a.change(&json!({ "sources": settled }));
    let o = a.origins();
    let due = ["kind", "xy", "to"].map(|f| format!("segments.net_AB.{f}"));
    assert_eq!(of(&o, "user"), due.iter().map(String::as_str).collect());
    assert_eq!(of(&o, "unknown"), set(&[]));
    // Two ids alike are no target at all, and nothing is said of either.
    let mut twice = target();
    twice["segments"][2]["id"] = json!("net_AB");
    let body = json!({ "version": a.open()["version"], "set": { "target": named(twice) } });
    let got = a.post("propose", &body);
    assert_eq!((got.status, got.code()), (422, "invalid_model".into()));
}

/// The whole way of it: agreed to, saved, and the source alone changed afterwards. The yes to the
/// draft ends, the one of the revision does not, and nothing that was worked out of the solids is
/// worked out again.
#[test]
fn another_source_ends_the_yes_and_keeps_what_was_found_of_the_solids() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::found(&s, &dir, &mixed());
    assert_eq!(a.stored()["sources"][".target.law"]["kind"], "usual");
    let scan = a.scanned();
    let person = Person::at(s.port);
    let sheet = person.look(&a.id, None);
    assert_eq!(
        by(&sheet["valueOrigins"], "target.segments.net_AB.to"),
        "agent"
    );
    assert_eq!(person.press(&sheet).status, 200);
    a.save("Bản đầu");
    let was = a.open();
    assert_eq!(was["approval"]["state"], "approved");

    // Both packages of the revision tell it, and whoever holds them to themselves reads it in short.
    // By hand: 53 places and 5 parameters, 8 of the user; of the program 20 places, a radius and the
    // three phases; by default the law, the turn and the pressure angle; unknown the two heights, the
    // six limits and the point the way back ends at.
    let due = json!({ "agent": 24, "default": 3, "derived": 14, "unknown": 9, "user": 8 });
    let body = json!({ "revision": "R1", "contentHash": was["contentHash"] });
    for what in ["export", "motion/export"] {
        let got = a.post(what, &body);
        assert_eq!(
            got.status,
            200,
            "{what}: {}",
            String::from_utf8_lossy(&got.body)
        );
        let (_, told) = verdict(&got.body, None, &Ctx::new());
        assert_eq!(told["exitCode"], 0, "{what}: {}", told["problems"]);
        let sources = &told["holds"]["sources"];
        assert_eq!(sources["schema"], "hsa.sources/v2");
        assert_eq!(sources["target"], "places");
        assert_eq!(sources["count"], due, "{what}");
        assert_eq!(sources["unknownInAll"], 9);
        assert_eq!(sources["identityVerified"], false);
    }

    let user = json!({ "by": "user", "evidence": "người dùng xác nhận góc này" });
    let q = a.proposed(&json!({ "sources": { "target.segments.net_AB.to": user } }));
    assert_eq!(q["proposal"]["contentHash"], was["contentHash"]);
    // A sheet that was open before the change is of other sources.
    let before = person.look(&a.id, None);
    a.ok("apply", &apply(&q));
    assert_eq!(person.press(&before).status, 409);
    let now = a.open();
    assert_eq!(now["contentHash"], was["contentHash"]);
    assert_eq!(now["designVersion"], was["designVersion"]);
    let yes = &now["approval"];
    assert_eq!(
        (&yes["state"], &yes["reason"]),
        (&json!("stale"), &json!("sourcesChanged"))
    );
    let r1 = &now["revisions"][0];
    assert_eq!(
        (&r1["id"], &r1["approval"]["state"]),
        (&json!("R1"), &json!("approved"))
    );
    let of_r1 = a.ok("evaluate", &json!({ "revision": "R1" }));
    assert_eq!(
        by(&of_r1["valueOrigins"], "target.segments.net_AB.to"),
        "agent"
    );
    assert_eq!(
        by(&now["valueOrigins"], "target.segments.net_AB.to"),
        "user"
    );
    // The scan is the same one, by its id: it was not gone over again.
    let again = a.ok("motion/scan", &json!({ "wait": { "seconds": 0 } }));
    assert_eq!(
        (&again["scan"]["id"], &again["scan"]["state"]),
        (&scan["id"], &json!("done"))
    );

    // R2 by another point: the way is another, and so is everything that hangs on it.
    let mut t = target();
    t["segments"][6]["at"] = json!([4, 1.5, 0]);
    t["segments"][7]["at"] = json!([4, 1.5, 2.5]);
    let ask = json!({ "target": t, "project": a.id, "version": now["version"] });
    let q = ok(&s, "models/synthesize", &ask);
    a.ok("apply", &apply(&q));
    let now = a.open();
    assert_ne!(now["contentHash"], was["contentHash"]);
    let o = &now["valueOrigins"];
    assert_eq!(by(o, "target.segments.net_DE.xy"), "unknown");
    assert_eq!(by(o, "target.segments.net_AB.to"), "user");
    assert_eq!(by(o, "target.segments.nhac_C.kind"), "agent");
    assert_eq!(now["approval"]["reason"], "edited");

    // R1 taken up again brings its own sources with it, and not those of the draft.
    a.change(&json!({ "from": "R1" }));
    let o = a.origins();
    assert_eq!(by(&o, "target.segments.net_AB.to"), "agent");
    assert_eq!(by(&o, "target.segments.net_DE.xy"), "user");

    // All of it is there when the store is opened again.
    let was = a.open();
    let id = a.id.clone();
    drop(s);
    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    let now = a.open();
    assert_eq!(now["valueOrigins"], was["valueOrigins"]);
    assert_eq!(now["revisions"], was["revisions"]);
}

/// What a program of round 10 left behind: one word on the whole target. The yes and the package stay
/// what they were, and nothing is made up of the places until the target itself is another.
#[test]
fn a_store_of_before_has_a_word_on_the_whole_and_is_read_as_that() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let whole = json!({ "target": { "by": "user", "evidence": "bảng của đề" } });
    let a = On::found(&s, &dir, &whole);
    let id = a.id.clone();
    drop(s);
    // The file as it was written then: no place, and no figure that nobody chose.
    let a_file = dir.0.join("models").join(format!("{id}.json"));
    let mut v: Value = serde_json::from_slice(&fs::read(&a_file).unwrap()).unwrap();
    let all = v["sources"].as_object_mut().unwrap();
    all.retain(|k, s| !k.starts_with(".target.") && s["kind"] != "usual");
    assert!(all.contains_key(".target") && all.contains_key("roller_r"));
    fs::write(&a_file, v.to_string()).unwrap();

    let s = Running::plain(&dir);
    let a = On::at(&s, &dir, &id);
    let o = a.origins();
    assert_eq!(by(&o, "target"), "user");
    assert!(!o.to_string().contains("target.segments"), "{o}");
    a.scanned();
    s.approve(&id, None);
    a.save("Bản đầu");
    assert_eq!(a.stored()["revisions"][0]["sources"], v["sources"]);
    let kept = dir.0.join("backup").join("models");
    let count = || fs::read_dir(&kept).map_or(0, Iterator::count);
    assert_eq!(count(), 1);

    // A word on a place of it now is the first there is: the others are unknown, not the user's.
    let said = json!({ "target.start.xy": { "by": "user", "evidence": "điểm A" } });
    a.change(&json!({ "sources": said }));
    let now = a.open();
    let o = &now["valueOrigins"];
    assert_eq!(of(o, "user"), set(&["start.xy"]));
    assert_eq!(by(o, "target"), "user");
    assert_eq!(by(o, "target.segments.net_AB.to"), "unknown");
    assert_eq!(now["approval"]["reason"], "sourcesChanged");
    assert_eq!(now["revisions"][0]["approval"]["state"], "approved");
    // A program of round 10 cannot read it any more, so the last file it could read is kept aside.
    assert_eq!(count(), 2);
}

/// What is typed on the page is the user's place by place, what is left out there is nobody's, and
/// the whole only where all of it was typed.
#[test]
fn a_target_typed_on_the_page_is_told_place_by_place() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::one_cam(&s, &dir, target(), &mixed());
    let person = Person::at(s.port);
    let typed = |set: Value| {
        let body = json!({ "version": a.open()["version"], "set": set });
        let q = person.send(&a.id, "propose", &body);
        assert_eq!(q.status, 200, "{}", json_of(&q));
        let said = person.send(&a.id, "apply", &apply(&json_of(&q)));
        assert_eq!(said.status, 200, "{}", json_of(&said));
    };
    typed(json!({ "target.segments.1.to": 55, "target.levels.clear": null }));
    let o = a.origins();
    let source = &o["target.segments.net_AB.to"]["source"];
    assert_eq!(
        (&source["by"], &source["evidence"]["kind"]),
        (&json!("user"), &json!("page"))
    );
    assert_eq!(by(&o, "target.segments.net_BC.to"), "agent");
    // Taken out there, the level is the usual one, which nobody typed.
    assert_eq!(by(&o, "target.levels.clear"), "default");
    assert_eq!(by(&o, "target.levels.drawing"), "unknown");
    assert_eq!(by(&o, "target"), "unknown");
    // What was seen typed is more than what a program says of the same figure.
    let agent = json!({ "by": "agent", "evidence": "tự chia" });
    let said = json!({ "target.segments.net_AB.to": agent });
    let body = json!({ "version": a.open()["version"], "sources": said });
    let q = a.post("propose", &body);
    assert_eq!((q.status, q.code()), (422, "noChange".into()));
    a.change(&json!({ "sources": { "target.segments.*.to": agent } }));
    let o = a.origins();
    assert_eq!(by(&o, "target.segments.net_AB.to"), "user");
    let other = &o["target.segments.net_BC.to"]["source"]["evidence"];
    assert_eq!(other["words"], "tự chia");
}

/// Whoever gave the figures of a file that is brought in did not do it here.
#[test]
fn a_file_brought_in_says_nothing_of_who_gave_its_target() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::one_cam(&s, &dir, target(), &mixed());
    let file = s.get(&format!("/api/models/{}/file", a.id)).json();
    assert!(file.pointer("/sources").is_some());
    let got = s.post("/api/models/import", &file);
    assert_eq!(got.status, 201, "{}", got.json());
    let id = got.json()["id"].as_str().expect("an id").to_string();
    assert_ne!(id, a.id);
    let b = On::at(&s, &dir, &id);
    assert!(b.stored().get("sources").is_none());
    let o = b.origins();
    assert!(of(&o, "user").is_empty() && by(&o, "target") == "unknown");
}
