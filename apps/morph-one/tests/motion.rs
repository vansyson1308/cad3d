//! The bars and their turning, held against closed forms worked out here by hand.
//!
//! For two neighbours at a corner, take the corner as the origin, the first bar along +x from its
//! tip at distance g, the second along -y from its own. With s half the thickness, a point of the
//! first standing on edge has x ≥ g + |z| and |y| ≤ s, one of the second y ≤ -g - |z| and |x| ≤ s.

use lightdock::review::Severity;
use morph_one::build::{TRAY, digit, moved, placing};
use morph_one::review::{Examined, NEIGHBOURS, POSITIONS, Way, examine, met};
use morph_one::spec::{DigitSpec, SEGMENTS, pose};
use springrep::ctx::{self, Ctx};
use springrep::overlap::{Body, Meeting};

fn with(change: impl Fn(&mut DigitSpec)) -> DigitSpec {
    let mut d = DigitSpec::start();
    change(&mut d);
    d
}

fn seen(d: &DigitSpec) -> Examined {
    examine(&Ctx::default(), d).expect("the kernel makes it")
}

fn codes(e: &Examined) -> Vec<&'static str> {
    e.blocking().map(|f| f.code).collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// Neighbours at a corner: all but the two pairs in line.
fn corners() -> impl Iterator<Item = (usize, usize)> {
    NEIGHBOURS
        .into_iter()
        .filter(|p| ![(1, 2), (4, 5)].contains(p))
}

#[test]
fn seven_bars_and_a_tray_come_out_as_the_figures_say() {
    let d = DigitSpec::start();
    let made = digit(&Ctx::default(), &d).expect("made");
    let ids: Vec<&str> = made.elements.iter().map(|e| e.id).collect();
    assert_eq!(ids, ["a", "b", "c", "d", "e", "f", "g", "tray"]);
    // 10 wide, 6 thick, 40 long from tip to tip: 60 mm² over 40 less half the width.
    for e in &made.elements[..7] {
        assert!(near(e.measures.volume_mm3, 2100.0), "{}", e.id);
        assert_eq!(e.measures.faces, 8);
    }
    // Inside 60,4 by 107,6 and 10 deep, 2,4 thick all round and below.
    let tray = 65.2 * 112.4 * 12.4 - 60.4 * 107.6 * 10.0;
    assert!(near(made.elements[7].measures.volume_mm3, tray));
    assert_eq!(made.elements[7].id, TRAY);
    let half = |b: &springrep::topo::Brep| springrep::measure::volume(b);
    assert!(near(half(&made.shape.light), 1050.0));
    assert!(near(half(&made.shape.dark), 1050.0));
}

#[test]
fn the_start_turns_clear_and_says_that_this_is_no_proof() {
    let e = seen(&DigitSpec::start());
    assert_eq!(e.status(), "meetsRules");
    let (_, m) = e.made.as_ref().expect("made");
    assert_eq!((m.step_degrees, m.positions), (5.0, 37));
    // Ten neighbours four ways and seven bars in the tray.
    assert_eq!(m.tried, (10 * 4 + 7) * POSITIONS);
    assert_eq!(m.far_pairs, 11);
    // On edge the two nearest corners are (3.6, -3) and (3, -3.6).
    let least = 0.6 * f64::sqrt(2.0);
    for (a, b) in corners() {
        let of = |w: Way| {
            let mut all = m.pairs.iter();
            let r = all.find(|r| (r.a, r.b, r.way) == (SEGMENTS[a], SEGMENTS[b], Some(w)));
            r.expect("a run").clone()
        };
        for w in [Way::Alike, Way::Opposite] {
            assert!(near(of(w).gap_mm, least), "{a} {b}");
            assert_eq!(of(w).at_degrees, 90.0);
        }
        // One alone: from its corner (3.6, -3) to the slant side x + y = -3.6 of the other.
        for w in [Way::First, Way::Second] {
            assert!(near(of(w).gap_mm, 4.2 / f64::sqrt(2.0)));
        }
        // At rest the slant sides x + y = ±3.6 face each other.
        assert!(near(of(Way::Alike).rest_gap_mm, 7.2 / f64::sqrt(2.0)));
    }
    assert!(m.swept_apart());
    let cautions: Vec<_> = e.findings.iter().map(|f| (f.severity, f.code)).collect();
    assert_eq!(
        cautions,
        [
            (Severity::Caution, "discrete"),
            (Severity::Caution, "sampleRules")
        ]
    );
    let said = &e.findings[0].message;
    assert!(
        said.contains("37 góc") && said.contains("không chứng minh toàn hành trình"),
        "{said}"
    );
}

/// The collision made on purpose, and its cure.
#[test]
fn bars_clear_at_rest_that_meet_halfway_are_found_and_a_wider_gap_cures_it() {
    let bad = with(|d| d.bar.gap = 2.0);
    let e = seen(&bad);
    assert_eq!(e.status(), "breaksRules");
    let (_, m) = e.made.as_ref().expect("made");
    // On edge the two share x from g + |z| to s and y alike: a square of side s - g - |z|, summed
    // over z. With s = 3 and g = 2 that is two thirds of a cubic millimetre.
    let worst: Vec<_> = m.pairs.iter().filter(|r| r.hits > 0).collect();
    assert_eq!(worst.len(), 16, "eight corners, both at once, either way");
    for r in &worst {
        assert!(near(r.shared_mm3.expect("room"), 2.0 / 3.0), "{r:?}");
        assert_eq!(r.at_degrees, 90.0);
        assert!(near(r.rest_gap_mm, 4.0 / f64::sqrt(2.0)), "clear at rest");
        assert!(matches!(r.way, Some(Way::Alike | Way::Opposite)));
    }
    // One alone passes: (2g - s) / √2 is left.
    let alone = m.pairs.iter().filter(|r| matches!(r.way, Some(Way::First)));
    assert!(
        alone
            .filter(|r| r.b != "c" && r.a != "e")
            .all(|r| r.hits == 0 && r.gap_mm > 0.7)
    );
    assert_eq!(codes(&e), ["turnCollision"; 8]);
    let f = e.blocking().next().expect("a finding");
    assert_eq!(f.elements, ["a", "b"]);
    assert_eq!(
        (f.value.map(|v| (v * 1e6).round()), f.unit),
        (Some(666_667.0), "mm3")
    );
    assert!(
        f.message.contains("90°") && f.message.contains("Khi đứng yên"),
        "{}",
        f.message
    );

    let good = with(|d| d.bar.gap = 3.6);
    assert_eq!(seen(&good).status(), "meetsRules");
}

/// Of the two ways of turning both, one brings the bars together from asin(2/3) = 41.8° to its
/// mirror image, the other only from 2·atan(2/3) = 67.4°, and both share the same room on edge:
/// what is told of the pair takes in the wider one, whichever is named.
#[test]
fn a_collision_is_told_over_every_way_the_two_were_turned() {
    let e = seen(&with(|d| d.bar.gap = 2.0));
    let (_, m) = e.made.as_ref().expect("made");
    assert_eq!(m.worst.len(), NEIGHBOURS.len());
    let (s, g) = (3.0_f64, 2.0_f64);
    let hits = |meets: &dyn Fn(f64) -> bool| {
        (0..POSITIONS)
            .filter(|i| meets((5.0 * *i as f64).to_radians()))
            .count()
    };
    let (wide, narrow) = (
        hits(&|t| s * t.sin() > g),
        hits(&|t| s * (t.min(std::f64::consts::PI - t) / 2.0).tan() > g),
    );
    assert_eq!((wide, narrow), (19, 9));
    for (a, b) in corners() {
        let of = |w: &&morph_one::review::Worst| (w.run.a, w.run.b) == (SEGMENTS[a], SEGMENTS[b]);
        let w = m.worst.iter().find(of).expect("told");
        assert_eq!((w.run.hits, w.run.ok), (wide, false), "{a} {b}");
        let all = w.every_way;
        assert_eq!((all.ways, all.tried), (4, 4 * POSITIONS));
        assert_eq!(all.hits, wide + narrow);
        assert_eq!(all.from_to_degrees, Some([45.0, 135.0]));
    }
    let said = &e.blocking().next().expect("a finding").message;
    assert!(
        said.contains("28 trong 148 tư thế, các góc từ 45° tới 135°"),
        "{said}"
    );
}

/// The nearest corners of two rooms at a corner of the digit, (g, s) and (s, g), are √2·(g - s)
/// apart: the slant of a room, (r - s) over half the width, never reaches 45°. The cuts the gap is
/// measured between say the same as the round solids themselves.
#[test]
fn the_rooms_of_two_turns_are_as_far_apart_as_their_cuts() {
    let ctx = Ctx::default();
    for (w, t, g) in [(10.0, 6.0, 3.6), (4.0, 9.0, 5.0), (20.0, 12.0, 6.25)] {
        let d = with(|d| {
            (d.bar.width, d.bar.thickness, d.bar.gap) = (w, t, g);
            d.tray.depth = 16.0;
        });
        let made = digit(&ctx, &d).expect("made");
        let m = morph_one::review::motion(&ctx, &d, &made).expect("turned");
        let round = Body::new(made.shape.swept.as_ref().clone()).expect("a body");
        let is = f64::sqrt(2.0) * (g - t / 2.0);
        for (a, b) in corners() {
            let of = m
                .swept
                .iter()
                .find(|s| (s.a, s.b) == (SEGMENTS[a], SEGMENTS[b]));
            let cut = of.expect("measured").gap_mm;
            assert!(near(cut, is), "{a} {b}: {cut}, not {is}");
        }
        let rel = placing(&d, 1, 0.0).then(&placing(&d, 0, 0.0).inverse());
        match ctx::overlap::meeting(&ctx, &round, &round, &rel).expect("measured") {
            Meeting::Apart(gap) => assert!(near(gap, is), "{gap}, not {is}"),
            other => panic!("{other:?}"),
        }
    }
    // Where the cuts meet, so do the rooms: less gap than half the thickness.
    let d = with(|d| d.bar.gap = 2.9);
    let e = seen(&d);
    let (made, m) = e.made.as_ref().expect("made");
    let first = &m.swept[0];
    assert_eq!((first.a, first.b, first.apart), ("a", "b", false));
    let round = Body::new(made.shape.swept.as_ref().clone()).expect("a body");
    let rel = placing(&d, 1, 0.0).then(&placing(&d, 0, 0.0).inverse());
    assert!(matches!(
        ctx::overlap::meeting(&ctx, &round, &round, &rel),
        Ok(Meeting::Shared(_))
    ));
}

/// Figures whose round rooms took the kernel most of a minute to measure: all projects wait for
/// one kernel, so no digit the ranges allow may hold it so long.
#[test]
fn a_broad_thin_bar_is_examined_as_fast_as_any() {
    let d = with(|d| {
        (d.bar.width, d.bar.thickness, d.bar.gap) = (38.0, 1.0, 10.0);
        d.tray.depth = 20.0;
    });
    let start = std::time::Instant::now();
    assert_eq!(seen(&d).status(), "meetsRules");
    let took = start.elapsed().as_secs();
    assert!(took < 20, "{took} s");
}

/// The gap g at which two bars at a corner first touch when both have turned by t, up to a right
/// angle. Write a point of the first by its place v across and w through the bar, |w| ≤ s, and one
/// of the second by v' and w'. Where the senses bring the same sides up, w = w' = s and
/// v = v' = 0 meet at g = s·sin t. Where they bring opposite sides up, w = -w' = m needs
/// v = -v' = m·cot t for the two to be at one height, and they meet at g = m·tan(t/2): m is s, or
/// less where the bar is too narrow, v being at most half its width. The kernel is asked a hair to
/// either side of both.
#[test]
fn neighbours_first_meet_where_the_closed_form_has_it() {
    let ctx = Ctx::default();
    let (s, half) = (3.0_f64, 5.0_f64);
    for t in [20.0_f64, 45.0, 70.0, 90.0] {
        let r = t.to_radians();
        let forms = [s.min(half * r.tan()) * (r / 2.0).tan(), s * r.sin()];
        for (a, b) in corners() {
            let mut found = Vec::new();
            for w in [Way::Alike, Way::Opposite] {
                let [ta, tb] = w.angles(t);
                let meets = |g: f64| {
                    let d = with(|d| d.bar.gap = g);
                    let made = morph_one::build::shape(&ctx, &d).expect("a bar");
                    let [one, two] =
                        [(a, ta), (b, tb)].map(|(k, t)| moved(&made.whole, &placing(&d, k, t)));
                    matches!(
                        ctx::overlap::between(&ctx, &one, &two),
                        Ok(Meeting::Shared(_))
                    )
                };
                let k = forms
                    .iter()
                    .position(|g| meets(g - 0.02) && !meets(g + 0.02));
                found.push(k.unwrap_or_else(|| panic!("{a} {b} {w:?} at {t}")));
            }
            // One of each at every corner; on edge the two are the same.
            if t < 90.0 {
                found.sort_unstable();
                assert_eq!(found, [0, 1], "{a} {b} at {t}");
            }
        }
    }
}

#[test]
fn the_room_of_a_turn_holds_the_bar_at_every_angle() {
    let ctx = Ctx::default();
    // A slender one, a square one and one thicker than wide.
    for (w, t) in [(10.0, 6.0), (8.0, 8.0), (4.0, 9.0)] {
        let d = with(|d| (d.bar.width, d.bar.thickness, d.tray.depth) = (w, t, 12.0));
        let made = morph_one::build::shape(&ctx, &d).expect("made");
        for degrees in [0.0, 7.0, 31.0, 45.0, 59.04, 83.0, 90.0, 137.0] {
            let turn = placing(&d, 6, degrees);
            let bar = moved(&made.whole, &turn);
            let out = ctx::boolean::difference_all(&ctx, &bar, &[&made.swept]).expect("cut");
            let left = springrep::measure::volume(&out);
            assert!(
                left.abs() < 1e-6,
                "{w} by {t} at {degrees}: {left} mm³ outside"
            );
        }
    }
}

/// The bar's corner comes nearest the floor at atan(w/t), 59.04° here, which no step of 5° hits:
/// a depth between what is reached at 60° and at that angle is passed by the angles tried, and
/// told of by the room of the whole turn.
#[test]
fn what_the_steps_miss_the_room_of_the_whole_turn_tells() {
    let reach = |t: f64| 5.0 * t.to_radians().sin() + 3.0 * t.to_radians().cos();
    let (seen_most, most) = (reach(60.0), f64::hypot(5.0, 3.0));
    assert!(reach(55.0) < seen_most && seen_most < most);
    let depth = (seen_most + most) / 2.0;
    let e = seen(&with(|d| (d.tray.depth, d.rules.min_gap) = (depth, 0.0)));
    assert_eq!(e.status(), "meetsRules", "{:?}", e.findings);
    let f = e
        .findings
        .iter()
        .find(|f| f.code == "sweptMeets")
        .expect("a caution");
    assert!(f.message.contains("chưa loại trừ"), "{}", f.message);
}

#[test]
fn a_bar_that_cannot_turn_in_its_tray_is_found() {
    // Half the width and half the thickness reach 5.83 at the corner: 5.5 stops it on its way.
    let e = seen(&with(|d| d.tray.depth = 5.5));
    assert_eq!(codes(&e), ["turnCollision"; 7]);
    assert!(e.blocking().all(|f| f.elements[1] == TRAY));
    // The wall beside: 5 at rest, 5.83 on the way, and 0.5 left between.
    let e = seen(&with(|d| d.tray.side = 0.5));
    assert_eq!(e.status(), "breaksRules");
    assert_eq!(codes(&e), ["turnCollision"; 6], "all but the middle one");
    // Room to turn, and less than the rule asks.
    let e = seen(&with(|d| d.tray.side = 1.0));
    assert_eq!(codes(&e), ["turnClearance"; 6]);
}

#[test]
fn bars_stopped_on_their_way_share_what_was_found_there() {
    let ctx = Ctx::default();
    let d = with(|d| d.bar.gap = 2.0);
    let made = digit(&ctx, &d).expect("made");
    // From 8 to 1: a, d, e, f and g turn at once; b and c stay.
    let at = |t: f64| {
        let all = met(&ctx, &d, &made, &pose(127, 6, t)).expect("tried");
        let named: Vec<String> = all.iter().map(|m| format!("{}{}", m.a, m.b)).collect();
        (named, all.iter().map(|m| m.shared_mm3).sum::<f64>())
    };
    assert_eq!(at(0.0), (vec![], 0.0));
    assert_eq!(at(180.0), (vec![], 0.0));
    let (who, room) = at(90.0);
    assert_eq!(who, ["af", "de", "eg", "fg"]);
    assert!(near(room, 4.0 * 2.0 / 3.0));
    // The same trace on the cured digit runs into nothing.
    let cured = DigitSpec::start();
    let made = digit(&ctx, &cured).expect("made");
    assert!(
        met(&ctx, &cured, &made, &pose(127, 6, 90.0))
            .expect("tried")
            .is_empty()
    );
}

#[test]
fn figures_that_make_no_digit_are_told_and_nothing_is_made() {
    let e = seen(&with(|d| d.bar.length = 5.0));
    assert_eq!((e.status(), e.made.is_none()), ("badFigures", true));
    let e = seen(&with(|d| (d.bar.length, d.bar.width) = (20.0, 20.0)));
    assert_eq!((e.status(), e.made.is_none()), ("noShape", true));
    let e = seen(&with(|d| d.tray.depth = 3.0));
    assert_eq!(e.status(), "noShape");
    let e = seen(&with(|d| d.rules.min_gap = f64::NAN));
    assert_eq!(e.status(), "badFigures");
}

#[test]
fn work_that_is_stopped_says_so() {
    let ctx = Ctx::default();
    ctx.cancel();
    let e = examine(&ctx, &DigitSpec::start()).expect_err("stopped");
    assert_eq!(e, morph_one::build::Failure::Canceled);
}
