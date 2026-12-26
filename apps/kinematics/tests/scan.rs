//! What the scan says of whole ways, against what drawing-board geometry says.

mod common;
#[path = "common/solids.rs"]
mod solids;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use common::*;
use kinematics::mechanism::Kind;
use kinematics::scan::*;
use kinematics::solve::Solver;
use solids::*;
use springrep::boolean::{difference, union};
use springrep::ctx::Ctx;

fn run(solver: &Solver, solids: &[Solid], contacts: &[Contact], s: &Settings) -> Report {
    scan(&Ctx::new(), solver, solids, contacts, s).unwrap()
}

/// The angle, degrees, a body on a circle of `r` has to turn by for its middle to be `far` from
/// where it was.
fn turn_for(far: f64, r: f64) -> f64 {
    2.0 * (far / (2.0 * r)).asin().to_degrees()
}

const ORBIT: f64 = 100.0;

/// A bar of radius 0.5 on a circle of 100 from 0 to 5 degrees, and one of `radius` that stands at
/// `(far, deg)`.
fn passing(far: f64, deg: f64, radius: f64, z: [f64; 2]) -> Report {
    let solver = Solver::new(turning(0.0), 0.0, 5.0).unwrap();
    let (s, c) = deg.to_radians().sin_cos();
    let solids = [
        some(bar(far * c, far * s, radius, z)),
        some(bar(ORBIT, 0.0, 0.5, [0.0, 5.0])),
    ];
    run(&solver, &solids, &[], &Settings::over(0.0, 5.0))
}

#[test]
fn a_bar_that_is_only_met_on_the_way_is_found() {
    // Both ends of the way are clear in every one of these.
    for (deg, radius) in [
        (2.5, 0.5),
        (1.337, 0.5),
        (3.91, 0.5),
        (4.4, 0.5),
        (0.61, 0.5),
        (2.719, 0.01),
    ] {
        let r = passing(ORBIT, deg, radius, [1.0, 7.0]);
        let p = r.pair(0, 1).unwrap();
        assert_eq!(p.status, Status::Overlap, "{deg}: {p:?}");
        assert_eq!(p.overlaps.len(), 1, "{deg}: {p:?}");
        let half = turn_for(0.5 + radius, ORBIT);
        let (first, last) = (deg - half, deg + half);
        let o = &p.overlaps[0];
        assert!(o.witness > first && o.witness < last, "{deg}: {o:?}");
        assert!(o.shared_mm3 > 0.0);
        // The exact shapes call a sliver of a billionth of a mm³ touching.
        assert!(
            o.first.0 <= first && first <= o.first.1,
            "{deg}: {o:?}, {first}"
        );
        assert!(o.last.0 <= last && last <= o.last.1, "{deg}: {o:?}, {last}");
        assert!(o.first.1 - o.first.0 < 2e-3, "{deg}: {o:?}");
        assert!(o.last.1 - o.last.0 < 2e-3, "{deg}: {o:?}");
        assert_eq!(r.coverage, Coverage::Continuous, "{deg}: {p:?}");
        assert_eq!(p.pieces.first().unwrap().from, 0.0);
        assert_eq!(p.pieces.last().unwrap().to, 5.0);
    }
}

#[test]
fn a_bar_that_is_missed_by_little_is_clear() {
    for deg in [2.5, 1.93] {
        let r = passing(ORBIT + 1.01, deg, 0.5, [0.0, 5.0]);
        let p = r.pair(0, 1).unwrap();
        assert_eq!(p.status, Status::Clear, "{p:?}");
        assert_eq!(r.coverage, Coverage::Continuous);
        let (least, seen) = (p.at_least.unwrap(), p.seen.unwrap());
        assert!(least <= 0.01 && least > 0.008, "{p:?}");
        assert!(seen.mm >= 0.01 - 1e-9 && seen.mm < 0.0112, "{p:?}");
        assert!((seen.at - deg).abs() < 0.1, "{p:?}");
    }
}

#[test]
fn a_bar_that_is_met_by_a_thousandth_is_found() {
    for deg in [2.5, 3.2071] {
        let r = passing(ORBIT + 0.999, deg, 0.5, [0.0, 5.0]);
        let p = r.pair(0, 1).unwrap();
        assert_eq!(p.status, Status::Overlap, "{p:?}");
        // The law of cosines with the two orbits and a distance of 1.
        let (a, b) = (ORBIT, ORBIT + 0.999);
        let half = ((a * a + b * b - 1.0) / (2.0 * a * b)).acos().to_degrees();
        let o = &p.overlaps[0];
        assert!((o.witness - deg).abs() < half, "{o:?}");
        assert!(o.first.0 <= deg - half && deg - half <= o.first.1, "{o:?}");
        assert!(o.last.0 <= deg + half && deg + half <= o.last.1, "{o:?}");
    }
}

#[test]
fn a_bar_that_is_just_touched_is_neither_clear_nor_an_overlap() {
    for deg in [2.5, 1.117] {
        let r = passing(ORBIT + 1.0, deg, 0.5, [0.0, 5.0]);
        let p = r.pair(0, 1).unwrap();
        assert!(
            matches!(p.status, Status::Touching | Status::Inconclusive),
            "{p:?}"
        );
        assert_eq!(r.coverage, Coverage::Partial);
        assert!(p.unsettled > 0 && p.unsettled_degrees < 0.02, "{p:?}");
    }
}

#[test]
fn bars_at_other_heights_are_clear_at_once() {
    let r = passing(ORBIT, 2.5, 0.5, [5.25, 9.0]);
    let p = r.pair(0, 1).unwrap();
    assert_eq!(p.status, Status::Clear, "{p:?}");
    assert!((p.at_least.unwrap() - 0.25).abs() < 1e-7, "{p:?}");
    assert!(p.methods.contains(&Method::Unchanging));
    assert_eq!(p.effort.intervals, 1, "{p:?}");
}

/// The bar that is met on the way, with other settings.
fn met(s: &Settings, ctx: &Ctx) -> Result<Report, Stopped> {
    let solver = Solver::new(turning(0.0), 0.0, 5.0).unwrap();
    let (y, x) = 2.7_f64.to_radians().sin_cos();
    let solids = [
        some(bar(ORBIT * x, ORBIT * y, 0.5, [1.0, 7.0])),
        some(bar(ORBIT, 0.0, 0.5, [0.0, 5.0])),
    ];
    scan(ctx, &solver, &solids, &[], s)
}

#[test]
fn a_budget_that_runs_out_leaves_a_report_of_what_is_left() {
    let whole = met(&Settings::over(0.0, 5.0), &Ctx::new()).unwrap();
    assert_eq!(whole.coverage, Coverage::Continuous);
    type Set = fn(&mut Settings);
    let budgets: [(Budget, Set); 3] = [
        (Budget::KernelCalls, |s| s.kernel_calls = 1),
        (Budget::NodeVisits, |s| s.node_visits = 50),
        (Budget::WallTime, |s| s.wall_time = Some(Duration::ZERO)),
    ];
    for (budget, set) in budgets {
        let mut s = Settings::over(0.0, 5.0);
        set(&mut s);
        let r = met(&s, &Ctx::new()).unwrap();
        assert_eq!(r.coverage, Coverage::Partial, "{budget:?}");
        let p = r.pair(0, 1).unwrap();
        assert_ne!(p.status, Status::Clear, "{budget:?}");
        let why = State::Unsettled(Why::Budget(budget));
        let left = p.pieces.iter().filter(|p| p.state == why);
        let long: f64 = left.map(|p| p.to - p.from).sum();
        assert!(long > 0.0 && long <= r.unsettled_degrees, "{p:?}");
        // The piece in which they meet is one of those that are told of.
        let at = p.pieces.iter().find(|p| p.from <= 2.7 && p.to >= 2.7);
        assert!(!matches!(at.unwrap().state, State::Clear { .. }), "{p:?}");
    }
}

#[test]
fn a_scan_that_is_canceled_leaves_none() {
    let ctx = Ctx::new();
    ctx.cancel();
    let got = met(&Settings::over(0.0, 5.0), &ctx);
    assert_eq!(got, Err(Stopped::Canceled));
}

#[test]
fn progress_never_falls_and_ends_whole() {
    let told = Arc::new(AtomicU32::new(0));
    let mut s = Settings::over(0.0, 5.0);
    s.progress = Some(told.clone());
    let over = AtomicBool::new(false);
    let all = std::thread::scope(|scope| {
        let watch = scope.spawn(|| {
            let mut all = vec![told.load(Ordering::Relaxed)];
            while !over.load(Ordering::Relaxed) {
                all.push(told.load(Ordering::Relaxed));
            }
            all
        });
        let report = met(&s, &Ctx::new());
        over.store(true, Ordering::Relaxed);
        report.unwrap();
        watch.join().unwrap()
    });
    assert!(all.is_sorted());
    assert_eq!(told.load(Ordering::Relaxed), WHOLE);
}

#[test]
fn what_makes_no_sense_is_refused() {
    let solver = Solver::new(turning(0.0), 0.0, 5.0).unwrap();
    let bars = [some(bar(9.0, 0.0, 1.0, [0.0, 1.0])), None];
    let ask = |solids: &[Solid], contacts: &[Contact], s: &Settings| {
        let got = scan(&Ctx::new(), &solver, solids, contacts, s);
        matches!(got, Err(Stopped::Wrong(_)))
    };
    let good = Settings::over(0.0, 5.0);
    assert!(!ask(&bars, &[], &good));
    assert!(ask(&bars[..1], &[], &good));
    assert!(ask(&bars, &[], &Settings::over(0.0, 6.0)));
    assert!(ask(&bars, &[], &Settings::over(3.0, 3.0)));
    let on = |on: usize, depth: f64| [round_pin(0, 1, on, 9.0, 2.0, depth)];
    assert!(!ask(&bars, &on(1, 0.0), &good));
    assert!(ask(&bars, &on(2, 0.0), &good));
    assert!(ask(&bars, &on(1, -1.0), &good));
}
/// A wheel with a pin of 6 mm, 12 mm out, in the slot of a slide that goes along x.
fn pin_in_slot(plate: springrep::topo::Brep, contacts: &[Contact]) -> Report {
    let m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    let solver = Solver::new(m, 0.0, 360.0).unwrap();
    let solids = [None, some(wheel(12.0, 3.0)), some(plate), None];
    run(&solver, &solids, contacts, &Settings::over(0.0, 360.0))
}

#[test]
fn a_pin_with_play_goes_round_clear() {
    let r = pin_in_slot(plate_across(30.0, 6.2), &[]);
    let p = r.pair(WHEEL, ACROSS).unwrap();
    assert_eq!(p.status, Status::Clear, "{p:?}");
    assert_eq!(r.coverage, Coverage::Continuous);
    let least = p.at_least.unwrap();
    assert!(least <= 0.1 && least > 0.085, "{least}");
    assert!((p.seen.unwrap().mm - 0.1).abs() < 1e-6);
    assert_eq!(p.pieces.len(), 1);
}

#[test]
fn a_pin_that_fills_its_slot_is_a_contact_where_that_was_told_of() {
    let depth = 0.02;
    for on in [WHEEL, ACROSS] {
        // On the slide the region is all of the slot.
        let (x, radius) = if on == WHEEL {
            (12.0, 4.0)
        } else {
            (0.0, 25.0)
        };
        let told = round_pin(WHEEL, ACROSS, on, x, radius, depth);
        let r = pin_in_slot(plate_across(30.0, 6.0), &[told]);
        let p = r.pair(WHEEL, ACROSS).unwrap();
        assert_eq!(p.status, Status::Contact, "{p:?}");
        assert_eq!(r.coverage, Coverage::Continuous);
        assert!(p.depth.unwrap() <= depth, "{p:?}");
    }
}

#[test]
fn a_pin_that_fills_its_slot_is_not_clear_where_nothing_was_told() {
    let r = pin_in_slot(plate_across(30.0, 6.0), &[]);
    let p = r.pair(WHEEL, ACROSS).unwrap();
    assert!(
        matches!(p.status, Status::Touching | Status::Inconclusive),
        "{p:?}"
    );
    assert_eq!(r.coverage, Coverage::Partial);
    assert!(p.touches.is_some());
}

#[test]
fn a_slot_that_is_too_short_is_run_into() {
    // The pin's middle goes as far as 12 along the slot, whose round end is about 10: 2 too far,
    // less the play of 0.1.
    let r = pin_in_slot(plate_across(20.0, 6.2), &[]);
    let p = r.pair(WHEEL, ACROSS).unwrap();
    assert_eq!(p.status, Status::Overlap, "{p:?}");
    assert_eq!(r.coverage, Coverage::Continuous, "{p:?}");
    let at = (10.1_f64 / 12.0).asin().to_degrees();
    let want = [(at, 180.0 - at), (180.0 + at, 360.0 - at)];
    assert_eq!(p.overlaps.len(), 2, "{p:?}");
    for (o, (first, last)) in p.overlaps.iter().zip(want) {
        assert!(o.first.0 <= first && first <= o.first.1, "{o:?} {first}");
        assert!(o.last.0 <= last && last <= o.last.1, "{o:?} {last}");
        assert!(
            o.first.1 - o.first.0 < 0.01 && o.last.1 - o.last.0 < 0.01,
            "{o:?}"
        );
    }
}

#[test]
fn a_contact_that_was_told_of_hides_nothing_elsewhere_on_the_pair() {
    // A second bar on the wheel, 22 out on the other side: in the slide's axes it is 34·cos in x and
    // 22·sin in y, where the slide is solid. It meets the slide's side, 10 out, a radius early.
    let disc = bar(0.0, 0.0, 26.0, [-6.0, -1.0]);
    let both = [
        bar(12.0, 0.0, 3.0, [-2.0, 5.0]),
        bar(-22.0, 0.0, 1.0, [-2.0, 5.0]),
    ];
    let wheel = both.iter().fold(disc, |w, p| union(&w, p).unwrap());
    let m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    let solver = Solver::new(m, 0.0, 360.0).unwrap();
    let solids = [None, some(wheel), some(plate_across(30.0, 6.0)), None];
    let told = round_pin(WHEEL, ACROSS, WHEEL, 12.0, 4.0, 0.02);
    let r = run(&solver, &solids, &[told], &Settings::over(0.0, 360.0));
    let p = r.pair(WHEEL, ACROSS).unwrap();
    assert_eq!(p.status, Status::Overlap, "{p:?}");
    assert!(p.depth.unwrap() <= 0.02);
    let at = (11.0_f64 / 34.0).acos().to_degrees();
    let want = [(at, 180.0 - at), (180.0 + at, 360.0 - at)];
    assert_eq!(p.overlaps.len(), 2, "{p:?}");
    for (o, (first, last)) in p.overlaps.iter().zip(want) {
        assert!(o.first.0 <= first && first <= o.first.1, "{o:?} {first}");
        assert!(o.last.0 <= last && last <= o.last.1, "{o:?} {last}");
        assert!(
            o.first.1 - o.first.0 < 0.01 && o.last.1 - o.last.0 < 0.01,
            "{o:?}"
        );
    }
}

#[test]
fn a_body_inside_another_is_told_from_one_in_its_hollow() {
    let solver = Solver::new(turning(0.0), 0.0, 5.0).unwrap();
    let pin = || some(bar(ORBIT, 0.0, 0.5, [1.0, 4.0]));
    let whole = block([90.0, -10.0, 0.0], [110.0, 20.0, 5.0]);
    let hollow = difference(&whole, &block([98.0, -3.0, 0.5], [102.0, 12.0, 4.5])).unwrap();
    let s = Settings::over(0.0, 5.0);
    let r = run(&solver, &[some(hollow), pin()], &[], &s);
    let p = r.pair(0, 1).unwrap();
    assert_eq!(p.status, Status::Clear, "{p:?}");
    assert!((p.seen.unwrap().mm - 0.5).abs() < 1e-6, "{p:?}");
    // The surfaces never meet here either.
    let r = run(&solver, &[some(whole), pin()], &[], &s);
    let p = r.pair(0, 1).unwrap();
    assert_eq!(p.status, Status::Overlap, "{p:?}");
    let o = &p.overlaps[0];
    assert_eq!((o.first, o.last), ((0.0, 0.0), (5.0, 5.0)));
    let volume = std::f64::consts::PI * 0.25 * 3.0;
    assert!((o.shared_mm3 - volume).abs() < 1e-6 * volume, "{o:?}");
}

#[test]
fn a_way_the_mechanism_does_not_go_is_told_of() {
    // A crank of 30 and a rod of 20: they reach as far as the crank's end is 20 above the slide.
    let end = (20.0_f64 / 30.0).asin().to_degrees();
    let solver = Solver::new(slider_crank(30.0, 20.0, 0.0, 0.0), 0.0, 90.0).unwrap();
    let solids = [
        None,
        some(block([0.0, -2.0, 0.0], [25.0, 2.0, 2.0])),
        None,
        some(block([5.0, -5.0, 0.0], [15.0, 5.0, 2.0])),
    ];
    let r = run(&solver, &solids, &[], &Settings::over(0.0, 90.0));
    assert_eq!(r.coverage, Coverage::Partial);
    assert_eq!(r.no_pose.len(), 1, "{:?}", r.no_pose);
    let (from, to) = r.no_pose[0];
    assert!(
        from <= end && end - from < 0.1 && to == 90.0,
        "{from} {end}"
    );
    assert!(r.ends.is_some());
    let p = r.pair(1, 3).unwrap();
    assert_eq!(p.status, Status::Inconclusive, "{p:?}");
    assert_eq!(p.pieces.len(), 2, "{p:?}");
    assert!(matches!(p.pieces[0].state, State::Clear { .. }));
    assert_eq!(p.pieces[1].state, State::Unsettled(Why::NoPose));
    assert_eq!((p.pieces[1].from, p.pieces[1].to), (from, to));
}

#[test]
fn bounds_of_joints_are_kept_or_the_first_angle_past_one_is_told() {
    // The slide goes by 12·cos of the angle, from 90 degrees on.
    let bounds = |min: f64, max: f64| {
        let mut m = two_slides([(12.0, 90.0), (8.0, 30.0)], 0.0);
        (m.joints[1].min, m.joints[1].max) = (Some(min), Some(max));
        let solver = Solver::new(m, 0.0, 360.0).unwrap();
        let r = run(
            &solver,
            &[None, None, None, None],
            &[],
            &Settings::over(0.0, 360.0),
        );
        assert_eq!(r.joints[0].bounds, Bounds::Free);
        r.joints[1].clone()
    };
    let within = bounds(-12.0, 12.0);
    assert_eq!(within.bounds, Bounds::Within);
    let all = within.values.unwrap();
    assert!(
        all.lo <= -12.0 && all.hi >= 12.0 && all.hi < 13.0,
        "{all:?}"
    );
    let Bounds::Past { first, at, value } = bounds(-11.0, 12.0).bounds else {
        panic!("it goes to -12")
    };
    let want = (11.0_f64 / 12.0).asin().to_degrees();
    assert!(
        first.0 <= want + 1e-9 && want <= first.1 + 1e-9,
        "{first:?} {want}"
    );
    assert!(first.1 - first.0 < 1e-3);
    assert!((at - 90.0).abs() < 3.0 && value < -11.98, "{at} {value}");
}

/// Sixteen bars on the ground and sixteen on an arm: the one lot at 102 from the axis, but for one
/// that stands at 100 like the other lot.
fn many() -> (Solver, Vec<Solid>, Vec<(f64, f64, bool)>) {
    let mut m = turning(0.0);
    let pin = some(bar(0.0, 0.0, 0.5, [0.0, 5.0]));
    let mut solids = vec![None, None];
    let mut at = vec![(0.0, 0.0, false), (0.0, 0.0, true)];
    for k in 0..32 {
        let moves = k % 2 == 1;
        let far = if moves || k == 6 { 100.0 } else { 102.0 };
        // None is met right at an end.
        let deg = 11.0 * f64::from(k) + if moves { 0.0 } else { 3.7 };
        let (s, c) = f64::to_radians(deg).sin_cos();
        m.bodies
            .push(body(&format!("bar_{k}"), put(far * c, far * s, 0.0), false));
        let n = m.bodies.len() - 1;
        let on = usize::from(moves);
        let place = frame(
            v(far * c, far * s, 0.0),
            springrep::math::Vec3::Z,
            springrep::math::Vec3::X,
        );
        m.joints.push(joint(
            &format!("fix_{k}"),
            Kind::Fixed,
            (on, place),
            (n, springrep::math::Frame::WORLD),
        ));
        solids.push(pin.clone());
        at.push((far, deg, moves));
    }
    (Solver::new(m, 0.0, 40.0).unwrap(), solids, at)
}

#[test]
fn every_pair_of_many_bodies_is_told_of() {
    let (solver, solids, at) = many();
    let r = run(&solver, &solids, &[], &Settings::over(0.0, 40.0));
    assert_eq!(r.pairs.len(), 32 * 31 / 2);
    assert_eq!(r.without_solid, [0, 1]);
    assert_eq!(r.coverage, Coverage::Continuous);
    let mut met = 0;
    for p in &r.pairs {
        let ((a, x, u), (b, y, w)) = (at[p.a], at[p.b]);
        // How far one is ahead of the other, at both ends of the way, and where it is least.
        let ahead = y - x;
        let turned = match (u, w) {
            (false, true) => 40.0,
            (true, false) => -40.0,
            _ => 0.0,
        };
        let ends = [ahead, ahead + turned];
        let nearest = |full: f64| {
            let e = ends.map(|e| e - full);
            if e[0] * e[1] <= 0.0 {
                0.0
            } else {
                e[0].abs().min(e[1].abs())
            }
        };
        let off = [-360.0, 0.0, 360.0]
            .map(nearest)
            .into_iter()
            .fold(180.0, f64::min);
        let (a, b): (f64, f64) = (a, b);
        let far = (a * a + b * b - 2.0 * a * b * f64::to_radians(off).cos()).sqrt() - 1.0;
        if far < 0.0 {
            met += 1;
            assert_eq!(p.status, Status::Overlap, "{p:?}");
        } else {
            assert_eq!(p.status, Status::Clear, "{p:?}");
            let least = p.at_least.unwrap();
            assert!(
                least <= far + 1e-9 && least > 0.85 * far.min(1.0),
                "{far} {p:?}"
            );
        }
    }
    assert!(met > 0);
}

#[test]
fn threads_and_repeats_change_nothing() {
    let (solver, solids, _) = many();
    let mut s = Settings::over(0.0, 40.0);
    // With a budget that does not last for all.
    for calls in [20_000, 50] {
        s.kernel_calls = calls;
        s.threads = 4;
        let first = run(&solver, &solids, &[], &s).untimed();
        assert_eq!(first.coverage == Coverage::Continuous, calls > 50);
        assert_eq!(run(&solver, &solids, &[], &s).untimed(), first);
        s.threads = 1;
        assert_eq!(run(&solver, &solids, &[], &s).untimed(), first);
    }
}

#[test]
fn two_slides_and_their_rails_go_round() {
    let solver = Solver::new(two_slides(PINS, 0.0), 0.0, 360.0).unwrap();
    let solids = two_slides_solids(0.1, 0.0, 0.05);
    let (y, x) = PINS[1].1.to_radians().sin_cos();
    let mut told = round_pin(WHEEL, UPWARD, WHEEL, 0.0, 3.5, 0.02);
    told.region.origin = v(8.0 * x, 8.0 * y, 0.0);
    (told.region.from, told.region.to) = (-12.5, -6.5);
    let r = run(&solver, &solids, &[told], &Settings::over(0.0, 360.0));
    assert_eq!(r.coverage, Coverage::Continuous);
    let is = |a: usize, b: usize| r.pair(a, b).unwrap();
    let clear = |a: usize, b: usize, mm: f64| {
        let p = is(a, b);
        assert_eq!(p.status, Status::Clear, "{p:?}");
        let least = p.at_least.unwrap();
        assert!(least <= mm + 1e-9 && least > 0.85 * mm, "{p:?}");
    };
    clear(BASE, WHEEL, 0.05);
    clear(BASE, ACROSS, 0.05);
    clear(WHEEL, ACROSS, 0.1);
    clear(ACROSS, UPWARD, 1.0);
    // Flat on flat: they slide on each other all the way, and that nothing is shared is proved.
    let p = is(BASE, UPWARD);
    assert_eq!(p.status, Status::Touching, "{p:?}");
    assert!(p.touches.unwrap().1);
    assert_eq!(p.unsettled, 0);
    let p = is(WHEEL, UPWARD);
    assert_eq!(p.status, Status::Contact, "{p:?}");
    assert!(p.depth.unwrap() <= 0.02);
}
