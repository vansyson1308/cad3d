//! The server as anyone on this machine can reach it: its rules hold whether or not the request
//! comes from its own page.

mod common;

use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::{Dir, FullDisk, Garbles, Panics, Running, Waits};
use plate_studio::kernel::Springrep;
use plate_studio::package::verify;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const SOON: Duration = Duration::from_secs(60);

fn empty_history() -> Value {
    json!({ "undo": [], "redo": [] })
}

/// The project with its draft's B widened, saved to the disk.
fn widen(s: &Running, p: &mut Value) {
    p["project"]["draft"]["spec"]["b"]["pitchX"] = json!(66.0);
    save_draft(s, p);
}

fn save_draft(s: &Running, p: &mut Value) {
    let id = p["id"].as_str().expect("an id");
    let got = s.send(
        "PUT",
        &format!("/api/projects/{id}/draft"),
        &json!({ "version": p["version"], "draft": p["project"]["draft"], "history": empty_history() }),
    );
    assert_eq!(got.status, 200, "{}", String::from_utf8_lossy(&got.body));
    p["version"] = got.json()["version"].clone();
}

fn evaluate(s: &Running, spec: &Value, request: u64) -> Value {
    let got = s.post(
        "/api/evaluate",
        &json!({
            "requestId": request,
            "spec": spec,
            "locks": { "aPattern": true, "bPattern": true, "bRotation": true, "plateSize": true },
            "baseline": null,
        }),
    );
    assert_eq!(got.status, 200);
    got.json()
}

fn save_revision(s: &Running, p: &Value, name: &str) -> common::Got {
    let id = p["id"].as_str().expect("an id");
    let hash = evaluate(s, &p["project"]["draft"]["spec"], 1)["evaluation"]["contentHash"].clone();
    s.post(
        &format!("/api/projects/{id}/revisions"),
        &json!({ "version": p["version"], "draft": p["project"]["draft"], "history": empty_history(), "name": name, "contentHash": hash }),
    )
}

fn export(s: &Running, p: &Value, revision: usize) -> common::Got {
    let r = &p["project"]["revisions"][revision];
    s.post(
        &format!("/api/projects/{}/export", p["id"].as_str().expect("an id")),
        &json!({ "version": p["version"], "revision": r["id"], "contentHash": r["contentHash"] }),
    )
}

#[test]
fn only_this_machines_own_page_and_tools_are_answered() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let own = format!("Host: 127.0.0.1:{}", s.port);
    let local = format!("Host: localhost:{}", s.port);
    let json = "Content-Type: application/json";
    let ask = |head: &[&str]| s.raw("GET /api/meta", head, b"").status;
    assert_eq!(ask(&[&own]), 200);
    assert_eq!(ask(&[&local]), 200);
    // A name that a page elsewhere made point here.
    assert_eq!(ask(&["Host: evil.example"]), 403);
    assert_eq!(ask(&[&own, "Origin: http://evil.example"]), 403);
    assert_eq!(ask(&[&own, "Origin: null"]), 403);
    let origin = format!("Origin: http://127.0.0.1:{}", s.port);
    assert_eq!(ask(&[&own, &origin]), 200);
    // A form on another page can send text, never JSON.
    let body = br#"{"kind":"sample","name":null}"#;
    let form = s.raw(
        "POST /api/projects",
        &[&own, "Content-Type: text/plain"],
        body,
    );
    assert_eq!((form.status, form.code().as_str()), (415, "type"));
    assert_eq!(s.raw("POST /api/projects", &[&own, json], body).status, 201);
    assert_eq!(
        s.raw("DELETE /api/projects", &[&own, json], b"").status,
        405
    );

    let page = s.get("/");
    assert_eq!(page.status, 200);
    let policy = page.header("Content-Security-Policy").expect("a policy");
    assert!(policy.starts_with("default-src 'self'"));
    for path in [
        "/../Cargo.toml",
        "/api/nothing",
        "/etc/passwd",
        "/api/projects/../../x",
    ] {
        assert_eq!(s.get(path).status, 404, "{path}");
    }
}

/// The page asks for nothing from anywhere else.
#[test]
fn every_asset_is_served_and_names_no_other_host() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    for name in [
        "",
        "app.css",
        "icon.svg",
        "start.js",
        "app.js",
        "api.js",
        "dom.js",
        "live.js",
        "number.js",
        "plan.js",
        "solid.js",
        "panels.js",
        "session.js",
    ] {
        let got = s.get(&format!("/{name}"));
        assert_eq!(got.status, 200, "{name}");
        let text = String::from_utf8(got.body).expect("text");
        assert!(text.len() > 200, "{name}");
        for (at, _) in text.match_indices("://") {
            let from = at.saturating_sub(8);
            assert!(
                text[from..].contains("http://www.w3.org/2000/svg"),
                "{name}: {}",
                &text[from..at + 30]
            );
        }
    }
}

#[test]
fn a_draft_that_breaks_a_rule_is_kept_and_saved_and_never_packaged() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let mut p = s.sample_approved();
    widen(&s, &mut p);
    let e = evaluate(&s, &p["project"]["draft"]["spec"], 7);
    assert_eq!(e["requestId"], 7);
    assert_eq!(e["evaluation"]["rulesOk"], false);
    assert_eq!(e["evaluation"]["shapeOk"], true);

    // Nobody approved it yet, and nothing is written.
    let got = save_revision(&s, &p, "Khách đổi B");
    assert_eq!(
        (got.status, got.code().as_str()),
        (403, "approval_required")
    );
    assert_eq!(s.only_project()["version"], p["version"]);
    p["version"] = s.approve(p["id"].as_str().expect("an id"), None)["version"].clone();
    let saved = save_revision(&s, &p, "Khách đổi B");
    assert_eq!(saved.status, 201);
    let p = saved.json();
    let r2 = &p["revisionStates"][1];
    assert_eq!(
        (&r2["id"], &r2["passes"], &r2["blocking"]),
        (&json!("R2"), &json!(false), &json!(4))
    );
    assert_eq!(r2["approval"]["state"], "approved");
    let got = export(&s, &p, 1);
    assert_eq!((got.status, got.code().as_str()), (422, "blocked"));
    assert_eq!(
        got.json()["error"]["findings"].as_array().map(Vec::len),
        Some(4)
    );
    // The same project's sound revision still goes out.
    let got = export(&s, &p, 0);
    assert_eq!(got.status, 200);
    assert_eq!(got.header("Content-Type"), Some("application/zip"));
    let opened = verify(&got.body, &Ctx::new()).expect("it reads back");
    assert_eq!(opened.manifest.revision.id, "R1");
    assert_eq!(opened.project.revisions.len(), 1, "R2 is not R1's business");
}

/// What a header says that is written byte by byte as `%C3`.
fn plain(got: &common::Got, name: &str) -> Option<String> {
    let mut rest = got.header(name)?.as_bytes();
    let mut out = Vec::new();
    while let [b, more @ ..] = rest {
        let hex = |t: &[u8]| u8::from_str_radix(std::str::from_utf8(t).ok()?, 16).ok();
        (rest, _) = match (b, more) {
            (b'%', [x, y, more @ ..]) => (more, out.push(hex(&[*x, *y])?)),
            _ => (more, out.push(*b)),
        };
    }
    String::from_utf8(out).ok()
}

#[test]
fn a_package_made_for_the_page_is_kept_on_this_machine_too() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = s.sample_approved();
    let meta = s.get("/api/meta").json();
    let folder = dir.0.join("exports");
    assert_eq!(meta["dataFolder"], json!(dir.0));
    assert_eq!(meta["exportsFolder"], json!(folder));
    assert_eq!(meta["place"], json!(plate_studio::store::place(&dir.0)));
    // Nothing is there yet to be shown, and only the page may ask: no other program can.
    let open = s.post("/api/exports/open", &json!({}));
    assert_eq!((open.status, open.code()), (404, "noExports".into()));
    let other = s.program("an-agent", "1", "POST", "exports/open", &json!({}));
    assert_eq!(other.status, 404);
    assert_eq!(other.code(), "notFound");

    let one = export(&s, &p, 0);
    let path = plain(&one, "X-Package-File").expect("a path");
    assert_eq!(path, folder.join("Doi-cum-ga-01_R1.zip").to_string_lossy());
    assert_eq!(std::fs::read(&path).expect("the file"), one.body);
    let sha = plate_studio::model::sha256_hex(&one.body);
    assert_eq!(one.header("X-Package-Sha256"), Some(sha.as_str()));
    assert!(one.header("X-Package-Not-Kept").is_none());

    // A revision never changes, and neither does its package: there is one file of it, not two.
    let two = export(&s, &s.only_project(), 0);
    assert_eq!(plain(&two, "X-Package-File"), Some(path.clone()));
    assert_eq!(two.body, one.body);
    let project = s.only_project();
    let listed = project["project"]["exports"].as_array().expect("exports");
    assert_eq!(listed.len(), 1);

    // Someone else's file of that name stays as it is.
    std::fs::write(&path, b"mine").expect("written");
    let three = export(&s, &s.only_project(), 0);
    let beside = plain(&three, "X-Package-File").expect("a path");
    assert_eq!(
        beside,
        folder.join("Doi-cum-ga-01_R1-2.zip").to_string_lossy()
    );
    assert_eq!(std::fs::read(&path).expect("the file"), b"mine");
}

#[test]
fn a_package_that_cannot_be_kept_is_still_handed_over_and_said_so() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    std::fs::write(dir.0.join("exports"), b"a file where the folder should be").expect("written");
    let got = export(&s, &s.sample_approved(), 0);
    assert_eq!(got.status, 200);
    assert!(verify(&got.body, &Ctx::new()).is_ok());
    assert!(got.header("X-Package-File").is_none());
    let why = plain(&got, "X-Package-Not-Kept").expect("why");
    assert!(why.contains("exports"), "{why}");
}

#[test]
fn an_export_names_the_version_and_content_it_was_asked_for() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = s.sample_approved();
    let path = format!("/api/projects/{}/export", p["id"].as_str().expect("an id"));
    let hash = &p["project"]["revisions"][0]["contentHash"];
    let ask = |version: u64, revision: &str, hash: &Value| {
        let got = s.post(
            &path,
            &json!({ "version": version, "revision": revision, "contentHash": hash }),
        );
        (got.status, got.code())
    };
    assert_eq!(ask(9, "R1", hash), (409, "conflict".into()));
    assert_eq!(
        ask(2, "R1", &json!("0".repeat(64))),
        (409, "wrongContent".into())
    );
    assert_eq!(ask(2, "R9", hash), (404, "notFound".into()));

    let got = export(&s, &p, 0);
    assert_eq!(
        got.header("Content-Disposition"),
        Some("attachment; filename=\"Doi-cum-ga-01_R1.zip\"")
    );
    assert_eq!(got.header("X-Project-Version"), Some("3"));
    let now = s.only_project();
    assert_eq!(now["project"]["exports"][0]["revision"], "R1");
    assert_eq!(
        now["project"]["exports"][0]["packageSha256"],
        plate_studio::model::sha256_hex(&got.body)
    );
}

/// Two windows on one project: the one behind is told, and nothing of the other's is lost.
#[test]
fn a_write_on_an_old_version_is_refused() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let old = s.only_project();
    let mut p = old.clone();
    widen(&s, &mut p);
    let id = old["id"].as_str().expect("an id");
    let got = s.send(
        "PUT",
        &format!("/api/projects/{id}/draft"),
        &json!({ "version": old["version"], "draft": old["project"]["draft"], "history": empty_history() }),
    );
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    assert_eq!(got.json()["error"]["current"], 2);
    assert_eq!(
        s.only_project()["project"]["draft"]["spec"]["b"]["pitchX"],
        66.0
    );
}

/// Figures out of range are work under way: kept, shown for what they are, and never a revision.
#[test]
fn an_unusable_figure_stays_in_the_draft_and_goes_no_further() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let mut p = s.only_project();
    p["project"]["draft"]["spec"]["b"]["diameter"] = json!(-6.0);
    save_draft(&s, &mut p);
    let again = s.only_project();
    assert_eq!(again["project"]["draft"]["spec"]["b"]["diameter"], -6.0);
    let got = save_revision(&s, &p, "Hỏng");
    assert_eq!((got.status, got.code().as_str()), (422, "refused"));
    let id = p["id"].as_str().expect("an id");
    let got = s.post(
        &format!("/api/projects/{id}/report"),
        &json!({ "draft": p["project"]["draft"] }),
    );
    assert_eq!((got.status, got.code().as_str()), (422, "refused"));
    let spec = &p["project"]["draft"]["spec"];
    let got = s.post(
        "/api/build",
        &json!({ "requestId": 1, "lane": "a", "spec": spec }),
    );
    assert_eq!((got.status, got.code().as_str()), (422, "noShape"));
}

#[test]
fn a_revision_is_of_the_content_the_user_was_shown() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let mut p = s.only_project();
    widen(&s, &mut p);
    let id = p["id"].as_str().expect("an id");
    let r1 = &p["project"]["revisions"][0]["contentHash"];
    let got = s.post(
        &format!("/api/projects/{id}/revisions"),
        &json!({ "version": p["version"], "draft": p["project"]["draft"], "history": empty_history(), "name": "x", "contentHash": r1 }),
    );
    assert_eq!((got.status, got.code().as_str()), (422, "refused"));
    assert_eq!(
        s.only_project()["project"]["revisions"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn a_build_answers_for_its_request_and_agrees_with_its_step() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let spec = s.only_project()["project"]["draft"]["spec"].clone();
    let got = s
        .post(
            "/api/build",
            &json!({ "requestId": 41, "lane": "a", "spec": spec }),
        )
        .json();
    assert_eq!(got["requestId"], 41);
    assert_eq!(
        got["contentHash"],
        evaluate(&s, &spec, 1)["evaluation"]["contentHash"]
    );
    for v in ["solid", "readBack"] {
        assert_eq!(got[v]["measured"]["solids"], 1);
        assert_eq!(got[v]["measured"]["throughHoles"], 8);
    }
    assert!(got["glb"].as_str().is_some_and(|g| g.starts_with("Z2xURg")));
}

/// A page that types on takes its own place in the queue; another page keeps its turn.
#[test]
fn a_newer_build_replaces_the_older_one_of_its_page_only() {
    let dir = Dir::new();
    let (kernel, heard, go) = Waits::new();
    let s = Running::start(
        &dir,
        Arc::new(kernel),
        Box::new(plate_studio::store::RealDisk),
    );
    let spec = s.only_project()["project"]["draft"]["spec"].clone();
    let ask = |lane: &str, request: u64, thickness: f64| {
        let mut spec = spec.clone();
        spec["plate"]["thickness"] = json!(thickness);
        s.post(
            "/api/build",
            &json!({ "requestId": request, "lane": lane, "spec": spec }),
        )
    };
    std::thread::scope(|t| {
        let first = t.spawn(|| ask("a", 1, 8.0));
        heard.recv_timeout(SOON).expect("the first build runs");
        let other = t.spawn(|| ask("b", 1, 9.0));
        // The other page's job must be waiting before the first page asks again.
        std::thread::sleep(Duration::from_millis(200));
        let newer = t.spawn(|| ask("a", 2, 10.0));
        std::thread::sleep(Duration::from_millis(200));
        for _ in 0..3 {
            let _ = go.send(());
        }
        let first = first.join().expect("answered");
        assert_eq!((first.status, first.code().as_str()), (409, "superseded"));
        let other = other.join().expect("answered");
        assert_eq!((other.status, &other.json()["requestId"]), (200, &json!(1)));
        let newer = newer.join().expect("answered");
        assert_eq!((newer.status, &newer.json()["requestId"]), (200, &json!(2)));
    });
}

/// An export takes its turn while a page is building, and typing goes on being reviewed and saved.
#[test]
fn an_export_during_a_build_is_whole_and_nothing_else_waits() {
    let dir = Dir::new();
    let (kernel, heard, go) = Waits::new();
    let s = Running::start(
        &dir,
        Arc::new(kernel),
        Box::new(plate_studio::store::RealDisk),
    );
    let p = s.sample_approved();
    let spec = p["project"]["draft"]["spec"].clone();
    std::thread::scope(|t| {
        let build = t.spawn(|| {
            s.post(
                "/api/build",
                &json!({ "requestId": 1, "lane": "a", "spec": spec }),
            )
        });
        heard.recv_timeout(SOON).expect("the build runs");
        let made = t.spawn(|| export(&s, &p, 0));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(evaluate(&s, &spec, 5)["requestId"], 5);
        // Someone edits while the package is being made: it is still of R1, whole.
        let mut later = p.clone();
        widen(&s, &mut later);
        for _ in 0..2 {
            let _ = go.send(());
        }
        assert_eq!(build.join().expect("answered").status, 200);
        let made = made.join().expect("answered");
        assert_eq!(made.status, 200);
        assert_eq!(
            made.header("X-Project-Version"),
            Some("0"),
            "the record lost its turn, and says so"
        );
        let opened = verify(&made.body, &Ctx::new()).expect("it reads back");
        assert_eq!(opened.project.draft.spec.b.pitch_x, 60.0);
        assert_eq!(
            s.only_project()["project"]["draft"]["spec"]["b"]["pitchX"],
            66.0
        );
    });
}

#[test]
fn a_kernel_that_fails_stops_the_package_and_leaves_the_draft() {
    for kernel in [
        Arc::new(Panics) as Arc<dyn plate_studio::kernel::Kernel>,
        Arc::new(Garbles(|t| {
            t.replacen("CYLINDRICAL_SURFACE", "CONICAL_SURFACE", 1)
        })),
        Arc::new(Garbles(|t| t[..t.len() / 2].to_string())),
    ] {
        let dir = Dir::new();
        let s = Running::start(&dir, kernel, Box::new(plate_studio::store::RealDisk));
        let p = s.sample_approved();
        let got = export(&s, &p, 0);
        assert_eq!((got.status, got.code().as_str()), (422, "buildFailed"));
        let words = got.json()["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(words.starts_with("Đã dừng tạo gói."), "{words}");
        // The worker lives on, and so does the project.
        let got = export(&s, &p, 0);
        assert_eq!(got.code(), "buildFailed");
        assert_eq!(s.only_project(), p);
    }
}

#[test]
fn a_full_disk_is_said_and_the_work_can_still_be_taken_away() {
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let s = Running::start(
        &dir,
        Arc::new(Springrep),
        Box::new(FullDisk(Arc::clone(&full))),
    );
    let p = s.sample_approved();
    let id = p["id"].as_str().expect("an id");
    let before = std::fs::read(&dir.projects()[0]).expect("the file");
    full.store(true, Ordering::SeqCst);
    let mut draft = p["project"]["draft"].clone();
    draft["spec"]["b"]["pitchX"] = json!(66.0);
    let write = json!({ "version": p["version"], "draft": draft, "history": empty_history() });
    let got = s.send("PUT", &format!("/api/projects/{id}/draft"), &write);
    assert_eq!((got.status, got.code().as_str()), (507, "diskFull"));
    assert_eq!(std::fs::read(&dir.projects()[0]).expect("the file"), before);
    assert_eq!(dir.projects().len(), 1, "no half file is left");
    // The way out: the draft as a file, and the package, neither of which needs the disk.
    let got = s.post(
        &format!("/api/projects/{id}/file"),
        &json!({ "draft": draft }),
    );
    assert_eq!(got.status, 200);
    assert_eq!(got.json()["draft"]["spec"]["b"]["pitchX"], 66.0);
    let got = export(&s, &p, 0);
    assert_eq!(
        (got.status, got.header("X-Project-Version")),
        (200, Some("0"))
    );
    full.store(false, Ordering::SeqCst);
    assert_eq!(
        s.send("PUT", &format!("/api/projects/{id}/draft"), &write)
            .status,
        200
    );
}

#[test]
fn an_import_makes_a_project_of_its_own_or_says_why_not() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = s.only_project();
    let import = |v: &Value| s.post("/api/projects/import", v);

    let good = &p["project"];
    let got = import(good);
    assert_eq!(got.status, 201);
    let copy = got.json();
    assert_ne!(copy["id"], p["id"]);
    assert_eq!(copy["project"]["name"], "Đổi cụm gá • 01 (2)");
    assert_eq!(copy["project"]["revisions"], good["revisions"]);

    let mut newer = good.clone();
    newer["schemaVersion"] = json!(2);
    newer["somethingNew"] = json!(true);
    assert_eq!(import(&newer).code(), "newerSchema");
    let mut altered = good.clone();
    altered["revisions"][0]["spec"]["b"]["pitchX"] = json!(61.0);
    assert_eq!(import(&altered).code(), "inconsistent");
    let mut unit = good.clone();
    unit["unit"] = json!("inch");
    assert_eq!(import(&unit).code(), "inconsistent");
    let mut twice = good.clone();
    let r = twice["revisions"][0].clone();
    twice["revisions"].as_array_mut().expect("a list").push(r);
    assert_eq!(import(&twice).code(), "inconsistent");
    let mut extra = good.clone();
    extra["draft"]["spec"]["b"]["slot"] = json!(1);
    assert_eq!(import(&extra).code(), "malformed");
    assert_eq!(import(&json!({ "hello": 1 })).code(), "malformed");
    let own = format!("Host: 127.0.0.1:{}", s.port);
    let head = [own.as_str(), "Content-Type: application/json"];
    for text in [
        &b"{\"format\": \"plate-studio/pro"[..],
        b"",
        b"\xff\xfe\x00",
    ] {
        let got = s.raw("POST /api/projects/import", &head, text);
        assert_eq!((got.status, got.code().as_str()), (422, "malformed"));
    }
    // What was open is as it was.
    let id = p["id"].as_str().expect("an id");
    assert_eq!(s.get(&format!("/api/projects/{id}")).json(), p);
    assert_eq!(dir.projects().len(), 2);
}

#[test]
fn a_fault_report_is_for_faults_and_says_so() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let mut p = s.only_project();
    let path = format!("/api/projects/{}/report", p["id"].as_str().expect("an id"));
    let got = s.post(&path, &json!({ "draft": p["project"]["draft"] }));
    assert_eq!((got.status, got.code().as_str()), (422, "noFault"));
    widen(&s, &mut p);
    let got = s.post(&path, &json!({ "draft": p["project"]["draft"] }));
    assert_eq!(got.status, 200);
    assert_eq!(got.header("Content-Type"), Some("image/svg+xml"));
    assert!(
        got.header("Content-Disposition")
            .is_some_and(|n| n.contains("BAO-CAO-LOI_"))
    );
    let svg = String::from_utf8(got.body).expect("text");
    assert!(svg.contains("BÁO CÁO LỖI"));
    assert!(svg.contains("1,60"));
}

#[test]
fn names_are_checked_and_never_shared() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = s.only_project();
    let id = p["id"].as_str().expect("an id");
    let copy = s
        .post(&format!("/api/projects/{id}/duplicate"), &json!({}))
        .json();
    assert_eq!(copy["project"]["name"], "Đổi cụm gá • 01 (2)");
    let path = format!("/api/projects/{}/name", copy["id"].as_str().expect("an id"));
    let rename = |version: u64, name: &str| {
        s.send("PUT", &path, &json!({ "version": version, "name": name }))
    };
    assert_eq!(rename(1, "Đổi cụm gá • 01").code(), "nameTaken");
    assert_eq!(rename(1, "  ").code(), "refused");
    assert_eq!(rename(1, &"x".repeat(81)).code(), "refused");
    let got = rename(1, " Gá  máy\u{7} mới ");
    assert_eq!(got.json()["project"]["name"], "Gá máy mới");
}

/// A page that fell behind keeps its work in a copy; the project it was on stays as it is.
#[test]
fn a_copy_can_go_on_from_the_draft_of_a_page() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = s.only_project();
    let path = format!("/api/projects/{}", p["id"].as_str().expect("an id"));
    let mut draft = s.get(&path).json()["project"]["draft"].clone();
    draft["spec"]["plate"]["height"] = json!(90);
    let copy = s.post(&format!("{path}/duplicate"), &json!({ "draft": draft }));
    assert_eq!(copy.status, 201);
    assert_eq!(copy.json()["project"]["draft"], {
        let mut d = draft.clone();
        d["spec"]["plate"]["height"] = json!(90.0);
        d
    });
    assert_eq!(
        s.get(&path).json()["project"]["draft"]["spec"]["plate"]["height"],
        80.0
    );
    draft["baseline"] = json!("R9");
    let wrong = s.post(&format!("{path}/duplicate"), &json!({ "draft": draft }));
    assert_eq!(wrong.code(), "refused");
}

/// A browser keeps lines open that it may never use. However many there are, the next request is
/// answered at once.
#[test]
fn idle_connections_keep_nobody_waiting() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let idle: Vec<TcpStream> = (0..60)
        .map(|_| TcpStream::connect(("127.0.0.1", s.port)).expect("it listens"))
        .collect();
    let since = Instant::now();
    std::thread::scope(|t| {
        for _ in 0..40 {
            t.spawn(|| assert_eq!(s.get("/api/meta").status, 200));
        }
    });
    assert!(
        since.elapsed() < Duration::from_secs(5),
        "{:?}",
        since.elapsed()
    );
    drop(idle);
}

#[test]
fn a_request_that_cannot_be_read_is_answered_so() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let own = format!("Host: 127.0.0.1:{}", s.port);
    let json = "Content-Type: application/json";
    let path = "POST /api/projects/import";
    let got = s.raw(
        path,
        &[&own, json, "Transfer-Encoding: chunked"],
        b"0\r\n\r\n",
    );
    assert_eq!((got.status, got.code().as_str()), (400, "badRequest"));
    assert_eq!(s.raw("GET /", &[&own, &own], b"").status, 400);
    let long = format!("X-Long: {}", "x".repeat(20_000));
    assert_eq!(s.raw("GET /", &[&own, &long], b"").status, 413);
    // The refusal arrives though the client goes on sending.
    let big = vec![b' '; 17 * 1024 * 1024];
    let got = s.raw(path, &[&own, json], &big);
    assert_eq!((got.status, got.code().as_str()), (413, "tooLarge"));
    // `HEAD` tells of the page and does not send it.
    let got = s.raw("HEAD /", &[&own], b"");
    assert_eq!((got.status, got.body.len()), (200, 0));
    assert_ne!(got.header("Content-Length"), Some("0"));
}

/// A file changed on the disk behind an open workbench: under the version it had, by a program that
/// synchronises folders, or by a copy put back from an earlier day.
#[test]
fn a_change_from_outside_is_told_of_and_never_written_over() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let seen = s.only_project();
    let id = seen["id"].as_str().expect("an id");
    let path = format!("/api/projects/{id}");
    let file = &dir.projects()[0];
    let first = std::fs::read(file).expect("a file");
    let save = |seen: &Value| {
        let body = json!({ "version": seen["version"], "draft": seen["project"]["draft"], "history": empty_history() });
        s.send("PUT", &format!("{path}/draft"), &body)
    };
    let width = |v: &Value| v["project"]["draft"]["spec"]["plate"]["width"].clone();

    let mut other: Value = serde_json::from_slice(&first).expect("JSON");
    other["project"]["draft"]["spec"]["plate"]["width"] = json!(180.0);
    std::fs::write(file, other.to_string()).expect("written");
    let got = save(&seen);
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    // It is there for all to see, as one more version, and is gone on with like any other.
    let now = s.get(&path).json();
    assert_eq!(width(&now), 180.0);
    assert_eq!(
        now["version"],
        json!(seen["version"].as_u64().map(|v| v + 1))
    );
    assert_eq!(
        now["log"]
            .as_array()
            .and_then(|l| l.last())
            .expect("a change")["by"],
        "outside"
    );
    assert_eq!(
        s.get(&path).json(),
        now,
        "looked at again it is no other version"
    );
    assert_eq!(save(&now).status, 200);
    let saved = s.get(&path).json();

    // The very file it began with: an old version number, and what was seen at it.
    std::fs::write(file, &first).expect("written");
    let got = save(&saved);
    assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    let back = s.get(&path).json();
    assert_eq!(width(&back), width(&seen));
    assert!(back["version"].as_u64() > saved["version"].as_u64());
    let on_disk: Value =
        serde_json::from_slice(&std::fs::read(file).expect("a file")).expect("JSON");
    assert_eq!(on_disk["version"], back["version"]);
}

/// A page that read its project in another run of the program is to read again before it writes. One
/// that says nothing of a run is held to the version, as before there was such a thing.
#[test]
fn a_write_on_what_another_run_gave_out_is_refused() {
    let dir = Dir::new();
    let (mut p, was) = {
        let s = Running::plain(&dir);
        let p = s.only_project();
        (p, s.get("/api/meta").json()["run"].clone())
    };
    let s = Running::plain(&dir);
    let now = s.get("/api/meta").json()["run"].clone();
    let run = |v: &Value| v.as_str().expect("a run").to_owned();
    let (was, now) = (run(&was), run(&now));
    assert_ne!(was, now);

    let id = p["id"].as_str().expect("an id").to_owned();
    let at = format!("/api/projects/{id}");
    p["project"]["draft"]["spec"]["b"]["pitchX"] = json!(66.0);
    let body = json!({ "version": p["version"], "draft": p["project"]["draft"], "history": empty_history() });
    let own = format!("Host: 127.0.0.1:{}", s.port);
    let ask = |what: &str, run: Option<&str>, body: &Value| {
        let mut head = vec![own.clone(), "Content-Type: application/json".into()];
        head.extend(run.map(|r| format!("X-Run: {r}")));
        let head: Vec<&str> = head.iter().map(String::as_str).collect();
        s.raw(what, &head, body.to_string().as_bytes())
    };
    let before = std::fs::read(&dir.projects()[0]).expect("read");
    let new = json!({ "kind": "sample", "name": null });
    for (what, body) in [
        (format!("PUT {at}/draft"), &body),
        ("POST /api/projects".into(), &new),
    ] {
        let got = ask(&what, Some(&was), body);
        assert_eq!((got.status, got.code().as_str()), (409, "restarted"));
    }
    assert_eq!(dir.projects().len(), 1);
    assert_eq!(std::fs::read(&dir.projects()[0]).expect("read"), before);
    // It may read, and with what it is told there, write.
    assert_eq!(
        ask(&format!("GET {at}"), Some(&was), &json!(null)).status,
        200
    );
    assert_eq!(
        ask(&format!("PUT {at}/draft"), Some(&now), &body).status,
        200
    );
    // The version holds as ever, whatever is said of the run.
    for run in [Some(now.as_str()), None] {
        let got = ask(&format!("PUT {at}/draft"), run, &body);
        assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
    }
    assert_eq!(ask("POST /api/projects", None, &new).status, 201);
}
