//! The stand of a bracket, a flange and N sleeves, held to figures worked out from the task's own
//! text: volumes, axes of every hole, where every sleeve stands, and what is refused.

mod common;

use common::*;
use parametric::edit::edited;
use parametric::review::{Contact, Examined, Round};
use serde_json::json;

fn hold(e: &Examined, n: u32, x: f64, d: f64, first: f64) {
    assert!(e.passes(), "{:#?}", e.problems);
    assert!(e.problems.is_empty(), "{:#?}", e.problems);
    // Three parts, N + 2 solids standing, and a list of 1 + 1 + N.
    let counts: Vec<(&str, usize)> = e
        .parts
        .iter()
        .map(|p| (p.id.as_str(), p.quantity))
        .collect();
    assert_eq!(
        counts,
        [("bracket", 1), ("flange", 1), ("sleeve", n as usize)]
    );
    assert_eq!(e.placed().len(), n as usize + 2);
    let room = e.room().unwrap();
    for (is, due) in (room.max - room.min)
        .to_array()
        .into_iter()
        .zip([148.0, 100.0, 14.0])
    {
        near(is, due, 1e-6);
    }
    for (id, due) in volumes(n, d) {
        let m = e.part(id).unwrap().measures.as_ref().unwrap();
        near(m.volume_mm3 / due, 1.0, 1e-9);
    }
    // One way through for the bore and one for each bolt; a sleeve has one.
    let through = |id: &str| e.part(id).unwrap().measures.as_ref().unwrap().through_holes;
    assert_eq!(
        [through("bracket"), through("flange"), through("sleeve")],
        [u64::from(n) + 1, u64::from(n) + 1, 1]
    );
    // Every hole's own axis, in both parts, where the flange stands.
    for (id, at, height) in [("bracket", [0.0, 0.0], 8.0), ("flange", [x, 3.0], 6.0)] {
        let rounds = &e.part(id).unwrap().measures.as_ref().unwrap().rounds;
        let holes: Vec<&Round> = rounds.iter().filter(|r| r.side == "hole").collect();
        assert_eq!(holes.len(), n as usize + 1);
        let find = |c: [f64; 2], d: f64| {
            holes.iter().any(|r| {
                (r.diameter_mm - d).abs() < 1e-9
                    && (r.through[0] + at[0] - c[0]).hypot(r.through[1] + at[1] - c[1]) < 1e-9
                    && r.direction == [0.0, 0.0, 1.0]
                    && (r.span[1] - r.span[0] - height).abs() < 1e-9
            })
        };
        assert!(find([x, 3.0], d), "{id}: the bore");
        for k in 1..=n {
            assert!(find(hole(n, x, first, k), 8.4), "{id}: hole {k}");
        }
    }
    // Sleeve k stands on hole k, from the ground up.
    for k in 1..=n {
        let p = e
            .placed()
            .iter()
            .find(|p| p.id == format!("sleeve.{k}"))
            .unwrap();
        let [a, b] = hole(n, x, first, k);
        near(p.to.t.x, a, 1e-9);
        near(p.to.t.y, b, 1e-9);
        near(p.to.t.z, 0.0, 0.0);
    }
    // The flange lies on the bracket; each sleeve is 0.2 mm off both.
    let pairs = &e.assembly.as_ref().unwrap().pairs;
    let of = |a: &str, b: &str| pairs.iter().find(|p| p.a == a && p.b == b).unwrap();
    assert_eq!(of("bracket", "flange").contact, Contact::Touching);
    for k in 1..=n {
        for body in ["bracket", "flange"] {
            let p = of(body, &format!("sleeve.{k}"));
            assert_eq!(p.contact, Contact::Apart);
            near(p.gap_mm.unwrap(), 0.2, 1e-6);
        }
    }
}

#[test]
fn r1_and_r2_come_to_the_figures_of_the_task() {
    let r1 = made(&stand());
    hold(&r1, 5, -6.0, 20.0, 13.0);
    let r2 = made(&stand_of(7, 4.0, 24.0, 13.0));
    hold(&r2, 7, 4.0, 24.0, 13.0);
    let sleeve = |e: &Examined| e.part("sleeve").unwrap().measures.clone().unwrap();
    assert_eq!(sleeve(&r1), sleeve(&r2));
}

#[test]
fn one_figure_at_a_time_changes_what_hangs_on_it() {
    for (n, x, d) in [(7, -6.0, 20.0), (5, 4.0, 20.0), (5, -6.0, 24.0)] {
        hold(&made(&stand_of(n, x, d, 13.0)), n, x, d, 13.0);
    }
}

/// Figures no one chose: from the seed in the test's name, by Knuth's linear congruential generator
/// (The Art of Computer Programming, volume 2, 3.3.4, the MMIX one).
#[test]
fn variants_of_seed_20261226() {
    let mut s = 20_261_226u64;
    let mut next = || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (s >> 33) as f64 / (1u64 << 31) as f64
    };
    for n in [4, 6, 8, 4, 6, 8] {
        let tenth = |v: f64| (v * 10.0).round() / 10.0;
        let (x, d) = (tenth(-8.0 + 16.0 * next()), tenth(16.0 + 10.0 * next()));
        let first = tenth(14.0 + 300.0 * next());
        println!("N={n} x={x} D={d} first={first}");
        hold(&made(&stand_of(n, x, d, first)), n, x, d, first);
    }
}

#[test]
fn a_sleeve_moved_by_a_millimetre_is_found_and_bars_the_export() {
    // Sleeve 2 is left out of the pattern and put by hand, 1 mm along x from its hole.
    let [a, b] = hole(5, -6.0, 13.0, 2);
    let to = set(&[
        ("occurrences.sleeve.pattern.skip", json!([2])),
        (
            "occurrences.stray",
            json!({ "part": "sleeve", "place": [{ "translate": [a + 1.0, b, 0] }] }),
        ),
    ]);
    let m = edited(&stand(), &to).unwrap();
    let e = made(&m);
    assert_eq!(e.status(), "interference");
    assert!(!e.passes());
    let hits: Vec<_> = e.errors().collect();
    assert_eq!(hits.len(), 2, "{hits:#?}");
    // The sleeve of radius 4 stands 1 mm off a hole of radius 4.2: what of it is outside the hole,
    // by the area two discs share.
    let (r, q, c) = (4.0f64, 4.2f64, 1.0f64);
    let part = |r: f64, q: f64| {
        let d = (c * c + r * r - q * q) / (2.0 * c);
        r * r * (d / r).acos() - d * (r * r - d * d).sqrt()
    };
    let both = part(r, q) + part(q, r);
    let out = std::f64::consts::PI * r * r - both;
    for (body, height) in [("bracket", 8.0), ("flange", 6.0)] {
        let p = hits
            .iter()
            .find(|p| p.details["a"] == body || p.details["b"] == body)
            .unwrap();
        assert_eq!(
            (p.code, p.path.as_str()),
            ("interference", "occurrences.stray")
        );
        near(
            p.details["sharedMm3"].as_f64().unwrap() / (out * height),
            1.0,
            1e-7,
        );
    }
}

#[test]
fn a_pattern_of_many_goes_as_far_as_the_limits_say() {
    let to = set(&[
        ("parameters.N.max", json!(200)),
        ("parameters.N.value", json!(16)),
        ("parameters.bolt.value", json!(8.4)),
    ]);
    // Holes of 8.4 on a ring of 29: at 16 they are 11.3 mm apart and still stand clear.
    hold(&made(&edited(&stand(), &to).unwrap()), 16, -6.0, 20.0, 13.0);
    let to = set(&[
        ("parameters.N.max", json!(200)),
        ("parameters.N.value", json!(129)),
    ]);
    let e = made(&edited(&stand(), &to).unwrap());
    assert_eq!(e.status(), "invalid");
    assert!(
        e.errors().all(|p| p.code == "limit_exceeded"),
        "{:#?}",
        e.problems
    );
}
