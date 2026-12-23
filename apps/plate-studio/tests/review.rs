//! The closed-form review: the acceptance scenario's figures, the shapes at the edge of sense, and
//! properties that hold for any plate.

use plate_studio::evaluate::{Baseline, Evaluation, Severity, evaluate, review};
use plate_studio::model::{Cluster, Hole, Locks, PlateSpec, holes, length, sample_spec, turned};
use plate_studio::search::{broken_lock, search};

/// SplitMix64 (Steele, Lea, Flood, Fast splittable pseudorandom number generators, OOPSLA 2014):
/// a fixed seed gives a fixed run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A value in [lo, hi] on a grid of 0.01, as a person would type it.
    fn mm(&mut self, lo: f64, hi: f64) -> f64 {
        let steps = ((hi - lo) * 100.0).round() as u64;
        ((lo * 100.0).round() + (self.next() % (steps + 1)) as f64) / 100.0
    }
    fn plate(&mut self) -> PlateSpec {
        let mut s = sample_spec();
        s.plate.width = self.mm(60.0, 300.0);
        s.plate.height = self.mm(60.0, 300.0);
        s.plate.thickness = self.mm(2.0, 30.0);
        for p in [&mut s.a, &mut s.b] {
            p.pitch_x = self.mm(5.0, 120.0);
            p.pitch_y = self.mm(5.0, 120.0);
            p.diameter = self.mm(2.0, 14.0);
            p.center_x = self.mm(-20.0, 20.0);
            p.center_y = self.mm(-20.0, 20.0);
            p.rotation = [0, 90, 180, 270][(self.next() % 4) as usize];
        }
        s.rules.min_hole_gap = self.mm(0.0, 5.0);
        s.rules.min_edge_gap = self.mm(0.0, 5.0);
        s
    }
}

const SEED: u64 = 20_261_223;
const RUNS: usize = 2000;

/// One change to a plate.
type Edit = fn(&mut PlateSpec);

fn codes(e: &Evaluation) -> Vec<&str> {
    e.blocking().map(|f| f.code.as_str()).collect()
}

fn widened() -> PlateSpec {
    let mut s = sample_spec();
    s.b.pitch_x = 66.0;
    s
}

fn r1() -> Baseline {
    Baseline {
        label: "R1".into(),
        spec: sample_spec(),
    }
}

#[test]
fn r1_passes_with_root_125_less_7_between_holes() {
    let e = review(&sample_spec());
    assert!(e.passes(), "{:?}", codes(&e));
    assert_eq!(e.holes.len(), 8);
    let t = e.tightest_hole.unwrap();
    assert!((t.value - (125f64.sqrt() - 7.0)).abs() < 1e-12);
    assert_eq!(t.shown, "4,18");
    let v = e.expected_volume.unwrap();
    assert!((v - 74286.725877).abs() < 1e-6, "{v}");
}

#[test]
fn a_wider_b_moves_four_holes_and_breaks_four_pairs() {
    let e = evaluate(&widened(), &Locks::default(), Some(&r1()));
    assert!(e.shape_ok && !e.rules_ok);
    let bad: Vec<_> = e.blocking().collect();
    assert_eq!(bad.len(), 4);
    for (f, corner) in bad.iter().zip(["NE", "NW", "SE", "SW"]) {
        assert_eq!(f.code, "R_HOLE_GAP");
        assert_eq!(f.holes, [format!("A.{corner}"), format!("B.{corner}")]);
        assert!((f.value.unwrap() - (74f64.sqrt() - 7.0)).abs() < 1e-12);
        assert!((f.shortfall.unwrap() - 1.397_674).abs() < 1e-6);
        assert_eq!((&*f.shown.value, &*f.shown.short), ("1,60", "1,40"));
        let [p, q] = f.segment.clone().unwrap();
        assert!(((p.x - q.x).hypot(p.y - q.y) - f.value.unwrap()).abs() < 1e-12);
        assert!(!f.affects.iter().any(|a| a.starts_with("plate.")));
    }
    let d = e.diff.as_ref().unwrap();
    assert_eq!(d.params.len(), 1);
    assert_eq!(d.params[0].path, "b.pitchX");
    assert_eq!(d.moves.len(), 4);
    for m in &d.moves {
        assert!(m.id.starts_with("B.") && m.dy == 0.0 && m.distance == 3.0);
        assert_eq!(m.dx, if m.id.ends_with('E') { 3.0 } else { -3.0 });
    }
    assert_eq!(e.expected_volume, review(&sample_spec()).expected_volume);
    assert!(e.plate_hint.is_none());
    assert_eq!(
        e.headline.lead,
        "Bốn lỗ B dịch 3 mm. Phần vật liệu còn lại chỉ 1,60 mm, quy tắc cần 3 mm."
    );
    assert_eq!(
        e.headline.question.as_deref(),
        Some("Hỏi khách: thiết bị B có được xoay 90° không?")
    );
    // A wider plate moves no hole off another.
    let mut wide = widened();
    wide.plate.width = 400.0;
    assert_eq!(codes(&review(&wide)), ["R_HOLE_GAP"; 4]);
}

#[test]
fn nothing_is_tried_while_everything_is_locked() {
    let s = search(&widened(), &Locks::default());
    assert_eq!((s.tried, s.options.len()), (0, 0));
    assert!(
        s.explanation.contains("phạm vi đã thử"),
        "{}",
        s.explanation
    );
}

#[test]
fn turning_b_when_allowed_leaves_4_mm_and_keeps_its_pitch() {
    let locks = Locks {
        b_rotation: false,
        ..Locks::default()
    };
    let base = widened();
    let s = search(&base, &locks);
    // The other way round drills the same plate, so it is named and dropped.
    assert_eq!((s.tried, s.options.len(), s.rejected.len()), (2, 1, 1));
    let c = &s.options[0];
    assert_eq!((c.spec.b.pitch_x, c.spec.b.pitch_y), (66.0, 40.0));
    assert_eq!(c.spec.b.rotation, 90);
    assert_eq!(c.spec.a, base.a);
    let mut b: Vec<(f64, f64)> = c
        .holes
        .iter()
        .filter(|h| h.cluster == Cluster::B)
        .map(|h| (h.x, h.y))
        .collect();
    b.sort_by(|p, q| p.partial_cmp(q).unwrap());
    assert_eq!(b, [(-20., -33.), (-20., 33.), (20., -33.), (20., 33.)]);
    let e = evaluate(&c.spec, &locks, Some(&r1()));
    assert!(e.passes());
    assert_eq!(e.tightest_edge.as_ref().unwrap().value, 4.0);
    assert!(e.findings.iter().any(|f| f.code == "W_DEVICE_TURNED"));
    assert!(!c.unchecked.is_empty());
}

#[test]
fn a_candidate_that_breaks_a_lock_is_refused_whatever_made_it() {
    let base = sample_spec();
    let all = Locks::default();
    let changes: [(Edit, &str); 6] = [
        (|s| s.a.center_x += 1.0, "bộ lỗ A"),
        (|s| s.b.pitch_x -= 1.0, "bước, tâm và đường kính lỗ B"),
        (|s| s.b.rotation = 90, "hướng của B"),
        (|s| s.plate.width += 1.0, "kích thước phôi"),
        (|s| s.plate.thickness += 1.0, "chiều dày phôi"),
        (|s| s.rules.min_hole_gap = 1.0, "quy tắc xưởng"),
    ];
    for (change, what) in changes {
        let mut s = base.clone();
        change(&mut s);
        assert_eq!(broken_lock(&base, &s, &all), Some(what));
    }
    let open = Locks {
        a_pattern: false,
        b_pattern: false,
        b_rotation: false,
        plate_size: false,
    };
    let mut s = base.clone();
    s.rules.min_edge_gap = 0.0;
    assert_eq!(broken_lock(&base, &s, &open), Some("quy tắc xưởng"));
}

/// Another plate with other figures: nothing above is written for the sample alone.
#[test]
fn another_plate_gets_its_own_answers() {
    let mut s = sample_spec();
    s.plate.width = 200.0;
    s.plate.height = 90.0;
    s.a.pitch_x = 150.0;
    s.a.pitch_y = 60.0;
    s.a.diameter = 10.0;
    s.b.pitch_x = 70.0;
    s.b.pitch_y = 30.0;
    s.b.diameter = 9.0;
    s.b.center_x = 35.0;
    s.b.center_y = 5.0;
    s.rules.min_hole_gap = 6.0;
    s.rules.min_edge_gap = 5.0;
    let e = review(&s);
    // B.NE is at (70, 20) and A.NE at (75, 30): √125 − 9.5.
    let f = e.blocking().next().unwrap();
    assert_eq!(f.holes, ["A.NE", "B.NE"]);
    assert!((f.value.unwrap() - (125f64.sqrt() - 9.5)).abs() < 1e-12);
    // Turned, B's holes come to (35 ± 15, 5 ± 35): the top row is 0.5 mm past the edge.
    let locks = Locks {
        b_rotation: false,
        plate_size: false,
        ..Locks::default()
    };
    let found = search(&s, &locks);
    assert_eq!(found.options.len(), 1, "{found:?}");
    let c = &found.options[0];
    assert_eq!(c.id, "b-turn-90+plate");
    // 2 × (40 + 4.5 + 5) = 99.
    assert_eq!((c.spec.plate.width, c.spec.plate.height), (200.0, 99.0));
    assert_eq!(c.changes.len(), 2);
}

#[test]
fn an_edge_shortfall_alone_gets_a_plate_size_and_a_pair_does_not() {
    let mut s = sample_spec();
    s.plate.width = 90.0;
    let e = review(&s);
    assert_eq!(codes(&e), ["R_EDGE_GAP"; 4]);
    let hint = e.plate_hint.unwrap();
    // A reaches x = 40 + 4, and 3 more each side.
    assert_eq!((hint.width, hint.height), (94.0, 80.0));
    s.plate.width = hint.width;
    assert!(review(&s).passes());
    s.plate.width = 90.0;
    s.b.pitch_x = 66.0;
    assert!(review(&s).plate_hint.is_none());
}

#[test]
fn the_limit_itself_passes_and_a_micron_less_does_not() {
    // A and B on one line, 20 apart: 20 − 4 − 3 = 13 between the rims.
    let mut s = sample_spec();
    s.plate.width = 400.0;
    s.a.center_x = -110.0;
    s.a.pitch_x = 40.0;
    s.b.center_x = -60.0;
    s.b.pitch_x = 20.0;
    s.b.pitch_y = 50.0;
    s.rules.min_edge_gap = 0.0;
    for (limit, ok) in [(12.999_999, true), (13.0, true), (13.000_001, false)] {
        s.rules.min_hole_gap = limit;
        assert_eq!(review(&s).passes(), ok, "limit {limit}");
    }
    let f = review(&s).findings.into_iter().next().unwrap();
    assert_eq!(f.shown.value, "13,000000");
    assert_eq!(f.shown.limit, "13,000001");
    // Sums that decimals make inexact still meet a limit they equal.
    let mut s = sample_spec();
    s.plate.width = 120.3;
    s.a.pitch_x = 106.1;
    s.rules.min_edge_gap = 3.1;
    assert!(review(&s).passes(), "{:?}", codes(&review(&s)));
}

#[test]
fn touching_crossing_nested_and_coincident_holes_are_told_apart_at_a_rule_of_0() {
    let mut s = sample_spec();
    s.rules.min_hole_gap = 0.0;
    s.rules.min_edge_gap = 0.0;
    s.a.pitch_y = 40.0;
    // On one row: |80 − bx|/2 between centres, 7 between touching rims.
    let mut code = |bx: f64| {
        s.b.pitch_x = bx;
        let e = review(&s);
        assert_eq!(e.shape_ok, e.blocking().next().is_none());
        e.blocking()
            .next()
            .map(|f| (f.code.clone(), f.segment.is_some()))
    };
    assert_eq!(code(65.9), None);
    assert_eq!(code(66.0), Some(("G_HOLES_TOUCH".into(), true)));
    assert_eq!(code(68.0), Some(("G_HOLES_CROSS".into(), true)));
    assert_eq!(code(79.0), Some(("G_HOLES_CROSS".into(), true)));
    assert_eq!(code(80.0), Some(("G_SAME_CENTER".into(), false)));
    s.b.pitch_x = 80.0;
    let e = review(&s);
    let f = e.blocking().next().unwrap();
    assert!(f.same_center.is_some() && f.value.unwrap() == -7.0);
    assert!(e.expected_volume.is_none());
}

#[test]
fn a_hole_near_on_across_and_past_the_edge() {
    let mut s = sample_spec();
    s.rules.min_edge_gap = 0.0;
    s.rules.min_hole_gap = 0.0;
    let mut code = |width: f64| {
        s.plate.width = width;
        review(&s).blocking().next().map(|f| f.code.clone())
    };
    assert_eq!(code(88.1), None);
    assert_eq!(code(88.0).as_deref(), Some("G_EDGE_TOUCH"));
    assert_eq!(code(84.0).as_deref(), Some("G_EDGE_CUT"));
    assert_eq!(code(71.0).as_deref(), Some("G_HOLE_OUTSIDE"));
}

#[test]
fn figures_out_of_range_name_their_input() {
    let cases: [(Edit, &str); 9] = [
        (|s| s.plate.width = -1.0, "I_NOT_POSITIVE:plate.width"),
        (
            |s| s.plate.thickness = 0.0,
            "I_NOT_POSITIVE:plate.thickness",
        ),
        (|s| s.a.diameter = f64::NAN, "I_NOT_A_NUMBER:a.diameter"),
        (|s| s.b.pitch_y = f64::INFINITY, "I_NOT_A_NUMBER:b.pitchY"),
        (|s| s.plate.height = 1e9, "I_OUT_OF_RANGE:plate.height"),
        (|s| s.b.center_x = -1e4, "I_OUT_OF_RANGE:b.centerX"),
        (
            |s| s.rules.min_edge_gap = -0.5,
            "I_OUT_OF_RANGE:rules.minEdgeGap",
        ),
        (|s| s.b.rotation = 45, "I_ROTATION:b.rotation"),
        (
            |s| s.rules.source = "x".repeat(161),
            "I_TOO_LONG:rules.source",
        ),
    ];
    for (change, key) in cases {
        let mut s = sample_spec();
        change(&mut s);
        let e = evaluate(&s, &Locks::default(), Some(&r1()));
        assert!(!e.input_ok && !e.passes() && e.search.is_none());
        assert!(e.holes.is_empty());
        let keys: Vec<&str> = e.blocking().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, [key]);
    }
}

#[test]
fn turning_four_times_comes_back_to_the_bit() {
    let mut rng = Rng(SEED);
    for _ in 0..RUNS {
        let (x, y) = (rng.mm(-500.0, 500.0), rng.mm(-500.0, 500.0));
        let mut p = (x, y);
        for _ in 0..4 {
            p = turned(p.0, p.1, 90).unwrap();
        }
        assert_eq!(p, (x, y));
        assert_eq!(turned(x, y, 180), {
            let q = turned(x, y, 90).unwrap();
            turned(q.0, q.1, 90)
        });
        let mut s = rng.plate();
        let before = holes(&s);
        s.b.rotation = (s.b.rotation + 90 * 4) % 360;
        assert_eq!(holes(&s), before);
    }
    assert_eq!(turned(1.0, 2.0, 45), None);
}

/// The gaps between holes, in order, whatever the holes are called.
fn hole_gaps(hs: &[Hole]) -> Vec<f64> {
    let mut out = Vec::new();
    for i in 0..hs.len() {
        for j in i + 1..hs.len() {
            let (a, b) = (&hs[i], &hs[j]);
            out.push((a.x - b.x).hypot(a.y - b.y) - a.r() - b.r());
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

#[test]
fn moving_both_patterns_together_keeps_every_gap_between_holes() {
    let mut rng = Rng(SEED + 1);
    for _ in 0..RUNS {
        let s = rng.plate();
        let (dx, dy) = (rng.mm(-30.0, 30.0), rng.mm(-30.0, 30.0));
        let mut m = s.clone();
        for p in [&mut m.a, &mut m.b] {
            p.center_x += dx;
            p.center_y += dy;
        }
        for (g, h) in hole_gaps(&holes(&s)).iter().zip(hole_gaps(&holes(&m))) {
            assert!((g - h).abs() < 1e-9, "{g} {h}");
        }
        let (e, f) = (review(&s), review(&m));
        let (t, u) = (e.tightest_hole.unwrap(), f.tightest_hole.unwrap());
        assert!((t.value - u.value).abs() < 1e-9);
    }
}

#[test]
fn swapping_the_two_patterns_changes_no_geometric_finding() {
    let mut rng = Rng(SEED + 2);
    let mut failing = 0;
    for _ in 0..RUNS {
        let s = rng.plate();
        let mut w = s.clone();
        std::mem::swap(&mut w.a, &mut w.b);
        let list = |e: &Evaluation| {
            let mut v: Vec<(String, i64)> = e
                .blocking()
                .map(|f| (f.code.clone(), (f.value.unwrap() * 1e9).round() as i64))
                .collect();
            v.sort();
            v
        };
        let (e, f) = (review(&s), review(&w));
        assert_eq!(list(&e), list(&f), "{s:?}");
        assert_eq!(e.passes(), f.passes());
        failing += usize::from(!e.passes());
    }
    // The run means something only if it held both kinds.
    assert!(failing > RUNS / 10 && failing < RUNS, "{failing} failing");
}

/// Whatever the search offers has passed the whole review and holds every lock.
#[test]
fn every_option_offered_passes_and_keeps_its_locks() {
    let mut rng = Rng(SEED + 3);
    let mut offered = 0;
    for _ in 0..RUNS {
        let s = rng.plate();
        let locks = Locks {
            b_rotation: rng.next().is_multiple_of(2),
            plate_size: rng.next().is_multiple_of(2),
            ..Locks::default()
        };
        let found = search(&s, &locks);
        assert_eq!(found.tried, found.options.len() + found.rejected.len());
        let mut last = (0, f64::INFINITY);
        for c in &found.options {
            let e = review(&c.spec);
            assert!(e.passes(), "{s:?} {c:?}");
            assert!(e.findings.iter().all(|f| f.severity > Severity::Rule));
            assert_eq!(broken_lock(&s, &c.spec, &locks), None);
            let rank = (c.changes.len(), c.surplus);
            assert!(rank.0 > last.0 || rank.1 <= last.1, "out of order");
            last = rank;
            offered += 1;
        }
    }
    assert!(offered > 50, "{offered} offered");
}

/// A review says the same to the bit wherever it is made. For figures that a double holds exactly,
/// the length must be the root correctly rounded, which whole numbers alone can decide: with the root
/// `m · 2^e`, `(2m − 1)² < 4n · 2^(−2e) < (2m + 1)²`.
#[test]
fn a_length_is_the_root_correctly_rounded() {
    for i in (1..8000u32).step_by(37) {
        for j in (1..8000u32).step_by(41) {
            let d = length(f64::from(i) / 8.0, f64::from(j) / 8.0) * 8.0;
            let bits = d.to_bits();
            let m = u128::from(bits & ((1 << 52) - 1) | 1 << 52);
            let e = (bits >> 52) as i32 - 1075;
            let n = u128::from(i) * u128::from(i) + u128::from(j) * u128::from(j);
            let four_n = n << (2 - 2 * e);
            assert!(
                (2 * m - 1).pow(2) < four_n && four_n < (2 * m + 1).pow(2),
                "{i} {j} {d}"
            );
        }
    }
}
