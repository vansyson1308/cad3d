//! What is handed over of the way: that it opens again whole, that another program finds the same way
//! from the files alone, and that nothing in it can be changed without that being told, though every
//! checksum is put right again.

mod common;
#[path = "../../parametric/tests/common/json_schema.rs"]
mod json_schema;
#[path = "../../parametric/tests/common/round10.rs"]
mod round10;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use common::*;
use lightdock::spec::sha256_hex;
use parametric::journey::{Course, Journey, journey, verify, verify_but_for_the_scan};
use parametric::model::Model;
use parametric::motion::{Joint, JointOp};
use parametric::moving::Study;
use parametric::package::{self, Evidence, PackageError, Refused, Saved, package};
use parametric::review::{Examined, examine};
use parametric::sweep::{Limits as Time, Swept, sweep};
use parametric::walk::Table;
use parametric::{dxf, record};
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use springrep::math::{Transform, Vec3};
use springrep::topo::Brep;

const NOW: &str = "2026-12-26T08:00:00Z";

type Files = BTreeMap<String, Vec<u8>>;

struct Handed {
    examined: Examined,
    swept: Swept,
    journey: Journey,
}

fn saved(m: &Model) -> Saved {
    Saved {
        project: "Hai nét".into(),
        revision: "R1".into(),
        name: "Bản đầu".into(),
        note: String::new(),
        created_at: NOW.into(),
        content_hash: m.content_hash(),
        model: m.value(),
    }
}

fn sources(m: &Model) -> Value {
    record::record(m, |_| json!({ "by": "unknown" }))
}

fn packed(e: &Examined, swept: Option<&Swept>, yes: bool, steps: &[f64]) -> Journey {
    let (m, s) = (&*e.model, saved(&e.model));
    let sources = sources(m);
    let evidence = swept.filter(|_| yes).map(|w| {
        let seen = w.seen().expect("nothing bars it");
        let yes = Evidence::new(&s.project, "R1", &s.content_hash, 1, NOW);
        yes.with_path(Some(seen))
            .with_sources(Some(record::sha256(&sources)))
    });
    let course = Course {
        angles: (0..=360).map(f64::from).collect(),
        steps: steps.to_vec(),
    };
    let of = (&s, e);
    journey(
        &Ctx::new(),
        of,
        evidence.as_ref(),
        swept,
        course,
        Some(&sources),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

/// The package of the task of the round, as approved.
fn handed() -> &'static Handed {
    static MADE: OnceLock<Handed> = OnceLock::new();
    MADE.get_or_init(|| {
        let examined = built(&made(&two_strokes()).model);
        let swept = sweep(&Ctx::new(), &examined, (0.0, 360.0), Time::default()).unwrap();
        let began = Instant::now();
        let journey = packed(&examined, Some(&swept), true, &[0.0, 45.0]);
        println!("packed in {:?}, {} B", began.elapsed(), journey.bytes.len());
        Handed {
            examined,
            swept,
            journey,
        }
    })
}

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

/// Packs `files` again with every checksum of the manifest worked out anew.
fn again(mut files: Files) -> Vec<u8> {
    let mut m: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    for f in m["files"].as_array_mut().unwrap() {
        if let Some(data) = files.get(f["path"].as_str().unwrap()) {
            f["sha256"] = json!(sha256_hex(data));
            f["bytes"] = json!(data.len());
        }
    }
    files.insert(
        "manifest.json".into(),
        serde_json::to_vec_pretty(&m).unwrap(),
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(&data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

/// The files that are found wrong, each with its code. The scan is not gone over again here: it is
/// in `parametric/tests/journey.rs`.
fn faults(bytes: &[u8]) -> Vec<(String, String)> {
    match verify_but_for_the_scan(bytes, &Ctx::new()) {
        Ok(_) => Vec::new(),
        Err(Refused::Faults(f)) => (f.iter())
            .map(|f| (f.code.to_string(), f.file.clone().unwrap_or_default()))
            .collect(),
        Err(Refused::Canceled) => panic!("canceled"),
    }
}

fn read_json(f: &Files, name: &str) -> Value {
    serde_json::from_slice(&f[name]).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn it_holds_what_the_contract_names_and_opens_again_whole() {
    let h = handed();
    let files = unzip(&h.journey.bytes);
    let began = Instant::now();
    let opened = verify(&h.journey.bytes, &Ctx::new()).unwrap_or_else(|e| panic!("{e:#?}"));
    println!("opened in {:?}", began.elapsed());
    assert!(opened.conclusion.passes());
    let names: Vec<&str> = files.keys().map(String::as_str).collect();
    for name in [
        "target.json",
        "samples.csv",
        "errors.csv",
        "path-proof.json",
        "assembly.json",
        "sources.json",
        "scan.json",
    ] {
        assert!(names.contains(&name), "{name}: {names:?}");
    }
    let count = |a: &str, b: &str| {
        let of = |n: &&&str| n.starts_with(a) && n.ends_with(b);
        names.iter().filter(of).count()
    };
    assert_eq!(count("part_", ".step"), h.examined.parts.len());
    assert_eq!(count("cam_", ".dxf"), 3);
    // The codes are those of the bytes that lie there, and none is of the proof itself.
    let p = read_json(&files, "path-proof.json");
    assert!(round10::shaped("hsa.path-proof/v1", &p));
    assert_eq!(round10::proof_breaks(&p), None);
    assert_eq!(p["status"], "PASS");
    let code = |name: &str| json!(sha256_hex(&files[name]));
    assert_eq!(p["target"]["sha256"], code("target.json"));
    assert_eq!(p["samples"]["sha256"], code("samples.csv"));
    assert_eq!(p["sources"]["sha256"], code("sources.json"));
    let named = p["geometry"]["files"].as_array().unwrap();
    assert_eq!(named.len(), h.examined.parts.len() + 3 + 2);
    for f in named {
        assert_eq!(f["sha256"], code(f["name"].as_str().unwrap()), "{f}");
    }
    let path = opened.path().unwrap();
    assert_eq!(path["proofSha256"], code("path-proof.json"));
    assert!(
        !p.to_string()
            .contains(&sha256_hex(&files["path-proof.json"]))
    );
    // Nothing that is solved from is told where to go: the ids of the frame and the tool are all
    // that is known of the target there.
    let a = read_json(&files, "assembly.json");
    assert!(round10::shaped("hsa.assembly/v1", &a), "{a:#}");
    assert_eq!((&a["frame"], &a["tool"]), (&json!("khung"), &json!("dau")));
    let text = a.to_string();
    for word in [
        "segments",
        "wanted",
        "poly345",
        "\"law\"",
        "\"least\"",
        "\"most\"",
    ] {
        assert!(!text.contains(word), "{word}");
    }
    // What nobody drew is said wherever a yes or a package goes, of every joint it is about.
    let m = &h.examined.model;
    let fixed = |(id, j): (&String, &Joint)| {
        matches!(j.op, JointOp::Fixed { .. }).then(|| format!("motion.joints.{id}"))
    };
    let due: BTreeSet<String> = m
        .motion
        .as_ref()
        .unwrap()
        .joints
        .iter()
        .filter_map(fixed)
        .collect();
    // The rollers are held to their pins, and are nowhere said to turn on them.
    for id in ["axle_x", "axle_y", "axle_z"] {
        let j = &h.examined.model.value()["motion"]["joints"][id];
        assert_eq!(j["type"], "fixed", "{id}");
        let title = j["title"].as_str().expect("a title");
        assert!(title.contains("chưa mô phỏng quay tự do"), "{title}");
    }
    for id in ["key_x", "key_y", "key_z", "axle_x", "axle_y", "axle_z"] {
        assert!(due.contains(&format!("motion.joints.{id}")), "{id}");
    }
    let s = read_json(&files, "sources.json");
    let said = s["assumptions"].as_array().unwrap().iter();
    let said = said.filter(|a| a["code"] == record::FIXED);
    let on: BTreeSet<String> = said.map(|a| a["on"].as_str().unwrap().into()).collect();
    assert_eq!(on, due);
    let told = p["assumptions"].as_array().unwrap().iter();
    assert_eq!(told.filter(|a| a["id"] == record::FIXED).count(), due.len());
    // The same asked for again is the same, byte for byte.
    let swept = sweep(&Ctx::new(), &h.examined, (0.0, 360.0), Time::default()).unwrap();
    let twice = packed(&h.examined, Some(&swept), true, &[0.0, 45.0]);
    assert!(twice.bytes == h.journey.bytes);
}

/// One way to turn a cam on its shaft.
fn ten_degrees() -> Transform {
    Transform::rotation(Vec3::ZERO, Vec3::Z, 10.0_f64.to_radians())
}

/// The study of the task with the solids that are read from the files, and nothing of those it was
/// made of.
fn from_files(files: &Files, change: impl Fn(&str, Brep) -> Brep) -> Study {
    let ctx = Ctx::new();
    let e = &handed().examined;
    let a = read_json(files, "assembly.json");
    let solids: Vec<Option<Arc<Brep>>> = (a["parts"].as_array().unwrap().iter())
        .map(|p| {
            let (id, name) = (p["id"].as_str().unwrap(), p["file"].as_str().unwrap());
            let read = lightdock::step::read(&ctx, &files[name], name).unwrap();
            let [body] = read.bodies.as_slice() else {
                panic!("{name}: {} solids", read.bodies.len());
            };
            assert_eq!(body.name.as_deref(), p["part"].as_str());
            Some(Arc::new(change(id, read.body(0).0)))
        })
        .collect();
    let ids: Vec<&str> = (a["parts"].as_array().unwrap().iter())
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    let due: Vec<&str> = e.placed().iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, due);
    let mut plan = study(e).plan.clone();
    for j in &mut plan.mechanism.joints {
        j.cam = None;
    }
    let s = Study::of(&ctx, plan, &solids, &e.content_hash).unwrap();
    assert!(s.is_solved(), "{:#?}", s.problems);
    s
}

/// How far the tool of `s` is from the table that was written down, at the most.
fn apart(files: &Files, s: &Study) -> f64 {
    let table = Table::read(std::str::from_utf8(&files["samples.csv"]).unwrap()).unwrap();
    assert!(table.rows.len() > 3700);
    let off = table.rows.iter().map(|r| {
        let p = reached(s, r.angle);
        let d = [0, 1, 2].map(|k| p[k] - r.at[k]);
        d[0].hypot(d[1]).hypot(d[2])
    });
    off.fold(0.0, f64::max)
}

/// What goes out as STEP comes back as the same way: this is the share of writing, reading and
/// finding the contact again in what the tool may be off by.
#[test]
fn the_way_is_the_same_from_the_files_alone_and_another_from_a_cam_that_is_turned() {
    let files = unzip(&handed().journey.bytes);
    let same = apart(&files, &from_files(&files, |_, b| b));
    println!("from the STEP files: off by {same:e} mm at most");
    assert!(same < 1e-6, "{same}");
    for cam in ["cam_x", "cam_y", "cam_z"] {
        let turned = |id: &str, mut b: Brep| {
            if id == cam {
                b.transform(&ten_degrees());
            }
            b
        };
        let off = apart(&files, &from_files(&files, turned));
        println!("{cam} turned 10 degrees after it was handed over: off by {off:.3} mm");
        assert!(off > 0.5, "{cam}: {off}");
    }
}

/// The drawing of a cam is the outline of the solid in its STEP file.
#[test]
fn the_drawings_are_the_walls_of_the_solids() {
    let files = unzip(&handed().journey.bytes);
    let a = read_json(&files, "assembly.json");
    let s = from_files(&files, |_, b| b);
    let joints = &s.solver.as_ref().unwrap().mechanism().joints;
    for c in a["cams"].as_array().unwrap() {
        let text = &files[c["drawing"].as_str().unwrap()];
        let drawn = dxf::read(std::str::from_utf8(text).unwrap()).unwrap();
        let drawn = kinematics::cam::Curve::new(drawn).unwrap();
        let j = joints.iter().find(|j| c["joint"] == *j.id).unwrap();
        let cam = j.cam.as_ref().unwrap();
        assert_eq!(c["rollerRadius"], json!(cam.radius));
        for k in 0..3600 {
            let (s, c) = (f64::from(k) / 10.0).to_radians().sin_cos();
            let p = [40.0 * c, 40.0 * s];
            let off = (drawn.nearest(p).off - cam.wall.nearest(p).off).abs();
            assert!(off < 1e-6, "{} at {k}: {off}", j.id);
        }
    }
}

#[test]
fn nothing_of_it_can_be_changed_unseen() {
    let whole = unzip(&handed().journey.bytes);
    assert_eq!(faults(&again(whole.clone())), []);
    let changed = |name: &str, how: &dyn Fn(&str) -> String| {
        let mut f = whole.clone();
        let was = String::from_utf8(f[name].clone()).unwrap();
        let is = how(&was);
        assert_ne!(was, is, "{name}");
        f.insert(name.into(), is.into_bytes());
        // The proof goes along with it, as one would who knows how it is made up.
        let code = json!(sha256_hex(&f[name]));
        let mut p = read_json(&f, "path-proof.json");
        for (at, of) in [
            ("/target/sha256", "target.json"),
            ("/samples/sha256", "samples.csv"),
        ] {
            if name == of {
                *p.pointer_mut(at).unwrap() = code.clone();
            }
        }
        for g in p["geometry"]["files"].as_array_mut().unwrap() {
            if g["name"] == name {
                g["sha256"] = code.clone();
            }
        }
        if name != "path-proof.json" {
            f.insert(
                "path-proof.json".into(),
                serde_json::to_vec_pretty(&p).unwrap(),
            );
        }
        faults(&again(f))
    };
    let told = |all: &[(String, String)], code: &str, name: &str| {
        let has = all
            .iter()
            .any(|f| (f.0.as_str(), f.1.as_str()) == (code, name));
        assert!(has, "{code} {name}: {all:?}");
    };
    // A point of the target, and a limit of it.
    let all = changed("target.json", &|t| t.replacen("-4", "-5", 1));
    told(&all, "path_mismatch", "target.json");
    // One figure of one row, by no more than would pass the limit.
    let all = changed("samples.csv", &|t| {
        let line = t.lines().nth(700).unwrap();
        let mut c: Vec<&str> = line.split(',').collect();
        let x = format!("{:.9}", c[1].parse::<f64>().unwrap() + 0.01);
        c[1] = &x;
        t.replacen(line, &c.join(","), 1)
    });
    told(&all, "path_mismatch", "samples.csv");
    let all = changed("samples.csv", &|t| {
        let line = t.lines().nth(1234).unwrap();
        t.replacen(&format!("{line}\n"), "", 1)
    });
    told(&all, "path_mismatch", "samples.csv");
    let all = changed("errors.csv", &|t| t.replacen("grid", "end", 1));
    told(&all, "path_mismatch", "errors.csv");
    // The proof: its figure, its limit, that it was measured.
    for (was, is) in [
        ("\"xyMmPerDeg\": ", "\"xyMmPerDeg\": 1"),
        ("\"limitMm\": 0.1", "\"limitMm\": 0.2"),
        (
            "\"physicallyMeasured\": false",
            "\"physicallyMeasured\": true",
        ),
    ] {
        let all = changed("path-proof.json", &|t| t.replacen(was, is, 1));
        told(&all, "path_mismatch", "path-proof.json");
    }
    // What another program would build it up from.
    for (was, is) in [
        ("\"radius\": 4", "\"radius\": 4.1"),
        ("\"ideal_return\"", "\"spring\""),
        ("\"angle\": 0", "\"angle\": 10"),
        ("part_cam_x.step", "part_cam_y.step"),
    ] {
        let all = changed("assembly.json", &|t| t.replacen(was, is, 1));
        told(&all, "path_mismatch", "assembly.json");
    }
    // A cam that is turned after it was handed over, and one that takes another's place.
    let turned = |t: &str| {
        let ctx = Ctx::new();
        let read = lightdock::step::read(&ctx, t.as_bytes(), "cam").unwrap();
        let mut cam = read.body(0).0;
        cam.transform(&ten_degrees());
        parametric::step::part(&ctx, "cam_x", &cam).unwrap()
    };
    let all = changed("part_cam_x.step", &turned);
    told(&all, "step_mismatch", "part_cam_x.step");
    let other = |t: &str| {
        let y = String::from_utf8(whole["cam_push_y.dxf"].clone()).unwrap();
        assert_ne!(t, y);
        y
    };
    let all = changed("cam_push_x.dxf", &other);
    told(&all, "drawing_mismatch", "cam_push_x.dxf");
    // One that is not there, and one too many.
    let mut f = whole.clone();
    f.remove("cam_push_z.dxf");
    assert_eq!(faults(&again(f))[0].0, "files_mismatch");
    let mut f = whole.clone();
    f.insert("cam_more.dxf".into(), f["cam_push_z.dxf"].clone());
    assert_eq!(faults(&again(f))[0].0, "files_mismatch");
}

/// Of a content that is off its target there is a package to find the fault with: the figures and
/// the counterexample, and no solid that somebody could take for the thing.
/// A yes to a target of which some was the user's and some a program's holds for just that, and both
/// packages tell it place by place.
#[test]
fn a_package_of_the_third_form_tells_of_each_place_of_a_target() {
    let h = handed();
    let m = &h.examined.model;
    let by = |by: &str| {
        let words = json!({ "kind": "told", "words": "đề bài" });
        Some(json!({ "by": by, "evidence": words }))
    };
    let told = |angle: &str| {
        record::of_places(m, |path| match path {
            "target.segments.s2.xy" => by("user"),
            "target.segments.s2.to" => by(angle),
            _ => None,
        })
    };
    let (sources, other) = (told("agent"), told("user"));
    let s = saved(m);
    let yes = Evidence::new(&s.project, "R1", &s.content_hash, 1, NOW)
        .with_path(h.swept.seen())
        .with_sources(Some(record::sha256(&sources)));
    let course = || Course {
        angles: (0..=36).map(|k| f64::from(k) * 10.0).collect(),
        steps: Vec::new(),
    };
    let of = (&s, &h.examined);
    let ctx = Ctx::new();
    let moved = |by| journey(&ctx, of, Some(&yes), Some(&h.swept), course(), Some(by));
    let still = |by| package(&ctx, &s, &yes, Some(by), NOW);
    // The same figures, and another who chose an angle: not what the yes was given on.
    assert!(matches!(moved(&other), Err(PackageError::Altered)));
    assert!(matches!(still(&other), Err(PackageError::Altered)));

    let opens = |bytes: &[u8]| match package::verify(bytes, &Ctx::new()) {
        Ok(_) => Vec::new(),
        Err(Refused::Faults(f)) => (f.iter())
            .map(|f| (f.code.to_string(), f.file.clone().unwrap_or_default()))
            .collect(),
        Err(Refused::Canceled) => panic!("canceled"),
    };
    let still = still(&sources).unwrap_or_else(|e| panic!("{e}")).bytes;
    let moved = moved(&sources).unwrap_or_else(|e| panic!("{e}")).bytes;
    type Opens<'a> = &'a dyn Fn(&[u8]) -> Vec<(String, String)>;
    let both: [(Vec<u8>, Opens); 2] = [(still, &opens), (moved, &faults)];
    for (bytes, opens) in both {
        assert_eq!(opens(&bytes), Vec::new());
        let files = unzip(&bytes);
        assert_eq!(read_json(&files, "manifest.json")["schemaVersion"], 3);
        assert_eq!(read_json(&files, "sources.json"), sources);
        let changed = |name: &str, to: &dyn Fn(&mut Value)| {
            let mut files = files.clone();
            let mut v = read_json(&files, name);
            to(&mut v);
            files.insert(name.into(), serde_json::to_vec_pretty(&v).unwrap());
            opens(&again(files))
                .into_iter()
                .map(|f| f.0)
                .collect::<Vec<_>>()
        };
        // Another who chose an angle, every checksum put right.
        let at = "target.segments.s2.to";
        let user = |v: &mut Value| v["figures"][at]["source"]["by"] = json!("user");
        assert_eq!(changed("sources.json", &user), ["sources_mismatch"]);
        // Nor does it pass for one of the second form, which told of the whole alone.
        let second = |v: &mut Value| v["schemaVersion"] = json!(2);
        assert_eq!(changed("manifest.json", &second), ["sources_mismatch"]);
    }
}

#[test]
fn what_is_off_its_target_goes_out_as_a_finding_and_nothing_else() {
    let mut v = handed().examined.model.value();
    v["parameters"]["phase_y"]["value"] = json!(10);
    let e = examine(&Ctx::new(), &Model::read(&v).unwrap()).unwrap();
    let j = packed(&e, None, false, &[0.0]);
    assert!(j.file_name.ends_with("-CHUA-DAT.zip"), "{}", j.file_name);
    let files = unzip(&j.bytes);
    let solid = |n: &&String| n.ends_with(".step") || n.ends_with(".dxf");
    assert_eq!(files.keys().filter(solid).count(), 0);
    let p = read_json(&files, "path-proof.json");
    assert!(round10::shaped("hsa.path-proof/v1", &p));
    assert_eq!(
        (&p["status"], &p["revision"]),
        (&json!("FAIL"), &Value::Null)
    );
    assert_eq!(p["geometry"]["files"], json!([]));
    assert_eq!(p["problems"][0]["details"]["cams"][0]["cam"], "cam_y");
    let a = read_json(&files, "assembly.json");
    assert!(round10::shaped("hsa.assembly/v1", &a), "{a:#}");
    assert_eq!(a["parts"][0]["file"], Value::Null);
    assert_eq!(faults(&j.bytes), []);
    // With a proof of its own that says it passes.
    let mut f = files.clone();
    let text = String::from_utf8(f["path-proof.json"].clone()).unwrap();
    let text = text.replace("\"FAIL\"", "\"PASS\"");
    f.insert("path-proof.json".into(), text.into_bytes());
    let all = faults(&again(f));
    assert_eq!(
        all,
        [("path_mismatch".to_string(), "path-proof.json".to_string())]
    );
}

/// A package of round 10 that is 4e-9 mm over its limit. To six places both figures are the same, and
/// that is how its sentences told them; later versions give as many places as it takes. And it tells
/// in how many poses the rest was looked at, which is now proved at every angle. It may not be refused
/// for its words, and nothing else of it may be other than it comes to. Which changes tell is in
/// `parametric/src/words.rs`.
#[test]
fn a_package_of_round_10_right_at_a_limit_is_held_to_its_figures_and_not_to_its_words() {
    let over =
        include_bytes!("../../parametric/tests/fixtures/round10/over-by-4e-9-diagnostic.zip");
    let files = unzip(over);
    let proof = read_json(&files, "path-proof.json");
    assert_eq!(
        proof["layers"]["nominal"]["codes"],
        json!(["path_off_target"])
    );
    let o = verify(over, &Ctx::new()).unwrap_or_else(|e| panic!("{e:?}"));
    let place = |file, at: &str| (file, at.to_string());
    let due = [
        place("path-proof.json", "/layers/contact/why"),
        place("path-proof.json", "/layers/nominal/why"),
        place("path-proof.json", "/problems/0/reason"),
        place("scan.json", "/problems/0/reason"),
        place("scan.json", "/way/layers/contact/why"),
        place("scan.json", "/way/layers/nominal/why"),
    ];
    let mut told = o.other_words;
    told.sort();
    assert_eq!(told, due);

    let with = |at: &str, v: Value| {
        let mut f = files.clone();
        let mut said = proof.clone();
        *said.pointer_mut(at).unwrap() = v;
        f.insert("path-proof.json".into(), serde_json::to_vec(&said).unwrap());
        verify_but_for_the_scan(&again(f), &Ctx::new())
    };
    // Any other sentence is told of as well, and a figure is no sentence.
    let why = "/layers/freedom/why";
    let o = with(why, json!("Đạt.")).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(o.other_words.contains(&place("path-proof.json", why)));
    let Err(Refused::Faults(all)) = with("/checks/xyMax/worstMm", json!(0.0012)) else {
        panic!("a figure was changed and nothing said so");
    };
    assert_eq!(all[0].code, "path_mismatch", "{all:?}");
}

/// The yes to a way goes by a code of the report, words and all. Here 3e-7 mm of the limit are not
/// proved, and a person said yes to R1 all the same. One that was given to the words of
/// round 10 counts for the same finding, and is handed over in the words it was given to.
#[test]
fn a_yes_to_the_words_of_round_10_still_counts() {
    let open = include_bytes!("../../parametric/tests/fixtures/round10/open-by-3e-7-r1-motion.zip");
    let files = unzip(open);
    let o = verify(open, &Ctx::new()).unwrap_or_else(|e| panic!("{e:?}"));
    let seen = o.manifest.approval.as_ref().and_then(|a| a.path.as_ref());
    let (seen, swept) = (seen.unwrap(), o.swept.as_ref().unwrap());
    let before = swept.as_before().pop().expect("it was told otherwise then");
    assert_ne!(before.sha256(), swept.sha256(), "other words, another code");
    // The words are those that round 10 wrote.
    let (told, was) = (before.whole_report(), read_json(&files, "scan.json"));
    let mut words = o.other_words.iter().filter(|w| w.0 == "scan.json");
    assert!(words.clone().count() > 0);
    assert!(words.all(|(_, at)| told.pointer(at) == was.pointer(at)));

    // As a person on this machine was shown it then.
    let mut then = seen.clone();
    then.report_sha256 = before.sha256();
    let shown = then.as_shown(swept).expect("the same finding");
    assert_eq!(shown.whole_report(), told);
    // The code is of every digit, and the math library of another system may give another last one.
    // Then the yes of the person who had the package made does not count here, and is asked for anew.
    assert_eq!(seen.is_what(swept), told == was);

    // Not one to another finding.
    then.report_sha256 = sha256_hex(b"another");
    assert!(!then.is_what(swept));
}
