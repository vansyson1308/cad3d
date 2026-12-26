//! What the scan says of whole ways, against what drawing-board geometry says.

mod common;
#[path = "common/solids.rs"]
mod solids;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use common::*;
use kinematics::scan::*;
use kinematics::solve::Solver;
use solids::*;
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
