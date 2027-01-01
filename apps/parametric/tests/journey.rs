//! What is handed over of a motion: made, opened again by its receiver, and refused where a figure
//! of it was changed and every checksum put right again.

mod common;

use std::io::{Cursor, Read, Write};
use std::time::{Duration, Instant};

use common::*;
use lightdock::spec::sha256_hex;
use parametric::conclusion::{Conclusion, Status};
use parametric::journey::{
    Course, Journey, MAX_ROWS, MAX_STEPS, Opened, is_journey, journey, verify,
    verify_but_for_the_scan,
};
use parametric::package::{Evidence, PackageError, Refused, Saved, package};
use parametric::record;
use parametric::review::Examined;
use parametric::sweep::{Limits, Swept, sweep};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const NOW: &str = "2026-12-26T08:00:00Z";

/// A model with what was found of it, and the yes of a person where there can be one.
struct Made {
    saved: Saved,
    examined: Examined,
    swept: Swept,
    yes: Option<Evidence>,
    /// Who gave its figures: all but one came from nobody knows where.
    sources: Value,
}

fn of(v: &Value) -> Made {
    within(v, Limits::default())
}

/// The same, with a scan that may go on for no longer than `limits` say.
fn within(v: &Value, limits: Limits) -> Made {
    let m = model(v);
    let examined = made(&m);
    let plan = &examined.study.as_ref().expect("it moves").plan;
    let whole = (plan.from, plan.to);
    let swept = sweep(&Ctx::new(), &examined, whole, limits).expect("it is scanned");
    let saved = Saved {
        project: "Cơ cấu thử".into(),
        revision: "R1".into(),
        name: "Mốc đầu".into(),
        note: String::new(),
        created_at: NOW.into(),
        content_hash: m.content_hash(),
        model: m.value(),
    };
    let first = m
        .parameters
        .keys()
        .next()
        .map(|id| format!("parameters.{id}"));
    let sources = record::record(&m, |path| match first.as_deref() == Some(path) {
        true => json!({ "by": "user", "evidence": { "kind": "words", "words": "tin nhắn đầu" } }),
        false => json!({ "by": "unknown" }),
    });
    let yes = swept.seen().map(|seen| {
        let hash = &saved.content_hash;
        let yes = Evidence::new(&saved.project, "R1", hash, 1, NOW).with_path(Some(seen));
        yes.with_sources(Some(record::sha256(&sources)))
    });
    Made {
        sources,
        saved,
        examined,
        swept,
        yes,
    }
}

fn slides() -> Value {
    json_of(include_str!("fixtures/two-slides.json"))
}

fn post() -> Value {
    json_of(include_str!("fixtures/post-between.json"))
}

fn course(n: u32, step: f64, steps: &[f64]) -> Course {
    Course {
        angles: (0..=n).map(|k| f64::from(k) * step).collect(),
        steps: steps.to_vec(),
    }
}

fn packed(m: &Made, yes: Option<&Evidence>, c: Course) -> Result<Journey, PackageError> {
    let of = (&m.saved, &m.examined);
    journey(&Ctx::new(), of, yes, Some(&m.swept), c, Some(&m.sources))
}

/// The yes to `m` as one was given before there was a word on who gave the figures.
fn of_old(m: &Made) -> Evidence {
    m.yes.clone().expect("nothing bars it").with_sources(None)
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

fn json_in(files: &Files, name: &str) -> Value {
    let f = files.iter().find(|f| f.0 == name).unwrap();
    serde_json::from_slice(&f.1).unwrap()
}

/// `files` with the JSON file `name` changed by `to`.
fn with(files: &Files, name: &str, to: impl FnOnce(&mut Value)) -> Files {
    let mut out = files.clone();
    let mut v = json_in(files, name);
    to(&mut v);
    let f = out.iter_mut().find(|f| f.0 == name).unwrap();
    f.1 = serde_json::to_vec_pretty(&v).unwrap();
    out
}

/// `files` with a yes that is of the scan in them as it now is, as whoever forges one can work out.
fn seen_so(files: &Files) -> Files {
    let scan = json_in(files, "scan.json");
    with(files, "manifest.json", |m| {
        let e: Evidence = serde_json::from_value(m["approval"].clone()).unwrap();
        let mut path = json!(e.path);
        for k in ["scanner", "from", "to", "coverage", "verdict"] {
            path[k] = scan[k].clone();
        }
        path["unprovedIntervals"] = scan["unproved"]["intervals"].clone();
        path["unprovedDegrees"] = scan["unproved"]["degrees"].clone();
        path["reportSha256"] = json!(sha256_hex(scan.to_string().as_bytes()));
        m["approval"] = json!(e.with_path(serde_json::from_value(path).unwrap()));
    })
}

#[test]
fn an_approved_motion_is_handed_over_with_its_path_and_opens_again() {
    let m = of(&slides());
    let yes = m.yes.as_ref().expect("nothing bars it");
    let j = packed(&m, Some(yes), course(360, 1.0, &[0.0, 90.0])).unwrap_or_else(|e| panic!("{e}"));
    assert!(is_journey(&j.bytes));
    let once_more = packed(&m, Some(yes), course(360, 1.0, &[0.0, 90.0]));
    let once_more = once_more.unwrap_or_else(|e| panic!("{e}"));
    assert!(
        once_more.bytes == j.bytes,
        "asked for again it is another file"
    );
    let files = unzip(&j.bytes);
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    let stem = "Co-cau-thu_R1-motion";
    assert_eq!(j.file_name, format!("{stem}.zip"));
    assert_eq!(
        names,
        [
            &format!("{stem}_pose-01.step"),
            &format!("{stem}_pose-02.step"),
            "project.json",
            "motion.json",
            "poses.json",
            "scan.json",
            "path.csv",
            "residuals.csv",
            "sources.json",
            "manifest.json",
        ]
    );
    let manifest = json_in(&files, "manifest.json");
    assert_eq!(manifest["contentHash"], json!(m.saved.content_hash));
    assert_eq!(manifest["schemaVersion"], 2);
    let passed = json!({ "status": "PASS", "codes": [] });
    assert_eq!(
        manifest["conclusion"],
        json!({
            "status": "PASS",
            "of": "wholeRange",
            "layers": { "freedom": passed, "clearance": passed },
        })
    );
    assert_eq!(json_in(&files, "sources.json"), m.sources);
    assert_eq!(
        manifest["states"],
        json!({
            "kinematicSolved": true,
            "geometryVerified": true,
            "pathCoverage": "continuous",
            "pathVerdict": "clear",
            "commandSource": "export",
            "physicallyMeasured": false,
        })
    );
    assert_eq!(manifest["poses"][1]["angle"], 90.0);
    // One code for the pose in the list of the files, in the path and in the text of the contract.
    let code = format!("hsa.pose/v1\n{}\n90.000000000", m.saved.content_hash);
    let code = json!(sha256_hex(code.as_bytes()));
    assert_eq!(manifest["poses"][1]["poseHash"], code);
    let path = json_in(&files, "poses.json");
    let mut told = path["poses"].as_array().unwrap().iter();
    let there = told.find(|p| p["angle"] == 90.0).unwrap();
    assert_eq!(there["poseHash"], code);
    assert_eq!(
        manifest["approval"]["path"]["reportSha256"],
        json!(m.swept.sha256())
    );
    // The table against the drawing board: two pins on one wheel, at 12 mm and at 8 mm, 30° on.
    let table = files.iter().find(|f| f.0 == "path.csv").unwrap();
    let table = String::from_utf8(table.1.clone()).unwrap();
    let mut lines = table.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = |name: &str| head.iter().position(|h| *h == name).unwrap();
    let (a, x, y) = (at("angle.deg"), at("slot_a.x"), at("slot_b.y"));
    let mut n = 0;
    for l in lines {
        let v: Vec<&str> = l.split(',').collect();
        let of = |k: usize| v[k].parse::<f64>().unwrap();
        let t = of(a).to_radians();
        assert!((of(x) - 12.0 * t.cos()).abs() < 1e-8, "{l}");
        let due = 8.0 * (t + 30f64.to_radians()).sin();
        assert!((of(y) - due).abs() < 1e-8, "{l}");
        n += 1;
    }
    assert_eq!(n, 361);

    let back = verify(&j.bytes, &Ctx::new()).unwrap_or_else(|_| panic!("it opens"));
    assert_eq!(back.saved.content_hash, m.saved.content_hash);
    // Packed again as of the same time it is the same file.
    let twice = packed(&m, Some(yes), course(360, 1.0, &[0.0, 90.0])).unwrap();
    assert_eq!(twice.bytes, j.bytes);
}

#[test]
fn a_figure_that_was_changed_is_found_though_every_checksum_was_put_right() {
    let m = of(&slides());
    let j = packed(&m, m.yes.as_ref(), course(8, 45.0, &[45.0])).unwrap();
    let files = unzip(&j.bytes);
    assert_eq!(faults(&again(files.clone())), Vec::<String>::new());
    let text = |name: &str, from: &str, to: &str| {
        let mut out = files.clone();
        let f = out.iter_mut().find(|f| f.0 == name).unwrap();
        let old = String::from_utf8(f.1.clone()).unwrap();
        let new = old.replacen(from, to, 1);
        assert_ne!(new, old, "{name} has {from}");
        f.1 = new.into_bytes();
        faults(&again(out))
    };
    // cos 45° · 12 = 8.485281374…
    assert_eq!(
        text("path.csv", "8.485281374", "8.486281374"),
        ["motion_mismatch"]
    );
    assert_eq!(text("path.csv", "within", "exceeded"), ["motion_mismatch"]);
    assert_eq!(text("residuals.csv", "0e0", "1e-3"), ["motion_mismatch"]);
    let changed = |name: &str, to: &dyn Fn(&mut Value)| faults(&again(with(&files, name, to)));
    let pose = |v: &mut Value| v["poses"][1]["parts"][1]["origin"][0] = json!(1.0);
    assert_eq!(changed("poses.json", &pose), ["motion_mismatch"]);
    let free = |v: &mut Value| v["mechanism"]["freedom"]["withDriver"] = json!(1);
    assert_eq!(changed("motion.json", &free), ["motion_mismatch"]);
    let scan = |to: &dyn Fn(&mut Value)| {
        let other = with(&files, "scan.json", to);
        assert_eq!(faults(&again(seen_so(&other))), ["scan_mismatch"]);
        faults(&again(other))
    };
    let clear = |v: &mut Value| v["pairs"][0]["gapAtLeastMm"] = json!(5.0);
    assert_eq!(scan(&clear), ["scan_mismatch"]);
    let part = |v: &mut Value| v["to"] = json!(180.0);
    assert_eq!(scan(&part), ["scan_mismatch"]);
    let measured = |v: &mut Value| v["states"]["physicallyMeasured"] = json!(true);
    assert_eq!(changed("manifest.json", &measured), ["manifest_mismatch"]);
    let file = |v: &mut Value| v["poses"][0]["angle"] = json!(44.0);
    assert_eq!(changed("manifest.json", &file), ["manifest_mismatch"]);
    // The STEP file of one pose under the name of another.
    let course = |v: &mut Value| v["course"]["steps"] = json!([90.0]);
    let found = changed("manifest.json", &course);
    assert!(found.contains(&"step_mismatch".to_string()), "{found:?}");
    let yes = |v: &mut Value| v["approval"]["path"]["verdict"] = json!("contact");
    assert_eq!(changed("manifest.json", &yes), ["approval_mismatch"]);
    let still = |v: &mut Value| v["approval"]["path"] = Value::Null;
    assert_eq!(changed("manifest.json", &still), ["approval_mismatch"]);
    // A yes to another scan, or to other words about this one, with its own code put right too.
    let yes = m.yes.as_ref().unwrap();
    let seen = |to: &dyn Fn(&mut Value)| {
        let mut path = json!(yes.path);
        to(&mut path);
        let yes = yes.clone().with_path(serde_json::from_value(path).unwrap());
        changed("manifest.json", &|v| v["approval"] = json!(yes))
    };
    assert_eq!(seen(&|_| ()), Vec::<String>::new());
    assert_eq!(
        seen(&|p| p["verdict"] = json!("contact")),
        ["scan_mismatch"]
    );
    assert_eq!(
        seen(&|p| p["unprovedIntervals"] = json!(12)),
        ["scan_mismatch"]
    );
    assert_eq!(
        seen(&|p| p["reportSha256"] = json!("00")),
        ["scan_mismatch"]
    );
}

#[test]
fn a_yes_to_one_scan_is_none_to_another() {
    // The person was shown what a scan without time found. One of the same that found more is not
    // packed under that yes.
    let (short, m) = (hurried(), of(&slides()));
    let yes = short.yes.as_ref().unwrap();
    assert!(!yes.path.as_ref().unwrap().is_what(&m.swept));
    assert!(yes.path.as_ref().unwrap().is_what(&short.swept));
    match packed(&m, Some(yes), course(4, 90.0, &[])) {
        Err(PackageError::Archive(f)) => assert_eq!(f[0].code, "scan_mismatch"),
        other => panic!("{:?}", other.map(|j| j.file_name)),
    }
}

#[test]
fn a_scan_that_is_cut_off_says_so_and_agrees_wherever_that_is() {
    let e = made(&model(&slides()));
    let go = |limits| sweep(&Ctx::new(), &e, (0.0, 120.0), limits).unwrap();
    let began = Instant::now();
    let full = go(Limits::default());
    let (took, all) = (began.elapsed(), full.whole_report());
    assert!(!full.ran_out_of_time());
    let mut cut = 0;
    for k in 0..24 {
        let s = go(Limits {
            wall_time: Some(took.mul_f64(f64::from(k) / 20.0)),
            ..Limits::default()
        });
        let told = s.whole_report();
        assert_eq!(told["work"]["ranOutOfTime"], s.ran_out_of_time());
        // Where nothing was cut short it is the same report, to the last digit.
        assert!(s.ran_out_of_time() || told == all, "{k}");
        assert!(full.agrees(&told) && s.agrees(&all), "{k}: {}", s.summary());
        cut += usize::from(s.ran_out_of_time());
    }
    assert!(cut > 0);
}

/// The two slides with a scan that had no time at all.
fn hurried() -> Made {
    let none = Limits {
        wall_time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let m = within(&slides(), none);
    assert!(m.swept.ran_out_of_time());
    m
}

#[test]
fn a_package_whose_scan_ran_out_of_time_opens_again() {
    // Whoever opens it has the time, and finds more than is in it. It is no less true for that.
    let m = hurried();
    let j = packed(&m, m.yes.as_ref(), course(4, 90.0, &[])).unwrap();
    let states = &json_in(&unzip(&j.bytes), "manifest.json")["states"];
    assert_eq!(states["pathCoverage"], "partial");
    assert_eq!(states["pathVerdict"], "inconclusive");
    assert_eq!(states["geometryVerified"], false);
    assert_eq!(faults(&j.bytes), Vec::<String>::new());
    // It may not say that it found what it did not.
    let files = unzip(&j.bytes);
    let changed = |to: &dyn Fn(&mut Value)| faults(&again(with(&files, "manifest.json", to)));
    let better = |v: &mut Value| v["states"]["geometryVerified"] = json!(true);
    assert_eq!(changed(&better), ["manifest_mismatch"]);
    // A person said yes to it, and that is all: it is not called what a proved one is.
    let manifest = json_in(&files, "manifest.json");
    assert!(manifest["approval"].is_object());
    let open = manifest["label"].as_str().unwrap();
    assert!(open.contains("CHƯA CHỨNG MINH"), "{open}");
    assert!(j.file_name.contains("CHUA-CHUNG-MINH"), "{}", j.file_name);
    let c = &manifest["conclusion"];
    assert_eq!(c["status"], "INCONCLUSIVE");
    let codes = json!(["path_unproven", "out_of_time"]);
    assert_eq!(c["layers"]["clearance"]["codes"], codes, "{c}");
    let proved = |v: &mut Value| v["label"] = json!("Hồ sơ hành trình");
    assert_eq!(changed(&proved), ["manifest_mismatch"]);
    let passed = json!({ "status": "PASS", "codes": [] });
    let passes = |v: &mut Value| v["conclusion"]["layers"]["clearance"] = passed.clone();
    assert_eq!(changed(&passes), ["manifest_mismatch"]);
    let silent = |v: &mut Value| drop(v.as_object_mut().unwrap().remove("conclusion"));
    assert_eq!(changed(&silent), ["manifest_mismatch"]);
}

#[test]
fn time_that_ran_out_between_two_clean_samples_is_no_pass() {
    // Every angle that was tried is clear, and between them nothing was shown.
    let m = hurried();
    let s = m.examined.study.as_ref().unwrap();
    assert!((0..=36).all(|k| s.pose(f64::from(k) * 10.0).is_ok()));
    let report = m.swept.whole_report();
    assert_eq!(report["counts"]["overlap"], 0);
    let c = m.swept.conclusion();
    assert_eq!(c.status(), Status::Inconclusive);
    assert!(!m.swept.is_clean());
    // With no scan at all it is blocked, which is no pass either.
    let none = Conclusion::by(&m.examined, &Value::Null);
    assert_eq!(none.status(), Status::Blocked);
    // One of a part of the way found nothing wrong there, and says nothing of the rest.
    let part = sweep(&Ctx::new(), &m.examined, (0.0, 90.0), Limits::default()).unwrap();
    assert_eq!(part.conclusion().status(), Status::Inconclusive);
    let codes = &part.conclusion().layer("clearance").unwrap().codes.clone();
    assert!(codes.contains(&"path_part_only"), "{codes:?}");
}

#[test]
fn a_package_goes_with_who_gave_its_figures() {
    let m = of(&slides());
    let j = packed(&m, m.yes.as_ref(), course(4, 90.0, &[])).unwrap();
    let files = unzip(&j.bytes);
    let changed = |to: &dyn Fn(&mut Value)| faults(&again(with(&files, "sources.json", to)));
    let first = m.sources["figures"].as_object().unwrap().keys().next();
    let first = first.unwrap().clone();
    // Somebody else, another figure, one that is gone, one that is granted no more: each is found,
    // whether or not the checksums fit.
    let other = |v: &mut Value| v["figures"][&first]["source"]["by"] = json!("agent");
    assert_eq!(changed(&other), ["sources_mismatch"]);
    let nobody = |v: &mut Value| v["figures"][&first]["source"] = json!({ "by": "unknown" });
    assert_eq!(changed(&nobody), ["sources_mismatch"]);
    let figure = |v: &mut Value| v["figures"][&first]["value"] = json!(99);
    assert!(changed(&figure).contains(&"sources_mismatch".into()));
    let less = |v: &mut Value| drop(v["figures"].as_object_mut().unwrap().remove(&first));
    assert!(changed(&less).contains(&"sources_mismatch".into()));
    let granted = |v: &mut Value| v["assumptions"] = json!([]);
    assert!(changed(&granted).contains(&"sources_mismatch".into()));
    // Without the file, with or without a word on it.
    let mut gone = files.clone();
    gone.retain(|f| f.0 != "sources.json");
    assert_eq!(faults(&again(gone.clone())), ["files_mismatch"]);
    let quiet = |v: &mut Value| {
        let all = v["files"].as_array_mut().unwrap();
        all.retain(|f| f["path"] != "sources.json");
    };
    assert_eq!(
        faults(&again(with(&gone, "manifest.json", quiet))),
        ["files_mismatch"]
    );
    // Nor does it get by as a package of the first form, which had none.
    let first_form = |v: &mut Value| {
        quiet(v);
        v["schemaVersion"] = json!(1);
        v.as_object_mut().unwrap().remove("conclusion");
    };
    assert_eq!(
        faults(&again(with(&gone, "manifest.json", first_form))),
        ["sources_mismatch"]
    );
    // And a yes that was given on it does not make a package without it.
    let c = course(4, 90.0, &[]);
    let of = (&m.saved, &m.examined);
    let without = journey(&Ctx::new(), of, m.yes.as_ref(), Some(&m.swept), c, None);
    assert!(matches!(without, Err(PackageError::Altered)));
}

#[test]
fn a_yes_from_before_there_were_sources_makes_the_package_it_made_then() {
    let (m, yes) = (of(&slides()), of_old(&of(&slides())));
    let of = (&m.saved, &m.examined);
    let c = || course(4, 90.0, &[0.0]);
    let made = |swept: &Swept, yes: &Evidence| {
        journey(&Ctx::new(), of, Some(yes), Some(swept), c(), None).unwrap()
    };
    let j = made(&m.swept, &yes);
    let manifest = json_in(&unzip(&j.bytes), "manifest.json");
    assert_eq!(manifest["schemaVersion"], 1);
    assert_eq!(manifest["label"], "Hồ sơ hành trình");
    assert!(manifest.get("conclusion").is_none());
    assert!(manifest["approval"].get("sourcesSha256").is_none());
    let back = verify(&j.bytes, &Ctx::new()).unwrap_or_else(|_| panic!("it opens"));
    assert!(back.conclusion.passes());
    // One whose way was left open was called the same then. It opens, says what it said, and what is
    // concluded of it today is no pass.
    let short = hurried();
    let j = made(&short.swept, &of_old(&short));
    let back = verify(&j.bytes, &Ctx::new()).unwrap_or_else(|_| panic!("it opens"));
    assert_eq!(back.manifest.label, "Hồ sơ hành trình");
    assert_eq!(back.conclusion.status(), Status::Inconclusive);
    // Sources are not put with a yes that was given without them.
    let with = journey(
        &Ctx::new(),
        of,
        Some(&yes),
        Some(&m.swept),
        c(),
        Some(&m.sources),
    );
    assert!(matches!(with, Err(PackageError::Altered)));
}

#[test]
fn a_scan_that_says_time_ran_out_is_held_to_what_was_found_again() {
    let m = hurried();
    let j = packed(&m, m.yes.as_ref(), course(4, 90.0, &[])).unwrap();
    let files = unzip(&j.bytes);
    let late = |to: &dyn Fn(&mut Value)| faults(&again(seen_so(&with(&files, "scan.json", to))));
    let clear = |v: &mut Value| v["verdict"] = json!("clear");
    assert_eq!(late(&clear), ["scan_mismatch", "manifest_mismatch"]);
    let one = |v: &mut Value| v["pairs"][0]["status"] = json!("clear");
    assert_eq!(late(&one), ["scan_mismatch"]);
    let counted = |v: &mut Value| v["counts"]["clear"] = json!(6);
    assert_eq!(late(&counted), ["scan_mismatch"]);
    let fewer = |v: &mut Value| {
        v["pairs"].as_array_mut().unwrap().pop();
    };
    assert_eq!(late(&fewer), ["scan_mismatch"]);
    let joint = |v: &mut Value| v["joints"][1]["values"] = json!([7.0, 7.5]);
    assert_eq!(late(&joint), ["scan_mismatch"]);
    let wide = |v: &mut Value| v["pairs"][0]["gapAtLeastMm"] = json!(500.0);
    assert_eq!(late(&wide), ["scan_mismatch"]);
    // One that had all the time gets nothing past by saying that it had not.
    let m = of(&slides());
    let j = packed(&m, m.yes.as_ref(), course(4, 90.0, &[])).unwrap();
    let files = unzip(&j.bytes);
    for (key, v) in [
        ("gapAtLeastMm", json!(5.0)),
        ("depthAtMostMm", json!(0.001)),
        ("touches", json!({ "at": 3.0, "always": false })),
        ("status", json!("contact")),
    ] {
        let said = |all: &mut Value| {
            all["work"]["ranOutOfTime"] = json!(true);
            all["pairs"][0][key] = v;
        };
        let changed = faults(&again(seen_so(&with(&files, "scan.json", said))));
        assert_eq!(changed, ["scan_mismatch"], "{key}");
    }
}

#[test]
fn a_part_that_could_not_be_made_leaves_the_way_unproved() {
    // Nothing is left of the shaft, so it was held against none of the others.
    let mut v = slides();
    let p = &mut v["parts"]["shaft"];
    let body = p["body"].clone();
    let square = json!([[-500, -500], [500, -500], [500, 500], [-500, 500]]);
    p["profiles"]["all_of_it"] = json!({ "loops": { "o": { "polygon": square } } });
    p["features"]["block"] =
        json!({ "op": "extrude", "profile": "all_of_it", "from": -500, "to": 500 });
    p["features"]["nothing"] = json!({ "op": "cut", "from": body, "tools": ["block"] });
    p["body"] = json!("nothing");
    let m = of(&v);
    assert!(!m.examined.passes());
    let told = m.swept.whole_report();
    assert_eq!(told["withoutSolid"], json!(["shaft"]));
    assert_eq!(told["coverage"], "partial");
    assert_eq!(told["proved"], false);
    assert_eq!(told["verdict"], "inconclusive");
    assert!(!m.swept.is_continuous() && !m.swept.is_clean());
    assert!(m.swept.seen().is_none(), "there is nothing to say yes to");
    let problems = m.swept.problems();
    let of_it = problems.iter().find(|p| p.code == "path_unproven").unwrap();
    assert_eq!(of_it.details["withoutSolid"], json!(["shaft"]));
}

#[test]
fn what_was_not_approved_or_runs_into_itself_is_only_for_finding_faults() {
    let m = of(&post());
    // Both ends of the way are harmless, and it is not.
    assert!(m.examined.passes());
    assert!(m.yes.is_none());
    let j = packed(&m, None, course(10, 0.5, &[0.0, 2.5])).unwrap_or_else(|e| panic!("{e}"));
    assert!(j.file_name.contains("CHUA-DAT"), "{}", j.file_name);
    let files = unzip(&j.bytes);
    assert!(files.iter().all(|f| !f.0.ends_with(".step")));
    let manifest = json_in(&files, "manifest.json");
    assert_eq!(manifest["label"], "CHẨN ĐOÁN, CHƯA ĐẠT");
    assert_eq!(manifest["approval"], Value::Null);
    assert_eq!(manifest["revision"], Value::Null);
    assert_eq!(manifest["states"]["geometryVerified"], false);
    assert_eq!(manifest["states"]["pathVerdict"], "overlap");
    assert_eq!(faults(&j.bytes), Vec::<String>::new());
    // Another label does not make it a good one, nor does a yes that is not there.
    let label = |v: &mut Value| v["label"] = json!("Hồ sơ hành trình");
    let changed = faults(&again(with(&files, "manifest.json", label)));
    assert_eq!(changed, ["manifest_mismatch"]);
    let yes = Evidence::new("Cơ cấu thử", "R1", &m.saved.content_hash, 1, NOW);
    assert!(matches!(
        packed(&m, Some(&yes), course(1, 5.0, &[])),
        Err(PackageError::Altered)
    ));
}

#[test]
fn a_yes_without_the_way_does_for_no_package_of_a_model_that_moves() {
    let m = of(&slides());
    let blind = Evidence::new("Cơ cấu thử", "R1", &m.saved.content_hash, 1, NOW);
    let still = package(&Ctx::new(), &m.saved, &blind, None, NOW);
    assert!(matches!(still, Err(PackageError::Altered)));
    let yes = m.yes.as_ref().unwrap();
    assert!(package(&Ctx::new(), &m.saved, yes, Some(&m.sources), NOW).is_ok());
    // And a scan of a part of the way does for no package of all of it.
    let part = sweep(&Ctx::new(), &m.examined, (0.0, 90.0), Limits::default()).unwrap();
    assert!(part.seen().is_none());
    assert_eq!(part.coverage_name(), "partial");
    let of = (&m.saved, &m.examined);
    let c = course(4, 90.0, &[]);
    match journey(&Ctx::new(), of, Some(yes), Some(&part), c, Some(&m.sources)) {
        Err(PackageError::Blocked(p)) => assert_eq!(p[0].code, "path_unchecked"),
        other => panic!("{:?}", other.map(|j| j.file_name)),
    }
}

#[test]
fn a_course_that_is_too_long_is_refused_before_it_is_gone() {
    let m = of(&post());
    let code = |c: Course| match packed(&m, None, c) {
        Err(PackageError::Blocked(p)) => p[0].code,
        other => panic!("{:?}", other.map(|j| j.file_name)),
    };
    let long = |n: usize| Course {
        angles: vec![1.0; n],
        steps: Vec::new(),
    };
    assert_eq!(code(long(MAX_ROWS + 1)), "limit_exceeded");
    assert_eq!(code(long(0)), "limit_exceeded");
    let outside = Course {
        angles: vec![1.0, 5.5],
        steps: Vec::new(),
    };
    assert_eq!(code(outside), "angle_out_of_range");
}

#[test]
fn a_person_can_have_no_more_than_so_many_steps() {
    let m = of(&slides());
    let many = vec![1.0; MAX_STEPS + 1];
    match packed(&m, m.yes.as_ref(), course(1, 1.0, &many)) {
        Err(PackageError::Blocked(p)) => assert_eq!(p[0].code, "limit_exceeded"),
        other => panic!("{:?}", other.map(|j| j.file_name)),
    }
}

#[test]
fn a_joint_that_is_not_shown_to_keep_its_bounds_is_no_proof_of_the_whole_way() {
    // The end of its travel is where a bound is passed to within the last digit: there no
    // enclosure tells on which side of the figure it is.
    let mut v = slides();
    put(&mut v, "motion.joints.guide_a.max", &json!(12.0 - 1e-6));
    let m = of(&v);
    let joints = m.swept.whole_report()["joints"].clone();
    let mut joints = joints.as_array().unwrap().iter();
    let a = joints.find(|j| j["joint"] == "guide_a").unwrap();
    assert_eq!(a["bounds"], "inconclusive", "{a}");
    assert!(!m.swept.is_clean());
    let c = m.swept.conclusion();
    assert_eq!(c.layer("freedom").unwrap().status, Status::Pass);
    let clearance = c.layer("clearance").unwrap();
    assert_eq!(clearance.status, Status::Inconclusive);
    assert_eq!(clearance.codes, ["bounds_unproven"]);
    // A package says so too, and one of the first form is no pass though it said it was good.
    let j = packed(&m, m.yes.as_ref(), course(4, 90.0, &[])).unwrap();
    let states = &json_in(&unzip(&j.bytes), "manifest.json")["states"];
    assert_eq!(states["geometryVerified"], false);
    let (of, c) = ((&m.saved, &m.examined), course(4, 90.0, &[]));
    let old = journey(&Ctx::new(), of, Some(&of_old(&m)), Some(&m.swept), c, None).unwrap();
    let states = &json_in(&unzip(&old.bytes), "manifest.json")["states"];
    assert_eq!(states["geometryVerified"], true);
    let back = verify(&old.bytes, &Ctx::new()).unwrap_or_else(|_| panic!("it opens"));
    assert!(!back.conclusion.passes());
}

#[test]
fn what_round_9_handed_over_still_opens() {
    // Made by the program of round 9 itself: one that was approved and is clear all the way, and
    // one for finding the fault in a draft. All files are made anew and held against those within.
    let good = include_bytes!("fixtures/two-slides-round9-motion.zip");
    assert_eq!(faults(good), Vec::<String>::new());
    let back = verify(good, &Ctx::new()).unwrap_or_else(|_| panic!("it opens"));
    assert!(back.conclusion.passes());
    let draft = include_bytes!("fixtures/post-between-round9-motion.zip");
    assert_eq!(faults(draft), Vec::<String>::new());
    let back = verify(draft, &Ctx::new()).unwrap_or_else(|_| panic!("it opens"));
    assert!(!back.conclusion.passes());
}

/// What a reader finds of a package that was changed.
struct Told {
    faults: Vec<String>,
    /// Where another choice than ours was found good.
    choices: Vec<String>,
}

fn told(read: Result<Opened, Refused>) -> Told {
    let (faults, choices) = match read {
        Ok(o) => (Vec::new(), o.other_choices),
        Err(Refused::Faults(f)) => (f.iter().map(|f| f.code.to_string()).collect(), Vec::new()),
        Err(Refused::Canceled) => panic!("canceled"),
    };
    let choices = choices.into_iter().map(|(file, at)| format!("{file}{at}"));
    Told {
        faults,
        choices: choices.collect(),
    }
}

/// The math library of another system may be off by the last digit where ours is not, and then of
/// several angles that do as well another is told. The slide on a pin at 12 mm goes to 12·cos of the
/// angle: as far at 0° as at 360°.
#[test]
fn another_angle_at_which_a_joint_is_as_far_is_held_to_what_it_says() {
    let mut v = slides();
    v["motion"]["joints"]["guide_a"]["max"] = json!(11.0);
    let m = of(&v);
    let j = packed(&m, None, course(4, 90.0, &[])).unwrap();
    let files = unzip(&j.bytes);
    let motion = json_in(&files, "motion.json");
    let guide = &motion["mechanism"]["joints"][1];
    assert_eq!(guide["id"], "guide_a");
    assert_eq!(guide["most"], json!({ "value": 12.0, "angle": 0.0 }));
    let read = |to: &dyn Fn(&mut Value)| {
        let changed = again(with(&files, "motion.json", to));
        told(verify_but_for_the_scan(&changed, &Ctx::new()))
    };
    let most = "/mechanism/joints/1/most";
    let moved = |key: &str, v: Value| {
        read(&|m: &mut Value| *m.pointer_mut(&format!("{most}/{key}")).unwrap() = v.clone())
    };
    let other = moved("angle", json!(360.0));
    assert_eq!(other.faults, Vec::<String>::new());
    assert_eq!(other.choices, [format!("motion.json{most}/angle")]);
    // At 90° the slide is in the middle. 12·cos 0.1° is 1.8e-5 mm short, and 400° is no angle of it.
    for (key, v) in [
        ("angle", json!(90.0)),
        ("angle", json!(0.1)),
        ("angle", json!(400.0)),
        ("angle", json!(null)),
        ("angle", json!("0")),
        ("value", json!(12.00001)),
    ] {
        let wrong = moved(key, v.clone());
        assert_eq!(wrong.faults, ["motion_mismatch"], "{key} {v}");
    }

    // That it goes too far there is told in a sentence too.
    let p = &motion["problems"][0];
    assert_eq!(p["code"], "travel_exceeded");
    assert_eq!(p["details"]["angle"], 0.0);
    assert_eq!(p["details"]["value"], 12.0);
    let too_far = |angle: f64| {
        read(&|m: &mut Value| {
            let p = &mut m["problems"][0];
            p["details"]["angle"] = json!(angle);
            p["reason"] = json!(format!("Khớp “guide_a” tới 12 mm khi trục ở {angle}°."));
        })
    };
    let other = too_far(360.0);
    assert_eq!(other.faults, Vec::<String>::new());
    assert_eq!(other.choices, ["motion.json/problems/0/details/angle"]);
    assert_eq!(too_far(180.0).faults, ["motion_mismatch"]);
}

/// A shaft of 10 mm in the middle of a hole of 10.2 mm, under a lid that is 0.1 mm above it: as near
/// to both at one angle as at any.
fn shaft_in_its_hole() -> Value {
    let round =
        |d: f64| json!({ "loops": { "edge": { "circle": { "center": [0, 0], "diameter": d } } } });
    let square =
        json!({ "loops": { "edge": { "polygon": [[-20, -20], [20, -20], [20, 20], [-20, 20]] } } });
    let up = |profile: &str, from: f64, to: f64| json!({ "op": "extrude", "profile": profile, "from": from, "to": to });
    json!({
        "schema": "hsa.parametric-model/v1",
        "parameters": {},
        "parts": {
            "base": {
                "profiles": { "square": square, "hole": round(10.2) },
                "features": {
                    "plate": up("square", 0.0, 5.0),
                    "hole": up("hole", -1.0, 6.0),
                    "all": { "op": "cut", "from": "plate", "tools": ["hole"] },
                },
                "body": "all",
            },
            "lid": { "profiles": { "square": square }, "features": { "plate": up("square", 5.1, 7.0) }, "body": "plate" },
            "shaft": { "profiles": { "round": round(10.0) }, "features": { "round": up("round", 0.0, 5.0) }, "body": "round" },
        },
        "occurrences": { "base": { "part": "base" }, "lid": { "part": "lid" }, "shaft": { "part": "shaft" } },
        "motion": {
            "schema": "hsa.motion/v1",
            "ground": ["base", "lid"],
            "joints": { "turn": { "type": "revolute", "base": { "on": "base" }, "moving": { "on": "shaft" } } },
            "driver": { "joint": "turn", "from": 0, "to": 45 },
        },
    })
}

#[test]
fn another_place_or_bound_of_the_least_gap_is_held_to_what_it_says() {
    let m = of(&shaft_in_its_hole());
    let j = packed(&m, m.yes.as_ref(), course(3, 15.0, &[])).unwrap();
    let files = unzip(&j.bytes);
    let scan = json_in(&files, "scan.json");
    let pairs = scan["pairs"].as_array().unwrap();
    let which = |a: &str, b: &str| pairs.iter().position(|p| p["a"] == a && p["b"] == b);
    let (hole, lid) = (
        which("base", "shaft").unwrap(),
        which("lid", "shaft").unwrap(),
    );
    let gap = |k: usize| pairs[k]["gapAtLeastMm"].as_f64().unwrap();
    for k in [hole, lid] {
        assert!((pairs[k]["least"]["mm"].as_f64().unwrap() - 0.1).abs() < 1e-9);
    }
    let read = |to: &dyn Fn(&mut Value)| {
        let changed = again(seen_so(&with(&files, "scan.json", to)));
        told(verify(&changed, &Ctx::new()))
    };
    let place = |k: usize, at: &str| format!("scan.json/pairs/{k}/{at}");

    let least = |mm: f64, at: f64| {
        read(&|all: &mut Value| all["pairs"][hole]["least"] = json!({ "mm": mm, "at": at }))
    };
    let was = pairs[hole]["least"]["at"].as_f64().unwrap();
    let other = least(0.1, 40.0);
    assert_eq!(other.faults, Vec::<String>::new());
    assert_eq!(other.choices, [place(hole, "least/at")]);
    for (mm, at) in [(0.11, was), (0.11, 40.0), (0.1, 50.0)] {
        assert_eq!(least(mm, at).faults, ["scan_mismatch"], "{mm} at {at}");
    }

    // How much work it was is no finding, but that it is a count is.
    let work = |v: Value| read(&|all: &mut Value| all["work"]["nodeVisits"] = v.clone());
    assert_eq!(work(json!(7)).faults, Vec::<String>::new());
    assert_eq!(work(json!("7")).faults, ["scan_mismatch"]);

    // A bound that is no more than ours holds, and one that is more is proved or refused. One that
    // no scan would have stopped at was found by none.
    let bound = |k: usize, of_piece: f64, of_all: f64| {
        read(&|all: &mut Value| {
            let p = &mut all["pairs"][k];
            p["intervals"][0]["gapAtLeastMm"] = json!(of_piece);
            p["gapAtLeastMm"] = json!(of_all);
        })
    };
    let ours = gap(hole);
    assert!(ours > 0.07 && ours < 0.095, "{ours}");
    for mm in [ours * 0.95, ours * 1.05] {
        let other = bound(hole, mm, mm);
        let places = ["intervals/0/gapAtLeastMm", "gapAtLeastMm"].map(|at| place(hole, at));
        assert_eq!(other.faults, Vec::<String>::new(), "{mm}");
        assert_eq!(other.choices, places, "{mm}");
    }
    let too_low = ours * 0.8;
    for (piece, all) in [
        (too_low, too_low),
        (ours * 0.95, ours * 1.05),
        (ours, ours * 1.05),
    ] {
        assert_eq!(
            bound(hole, piece, all).faults,
            ["scan_mismatch"],
            "{piece} {all}"
        );
    }
    // Near to what was found, and more than there is.
    assert!(gap(lid) > 0.095);
    assert_eq!(bound(lid, 0.1001, 0.1001).faults, ["scan_mismatch"]);
}
