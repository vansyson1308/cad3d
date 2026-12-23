//! The list of who changed what, as the page's own writing makes it.

mod common;

use common::{Dir, Running};
use serde_json::{Value, json};

fn log(p: &Value) -> Vec<(u64, String, String)> {
    let text = |v: &Value| v.as_str().expect("text").to_string();
    let all = p["log"].as_array().expect("a list");
    all.iter()
        .map(|e| {
            (
                e["version"].as_u64().expect("a version"),
                text(&e["by"]),
                text(&e["what"]),
            )
        })
        .collect()
}

#[test]
fn typing_one_figure_is_listed_once() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = s.only_project();
    let path = format!("/api/projects/{}/draft", p["id"].as_str().expect("an id"));
    let mut draft = p["project"]["draft"].clone();
    let step = |label: &str| json!({ "label": label, "spec": draft["spec"], "locks": draft["locks"], "parent": draft["parent"] });
    let (x, y) = (step("Bước X B"), step("Bước Y B"));
    let mut version = 1;
    let mut write = |draft: &Value, undo: Value| {
        let body =
            json!({ "version": version, "draft": draft, "history": { "undo": undo, "redo": [] } });
        assert_eq!(s.send("PUT", &path, &body).status, 200);
        version += 1;
    };
    for v in [6.0, 65.0, 65.5] {
        draft["spec"]["b"]["pitchX"] = json!(v);
        write(&draft, json!([x]));
    }
    draft["spec"]["b"]["pitchY"] = json!(31.0);
    write(&draft, json!([x, y]));
    draft["note"] = json!("xong");
    write(&draft, json!([x, y]));
    let list = log(&s.only_project());
    let told: Vec<(u64, &str)> = list
        .iter()
        .map(|(v, _, what)| (*v, what.as_str()))
        .collect();
    assert_eq!(
        told,
        [
            (1, "Tạo dự án mẫu"),
            (4, "Bước X B"),
            (5, "Bước Y B"),
            (6, "Ghi chú")
        ]
    );
    assert!(list[1..].iter().all(|(_, by, _)| by == "browser"));
}

#[test]
fn a_project_from_before_there_was_a_list_opens() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let id = s.only_project()["id"].as_str().expect("an id").to_string();
    drop(s);
    let file = dir.projects().remove(0);
    let mut old: Value =
        serde_json::from_slice(&std::fs::read(&file).expect("the file")).expect("JSON");
    old.as_object_mut().expect("an object").remove("log");
    std::fs::write(&file, old.to_string()).expect("written");
    let s = Running::plain(&dir);
    assert_eq!(s.only_project()["log"], json!([]));
    let got = s.send(
        "PUT",
        &format!("/api/projects/{id}/name"),
        &json!({ "version": 1, "name": "Tên khác" }),
    );
    assert_eq!(got.status, 200);
    assert_eq!(log(&s.only_project()).len(), 1);
}
