//! Changes made by name, as a program other than the page makes them, and the list of who
//! changed what.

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
fn an_edit_by_name_is_one_step_back_and_leaves_the_rest() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let p = s.only_project();
    let path = format!("/api/projects/{}", p["id"].as_str().expect("an id"));
    let edit = |body: Value| s.post(&format!("{path}/edit"), &body);
    let got = edit(json!({ "version": 1, "set": { "b.pitchX": 66 }, "by": "một  công\ncụ" }));
    assert_eq!(got.status, 200);
    let now = got.json();
    let mut want = p["project"]["draft"].clone();
    want["spec"]["b"]["pitchX"] = json!(66.0);
    assert_eq!(now["project"]["draft"], want);
    assert_eq!(now["evaluation"]["rulesOk"], false);
    assert_eq!(now["history"]["undo"].as_array().map(Vec::len), Some(1));
    let (version, by, what) = log(&now).pop().expect("an entry");
    assert_eq!(
        (version, by.as_str(), what.as_str()),
        (2, "một công cụ", "b.pitchX = 66")
    );

    // A note or a baseline alone is no step of the figures.
    let now = edit(json!({ "version": 2, "note": "hỏi khách" })).json();
    assert_eq!(now["history"]["undo"].as_array().map(Vec::len), Some(1));
    assert_eq!(now["project"]["draft"]["note"], "hỏi khách");

    // Back to R1's figures, as a step of its own, going on from R1.
    let now = edit(json!({ "version": 3, "from": "R1" })).json();
    assert_eq!(
        now["project"]["draft"]["spec"],
        p["project"]["draft"]["spec"]
    );
    let back = s
        .post(&format!("{path}/step"), &json!({ "version": 4 }))
        .json();
    assert_eq!(back["project"]["draft"]["spec"]["b"]["pitchX"], 66.0);
    assert_eq!(
        log(&back).pop().expect("an entry").2,
        "Hoàn tác: Sửa tiếp từ R1"
    );
    let on = s
        .post(
            &format!("{path}/step"),
            &json!({ "version": 5, "forward": true }),
        )
        .json();
    assert_eq!(on["project"]["draft"], now["project"]["draft"]);

    for (body, status) in [
        (json!({ "version": 6 }), 400),
        (json!({ "version": 5, "set": { "b.pitchX": 70 } }), 409),
        (json!({ "version": 6, "from": "R9" }), 422),
        (json!({ "version": 6, "baseline": "R9" }), 422),
        (json!({ "version": 6, "set": { "b.pitchx": 70 } }), 422),
        (
            json!({ "version": 6, "set": { "locks.aPattern": false } }),
            422,
        ),
        (json!({ "version": 6, "sets": {} }), 400),
    ] {
        assert_eq!(edit(body.clone()).status, status, "{body}");
    }
    assert_eq!(s.only_project()["version"], 6);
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
    let got = s.post(
        &format!("/api/projects/{id}/edit"),
        &json!({ "version": 1, "note": "a" }),
    );
    assert_eq!(log(&got.json()).len(), 1);
}
