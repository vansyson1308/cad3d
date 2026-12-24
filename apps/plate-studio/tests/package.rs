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

    for (name, code, value) in [
        ("$ACADVER", 1, "AC1009"),
        ("$INSUNITS", 70, "4"),
        ("$MEASUREMENT", 70, "1"),
    ] {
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
