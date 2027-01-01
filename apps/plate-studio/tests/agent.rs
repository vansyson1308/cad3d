//! What a program with the key may do: put a change forward, look at it, and have exactly that one
//! made. Expected distances are worked out here from the plate's own figures.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Dir, FullDisk, Got, Panics, Running, Waits};
use plate_studio::kernel::Springrep;
use plate_studio::package::verify;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const SOON: Duration = Duration::from_secs(60);

/// The gap between a hole of A and the nearest of B once B's pitch is 66: their centres lie half
/// the difference of the pitches apart each way, and the radii are 4 and 3.
fn worst_gap() -> f64 {
    let (dx, dy) = ((80.0 - 66.0) / 2.0, (50.0 - 40.0) / 2.0);
    f64::hypot(dx, dy) - 4.0 - 3.0
}

struct Agent<'a> {
    s: &'a Running,
    id: String,
}

impl<'a> Agent<'a> {
    fn on(s: &'a Running) -> Agent<'a> {
        let id = s.only_project()["id"].as_str().expect("an id").to_string();
        Agent { s, id }
    }

    fn post(&self, what: &str, body: Value) -> Got {
        let path = format!("projects/{}/{what}", self.id);
        self.s.program("mcp:thử", "1", "POST", &path, &body)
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
        self.s.get(&format!("/api/projects/{}", self.id)).json()
    }

    fn propose(&self, version: u64, set: Value) -> Value {
        self.ok("propose", json!({ "version": version, "set": set }))["proposal"].clone()
    }

    fn apply(&self, p: &Value) -> Value {
        self.ok(
            "apply",
            json!({ "proposal": p["id"], "version": p["baseVersion"] }),
        )
    }
}

fn steps(p: &Value, way: &str) -> usize {
    p["history"][way].as_array().expect("steps").len()
}

#[test]
fn a_program_shows_the_key_and_the_page_never_can() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let host = format!("Host: 127.0.0.1:{}", s.port);
    let origin = format!("Origin: http://127.0.0.1:{}", s.port);
    let ask = |more: &[&str]| {
        let head: Vec<&str> = [host.as_str()].into_iter().chain(more.to_vec()).collect();
        let got = s.raw("GET /api/client/projects", &head, b"");
        (got.status, String::from_utf8_lossy(&got.body).into_owned())
    };
    let right = format!("Authorization: Bearer {}", s.key);
    assert_eq!(ask(&[&right]).0, 200);
    // One character off, cut short, twice, of another kind, or none.
    let last = if s.key.ends_with('0') { '1' } else { '0' };
    let off = format!("Authorization: Bearer {}{last}", &s.key[..63]);
    let short = format!("Authorization: Bearer {}", &s.key[..63]);
    let bare = format!("Authorization: {}", s.key);
    for head in [&[off.as_str()][..], &[&short], &[&bare], &[], &[&origin]] {
        let (status, said) = ask(head);
        assert_eq!(status, 401, "{head:?}");
        assert!(!said.contains(&s.key[..16]), "the refusal shows the key");
    }
    assert_eq!(ask(&[&right, &right]).0, 400);
    // The key does not stand in for the rules about hosts and origins.
    assert_eq!(ask(&[&right, "Origin: http://evil.example"]).0, 403);
    // Nothing the page can read holds it.
    for path in ["/api/meta", "/", "/app.js", "/app.key", "/api/projects"] {
        let body = s.get(path).body;
        assert!(!String::from_utf8_lossy(&body).contains(&s.key), "{path}");
    }
    // Two programs opened after each other have different ones.
    let other = Dir::new();
    assert_ne!(Running::plain(&other).key, s.key);
}

#[test]
fn a_proposal_changes_nothing_until_it_is_applied_and_then_is_one_step_back() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let before = std::fs::read(&dir.projects()[0]).expect("the file");
    let was = a.now();

    let got = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.pitchX": 66 }, "unlock": ["b_pattern"] }),
    );
    let p = &got["proposal"];
    assert_eq!(p["baseVersion"], 1);
    assert_eq!(p["status"], "breaksRules");
    assert_eq!(p["opened"], json!(["b_pattern"]));
    let holes: Vec<&str> = p["holes"]
        .as_array()
        .expect("holes")
        .iter()
        .map(|h| h["id"].as_str().expect("an id"))
        .collect();
    assert_eq!(holes, ["B.NE", "B.NW", "B.SW", "B.SE"]);
    assert_eq!(p["unchangedHoles"], json!(["A.NE", "A.NW", "A.SW", "A.SE"]));
    let faults: Vec<f64> = got["evaluation"]["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|f| f["severity"] == "rule")
        .map(|f| f["value"].as_f64().expect("a figure"))
        .collect();
    assert_eq!(faults.len(), 4);
    assert!(faults.iter().all(|v| (v - worst_gap()).abs() < 1e-12));
    assert_eq!(std::fs::read(&dir.projects()[0]).expect("it"), before);
    // Put forward again, it is the same one.
    let again = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.pitchX": 66.0 }, "unlock": ["b_pattern"] }),
    );
    assert_eq!(again["proposal"]["id"], p["id"]);

    let done = a.apply(p);
    assert_eq!(done["applied"]["version"], 2);
    let now = a.now();
    let mut want = was["project"]["draft"].clone();
    want["spec"]["b"]["pitchX"] = json!(66.0);
    assert_eq!(now["project"]["draft"], want);
    assert_eq!(steps(&now, "undo"), 1);
    let entry = now["log"].as_array().expect("a list").last().expect("one");
    assert_eq!(entry["by"], "mcp:thử");
    assert_eq!(entry["key"], p["id"]);
    assert!(entry["what"].as_str().expect("words").contains("được phép"));

    // Said twice, as when an answer was lost: it was done, and is not done again.
    let twice = a.apply(p);
    assert_eq!(twice["applied"]["already"], true);
    assert_eq!((&twice["version"], steps(&twice, "undo")), (&json!(2), 1));

    let back = a.ok("step", json!({ "version": 2 }));
    assert_eq!(back["project"]["draft"], was["project"]["draft"]);
    assert_eq!((steps(&back, "undo"), steps(&back, "redo")), (0, 1));
}

#[test]
fn what_is_held_stays_unless_the_user_let_it_go() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    for (set, held) in [
        (json!({ "a.centerX": 1 }), "a_pattern"),
        (json!({ "b.pitchX": 61 }), "b_pattern"),
        (json!({ "b.rotation": 90 }), "b_rotation"),
        (json!({ "plate.width": 130 }), "plate_size"),
        (json!({ "plate.thickness": 9 }), "thickness"),
        (json!({ "rules.minHoleGap": 1 }), "rules"),
    ] {
        let got = a.post("propose", json!({ "version": 1, "set": set }));
        assert_eq!((got.status, got.code().as_str()), (423, "locked"), "{set}");
        assert_eq!(got.json()["error"]["locked"], json!([held]));
        let got = a.post(
            "propose",
            json!({ "version": 1, "set": set, "unlock": [held] }),
        );
        assert_eq!(got.status, 200, "{set}");
    }
    // A program cannot open the lock itself, nor by the way of another word.
    assert_eq!(
        a.refused(
            "propose",
            json!({ "version": 1, "set": { "locks.bRotation": false } })
        ),
        (422, "locksAreTheUsers".into())
    );
    assert_eq!(
        a.refused(
            "propose",
            json!({ "version": 1, "set": {}, "unlock": ["everything"] })
        )
        .0,
        400
    );
    // The user opens it on the page, and then no word is needed.
    let mut p = a.now();
    p["project"]["draft"]["locks"]["bRotation"] = json!(false);
    let body =
        json!({ "version": 1, "draft": p["project"]["draft"], "history": p["history"].clone() });
    let path = format!("/api/projects/{}/draft", a.id);
    assert_eq!(s.send("PUT", &path, &body).status, 200);
    let turned = a.propose(2, json!({ "b.rotation": 90 }));
    assert_eq!(turned["opened"], json!([]));
}

#[test]
fn a_proposal_is_for_one_version_of_one_project() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let q = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.rotation": 90 }, "unlock": ["b_rotation"] }),
    )["proposal"]
        .clone();
    let other = s.post("/api/projects", &json!({ "kind": "blank", "name": "Khác" }));
    let b = Agent {
        s: &s,
        id: other.json()["id"].as_str().expect("an id").into(),
    };
    let body = json!({ "proposal": q["id"], "version": 1 });
    assert_eq!(
        b.refused("apply", body.clone()),
        (409, "wrongProject".into())
    );
    assert_eq!(
        b.refused(
            "preview",
            json!({ "proposal": q["id"], "views": ["top"], "width": 400, "height": 300 })
        ),
        (404, "proposalGone".into())
    );
    assert_eq!(
        a.refused("apply", json!({ "proposal": q["id"], "version": 2 })),
        (409, "wrongVersion".into())
    );
    assert_eq!(
        a.refused(
            "apply",
            json!({ "proposal": "q-0000000000000000", "version": 1 })
        ),
        (404, "proposalGone".into())
    );

    // The page writes between the two: the page's change stays, and the caller is told whose it is.
    let mut p = a.now();
    p["project"]["draft"]["note"] = json!("đang hỏi khách");
    let put = json!({ "version": 1, "draft": p["project"]["draft"], "history": p["history"] });
    let path = format!("/api/projects/{}/draft", a.id);
    assert_eq!(s.send("PUT", &path, &put).status, 200);
    let got = a.post("apply", body);
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    let error = &got.json()["error"];
    assert_eq!(
        (&error["current"], &error["last"]["by"]),
        (&json!(2), &json!("browser"))
    );
    assert_eq!(a.now()["project"]["draft"]["note"], "đang hỏi khách");
    assert_eq!(a.now()["project"]["draft"]["spec"]["b"]["rotation"], 0);
    assert_eq!(
        a.refused(
            "propose",
            json!({ "version": 1, "set": { "plate.width": 1 } })
        ),
        (409, "conflict".into())
    );
}

#[test]
fn figures_that_make_no_plate_are_not_put_forward() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let all = json!([
        "a_pattern",
        "b_pattern",
        "b_rotation",
        "thickness",
        "plate_size",
        "rules"
    ]);
    for (set, code) in [
        (json!({ "b.pitchx": 70 }), "refused"),
        (json!({ "b.pitchX": "70" }), "refused"),
        (json!({ "b.pitchX": -1 }), "badFigures"),
        (json!({ "b.rotation": 45 }), "badFigures"),
        (json!({ "plate.thickness": 1e9 }), "badFigures"),
        (json!({ "a.rotation": 0 }), "noChange"),
        (json!({}), "noChange"),
    ] {
        let got = a.refused(
            "propose",
            json!({ "version": 1, "set": set, "unlock": all }),
        );
        assert_eq!(got, (422, code.into()), "{set}");
    }
    // Nobody gave the sample's figures. To name one at the value it has is to give it.
    let given = json!({ "version": 1, "set": { "a.pitchX": 80 }, "unlock": all });
    assert_eq!(a.ok("propose", given)["proposal"]["status"], "meetsRules");
    // Holes that run into each other can be put forward, since that is what the user may want to
    // see, but there is no solid to show.
    let q = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.pitchX": 80, "b.pitchY": 50 }, "unlock": all }),
    );
    assert_eq!(q["proposal"]["status"], "noShape");
    let look =
        json!({ "proposal": q["proposal"]["id"], "views": ["top"], "width": 400, "height": 300 });
    assert_eq!(a.refused("preview", look), (422, "noShape".into()));
}

#[test]
fn a_picture_is_of_the_plate_asked_for_and_says_so_itself() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let q = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.pitchX": 66 }, "unlock": ["b_pattern"] }),
    )["proposal"]
        .clone();
    let look = |more: Value| {
        let mut b = json!({ "views": ["top", "iso"], "width": 640, "height": 520 });
        for (k, v) in more.as_object().expect("an object") {
            b[k] = v.clone();
        }
        a.ok("preview", b)
    };
    let (r1, new) = (
        look(json!({ "revision": "R1" })),
        look(json!({ "proposal": q["id"] })),
    );
    assert_eq!(new["contentHash"], q["contentHash"]);
    assert_ne!(new["contentHash"], r1["contentHash"]);
    let views: Vec<&str> = new["pictures"]
        .as_array()
        .expect("pictures")
        .iter()
        .map(|p| p["view"].as_str().expect("a view"))
        .collect();
    assert_eq!(views, ["top", "iso"]);
    for (made, of) in [(&r1, "REVISION R1"), (&new, "PROPOSAL")] {
        for p in made["pictures"].as_array().expect("pictures") {
            let png = from_base64(p["png"].as_str().expect("a picture"));
            let tags = tags(&png);
            let tag = |k: &str| tags.iter().find(|t| t.0 == k).map(|t| t.1.as_str());
            assert_eq!(tag("contentHash"), made["contentHash"].as_str());
            assert!(tag("Title").expect("a title").contains(of));
            assert_eq!(p["sha256"], plate_studio::model::sha256_hex(&png));
        }
        let legend = made["legend"].to_string();
        assert!(legend.contains("PLATE 120 × 80 × 8 MM"), "{legend}");
    }
    assert!(
        new["legend"]
            .to_string()
            .contains("BREAKS THE RULES IN 4 PLACES, WORST 1.6")
    );
    assert!(r1["legend"].to_string().contains("NOT A CERTIFICATE"));
    // Nothing falls back to another plate, and too much is not asked for at once.
    let few = |b: Value| a.refused("preview", b);
    assert_eq!(
        few(json!({ "revision": "R9", "views": ["top"], "width": 400, "height": 300 })).0,
        404
    );
    assert_eq!(
        few(json!({ "views": [], "width": 400, "height": 300 })).0,
        400
    );
}

#[test]
fn without_a_renderer_there_is_an_error_and_no_older_picture() {
    let dir = Dir::new();
    let s = Running::start(
        &dir,
        Arc::new(Panics),
        Box::new(plate_studio::store::RealDisk),
    );
    let a = Agent::on(&s);
    let got = a.post(
        "preview",
        json!({ "views": ["top"], "width": 400, "height": 300 }),
    );
    assert_eq!((got.status, got.code().as_str()), (422, "buildFailed"));
    assert!(got.json().get("pictures").is_none());
}

#[test]
fn asked_twice_a_project_a_revision_and_a_package_are_made_once() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let begin = |set: Value| {
        s.program(
            "mcp:thử",
            "1",
            "POST",
            "projects",
            &json!({ "name": "Gá R1", "set": set }),
        )
    };
    let first = begin(json!({ "plate.width": 200 }));
    assert_eq!(first.status, 201);
    let second = begin(json!({ "plate.width": 200 }));
    assert_eq!(
        (second.status, &second.json()["already"]),
        (200, &json!(true))
    );
    assert_eq!(first.json()["id"], second.json()["id"]);
    // The same name for another plate is another matter.
    let third = begin(json!({ "plate.width": 201 }));
    assert_eq!((third.status, third.code().as_str()), (409, "nameTaken"));
    assert_eq!(dir.projects().len(), 2);

    let a = Agent {
        s: &s,
        id: first.json()["id"].as_str().expect("an id").into(),
    };
    let hash = first.json()["evaluation"]["contentHash"].clone();
    let save = |version: u64, hash: &Value| {
        a.post(
            "revisions",
            json!({ "version": version, "name": "Bản đầu", "contentHash": hash }),
        )
    };
    assert_eq!(save(1, &json!("0".repeat(64))).status, 422);
    let e = save(1, &hash);
    assert_eq!((e.status, e.code().as_str()), (403, "approval_required"));
    s.approve(&a.id, None);
    // The approval is a write like any other: whoever saves has seen it.
    let e = save(1, &hash);
    assert_eq!((e.status, e.code().as_str()), (409, "conflict"));
    let kept = save(2, &hash).json()["saved"].clone();
    assert_eq!(kept, json!({ "revision": "R1", "already": false }));
    // The answer was lost, and the caller still has the old version.
    let kept = save(2, &hash).json()["saved"].clone();
    assert_eq!(kept, json!({ "revision": "R1", "already": true }));
    assert_eq!(a.now()["version"], 3);

    let export = json!({ "revision": "R1", "contentHash": hash });
    let one = a.post("export", export.clone());
    let two = a.post("export", export.clone());
    assert_eq!((one.status, two.status), (200, 200));
    assert!(one.body == two.body, "packed again, it is another package");
    assert_eq!(
        one.header("X-Project-Version"),
        two.header("X-Project-Version")
    );
    let now = a.now();
    assert_eq!(now["project"]["exports"].as_array().map(Vec::len), Some(1));
    verify(&one.body, &Ctx::new()).expect("a good package");
    assert_eq!(
        a.refused(
            "export",
            json!({ "revision": "R1", "contentHash": "0".repeat(64) })
        ),
        (409, "wrongContent".into())
    );
    assert_eq!(
        a.refused("export", json!({ "revision": "R9", "contentHash": hash }))
            .0,
        404
    );
}

#[test]
fn a_revision_that_breaks_a_rule_is_kept_but_not_packed() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let q = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.pitchX": 66 }, "unlock": ["b_pattern"] }),
    )["proposal"]
        .clone();
    let draft = |hash: &Value| {
        let got = a.post(
            "export",
            json!({ "revision": "draft", "contentHash": hash }),
        );
        (
            got.code(),
            got.json()["error"]["findings"].as_array().map(Vec::len),
        )
    };
    assert_eq!(draft(&q["contentHash"]), ("notSaved".into(), None));
    a.apply(&q);
    assert_eq!(draft(&q["contentHash"]), ("blocked".into(), Some(4)));
    s.approve(&a.id, None);
    let r = a.ok(
        "revisions",
        json!({ "version": 3, "name": "Bản lỗi", "contentHash": q["contentHash"] }),
    );
    let of = json!({ "revision": r["saved"]["revision"], "contentHash": q["contentHash"] });
    let got = a.post("export", of);
    assert_eq!((got.status, got.code().as_str()), (422, "blocked"));
    assert_eq!(a.now()["project"]["exports"], json!([]));
}

#[test]
fn a_measured_answer_is_of_the_solid_and_of_the_step_text() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let got = a.ok("evaluate", json!({ "revision": "R1", "build": true }));
    assert_eq!(
        (&got["of"], &got["status"]),
        (&json!("R1"), &json!("meetsRules"))
    );
    // The box less eight cylinders, pi r^2 t each.
    let pi = std::f64::consts::PI;
    let volume = 120.0 * 80.0 * 8.0 - 4.0 * 8.0 * pi * (4.0 * 4.0 + 3.0 * 3.0);
    for part in ["solid", "readBack"] {
        let m = &got["built"][part]["measured"];
        assert_eq!(m["throughHoles"], 8, "{part}");
        let v = m["volume"].as_f64().expect("a volume");
        assert!((v - volume).abs() < 1e-6 * volume, "{part}: {v} {volume}");
    }
    assert_eq!(a.now()["version"], 1);
}

#[test]
fn a_program_can_stop_its_own_work_and_only_its_own() {
    let dir = Dir::new();
    let (kernel, started, go) = Waits::new();
    let s = Running::start(
        &dir,
        Arc::new(kernel),
        Box::new(plate_studio::store::RealDisk),
    );
    let a = Agent::on(&s);
    let path = format!("projects/{}/evaluate", a.id);
    let build = json!({ "build": true });
    std::thread::scope(|t| {
        let work = t.spawn(|| s.program("mcp:một", "7", "POST", &path, &build));
        started.recv_timeout(SOON).expect("the kernel starts");
        let stop = |who: &str, job: &str| {
            let got = s.program(who, "x", "POST", "cancel", &json!({ "job": job }));
            got.json()["canceled"].clone()
        };
        assert_eq!(stop("mcp:hai", "7"), false);
        assert_eq!(stop("mcp:một", "8"), false);
        assert_eq!(stop("mcp:một", "7"), true);
        go.send(()).expect("it waits");
        let got = work.join().expect("an answer");
        assert_eq!((got.status, got.code().as_str()), (409, "superseded"));
    });
}

#[test]
fn a_change_the_disk_refuses_can_be_applied_once_there_is_room() {
    let dir = Dir::new();
    let full = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let s = Running::start(
        &dir,
        Arc::new(Springrep),
        Box::new(FullDisk(Arc::clone(&full))),
    );
    let a = Agent::on(&s);
    let q = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.rotation": 90 }, "unlock": ["b_rotation"] }),
    )["proposal"]
        .clone();
    full.store(true, std::sync::atomic::Ordering::SeqCst);
    let body = json!({ "proposal": q["id"], "version": 1 });
    assert_eq!(a.refused("apply", body.clone()), (507, "diskFull".into()));
    assert_eq!(a.now()["version"], 1);
    full.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(a.ok("apply", body)["applied"]["version"], 2);
}

#[test]
fn a_program_that_goes_on_from_a_revision_goes_on_from_its_figures() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let q = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.pitchX": 66 }, "unlock": ["b_pattern"] }),
    )["proposal"]
        .clone();
    a.apply(&q);
    let back = a.ok(
        "propose",
        json!({ "version": 2, "from": "R1", "unlock": ["b_pattern"] }),
    )["proposal"]
        .clone();
    assert_eq!(back["from"], "R1");
    let now = a.apply(&back);
    assert_eq!(now["project"]["draft"]["spec"]["b"]["pitchX"], 60.0);
    assert_eq!(now["project"]["draft"]["parent"], "R1");
    assert_eq!(steps(&now, "undo"), 2);
    // A note is no step of the figures.
    let note = a.ok("propose", json!({ "version": 3, "note": "hỏi khách" }))["proposal"].clone();
    let now = a.apply(&note);
    assert_eq!(now["project"]["draft"]["note"], "hỏi khách");
    assert_eq!(steps(&now, "undo"), 2);
    assert_eq!(
        a.refused("propose", json!({ "version": 4, "from": "R9" }))
            .0,
        404
    );
}

#[test]
fn a_revision_is_no_way_round_what_the_user_holds_now() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    // The user, on the page: the way B is turned let go of or held, that way, and the gap asked for.
    let page = |held: bool, turned: u16, gap: f64| {
        let p = a.now();
        let mut draft = p["project"]["draft"].clone();
        draft["locks"]["bRotation"] = json!(held);
        draft["spec"]["b"]["rotation"] = json!(turned);
        draft["spec"]["rules"]["minHoleGap"] = json!(gap);
        let step = json!({
            "label": "Sửa trên trang",
            "spec": p["project"]["draft"]["spec"],
            "locks": p["project"]["draft"]["locks"],
            "parent": p["project"]["draft"]["parent"],
        });
        let mut undo = p["history"]["undo"].as_array().expect("steps").clone();
        undo.push(step);
        let mut body = json!({
            "version": p["version"], "draft": draft, "history": { "undo": undo, "redo": [] },
        });
        let path = format!("/api/projects/{}", a.id);
        let got = s.send("PUT", &format!("{path}/draft"), &body);
        assert_eq!(got.status, 200, "{}", got.json());
        body["version"] = got.json()["version"].clone();
        (path, body)
    };
    // R2 is saved with B free to turn. Since then the user has turned it, asked for more between
    // the holes, and locked it.
    let (path, mut body) = page(false, 0, 3.5);
    let all = s.get(&path).json();
    let review = s.post(
        "/api/evaluate",
        &json!({ "requestId": 1, "spec": all["project"]["draft"]["spec"], "locks": all["project"]["draft"]["locks"] }),
    );
    body["version"] = s.approve(&a.id, None)["version"].clone();
    body["name"] = json!("mở");
    body["contentHash"] = review.json()["evaluation"]["contentHash"].clone();
    let saved = s.post(&format!("{path}/revisions"), &body);
    assert!(saved.status < 300, "{}", saved.json());
    page(true, 90, 4.0);
    let now = a.now();
    let version = now["version"].clone();
    let got = a.post("propose", json!({ "version": version, "from": "R2" }));
    assert_eq!((got.status, got.code().as_str()), (423, "locked"));
    assert_eq!(
        got.json()["error"]["locked"],
        json!(["rules", "b_rotation"])
    );
    // With the user's word it goes back, and the lock is as the user left it.
    let body = json!({ "version": version, "from": "R2", "unlock": ["rules", "b_rotation"] });
    let back = a.ok("propose", body)["proposal"].clone();
    assert_eq!(back["opened"], json!(["rules", "b_rotation"]));
    let now = a.apply(&back);
    assert_eq!(now["project"]["draft"]["spec"]["b"]["rotation"], 0);
    assert_eq!(now["project"]["draft"]["locks"]["bRotation"], true);
    // Nor is a step back: the one before the user's last change had B free to turn.
    let now = a.ok("step", json!({ "version": now["version"] }));
    assert_eq!(now["project"]["draft"]["spec"]["b"]["rotation"], 90);
    assert_eq!(now["project"]["draft"]["locks"]["bRotation"], true);
}

#[test]
fn those_who_wait_hear_of_a_change_at_once() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = Agent::on(&s);
    let mark = s.get("/api/changes/start").json()["mark"].clone();
    let path = format!("/api/changes/{}", mark.as_str().expect("a mark"));
    let q = a.ok(
        "propose",
        json!({ "version": 1, "set": { "b.rotation": 90 }, "unlock": ["b_rotation"] }),
    )["proposal"]
        .clone();
    std::thread::scope(|t| {
        let heard = t.spawn(|| s.get(&path).json());
        std::thread::sleep(Duration::from_millis(50));
        assert!(!heard.is_finished(), "a proposal is no change");
        a.apply(&q);
        let told = heard.join().expect("an answer");
        let news = told["changes"].as_array().expect("changes");
        assert_eq!(news.len(), 1);
        assert_eq!(
            (&news[0]["id"], &news[0]["version"]),
            (&json!(a.id), &json!(2))
        );
        assert_eq!(news[0]["by"], "mcp:thử");
    });
}

/// The keywords and texts a PNG file carries: its `tEXt` chunks (PNG §11.3.4.3).
fn tags(png: &[u8]) -> Vec<(String, String)> {
    let mut rest = png.strip_prefix(b"\x89PNG\r\n\x1a\n").expect("a PNG file");
    let mut out = Vec::new();
    while let Some((size, more)) = rest.split_first_chunk::<4>() {
        let size = u32::from_be_bytes(*size) as usize;
        let (kind, data) = (&more[..4], &more[4..4 + size]);
        if kind == b"tEXt" {
            let text: String = data.iter().map(|b| char::from(*b)).collect();
            let (k, v) = text.split_once('\0').expect("a keyword and a text");
            out.push((k.into(), v.into()));
        }
        // The check sum follows.
        rest = &more[4 + size + 4..];
    }
    out
}

fn from_base64(text: &str) -> Vec<u8> {
    let six = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let bytes: Vec<u8> = text.bytes().filter(|c| *c != b'=').map(six).collect();
    let mut out = Vec::new();
    for c in bytes.chunks(4) {
        let n = c.iter().fold(0u32, |n, v| n << 6 | u32::from(*v)) << (6 * (4 - c.len()));
        out.extend(&n.to_be_bytes()[1..c.len()]);
    }
    out
}
