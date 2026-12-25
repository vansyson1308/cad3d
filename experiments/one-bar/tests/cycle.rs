//! `morph-cycle-lab/v1`: what is wanted is never taken for what is seen.

use lightdock::spec::sha256_hex;
use morph_one::trace;
use one_bar::cycle::{
    Cycle, Direction, Kind, Observed, SCHEMA, Source, Tally, read, tally, wanted,
};
use serde_json::{Value, json};

/// The trace the Lab made for 8, 0, 8, 6, 1, 9. Read where it is, not copied.
const TRACE: &[u8] =
    include_bytes!("../../../apps/cad3d-mcp/fixtures/morph-one/segment-tu-nhap.json");
const CYCLE: &str = include_str!("../fixtures/morph-cycle-lab/8-0-8-6-1-9.json");

fn made(direction: Direction, steps: usize) -> Cycle {
    let t = trace::read(TRACE).expect("a trace");
    Cycle {
        schema: SCHEMA.into(),
        production: false,
        note: "test".into(),
        sessions: vec![wanted(&t, &sha256_hex(TRACE), direction, steps)],
    }
}

fn again(c: &Cycle) -> Result<Cycle, &'static str> {
    read(&serde_json::to_vec(c).expect("JSON")).map_err(|r| r.code)
}

#[test]
fn the_fixture_asks_for_what_the_trace_does_and_nothing_in_it_is_seen() {
    let c = read(CYCLE.as_bytes()).expect("a cycle");
    let s = &c.sessions[0];
    assert_eq!(s.digits, [8, 0, 8, 6, 1, 9]);
    assert_eq!(s.masks, [127, 63, 127, 125, 6, 111]);
    let from = s.trace.as_ref().expect("a trace");
    assert_eq!(from.sha256, sha256_hex(TRACE));
    assert_eq!(s.states, made(s.direction, s.steps).sessions[0].states);
    assert!(s.states.iter().all(|t| t.observed.is_none()));
    // Bar g: on, off, on, on, off, on. Four half turns asked for, none looked at.
    let g = tally(s, 6);
    assert_eq!(
        g,
        Tally {
            wanted: 4,
            not_observed: 4,
            ..Tally::default()
        }
    );
    // Bar a: on, on, on, on, off, on.
    assert_eq!(tally(s, 0).wanted, 2);
}

#[test]
fn both_directions_end_on_the_side_the_mask_asks_for() {
    for direction in [Direction::ThereAndBack, Direction::Onward] {
        let c = made(direction, 7);
        assert_eq!(again(&c), Ok(c.clone()));
        for states in c.sessions[0].states.chunks(8) {
            let last = &states[7];
            let mask = c.sessions[0].masks[last.sample - 1];
            for (k, a) in last.wanted_degrees.iter().enumerate() {
                assert_eq!(a.rem_euclid(360.0) == 0.0, mask >> k & 1 == 1, "{last:?}");
            }
        }
    }
    let onward = made(Direction::Onward, 2);
    let g: Vec<f64> = onward.sessions[0]
        .states
        .iter()
        .map(|s| s.wanted_degrees[6])
        .collect();
    assert_eq!(g[..6], [0.0, 90.0, 180.0, 180.0, 270.0, 360.0]);
}

/// An observation made up for this test, which no file holds.
fn seen(degrees: f64, spread: f64) -> Observed {
    let mut all = [None; 7];
    all[6] = Some(degrees);
    Observed {
        degrees: all,
        spread_degrees: spread,
        source: Source {
            kind: Kind::AngleSensor,
            with: "made up for a test".into(),
            part: "no part".into(),
            at: "never".into(),
        },
    }
}

#[test]
fn a_turn_counts_as_made_only_where_a_source_saw_it() {
    let mut c = made(Direction::ThereAndBack, 4);
    let ends = [4, 9, 19, 24];
    for (k, end) in ends.into_iter().enumerate() {
        let to = c.sessions[0].states[end].wanted_degrees[6];
        c.sessions[0].states[end].observed = match k {
            0 => Some(seen(to + 0.3, 0.5)),
            1 => Some(seen(to + 40.0, 0.5)),
            2 => Some(seen(to, 5.0)),
            _ => None,
        };
    }
    let c = again(&c).expect("a cycle");
    let due = Tally {
        wanted: 4,
        seen_there: 1,
        seen_elsewhere: 1,
        cannot_tell: 1,
        not_observed: 1,
    };
    assert_eq!(tally(&c.sessions[0], 6), due);
    // What was seen of g says nothing of the others.
    let a = tally(&c.sessions[0], 0);
    assert_eq!((a.wanted, a.not_observed), (2, 2));
}

#[test]
fn a_file_that_breaks_the_contract_is_told_which_part() {
    let good: Value = serde_json::from_str(CYCLE).expect("JSON");
    let state = |k: usize, name: &str| format!("/sessions/0/states/{k}/{name}");
    let command = json!({
        "degrees": [null, null, null, null, null, null, 180.0], "spreadDegrees": 0.1,
        "source": { "kind": "command", "with": "firmware", "part": "PB0", "at": "2026" },
    });
    let mut blind = serde_json::to_value(seen(180.0, 0.5)).expect("JSON");
    blind["degrees"] = json!([null, null, null, null, null, null, null]);
    let mut exact = serde_json::to_value(seen(180.0, 0.5)).expect("JSON");
    exact["spreadDegrees"] = json!(0.0);
    let mut nameless = serde_json::to_value(seen(180.0, 0.5)).expect("JSON");
    nameless["source"]["with"] = json!("  ");
    for (path, value, code) in [
        ("/schema".into(), json!("morph-cycle-lab/v2"), "cycleSchema"),
        ("/production".into(), json!(true), "cycleProduction"),
        ("/production".into(), Value::Null, "cycleProduction"),
        ("/sessions".into(), json!([]), "cycleLength"),
        ("/sessions/0/masks/1".into(), json!(62), "cycleWanted"),
        ("/sessions/0/digits/0".into(), json!(10), "cycleValue"),
        ("/sessions/0/positions/0".into(), json!("g"), "cycleValue"),
        ("/sessions/0/steps".into(), json!(5), "cycleLength"),
        ("/sessions/0/steps".into(), json!(0), "cycleValue"),
        ("/sessions/0/direction".into(), json!("up"), "cycleValue"),
        (
            "/sessions/0/trace/sha256".into(),
            json!("abc"),
            "cycleTrace",
        ),
        (state(1, "step"), json!(2), "cycleOrder"),
        (state(1, "wantedDegrees/6"), json!(200.0), "cycleWanted"),
        (state(1, "wantedDegrees/0"), json!(3.0), "cycleWanted"),
        // A command is no source, whatever it is written down as.
        (state(6, "observed"), command, "cycleValue"),
        (state(6, "observed"), json!(180.0), "cycleValue"),
        (state(6, "observed"), blind, "cycleObserved"),
        (state(6, "observed"), exact, "cycleObserved"),
        (state(6, "observed"), nameless, "cycleObserved"),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(&path)
            .unwrap_or_else(|| panic!("no {path}")) = value;
        let r = read(bad.to_string().as_bytes()).expect_err(&path);
        assert_eq!(r.code, code, "{path}: {}", r.message);
    }
    let mut more = good.clone();
    more["sessions"][0]["states"][0]["reached"] = json!(true);
    assert_eq!(
        read(more.to_string().as_bytes()).expect_err("a field").code,
        "cycleValue"
    );
}
