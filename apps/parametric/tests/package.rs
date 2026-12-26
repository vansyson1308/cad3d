//! The package of a saved model: what is in it, that it opens again, and that a package with a part
//! of it changed does not, its checksums worked out again or not.

mod common;

use std::io::{Cursor, Read, Write};

use common::*;
use lightdock::spec::sha256_hex;
use parametric::model::Model;
use parametric::package::{Evidence, PackageError, Refused, Saved, package, verify};
use parametric::picture::{Look, pictures};
use parametric::record;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const NOW: &str = "2026-12-26T08:00:00Z";

fn saved(m: &Model, revision: &str) -> (Saved, Evidence) {
    let s = Saved {
        project: "Giá đỡ thử".into(),
        revision: revision.into(),
        name: "Bản đầu".into(),
        note: String::new(),
        created_at: NOW.into(),
        content_hash: m.content_hash(),
        model: m.value(),
    };
    let yes = Evidence::new(&s.project, revision, &s.content_hash, 3, NOW);
    (s, yes)
}

fn packed(m: &Model, revision: &str) -> parametric::package::Package {
    let (s, yes) = saved(m, revision);
    package(&Ctx::new(), &s, &yes, None, NOW).unwrap_or_else(|e| panic!("{e}"))
}

type Files = Vec<(String, Vec<u8>)>;

fn unzip(bytes: &[u8]) -> Files {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let n = z.len();
    let one = |k| {
        let mut f = z.by_index(k).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        (f.name().unwrap().into_owned(), data)
    };
    (0..n).map(one).collect()
}

/// Packs `files` again with the checksums of the manifest worked out anew.
fn again(mut files: Files) -> Vec<u8> {
    let at = files.iter().position(|f| f.0 == "manifest.json").unwrap();
    let mut m: Value = serde_json::from_slice(&files[at].1).unwrap();
    for f in m["files"].as_array_mut().unwrap() {
        if let Some(data) = files.iter().find(|x| f["path"] == json!(x.0)) {
            f["sha256"] = json!(sha256_hex(&data.1));
            f["bytes"] = json!(data.1.len());
        }
    }
    files[at].1 = serde_json::to_vec_pretty(&m).unwrap();
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(&data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn faults(bytes: &[u8]) -> Vec<String> {
    match verify(bytes, &Ctx::new()) {
        Ok(_) => Vec::new(),
        Err(Refused::Faults(f)) => f.iter().map(|f| f.code.to_string()).collect(),
        Err(Refused::Canceled) => panic!("canceled"),
    }
}

#[test]
fn a_package_has_each_part_once_and_the_whole_and_opens_again() {
    let p = packed(&stand(), "R1");
    let names: Vec<String> = unzip(&p.bytes).into_iter().map(|f| f.0).collect();
    let stem = "Gia-do-thu_R1";
    assert_eq!(
        names,
        [
            &format!("{stem}_part-bracket.step"),
            &format!("{stem}_part-flange.step"),
            &format!("{stem}_part-sleeve.step"),
            &format!("{stem}_assembly.step"),
            "project.json",
            "review.json",
            "bom.csv",
            "manifest.json",
        ]
    );
    let m = json!(p.manifest);
    assert_eq!(m["assembly"]["definitions"], 3);
    assert_eq!(m["assembly"]["occurrences"], 7);
    assert_eq!(
        m["parameters"]["pitch"],
        json!({ "value": 72, "kind": "angle", "unit": "deg" })
    );
    let table = String::from_utf8(unzip(&p.bytes).swap_remove(6).1).unwrap();
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(
        lines[3].starts_with(
            "3,sleeve,Ống lót,5,sleeve.1 sleeve.2 sleeve.3 sleeve.4 sleeve.5,527.787566,,"
        ),
        "{}",
        lines[3]
    );
    let back = verify(&p.bytes, &Ctx::new()).unwrap();
    assert_eq!(Model::read(&back.saved.model).unwrap(), stand());
    // The same revision packed again as of the same time is the same file.
    assert_eq!(packed(&stand(), "R1").bytes, p.bytes);
    if let Ok(out) = std::env::var("PACKAGE_OUT") {
        std::fs::write(format!("{out}/{}", p.file_name), &p.bytes).unwrap();
        for (m, r) in [
            (stand_of(7, 4.0, 24.0, 13.0), "R2"),
            (model(&json_of(include_str!("fixtures/lever.json"))), "R3"),
        ] {
            let p = packed(&m, r);
            std::fs::write(format!("{out}/{}", p.file_name), &p.bytes).unwrap();
        }
    }
}

#[test]
fn a_package_of_the_second_form_has_who_gave_its_figures() {
    let m = stand();
    let (s, yes) = saved(&m, "R1");
    let from = |by: &str| {
        let shown = json!({ "by": by, "evidence": { "kind": "words", "words": "bản vẽ" } });
        record::record(&m, |path| match path {
            "parameters.D" => shown.clone(),
            _ => json!({ "by": "unknown" }),
        })
    };
    let sources = from("user");
    let yes = yes.with_sources(Some(record::sha256(&sources)));
    let made = |sources: Option<&Value>| package(&Ctx::new(), &s, &yes, sources, NOW);
    let p = made(Some(&sources)).unwrap();
    assert_eq!(json!(p.manifest)["schemaVersion"], 2);
    let files = unzip(&p.bytes);
    let at = files.iter().position(|f| f.0 == "sources.json").unwrap();
    assert_eq!(files[at].1, record::bytes(&sources));
    assert_eq!(faults(&again(files.clone())), Vec::<String>::new());
    // Said by another, it is not what the person said yes to.
    for other in [None, Some(&from("agent"))] {
        assert!(matches!(made(other), Err(PackageError::Altered)));
    }
    let mut changed = files.clone();
    changed[at].1 = record::bytes(&from("agent"));
    assert_eq!(faults(&again(changed)), ["sources_mismatch"]);
    let mut gone = files.clone();
    gone.remove(at);
    assert_eq!(faults(&again(gone)), ["files_mismatch"]);
}

#[test]
fn a_shape_of_cones_and_rounds_reads_back_too() {
    let p = packed(&model(&json_of(include_str!("fixtures/lever.json"))), "R1");
    assert!(faults(&p.bytes).is_empty());
}

#[test]
fn what_is_not_ready_is_not_packed() {
    let to = set(&[(
        "occurrences.stray",
        json!({ "part": "sleeve", "place": [{ "translate": [24, 9.5, 0] }] }),
    )]);
    let m = parametric::edit::edited(&stand(), &to).unwrap();
    let (s, yes) = saved(&m, "R1");
    let e = package(&Ctx::new(), &s, &yes, None, NOW).unwrap_err();
    assert!(
        matches!(&e, PackageError::Blocked(p) if p.iter().all(|p| p.code == "interference")),
        "{e:?}"
    );
    // An approval of something else is none.
    let (s, _) = saved(&stand(), "R1");
    let other = Evidence::new(&s.project, "R2", &s.content_hash, 3, NOW);
    assert!(matches!(
        package(&Ctx::new(), &s, &other, None, NOW),
        Err(PackageError::Altered)
    ));
    let mut changed = s.clone();
    changed.model["parameters"]["x"]["value"] = json!(1);
    let yes = Evidence::new(&s.project, "R1", &s.content_hash, 3, NOW);
    assert!(matches!(
        package(&Ctx::new(), &changed, &yes, None, NOW),
        Err(PackageError::Altered)
    ));
}

#[test]
fn a_package_changed_in_one_place_is_refused_though_its_checksums_fit() {
    let whole = unzip(&packed(&stand(), "R1").bytes);
    assert!(faults(&again(whole.clone())).is_empty());
    let other = unzip(&packed(&stand_of(5, -5.0, 21.0, 13.0), "R1").bytes);
    let at = |name: &str| whole.iter().position(|f| f.0.ends_with(name)).unwrap();
    let swap = |name: &str| {
        let mut f = whole.clone();
        f[at(name)].1 = other[at(name)].1.clone();
        again(f)
    };
    let edit = |name: &str, from: &str, to: &str| {
        let mut f = whole.clone();
        let text = String::from_utf8(f[at(name)].1.clone()).unwrap();
        assert!(text.contains(from), "{from} is not in {name}");
        f[at(name)].1 = text.replacen(from, to, 1).into_bytes();
        again(f)
    };
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        (
            "another bracket",
            swap("part-bracket.step"),
            "step_mismatch",
        ),
        ("another assembly", swap("assembly.step"), "step_mismatch"),
        ("a list of other parts", swap("bom.csv"), "bom_mismatch"),
        ("another review", swap("review.json"), "review_mismatch"),
        (
            "another project file",
            swap("project.json"),
            "identity_mismatch",
        ),
        (
            "another manifest",
            swap("manifest.json"),
            "identity_mismatch",
        ),
        (
            "a renamed occurrence",
            edit("assembly.step", "'sleeve.3'", "'sleeve.9'"),
            "step_mismatch",
        ),
        (
            "two sleeves that changed places",
            {
                let mut f = whole.clone();
                let text = String::from_utf8(f[at("assembly.step")].1.clone()).unwrap();
                let text = text
                    .replace("'sleeve.3'", "'@'")
                    .replace("'sleeve.4'", "'sleeve.3'")
                    .replace("'@'", "'sleeve.4'");
                f[at("assembly.step")].1 = text.into_bytes();
                again(f)
            },
            "step_mismatch",
        ),
        (
            "metres for millimetres",
            edit("part-sleeve.step", ".MILLI.,.METRE.", "$,.METRE."),
            "step_mismatch",
        ),
        (
            "an origin 1 mm off in the manifest",
            edit("manifest.json", "22.256731878771", "23.256731878771"),
            "manifest_mismatch",
        ),
        (
            "another quantity",
            edit("bom.csv", "Ống lót,5,", "Ống lót,6,"),
            "bom_mismatch",
        ),
        (
            "another time of approval",
            edit(
                "manifest.json",
                "\"approvedAt\": \"2026-12-26",
                "\"approvedAt\": \"2026-12-25",
            ),
            "approval_mismatch",
        ),
        (
            "a claim of a check that was not made",
            edit(
                "manifest.json",
                "Độ bền, tải trọng và vật liệu",
                "Không có gì",
            ),
            "manifest_mismatch",
        ),
        (
            "a model with a figure changed",
            edit("project.json", "\"value\": 8.4", "\"value\": 8.5"),
            "identity_mismatch",
        ),
        (
            "another version",
            edit(
                "manifest.json",
                "\"schemaVersion\": 1",
                "\"schemaVersion\": 3",
            ),
            "format_unknown",
        ),
        (
            "the second form without what it has more",
            edit(
                "manifest.json",
                "\"schemaVersion\": 1",
                "\"schemaVersion\": 2",
            ),
            "files_mismatch",
        ),
        (
            "a file more",
            {
                let mut f = whole.clone();
                f.push(("extra.txt".into(), b"x".to_vec()));
                again(f)
            },
            "files_mismatch",
        ),
        (
            "a file less",
            {
                let mut f = whole.clone();
                f.remove(at("part-flange.step"));
                again(f)
            },
            "files_mismatch",
        ),
    ];
    for (what, bytes, code) in cases {
        let is = faults(&bytes);
        assert!(is.iter().any(|c| c == code), "{what}: {is:?}, not {code}");
    }
    assert_eq!(faults(b"no zip"), ["archive_unreadable"]);
}

#[test]
fn pictures_are_of_the_solids_and_show_what_is_wrong() {
    let e = made(&stand());
    let look: Look = serde_json::from_value(json!({
        "views": ["iso", "top", "front"], "cut": null, "ghost": ["flange"], "only": []
    }))
    .unwrap();
    let style = cad3d_model::view::Style {
        width: 900,
        height: 640,
        hidden: false,
    };
    let (shots, legend) = pictures(&Ctx::new(), &e, &look, "STAND R1", style).unwrap();
    assert_eq!(shots.len(), 3);
    assert!(
        legend
            .iter()
            .any(|l| l.contains("148 X 100 X 14 MM, 7 SOLIDS OF 3 PARTS")),
        "{legend:?}"
    );
    let to = set(&[(
        "occurrences.stray",
        json!({ "part": "sleeve", "place": [{ "translate": [24, 9.5, 0] }] }),
    )]);
    let bad = made(&parametric::edit::edited(&stand(), &to).unwrap());
    let cut: Look = serde_json::from_value(json!({
        "views": ["front"], "cut": { "axis": "y", "at": 9.5 }, "ghost": [], "only": []
    }))
    .unwrap();
    let (cuts, legend) =
        pictures(&Ctx::new(), &bad, &cut, "STAND, ONE SLEEVE TOO MANY", style).unwrap();
    assert!(legend.iter().any(|l| l.contains("SHARE")), "{legend:?}");
    if let Ok(out) = std::env::var("PACKAGE_OUT") {
        for (v, s) in shots.iter().chain(&cuts) {
            std::fs::write(format!("{out}/{}-{}.png", v.name(), s.png.len()), &s.png).unwrap();
        }
    }
}
