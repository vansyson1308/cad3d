//! What the kernel itself does of what a model asks for, called straight: each figure expected here
//! is a closed form. What fails here is a limit of the kernel; what passes here and fails through a
//! model is a limit of the model.

use std::f64::consts::{PI, TAU};
use std::time::Instant;

use springrep::{
    boolean, check, distance,
    distance::Selection,
    math::{Frame, Transform, Vec2, Vec3},
    measure,
    overlap::{Meeting, between},
    profile::{NamedSegment, Profile},
    step::{self, Instance, Part},
    sweep,
    topo::Brep,
};

fn level(z: f64) -> Frame {
    Frame::new(Vec3::new(0.0, 0.0, z), Vec3::Z, Vec3::X).unwrap()
}

fn sound(b: &Brep) {
    assert!(check::check(b).is_empty(), "{:?}", check::check(b));
    assert!(check::self_crossings(b).is_empty());
}

fn near(is: f64, due: f64) {
    assert!((is / due - 1.0).abs() < 1e-9, "{is} {due}");
}

fn disc(at: Vec2, d: f64, from: f64, to: f64, name: &str) -> Brep {
    sweep::extrude(&Profile::circle(at, d), &level(from), to - from, name).unwrap()
}

fn around(c: Vec2, r: f64, degrees: f64) -> Vec2 {
    let a = degrees.to_radians();
    Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())
}

#[test]
fn five_sides_with_a_bore_and_a_ring_of_holes_beside_a_turned_ring_and_its_sleeves() {
    for (n, x, d) in [
        (5usize, -6.0, 20.0),
        (7, 4.0, 24.0),
        (4, 0.0, 16.0),
        (64, 0.0, 20.0),
    ] {
        let began = Instant::now();
        let c = Vec2::new(x, 3.0);
        let small = if n > 8 { 1.0 } else { 8.4 };
        let corners = [
            (-74.0, -50.0),
            (74.0, -50.0),
            (74.0, 38.0),
            (62.0, 50.0),
            (-74.0, 50.0),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        let base = sweep::extrude(
            &Profile::polygon(&corners, &["s", "e", "bevel", "n", "w"]),
            &level(0.0),
            8.0,
            "plate",
        )
        .unwrap();
        let ring = Profile::polygon(
            &[(0.0, 8.0), (38.0, 8.0), (38.0, 14.0), (0.0, 14.0)].map(|(x, y)| Vec2::new(x, y)),
            &["under", "rim", "top", "axis"],
        );
        let upright = Frame::new(Vec3::new(c.x, c.y, 0.0), -Vec3::Y, Vec3::X).unwrap();
        let flange = sweep::revolve(
            &ring,
            &upright,
            Vec3::new(c.x, c.y, 0.0),
            Vec3::Z,
            TAU,
            "ring",
        )
        .unwrap();
        near(measure::volume(&flange), PI * 38.0 * 38.0 * 6.0);
        let at: Vec<Vec2> = (0..n)
            .map(|k| around(c, 29.0, 13.0 + 360.0 * k as f64 / n as f64))
            .collect();
        let mut tools = vec![disc(c, d, -1.0, 15.0, "bore")];
        tools.extend(at.iter().map(|p| disc(*p, small, -1.0, 15.0, "bolt")));
        let all: Vec<&Brep> = tools.iter().collect();
        let bracket = boolean::difference_all(&base, &all).unwrap();
        let flange = boolean::difference_all(&flange, &all).unwrap();
        let s = PI * ((d / 2.0).powi(2) + n as f64 * (small / 2.0_f64).powi(2));
        near(measure::volume(&bracket), (14800.0 - 72.0 - s) * 8.0);
        near(measure::volume(&flange), (PI * 38.0 * 38.0 - s) * 6.0);
        for b in [&bracket, &flange] {
            sound(b);
            assert_eq!(b.solid_ids().count(), 1);
            assert_eq!(measure::betti(b)[1], n as u64 + 1);
        }
        let made = began.elapsed();
        assert_eq!(between(&bracket, &flange).unwrap(), Meeting::Touching);
        let touching = began.elapsed() - made;
        if n > 8 {
            println!("n {n}: built {made:?}, contact {touching:?}");
            continue;
        }
        let tube = Profile::circle(Vec2::ZERO, 8.0)
            .with_holes(Profile::circle(Vec2::ZERO, 4.0).loops)
            .normalized()
            .unwrap();
        let tube = sweep::extrude(&tube, &level(0.0), 14.0, "tube").unwrap();
        near(measure::volume(&tube), PI * 12.0 * 14.0);
        let t = Instant::now();
        for p in &at {
            let mut put = tube.clone();
            put.transform(&Transform::translation(Vec3::new(p.x, p.y, 0.0)));
            for b in [&bracket, &flange] {
                let Meeting::Apart(gap) = between(b, &put).unwrap() else {
                    panic!("a sleeve a hair smaller than its hole stands clear");
                };
                assert!((gap - 0.2).abs() < 1e-6, "{gap}");
            }
        }
        let clear = t.elapsed();
        let t = Instant::now();
        let mut put = tube.clone();
        put.transform(&Transform::translation(Vec3::new(
            at[0].x + 1.0,
            at[0].y,
            0.0,
        )));
        let Meeting::Shared(v) = between(&bracket, &put).unwrap() else {
            panic!("a sleeve 1 mm off runs into the plate");
        };
        // The part of a disc of radius r outside another of radius R whose middle is e away.
        let (r, big, e) = (4.0f64, 4.2f64, 1.0f64);
        let (p, q) = (
            (e * e + r * r - big * big) / (2.0 * e * r),
            (e * e + big * big - r * r) / (2.0 * e * big),
        );
        let lens = r * r * p.acos() + big * big * q.acos()
            - 0.5 * ((r + big - e) * (e + r - big) * (e - r + big) * (e + r + big)).sqrt();
        near(v, (PI * r * r - lens) * 8.0);
        println!(
            "n {n}: built {made:?}, contact {touching:?}, {} gaps {clear:?}, overlap {:?}",
            2 * n,
            t.elapsed()
        );
        let parts = [
            Part::new("bracket", &bracket, None),
            Part::new("flange", &flange, None),
            Part::new("sleeve", &tube, None),
        ];
        let names: Vec<String> = (1..=n).map(|k| format!("sleeve.{k}")).collect();
        let mut put = vec![
            Instance::new("bracket", 0, Transform::IDENTITY),
            Instance::new("flange", 1, Transform::IDENTITY),
        ];
        for (p, name) in at.iter().zip(&names) {
            put.push(Instance::new(
                name,
                2,
                Transform::translation(Vec3::new(p.x, p.y, 0.0)),
            ));
        }
        let t = Instant::now();
        let text = step::write_assembly("stand", &parts, &put).unwrap();
        assert_eq!(text.matches("MANIFOLD_SOLID_BREP").count(), 3);
        assert_eq!(
            text.matches("NEXT_ASSEMBLY_USAGE_OCCURRENCE").count(),
            n + 2
        );
        let read = step::read(text.as_bytes(), "in").unwrap();
        assert!(read.rejected.is_empty() && read.healed.is_empty());
        assert_eq!(read.bodies.len(), n + 2);
        let room = measure::bbox(&read.brep);
        assert!((room.max - Vec3::new(74.0, 50.0, 14.0)).norm() < 1e-6);
        assert!((room.min - Vec3::new(-74.0, -50.0, 0.0)).norm() < 1e-6);
        println!(
            "n {n}: {} bytes written and read in {:?}",
            text.len(),
            t.elapsed()
        );
        if let Ok(dir) = std::env::var("KERNEL_OUT") {
            std::fs::write(format!("{dir}/stand-{n}.step"), &text).unwrap();
        }
    }
}

#[test]
fn a_loop_of_lines_and_arcs() {
    // A slot: two half circles of radius 5 joined by straight sides 30 long.
    let line = |a: (f64, f64), b: (f64, f64)| {
        NamedSegment::line(Vec2::new(a.0, a.1), Vec2::new(b.0, b.1), "side")
    };
    let slot = Profile::outline(vec![
        line((-15.0, -5.0), (15.0, -5.0)),
        NamedSegment::arc(Vec2::new(15.0, 0.0), 5.0, -PI / 2.0, PI, "end"),
        line((15.0, 5.0), (-15.0, 5.0)),
        NamedSegment::arc(Vec2::new(-15.0, 0.0), 5.0, PI / 2.0, PI, "end"),
    ]);
    let b = sweep::extrude(&slot, &level(0.0), 4.0, "slot").unwrap();
    sound(&b);
    near(measure::volume(&b), (300.0 + PI * 25.0) * 4.0);
    // The arcs bitten inwards.
    let bitten = Profile::outline(vec![
        line((-15.0, -5.0), (15.0, -5.0)),
        NamedSegment::arc(Vec2::new(15.0, 0.0), 5.0, -PI / 2.0, -PI, "end"),
        line((15.0, 5.0), (-15.0, 5.0)),
        NamedSegment::arc(Vec2::new(-15.0, 0.0), 5.0, PI / 2.0, -PI, "end"),
    ]);
    let b = sweep::extrude(&bitten, &level(0.0), 4.0, "slot").unwrap();
    sound(&b);
    near(measure::volume(&b), (300.0 - PI * 25.0) * 4.0);
}

#[test]
fn a_part_that_looks_like_no_turn_of_itself_is_put_where_it_was_turned_to() {
    let foot = sweep::extrude(
        &Profile::polygon(
            &[
                (0.0, 0.0),
                (30.0, 0.0),
                (30.0, 5.0),
                (5.0, 5.0),
                (5.0, 20.0),
                (0.0, 20.0),
            ]
            .map(|(x, y)| Vec2::new(x, y)),
            &["a", "b", "c", "d", "e", "f"],
        ),
        &level(0.0),
        7.0,
        "foot",
    )
    .unwrap();
    let to = Transform::rotation(Vec3::ZERO, Vec3::Z, 30f64.to_radians())
        .then(&Transform::translation(Vec3::new(100.0, 10.0, 3.0)));
    let text = step::write_assembly(
        "one",
        &[Part::new("foot", &foot, None)],
        &[Instance::new("foot", 0, to)],
    )
    .unwrap();
    let read = step::read(text.as_bytes(), "in").unwrap();
    let (s, c) = 30f64.to_radians().sin_cos();
    let tip = Vec3::new(100.0 + 30.0 * c, 10.0 + 30.0 * s, 3.0);
    let is = |p: Vec3| {
        let b = &read.brep;
        b.vertex_ids()
            .any(|v| (b.vertex(v).point - p).norm() < 1e-7)
    };
    assert!(is(tip));
    assert!(!is(Vec3::new(100.0 + 30.0 * c, 10.0 - 30.0 * s, 3.0)));
    if let Ok(dir) = std::env::var("KERNEL_OUT") {
        std::fs::write(format!("{dir}/foot.step"), &text).unwrap();
    }
}

#[test]
fn solids_joined_and_measured_apart() {
    let a = disc(Vec2::ZERO, 10.0, 0.0, 10.0, "a");
    let b = disc(Vec2::ZERO, 20.0, 10.0, 14.0, "b");
    let both = boolean::union_all(&[&a, &b]).unwrap();
    sound(&both);
    assert_eq!(both.solid_ids().count(), 1);
    near(measure::volume(&both), PI * (25.0 * 10.0 + 100.0 * 4.0));
    let far = disc(Vec2::new(50.0, 0.0), 10.0, 0.0, 10.0, "c");
    let d =
        distance::closest(&both, &Selection::body(&both), &far, &Selection::body(&far)).unwrap();
    assert!((d.distance - 35.0).abs() < 1e-9, "{}", d.distance);
    // Two apart stay two.
    assert_eq!(
        boolean::union_all(&[&a, &far]).unwrap().solid_ids().count(),
        2
    );
    // Of one size: a pin that fills its hole touches it and shares nothing.
    let block = sweep::extrude(
        &Profile::rect(Vec2::ZERO, 30.0, 30.0),
        &level(0.0),
        10.0,
        "block",
    )
    .unwrap();
    let bored = boolean::difference(&block, &a).unwrap();
    assert_eq!(between(&bored, &a).unwrap(), Meeting::Touching);
    // Half a turn, and a turn that crosses its own axis.
    let bar = Profile::polygon(
        &[(2.0, 0.0), (6.0, 0.0), (6.0, 3.0), (2.0, 3.0)].map(|(x, y)| Vec2::new(x, y)),
        &["a", "b", "c", "d"],
    );
    let half = sweep::revolve(&bar, &level(0.0), Vec3::ZERO, Vec3::Y, PI, "half").unwrap();
    sound(&half);
    near(measure::volume(&half), PI * (36.0 - 4.0) * 3.0 / 2.0);
    let across = Profile::polygon(
        &[(-2.0, 0.0), (6.0, 0.0), (6.0, 3.0), (-2.0, 3.0)].map(|(x, y)| Vec2::new(x, y)),
        &["a", "b", "c", "d"],
    );
    let refused = sweep::revolve(&across, &level(0.0), Vec3::ZERO, Vec3::Y, TAU, "bad");
    println!("across its axis: {:?}", refused.as_ref().err());
    assert!(refused.is_err());
}
