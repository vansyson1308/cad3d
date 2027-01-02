//! What is found of a digit's package that somebody changed, working every checksum out again.

use lightdock::spec::sha256_hex;
use morph_one::build::digit;
use morph_one::package::{Saved, package, verify};
use morph_one::spec::{DigitSpec, content_hash};
use morph_one::stand::Stand;
use morph_one::step::assembly;
use morph_one::trace;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

#[path = "../../lightdock/tests/forge/mod.rs"]
mod forge;

use forge::{Forged, in_step, twice};

const NOW: &str = "2026-12-24T01:00:00Z";
const TRACE: &[u8] = include_bytes!("contracts/segment-trace-v1/fixture-0-9-0.json");
const STEM: &str = "Chu-so_R1_mask63-6_45deg";

/// The second sample of the trace: a 1 after a 0, its bars 45° on their way.
fn stand() -> Stand {
    let t = trace::read(TRACE).expect("a trace");
    let of = Stand::of(&trace::id(TRACE), &sha256_hex(TRACE), &t, 2, 45.0);
    of.expect("a sample")
}

fn genuine() -> Vec<u8> {
    let d = DigitSpec::start();
    let saved = Saved {
        project: "Chữ số".into(),
        revision: "R1".into(),
        name: "Bản đầu".into(),
        note: String::new(),
        created_at: "2026-12-24T00:00:00Z".into(),
        content_hash: content_hash(&d),
        spec: d,
    };
    let made = package(&Ctx::new(), &saved, &stand(), NOW);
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
    let kept = include_bytes!("../../cad3d-mcp/fixtures/morph-one/goi-R1_mask127-63_60deg.zip");
    assert_eq!(said(kept), Ok(()));
    // And packed anew, without a change.
    assert_eq!(said(&Forged::of(kept).packed()), Ok(()));
    let trace = include_bytes!("../../cad3d-mcp/fixtures/morph-one/segment-tu-nhap.json");
    let opened = verify(kept, &Ctx::new()).expect("it opens");
    assert_eq!(opened.manifest.stand.taken_from(trace), Ok(()));
}

#[test]
fn whatever_is_changed_in_a_step_file_is_found_and_the_file_named() {
    let p = Forged::of(&genuine());
    assert_eq!(said(&p.packed()), Ok(()));
    let mut missed = Vec::new();
    for end in ["_bar.step", "_tray.step", "_assembly.step"] {
        for (what, change) in in_step(end) {
            let mut p = p.clone();
            change(&mut p);
            match said(&p.packed()) {
                Err(why) if why.contains(&format!("{STEM}{end}")) => {}
                other => missed.push(format!("{what}: {other:?}")),
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// The two sides of a bar are told apart by their names alone, and which bar is which by its own.
#[test]
fn a_side_or_a_bar_under_the_name_of_another_is_found() {
    let p = Forged::of(&genuine());
    let text = p.clone().text("_bar.step");
    let faces: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split_once("=ADVANCED_FACE('")?.1.split_once('\''))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(faces.len(), 8);
    let mut p1 = p.clone();
    let turned = text
        .replace(&format!("'{}'", faces[0]), "'@'")
        .replace(&format!("'{}'", faces[1]), &format!("'{}'", faces[0]))
        .replace("'@'", &format!("'{}'", faces[1]));
    assert_ne!(turned, text);
    p1.put("_bar.step", turned);
    let mut p2 = p.clone();
    let text = p2.text("_assembly.step");
    let called = |id: &str| format!("'{id} (45 deg, light side out)'");
    let turned = text
        .replace(&called("a"), "'@'")
        .replace(&called("d"), &called("a"))
        .replace("'@'", &called("d"));
    assert_ne!(turned, text);
    p2.put("_assembly.step", turned);
    // The same digit under another name, and the bars as they stand 0.001° further on.
    let (d, ctx) = (DigitSpec::start(), Ctx::new());
    let made = digit(&ctx, &d).expect("made");
    let as_written = |s: &Stand, name: &str| {
        let mut p = p.clone();
        let text = assembly(&ctx, &d, &made, s, name).expect("written");
        p.put("_assembly.step", text);
        p
    };
    let further = Stand {
        turn_degrees: 45.001,
        ..stand()
    };
    assert_eq!(said(&as_written(&stand(), STEM).packed()), Ok(()));
    let cases = [
        ("_bar.step", p1),
        ("_assembly.step", p2),
        ("_assembly.step", as_written(&stand(), "Chu-so_R2")),
        ("_assembly.step", as_written(&further, STEM)),
    ];
    for (k, (end, p)) in cases.into_iter().enumerate() {
        let why = said(&p.packed()).expect_err("changed");
        assert!(why.contains(&format!("{STEM}{end}")), "{k}: {why}");
    }
}

#[test]
fn what_is_in_a_package_twice_or_under_another_name_is_found() {
    let p = Forged::of(&genuine());
    for name in ["review.json", "manifest.json", &format!("{STEM}_bar.step")] {
        let why = said(&twice(&p, name)).expect_err(name);
        assert!(why.contains(name), "{why}");
    }
    for (from, to) in [("_R1_", "_R2_"), ("45deg", "46deg"), ("Chu-so", "So")] {
        let mut p = p.clone();
        for f in &mut p.files {
            f.0 = f.0.replace(from, to);
        }
        let why = said(&p.packed()).expect_err(to);
        let bar = format!("{STEM}_bar.step");
        assert!(why.contains(&bar.replace(from, to)), "{why}");
    }
}

/// A package does not hold the trace its stand was taken from. What can be known without it is held
/// to the rest, and with it every word is.
#[test]
fn a_sample_that_the_stand_is_not_of_is_found() {
    let p = Forged::of(&genuine());
    let with = |name: &str, to: Value| {
        let mut p = p.clone();
        p.manifest["stand"]["of"][name] = to;
        let opened = verify(&p.packed(), &Ctx::new());
        opened
            .map(|o| o.manifest.stand)
            .map_err(|why| why.join(" "))
    };
    let whole = with("sample", json!(2)).expect("as it was");
    assert_eq!(whole, stand());
    assert_eq!(whole.taken_from(TRACE), Ok(()));
    // Of itself: no such trace, no such sample, none before the first, and no eleventh digit.
    let other = "0a".repeat(32);
    let known = [
        ("trace", json!("s-0a0a0a0a0a0a0a0a")),
        ("sha256", json!(other)),
        ("sample", json!(0)),
        ("sample", json!(1)),
        ("sample", json!(trace::MAX_SAMPLES + 1)),
        ("digit", json!(10)),
        ("source", json!("measured")),
    ];
    for (name, to) in known {
        let why = with(name, to.clone()).expect_err(name);
        assert!(why.contains("manifest.json"), "{name} {to}: {why}");
    }
    // Only by the trace.
    let untold = [
        ("sample", json!(3)),
        ("digit", json!(7)),
        ("source", json!("labwired-wasm")),
    ];
    for (name, to) in untold {
        let stand = with(name, to).expect("nothing in the package tells");
        let why = stand.taken_from(TRACE).expect_err(name);
        assert!(
            why.contains("số 1") || why.contains("số 2"),
            "{name}: {why}"
        );
    }
    // A trace, its name and its checksum changed together are of another file.
    let mut p = p.clone();
    p.manifest["stand"]["of"]["trace"] = json!("s-0a0a0a0a0a0a0a0a");
    p.manifest["stand"]["of"]["sha256"] = json!(other);
    let o = verify(&p.packed(), &Ctx::new()).expect("nothing in the package tells");
    let why = o.manifest.stand.taken_from(TRACE).expect_err("another");
    assert!(why.contains(&other), "{why}");
    assert!(Stand::rest(6).taken_from(TRACE).is_err());
    assert!(stand().taken_from(b"{}").is_err());
}
