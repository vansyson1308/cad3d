//! The contract `segment-trace/v1`, on its own test files.

use morph_one::trace::{Source, Trace, id, names, read, segments, usual};
use serde::Deserialize;
use serde_json::Value;

const UP: &str = include_str!("contracts/segment-trace-v1/fixture-0-9-0.json");
const DOWN: &str = include_str!("contracts/segment-trace-v1/fixture-0-9-0-reversed.json");
const EIGHTS: &str = include_str!("contracts/segment-trace-v1/fixture-two-eights.json");
const ODD: &str = include_str!("contracts/segment-trace-v1/fixture-odd-mask.json");
const REJECTED: &str = include_str!("contracts/segment-trace-v1/rejected.json");
const SCHEMA: &str = include_str!("contracts/segment-trace-v1/schema.json");

fn good(text: &str) -> Trace {
    read(text.as_bytes()).expect("a test file")
}

#[test]
fn the_test_files_read_as_they_are_written() {
    let (up, down) = (good(UP), good(DOWN));
    // The vector the contract gives.
    assert_eq!(up.digits, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0]);
    assert_eq!(up.masks, [63, 6, 91, 79, 102, 109, 125, 7, 127, 111, 63]);
    let back: Vec<u8> = up.masks.iter().rev().copied().collect();
    assert_eq!(down.masks, back);
    for t in [&up, &down, &good(EIGHTS)] {
        assert_eq!(t.source, Source::Fixture);
        assert_eq!(t.source.label(), "Dữ liệu thử");
        assert!(t.unlike_digits().is_empty());
    }
    let codes = [UP, DOWN, EIGHTS, ODD].map(|t| id(t.as_bytes()));
    assert!(codes.iter().all(|c| c.len() == 18 && c.starts_with("s-")));
    assert_ne!(codes[0], codes[1]);
}

#[test]
fn bit_0_is_a_and_bit_6_is_g() {
    let only = |k: usize| std::array::from_fn(|i| i == k);
    for k in 0..7 {
        assert_eq!(segments(1 << k), only(k));
    }
    assert_eq!(segments(6), [false, true, true, false, false, false, false]);
    assert_eq!(names(0), "");
    assert_eq!(names(91), "abdeg");
    assert_eq!(names(127), "abcdefg");
}

#[test]
fn samples_are_counted_from_one_and_the_first_has_nothing_before_it() {
    let t = good(UP);
    assert_eq!(t.frame(0), None);
    assert_eq!(t.frame(12), None);
    let first = t.frame(1).expect("a sample");
    assert_eq!((first.digit, first.mask, first.before), (0, 63, None));
    assert_eq!(first.changed, "");
    let second = t.frame(2).expect("a sample");
    assert_eq!((second.digit, second.mask, second.before), (1, 6, Some(63)));
    assert_eq!(second.changed, "adef");
    assert_eq!(t.frames().len(), 11);
}

#[test]
fn two_eights_in_a_row_turn_nothing() {
    let t = good(EIGHTS);
    let seen = |n| t.frame(n).map(|f| (f.mask, f.changed));
    assert_eq!(seen(2), Some((127, "adefg".into())));
    assert_eq!(seen(3), Some((127, String::new())));
    assert_eq!(seen(4), Some((6, "adefg".into())));
}

#[test]
fn what_is_shown_is_the_mask_of_the_file_whatever_its_digit() {
    let t = good(ODD);
    let f = t.frame(2).expect("a sample");
    // Digit 7 usually is abc. The file has f on too.
    assert_eq!((f.digit, f.mask, f.as_usual), (7, 39, false));
    assert_eq!(names(f.mask), "abcf");
    assert_eq!(t.unlike_digits(), [2]);
    assert_eq!(usual(7), Some(7));
    assert_eq!(usual(10), None);
}

#[derive(Deserialize)]
struct Bad {
    name: String,
    code: String,
    file: String,
}

#[test]
fn every_file_that_must_be_rejected_is_and_for_its_own_reason() {
    let all: Vec<Bad> = serde_json::from_str(REJECTED).expect("a list");
    assert!(all.len() > 40);
    for b in all {
        assert_ne!(
            b.file.trim_end(),
            UP.trim_end(),
            "{} is a good file",
            b.name
        );
        let e = read(b.file.as_bytes()).expect_err(&b.name);
        assert_eq!(e.code, b.code, "{}: {e}", b.name);
    }
}

#[test]
fn a_file_one_byte_too_long_is_refused_and_one_as_long_as_may_be_is_not() {
    let code = |text: &[u8]| read(text).expect_err("rejected").code;
    let full = format!("{UP}{}", " ".repeat(64 * 1024 - UP.len()));
    assert!(read(full.as_bytes()).is_ok());
    assert_eq!(code(format!("{full} ").as_bytes()), "traceTooLarge");
    assert_eq!(code(&[0xff, 0xfe]), "traceMalformed");
    // As long as a trace may be, and one sample.
    let mut v: Value = serde_json::from_str(UP).expect("JSON");
    (v["digits"], v["masks"]) = (vec![8; 24].into(), vec![127; 24].into());
    assert!(read(v.to_string().as_bytes()).is_ok());
    (v["digits"], v["masks"]) = (vec![0].into(), vec![0].into());
    assert!(read(v.to_string().as_bytes()).is_ok());
}

#[test]
fn the_schema_says_what_the_reader_does() {
    use morph_one::trace::{
        BOARD, MASK, MAX_SAMPLES, ORDER, PINS, SCHEMA as NAME, TIMEBASE, VERSION,
    };
    let s: Value = serde_json::from_str(SCHEMA).expect("JSON");
    let t: Value = serde_json::from_str(UP).expect("JSON");
    assert_eq!(s["additionalProperties"], false);
    let mut named: Vec<&str> = t
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut known: Vec<&str> = s["properties"]
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut required: Vec<&str> = s["required"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for all in [&mut named, &mut known, &mut required] {
        all.sort_unstable();
    }
    assert_eq!(known, named);
    assert_eq!(required, named);
    let p = &s["properties"];
    assert_eq!(p["schema"]["const"], NAME);
    assert_eq!(p["version"]["const"], VERSION);
    assert_eq!(p["board"]["const"], BOARD);
    assert_eq!(p["timebase"]["const"], TIMEBASE);
    assert_eq!(p["order"]["const"], ORDER);
    assert_eq!(p["pins"]["const"], serde_json::json!(PINS));
    assert_eq!(p["activeHigh"]["const"], true);
    for (name, most) in [("digits", 9), ("masks", MASK)] {
        assert_eq!(
            (&p[name]["minItems"], &p[name]["maxItems"]),
            (&1.into(), &MAX_SAMPLES.into())
        );
        let items = &p[name]["items"];
        assert_eq!(
            (&items["minimum"], &items["maximum"]),
            (&0.into(), &most.into())
        );
    }
}
