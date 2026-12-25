//! What is found of a dock's package that somebody changed, working every checksum out again.

use std::sync::Arc;

use lightdock::build::{BASE, Dock, Element, LED, LID, dock};
use lightdock::package::{Saved, package, verify};
use lightdock::spec::{DockSpec, content_hash};
use lightdock::step::{assembly, part};
use springrep::ctx::Ctx;

mod forge;

use forge::{Forged, in_step, twice};

const NOW: &str = "2026-12-24T01:00:00Z";

fn genuine(d: &DockSpec) -> Vec<u8> {
    let saved = Saved {
        project: "Đèn báo".into(),
        revision: "R1".into(),
        name: "Bản đầu".into(),
        note: String::new(),
        created_at: "2026-12-24T00:00:00Z".into(),
        content_hash: content_hash(d),
        spec: d.clone(),
    };
    let made = package(&Ctx::new(), &saved, NOW);
    made.expect("packed").bytes
}

/// What is said of the package once it was changed, or that it passed.
fn said(bytes: &[u8]) -> Result<(), String> {
    let opened = verify(bytes, &Ctx::new());
    opened.map(|_| ()).map_err(|why| why.join(" "))
}

/// It was made by an earlier build.
#[test]
fn the_package_kept_in_the_repository_still_passes() {
    let kept = include_bytes!("../../cad3d-mcp/fixtures/lightdock/goi-R2.zip");
    assert_eq!(said(kept), Ok(()));
    // And packed anew, without a change.
    assert_eq!(said(&Forged::of(kept).packed()), Ok(()));
}

#[test]
fn whatever_is_changed_in_a_step_file_is_found_and_the_file_named() {
    let p = Forged::of(&genuine(&DockSpec::start()));
    assert_eq!(said(&p.packed()), Ok(()));
    let mut missed = Vec::new();
    for end in ["_base.step", "_lid.step", "_assembly.step"] {
        for (what, change) in in_step(end) {
            let mut p = p.clone();
            change(&mut p);
            match said(&p.packed()) {
                Err(why) if why.contains(&format!("Den-bao_R1{end}")) => {}
                other => missed.push(format!("{what}: {other:?}")),
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// The base with its opening elsewhere in the same wall, and the lid with its two holes changed
/// about, are as large and as heavy as they were.
#[test]
fn a_part_of_the_same_size_and_volume_that_is_another_is_found() {
    let ctx = Ctx::new();
    let d = DockSpec::start();
    let made = dock(&ctx, &d).expect("made");
    let mut other = d.clone();
    other.opening.y += 2.0;
    let base = dock(&ctx, &other).expect("made").get(BASE).clone();
    let (now, was) = (&base.measures, &made.get(BASE).measures);
    assert_eq!((now.bbox_min, now.bbox_max), (was.bbox_min, was.bbox_max));
    assert!((now.volume_mm3 - was.volume_mm3).abs() < 1e-6);
    let mut other = d.clone();
    (other.led.x, other.sensor.x) = (d.sensor.x, d.led.x);
    (other.led.y, other.sensor.y) = (d.sensor.y, d.led.y);
    let lid = dock(&ctx, &other).expect("made").get(LID).clone();

    let p = Forged::of(&genuine(&d));
    for (id, element) in [(BASE, base), (LID, lid)] {
        let alone = part(&ctx, &element).expect("written");
        let with = |e: &Element| {
            if e.id == id {
                element.clone()
            } else {
                e.clone()
            }
        };
        let elements = made.elements.iter().map(with).collect();
        let whole = assembly(&ctx, &d, &Dock { elements }, "Den-bao_R1").expect("written");
        for (end, text) in [
            (format!("_{id}.step"), alone),
            ("_assembly.step".into(), whole),
        ] {
            let mut p = p.clone();
            p.put(&end, text);
            let why = said(&p.packed()).expect_err(&end);
            assert!(why.contains(&format!("Den-bao_R1{end}")), "{end}: {why}");
        }
    }
}

/// What a part is called, whether it is only a room for one that is bought, its colour and its place
/// are in the file of the whole alone.
#[test]
fn a_part_that_is_called_painted_or_put_otherwise_in_the_whole_is_found() {
    let ctx = Ctx::new();
    let d = DockSpec::start();
    let made = dock(&ctx, &d).expect("made");
    let p = Forged::of(&genuine(&d));
    let text = |change: &dyn Fn(&mut Element)| {
        let mut elements = made.elements.clone();
        elements.iter_mut().for_each(change);
        assembly(&ctx, &d, &Dock { elements }, "Den-bao_R1").expect("written")
    };
    let whole = text(&|_| {});
    let note = " (illustrative envelope, not measured)";
    // The LED and the base each in the colour of the other.
    let paint = |id: &str| {
        let c = lightdock::picture::paint(id, false).map(|c| f64::from(c) / 255.0);
        let is = |l: &&str| {
            let all = l.split_once("COLOUR_RGB('',").map(|l| l.1);
            let all = all.and_then(|l| l.split_once(')')).map(|l| l.0.split(','));
            all.is_some_and(|v| v.zip(c).all(|(v, c)| v.parse() == Ok(c)))
        };
        let line = whole.lines().find(is).expect("a colour");
        line.split_once('=').expect("an entity").1.to_string()
    };
    let (one, two) = (paint(BASE), paint(LED));
    let cases = [
        ("measured", whole.replace(note, "")),
        ("instance", whole.replacen(",'lid','',", ",'base','',", 1)),
        ("whole", whole.replace("'Den-bao_R1'", "'Den-bao_R2'")),
        (
            "colour",
            whole
                .replace(&one, "@")
                .replace(&two, &one)
                .replace('@', &two),
        ),
        (
            "place",
            text(&|e| {
                if e.id == LED {
                    e.at.z += 1.0;
                }
            }),
        ),
        // Two of one kind changed about: each stands where another of its size should.
        (
            "solids",
            text(&|e| {
                if e.id == LED {
                    let mut b = (*e.part).clone();
                    b.transform(&springrep::math::Transform::translation(
                        springrep::math::Vec3::new(0.0, 0.0, 0.5),
                    ));
                    e.part = Arc::new(b);
                    e.at.z -= 0.5;
                }
            }),
        ),
    ];
    for (what, text) in cases {
        assert_ne!(text, whole, "{what}");
        let mut p = p.clone();
        p.put("_assembly.step", text);
        let why = said(&p.packed()).expect_err(what);
        assert!(why.contains("Den-bao_R1_assembly.step"), "{what}: {why}");
    }
}

#[test]
fn what_is_in_a_package_twice_or_under_another_name_is_found() {
    let p = Forged::of(&genuine(&DockSpec::start()));
    for name in ["review.json", "Den-bao_R1_lid.step", "manifest.json"] {
        let why = said(&twice(&p, name)).expect_err(name);
        assert!(why.contains(name), "{why}");
    }
    // The files of R1 handed over as those of R2, all of them or one.
    let renamed = |ends: &[&str]| {
        let mut p = p.clone();
        for f in &mut p.files {
            if ends.iter().any(|e| f.0.ends_with(e)) {
                f.0 = f.0.replace("_R1_", "_R2_");
            }
        }
        said(&p.packed())
    };
    for ends in [&[".step"][..], &["_lid.step"], &["_assembly.step"]] {
        let why = renamed(ends).expect_err("another name");
        assert!(
            why.contains(&format!(
                "Den-bao_R2{}",
                if ends[0] == ".step" {
                    "_base.step"
                } else {
                    ends[0]
                }
            )),
            "{why}"
        );
    }
    let mut folder = p.clone();
    folder.files[0].0 = format!("cu/{}", folder.files[0].0);
    let why = said(&folder.packed()).expect_err("a folder");
    assert!(why.contains("cu/Den-bao_R1_base.step"), "{why}");
}
