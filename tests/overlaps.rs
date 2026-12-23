//! How two placed solids meet, against closed forms: blocks, trays and cylinders whose shared
//! volume follows from their figures, asked either way round, moved as one and turned as one.

use std::f64::consts::PI;

use springrep::{
    boolean,
    math::{Frame, Point3, Transform, Vec2, Vec3},
    overlap::{Body, Meeting, Overlap, between, meeting, overlap},
    primitive,
    profile::{NamedSegment, Profile},
    sweep::extrude,
    topo::Brep,
};

/// A block by its corners.
type Extent = [[f64; 3]; 2];

fn block(at: Extent) -> Brep {
    let [lo, hi] = at.map(|[x, y, z]| Point3::new(x, y, z));
    let frame = Frame::new(lo, Vec3::Z, Vec3::X).unwrap();
    primitive::block(&frame, hi - lo, "b").unwrap()
}

/// The volume two blocks share: the product of what their spans share along each axis.
fn common([a, b]: Extent, [c, d]: Extent) -> f64 {
    (0..3)
        .map(|k| (b[k].min(d[k]) - a[k].max(c[k])).max(0.0))
        .product()
}

/// How far apart two blocks stand.
fn clear([a, b]: Extent, [c, d]: Extent) -> f64 {
    (0..3)
        .map(|k| (a[k].max(c[k]) - b[k].min(d[k])).max(0.0).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// A block with a pocket sunk into its top.
struct Tray {
    outside: Extent,
    pocket: Extent,
}

impl Tray {
    fn solid(&self) -> Brep {
        boolean::difference(&block(self.outside), &block(self.pocket)).unwrap()
    }

    fn shares(&self, part: Extent) -> f64 {
        common(self.outside, part) - common(self.pocket, part)
    }
}

/// A fixed generator of numbers in [0, 1), the same on every run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }

    fn vector(&mut self) -> Vec3 {
        Vec3::new(self.next() - 0.5, self.next() - 0.5, self.next() - 0.5)
    }

    /// Anywhere within a metre of the origin, turned any way.
    fn placing(&mut self) -> Transform {
        let axis = self.vector().unit().unwrap();
        let turn = self.within(0.0, 2.0 * PI);
        Transform::rotation(Point3::ZERO, axis, turn)
            .then(&Transform::translation(self.vector() * 2000.0))
    }
}

/// That `a` and `b` share `want`, or nothing at all where `want` is nought: either way round, as
/// they stand, and with the pair moved and turned as one by each of `places`.
fn assert_shares(a: &Brep, b: &Brep, want: f64, places: &[Transform], what: &str) {
    let near = |v: f64| (v - want).abs() <= 1e-8 * (1.0 + want);
    let check = |x: &Body, y: &Body, rel: &Transform, how: &str| match overlap(x, y, rel).unwrap() {
        Overlap::Shared(v) => assert!(want > 0.0 && near(v), "{what}, {how}: {v} for {want}"),
        o => assert!(want <= 0.0, "{what}, {how}: {o:?} for {want}"),
    };
    for (x, y) in [(a, b), (b, a)] {
        match between(x, y).unwrap() {
            Meeting::Shared(v) => assert!(want > 0.0 && near(v), "{what}: {v} for {want}"),
            m => assert!(want <= 0.0, "{what}: {m:?} for {want}"),
        }
    }
    let (x, y) = (Body::new(a.clone()).unwrap(), Body::new(b.clone()).unwrap());
    let still = Transform::IDENTITY;
    check(&x, &y, &still, "as drawn");
    check(&y, &x, &still, "the other way round");
    for (k, t) in places.iter().enumerate() {
        check(&x.moved(t), &y.moved(t), &still, &format!("placed {k}"));
        // `b` alone drawn elsewhere, and brought back by its placing.
        check(&x, &y.moved(t), &t.inverse(), &format!("brought back {k}"));
    }
}

#[test]
fn blocks_share_what_their_spans_do() {
    let mut next = Seeded(0x0ba5_e001);
    let (mut shared, mut apart) = (0, 0);
    for k in 0..400 {
        // Figures drawn round, to halves of a millimetre, as people draw them.
        let mut round = |lo: f64, hi: f64| (2.0 * next.within(lo, hi)).round() / 2.0;
        let mut drawn = |most: f64| -> Extent {
            let lo = [0; 3].map(|_| round(-20.0, 20.0));
            [lo, lo.map(|x| x + round(1.0, most).max(0.5))]
        };
        let (a, b) = (drawn(30.0), drawn(if k % 2 == 0 { 4.0 } else { 40.0 }));
        let places = [next.placing()];
        let want = common(a, b);
        assert_shares(&block(a), &block(b), want, &places, &format!("{a:?} {b:?}"));
        if want > 0.0 { shared += 1 } else { apart += 1 }
    }
    assert!(shared > 50 && apart > 50, "{shared} shared, {apart} apart");
}

#[test]
fn a_tray_shares_its_walls_and_floor_and_not_its_pocket() {
    let tray = Tray {
        outside: [[-40.0, -15.0, 0.0], [40.0, 15.0, 28.0]],
        pocket: [[-37.0, -12.0, 2.0], [37.0, 12.0, 28.0]],
    };
    let solid = tray.solid();
    let mut next = Seeded(0x0ba5_e002);
    let (mut shared, mut free, mut held) = (0, 0, 0);
    for k in 0..500 {
        let mut round = |lo: f64, hi: f64| (2.0 * next.within(lo, hi)).round() / 2.0;
        let lo = [round(-60.0, 60.0), round(-30.0, 30.0), round(-15.0, 45.0)];
        let size = [0; 3].map(|_| round(0.5, 6.0));
        let part = [lo, [0, 1, 2].map(|i| lo[i] + size[i])];
        let places: Vec<_> = (0..usize::from(k % 5 == 0))
            .map(|_| next.placing())
            .collect();
        let want = tray.shares(part);
        assert_shares(&solid, &block(part), want, &places, &format!("{part:?}"));
        if want <= 0.0 {
            free += 1;
        } else if want == size.iter().product::<f64>() {
            held += 1;
        } else {
            shared += 1;
        }
    }
    assert!(
        shared > 30 && free > 100 && held > 5,
        "{shared} shared, {free} free, {held} held"
    );
}

#[test]
fn a_small_part_free_in_a_trays_pocket_does_not_hold_the_tray() {
    // A part a few millimetres across standing free in the pocket of a tray ten times its size:
    // whether the part holds the tray is asked of a corner of the tray, many times the part's own
    // size away. The two turned as one every way a cube turns, so that corner lies every way from
    // the part.
    let tray = Tray {
        outside: [[-40.0, -15.0, 0.0], [40.0, 15.0, 28.0]],
        pocket: [[-37.0, -12.0, 2.0], [37.0, 12.0, 28.0]],
    };
    let solid = Body::new(tray.solid()).unwrap();
    let quarter =
        |axis: Vec3, n: usize| Transform::rotation(Point3::ZERO, axis, 0.5 * PI * n as f64);
    let mut turns = Vec::new();
    for n in 0..4 {
        for m in 0..4 {
            turns.push(quarter(Vec3::X, n).then(&quarter(Vec3::Z, m)));
            turns.push(quarter(Vec3::Y, n).then(&quarter(Vec3::Z, m)));
        }
    }
    let mut wrong = Vec::new();
    let mut asked = 0;
    for size in [1.0, 2.0, 5.0, 8.0] {
        let part = Body::new(block([[0.0; 3], [size; 3]])).unwrap();
        for (n, turn) in turns.iter().enumerate() {
            let (tray, part) = (solid.moved(turn), part.moved(turn));
            for i in (-36..=28).step_by(3) {
                for j in (-11..=3).step_by(2) {
                    for k in (3..=19).step_by(2) {
                        let at = Vec3::new(f64::from(i), f64::from(j), f64::from(k));
                        let t = Transform::translation(turn.vector(at));
                        asked += 1;
                        for got in [
                            overlap(&tray, &part, &t).unwrap(),
                            overlap(&part, &tray, &t.inverse()).unwrap(),
                        ] {
                            if got != Overlap::Apart {
                                wrong.push((size, n, at, got));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {asked} places read as shared, as {:?}",
        wrong.len(),
        wrong[0]
    );
}

#[test]
fn an_indicator_standing_clear_in_its_housing_is_not_in_it() {
    // The case that first went wrong: a housing 80 by 30 by 28 with corners of 6, its room 2.4 in
    // from the walls and 2 above the floor, a cable's way through its right wall, and an indicator
    // 5 across standing from 13 to 25 at its middle, 10.1 from the nearest wall. Drawn to round
    // figures, the seams of the housing's mesh lie on the rays from the indicator's rim.
    let drawn = |w: f64, d: f64, r: f64, from: f64, to: f64| {
        let (hw, hd, turn) = (0.5 * w - r, 0.5 * d - r, 0.5 * PI);
        let p = Vec2::new;
        let profile = Profile::outline(vec![
            NamedSegment::line(p(-hw, -hd - r), p(hw, -hd - r), "S"),
            NamedSegment::arc(p(hw, -hd), r, -turn, turn, "SE"),
            NamedSegment::line(p(hw + r, -hd), p(hw + r, hd), "E"),
            NamedSegment::arc(p(hw, hd), r, 0.0, turn, "NE"),
            NamedSegment::line(p(hw, hd + r), p(-hw, hd + r), "N"),
            NamedSegment::arc(p(-hw, hd), r, turn, turn, "NW"),
            NamedSegment::line(p(-hw - r, hd), p(-hw - r, -hd), "W"),
            NamedSegment::arc(p(-hw, -hd), r, PI, turn, "SW"),
        ]);
        let foot = Frame::new(Point3::new(0.0, 0.0, from), Vec3::Z, Vec3::X).unwrap();
        extrude(&profile, &foot, to - from, "h").unwrap()
    };
    let mut next = Seeded(0x0ba5_e006);
    for depth in [30.0, 30.1, 40.0, 50.0] {
        let whole = drawn(80.0, depth, 6.0, 0.0, 28.0);
        let room = drawn(75.2, depth - 4.8, 3.6, 2.0, 29.0);
        let way = block([[36.4, -7.0, 4.0], [41.0, 7.0, 14.0]]);
        let housing = boolean::difference_all(&whole, &[&room, &way]).unwrap();
        let foot = Frame::new(Point3::new(0.0, 0.0, 13.0), Vec3::Z, Vec3::X).unwrap();
        let indicator = primitive::cylinder(&foot, 2.5, 12.0, "i").unwrap();
        let places = [next.placing()];
        assert_shares(&housing, &indicator, 0.0, &places, &format!("{depth} deep"));
        // Sunk 1 mm into the floor instead, it shares a disc of it.
        let mut sunk = indicator;
        sunk.transform(&Transform::translation(Vec3::new(0.0, 0.0, -12.0)));
        assert_shares(
            &housing,
            &sunk,
            PI * 6.25,
            &places,
            &format!("{depth} deep, sunk"),
        );
    }
}

#[test]
fn cylinders_share_their_length_inside_a_block() {
    // A round bar standing on end, its whole circle over the block: the two share the circle's
    // area times what their heights share.
    let mut next = Seeded(0x0ba5_e003);
    for k in 0..120 {
        let r = next.within(0.5, 6.0);
        let h = next.within(1.0, 30.0);
        let foot = Point3::new(
            next.within(-10.0, 10.0),
            next.within(-10.0, 10.0),
            next.within(-35.0, 25.0),
        );
        let bar = primitive::cylinder(&Frame::new(foot, Vec3::Z, Vec3::X).unwrap(), r, h, "c");
        let host = block([[-20.0, -20.0, 0.0], [20.0, 20.0, 20.0]]);
        let along = ((foot.z + h).min(20.0) - foot.z.max(0.0)).max(0.0);
        let places: Vec<_> = (0..usize::from(k % 4 == 0))
            .map(|_| next.placing())
            .collect();
        let want = PI * r * r * along;
        assert_shares(
            &host,
            &bar.unwrap(),
            want,
            &places,
            &format!("r {r} h {h} {foot:?}"),
        );
    }
}

#[test]
fn a_thin_overlap_and_a_hair_of_a_gap_are_told_apart() {
    // Two blocks 10 mm across face to face, from sharing a tenth of a millimetre through touching
    // to a tenth apart: the shared slab is 100 mm² times its thickness.
    let a = [[0.0; 3], [10.0; 3]];
    let mut next = Seeded(0x0ba5_e004);
    for step in [1e-1, 1e-2, 1e-3, 1e-4, 1e-5] {
        for (way, shift) in [(1.0, -step), (0.0, step)] {
            let b = [[10.0 + shift, 0.0, 0.0], [20.0 + shift, 10.0, 10.0]];
            let want = way * 100.0 * step;
            assert!((common(a, b) - want).abs() < 1e-9);
            let t = next.placing();
            for (x, y) in [(a, b), (b, a)] {
                let (mut p, mut q) = (block(x), block(y));
                for turned in [false, true] {
                    if turned {
                        p.transform(&t);
                        q.transform(&t);
                    }
                    let got = between(&p, &q).unwrap();
                    let meshed = meeting(
                        &Body::new(p.clone()).unwrap(),
                        &Body::new(q.clone()).unwrap(),
                        &Transform::IDENTITY,
                    )
                    .unwrap();
                    for m in [got, meshed] {
                        match m {
                            // A metre from the origin a coordinate is good to about 1e-13, so a
                            // slab 100 mm² across to 1e-9 mm³ or so.
                            Meeting::Shared(v) => assert!((v - want).abs() < 1e-7, "{v} {want}"),
                            Meeting::Apart(d) => {
                                assert!(way == 0.0 && (d - step).abs() < 1e-9, "{d} for {step}");
                            }
                            Meeting::Touching => panic!("{step} {way} read as touching"),
                        }
                    }
                }
            }
        }
    }
    // Face to face, edge to edge and corner to corner they touch and share nothing.
    for at in [[10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [10.0, 10.0, 10.0]] {
        let b = [at, at.map(|x| x + 5.0)];
        assert_eq!((common(a, b), clear(a, b)), (0.0, 0.0));
        assert_eq!(between(&block(a), &block(b)).unwrap(), Meeting::Touching);
        assert_eq!(between(&block(b), &block(a)).unwrap(), Meeting::Touching);
    }
}

#[test]
fn a_body_of_several_solids_shares_each_that_lies_inside() {
    // Two 4 mm cubes 100 mm apart held as one body, against a 20 mm block round the second: the
    // cube inside is found whichever of the two is drawn first, and only its own 64 mm³ counted.
    let (far, near) = (
        block([[-102.0, -2.0, -2.0], [-98.0, 2.0, 2.0]]),
        block([[-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]]),
    );
    let host = Body::new(block([[-10.0; 3], [10.0; 3]])).unwrap();
    let still = Transform::IDENTITY;
    for (first, second) in [(&far, &near), (&near, &far)] {
        let (p, q) = (
            Body::new(first.clone()).unwrap(),
            Body::new(second.clone()).unwrap(),
        );
        let joined = Body::joined(&[&p, &q]);
        let drawn = Body::new(boolean::union(first, second).unwrap()).unwrap();
        for both in [&joined, &drawn] {
            for got in [overlap(&host, both, &still), overlap(both, &host, &still)] {
                let Overlap::Shared(v) = got.unwrap() else {
                    panic!("a cube inside the block was not found");
                };
                assert!((v - 64.0).abs() < 1e-9, "{v}");
            }
        }
    }
}

#[test]
fn a_hollow_solid_shares_its_walls_and_not_its_void() {
    // A 20 mm cube with a 10 mm void shut inside it, against blocks whose faces stay clear of its
    // own: in the void, in the wall, round the whole of it, and in its walls round the void.
    let void = [[-5.0; 3], [5.0; 3]];
    let hollow = boolean::difference(&block([[-10.0; 3], [10.0; 3]]), &block(void)).unwrap();
    let mut next = Seeded(0x0ba5_e005);
    for (half, want, what) in [
        (2.0, 0.0, "in the void"),
        (7.0, 14.0f64.powi(3) - 1000.0, "in the walls round the void"),
        (20.0, 7000.0, "round the whole"),
    ] {
        let part = block([[-half; 3], [half; 3]]);
        assert_shares(&hollow, &part, want, &[next.placing()], what);
    }
    let part = block([[6.0; 3], [9.0; 3]]);
    assert_shares(&hollow, &part, 27.0, &[next.placing()], "in the wall");
}
