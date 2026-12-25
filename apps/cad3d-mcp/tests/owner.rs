//! The program that has the folder open dies under an agent. The agent's own takes over or finds the
//! next one, holds every write to what the project is now, and says so where it cannot tell what
//! became of one.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Agent, Dir, Hand};
use plate_studio::http::{Door, ask};
use plate_studio::place::{Host, Own, url};
use serde_json::{Value, json};

fn workbench(dir: &Dir) -> Host {
    let own = Own {
        port: Some(0),
        ..Own::default()
    };
    Host::open(&dir.data(), own).expect("the folder is free")
}

/// Asks the program `h` for something it is to do.
fn told(h: &mut Hand, tool: &str, args: Value) -> Value {
    let r = h.tool(tool, args);
    assert_ne!(r["isError"], true, "{tool}: {r}");
    r["structuredContent"].clone()
}

fn plate(dir: &Dir, id: &Value) -> PathBuf {
    let name = format!("{}.json", id.as_str().expect("an id"));
    dir.data().join("projects").join(name)
}
fn stored(at: &Path) -> Value {
    serde_json::from_slice(&fs::read(at).expect("read")).expect("JSON")
}

async fn proposed(a: &Agent, p: &Value, width: u32) -> Value {
    let args = json!({ "project": p["project"], "version": p["version"], "set": { "plate.width": width }, "unlock": ["plate_size"] });
    a.call("cad_propose", args).await.value
}
fn applying(p: &Value) -> Value {
    json!({ "project": p["project"], "proposal": p["proposal"], "version": p["baseVersion"] })
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_whose_owner_is_killed_takes_over_and_holds_to_the_version() {
    let dir = Dir::new();
    let (mut owner, _) = Hand::start(&dir, &[]);
    let p = told(&mut owner, "cad_create_plate", json!({ "name": "Tấm" }));
    let a = Agent::start(&dir, "a-client").await;
    let at = a.call("cad_capabilities", Value::Null).await.value;
    assert_eq!(at["workbench"]["servedByThisProcess"], false);
    let one = proposed(&a, &p, 180).await;
    let two = proposed(&a, &p, 190).await;
    let done = told(&mut owner, "cad_apply", applying(&two));
    let before = fs::read(plate(&dir, &p["project"])).expect("read");
    owner.kill();

    // What was put forward onto the version before is refused, by the new owner as by the old.
    let e = a.refused("cad_apply", applying(&one)).await;
    assert_eq!(
        (&e["code"], &e["current"]),
        (&json!("conflict"), &done["version"])
    );
    let late = json!({ "project": p["project"], "version": p["version"] });
    let e = a.refused("cad_undo", late).await;
    assert_eq!(
        (&e["code"], &e["current"]),
        (&json!("conflict"), &done["version"])
    );
    assert_eq!(fs::read(plate(&dir, &p["project"])).expect("read"), before);
    let at = a.call("cad_capabilities", Value::Null).await.value;
    assert_eq!(at["workbench"]["servedByThisProcess"], true);
    // Read again, it goes on.
    let now = a
        .call("cad_open", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(now["version"], done["version"]);
    let three = proposed(&a, &now, 200).await;
    let done = a.call("cad_apply", applying(&three)).await.value;
    assert_eq!(done["figures"]["plate.width"], 200.0);
    a.stop().await;
}

/// Another file was put in the place of a project while nobody had the folder open, and it says the
/// same version. An agent that knows the one before is told, and takes nothing back from the other.
#[tokio::test(flavor = "multi_thread")]
async fn a_project_put_back_under_the_same_version_is_not_undone_unread() {
    let dir = Dir::new();
    let host = workbench(&dir);
    let a = Agent::start(&dir, "a-client").await;
    let mut all = Vec::new();
    for (tool, folder, set) in [
        ("cad_create_plate", "projects", "plate.height"),
        ("cad_create_lightdock", "docks", "shell.height"),
        ("cad_create_digit", "digits", "bar.gap"),
    ] {
        let p = a.call(tool, json!({ "name": folder })).await.value;
        let at = dir.data().join(folder);
        let at = at.join(format!("{}.json", p["project"].as_str().expect("an id")));
        let to = if folder == "digits" { 4.5 } else { 97.0 };
        let to = if folder == "docks" { 31.0 } else { to };
        let args = json!({ "project": p["project"], "version": p["version"], "set": { set: to }, "unlock": if folder == "projects" { json!(["plate_size"]) } else { json!([]) } });
        let put = a.call("cad_propose", args).await.value;
        let done = a.call("cad_apply", applying(&put)).await.value;
        all.push((done, at, set));
    }
    drop(host);
    let mut before = Vec::new();
    for (_, at, set) in &all {
        let mut s = stored(at);
        let spec = match at.parent().and_then(Path::file_name).expect("a folder") {
            f if f == "projects" => "/project/draft/spec",
            f if f == "docks" => "/draft/spec",
            _ => "/spec",
        };
        let v = format!("{spec}/{}", set.replace('.', "/"));
        let v = s.pointer_mut(&v).expect("the figure");
        *v = json!(v.as_f64().expect("a number") + 0.5);
        fs::write(at, serde_json::to_vec_pretty(&s).expect("JSON")).expect("written");
        before.push(fs::read(at).expect("read"));
    }
    for ((p, at, _), was) in all.iter().zip(&before) {
        let undo = json!({ "project": p["project"], "version": p["version"] });
        let e = a.refused("cad_undo", undo.clone()).await;
        assert_eq!(
            (&e["code"], &e["current"]),
            (&json!("conflict"), &p["version"])
        );
        assert_eq!(&fs::read(at).expect("read"), was);
        // Once it has read what is there, it may.
        let now = a
            .call("cad_open", json!({ "project": p["project"] }))
            .await
            .value;
        assert_eq!(now["version"], p["version"]);
        assert_ne!(now["contentHash"], p["contentHash"]);
        a.call("cad_undo", undo).await;
    }
    a.stop().await;
}

/// Hands on what is asked at a port of its own to the workbench at `to`; the first answer to a
/// request at `lost` never comes back, as where that program dies once it has written.
fn between(
    to: u16,
    lost: &'static str,
) -> (Arc<Door>, Arc<AtomicUsize>, std::thread::JoinHandle<()>) {
    let door = Arc::new(Door::open(0).expect("a free port"));
    let count = Arc::new(AtomicUsize::new(0));
    let (own, asked) = (Arc::clone(&door), Arc::clone(&count));
    let all = Mutex::new(());
    let thread = std::thread::spawn(move || {
        own.each(|mut line| {
            let Ok(head) = line.head() else { return };
            let Ok(body) = line.body(&head, 1 << 24) else {
                return;
            };
            let _one = all.lock().expect("whole");
            let given = |n: &'static str| Some((n, head.header(n)?));
            let headers: Vec<_> = ["Authorization", "X-Client", "X-Job"]
                .into_iter()
                .filter_map(given)
                .collect();
            let body = (head.method != "GET").then_some(body.as_slice());
            let said = ask(
                to,
                &head.method,
                &head.path,
                &headers,
                body,
                Duration::from_secs(60),
            )
            .expect("it answers");
            if head.path.ends_with(lost) && asked.fetch_add(1, Ordering::SeqCst) == 0 {
                return;
            }
            line.answer(
                said.status,
                &[("Content-Type", "application/json")],
                &said.body,
                true,
            );
        });
    });
    (door, count, thread)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_whose_answer_is_lost_is_not_sent_again_and_is_told_as_unsure() {
    let dir = Dir::new();
    let host = workbench(&dir);
    let (door, asked, thread) = between(host.port(), "/apply");
    fs::write(dir.data().join("app.port"), url(door.port())).expect("written");
    let a = Agent::start(&dir, "a-client").await;
    assert_eq!(a.port().await, door.port());
    let p = a
        .call("cad_create_plate", json!({ "name": "Tấm" }))
        .await
        .value;
    let put = proposed(&a, &p, 180).await;
    let e = a.refused("cad_apply", applying(&put)).await;
    assert_eq!(e["code"], "unsure");
    assert_eq!(
        asked.load(Ordering::SeqCst),
        1,
        "it was sent again by itself"
    );
    // Read again, it was stored; and asked for again, it is not done twice.
    let now = a
        .call("cad_open", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(
        now["version"],
        json!(p["version"].as_u64().expect("a version") + 1)
    );
    let twice = a.call("cad_apply", applying(&put)).await.value;
    assert_eq!(
        (&twice["applied"]["already"], &twice["version"]),
        (&json!(true), &now["version"])
    );
    a.stop().await;
    drop(host);
    door.shut();
    thread.join().expect("it ends");
}

/// What a killed program left half written goes with the next agent that opens the folder, and not
/// with one that only reads.
#[tokio::test(flavor = "multi_thread")]
async fn only_an_agent_that_opens_the_folder_tidies_up_in_it() {
    let dir = Dir::new();
    let (mut owner, _) = Hand::start(&dir, &[]);
    told(&mut owner, "cad_create_plate", json!({ "name": "Tấm" }));
    owner.kill();
    let marks = |dir: &Dir| -> Vec<PathBuf> {
        let all = fs::read_dir(dir.data())
            .expect("there")
            .map(|e| e.expect("an entry").path());
        let mark = |p: &PathBuf| p.to_string_lossy().contains("app.run-");
        all.filter(mark).collect()
    };
    let left = marks(&dir);
    assert_eq!(left.len(), 1, "a killed run leaves its mark");
    let name = left[0]
        .file_name()
        .expect("a name")
        .to_string_lossy()
        .into_owned();
    let run = name.strip_prefix("app.run-").expect("a mark");
    let half = dir
        .data()
        .join("projects")
        .join(format!("p-0123456789ab.tmp-{run}-7"));
    let mine = dir.data().join("projects").join("p-0123456789ab.tmp-7");
    for f in [&half, &mine] {
        fs::write(f, "{").expect("written");
    }
    let r = Agent::with(&dir, "a-reader", &["--read-only"]).await;
    let e = r.refused("cad_list_projects", Value::Null).await;
    assert_eq!(e["code"], "notRunning");
    assert!(half.exists() && marks(&dir) == left);
    let a = Agent::start(&dir, "a-client").await;
    let list = a.call("cad_list_projects", Value::Null).await.value;
    assert_eq!(list["projects"].as_array().map(Vec::len), Some(1));
    assert!(!half.exists() && mine.exists());
    r.call("cad_list_projects", Value::Null).await;
    r.stop().await;
    a.stop().await;
    assert_eq!(marks(&dir), Vec::<PathBuf>::new());
}
