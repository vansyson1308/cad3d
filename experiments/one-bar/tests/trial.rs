//! The trial end to end on real solids. Every expected value is a closed form of the figures.

use std::f64::consts::PI;
use std::sync::OnceLock;

use one_bar::build::{ENDS, bearing_at, beside, made};
use one_bar::review::{How, Pair, Phase, Reviewed, Verdict, neighbours, review};
use one_bar::spec::Bench;
use one_bar::turn::{SLACK, Through, through};
use springrep::ctx::{self, Ctx};
use springrep::math::{Frame, Transform, Vec3};
use springrep::overlap::{Body, Meeting};

fn first() -> &'static Reviewed {
    static R: OnceLock<Reviewed> = OnceLock::new();
    R.get_or_init(|| review(&Ctx::new(), &Bench::start()).expect("a trial"))
}

fn pair<'a>(r: &'a Reviewed, phase: Phase, a: &str, b: &str) -> &'a Pair {
    let is = |p: &&Pair| p.phase == phase && p.a == a && p.b == b;
    r.pairs
        .iter()
        .find(is)
        .unwrap_or_else(|| panic!("no {a} / {b}"))
}

/// The trial with one figure changed.
fn with(change: impl Fn(&mut Bench)) -> (Bench, Reviewed) {
    let mut b = Bench::start();
    change(&mut b);
    assert_eq!(b.wrong(), Vec::<String>::new());
    let r = review(&Ctx::new(), &b).expect("a trial");
    (b, r)
}

#[test]
fn the_first_trial_is_clear_and_every_gap_is_what_the_figures_say() {
    let (b, r) = (Bench::start(), first());
    let bad: Vec<_> = r.wrong().collect();
    assert!(bad.is_empty(), "{bad:#?}");
    let near = |p: &Pair, due: f64| {
        assert!(
            (p.gap_mm - due).abs() < 1e-6,
            "{} / {}: {} not {due}",
            p.a,
            p.b,
            p.gap_mm
        );
    };
    let (d, m) = (&b.digit, &b.mount);
    for (end, _) in ENDS {
        // The tip's room is a disc at the tip, square to the shaft.
        let turning = pair(r, Phase::Turning, "thanh", &format!("gối {end}"));
        near(turning, m.end);
        assert_eq!(turning.how, How::WholeRoom);
        for half in ["gối", "nắp gối"] {
            let bearing = pair(r, Phase::Turning, "trục", &format!("{half} {end}"));
            near(bearing, m.clearance);
            assert_eq!(bearing.verdict, Verdict::MeantContact);
        }
    }
    // The floor is nearer than the wall: 7 mm down against 5 + 1.6 mm across.
    let floor = d.tray.depth - d.reach();
    let wall = d.bar.width / 2.0 + d.tray.side - d.reach();
    near(pair(r, Phase::Turning, "thanh", "khung"), floor.min(wall));
    // Two bearings at one corner stand edge to edge across it, as far along one axis as along the
    // other.
    let corner = one_bar::report::corner(&b);
    let two = r
        .pairs
        .iter()
        .filter(|p| p.phase == Phase::Standing && p.a.starts_with("gối") && p.b.starts_with("gối"));
    let least = two.map(|p| p.gap_mm).fold(f64::INFINITY, f64::min);
    let across = corner * 2.0f64.sqrt();
    assert!((least - across).abs() < 1e-6, "{least} not {across}");
    assert!((corner - 0.5).abs() < 1e-12);
}

#[test]
fn contact_is_told_apart_by_what_was_meant_and_not_by_the_gap() {
    // No clearance: the shaft lies on its bore, which is meant. No end gap: the tip lies on the
    // bearing, which is not. Both are contact with nothing shared.
    let (_, r) = with(|b| b.mount.clearance = 0.0);
    let p = pair(&r, Phase::Turning, "trục", "gối phải");
    assert_eq!((p.gap_mm, p.verdict), (0.0, Verdict::MeantContact));
    assert!(p.shared_mm3.is_none());
    assert!(r.nominally_clear(), "{:#?}", r.wrong().collect::<Vec<_>>());

    let (_, r) = with(|b| b.mount.end = 0.0);
    let p = pair(&r, Phase::Turning, "thanh", "gối phải");
    assert_eq!((p.gap_mm, p.verdict), (0.0, Verdict::StrayContact));
    let slides = Through::Slide { from_degrees: 0.0 };
    assert_eq!(p.followed[0].turned.through, slides);
    let out = pair(&r, Phase::TakingOut, "thanh, nhấc ra", "gối phải");
    assert_eq!(out.verdict, Verdict::StrayContact);
}

#[test]
fn a_floor_too_near_is_met_at_the_angle_the_figures_say() {
    let depth = 5.0;
    let (b, r) = with(|b| b.digit.tray.depth = depth);
    let p = pair(&r, Phase::Turning, "thanh", "khung");
    assert_eq!((p.how, p.verdict), (How::Followed, Verdict::Collision));
    // The corner at (w/2, t/2) from the axis is down by w/2 sin a + t/2 cos a.
    let lean = (b.digit.bar.thickness / b.digit.bar.width).atan();
    let due = ((depth / b.digit.reach()).asin() - lean).to_degrees();
    let Through::Meet {
        free_to_degrees,
        met_at_degrees,
    } = p.followed[0].turned.through
    else {
        panic!("{p:?}")
    };
    assert!((28.0..28.2).contains(&due), "{due}");
    assert!(
        free_to_degrees <= due && due <= met_at_degrees,
        "{due}: {p:?}"
    );
    assert!(met_at_degrees - free_to_degrees < 0.1, "{p:?}");
}

#[test]
fn bearings_too_wide_for_the_corner_run_into_each_other() {
    let (b, r) = with(|b| b.mount.wall = 1.5);
    assert!(one_bar::report::corner(&b) < 0.0);
    let hit = |p: &&Pair| p.phase == Phase::Standing && p.verdict == Verdict::Collision;
    let all: Vec<&Pair> = r.pairs.iter().filter(hit).collect();
    // One corner for each of the two neighbours, and each half against its like.
    assert_eq!(all.len(), 4, "{all:#?}");
    // Each is past the other by the same length along both axes: they share a square column.
    let over = -one_bar::report::corner(&b);
    let low = all
        .iter()
        .find(|p| p.a.starts_with("gối"))
        .expect("the lower halves");
    let due = over * over * b.digit.tray.depth;
    let is = low.shared_mm3.expect("shared");
    assert!((is / due - 1.0).abs() < 1e-6, "{is} not {due}");
}

#[test]
fn play_that_could_close_a_gap_is_no_clear_gap() {
    let (b, r) = with(|b| {
        b.mount.end = 0.2;
        b.mount.clearance = 0.3;
        b.mount.wall = 0.5;
    });
    let p = pair(&r, Phase::Turning, "thanh", "gối phải");
    assert!(b.play() > b.mount.end);
    // It is nearer than the rule too, which is said first.
    assert!(!p.verdict.ok(), "{p:?}");
    assert_eq!(p.gap_after_play_mm, Some(0.0));
    let (b, r) = with(|b| {
        b.mount.end = 0.2;
        b.mount.clearance = 0.3;
        b.mount.wall = 0.5;
        b.digit.rules.min_gap = 0.1;
    });
    let p = pair(&r, Phase::Turning, "thanh", "gối phải");
    assert_eq!(p.verdict, Verdict::WithinPlay, "{p:?} {}", b.play());
}

#[test]
fn the_middle_bar_has_four_neighbours_and_an_upright_one_is_tried_as_well() {
    assert_eq!(neighbours(6), [1, 2, 4, 5]);
    assert_eq!(neighbours(0), [1, 5]);
    for id in ["g", "b"] {
        let (_, r) = with(|b| b.segment = id.into());
        assert!(
            r.nominally_clear(),
            "{id}: {:#?}",
            r.wrong().collect::<Vec<_>>()
        );
    }
}

/// Rooms that meet say nothing yet: the turn itself is followed.
#[test]
fn two_bars_whose_rooms_meet_are_followed_through_all_four_ways() {
    let (_, r) = with(|b| {
        b.digit.bar.gap = 2.0;
        b.mount.end = 0.2;
        b.mount.bearing = 0.4;
        b.mount.wall = 0.3;
        b.digit.rules.min_gap = 0.0;
    });
    let p = pair(&r, Phase::Turning, "thanh", "thanh b");
    assert_eq!((p.how, p.followed.len()), (How::Followed, 4));
    // Every angle tried by itself, a degree apart, agrees with what was followed.
    let (b, ctx) = (
        {
            let mut b = Bench::start();
            b.digit.bar.gap = 2.0;
            b
        },
        Ctx::new(),
    );
    let bar = Body::new(first().made.unit.bar.as_ref().clone()).expect("a body");
    for f in &p.followed {
        let way = f.way.expect("a way");
        let first_hit = (0..=180).map(f64::from).find(|t| {
            let [s, u] = way.angles(*t);
            let rel = beside(&b, 1, u).then(&beside(&b, 0, s).inverse());
            let is = ctx::overlap::meeting(&ctx, &bar, &bar, &rel).expect("a meeting");
            matches!(is, Meeting::Shared(_))
        });
        match (&f.turned.through, first_hit) {
            (Through::Meet { met_at_degrees, .. }, Some(t)) => {
                assert!((t - 1.0..=t).contains(met_at_degrees), "{way:?}: {t} {f:?}");
            }
            (Through::Free { .. } | Through::Close { .. }, None) => {}
            (
                Through::Meet {
                    met_at_degrees,
                    free_to_degrees,
                },
                None,
            ) => {
                // Between two whole degrees: then it must be a short one.
                assert!(met_at_degrees > free_to_degrees, "{f:?}");
            }
            (is, hit) => panic!("{way:?}: {is:?}, by the degree {hit:?}"),
        }
    }
}

/// A gap that never closes is proven at every angle, one that is less than asked is said to be, and
/// one thin enough to slip between coarse angles is found.
#[test]
fn following_a_turn_leaves_no_angle_out() {
    let ctx = Ctx::new();
    let bar = Body::new(first().made.unit.bar.as_ref().clone()).expect("a body");
    let b = Bench::start();
    let reach = b.digit.reach();
    let turn = |t| beside(&b, 0, t);
    // A pin along the shaft's direction beside the bar, thin enough to be met for a moment only.
    let pin = |away: f64, r: f64| {
        let at = Frame::new(Vec3::new(-2.0, away, 0.0), Vec3::X, Vec3::Y).expect("a frame");
        Body::new(ctx::primitive::cylinder(&ctx, &at, r, 4.0, "pin").expect("a pin"))
            .expect("a body")
    };
    let go = |pin: &Body, asked: f64| {
        let place = |t| [turn(t), Transform::IDENTITY];
        through(&ctx, [&bar, pin], 180.0, reach, asked, place).expect("a turn")
    };
    let clear = go(&pin(reach + 1.1, 0.1), 0.5);
    let Through::Free { proven_mm } = clear.through else {
        panic!("{clear:?}")
    };
    assert!((proven_mm - (0.5 - SLACK)).abs() < 1e-12);
    assert!(clear.least_mm >= 1.0 - 1e-6, "{clear:?}");
    let near = go(&pin(reach + 0.4, 0.1), 0.5);
    assert!(matches!(near.through, Through::Close { .. }), "{near:?}");
    // The corner reaches the pin only within a few degrees of its own lean, 30.96°.
    let hit = go(&pin(reach + 0.05, 0.1), 0.5);
    let Through::Meet { met_at_degrees, .. } = hit.through else {
        panic!("{hit:?}")
    };
    let lean = (3.0f64 / 5.0).atan().to_degrees();
    assert!((lean - 12.0..lean).contains(&met_at_degrees), "{hit:?}");
}

#[test]
fn the_file_reads_back_as_the_five_solids_and_no_other_file_does() {
    let (b, r, ctx) = (Bench::start(), first(), Ctx::new());
    let u = &r.made.unit;
    let text = one_bar::step::write(&ctx, &b, u).expect("a file");
    let back = one_bar::step::verify(&ctx, text.as_bytes(), &b, u).expect("read back");
    assert_eq!(back.solids, 5);
    assert!(back.largest_deviation_mm < 1e-6);
    // The file of another clearance, and a file whose shaft is moved, are not this one's.
    let mut other = b.clone();
    other.mount.clearance = 0.15;
    let theirs = made(&ctx, &other).expect("solids");
    let text = one_bar::step::write(&ctx, &other, &theirs.unit).expect("a file");
    assert!(one_bar::step::verify(&ctx, text.as_bytes(), &b, u).is_err());
}

#[test]
fn solids_have_the_volumes_the_figures_give() {
    // By hand, for a shaft of 1.2 through a bar of 40 by 10 by 6: only the stubs past the tips
    // and what stands out beside the points is added.
    let (b, r) = (Bench::start(), first());
    let ctx = Ctx::new();
    let is = ctx::measure::volume(&ctx, &r.made.unit.piece).expect("a volume");
    let (radius, bar) = (0.6f64, 10.0 * 6.0 * 35.0);
    let shaft = PI * radius * radius * 2.0 * (20.0 + 0.5 + 1.2);
    let within = PI * radius * radius * (40.0 - 1.2) + 2.0 * radius.powi(3) * (PI - 4.0 / 3.0);
    assert!((is - (bar + shaft - within)).abs() < 1e-6, "{is}");
    assert!((b.piece_volume() - is).abs() < 1e-6);
    // Both ends alike: the bearing on the left is the one on the right, moved.
    let [l, r] = ENDS.map(|e| bearing_at(&b, e.1).t.x);
    assert_eq!(l, -r);
}

/// Whatever is written down as measured and seen, this trial never makes a mechanism of it: what a
/// drive, a stop and a fit would need has no place to be written.
#[test]
fn neither_a_changed_bit_nor_a_clear_trial_makes_a_mechanism() {
    let (mut b, r) = (Bench::start(), first());
    let back = one_bar::step::ReadBack {
        solids: 5,
        largest_deviation_mm: 0.0,
    };
    let plain = one_bar::report::json(&b, r, ("", &back), None);
    assert_eq!(plain["nominallyClear"], true);
    assert_eq!(plain["turn"]["coveredOnNominalSolids"], true);
    assert!(plain["turn"]["observedDegrees"].is_null());
    assert_eq!(plain["mayBeCalledMechanism"], false);

    for s in b.sizes() {
        let made_up = one_bar::spec::Measured {
            value_mm: s.drawn_mm,
            spread_mm: 0.01,
            with: "made up for a test".into(),
            part: "no part".into(),
            on: "never".into(),
        };
        b.measured.insert(s.path, made_up);
    }
    let all = one_bar::cycle::Tally {
        wanted: 4,
        seen_there: 4,
        ..Default::default()
    };
    let asked = |t| one_bar::report::json(&b, r, ("", &back), Some(t));
    let met = |v: &serde_json::Value, id: &str| {
        let gates = v["gates"].as_array().expect("gates");
        gates.iter().find(|g| g["id"] == id).expect("a gate")["met"] == true
    };
    let best = asked(all);
    assert!(
        ["nominal", "measured", "observed"]
            .iter()
            .all(|g| met(&best, g))
    );
    assert_eq!(best["mayBeCalledMechanism"], false);
    // Asked for and never looked at, or no turn asked for at all, is not seen.
    let unseen = one_bar::cycle::Tally {
        wanted: 4,
        seen_there: 3,
        not_observed: 1,
        ..Default::default()
    };
    assert!(!met(&asked(unseen), "observed"));
    assert!(!met(&asked(Default::default()), "observed"));
}
