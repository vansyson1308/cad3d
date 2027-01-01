//! `plate-studio verify`, run as another program runs it: by its exit code and its JSON, never by its
//! words. The words that were there before stay too, for those that already call it.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use common::Dir;
use parametric::journey::{Course, journey};
use parametric::model::Model;
use parametric::package::{Evidence, Saved, package};
use parametric::record::{record, sha256};
use parametric::review::examine;
use parametric::sweep::{Limits, sweep};
use plate_studio::verdict::{CODES, SCHEMA};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cad3d-mcp/fixtures");
const TRACE: &str = "morph-one/segment-tu-nhap.json";
const DIGIT: &str = "morph-one/goi-R1_mask127-63_60deg.zip";
const NOW: &str = "2026-12-26T08:00:00Z";

fn fixture(name: &str) -> PathBuf {
    Path::new(FIXTURES).join(name)
}

fn run(args: &[&Path], json: bool) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_plate-studio"));
    c.arg("verify").args(args);
    if json {
        c.arg("--json");
    }
    c.output().expect("the program runs")
}

/// What it says, with its exit code held to the one it names itself.
fn told(args: &[&Path]) -> Value {
    let out = run(args, true);
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    assert_eq!(text.lines().count(), 1, "one line: {text}");
    let v: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(v["schema"], SCHEMA);
    assert_eq!(v["exitCode"], json!(out.status.code()), "{v}");
    let keys: Vec<&String> = v.as_object().expect("an object").keys().collect();
    let due = [
        "exitCode",
        "geometryVerified",
        "holds",
        "kind",
        "notChecked",
        "package",
        "problems",
        "program",
        "schema",
        "trace",
        "traceState",
        "traceVerified",
        "verdict",
    ];
    let mut keys: Vec<&str> = keys.into_iter().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, due, "the same fields whatever comes of it");
    v
}

fn short(v: &Value) -> Value {
    let codes: Vec<&Value> = v["problems"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|p| &p["code"])
        .collect();
    json!([
        v["verdict"],
        v["kind"],
        v["geometryVerified"],
        v["traceVerified"],
        v["traceState"],
        codes
    ])
}

fn model() -> Model {
    let text = include_str!("../../parametric/tests/fixtures/lever.json");
    Model::read(&serde_json::from_str(text).expect("JSON")).expect("a model")
}

fn packed(dir: &Dir) -> PathBuf {
    let m = model();
    let s = Saved {
        project: "Cần gạt thử".into(),
        revision: "R1".into(),
        name: "Bản đầu".into(),
        note: String::new(),
        created_at: NOW.into(),
        content_hash: m.content_hash(),
        model: m.value(),
    };
    let yes = Evidence::new(&s.project, "R1", &s.content_hash, 3, NOW);
    let p = package(&Ctx::new(), &s, &yes, None, NOW).unwrap_or_else(|e| panic!("{e}"));
    let path = dir.0.join("gói có dấu.zip");
    std::fs::write(&path, p.bytes).expect("written");
    path
}

#[test]
fn the_three_kinds_from_before_are_told_apart_and_only_a_digit_has_a_trace() {
    for (file, kind) in [
        ("r1-r2/goi-R2.zip", "plate"),
        ("hs-06/goi-R1.zip", "plate"),
        ("lightdock/goi-R2.zip", "lightdock"),
    ] {
        let v = told(&[&fixture(file)]);
        let due = json!(["PASS", kind, true, null, "not-supported", []]);
        assert_eq!(short(&v), due, "{file}");
        assert_eq!(
            v["holds"]["contentHash"].as_str().map(str::len),
            Some(64),
            "{v}"
        );
        assert_eq!(v["holds"]["parts"], Value::Null);
        assert!(
            v["holds"]["stepReadBack"][0]["solids"].as_u64() >= Some(1),
            "{v}"
        );
    }
    // A trace that nothing could be held against leaves the question open. That is no pass.
    let v = told(&[&fixture("lightdock/goi-R2.zip"), &fixture(TRACE)]);
    let code = "trace_not_supported";
    let due = json!([
        "INCOMPLETE",
        "lightdock",
        true,
        null,
        "not-supported",
        [code]
    ]);
    assert_eq!(short(&v), due);
    assert!(
        v["notChecked"]
            .as_array()
            .is_some_and(|n| n.contains(&json!("mechanism")))
    );
}

#[test]
fn a_digit_is_held_to_its_trace_and_without_one_it_is_no_pass() {
    let digit = fixture(DIGIT);
    let v = told(&[&digit]);
    let due = json!(["INCOMPLETE", "digit", true, null, "missing", []]);
    assert_eq!(short(&v), due);
    assert_eq!(v["exitCode"], 3);

    let v = told(&[&digit, &fixture(TRACE)]);
    assert_eq!(
        short(&v),
        json!(["PASS", "digit", true, true, "verified", []])
    );
    assert_eq!(v["trace"]["sha256"], v["holds"]["traceSha256"]);

    // One bit of the file, not of what it means: a figure stays the same figure or not, both ways it
    // is another file.
    let dir = Dir::new();
    let mut bytes = std::fs::read(fixture(TRACE)).expect("the trace");
    let at = bytes.len() / 2;
    bytes[at] ^= 1;
    let other = dir.0.join("one-bit.json");
    std::fs::write(&other, bytes).expect("written");
    let v = told(&[&digit, &other]);
    let due = json!(["FAIL", "digit", true, false, "refused", ["trace_refused"]]);
    assert_eq!(short(&v), due);
}

#[test]
fn a_declared_model_says_its_parts_and_names_the_code_of_what_is_wrong() {
    let dir = Dir::new();
    let path = packed(&dir);
    let v = told(&[&path]);
    let due = json!(["PASS", "parametric", true, null, "not-supported", []]);
    assert_eq!(short(&v), due);
    let (parts, m) = (&v["holds"]["parts"], model());
    assert_eq!(parts["definitions"], json!(m.parts.len()));
    assert_eq!(parts["stillAssembly"], true);
    let solids: u64 = parts["bom"]
        .as_array()
        .expect("a table")
        .iter()
        .map(|r| r["quantity"].as_u64().expect("a count"))
        .sum();
    assert_eq!(parts["solids"], json!(solids));
    assert_eq!(v["holds"]["contentHash"], json!(m.content_hash()));

    // The words for people are there too, with nothing left out of them.
    let out = run(&[&path], false);
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        text.starts_with("Gói thiết kế tự do nguyên vẹn: Cần gạt thử • R1 • Bản đầu"),
        "{text}"
    );
    assert!(text.contains("Chưa kiểm chuyển động"), "{text}");

    let mut bytes = std::fs::read(&path).expect("the package");
    let cut = bytes.len() / 3;
    bytes[cut] ^= 0x10;
    let bad = dir.0.join("sửa.zip");
    std::fs::write(&bad, &bytes).expect("written");
    let v = told(&[&bad]);
    assert_eq!(v["verdict"], "FAIL", "{v}");
    assert_eq!(v["geometryVerified"], false);
    assert_eq!(v["holds"], Value::Null);
    let known: Vec<&str> = parametric::package::FAULTS
        .iter()
        .map(|f| f.0)
        .chain(CODES.iter().map(|c| c.0))
        .collect();
    for p in v["problems"].as_array().expect("a list") {
        assert!(
            known.contains(&p["code"].as_str().unwrap_or_default()),
            "{p}"
        );
        assert!(p["message"].as_str().is_some_and(|m| !m.is_empty()));
    }
    assert!(!v["problems"].as_array().expect("a list").is_empty());
    assert_eq!(run(&[&bad], false).status.code(), Some(1));
}

#[test]
fn a_motion_is_no_pass_where_its_own_scan_left_the_way_open() {
    let text = include_str!("../../parametric/tests/fixtures/two-slides.json");
    let m = Model::read(&serde_json::from_str(text).expect("JSON")).expect("a model");
    let ctx = Ctx::new();
    let e = examine(&ctx, &m).expect("it is looked at");
    let saved = Saved {
        project: "Cơ cấu thử".into(),
        revision: "R1".into(),
        name: "Mốc đầu".into(),
        note: String::new(),
        created_at: NOW.into(),
        content_hash: m.content_hash(),
        model: m.value(),
    };
    let dir = Dir::new();
    let made = |wall_time: Option<Duration>| {
        let limits = Limits {
            wall_time,
            ..Limits::default()
        };
        let swept = sweep(&ctx, &e, (0.0, 360.0), limits).expect("it is scanned");
        let yes = Evidence::new(&saved.project, "R1", &saved.content_hash, 1, NOW);
        let yes = yes.with_path(Some(swept.seen().expect("nothing bars it")));
        let course = Course {
            angles: vec![0.0, 90.0],
            steps: Vec::new(),
        };
        let sources = record(&m, |_| json!({ "by": "unknown" }));
        let yes = yes.with_sources(Some(sha256(&sources)));
        let of = (&saved, &e);
        let j = journey(&ctx, of, Some(&yes), Some(&swept), course, Some(&sources));
        let path = dir.0.join("hành trình.zip");
        std::fs::write(&path, j.expect("a package").bytes).expect("written");
        told(&[&path])
    };
    // The same in words, for a person at a terminal: what is concluded, and an exit code that says it.
    let words = |code: i32, due: &[&str]| {
        let out = run(&[&dir.0.join("hành trình.zip")], false);
        let text = String::from_utf8(out.stdout).expect("UTF-8");
        assert_eq!(out.status.code(), Some(code), "{text}");
        for d in due {
            assert!(text.contains(d), "no “{d}” in {text}");
        }
    };
    let v = made(None);
    let due = json!(["PASS", "motion", true, null, "not-supported", []]);
    assert_eq!(short(&v), due);
    words(0, &["Cơ cấu thử • R1", "Kết luận       đạt cả hành trình"]);
    // This program has the time that one had not, and shows all of it. The package does not.
    let v = made(Some(Duration::ZERO));
    let open = json!(["path_not_proven"]);
    let due = json!(["INCOMPLETE", "motion", false, null, "not-supported", open]);
    assert_eq!(short(&v), due);
    let states = &v["holds"]["motion"]["states"];
    assert_eq!(states["pathCoverage"], "partial");
    assert_eq!(states["geometryVerified"], false);
    words(3, &["CHƯA CHỨNG MINH", "path_not_proven"]);
}

#[test]
fn what_is_no_package_and_what_is_not_there_are_two_answers() {
    let dir = Dir::new();
    let path = dir.0.join("không phải gói.zip");
    std::fs::write(&path, b"PK not at all").expect("written");
    let due = json!(["FAIL", null, false, null, "not-checked", ["kind_unknown"]]);
    assert_eq!(short(&told(&[&path])), due);

    let gone = dir.0.join("không có.zip");
    let v = told(&[&gone]);
    let due = json!([null, null, null, null, "not-checked", ["unreadable"]]);
    assert_eq!(short(&v), due);
    assert_eq!(v["exitCode"], 2);
    // Before there was JSON a missing file ended in 1, and it still does.
    assert_eq!(run(&[&gone], false).status.code(), Some(1));
}
