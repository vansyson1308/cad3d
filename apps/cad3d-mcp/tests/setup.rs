//! What a user meets who has just set it up: a folder that is not the one they meant, a program
//! that was left behind, variables a client does not hand on. It says so, and how to put it right.

mod common;

use std::path::Path;
use std::process::{Command, Stdio};

use common::{Agent, Dir, Hand};
use plate_studio::key::Key;
use plate_studio::store::place;
use serde_json::{Value, json};

/// The words of `e` that say how to go on.
fn recovery(e: &Value) -> &str {
    e["recovery"].as_str().expect("words")
}

#[test]
fn without_a_folder_to_keep_projects_in_it_ends_and_makes_none_where_it_was_started() {
    let dir = Dir::new();
    let mut c = Command::new(env!("CARGO_BIN_EXE_cad3d-mcp"));
    c.current_dir(&dir.0).env_clear().stdin(Stdio::null());
    if let Some(root) = std::env::var_os("SystemRoot") {
        c.env("SystemRoot", root);
    }
    let out = c.output().expect("it runs");
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!out.status.success() && out.stdout.is_empty(), "{said}");
    assert!(said.contains("give --data-dir"), "{said}");
    let left = std::fs::read_dir(&dir.0).expect("a folder").count();
    assert_eq!(left, 0, "it wrote where it was started");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_that_is_not_here_is_refused_with_the_folder_that_was_looked_in() {
    let (app, dir) = (Dir::new(), Dir::new());
    let other = Agent::start(&app, "the-app").await;
    let made = other.call("cad_create_plate", json!({ "name": "Ở kho kia" }));
    let id = made.await.value["project"].clone();
    let a = Agent::start(&dir, "a-client").await;
    for tool in ["cad_open", "cad_evaluate"] {
        let e = a.refused(tool, json!({ "project": id })).await;
        assert_eq!(e["code"], "notFound", "{e}");
        let here = json!({ "id": place(&dir.data()), "folder": dir.data().display().to_string() });
        assert_eq!(e["workspace"], here, "{e}");
        assert!(recovery(&e).contains("--data-dir"), "{e}");
    }
    a.stop().await;
    other.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_cannot_be_opened_is_named_with_how_to_put_it_right() {
    let dir = Dir::new();
    std::fs::write(dir.data(), "a file, no folder").expect("written");
    let a = Agent::start(&dir, "a-client").await;
    for tool in ["cad_capabilities", "cad_list_projects"] {
        let e = a.refused(tool, Value::Null).await;
        assert_eq!(e["code"], "shut", "{e}");
        let folder = dir.data().display().to_string();
        assert_eq!(e["workspace"], json!({ "id": null, "folder": folder }));
        assert!(recovery(&e).contains("--data-dir"), "{e}");
    }
    a.stop().await;
    let kept = std::fs::read_to_string(dir.data()).expect("still there");
    assert_eq!(kept, "a file, no folder");
}

#[test]
fn it_tells_on_standard_error_what_it_works_with_and_nobodys_key() {
    let dir = Dir::new();
    let ask = |h: &mut Hand| h.tool("cad_capabilities", json!({}))["structuredContent"].clone();
    let (mut one, _) = Hand::start(&dir, &["--exports-dir", "packages"]);
    let can = ask(&mut one);
    let (mut two, _) = Hand::start(&dir, &[]);
    assert_eq!(ask(&mut two)["workbench"]["url"], can["workbench"]["url"]);
    let key = Key::left(&dir.data()).expect("a key");
    let (well, second) = two.end();
    assert!(well);
    let (well, first) = one.end();
    assert!(well);
    let url = can["workbench"]["url"].as_str().expect("an address");
    let id = place(&dir.data());
    for (said, how) in [(&first, "opened"), (&second, "joined")] {
        let folder = dir.data().display().to_string();
        assert!(said.contains(&folder), "{said}");
        let line = said.lines().find(|l| l.contains(url)).expect("a line");
        assert!(line.contains(how) && line.contains(&id), "{line}");
        assert!(!said.contains(&key), "the key is in the log");
        assert!(said.lines().all(|l| l.starts_with("cad3d-mcp: ")), "{said}");
    }
    // Another client may be started elsewhere and mean another folder by the same words.
    assert!(first.contains("whole path"), "{first}");
    assert!(!second.contains("whole path"), "{second}");
}

/// Copies the server alone into `to`, as somebody does who takes one of the two programs along.
fn alone(to: &Path) -> std::path::PathBuf {
    std::fs::create_dir(to).expect("made");
    let at = to.join(format!("cad3d-mcp{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_cad3d-mcp"), &at).expect("copied");
    at
}

#[test]
fn a_program_that_is_not_beside_it_is_missed_by_name() {
    let dir = Dir::new();
    let at = alone(&dir.0.join("Chỉ một chương trình"));
    let app = at.with_file_name(format!("plate-studio{}", std::env::consts::EXE_SUFFIX));
    let (mut h, _) = Hand::of(&at, &dir, &["--read-only"]);
    let said = h.tool("cad_list_projects", json!({}));
    let text = said["content"][0]["text"].as_str().expect("text");
    let e = serde_json::from_str::<Value>(text).expect("JSON")["error"].clone();
    assert_eq!(e["code"], "notRunning");
    assert!(recovery(&e).contains(&app.display().to_string()), "{e}");
    let can = h.tool("cad_capabilities", json!({}));
    assert_eq!(can["structuredContent"]["workbench"]["app"], Value::Null);
    assert!(h.end().0);
    // It opens the workbench by itself, and needs the other for nothing else.
    let (mut h, _) = Hand::of(&at, &dir, &[]);
    let can = h.tool("cad_capabilities", json!({}))["structuredContent"].clone();
    assert_eq!(can["workbench"]["servedByThisProcess"], true);
    std::fs::write(&app, "").expect("written");
    let can = h.tool("cad_capabilities", json!({}))["structuredContent"].clone();
    assert_eq!(can["workbench"]["app"], app.display().to_string());
    assert!(h.end().0);
}
