//! The contract `light-trace/v1`, on its own golden files.

use lightdock::trace::{Source, compare, id, read};
use serde::Deserialize;
use serde_json::Value;

const HYSTERESIS: &str = include_str!("contracts/light-trace-v1/golden-40-60.json");
const SINGLE: &str = include_str!("contracts/light-trace-v1/golden-50-50.json");
const HOLD: &str = include_str!("contracts/light-trace-v1/golden-hold.json");
const REJECTED: &str = include_str!("contracts/light-trace-v1/rejected.json");
const SCHEMA: &str = include_str!("contracts/light-trace-v1/schema.json");

fn good(text: &str) -> lightdock::trace::Trace {
    read(text.as_bytes()).expect("a golden file")
}

#[test]
fn the_golden_files_read_as_they_are_written() {
    let (a, b, c) = (good(HYSTERESIS), good(SINGLE), good(HOLD));
    assert_eq!((a.changes(), b.changes()), (2, 10));
    assert_eq!(c.samples, [80, 51, 20, 51, 80]);
    assert_eq!(c.outputs, [0, 0, 1, 1, 0]);
    for t in [&a, &b, &c] {
        assert_eq!(t.source, Source::Fixture);
        assert_eq!(t.source.label(), "Dữ liệu thử");
        assert!(t.unlike_thresholds().is_empty());
    }
    assert_ne!(a.elf_sha256, b.elf_sha256);
    assert_ne!(id(HYSTERESIS.as_bytes()), id(SINGLE.as_bytes()));
}

#[test]
fn samples_are_counted_from_one() {
    let t = good(HYSTERESIS);
    let seen = |n| t.frame(n).map(|f| (f.input, f.output, f.changed));
    assert_eq!(seen(0), None);
    assert_eq!(seen(1), Some((80, 0, false)));
    assert_eq!(seen(6), Some((20, 1, true)));
    assert_eq!(seen(7), Some((51, 1, false)));
    assert_eq!(seen(11), Some((80, 0, true)));
    assert_eq!(seen(12), None);
}

#[test]
fn what_is_played_back_is_what_the_file_holds_and_not_what_the_thresholds_say() {
    let mut v: Value = serde_json::from_str(HYSTERESIS).expect("JSON");
    v["outputs"][5] = 0.into();
    let t = read(v.to_string().as_bytes()).expect("a trace of faulty firmware is a trace");
    assert_eq!(t.frame(6).map(|f| f.on), Some(false));
    assert_eq!(t.unlike_thresholds(), [6]);
}

#[test]
fn only_traces_of_the_same_readings_are_compared() {
    let (a, b, c) = (good(HYSTERESIS), good(SINGLE), good(HOLD));
    let both = compare(&a, &b).expect("the same readings");
    assert_eq!(both.changes, [2, 10]);
    // By hand: 0,0,0,0,0,1,1,1,1,1,0 against 0,1,0,1,0,1,0,1,0,1,0.
    assert_eq!(both.differ, [2, 4, 7, 9]);
    assert_eq!(
        compare(&a, &c).expect_err("other readings").code,
        "differentSamples"
    );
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
    assert!(all.len() > 20);
    for b in all {
        let e = read(b.file.as_bytes()).expect_err(&b.name);
        assert_eq!(e.code, b.code, "{}: {e}", b.name);
    }
}

#[test]
fn nothing_is_put_right_on_the_way_in() {
    let code = |text: &[u8]| read(text).expect_err("rejected").code;
    // Whole numbers written with a fraction, a field given twice, and what is no JSON at all.
    let fraction = HYSTERESIS.replace("[80,49", "[80.0,49");
    assert_eq!(code(fraction.as_bytes()), "traceValue");
    let twice = HYSTERESIS.replace("\"initial\":0", "\"initial\":0,\"initial\":0");
    assert_eq!(code(twice.as_bytes()), "traceValue");
    // A source is a word, whatever else could be read as one.
    let map = HYSTERESIS.replace("\"source\":\"fixture\"", "\"source\":{\"fixture\":null}");
    assert_ne!(map, HYSTERESIS);
    assert_eq!(code(map.as_bytes()), "traceValue");
    assert_eq!(code(b"{"), "traceMalformed");
    assert_eq!(code(&[0xff, 0xfe]), "traceMalformed");
    assert_eq!(code(b"[]"), "traceSchema");
    // One byte too many, all of it blanks a reader could have skipped.
    let room = 64 * 1024 - HYSTERESIS.len();
    let full = format!("{HYSTERESIS}{}", " ".repeat(room));
    assert!(read(full.as_bytes()).is_ok());
    assert_eq!(code(format!("{full} ").as_bytes()), "traceTooLarge");
}

#[test]
fn the_schema_says_what_the_reader_does() {
    let s: Value = serde_json::from_str(SCHEMA).expect("JSON");
    let t: Value = serde_json::from_str(HYSTERESIS).expect("JSON");
    assert_eq!(s["additionalProperties"], false);
    let named = |v: &Value| -> Vec<String> {
        let mut all: Vec<String> = v.as_object().expect("an object").keys().cloned().collect();
        all.sort();
        all
    };
    let mut required: Vec<&str> = s["required"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    required.sort_unstable();
    assert_eq!(named(&s["properties"]), named(&t));
    assert_eq!(required, named(&t));
    use lightdock::trace::{BOARD, INPUT, MAX_SAMPLES, SCALE, SIGNAL, TIMEBASE, VERSION};
    let p = &s["properties"];
    assert_eq!(p["version"]["const"], VERSION);
    assert_eq!(p["board"]["const"], BOARD);
    assert_eq!(p["signal"]["const"], SIGNAL);
    assert_eq!(p["input"]["const"], INPUT);
    assert_eq!(p["timebase"]["const"], TIMEBASE);
    for name in ["samples", "outputs"] {
        assert_eq!(p[name]["maxItems"], MAX_SAMPLES);
        assert_eq!(p[name]["minItems"], 1);
    }
    for at in [&p["onBelow"], &p["offAtOrAbove"], &p["samples"]["items"]] {
        assert_eq!(
            (&at["minimum"], &at["maximum"]),
            (&SCALE.0.into(), &SCALE.1.into())
        );
    }
}
