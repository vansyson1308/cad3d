//! LightDock projects and light traces over the server's own door. Expected volumes and distances
//! are worked out here from the figures.

mod common;

use std::path::Path;
use std::sync::Arc;

use common::{Dir, FullDisk, Got, Running};
use lightdock::package::verify;
use lightdock::spec::sha256_hex;
use plate_studio::kernel::Springrep;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const HYSTERESIS: &str =
    include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-40-60.json");
const SINGLE: &str =
    include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-50-50.json");
const HOLD: &str = include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-hold.json");

struct Agent<'a>(&'a Running, String);

impl<'a> Agent<'a> {
    fn new(s: &'a Running) -> Agent<'a> {
        let got = say(s, "docks", json!({ "name": "Đèn báo" }));
        assert_eq!(got.status, 201, "{}", String::from_utf8_lossy(&got.body));
        let id = got.json()["id"].as_str().expect("an id").to_string();
        assert!(id.starts_with("d-"));
        Agent(s, id)
    }

    fn post(&self, what: &str, body: Value) -> Got {
        say(self.0, &format!("docks/{}/{what}", self.1), body)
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
        self.0.get(&format!("/api/docks/{}", self.1)).json()
    }

    fn propose(&self, version: u64, set: Value) -> Value {
        self.ok("propose", json!({ "version": version, "set": set }))
    }

    fn apply(&self, p: &Value) -> Value {
        let p = &p["proposal"];
        self.ok(
            "apply",
            json!({ "proposal": p["id"], "version": p["baseVersion"] }),
        )
    }
}

fn say(s: &Running, path: &str, body: Value) -> Got {
    s.program("mcp:thử", "1", "POST", path, &body)
}

fn faults(evaluation: &Value) -> Vec<(String, Value, f64)> {
    let all = evaluation["findings"].as_array().expect("a list");
    all.iter()
        .filter(|f| f["severity"] != "caution")
        .map(|f| {
            let code = f["code"].as_str().expect("a code").to_string();
            let value = f["value"].as_f64().unwrap_or(f64::NAN);
            (code, f["elements"].clone(), value)
        })
        .collect()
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

#[test]
fn a_covered_plug_is_put_forward_found_put_right_saved_and_packed() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let before = files(&dir.0.join("docks"));

    // The opening is made 8 wide for a plug of 12: 2 on each side, 8 high, through 2.4 of wall.
    let q = a.propose(1, json!({ "opening.width": 8 }));
    assert_eq!(q["proposal"]["status"], "breaksRules");
    let found = faults(&q["evaluation"]);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].0.as_str(), &found[0].1),
        ("interference", &json!(["base", "plug"]))
    );
    assert!((found[0].2 - 2.0 * 2.0 * 8.0 * 2.4).abs() < 1e-6);
    assert_eq!(files(&dir.0.join("docks")), before, "it wrote something");

    // The user may apply it and even keep it, and it still does not go out.
    let now = a.apply(&q);
    assert_eq!(
        (&now["version"], &now["undo"]),
        (&json!(2), &json!(["Lỗ đầu cắm, rộng = 8"]))
    );
    let hash = now["contentHash"].clone();
    let freeze = |name: &str, version: &Value, hash: &Value| {
        a.ok(
            "revisions",
            json!({ "version": version, "name": name, "contentHash": hash }),
        )
    };
    let r1 = freeze("Cửa hẹp", &now["version"], &hash);
    assert_eq!(r1["saved"], json!({ "revision": "R1", "already": false }));
    assert_eq!(r1["revisions"][0]["status"], "breaksRules");
    let pack =
        |r: &str, hash: &Value| a.post("export", json!({ "revision": r, "contentHash": hash }));
    let got = pack("R1", &hash);
    assert_eq!((got.status, got.code().as_str()), (422, "blocked"));
    assert_eq!(got.json()["error"]["findings"][0]["code"], "interference");

    let q = a.propose(3, json!({ "opening.width": 14 }));
    assert_eq!(q["proposal"]["status"], "meetsRules");
    assert_eq!(faults(&q["evaluation"]), []);
    let now = a.apply(&q);
    let hash = now["contentHash"].clone();
    freeze("Cửa rộng", &now["version"], &hash);
    let zip = pack("R2", &hash);
    assert_eq!(zip.status, 200);
    let name = zip.header("Content-Disposition").expect("a name");
    assert!(name.contains("Den-bao_R2.zip"), "{name}");
    let back = verify(&zip.body, &Ctx::new()).expect("a whole package");
    assert_eq!(back.saved.content_hash, hash.as_str().expect("a code"));
    // Packed again it is the same file, and the project lists one export.
    assert_eq!(pack("R2", &hash).body, zip.body);
    assert_eq!(a.now()["exports"].as_array().expect("a list").len(), 1);

    // R1 is as it was.
    let old = a.ok("evaluate", json!({ "revision": "R1" }));
    assert_eq!(old["status"], "breaksRules");
    assert_eq!(old["spec"]["opening"]["width"], 8.0);
    let change = a.ok("compare", json!({ "from": "R1", "to": "R2" }));
    assert_eq!(change["changes"][0]["path"], "opening.width");
    assert_eq!(change["changes"].as_array().expect("a list").len(), 1);
}

/// The same call from three programs in the same moment: one of them makes the thing, and the others
/// are given it.
#[test]
fn the_same_call_made_at_once_makes_one_revision_and_one_export() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let now = a.now();
    let at_once = |what: &str, body: Value| -> Vec<Got> {
        let path = format!("docks/{}/{what}", a.1);
        std::thread::scope(|scope| {
            let one = |k| {
                let (path, body) = (path.clone(), body.clone());
                let s = &s;
                scope
                    .spawn(move || s.program("mcp:thử", &format!("cùng-{k}"), "POST", &path, &body))
            };
            let all = ["1", "2", "3"].map(one);
            all.map(|t| t.join().expect("an answer")).into()
        })
    };
    let hash = now["contentHash"].clone();
    let freeze = json!({ "version": now["version"], "name": "Cùng lúc", "contentHash": hash });
    let got = at_once("revisions", freeze);
    let made = got.iter().filter(|g| g.status == 201).count();
    let said = got
        .iter()
        .map(|g| String::from_utf8_lossy(&g.body))
        .collect::<Vec<_>>();
    assert_eq!(made, 1, "{said:?}");
    for g in &got {
        assert!(g.status < 300 && g.json()["saved"]["revision"] == "R1");
    }
    let now = a.now();
    assert_eq!(now["revisions"].as_array().map(Vec::len), Some(1));

    let got = at_once("export", json!({ "revision": "R1", "contentHash": hash }));
    for g in &got {
        assert_eq!((g.status, &g.body), (200, &got[0].body));
    }
    let later = a.now();
    assert_eq!(later["exports"].as_array().map(Vec::len), Some(1));
    let version = |v: &Value| v["version"].as_u64().expect("a version");
    assert_eq!(version(&later), version(&now) + 1);
}

#[test]
fn a_dock_follows_the_same_rules_as_a_plate() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    // Started twice, it is one project; under the same name with other figures, none.
    let again = say(&s, "docks", json!({ "name": "Đèn báo" }));
    assert_eq!(
        (again.status, &again.json()["already"]),
        (200, &json!(true))
    );
    assert_eq!(again.json()["id"], a.1);
    let other = say(
        &s,
        "docks",
        json!({ "name": "Đèn báo", "set": { "shell.width": 90 } }),
    );
    assert_eq!((other.status, other.code().as_str()), (409, "nameTaken"));

    // What is held.
    for (set, held) in [
        (json!({ "board.length": 50 }), "components"),
        (json!({ "sensor.x": 12 }), "components"),
        (json!({ "rules.minClearance": 0.4 }), "rules"),
    ] {
        let body = json!({ "version": 1, "set": set });
        let got = a.post("propose", body);
        assert_eq!((got.status, got.code().as_str()), (423, "locked"), "{set}");
        assert_eq!(got.json()["error"]["locked"], json!([held]));
        let body = json!({ "version": 1, "set": set, "unlock": [held] });
        let q = a.ok("propose", body);
        assert_eq!(q["proposal"]["opened"], json!([held]));
    }
    for (set, code) in [
        (json!({ "locks.components": false }), "locksAreTheUsers"),
        (json!({ "measured.board": true }), "measuredIsTheUsers"),
        (json!({ "shell.heigth": 30 }), "refused"),
        (json!({ "shell.height": "30" }), "refused"),
        (json!({ "shell.height": -1 }), "badFigures"),
        (json!({ "shell.height": 26 }), "noChange"),
    ] {
        let got = a.refused("propose", json!({ "version": 1, "set": set }));
        assert_eq!(got, (422, code.into()), "{set}");
    }

    // One version of one project.
    let q = a.propose(1, json!({ "shell.height": 30 }));
    let second = say(&s, "docks", json!({ "name": "Khác" })).json();
    let b = Agent(&s, second["id"].as_str().expect("an id").into());
    let body = json!({ "proposal": q["proposal"]["id"], "version": 1 });
    assert_eq!(
        b.refused("apply", body.clone()),
        (409, "wrongProject".into())
    );
    let late = json!({ "proposal": q["proposal"]["id"], "version": 2 });
    assert_eq!(a.refused("apply", late), (409, "wrongVersion".into()));

    // The page writes in between, in the same two steps.
    let page = |what: &str, body: Value| s.post(&format!("/api/docks/{}/{what}", a.1), &body);
    let own = page(
        "propose",
        json!({ "version": 1, "set": { "shell.width": 84 } }),
    )
    .json();
    let own = &own["proposal"];
    let done = page("apply", json!({ "proposal": own["id"], "version": 1 }));
    assert_eq!(done.status, 200);
    let got = a.post("apply", body);
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    let error = &got.json()["error"];
    assert_eq!(
        (&error["current"], &error["last"]["by"]),
        (&json!(2), &json!("browser"))
    );
    assert_eq!(a.now()["draft"]["spec"]["shell"]["height"], 26.0);

    // The user marks a part as measured and lets the rules be others, both only on the page.
    let set = json!({ "measured.board": true, "rules.minClearance": 0.4, "locks.footprint": true });
    let own = page("propose", json!({ "version": 2, "set": set })).json();
    let own = &own["proposal"];
    assert_eq!(
        page("apply", json!({ "proposal": own["id"], "version": 2 })).status,
        200
    );
    let shut = json!({ "version": 3, "set": { "shell.width": 80 } });
    assert_eq!(a.refused("propose", shut), (423, "locked".into()));

    // Back and forward again.
    let back = a.ok("step", json!({ "version": 3 }));
    assert_eq!(back["draft"]["spec"]["measured"]["board"], false);
    // The user's lock is no step for a program to take back.
    assert_eq!(back["draft"]["locks"]["footprint"], true);
    let on = a.ok("step", json!({ "version": 4, "forward": true }));
    assert_eq!(on["draft"]["spec"]["measured"]["board"], true);
    assert_eq!(on["draft"]["locks"]["footprint"], true);
    assert_eq!(
        (on["undo"].as_array().map(Vec::len), &on["redo"]),
        (Some(2), &json!([]))
    );
}

#[test]
fn a_revision_is_no_way_round_what_the_user_holds_or_measured() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let page = |set: Value| {
        let version = a.now()["version"].clone();
        let at = format!("/api/docks/{}", a.1);
        let own = s.post(
            &format!("{at}/propose"),
            &json!({ "version": version, "set": set }),
        );
        assert_eq!(own.status, 200, "{}", own.json());
        let body = json!({ "proposal": own.json()["proposal"]["id"], "version": version });
        let done = s.post(&format!("{at}/apply"), &body);
        assert_eq!(done.status, 200, "{}", done.json());
        done.json()
    };
    // R1: the parts let go of, the board measured, 0.4 between the parts. Since then the user has
    // found the board to be longer, unmeasured as yet, asked for more, and locked the parts.
    let now = page(
        json!({ "locks.components": false, "measured.board": true, "rules.minClearance": 0.4 }),
    );
    let body = json!({
        "version": now["version"], "name": "mở", "contentHash": now["contentHash"],
    });
    assert_eq!(a.ok("revisions", body)["saved"]["revision"], "R1");
    let now = page(json!({
        "locks.components": true,
        "measured.board": false,
        "board.length": 44,
        "rules.minClearance": 0.6,
    }));
    let version = now["version"].clone();
    let all = json!(["rules", "components"]);
    let got = a.post("propose", json!({ "version": version, "from": "R1" }));
    assert_eq!((got.status, got.code().as_str()), (423, "locked"));
    assert_eq!(got.json()["error"]["locked"], all);
    let got = a.post(
        "propose",
        json!({ "version": version, "from": "R1", "set": { "board.length": 30 } }),
    );
    assert_eq!(got.json()["error"]["locked"], all);
    // With the user's word it goes back, but for the lock and the mark.
    let body = json!({ "version": version, "from": "R1", "unlock": all });
    let now = a.apply(&a.ok("propose", body));
    let draft = &now["draft"];
    assert_eq!(draft["spec"]["board"]["length"], 45.0);
    assert_eq!(draft["locks"]["components"], true);
    assert_eq!(draft["spec"]["measured"]["board"], false);

    // The user measures the board and the plug. A program that is let change the board makes it an
    // illustration again, and only it.
    let now = page(json!({ "measured.board": true, "measured.plug": true }));
    let q = a.ok(
        "propose",
        json!({ "version": now["version"], "set": { "board.length": 43 }, "unlock": ["components"] }),
    );
    let now = a.apply(&q);
    let measured = &now["draft"]["spec"]["measured"];
    assert_eq!(
        (&measured["board"], &measured["plug"]),
        (&json!(false), &json!(true))
    );
    let codes = now["evaluation"]["findings"].to_string();
    assert!(
        codes.contains("Kích thước bo mạch, LED, cảm biến"),
        "{codes}"
    );
}

#[test]
fn a_dock_is_there_after_a_restart_and_an_altered_revision_is_not_opened() {
    let dir = Dir::new();
    let id = {
        let s = Running::plain(&dir);
        let a = Agent::new(&s);
        let now = a.now();
        a.ok(
            "revisions",
            json!({ "version": 1, "name": "Đầu", "contentHash": now["contentHash"] }),
        );
        a.1
    };
    {
        let s = Running::plain(&dir);
        let f = s.get(&format!("/api/docks/{id}")).json();
        assert_eq!(
            (&f["version"], &f["revisions"][0]["id"]),
            (&json!(2), &json!("R1"))
        );
        assert_eq!(f["evaluation"]["status"], "meetsRules");
    }
    let path = dir.0.join("docks").join(format!("{id}.json"));
    let text = std::fs::read_to_string(&path).expect("the file");
    let at = text.find("\"revisions\"").expect("revisions");
    let (head, tail) = text.split_at(at);
    let bad = format!(
        "{head}{}",
        tail.replacen("\"height\": 26.0", "\"height\": 27.0", 1)
    );
    assert_ne!(bad, text);
    std::fs::write(&path, bad).expect("written");
    let s = Running::plain(&dir);
    let got = s.get(&format!("/api/docks/{id}"));
    assert_eq!((got.status, got.code().as_str()), (422, "damaged"));
    let list = s.get("/api/docks").json();
    assert!(list["docks"][0]["problem"].is_string());
}

#[test]
fn a_trace_is_kept_once_byte_for_byte_and_only_if_it_keeps_the_contract() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let bring = |text: &str| say(&s, "traces", json!({ "text": text }));
    let got = bring(HYSTERESIS);
    assert_eq!(got.status, 201);
    let t = got.json();
    let code = sha256_hex(HYSTERESIS.as_bytes());
    assert_eq!(
        (&t["sha256"], &t["id"]),
        (&json!(code), &json!(format!("t-{}", &code[..16])))
    );
    assert_eq!(
        (&t["label"], &t["changes"]),
        (&json!("Dữ liệu thử"), &json!(2))
    );
    assert_eq!(
        (
            bring(HYSTERESIS).status,
            &bring(HYSTERESIS).json()["already"]
        ),
        (200, &json!(true))
    );
    let kept = files(&dir.0.join("traces"));
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].1, HYSTERESIS.as_bytes());

    let bad = HYSTERESIS.replace("\"version\":1", "\"version\":2");
    assert_eq!(
        (bring(&bad).status, bring(&bad).code().as_str()),
        (422, "traceVersion")
    );
    let with = |sha: &str| say(&s, "traces", json!({ "text": SINGLE, "sha256": sha }));
    assert_eq!(
        (with(&code).status, with(&code).code().as_str()),
        (422, "traceAltered")
    );
    assert_eq!(files(&dir.0.join("traces")).len(), 1);
    assert_eq!(with(&sha256_hex(SINGLE.as_bytes())).status, 201);
    // Pasted without the line break at its end, the checksum still tells which file it is; one
    // figure more or less is another matter.
    let pasted = SINGLE.trim_end();
    assert_ne!(pasted, SINGLE);
    let sent = |text: &str| {
        let code = sha256_hex(SINGLE.as_bytes());
        say(&s, "traces", json!({ "text": text, "sha256": code }))
    };
    let got = sent(pasted);
    assert_eq!((got.status, &got.json()["already"]), (200, &json!(true)));
    let other = pasted.replace("[80,49", "[80,48");
    assert_eq!(
        (sent(&other).status, sent(&format!("{pasted} ")).status),
        (422, 422)
    );

    // Altered on disk, it is not played.
    let path = dir.0.join("traces").join(&kept[0].0);
    std::fs::write(&path, HYSTERESIS.replace("[80,49", "[80,50")).expect("written");
    let got = s.get(&format!("/api/traces/t-{}", &code[..16]));
    assert_eq!((got.status, got.code().as_str()), (422, "damaged"));
    // Brought in again, it is whole again.
    assert_eq!(bring(HYSTERESIS).status, 201);
    assert_eq!(s.get(&format!("/api/traces/t-{}", &code[..16])).status, 200);
    assert_eq!(
        s.get("/api/traces").json()["traces"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    for id in ["t-0000000000000000", "../app", "t-..%2f"] {
        assert_eq!(s.get(&format!("/api/traces/{id}")).status, 404, "{id}");
    }
}

#[test]
fn playing_a_trace_shows_its_outputs_and_writes_nothing() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let bring = |text: &str| {
        let t = say(&s, "traces", json!({ "text": text })).json();
        t["id"].as_str().expect("an id").to_string()
    };
    let (one, two, short) = (bring(HYSTERESIS), bring(SINGLE), bring(HOLD));
    let now = a.now();
    a.ok(
        "revisions",
        json!({ "version": 1, "name": "Đầu", "contentHash": now["contentHash"] }),
    );
    let was = files(&dir.0.join("docks"));
    let pack = || {
        let body = json!({ "revision": "R1", "contentHash": now["contentHash"] });
        a.post("export", body).body
    };

    let frame = |trace: &str, sample: usize| {
        a.ok("frame", json!({ "trace": trace, "sample": sample, "views": ["iso"], "width": 480, "height": 420 }))
    };
    let seen: Vec<Value> = [1, 6, 11].map(|n| frame(&one, n)).to_vec();
    let on: Vec<&Value> = seen.iter().map(|f| &f["led"]["on"]).collect();
    assert_eq!(on, [&json!(false), &json!(true), &json!(false)]);
    for f in &seen {
        assert_eq!(f["label"], "Dữ liệu thử");
        assert_eq!(f["contentHash"], now["contentHash"]);
        assert_eq!(
            (&f["led"]["element"], &f["led"]["signal"]),
            (&json!("status_led"), &json!("PB5"))
        );
    }
    // The same reading and the same output, and yet another sample: the two pictures differ in
    // what they say. With the LED on, the picture is another again.
    let code = |f: &Value| f["pictures"][0]["sha256"].clone();
    assert_ne!(code(&seen[0]), code(&seen[1]));
    assert_eq!(code(&frame(&one, 6)), code(&seen[1]));

    let both = |a_: &str, b: &str| {
        a.post(
            "frame",
            json!({ "trace": a_, "sample": 7, "compareWith": b }),
        )
    };
    let c = both(&one, &two).json();
    assert_eq!(c["comparedWith"]["changes"], json!([2, 10]));
    assert_eq!(c["comparedWith"]["differ"], json!([2, 4, 7, 9]));
    assert_eq!(
        (&c["frame"]["output"], &c["comparedWith"]["frame"]["output"]),
        (&json!(1), &json!(0))
    );
    assert!(c["pictures"].is_null());
    assert_eq!(
        (
            both(&one, &short).status,
            both(&one, &short).code().as_str()
        ),
        (422, "differentSamples")
    );
    for n in [0, 12] {
        assert_eq!(
            a.refused("frame", json!({ "trace": one, "sample": n })),
            (422, "noSample".into())
        );
    }
    assert_eq!(
        files(&dir.0.join("docks")),
        was,
        "playing wrote to the project"
    );
    // The package is the same before and after another round of it.
    let first = pack();
    frame(&two, 2);
    assert_eq!(pack(), first);
}

#[test]
fn pictures_and_meshes_are_of_the_figures_asked_for_or_there_are_none() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    let look = |more: Value| {
        let mut b = json!({ "views": ["front"], "width": 480, "height": 420 });
        b.as_object_mut()
            .expect("one")
            .extend(more.as_object().expect("one").clone());
        a.post("preview", b)
    };
    let draft = look(json!({})).json();
    let cut = look(json!({ "cut": { "axis": "y", "at": 0 }, "ghost": ["lid"] })).json();
    assert_ne!(draft["pictures"][0]["sha256"], cut["pictures"][0]["sha256"]);
    assert_eq!(draft["contentHash"], cut["contentHash"]);
    let got = look(json!({ "ghost": ["door"] }));
    assert_eq!((got.status, got.code().as_str()), (400, "badRequest"));
    // The base is too short for the lid's lip: there is nothing to show, and nothing is shown.
    let q = a.propose(1, json!({ "shell.height": 6 }));
    assert_eq!(q["proposal"]["status"], "noShape");
    let got = look(json!({ "proposal": q["proposal"]["id"] }));
    assert_eq!((got.status, got.code().as_str()), (422, "noShape"));

    let m = a.ok("look", json!({}));
    let parts = m["meshes"].as_object().expect("the parts");
    assert_eq!(parts.len(), 6);
    assert!(m["shared"].as_array().expect("a list").is_empty());
    let q = a.propose(1, json!({ "opening.width": 8 }));
    let m = a.ok("look", json!({ "proposal": q["proposal"]["id"] }));
    // Two strips of wall in the plug's way, drawn as the solids the kernel cut out.
    assert_eq!(m["shared"].as_array().map(Vec::len), Some(1));
    let b = a.ok("evaluate", json!({ "build": true }));
    assert_eq!(b["stepReadBack"]["assembly"]["solids"], 6);
}

#[test]
fn a_post_that_only_touches_the_wall_is_named_before_anything_is_made() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::new(&s);
    // The right posts end at 14 + 22.5 = 36.5, where the room of a base 77.8 wide does.
    let q = a.propose(1, json!({ "shell.width": 77.8 }));
    assert_eq!(q["proposal"]["status"], "noShape");
    let of = json!({ "proposal": q["proposal"]["id"] });
    let seen = a.ok("evaluate", of.clone());
    let all = seen["evaluation"]["findings"].as_array().expect("findings");
    let named: Vec<&Value> = all.iter().map(|f| &f["feature"]).collect();
    assert_eq!(named, ["post.NE", "post.SE"]);
    assert_eq!(all[0]["title"], "Trụ đỡ NE vừa chạm thành phải");
    assert_eq!(all[0]["elements"], json!(["base"]));
    assert_eq!(all[0]["figures"], json!(["mount.x", "shell.width"]));
    // Asked to make it, the answer is the same finding and not an error of the kernel's.
    let mut build = of.clone();
    build["build"] = json!(true);
    let got = a.post("evaluate", build);
    assert_eq!((got.status, got.code().as_str()), (422, "noShape"));
    let why = &got.json()["error"];
    assert_eq!(why["findings"][0]["feature"], "post.NE", "{why}");
    // It is told what to change, and the draft is as it was.
    let to = "dời bo mạch sang trái ít nhất 0,5 mm (“Tâm bo mạch, X” tối đa 13,5)";
    assert!(why["message"].as_str().expect("words").contains(to));
    assert_eq!(a.now()["draft"]["spec"]["shell"]["width"], 80.0);
    // Half a millimetre to the left it stands.
    let q = a.propose(1, json!({ "shell.width": 77.8, "mount.x": 13.5 }));
    assert_ne!(q["proposal"]["status"], "noShape");
}

#[test]
fn a_full_disk_leaves_docks_and_traces_as_they_were() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let disk = Box::new(FullDisk(Arc::clone(&full)));
    let s = Running::start(&dir, Arc::new(Springrep), disk);
    let a = Agent::new(&s);
    let q = a.propose(1, json!({ "shell.height": 30 }));
    let body = json!({ "proposal": q["proposal"]["id"], "version": 1 });
    let was = files(&dir.0.join("docks"));
    full.store(true, Ordering::SeqCst);
    assert_eq!(a.refused("apply", body.clone()), (507, "diskFull".into()));
    let got = say(&s, "traces", json!({ "text": HOLD }));
    assert_eq!((got.status, got.code().as_str()), (507, "diskFull"));
    assert_eq!(files(&dir.0.join("docks")), was);
    assert!(files(&dir.0.join("traces")).is_empty());
    full.store(false, Ordering::SeqCst);
    assert_eq!(a.ok("apply", body)["version"], 2);
    assert_eq!(say(&s, "traces", json!({ "text": HOLD })).status, 201);
}
