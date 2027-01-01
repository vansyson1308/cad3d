//! The task of the round, from the table to solids and back to the way the tool goes, held against
//! the table by this test alone.

mod common;

use common::*;
use kinematics::wall;
use parametric::model::Model;
use parametric::sweep::{Limits as Time, status_name, sweep};
use serde_json::json;
use springrep::ctx::Ctx;
use springrep::math::{Frame, Vec3};

#[test]
fn the_tool_goes_the_way_that_is_wanted() {
    let rows = two_strokes();
    let m = made(&rows);
    let e = built(&m.model);
    let s = study(&e);
    assert_eq!(s.plan.mechanism.bodies.len(), 14);
    // The even grid, half open.
    let (mut most, mut sum) = ([0.0_f64; 2], 0.0);
    for k in 0..3600 {
        let [xy, z] = off(&rows, s, f64::from(k) / 10.0);
        most = [most[0].max(xy), most[1].max(z)];
        sum += xy * xy;
    }
    assert!((sum / 3600.0).sqrt() <= 0.05);
    // Every end of a segment with both its sides, and angles that are on no grid.
    let ends = rows.iter().flat_map(|r| [r.0 - 1e-7, r.0, r.0 + 1e-7]);
    let mut d = Dice::new(7);
    let odd: Vec<f64> = (0..200).map(|_| d.within(0.0, 360.0)).collect();
    for a in ends.chain(odd) {
        let [xy, z] = off(&rows, s, a);
        most = [most[0].max(xy), most[1].max(z)];
    }
    assert!(most[0] <= 0.1 && most[1] <= 0.05, "{most:?}");
    // It is in fact as good as its walls were drawn: a tenth of that would be told at once.
    assert!(most[0] < 0.005 && most[1] < 0.005, "{most:?}");
    // Round and round, forwards and backwards, it comes to the same place.
    for a in [0.0, 47.3, 200.0, 359.99] {
        let first = reached(s, a);
        for turn in [-2.0, 1.0, 3.0] {
            let there = reached(s, a + 360.0 * turn);
            let far = (0..3)
                .map(|k| (there[k] - first[k]).abs())
                .fold(0.0, f64::max);
            assert!(far < 1e-9, "{a}: {far}");
        }
    }
}

/// The roller's axis goes one way and the wall is another line, a roller's radius inside of it: no
/// place of the one may be taken for the other.
#[test]
fn the_wall_lies_a_rollers_radius_inside_the_way_of_its_axis() {
    let rows = two_strokes();
    let m = made(&rows);
    let e = built(&m.model);
    let radius = m
        .chosen
        .iter()
        .find(|c| c["id"] == "rollerRadiusMm")
        .and_then(|c| c["value"].as_f64())
        .unwrap();
    let base = m.chosen.iter().find(|c| c["id"] == "baseRadiusMm");
    let base = base.and_then(|c| c["value"].as_f64()).unwrap();
    for (axis, least) in [(0, -4.0), (1, -2.0), (2, 0.0)] {
        let part = e.part(&format!("cam_{}", ["x", "y", "z"][axis])).unwrap();
        let solid = part.body.as_ref().unwrap();
        let on = Frame::new(Vec3::new(0.0, 0.0, 3.0), Vec3::Z, Vec3::X).unwrap();
        let wall = wall::read(&Ctx::new(), solid, &on).unwrap();
        let mut most = 0.0_f64;
        for k in 0..7200 {
            let angle = f64::from(k) * 0.05;
            let far = base + wanted(&rows, angle)[axis] - least;
            let (sin, cos) = angle.to_radians().sin_cos();
            // The cam turns one way, so that as it sees it the roller goes round the other.
            let near = wall.nearest([far * cos, -far * sin]);
            most = most.max((near.off - radius).abs());
        }
        assert!(most < 0.002, "cam {axis}: {most}");
    }
}

#[test]
fn nothing_runs_into_anything_all_the_way_round() {
    let m = made(&two_strokes());
    let e = built(&m.model);
    let w = sweep(&Ctx::new(), &e, (0.0, 360.0), Time::default()).unwrap();
    assert!(
        w.is_whole() && w.is_continuous() && w.is_clean(),
        "{}",
        w.summary()
    );
    assert_eq!(status_name(w.verdict()), "contact");
    let touching = w
        .report
        .pairs
        .iter()
        .filter(|p| status_name(p.status) != "clear");
    let mut touching: Vec<_> = touching.map(|p| (w.body(p.a), w.body(p.b))).collect();
    touching.sort_unstable();
    let wanted = [
        ("cam_x", "roller_x"),
        ("cam_x", "shaft"),
        ("cam_y", "roller_y"),
        ("cam_y", "shaft"),
        ("cam_z", "roller_z"),
        ("cam_z", "shaft"),
        ("lift", "tool"),
        ("roller_x", "slide_x"),
        ("roller_y", "slide_y"),
        ("roller_z", "slide_z"),
    ];
    assert_eq!(touching, wanted);
    assert_eq!(w.report.pairs.len(), 14 * 13 / 2);
}

/// One cam turned on the shaft by ten degrees, all else as it was: it still goes round, and it no
/// longer goes the way that is wanted.
#[test]
fn one_cam_out_of_phase_takes_the_tool_elsewhere() {
    let rows = two_strokes();
    let m = made(&rows);
    for (axis, k) in [("x", 0), ("y", 0), ("z", 1)] {
        let mut v = m.model.value();
        v["parameters"][format!("phase_{axis}")]["value"] = json!(10);
        let e = parametric::review::examine(&Ctx::new(), &Model::read(&v).unwrap()).unwrap();
        let s = study(&e);
        assert!(s.is_solved(), "{axis}");
        let most = (0..720).map(|i| off(&rows, s, f64::from(i) / 2.0)[k]);
        let most = most.fold(0.0, f64::max);
        assert!(most > 0.5, "{axis}: {most}");
    }
}

/// How it goes hangs on the solids, the joints and nothing of the target.
#[test]
fn without_the_target_it_goes_as_before() {
    let rows = two_strokes();
    let m = made(&rows);
    let mut v = m.model.value();
    let o = v.as_object_mut().unwrap();
    assert!(o.remove("target").is_some());
    let bare = Model::read(&v).unwrap();
    let (with, without) = (built(&m.model), built(&bare));
    for k in 0..360 {
        let a = f64::from(k) + 0.31;
        assert_eq!(reached(study(&with), a), reached(study(&without), a));
    }
}

/// How wide the tool ends and where the sheet can lie is nobody's figure, and a pass to thousandths
/// says nothing of either: both are told among what is taken for granted, and are so in the solids.
#[test]
fn what_the_tool_ends_in_is_told() {
    let m = made(&two_strokes());
    let told = m.assumptions.iter().find(|a| a["id"] == "tool_end");
    let says = told
        .and_then(|a| a["says"].as_str())
        .expect("it is not told");
    let e = built(&m.model).report();
    let end = &m.model.value()["parts"]["tool"]["profiles"]["point"]["loops"]["edge"]["circle"];
    let wide = format!("đường kính {} mm", end["diameter"]);
    assert!(says.contains(&wide), "{wide}: {says}");
    let frame = e["occurrences"].as_array().expect("they stand somewhere");
    let frame = frame.iter().find(|o| o["id"] == "khung").expect("a frame");
    // The least height of the task is that of its strokes, 0.
    assert_eq!(frame["bboxMin"][2], json!(0.0), "{frame}");
    assert!(says.contains("Mặt dưới của đế ngang với chỗ thấp nhất"));
}
