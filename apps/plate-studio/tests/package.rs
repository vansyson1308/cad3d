//! The package a shop receives: what is in it, that it can be opened again as the same project,
//! and that a changed, missing or wrong file is found.

mod common;

use std::io::{Cursor, Read, Write};

use common::{Garbles, Lies};
use plate_studio::dxf::write;
use plate_studio::evaluate::evaluate;
use plate_studio::kernel::{Failure, Kernel, Springrep};
use plate_studio::model::{Hole, Plate, PlateSpec, holes, sample_spec, sha256_hex};
use plate_studio::package::{Package, PackageError, holes_csv, package, verify};
use plate_studio::project::{Invalid, Project};
use plate_studio::sheet::{About, draw};
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use springrep::math::{Frame, Vec2, Vec3};
use springrep::profile::Profile;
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
            "Doi-cum-ga-01_R2.dxf",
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
    // The drawing is an extra: a reader of the first version of the manifest still knows it.
    let told: serde_json::Value = serde_json::from_slice(&all[5].1).expect("JSON");
    assert_eq!(told["schemaVersion"], 1);
    assert_eq!(told["files"][0]["path"], "Doi-cum-ga-01_R2.step");
    assert_eq!(
        told["drawing"],
        serde_json::json!({
            "format": "DXF", "version": "AC1009", "unit": "mm", "scale": 1,
            "layers": { "outline": "OUTLINE", "holes": "HOLES" }, "circles": 8,
        })
    );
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
    let text = String::from_utf8(all[5].1.clone()).expect("text");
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
        other[5].1 = text.replacen(from, to, 1).into_bytes();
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
    let mut m: serde_json::Value = serde_json::from_slice(&all[5].1).expect("JSON");
    m["files"][0]["sha256"] = sha256_hex(&step).into();
    m["files"][0]["bytes"] = step.len().into();
    all[0].1 = step;
    all[5].1 = m.to_string().into_bytes();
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
    // It was made before there was a drawing, and its manifest reads as it did.
    assert_eq!(opened.manifest.drawing, None);
    let all = files(&bytes);
    assert!(!all.iter().any(|f| f.0.ends_with(".dxf")));
    let text = serde_json::to_string_pretty(&opened.manifest).expect("JSON") + "\n";
    assert_eq!(all.last().expect("a manifest").1, text.into_bytes());
    assert_eq!(opened.project.revisions[1].spec, {
        let mut s = sample_spec();
        s.b.pitch_x = 66.0;
        s.b.rotation = 90;
        s
    });
}

/// The groups of a DXF text: a code on one line, its value on the next.
type Groups = Vec<(i32, String)>;

fn groups(text: &str) -> Groups {
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len() % 2, 0);
    let pair = |p: &[&str]| (p[0].trim().parse().expect("a code"), p[1].to_string());
    lines.chunks(2).map(pair).collect()
}

/// The lines of `kind` in `g`: from the group 0 that names each one up to the next group 0.
fn spans(g: &Groups, kind: &str) -> Vec<std::ops::Range<usize>> {
    let ends = |from: usize| (from + 1..g.len()).find(|&k| g[k].0 == 0);
    (0..g.len())
        .filter(|&k| g[k].0 == 0 && g[k].1 == kind)
        .map(|k| k..ends(k).unwrap_or(g.len()))
        .collect()
}

/// The group of this code in the `n`th of `kind`, which must hold it once.
fn at<'a>(g: &'a mut Groups, kind: &str, n: usize, code: i32) -> &'a mut String {
    let span = spans(g, kind)[n].clone();
    let mut all = g[span].iter_mut().filter(|p| p.0 == code);
    let one = all.next().unwrap_or_else(|| panic!("{kind} has a {code}"));
    assert!(all.next().is_none(), "{kind} has more than one {code}");
    &mut one.1
}

fn figure(g: &mut Groups, kind: &str, n: usize, code: i32) -> f64 {
    at(g, kind, n, code).parse().expect("a number")
}

/// Which circle is drawn about (x, y).
fn circle_at(g: &mut Groups, x: f64, y: f64) -> usize {
    (0..spans(g, "CIRCLE").len())
        .find(|&n| {
            let (dx, dy) = (
                figure(g, "CIRCLE", n, 10) - x,
                figure(g, "CIRCLE", n, 20) - y,
            );
            dx.abs() + dy.abs() < 1e-9
        })
        .unwrap_or_else(|| panic!("a circle about ({x}, {y})"))
}

/// 140.5 × 90.25 × 6, A 100.5 × 60.25 Ø6.6 about the origin, B 64.3 × 36.7 Ø4.2 about (5.1, 3.7)
/// and turned by 90°: no line through the middle mirrors it, and no two of its figures are alike.
fn uneven() -> Project {
    let mut s = sample_spec();
    (s.plate.width, s.plate.height, s.plate.thickness) = (140.5, 90.25, 6.0);
    (s.a.pitch_x, s.a.pitch_y, s.a.diameter) = (100.5, 60.25, 6.6);
    (s.b.pitch_x, s.b.pitch_y, s.b.diameter) = (64.3, 36.7, 4.2);
    (s.b.center_x, s.b.center_y, s.b.rotation) = (5.1, 3.7, 90);
    let mut p = Project::new("Tấm lệch", s);
    p.save_revision("Lần đầu").expect("it is saved");
    p
}

/// Where B.NE of that plate is. In its own pattern it lies at (32.15, 18.35), which a quarter turn
/// takes to (−18.35, 32.15), and B's middle moves that by (5.1, 3.7).
const B_NE: (f64, f64) = (-13.25, 35.85);

/// The drawing read here, by the plain rules of the format, against figures worked out by hand.
#[test]
fn the_drawing_is_the_outline_and_eight_circles_and_nothing_else() {
    let out = made(&uneven(), "R1");
    let all = files(&out.bytes);
    assert_eq!(all[4].0, "Tam-lech_R1.dxf");
    let text = String::from_utf8(all[4].1.clone()).expect("text");
    assert!(text.is_ascii());
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    let mut g = groups(&text);

    let kinds: Vec<&str> = g
        .iter()
        .filter(|p| p.0 == 0)
        .map(|p| p.1.as_str())
        .collect();
    let (corners, circles) = (["VERTEX"; 4], ["CIRCLE"; 8]);
    let want: [&[&str]; 7] = [
        &["SECTION", "ENDSEC", "SECTION", "TABLE", "LTYPE", "ENDTAB"],
        &["TABLE", "LAYER", "LAYER", "ENDTAB", "ENDSEC"],
        &["SECTION", "POLYLINE"],
        &corners,
        &["SEQEND"],
        &circles,
        &["ENDSEC", "EOF"],
    ];
    assert_eq!(kinds, want.concat());

    for (name, code, value) in [("$INSUNITS", 70, "4"), ("$MEASUREMENT", 70, "1")] {
        let k = g.iter().position(|p| p.1 == name).expect(name);
        assert_eq!(g[k], (9, name.into()));
        assert_eq!(g[k + 1], (code, value.into()));
    }
    let layers = [
        at(&mut g, "LAYER", 0, 2).clone(),
        at(&mut g, "LAYER", 1, 2).clone(),
    ];
    assert_eq!(layers, ["OUTLINE", "HOLES"]);
    let entities = spans(&g, "POLYLINE")[0].start;
    for (kind, layer) in [
        ("POLYLINE", "OUTLINE"),
        ("VERTEX", "OUTLINE"),
        ("SEQEND", "OUTLINE"),
        ("CIRCLE", "HOLES"),
    ] {
        for n in 0..spans(&g, kind).len() {
            assert_eq!(at(&mut g, kind, n, 8), layer, "{kind} {n}");
        }
    }

    // Closed, its corners in turn: round them the area is the blank's, and no side is slanted.
    assert_eq!(at(&mut g, "POLYLINE", 0, 70), "1");
    let c: Vec<(f64, f64)> = (0..4)
        .map(|n| {
            (
                figure(&mut g, "VERTEX", n, 10),
                figure(&mut g, "VERTEX", n, 20),
            )
        })
        .collect();
    assert!(
        c.iter().all(|p| (p.0.abs(), p.1.abs()) == (70.25, 45.125)),
        "{c:?}"
    );
    let area: f64 = (0..4)
        .map(|k| (c[k], c[(k + 1) % 4]))
        .map(|(p, q)| (p.0 * q.1 - q.0 * p.1) / 2.0)
        .sum();
    assert_eq!(area, 140.5 * 90.25);

    for (x, y, r) in [
        (50.25, 30.125, 3.3),
        (-50.25, 30.125, 3.3),
        (-50.25, -30.125, 3.3),
        (50.25, -30.125, 3.3),
        (B_NE.0, B_NE.1, 2.1),
        (-13.25, -28.45, 2.1),
        (23.45, -28.45, 2.1),
        (23.45, 35.85, 2.1),
    ] {
        let n = circle_at(&mut g, x, y);
        assert_eq!(figure(&mut g, "CIRCLE", n, 40), r, "about ({x}, {y})");
    }

    // The shortest decimals, and the very numbers the project gives.
    for (code, v) in g[entities..].iter().filter(|p| (10..=40).contains(&p.0)) {
        let read: f64 = v.parse().expect("a number");
        assert_eq!(&read.to_string(), v);
        assert!(*code != 30 || read == 0.0, "z = {v}");
    }
    for (n, h) in holes(&uneven().draft.spec).iter().enumerate() {
        let read = [10, 20, 40].map(|code| figure(&mut g, "CIRCLE", n, code));
        assert_eq!(read, [h.x, h.y, h.d / 2.0], "{}", h.id);
    }
}

/// The package `all` with its drawing as `change` leaves it, and the manifest's checksum made good.
fn redrawn(all: &[(String, Vec<u8>)], change: impl Fn(&mut Groups)) -> Vec<u8> {
    let mut all = all.to_vec();
    let mut g = groups(std::str::from_utf8(&all[4].1).expect("text"));
    change(&mut g);
    let text: String = g.iter().map(|(code, v)| format!("{code}\n{v}\n")).collect();
    let mut m: serde_json::Value = serde_json::from_slice(&all[5].1).expect("JSON");
    m["files"][4]["sha256"] = sha256_hex(text.as_bytes()).into();
    m["files"][4]["bytes"] = text.len().into();
    all[4].1 = text.into_bytes();
    all[5].1 = m.to_string().into_bytes();
    zipped(&all)
}

/// The same cuts written another way are the same drawing: it is read, not compared as text.
#[test]
fn a_drawing_written_another_way_is_the_same_drawing() {
    let all = files(&made(&uneven(), "R1").bytes);
    let ctx = Ctx::new();
    let same = |change: fn(&mut Groups)| verify(&redrawn(&all, change), &ctx).err();
    assert_eq!(same(|_| {}), None);
    assert_eq!(same(|g| g.insert(0, (999, "ghi chú".into()))), None);
    // Every figure with an exponent, the holes from last to first, the outline the other way round.
    let other = |g: &mut Groups| {
        let entities = spans(g, "POLYLINE")[0].start;
        for (_, v) in g[entities..]
            .iter_mut()
            .filter(|p| [10, 20, 40].contains(&p.0))
        {
            *v = format!("{:e}", v.parse::<f64>().expect("a number"));
        }
        for kind in ["CIRCLE", "VERTEX"] {
            let all = spans(g, kind);
            let turned: Groups = all
                .iter()
                .rev()
                .flat_map(|s| g[s.clone()].to_vec())
                .collect();
            g.splice(all[0].start..all.last().expect("some").end, turned);
        }
    };
    assert_eq!(same(other), None);
}

#[test]
fn a_wrong_drawing_is_found_behind_good_checksums() {
    fn b_ne(g: &mut Groups) -> usize {
        circle_at(g, B_NE.0, B_NE.1)
    }
    fn add(g: &mut Groups, kind: &str, more: &[(i32, &str)]) {
        let end = g.len() - 2;
        let own = [(0, kind), (8, "HOLES"), (10, "0"), (20, "0"), (30, "0")];
        let all = own.iter().chain(more).map(|(c, v)| (*c, v.to_string()));
        g.splice(end..end, all);
    }
    /// What is said of a drawing, and what was done to it.
    type Case = (&'static str, fn(&mut Groups));
    let cases: [Case; 25] = [
        ("không thấy lỗ B.NE tại (−13,25; 35,85)", |g| {
            let n = b_ne(g);
            *at(g, "CIRCLE", n, 10) = "-13.249".into();
        }),
        // The diameter where the radius belongs.
        ("lỗ B.NE vẽ bán kính 4,2, cần 2,1", |g| {
            let n = b_ne(g);
            *at(g, "CIRCLE", n, 40) = "4.2".into();
        }),
        ("không thấy lỗ B.NE", |g| {
            let n = b_ne(g);
            g.drain(spans(g, "CIRCLE")[n].clone());
        }),
        ("có 9 vòng tròn, cần 8", |g| {
            add(g, "CIRCLE", &[(40, "1")])
        }),
        // y down, as on a screen.
        ("không thấy lỗ B.NE", |g| {
            for (_, v) in g.iter_mut().filter(|p| p.0 == 20) {
                *v = (-v.parse::<f64>().expect("a number")).to_string();
            }
        }),
        ("vòng bao để hở", |g| {
            *at(g, "POLYLINE", 0, 70) = "0".into()
        }),
        ("vòng bao không có góc (70,25; 45,125)", |g| {
            *at(g, "VERTEX", 2, 10) = "70.24".into();
        }),
        // Two corners changed about: the outline crosses itself.
        ("vòng bao không đi thẳng qua bốn góc", |g| {
            let (s, t) = (spans(g, "VERTEX")[1].clone(), spans(g, "VERTEX")[2].clone());
            let turned = [g[t.clone()].to_vec(), g[s.clone()].to_vec()].concat();
            g.splice(s.start..t.end, turned);
        }),
        ("có 0 vòng bao", |g| {
            let from = spans(g, "POLYLINE")[0].start;
            g.drain(from..spans(g, "SEQEND")[0].end);
        }),
        ("có 2 vòng bao", |g| {
            let (from, to) = (spans(g, "POLYLINE")[0].start, spans(g, "SEQEND")[0].end);
            let twice = g[from..to].to_vec();
            g.splice(from..from, twice);
        }),
        ("có LINE", |g| {
            add(g, "LINE", &[(11, "9"), (21, "0"), (31, "0")])
        }),
        ("có TEXT", |g| add(g, "TEXT", &[(40, "3"), (1, "A.NE")])),
        ("có DIMENSION", |g| add(g, "DIMENSION", &[(70, "0")])),
        ("có POINT", |g| add(g, "POINT", &[])),
        ("có INSERT", |g| add(g, "INSERT", &[(2, "X")])),
        // An arc for a side, a circle seen from below, a circle off the plane.
        ("mã nhóm 42", |g| {
            let k = spans(g, "VERTEX")[0].end;
            g.insert(k, (42, "0.5".into()));
        }),
        ("mã nhóm 230", |g| {
            let k = spans(g, "CIRCLE")[0].end;
            g.insert(k, (230, "-1".into()));
        }),
        ("nằm ở z = 6", |g| *at(g, "CIRCLE", 0, 30) = "6".into()),
        ("lỗ A.NE nằm ở lớp OUTLINE, cần HOLES", |g| {
            let n = circle_at(g, 50.25, 30.125);
            *at(g, "CIRCLE", n, 8) = "OUTLINE".into();
        }),
        ("thiếu lớp HOLES", |g| {
            *at(g, "LAYER", 1, 2) = "0".into()
        }),
        ("lớp HOLES bị tắt", |g| {
            *at(g, "LAYER", 1, 62) = "-1".into()
        }),
        // Inches.
        ("$INSUNITS không phải 4", |g| {
            let k = g.iter().position(|p| p.1 == "$INSUNITS").expect("a unit");
            g[k + 1].1 = "1".into();
        }),
        ("EOF", |g| g.truncate(g.len() - 1)),
        ("không phải số", |g| {
            *at(g, "CIRCLE", 0, 40) = "NaN".into()
        }),
        ("lặp mã nhóm 40", |g| {
            let k = spans(g, "CIRCLE")[0].end;
            g.insert(k, (40, "3.3".into()));
        }),
    ];
    let all = files(&made(&uneven(), "R1").bytes);
    let ctx = Ctx::new();
    for (told, change) in cases {
        let why = verify(&redrawn(&all, change), &ctx).err();
        let why = why.unwrap_or_else(|| panic!("it passed: {told}"));
        assert!(
            why.len() == 1 && why[0].starts_with("Đọc lại DXF: ") && why[0].contains(told),
            "{told}: {why:?}"
        );
    }
}

/// The header and the tables cut nothing, but by them a program knows the unit, the layers and how
/// to read the rest. What another program would read there otherwise than this one is refused.
#[test]
fn a_drawing_that_others_read_otherwise_is_found() {
    fn put(g: &mut Groups, before: &str, more: &[(i32, &str)]) {
        let k = g.iter().position(|p| p.1 == before).expect(before);
        g.splice(k..k, more.iter().map(|(c, v)| (*c, v.to_string())));
    }
    /// What is said of a drawing, and what was done to it.
    type Case = (&'static str, fn(&mut Groups));
    let cases: [Case; 19] = [
        // A carriage return alone ends a line for many programs, so this comment holds a circle.
        ("ký tự điều khiển", |g| {
            let circle = "x\r0\rCIRCLE\r8\rHOLES\r10\r0\r20\r0\r30\r0\r40\r9";
            put(g, "ENDSEC", &[(999, circle)]);
        }),
        // Where an old program stops reading.
        ("ký tự điều khiển", |g| {
            g.insert(0, (999, "\u{1a}".into()))
        }),
        // Another release, which has other groups and other sections.
        ("$ACADVER", |g| {
            put(g, "$INSUNITS", &[(9, "$ACADVER"), (1, "AC1015")])
        }),
        // A second value under the unit, a variable without one, one that stretches all sizes.
        ("HEADER", |g| put(g, "$MEASUREMENT", &[(70, "1")])),
        ("HEADER", |g| put(g, "$MEASUREMENT", &[(9, "$LUNITS")])),
        ("$DIMSCALE", |g| {
            put(g, "$INSUNITS", &[(9, "$DIMSCALE"), (40, "25.4")])
        }),
        ("lặp mã nhóm 2", |g| {
            let k = spans(g, "LAYER")[0].end;
            g.insert(k, (2, "HOLES".into()));
        }),
        // A layer that is not to be cut or plotted.
        ("mã nhóm 290 lạ", |g| {
            let k = spans(g, "LAYER")[1].end;
            g.insert(k, (290, "0".into()));
        }),
        ("thiếu lớp OUTLINE", |g| {
            *at(g, "LAYER", 0, 2) = "OUTLINE ".into()
        }),
        // Colours changed about: a program that sorts its cuts by them cuts the outline first.
        ("lớp OUTLINE", |g| *at(g, "LAYER", 0, 62) = "1".into()),
        ("thiếu mã nhóm 62", |g| {
            let k = spans(g, "LAYER")[1].clone();
            let k = k.start + g[k].iter().position(|p| p.0 == 62).expect("a colour");
            g.remove(k);
        }),
        ("TABLES", |g| {
            let k = spans(g, "TABLE")[0].clone();
            g.drain(k);
        }),
        ("TABLES", |g| {
            let k = spans(g, "ENDTAB")[1].clone();
            g.drain(k);
        }),
        ("TABLES", |g| *at(g, "TABLE", 1, 2) = "UCS".into()),
        (
            "TABLE ở dòng 21 có mã nhóm 70 không phải số",
            |g| *at(g, "TABLE", 0, 70) = "x".into(),
        ),
        ("ENTITIES", |g| {
            put(g, "POLYLINE", &[(2, "BLOCKS")]);
        }),
        ("lệch khỏi gốc", |g| {
            *at(g, "POLYLINE", 0, 10) = "5".into()
        }),
        ("mã nhóm 10 lạ", |g| {
            let k = spans(g, "TABLE")[1].end;
            g.insert(k, (10, "5".into()));
        }),
        ("mã nhóm 10 lạ", |g| {
            let k = spans(g, "ENDSEC")[2].end;
            g.insert(k, (10, "5".into()));
        }),
    ];
    let all = files(&made(&uneven(), "R1").bytes);
    let ctx = Ctx::new();
    let mut passed = Vec::new();
    for (told, change) in cases {
        match verify(&redrawn(&all, change), &ctx).err() {
            None => passed.push(told),
            Some(why) => assert!(
                why.len() == 1 && why[0].starts_with("Đọc lại DXF: ") && why[0].contains(told),
                "{told}: {why:?}"
            ),
        }
    }
    assert!(passed.is_empty(), "these passed: {passed:?}");
    // The first builds named the release.
    let first = |g: &mut Groups| put(g, "$INSUNITS", &[(9, "$ACADVER"), (1, "AC1009")]);
    assert_eq!(verify(&redrawn(&all, first), &ctx).err(), None);
}

/// A drawing and its description come together or not at all.
#[test]
fn the_manifest_and_the_drawing_go_together() {
    type Files = Vec<(String, Vec<u8>)>;
    let all = files(&made(&uneven(), "R1").bytes);
    let ctx = Ctx::new();
    let found = |change: &dyn Fn(&mut Files, &mut serde_json::Value)| {
        let mut all = all.clone();
        let (_, text) = all.pop().expect("a manifest");
        let mut m: serde_json::Value = serde_json::from_slice(&text).expect("JSON");
        change(&mut all, &mut m);
        all.push(("manifest.json".into(), m.to_string().into_bytes()));
        verify(&zipped(&all), &ctx).err().map(|w| w.join(" "))
    };
    fn no_file(all: &mut Files, m: &mut serde_json::Value) {
        all.pop();
        m["files"].as_array_mut().expect("a list").pop();
    }
    fn no_word(m: &mut serde_json::Value) {
        m.as_object_mut().expect("an object").remove("drawing");
    }
    // A package as it was before there was a drawing.
    let before = found(&|all, m| {
        no_file(all, m);
        no_word(m);
    });
    assert_eq!(before, None);
    let why = found(&no_file).expect("it is found");
    assert!(why.contains("gói không có tệp"), "{why}");
    let why = found(&|_, m| no_word(m)).expect("it is found");
    assert!(why.contains("không mô tả bản vẽ Tam-lech_R1.dxf"), "{why}");
    let why = found(&|all, m| {
        let mut more = m["files"][4].clone();
        more["path"] = "khac.DXF".into();
        m["files"].as_array_mut().expect("a list").push(more);
        all.push(("khac.DXF".into(), all[4].1.clone()));
    });
    assert!(why.expect("it is found").contains("2 tệp DXF"));
    for (field, other) in [
        ("format", "SVG".into()),
        ("version", "AC1015".into()),
        ("unit", "inch".into()),
        ("scale", 2.into()),
        ("circles", 7.into()),
        (
            "layers",
            serde_json::json!({ "outline": "HOLES", "holes": "OUTLINE" }),
        ),
    ] {
        let why = found(&|_, m| m["drawing"][field] = other.clone());
        let why = why.unwrap_or_else(|| panic!("{field} is not looked at"));
        assert!(why.contains("mô tả bản vẽ DXF không đúng"), "{why}");
    }
}

/// A package taken apart, to be changed and put together again by someone who means it to pass:
/// every checksum and size in its manifest is worked out anew.
struct Forged {
    files: Vec<(String, Vec<u8>)>,
    manifest: Value,
}

impl Forged {
    fn of(bytes: &[u8]) -> Forged {
        let mut files = files(bytes);
        let (_, text) = files.pop().expect("a manifest at the end");
        Forged {
            files,
            manifest: serde_json::from_slice(&text).expect("JSON"),
        }
    }

    /// Where the file that ends so is, in the package as in its manifest.
    fn at(&self, end: &str) -> usize {
        let found = self.files.iter().position(|f| f.0.ends_with(end));
        found.unwrap_or_else(|| panic!("no {end}"))
    }

    fn text(&self, end: &str) -> String {
        String::from_utf8(self.files[self.at(end)].1.clone()).expect("text")
    }

    fn put(&mut self, end: &str, text: String) {
        let k = self.at(end);
        self.files[k].1 = text.into_bytes();
    }

    /// Writes `to` for the first `from` in a file, which must have one.
    fn edit(&mut self, end: &str, from: &str, to: &str) {
        let text = self.text(end);
        assert!(text.contains(from), "{from} in {end}: {text}");
        self.put(end, text.replacen(from, to, 1));
    }

    /// Puts one more file in, named in the manifest like the others.
    fn add(&mut self, name: &str, data: &[u8]) {
        self.files.push((name.into(), data.to_vec()));
        let all = self.manifest["files"].as_array_mut().expect("a list");
        all.push(json!({ "path": name }));
    }

    fn packed(&self) -> Vec<u8> {
        let mut m = self.manifest.clone();
        let entries = m["files"].as_array_mut().expect("a list");
        assert_eq!(entries.len(), self.files.len());
        for (entry, (_, data)) in entries.iter_mut().zip(&self.files) {
            entry["sha256"] = sha256_hex(data).into();
            entry["bytes"] = data.len().into();
        }
        let mut all = self.files.clone();
        let text = serde_json::to_vec_pretty(&m).expect("JSON");
        all.push(("manifest.json".into(), text));
        zipped(&all)
    }
}

/// What is said of the package once `change` was made to it and hidden, or that it passed.
fn found(genuine: &[u8], change: impl FnOnce(&mut Forged)) -> Result<(), String> {
    let mut p = Forged::of(genuine);
    change(&mut p);
    let opened = verify(&p.packed(), &Ctx::new());
    opened.map(|_| ()).map_err(|why| why.join(" "))
}

/// The holes of a plate with the middles of two of them changed about, each keeping its diameter.
fn swapped(spec: &PlateSpec, one: &str, other: &str) -> Vec<Hole> {
    let mut all = holes(spec);
    let at = |id| all.iter().position(|h| h.id == id).expect("a hole");
    let (j, k) = (at(one), at(other));
    let (p, q) = ((all[j].x, all[j].y), (all[k].x, all[k].y));
    (all[j].x, all[j].y) = q;
    (all[k].x, all[k].y) = p;
    all
}

/// The STEP file of `plate` with these holes, as the kernel would write it.
fn step_of(plate: &Plate, holes: &[Hole], name: &str) -> String {
    let rims = holes
        .iter()
        .flat_map(|h| Profile::named_circle(Vec2::new(h.x, h.y), h.d, &h.id).loops);
    let profile = Profile::rect(Vec2::ZERO, plate.width, plate.height).with_holes(rims);
    let base = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X).expect("a frame");
    let ctx = Ctx::new();
    let solid = springrep::ctx::sweep::extrude(
        &ctx,
        &profile.normalized().expect("a profile"),
        &base,
        plate.thickness,
        "plate",
    );
    Springrep
        .step(&ctx, &solid.expect("a solid"), name)
        .expect("it writes")
}

/// The sheet of the uneven plate as the program draws it for this specification and these holes.
fn sheet_of(p: &Project, spec: &PlateSpec, holes: Vec<Hole>) -> String {
    let r = &p.revisions[0];
    let mut e = evaluate(spec, &r.locks, None);
    e.holes = holes;
    e.content_hash = r.content_hash.clone();
    draw(&About {
        project: &p.name,
        state: &format!("{} • {}", r.id, r.name),
        at: &format!(
            "Lưu {} UTC",
            r.created_at.replace('T', " ").trim_end_matches('Z')
        ),
        note: &r.note,
        spec,
        evaluation: &e,
        fault: false,
    })
}

/// The middles of A.NE, Ø6.6, and B.NE, Ø4.2, changed about: the same volume, box and number of
/// holes, in one file at a time.
#[test]
fn two_holes_changed_about_in_one_file_are_found() {
    let p = uneven();
    let spec = p.revisions[0].spec.clone();
    let out = made(&p, "R1").bytes;
    let other = swapped(&spec, "A.NE", "B.NE");
    let cases: [(&str, String, &[&str]); 4] = [
        (
            ".step",
            step_of(&spec.plate, &other, "Tam-lech_R1"),
            &["Đọc lại STEP: ", "A.NE", "B.NE"],
        ),
        (
            ".dxf",
            write(&spec.plate, &other),
            &["Đọc lại DXF: ", "A.NE", "B.NE"],
        ),
        (
            "holes.csv",
            holes_csv(&other),
            &["holes.csv dòng 2", "A.NE", "holes.csv dòng 6", "B.NE"],
        ),
        (
            "review.svg",
            sheet_of(&p, &spec, other),
            &["review.svg dòng", "lỗ A.NE"],
        ),
    ];
    for (end, text, told) in cases {
        let why = found(&out, |p| p.put(end, text));
        let why = why.expect_err(end);
        for part in told {
            assert!(why.contains(part), "{end}: {part} in {why}");
        }
        for file in ["STEP", "DXF", "holes.csv", "review.svg"] {
            let own = told[0].contains(file);
            assert_eq!(why.contains(file), own, "{end} alone was changed: {why}");
        }
    }
    // What this test writes itself is the genuine article where nothing was changed about.
    let same = found(&out, |f| {
        let all = holes(&spec);
        assert_eq!(f.text("review.svg"), sheet_of(&p, &spec, all.clone()));
        f.put(".step", step_of(&spec.plate, &all, "Tam-lech_R1"));
    });
    assert_eq!(same, Ok(()));
}

/// A.NE and A.SW are of one diameter: changed about, the same eight circles are cut and only the
/// names are wrong. The table, the sheet and the walls in the STEP file name each hole, and there it
/// is found. A DXF file has no names, so it is the same drawing and there is nothing to find.
#[test]
fn two_holes_of_one_size_changed_about_are_found_where_holes_have_names() {
    let p = uneven();
    let spec = p.revisions[0].spec.clone();
    let out = made(&p, "R1").bytes;
    let other = swapped(&spec, "A.NE", "A.SW");
    let table = holes_csv(&other);
    let why = found(&out, |p| p.put("holes.csv", table)).expect_err("other names");
    assert!(
        why.contains("holes.csv dòng 2: “\"A.NE\",\"A\",-50.25,-30.125,6.6"),
        "{why}"
    );
    let sheet = sheet_of(&p, &spec, other.clone());
    let why = found(&out, |p| p.put("review.svg", sheet)).expect_err("other names");
    assert!(why.contains("lỗ A.NE"), "{why}");
    let step = step_of(&spec.plate, &other, "Tam-lech_R1");
    let why = found(&out, |p| p.put(".step", step)).expect_err("other names");
    assert!(
        why.starts_with("Đọc lại STEP: ")
            && why.contains("mặt lỗ A.NE mang tên \"plate.A.SW\"")
            && why.contains("mặt lỗ A.SW mang tên \"plate.A.NE\""),
        "{why}"
    );
    let bare = found(&out, |p| p.edit(".step", "'plate.A.NE'", "''"));
    assert!(bare.expect_err("no name").contains("mặt lỗ A.NE mang tên"));
    let nameless = found(&out, |p| p.put(".dxf", write(&spec.plate, &other)));
    assert_eq!(nameless, Ok(()));
}

#[test]
fn another_unit_in_any_one_file_is_found() {
    let out = made(&uneven(), "R1").bytes;
    const MM: &str = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))";
    /// What is said, and what was done.
    type Case = (&'static str, fn(&mut Forged));
    let cases: [Case; 7] = [
        ("Đọc lại STEP: ", |p| {
            p.edit(".step", MM, &MM.replace(".MILLI.", ".CENTI."));
        }),
        // Inches by their own definition, as other programs write them.
        ("Đọc lại STEP: ", |p| {
            let of = "#9001=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));\n\
                      #9002=DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);\n\
                      #9003=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#9001);\n";
            p.edit(
                ".step",
                MM,
                "(CONVERSION_BASED_UNIT('INCH',#9003) LENGTH_UNIT() NAMED_UNIT(#9002))",
            );
            p.edit(".step", "DATA;\n", &format!("DATA;\n{of}"));
        }),
        ("$INSUNITS", |p| {
            p.edit(".dxf", "$INSUNITS\r\n 70\r\n4", "$INSUNITS\r\n 70\r\n1");
        }),
        ("holes.csv dòng 2", |p| {
            let table = p.text("holes.csv").replace(",mm\r\n", ",inch\r\n");
            p.put("holes.csv", table);
        }),
        ("“Đơn vị: inch”, cần “Đơn vị: mm”", |p| {
            p.edit("review.svg", "Đơn vị: mm", "Đơn vị: inch");
        }),
        ("Đơn vị “inch”", |p| {
            p.edit("project.json", "\"mm\"", "\"inch\"")
        }),
        ("Manifest ghi unit là \"inch\"", |p| {
            p.manifest["unit"] = "inch".into()
        }),
    ];
    for (told, change) in cases {
        let why = found(&out, change).expect_err(told);
        assert!(why.contains(told), "{told} in {why}");
    }
}

/// 6 mm thick in truth, and 8 mm in one file alone.
#[test]
fn another_thickness_in_one_file_is_found() {
    let p = uneven();
    let out = made(&p, "R1").bytes;
    let mut thick = p.revisions[0].spec.clone();
    thick.plate.thickness = 8.0;

    let step = step_of(&thick.plate, &holes(&thick), "Tam-lech_R1");
    let why = found(&out, |p| p.put(".step", step)).expect_err("a thicker solid");
    assert!(why.contains("z từ 0.0000 đến 8.0000"), "{why}");

    // The project with its own codes good again, and in the manifest too: a plate that holds
    // together by itself, beside the files of another.
    let mut other = p.clone();
    other.revisions.clear();
    (other.draft.parent, other.draft.baseline) = (None, None);
    other.draft.spec = thick.clone();
    other.save_revision("Lần đầu").expect("it is saved");
    let other = Forged::of(&made(&other, "R1").bytes);
    let why = found(&out, |p| {
        p.put("project.json", other.text("project.json"));
        p.manifest["revision"] = other.manifest["revision"].clone();
    });
    let why = why.expect_err("another plate");
    for part in ["Đọc lại STEP: ", "review.svg dòng"] {
        assert!(why.contains(part), "{part} in {why}");
    }
    // The drawing and the table have no thickness, and are as good for either plate.
    assert!(!why.contains("DXF") && !why.contains("holes.csv"), "{why}");

    let sheet = sheet_of(&p, &thick, holes(&thick));
    let why = found(&out, |p| p.put("review.svg", sheet)).expect_err("another sheet");
    assert!(why.contains("review.svg dòng"), "{why}");
    // Only the figure, the drawing left as it was.
    let why = found(&out, |p| {
        p.edit(
            "review.svg",
            "font-size=\"3.2\">6</text>",
            "font-size=\"3.2\">8</text>",
        );
    });
    let why = why.expect_err("another figure");
    assert!(why.contains("“8”, cần “6”"), "{why}");

    let why = found(&out, |p| p.manifest["step"]["bboxMax"][2] = 8.0.into());
    let why = why.expect_err("another box");
    assert!(
        why.contains("Manifest ghi step.bboxMax là [70.25,45.125,8.0]"),
        "{why}"
    );
}

/// The sheet is what a person reads: whatever it says other than the project is found, though it
/// is only drawn.
#[test]
fn a_sheet_that_says_something_else_is_found() {
    let out = made(&uneven(), "R1").bytes;
    let sheet = Forged::of(&out).text("review.svg");
    let line = |start: &str| {
        let one = sheet.lines().find(|l| l.starts_with(start));
        one.unwrap_or_else(|| panic!("no {start}")).to_string()
    };
    let hole = line("<circle class=\"hole\" data-hole=\"B.NE\"");
    let (before, r) = hole.rsplit_once(" r=\"").expect("a radius");
    let r: f64 = r.trim_end_matches("\"/>").parse().expect("a figure");
    let wider = format!("{before} r=\"{:.4}\"/>", r * 2.0);
    let name = sheet
        .lines()
        .find(|l| l.ends_with("class=\"c b\" font-size=\"2.7\">B.NE</text>"));
    let name = name.expect("a name").to_string();
    let y = name.split('"').nth(3).expect("a place").to_string();
    let away = name.replace(&format!("y=\"{y}\""), "y=\"60.00\"");
    let cover =
        format!("{name}\n<rect class=\"plate\" x=\"20\" y=\"40\" width=\"60\" height=\"60\"/>");
    let cases = [
        ("lỗ B.NE sai chỗ hoặc sai cỡ", hole.as_str(), wider.as_str()),
        ("“3,2”, cần “4,2”", ">4,2<", ">3,2<"),
        ("“23,45”, cần “−13,25”", ">−13,25<", ">23,45<"),
        (
            "“B.NW”, cần “B.NE”",
            "class=\"b\" font-size=\"2.9\">B.NE<",
            "class=\"b\" font-size=\"2.9\">B.NW<",
        ),
        (
            "“R2 • Lần đầu”, cần “R1 • Lần đầu”",
            ">R1 • Lần đầu<",
            ">R2 • Lần đầu<",
        ),
        ("tên lỗ B.NE", &name, &away),
        ("tên lỗ B.NE", &name, &name.replace("B.NE", "B.NW")),
        ("review.svg", &name, &cover),
        (
            "“Đã duyệt để sản xuất”, cần “Chưa phải bản duyệt để sản xuất”",
            ">Chưa phải bản duyệt để sản xuất<",
            ">Đã duyệt để sản xuất<",
        ),
        ("review.svg", "• Tải, độ bền", "• Tải trọng, độ bền"),
        // Words over the drawing, words hidden, and a sheet of another size.
        (
            "“THK 10”",
            "</svg>",
            "<text x=\"50\" y=\"50\" class=\"b\" font-size=\"9\">THK 10</text>\n</svg>",
        ),
        ("review.svg dòng", ".m{fill:#4a5a68}", ".m{display:none}"),
        ("review.svg dòng", "width=\"297mm\"", "width=\"594mm\""),
        (
            "review.svg dòng",
            "viewBox=\"0 0 297 210\"",
            "viewBox=\"0 0 594 420\"",
        ),
    ];
    for (told, from, to) in cases {
        let why = found(&out, |p| p.edit("review.svg", from, to)).expect_err(to);
        assert!(why.contains(told), "{to}: {told} in {why}");
        assert!(why.starts_with("review.svg"), "{why}");
    }
}

/// Which of two places as good a name gets hangs on the last bit of a sine, which is not the same
/// on every system: any of the places it could have been put is right, with or without a line.
#[test]
fn a_name_on_another_side_of_its_hole_is_the_same_sheet() {
    let out = made(&uneven(), "R1").bytes;
    let renamed = |far: f64| {
        found(&out, |p| {
            let sheet = p.text("review.svg");
            let mut lines: Vec<&str> = sheet.lines().collect();
            let hole = |l: &&&str| l.starts_with("<circle class=\"hole\" data-hole=\"A.NE\"");
            let hole: Vec<&str> = lines.iter().find(hole).expect("A.NE").split('"').collect();
            let [x, y, r] = [5, 7, 9].map(|k| hole[k].parse::<f64>().expect("a figure"));
            // The first of the names comes after the cross of the last hole.
            let named = |l: &&str| l.ends_with("class=\"c b\" font-size=\"2.7\">A.NE</text>");
            let end = lines.iter().position(named).expect("its name");
            let last = |l: &&str| l.starts_with("<circle class=\"hole\" data-hole=\"B.SE\"");
            let start = lines.iter().position(last).expect("B.SE") + 4;
            // Straight below: the middle of a name is half its size under the top of its place, and
            // the words sit 0.3 of it under that. The box reaches 0.62 of it above the middle.
            let below = y + r + far;
            let new = format!(
                "<text x=\"{x:.2}\" y=\"{:.2}\" class=\"c b\" font-size=\"2.7\">A.NE</text>",
                below + 0.8 * 2.7
            );
            let line = format!(
                "<line class=\"thin\" x1=\"{x:.3}\" y1=\"{:.3}\" x2=\"{x:.3}\" y2=\"{:.3}\"/>",
                y + r,
                below - 0.12 * 2.7
            );
            assert_ne!(lines[end], new);
            let with = [line.as_str(), &new];
            lines.splice(start..=end, with[usize::from(far < 2.0)..].iter().copied());
            p.put("review.svg", lines.join("\n") + "\n");
        })
    };
    assert_eq!(renamed(0.8), Ok(()));
    assert_eq!(renamed(6.0), Ok(()));
    assert!(renamed(2.0).is_err() && renamed(20.0).is_err());
}

/// Nothing covers the manifest, so each thing it says of the plate is worked out again.
#[test]
fn a_manifest_that_says_something_else_is_found() {
    let out = made(&uneven(), "R1").bytes;
    let approved = "Đã duyệt để sản xuất.";
    let cases: [(&str, Value); 20] = [
        ("/format", "plate-studio/other".into()),
        ("/schemaVersion", 2.into()),
        ("/project", "Tấm khác".into()),
        ("/revision/id", "R2".into()),
        ("/revision/name", "Bản cuối".into()),
        ("/revision/contentHash", "0".repeat(64).into()),
        ("/review/result", "approved".into()),
        ("/review/statement", approved.into()),
        ("/review/notChecked", json!([])),
        ("/review/cautions", json!([])),
        ("/review/minEdgeGap/value", 99.0.into()),
        ("/step/schema", "AP203".into()),
        ("/step/solids", 2.into()),
        ("/step/throughHoles", 7.into()),
        ("/step/volumeMm3", 74000.0.into()),
        ("/step/expectedVolumeMm3", 74000.0.into()),
        ("/step/bboxMin", json!([-70.0, -45.125, 0.0])),
        ("/step/largestDeviationMm", 0.5.into()),
        ("/step/lengthToleranceMm", 0.1.into()),
        ("/step/volumeToleranceRelative", 0.1.into()),
    ];
    for (path, other) in cases {
        let why = found(&out, |p| {
            let said = p.manifest.pointer_mut(path).expect(path);
            assert_ne!(*said, other);
            *said = other;
        });
        let why = why.expect_err(path);
        let named = path[1..].replace('/', ".").replace(".value", "");
        assert!(
            why.contains(&format!("Manifest ghi {named} ")),
            "{path}: {why}"
        );
    }
    // What it says of a file: the size alone is wrong here, the checksum is good.
    let mut p = Forged::of(&out);
    p.manifest = serde_json::from_slice(&files(&p.packed())[5].1).expect("JSON");
    p.manifest["files"][2]["bytes"] = 1.into();
    let mut all = p.files.clone();
    all.push(("manifest.json".into(), p.manifest.to_string().into_bytes()));
    let why = verify(&zipped(&all), &Ctx::new())
        .err()
        .expect("another size");
    assert!(why[0].starts_with("holes.csv dài "), "{why:?}");
}

/// An earlier build worked the least gaps out another way, which may differ in the last digit. That
/// is no other plate; a difference anybody could measure is.
#[test]
fn the_last_digit_of_a_gap_is_no_difference() {
    let out = made(&uneven(), "R1").bytes;
    for field in ["minHoleGap", "minEdgeGap"] {
        let off = |by: f64| {
            found(&out, |p| {
                let said = &mut p.manifest["review"][field]["value"];
                *said = (said.as_f64().expect("a gap") + by).into();
            })
        };
        assert_eq!(off(4e-15), Ok(()), "{field}");
        assert!(off(1e-6).is_err(), "{field}");
        let other = found(&out, |p| {
            p.manifest["review"][field]["holes"] = json!(["B.SE"])
        });
        assert!(other.is_err(), "{field}");
    }
}

/// A field this program does not know may be one of a later version. It does not stop the package,
/// and it is told, for nobody looked at what it says.
#[test]
fn an_unknown_word_in_the_manifest_is_told() {
    let mut p = Forged::of(&made(&uneven(), "R1").bytes);
    p.manifest["review"]["approvedBy"] = "Xưởng".into();
    p.manifest["ready"] = true.into();
    let opened = verify(&p.packed(), &Ctx::new()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(opened.unread, ["ready", "review.approvedBy"]);
}

/// The figures of a project beside its revision are covered by no code of their own.
#[test]
fn a_draft_beside_the_revision_is_found() {
    let out = made(&uneven(), "R1").bytes;
    let why = found(&out, |p| {
        let mut project: Value = serde_json::from_str(&p.text("project.json")).expect("JSON");
        project["draft"]["spec"]["plate"]["thickness"] = 8.0.into();
        p.put("project.json", project.to_string());
    });
    let why = why.expect_err("another draft");
    assert!(why.contains("project.json giữ nhiều hơn mốc R1"), "{why}");
}

/// The product in the STEP file is what a CAD program shows as the name of the part.
#[test]
fn a_step_named_for_another_revision_is_found() {
    let out = made(&uneven(), "R1").bytes;
    let why = found(&out, |p| {
        let text = p.text(".step").replace("Tam-lech_R1", "Tam-lech_R9");
        p.put(".step", text);
    });
    let why = why.expect_err("another name");
    assert!(
        why.contains("Tam-lech_R9") && why.contains("Tam-lech_R1"),
        "{why}"
    );
}

/// A STEP file with the plate and something else in it: the solid is right to the last figure, and
/// another program shows a surface more, takes another unit, or reads words nobody here has seen.
#[test]
fn a_step_that_holds_more_than_the_plate_is_found() {
    let out = made(&uneven(), "R1").bytes;
    fn add(p: &mut Forged, more: &str) {
        p.edit(
            ".step",
            "ENDSEC;\nEND-ISO",
            &format!("{more}\nENDSEC;\nEND-ISO"),
        );
    }
    const SHELL: &str = "#901=OPEN_SHELL('',(#307));\n#902=SHELL_BASED_SURFACE_MODEL('',(#901));";
    /// What is said, and what was done.
    type Case = (&'static str, fn(&mut Forged));
    let cases: [Case; 22] = [
        ("OPEN_SHELL", |p| {
            add(p, SHELL);
            p.edit(".step", ",#840),#14)", ",#840,#902),#14)");
        }),
        // The same, written as no one would.
        ("OPEN_SHELL", |p| {
            add(p, &SHELL.replace("SHELL(", "SHELL\n ("));
            p.edit(".step", ",#840),#14)", ",#840,#902),#14)");
        }),
        ("đơn vị dài là mm", |p| {
            p.edit(".step", "((#10,#11,#12))", "((#11,#12))");
        }),
        // Another program moves the plate with the placement listed before the solid, or shows a
        // face of it on its own.
        ("lệch gốc tọa độ", |p| {
            p.edit(".step", "('',#15,#16,#17);\n#19", "('',#901,#16,#17);\n#19");
            add(p, "#901=CARTESIAN_POINT('',(10.0,0.0,0.0));");
        }),
        ("đi cùng khối", |p| {
            p.edit(".step", ",#840),#14)", ",#840,#307),#14)");
        }),
        // Nothing refers to the placement then, nor to a plane that is written beside the plate.
        ("một là #18 AXIS2_PLACEMENT_3D", |p| {
            p.edit(".step", "(#18,#840),#14)", "(#840),#14)");
        }),
        ("một là #901 PLANE", |p| add(p, "#901=PLANE('',#19);")),
        // Each refers to itself, over and over.
        ("đi cùng khối", |p| {
            p.edit(".step", ",#840),#14)", ",#840,#901,#901),#14)");
            add(p, "#901=EDGE_LOOP('',(#901,#901,#901,#901,#901,#901));");
        }),
        // An entity that is not there, and one that is there twice.
        ("#990 được nhắc tới mà không được khai", |p| {
            p.edit(".step", "#71=LINE('',#68,", "#71=LINE('',#990,");
        }),
        ("#20 được khai hai lần", |p| {
            add(p, "#20=PLANE('',#19);");
        }),
        ("LENGTH_UNIT", |p| {
            p.edit(".step", "((#10,", "((#901,#10,");
            add(
                p,
                "#901=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.CENTI.,.METRE.));",
            );
        }),
        ("AP214", |p| {
            p.edit(".step", "'AUTOMOTIVE_DESIGN {", "'CONFIG_CONTROL_DESIGN {");
            p.edit(".step", "\nDATA;", "\nDATA;\n/*AUTOMOTIVE_DESIGN*/");
        }),
        ("chú thích", |p| {
            add(p, "/* Đã duyệt để sản xuất */");
        }),
        ("PRODUCT", |p| add(p, "#901=PRODUCT('B','B','',(#3));")),
        ("APPROVAL_STATUS", |p| {
            add(p, "#901=APPROVAL_STATUS('approved');");
        }),
        ("“APPROVED FOR PRODUCTION”", |p| {
            p.edit(
                ".step",
                "R1','',(#3))",
                "R1','APPROVED FOR PRODUCTION',(#3))",
            );
        }),
        // A second part with data, no head, and more after the end.
        ("một phần dữ liệu", |p| {
            add(p, "ENDSEC;\nDATA;\n#901=PLANE('',#19);");
        }),
        ("một phần đầu", |p| p.edit(".step", "HEADER;\n", "")),
        ("một phần dữ liệu", |p| {
            p.edit(".step", "END-ISO-10303-21;", "END-ISO-10303-21;\nTHK 10;");
        }),
        ("“DRILL M8”", |p| {
            p.edit(".step", "'plate.end'", "'DRILL M8'")
        }),
        ("“Tam-lech_R9”", |p| {
            p.edit(
                ".step",
                "FILE_NAME('Tam-lech_R1'",
                "FILE_NAME('Tam-lech_R9'",
            );
        }),
        ("“Tam-lech_R9”", |p| {
            p.edit(".step", "PRODUCT('Tam-lech_R1',", "PRODUCT('Tam-lech_R9',");
        }),
    ];
    let mut passed = Vec::new();
    for (told, change) in cases {
        match found(&out, change) {
            Ok(()) => passed.push(told),
            Err(why) => assert!(
                why.starts_with("Đọc lại STEP: ") && why.contains(told),
                "{told}: {why}"
            ),
        }
    }
    assert!(passed.is_empty(), "these passed: {passed:?}");
}

/// A package is its own files, each once and by a plain name, listed or not.
#[test]
fn files_a_package_does_not_have_are_found() {
    let out = made(&uneven(), "R1").bytes;
    let rename = |p: &mut Forged, end: &str, name: &str| {
        let k = p.at(end);
        p.files[k].0 = name.into();
        p.manifest["files"][k]["path"] = name.into();
    };
    for name in [
        "ho-so/holes.csv",
        "../holes.csv",
        "/holes.csv",
        "..\\holes.csv",
        "C:holes.csv",
    ] {
        let why = found(&out, |p| rename(p, "holes.csv", name)).expect_err(name);
        assert!(why.contains("không phải tên tệp trơn"), "{name}: {why}");
        let why = found(&out, |p| p.add(name, b"x")).expect_err(name);
        assert!(why.contains("không phải tên tệp trơn"), "{name}: {why}");
    }
    let why = found(&out, |p| p.add("huong-dan.txt", b"THK 10")).expect_err("one more");
    assert!(
        why.contains("huong-dan.txt không thuộc gói Tam-lech_R1"),
        "{why}"
    );
    let why = found(&out, |p| rename(p, ".step", "Tam-lech_R2.step")).expect_err("a name");
    assert!(
        why.contains("Tam-lech_R2.step không thuộc gói Tam-lech_R1"),
        "{why}"
    );
    for end in [".step", "project.json", "holes.csv", "review.svg"] {
        let why = found(&out, |p| {
            let k = p.at(end);
            p.files.remove(k);
            p.manifest["files"]
                .as_array_mut()
                .expect("a list")
                .remove(k);
        });
        let why = why.expect_err(end);
        assert!(why.contains("Thiếu ") && why.contains(end), "{end}: {why}");
    }
    let why = found(&out, |p| {
        let twice = p.manifest["files"][2].clone();
        p.manifest["files"]
            .as_array_mut()
            .expect("a list")
            .push(twice);
        p.files.push(p.files[2].clone());
        // One entry in the archive, two in the list.
        p.files[5].0 = "khac".into();
    });
    assert!(why.is_err());
}

/// Two entries of one name: which of them a program unpacks is its own affair.
#[test]
fn two_entries_of_one_name_are_found() {
    let mut all = files(&made(&uneven(), "R1").bytes);
    let table = String::from_utf8(all[2].1.clone()).expect("text");
    // The writer refuses a second entry of a name, so it is renamed in the finished archive, where
    // it stands before the data and again in the list at the end.
    let forged = table.replace("50.25", "50.75").into_bytes();
    all.insert(0, ("holes.cs2".into(), forged));
    let mut bytes = zipped(&all);
    let name = |k: &usize| bytes[*k..].starts_with(b"holes.cs2");
    let at: Vec<usize> = (0..bytes.len()).filter(name).collect();
    assert_eq!(at.len(), 2);
    for k in at {
        bytes[k + 8] = b'v';
    }
    let why = verify(&bytes, &Ctx::new()).err();
    let why = why.expect("two of a name");
    assert_eq!(why, ["Gói có hai mục trùng tên holes.csv."]);
}

/// The solid is right and the file is not what the kernel writes: that is told, for it may have been
/// another kernel. Here it is the flat copy of an edge, which nothing here reads.
#[test]
fn a_step_that_is_not_to_the_letter_is_told() {
    let out = made(&uneven(), "R1").bytes;
    let told = |bytes: &[u8]| {
        let opened = verify(bytes, &Ctx::new()).unwrap_or_else(|e| panic!("{e:?}"));
        opened.other_step
    };
    assert!(!told(&out));
    let mut p = Forged::of(&out);
    p.edit(".step", "('',(-70.25,45.125));", "('',(-71.25,45.125));");
    assert!(told(&p.packed()));
}

/// Packages sent long ago, made by other builds, with a drawing and without one.
#[test]
fn every_package_kept_in_the_repository_still_passes() {
    for path in [
        "fixtures/goi-mau/Doi-cum-ga-01_R2.zip",
        "../cad3d-mcp/fixtures/r1-r2/goi-R2.zip",
        "../cad3d-mcp/fixtures/hs-06/goi-R1.zip",
        "../cad3d-mcp/fixtures/hs-06/goi-R2.zip",
    ] {
        let bytes = std::fs::read(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).expect(path);
        let opened = verify(&bytes, &Ctx::new()).unwrap_or_else(|e| panic!("{path}: {e:?}"));
        assert!(opened.unread.is_empty(), "{path}: {:?}", opened.unread);
        assert!(!opened.other_step, "{path}");
        // And packed anew by the helper above, without a change.
        assert_eq!(found(&bytes, |_| {}), Ok(()), "{path}");
    }
}

/// The first builds did not list it among the changes that the rules ceased to be the sample ones.
/// Their sheets are as good as they were.
#[test]
fn a_sheet_of_the_first_builds_still_passes() {
    let mut p = uneven();
    p.draft.spec.rules.sample = false;
    p.draft.spec.plate.thickness = 7.0;
    p.save_revision("Quy tắc của xưởng").expect("it is saved");
    let out = made(&p, "R2").bytes;
    let was = |p: &mut Forged| {
        let sheet = p.text("review.svg");
        let k = sheet
            .lines()
            .position(|l| l.contains("Ngưỡng minh họa: có → không"));
        let k = k.expect("it is told now");
        // What follows moves a line up, 3.8 mm.
        let mut lines: Vec<String> = sheet.lines().map(String::from).collect();
        lines.remove(k);
        lines[k] = lines[k].replace("186.20", "182.40");
        p.put("review.svg", lines.join("\n") + "\n");
    };
    assert_eq!(found(&out, was), Ok(()));
    let why = found(&out, |p| {
        was(p);
        p.edit(
            "review.svg",
            "Chiều dày phôi: 6 mm → 7 mm",
            "Chiều dày phôi: 6 mm → 8 mm",
        );
    });
    assert!(why.is_err());
}
