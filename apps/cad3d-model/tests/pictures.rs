//! Pictures measured against closed forms: what is drawn is the solid, to scale, from the side
//! that is named.

use std::f64::consts::PI;

use cad3d_model::view::{
    Axis, Body, CLASH, COLORS, Cut, Shot, Show, Style, View, cut_away, sheet, shot,
};
use springrep::{
    ctx::{self, Ctx},
    math::{Frame, Vec3},
    topo::Brep,
};

const STYLE: Style = Style {
    width: 800,
    height: 600,
    hidden: false,
};

struct Read {
    width: usize,
    data: Vec<u8>,
}

impl Read {
    fn new(s: &Shot) -> Read {
        let mut r = png::Decoder::new(std::io::Cursor::new(&s.png))
            .read_info()
            .expect("a PNG");
        let mut data = vec![0; r.output_buffer_size().expect("a size")];
        let i = r.next_frame(&mut data).expect("a frame");
        assert_eq!((i.width as usize, i.height as usize), (s.width, s.height));
        Read {
            width: s.width,
            data,
        }
    }

    /// Where the pixels lie whose colour is a shade of `color`: how many, and their middle.
    fn of(&self, color: [u8; 3]) -> (f64, [f64; 2]) {
        self.about(color, 0.03)
    }

    fn about(&self, color: [u8; 3], off: f64) -> (f64, [f64; 2]) {
        let hue = |c: [f64; 3]| {
            let most = c.iter().fold(0.0f64, |a, b| a.max(*b)).max(1.0);
            c.map(|v| v / most)
        };
        let want = hue(color.map(f64::from));
        let (mut n, mut at) = (0.0, [0.0, 0.0]);
        for (i, p) in self.data.chunks(3).enumerate() {
            let c = [p[0], p[1], p[2]].map(f64::from);
            let near = hue(c).iter().zip(want).all(|(a, b)| (a - b).abs() < off);
            if near && c.iter().any(|v| *v > 40.0) {
                n += 1.0;
                at[0] += (i % self.width) as f64;
                at[1] += (i / self.width) as f64;
            }
        }
        (n, at.map(|v| v / n))
    }
}

fn block(ctx: &Ctx, at: [f64; 3], size: [f64; 3]) -> Brep {
    let f = Frame::new(Vec3::from_array(at), Vec3::Z, Vec3::X).expect("a frame");
    ctx::primitive::block(ctx, &f, Vec3::from_array(size), "box").expect("a block")
}

fn pin(ctx: &Ctx, at: [f64; 3], r: f64, h: f64) -> Brep {
    let f = Frame::new(Vec3::from_array(at), Vec3::Z, Vec3::X).expect("a frame");
    ctx::primitive::cylinder(ctx, &f, r, h, "pin").expect("a cylinder")
}

fn body(solid: &Brep, k: usize) -> Body<'_> {
    Body {
        name: "BODY",
        solid,
        color: COLORS[k],
        show: Show::Solid,
    }
}

#[test]
fn each_side_shows_the_area_that_faces_it() {
    let ctx = Ctx::new();
    // 80 × 50 × 20 with a hole of 24 straight down.
    let b = block(&ctx, [0.0; 3], [80.0, 50.0, 20.0]);
    let h = pin(&ctx, [30.0, 25.0, -1.0], 12.0, 22.0);
    let b = ctx::boolean::difference(&ctx, &b, &h).expect("a hole");
    for (view, area) in [
        (View::Top, 80.0 * 50.0 - PI * 144.0),
        (View::Bottom, 80.0 * 50.0 - PI * 144.0),
        (View::Front, 80.0 * 20.0),
        (View::Back, 80.0 * 20.0),
        (View::Left, 50.0 * 20.0),
        (View::Right, 50.0 * 20.0),
    ] {
        let s = shot(&ctx, &[body(&b, 0)], view, None, STYLE).expect("a picture");
        let (n, _) = Read::new(&s).of(COLORS[0]);
        let got = n / (s.scale * s.scale);
        // Lines cover the rim: about their width all round.
        assert!(
            (got / area - 1.0).abs() < 0.03,
            "{view:?}: {got} against {area}"
        );
        assert!(s.notes.is_empty(), "{:?}", s.notes);
    }
}

#[test]
fn right_and_up_are_where_a_drawing_has_them() {
    let ctx = Ctx::new();
    // A long bar, and a cube at its far end in x, in y and in z.
    let bar = block(&ctx, [0.0; 3], [60.0, 60.0, 60.0]);
    let mark = |x: f64, y: f64, z: f64| block(&ctx, [x, y, z], [10.0; 3]);
    for (view, at, right, up) in [
        (View::Front, mark(50.0, -10.0, 50.0), true, true),
        (View::Back, mark(50.0, 60.0, 50.0), false, true),
        (View::Right, mark(60.0, 50.0, 50.0), true, true),
        (View::Left, mark(-10.0, 50.0, 50.0), false, true),
        (View::Top, mark(50.0, 50.0, 60.0), true, true),
        (View::Bottom, mark(50.0, 50.0, -10.0), true, false),
    ] {
        let s = shot(&ctx, &[body(&bar, 0), body(&at, 1)], view, None, STYLE).expect("a picture");
        let r = Read::new(&s);
        let ((_, a), (n, b)) = (r.of(COLORS[0]), r.of(COLORS[1]));
        assert!(n > 100.0, "{view:?}: the mark is hidden");
        assert_eq!((b[0] > a[0], b[1] < a[1]), (right, up), "{view:?}");
    }
}

#[test]
fn what_is_behind_is_hidden_and_what_is_marked_is_not() {
    let ctx = Ctx::new();
    let wall = block(&ctx, [0.0; 3], [60.0, 10.0, 60.0]);
    let behind = pin(&ctx, [30.0, 30.0, 10.0], 8.0, 40.0);
    let see = |show: Show, view: View| {
        let marked = Body {
            show,
            color: CLASH,
            ..body(&behind, 1)
        };
        let s = shot(&ctx, &[body(&wall, 0), marked], view, None, STYLE).expect("a picture");
        let legend = 100.0;
        // A little of what is in front shows through what is marked.
        Read::new(&s).about(CLASH, 0.12).0 - legend
    };
    assert!(see(Show::Solid, View::Front) < 50.0);
    assert!(see(Show::Solid, View::Back) > 5000.0);
    assert!(see(Show::Marked, View::Front) > 5000.0);
}

#[test]
fn a_section_shows_the_cut_face_and_not_what_was_before_it() {
    let ctx = Ctx::new();
    let tube = pin(&ctx, [0.0; 3], 20.0, 50.0);
    let bore = pin(&ctx, [0.0, 0.0, 10.0], 14.0, 50.0);
    let cup = ctx::boolean::difference(&ctx, &tube, &bore).expect("a cup");
    let cut = Cut {
        axis: Axis::Y,
        at: 0.0,
    };
    let half = cut_away(&ctx, &cup, cut, View::Front).expect("a cut");
    // Half the material is left, and the half behind the plane.
    let volume = ctx::measure::volume(&ctx, &half).expect("a volume");
    let want = PI * (400.0 * 50.0 - 196.0 * 40.0) / 2.0;
    assert!(
        (volume / want - 1.0).abs() < 1e-9,
        "{volume} against {want}"
    );
    let b = ctx::measure::bbox(&ctx, &half).expect("a box");
    assert!(b.min.y.abs() < 1e-6 && (b.max.y - 20.0).abs() < 1e-6);
    let s = shot(&ctx, &[body(&half, 0)], View::Front, Some(cut), STYLE).expect("a picture");
    // Hatched, the cut face is darker in lines: 40 by 50 less the bore of 28 by 40, of which one
    // sample in nine is a line.
    let r = Read::new(&s);
    let dark = r
        .data
        .chunks(3)
        .filter(|p| (30..90).contains(&p[0]) && p[2] > 70 && p[2] < 130)
        .count() as f64;
    let face = (40.0 * 50.0 - 28.0 * 40.0) * s.scale * s.scale;
    let part = dark / face;
    assert!(
        (0.05..0.35).contains(&part),
        "{part} of the face is hatched"
    );
    let whole = shot(&ctx, &[body(&cup, 0)], View::Front, None, STYLE).expect("a picture");
    assert_ne!(whole.png, s.png);
}

#[test]
fn a_sheet_has_its_square_views_to_one_scale() {
    let ctx = Ctx::new();
    let b = block(&ctx, [0.0; 3], [90.0, 40.0, 25.0]);
    let s = sheet(&ctx, &[body(&b, 0)], STYLE).expect("a sheet");
    let r = Read::new(&s);
    // The left half holds the top and the front, one over the other and as wide as each other.
    let wide = |rows: std::ops::Range<usize>| {
        let cols = |x: usize| {
            rows.clone().any(|y| {
                let i = (y * r.width + x) * 3;
                let p = &r.data[i..i + 3];
                p[2] > p[0].saturating_add(30)
            })
        };
        // Past the compass in the corner.
        let on: Vec<usize> = (60..400).filter(|&x| cols(x)).collect();
        (on[0], on[on.len() - 1])
    };
    let (top, front) = (wide(40..240), wide(340..540));
    assert_eq!(top, front);
    let got = (top.1 - top.0) as f64 / s.scale;
    assert!((got - 90.0).abs() < 1.5, "{got}");
}

#[test]
fn nothing_and_nonsense_make_no_picture() {
    let ctx = Ctx::new();
    let b = block(&ctx, [0.0; 3], [9.0, 4.0, 2.0]);
    assert!(sheet(&ctx, &[], STYLE).is_err());
    let cut = Cut {
        axis: Axis::Z,
        at: -5.0,
    };
    // All of it lies before the plane: nothing is left to draw.
    let none = cut_away(&ctx, &b, cut, View::Top).expect("an empty rest");
    assert!(shot(&ctx, &[body(&none, 0)], View::Top, Some(cut), STYLE).is_err());
    for (width, height) in [(0, 600), (800, 100_000)] {
        let style = Style {
            width,
            height,
            hidden: true,
        };
        assert!(sheet(&ctx, &[body(&b, 0)], style).is_err());
    }
}
