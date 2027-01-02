//! Which workbench a client works through. The code of a folder is made from its path, and two
//! folders can have one path where programs see the disk differently, so it proves nothing. What
//! tells is the run of the workbench: made anew each time one opens, the same for all who work
//! through it, and read from it while it is asked.

mod common;

use common::{Agent, Dir, Hand, json_of, page};
use plate_studio::place::{Host, Own};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn workbench(dir: &Path, port: u16) -> Host {
    let own = Own {
        port: Some(port),
        ..Own::default()
    };
    Host::open(dir, own).expect("the folder is free")
}

/// What the page is told by the workbench at `port`.
fn studio(port: u16) -> Value {
    json_of(&page(port, "GET", "/api/meta", Value::Null))
}

async fn seen(a: &Agent) -> Value {
    a.call("cad_capabilities", Value::Null).await.value
}

fn port_of(can: &Value) -> u16 {
    let url = can["workbench"]["url"].as_str().expect("an address");
    let port = url.trim_end_matches('/').rsplit(':').next();
    port.and_then(|p| p.parse().ok()).expect("a port")
}

/// Every file of `dir`, whole.
fn files(dir: &Path) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    for e in fs::read_dir(dir).expect("a folder") {
        let at = e.expect("an entry").path();
        if at.is_dir() {
            all.extend(files(&at));
        } else {
            all.extend(fs::read(&at));
        }
    }
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn all_who_work_through_one_workbench_are_told_its_run_and_the_next_has_another() {
    let dir = Dir::new();
    let host = workbench(&dir.data(), 0);
    let one = Agent::start(&dir, "claude-code").await;
    let two = Agent::start(&dir, "codex").await;
    let there = studio(host.port())["run"].clone();
    let run = there.as_str().expect("a run").to_owned();
    assert!(
        run.len() == 16 && run.bytes().all(|b| b.is_ascii_hexdigit()),
        "{run}"
    );
    for a in [&one, &two] {
        let can = seen(a).await;
        assert_eq!(can["workbench"]["run"], there);
        assert_eq!(can["workspace"]["id"], studio(host.port())["place"]);
    }
    one.call("cad_create_lightdock", json!({ "name": "Đèn" }))
        .await;
    assert_eq!(seen(&two).await["workbench"]["run"], there);
    // It lets nobody in, and nothing is kept of it.
    let key = fs::read_to_string(dir.data().join("app.key")).expect("a key");
    assert!(!key.contains(&run));
    let kept = files(&dir.data());
    assert!(!kept.is_empty());
    let holds = |f: &Vec<u8>| f.windows(run.len()).any(|w| w == run.as_bytes());
    assert!(!kept.iter().any(holds), "the run was written down");

    // The workbench ends and a client opens the next: what was told of the last is over.
    drop(host);
    let now = seen(&one).await;
    assert_eq!(now["workbench"]["servedByThisProcess"], true);
    let next = now["workbench"]["run"].as_str().expect("a run");
    assert_ne!(next, run);
    assert_eq!(seen(&two).await["workbench"]["run"], next);
    assert_eq!(studio(port_of(&now))["run"], next);
    one.stop().await;
    two.stop().await;
}

/// The port of a workbench that closed goes to the one of another folder. The address is the same,
/// and only the run says that it is another.
#[tokio::test(flavor = "multi_thread")]
async fn a_port_that_another_workbench_took_over_is_told_apart() {
    let (first, second) = (Dir::new(), Dir::new());
    let host = workbench(&first.data(), 0);
    let port = host.port();
    let a = Agent::start(&first, "claude-code").await;
    let was = seen(&a).await;
    a.stop().await;
    drop(host);
    let _host = workbench(&second.data(), port);
    let b = Agent::start(&second, "codex").await;
    let now = seen(&b).await;
    assert_eq!(was["workbench"]["url"], now["workbench"]["url"]);
    assert_ne!(was["workbench"]["run"], now["workbench"]["run"]);
    assert!(now["workbench"]["run"].is_string());
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn where_nobody_has_the_folder_open_there_is_no_run() {
    let dir = Dir::new();
    let a = Agent::with(&dir, "reader", &["--read-only"]).await;
    let can = seen(&a).await;
    assert_eq!(can["workbench"]["open"], false);
    assert_eq!(can["workbench"].get("run"), Some(&Value::Null));
    a.stop().await;
}

/// An owner that is killed leaves its key and its port behind: neither is taken for a run.
#[tokio::test(flavor = "multi_thread")]
async fn the_run_of_a_workbench_that_was_killed_is_told_no_more() {
    let dir = Dir::new();
    let (mut owner, _) = Hand::start(&dir, &[]);
    let said = owner.tool("cad_capabilities", json!({}));
    let was = said["structuredContent"]["workbench"]["run"].clone();
    let a = Agent::start(&dir, "a-client").await;
    assert_eq!(seen(&a).await["workbench"]["run"], was);
    owner.kill();
    let now = seen(&a).await;
    assert!(was.is_string() && now["workbench"]["run"].is_string());
    assert_ne!(now["workbench"]["run"], was);
    assert_eq!(studio(port_of(&now))["run"], now["workbench"]["run"]);
    a.stop().await;
}

/// No word an agent is given says that the code of the folder is enough, and where it is told of the
/// code it is told what proves more.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_is_told_that_the_code_of_a_folder_proves_nothing() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "claude-code").await;
    let tools = a.tools().await;
    let all = serde_json::to_string(&tools).expect("JSON") + &a.about().to_string();
    for wrong in [
        "same workspace id work on the same",
        "the same for every program",
    ] {
        assert!(!all.contains(wrong), "{wrong}");
    }
    let can = tools.iter().find(|t| t.name == "cad_capabilities");
    let can = can.expect("it is there").description.clone();
    let can = can.expect("words");
    assert!(
        can.contains("workbench.run") && can.contains("only a hint"),
        "{can}"
    );
    let lost = json!({ "project": "p-000000000000" });
    let e = a.refused("cad_open", lost).await;
    assert_eq!(e["code"], "notFound", "{e}");
    let way = e["recovery"].as_str().expect("words");
    assert!(way.contains("workbench.run"), "{way}");
    a.stop().await;
}
