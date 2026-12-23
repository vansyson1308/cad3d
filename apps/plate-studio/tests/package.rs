//! The package a shop receives: what is in it, that it can be opened again as the same project,
//! and that a changed, missing or wrong file is found.

mod common;

use std::io::{Cursor, Read, Write};

use common::{Garbles, Lies};
use plate_studio::kernel::{Failure, Kernel, Springrep};
use plate_studio::model::{PlateSpec, holes, sample_spec, sha256_hex};
use plate_studio::package::{Package, PackageError, package, verify};
use plate_studio::project::{Invalid, Project};
use springrep::ctx::Ctx;
use springrep::topo::Brep;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const NOW: &str = "2026-01-02T03:04:05Z";

/// The sample with B widened and then turned, saved as R2.
fn turned() -> Project {
    let mut p = Project::sample();
    p.draft.spec.b.pitch_x = 66.0;
    p.draft.spec.b.rotation = 90;
    p.draft.note = "Khách đồng ý xoay B <qua điện thoại> & chờ email".into();
    p.save_revision("B xoay 90°").expect("it is saved");
    p
}

fn made(p: &Project, id: &str) -> Package {
    package(&Springrep, &Ctx::new(), p, id, NOW).unwrap_or_else(|e| panic!("{e}"))
}

fn files(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = ZipArchive::new(Cursor::new(bytes)).expect("a ZIP");
    (0..z.len())
        .map(|k| {
            let mut f = z.by_index(k).expect("a file");
            let mut data = Vec::new();
            f.read_to_end(&mut data).expect("it unpacks");
            (f.name().expect("a name").into_owned(), data)
        })
        .collect()
}

fn zipped(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        z.start_file(name.as_str(), SimpleFileOptions::default())
            .expect("a file");
        z.write_all(data).expect("written");
    }
    z.finish().expect("a ZIP").into_inner()
}

#[test]
fn r2_goes_out_whole_and_comes_back_as_the_same_project() {
    let p = turned();
    let r2 = p.revision("R2").expect("saved").clone();
    let out = made(&p, "R2");
    assert_eq!(out.file_name, "Doi-cum-ga-01_R2.zip");
    let all = files(&out.bytes);
    let names: Vec<&str> = all.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "Doi-cum-ga-01_R2.step",
            "project.json",
            "holes.csv",
            "review.svg",
            "manifest.json"
        ]
    );
    for f in &out.manifest.files {
        let data = &all.iter().find(|a| a.0 == f.path).expect("listed").1;
        assert_eq!(
            (f.bytes, f.sha256.clone()),
            (data.len() as u64, sha256_hex(data))
        );
    }
    let m = &out.manifest;
    assert_eq!(m.revision.content_hash, r2.content_hash);
    assert_eq!(m.revision.revision_hash, r2.revision_hash);
    assert_eq!(m.kernel.version, springrep::VERSION);
    assert_eq!(m.kernel.source, springrep::SOURCE);
    assert_eq!(
        (m.unit.as_str(), m.step.solids, m.step.through_holes),
        ("mm", 1, 8)
    );
    assert!((m.step.volume_mm3 - 74286.725877).abs() < 1e-5);
    assert!(m.review.sample_rules && !m.review.not_checked.is_empty());
    assert!(
        m.review
            .cautions
            .iter()
            .any(|c| c.contains("B đổi 0° → 90°"))
    );

    let csv = String::from_utf8(all[2].1.clone()).expect("text");
    let lines: Vec<&str> = csv.split("\r\n").collect();
    assert_eq!(lines[0], "id,cluster,x,y,diameter,type,unit");
    assert_eq!(lines[1], "\"A.NE\",\"A\",40,25,8,through,mm");
    assert_eq!(lines[5], "\"B.NE\",\"B\",-20,33,6,through,mm");
    assert_eq!(lines.len(), 10);

    // Opened elsewhere: the same plate, codes and holes, and both revisions.
    let back = Project::from_json(&all[1].1).expect("it opens");
    assert_eq!(back.revisions, p.revisions);
    assert_eq!(back.draft.spec, r2.spec);
    assert_eq!(holes(&back.draft.spec), holes(&r2.spec));
    // And worked on, with what was sent unchanged.
    let mut next = back.clone();
    next.draft.spec.plate.thickness = 10.0;
    next.save_revision("Dày 10").expect("it is saved");
    assert_eq!(next.revisions[..2], p.revisions[..]);
    assert_eq!(next.revisions[2].parent.as_deref(), Some("R2"));
}

/// The same work on a plate that shares no figure with the sample, off the centre and turned.
#[test]
fn another_plate_gets_its_own_package() {
    let mut s = sample_spec();
    s.plate.width = 210.5;
    s.plate.height = 134.25;
    s.plate.thickness = 12.7;
    (s.a.pitch_x, s.a.pitch_y, s.a.diameter) = (150.0, 90.0, 11.0);
    (s.a.center_x, s.a.center_y) = (-8.25, 3.5);
    (s.b.pitch_x, s.b.pitch_y, s.b.diameter) = (47.3, 71.0, 5.5);
    (s.b.center_x, s.b.center_y, s.b.rotation) = (12.0, -6.5, 270);
    s.rules.min_hole_gap = 4.5;
    s.rules.min_edge_gap = 6.0;
    s.rules.sample = false;
    s.rules.source = "Xưởng Hòa, 12/2025".into();
    let mut p = Project::new("Gá bơm số 7", s.clone());
    p.save_revision("Lần đầu").expect("it is saved");
    let out = made(&p, "R1");
    assert_eq!(out.file_name, "Ga-bom-so-7_R1.zip");
    let want = 12.7
        * (210.5 * 134.25 - std::f64::consts::PI * (4.0 * 5.5f64.powi(2) + 4.0 * 2.75f64.powi(2)));
    assert!((out.manifest.step.volume_mm3 - want).abs() < 1e-6 * want.sqrt());
    assert_eq!(out.manifest.review.rule_source, "Xưởng Hòa, 12/2025");
    let opened = verify(&out.bytes, &Ctx::new()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(opened.project.revisions[0].spec, s);
}

#[test]
fn a_changed_missing_or_added_file_is_found() {
    let out = made(&turned(), "R2");
    let all = files(&out.bytes);
    let ctx = Ctx::new();
    assert!(verify(&zipped(&all), &ctx).is_ok());
    for k in 0..all.len() {
        let mut less = all.clone();
        less.remove(k);
        assert!(
            verify(&zipped(&less), &ctx).is_err(),
            "without {}",
            all[k].0
        );
        if all[k].0 != "manifest.json" {
            let mut other = all.clone();
            let half = other[k].1.len() / 2;
            other[k].1[half] ^= 1;
            assert!(
                verify(&zipped(&other), &ctx).is_err(),
                "changed {}",
                all[k].0
            );
        }
    }
    // The manifest has no checksum: what it says of the plate is checked against the plate.
    let text = String::from_utf8(all[4].1.clone()).expect("text");
    for (from, to) in [
        ("\"name\": \"B xoay 90°\"", "\"name\": \"Bản cuối\""),
        ("\"id\": \"R2\"", "\"id\": \"R1\""),
        ("\"sampleRules\": true", "\"sampleRules\": false"),
        ("\"shown\": \"4,00\"", "\"shown\": \"9,00\""),
        ("\"solids\": 1", "\"solids\": \"1\""),
        ("\"volumeMm3\": 7", "\"volumeMm3\": 8"),
    ] {
        assert!(text.contains(from), "{from} in {text}");
        let mut other = all.clone();
        other[4].1 = text.replacen(from, to, 1).into_bytes();
        assert!(verify(&zipped(&other), &ctx).is_err(), "{from} to {to}");
    }
    let mut more = all.clone();
    more.push(("doc-them.txt".into(), b"x".to_vec()));
    assert!(verify(&zipped(&more), &ctx).is_err());
    assert!(verify(b"not a zip", &ctx).is_err());
}

/// Checksums made good again do not hide a STEP file of another plate.
#[test]
fn a_step_of_another_plate_is_found_behind_good_checksums() {
    let out = made(&turned(), "R2");
    let mut all = files(&out.bytes);
    let mut other = turned().revision("R2").expect("saved").spec.clone();
    other.b.center_x = 0.25;
    let ctx = Ctx::new();
    let solid = Springrep.solid(&ctx, &other).expect("it builds");
    let step = Springrep
        .step(&ctx, &solid, "x")
        .expect("it writes")
        .into_bytes();
    let mut m: serde_json::Value = serde_json::from_slice(&all[4].1).expect("JSON");
    m["files"][0]["sha256"] = sha256_hex(&step).into();
    m["files"][0]["bytes"] = step.len().into();
    all[0].1 = step;
    all[4].1 = m.to_string().into_bytes();
    let why = verify(&zipped(&all), &ctx).err().expect("it is found");
    assert!(why.iter().any(|w| w.contains("B.NE")), "{why:?}");
}

/// One hole of B moved, the rest as asked: the volume is the same and the package still stops.
#[test]
fn a_solid_with_one_hole_elsewhere_stops_the_package() {
    fn shifted(s: &PlateSpec) -> PlateSpec {
        let mut s = s.clone();
        s.b.center_y += 0.001;
        s
    }
    let got = package(&Lies(shifted), &Ctx::new(), &turned(), "R2", NOW);
    match got.err().expect("it stops") {
        PackageError::Kernel(Failure::Mismatch { reasons, .. }) => {
            assert!(reasons.iter().any(|r| r.contains("B.")), "{reasons:?}");
            assert!(!reasons.iter().any(|r| r.contains("tích")), "{reasons:?}");
        }
        e => panic!("{e}"),
    }
}

#[test]
fn a_step_that_does_not_read_back_stops_the_package() {
    struct Refuses;
    impl Kernel for Refuses {
        fn solid(&self, ctx: &Ctx, _: &PlateSpec) -> springrep::Result<Brep> {
            let mut s = sample_spec();
            s.a.diameter = f64::NAN;
            Springrep.solid(ctx, &s)
        }
        fn step(&self, ctx: &Ctx, solid: &Brep, name: &str) -> springrep::Result<String> {
            Springrep.step(ctx, solid, name)
        }
    }
    let kernels: [&dyn Kernel; 4] = [
        &Garbles(|t| t[..t.len() / 2].to_string()),
        &Garbles(|_| String::new()),
        // The same shapes in another unit: every length reads back a thousand times too long.
        &Garbles(|t| t.replace("SI_UNIT(.MILLI.,.METRE.)", "SI_UNIT($,.METRE.)")),
        &Refuses,
    ];
    for (k, kernel) in kernels.into_iter().enumerate() {
        let got = package(kernel, &Ctx::new(), &turned(), "R2", NOW);
        assert!(matches!(got, Err(PackageError::Kernel(_))), "kernel {k}");
    }
}

#[test]
fn a_revision_changed_since_it_was_saved_is_not_packaged() {
    let mut p = turned();
    p.revisions[1].spec.plate.thickness = 9.0;
    let got = package(&Springrep, &Ctx::new(), &p, "R2", NOW);
    assert!(matches!(got, Err(PackageError::Altered(_))));
    // Its parent's record is covered too: R2's own code rests on R1's.
    let mut p = turned();
    p.revisions[0].name = "Tên khác".into();
    assert!(matches!(
        Project::from_json(p.to_json().as_bytes()),
        Err(Invalid::Inconsistent(_))
    ));
}

/// What a user types stays text in the drawing, whatever it looks like.
#[test]
fn typed_text_is_no_markup_and_no_formula() {
    let nasty = "=HYPERLINK(\"http://x\")</text><script>alert(1)</script>&";
    let mut p = Project::new(nasty, sample_spec());
    p.draft.spec.rules.source = nasty.into();
    p.draft.spec.rules.sample = false;
    p.draft.note = format!("{nasty}\u{0}\u{b}");
    p.save_revision(nasty).expect("it is saved");
    let out = made(&p, "R1");
    let all = files(&out.bytes);
    assert_eq!(
        out.file_name,
        "HYPERLINK-http-x-text-script-alert-1-script_R1.zip"
    );
    let svg = String::from_utf8(all[3].1.clone()).expect("text");
    assert!(!svg.contains("<script"));
    assert!(svg.contains("&lt;script&gt;"));
    assert!(!svg.contains(['\u{0}', '\u{b}']));
    let csv = String::from_utf8(all[2].1.clone()).expect("text");
    assert!(!csv.contains("HYPERLINK"));
    assert!(verify(&out.bytes, &Ctx::new()).is_ok());
}

/// Packages already sent must go on opening: the sample beside the README stands for them.
#[test]
fn the_sample_package_still_opens() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/goi-mau/Doi-cum-ga-01_R2.zip"
    );
    let bytes = std::fs::read(path).expect("the sample is there");
    let opened = verify(&bytes, &Ctx::new()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(opened.manifest.revision.id, "R2");
    assert_eq!(opened.project.revisions[1].spec, {
        let mut s = sample_spec();
        s.b.pitch_x = 66.0;
        s.b.rotation = 90;
        s
    });
}
