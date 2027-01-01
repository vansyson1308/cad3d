//! What a digit looks like: told from the pixels, where the figures put each bar.

use cad3d_model::view::{Style, View};
use morph_one::build::Digit;
use morph_one::picture::{Look, Playing, Standing, pictures};
use morph_one::review::{Examined, examine, met};
use morph_one::spec::{DigitSpec, SEGMENTS};
use morph_one::trace::{Trace, read, segments};
use springrep::ctx::Ctx;

const ODD: &str = include_str!("contracts/segment-trace-v1/fixture-odd-mask.json");
const UP: &str = include_str!("contracts/segment-trace-v1/fixture-0-9-0.json");
const STYLE: Style = Style {
    width: 420,
    height: 640,
    hidden: false,
};

struct Bench {
    ctx: Ctx,
    d: DigitSpec,
    e: Examined,
}

impl Bench {
    fn new(gap: f64) -> Bench {
        let ctx = Ctx::default();
        let mut d = DigitSpec::start();
        d.bar.gap = gap;
        let e = examine(&ctx, &d).expect("examined");
        Bench { ctx, d, e }
    }

    fn made(&self) -> &Digit {
        &self.e.made.as_ref().expect("made").0
    }

    /// The picture of sample `n` with the bars turned by `turn`, and its legend.
    fn shot(&self, t: &Trace, n: usize, turn: f64) -> (Vec<u8>, Vec<String>) {
        let playing = Playing {
            trace: "s-0123456789abcdef".into(),
            source: t.source,
            frame: t.frame(n).expect("a sample"),
            turn,
        };
        let angles = playing.angles();
        let met = met(&self.ctx, &self.d, self.made(), &angles).expect("tried");
        let s = Standing {
            angles,
            met: &met,
            playing: Some(&playing),
        };
        let look = Look {
            views: vec![View::Top],
            swept: false,
        };
        let (mut shots, legend) =
            pictures(&self.ctx, &self.d, &self.e, &look, &s, "TEST", STYLE).expect("drawn");
        (shots.remove(0).1.png, legend)
    }
}

/// The pixels of a picture, each as red, green and blue.
fn pixels(file: &[u8]) -> (usize, Vec<[u8; 3]>) {
    let mut r = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .expect("a PNG");
    let mut all = vec![0; r.output_buffer_size().expect("a size")];
    let i = r.next_frame(&mut all).expect("a picture");
    let step = i.color_type.samples();
    let of = all[..i.buffer_size()]
        .chunks(step)
        .map(|p| [p[0], p[1], p[2]]);
    (i.width as usize, of.collect())
}

/// Lit by its hue: red well over blue. The dark side and the tray are greys.
fn lit(p: [u8; 3]) -> bool {
    p[0] > 150 && p[0] > p[2].saturating_add(90)
}

/// Which bars show their light side, told from the pixels alone: how much of each bar's inner
/// part, laid over the picture by the lengths of the tray, is lit.
fn read_off(file: &[u8], d: &DigitSpec) -> [bool; 7] {
    let (wide, all) = pixels(file);
    // The tray is the one large thing on the picture, so its colour is the commonest but white.
    let mut counted = std::collections::BTreeMap::new();
    for p in all.iter().filter(|p| p.iter().any(|c| *c < 240)) {
        *counted.entry(*p).or_insert(0) += 1;
    }
    let tray = *counted.iter().max_by_key(|c| c.1).expect("a picture").0;
    let rows = all.len() / wide;
    // A patch of it in the legend is ten pixels across.
    let row = |y: usize| (0..wide).filter(|x| all[y * wide + x] == tray).count() > 30;
    let col = |x: usize| (0..rows).filter(|y| all[y * wide + x] == tray).count() > 30;
    let ys: Vec<usize> = (0..rows).filter(|y| row(*y)).collect();
    let xs: Vec<usize> = (0..wide).filter(|x| col(*x)).collect();
    let (x0, x1) = (xs[0] as f64, *xs.last().expect("columns") as f64 + 1.0);
    let (y0, y1) = (ys[0] as f64, *ys.last().expect("rows") as f64 + 1.0);
    let [w, h] = d.outside();
    let scale = (x1 - x0) / w;
    assert!(
        (scale - (y1 - y0) / h).abs() < 0.05,
        "one scale both ways: {scale}"
    );
    std::array::from_fn(|k| {
        let m = d.middle(k);
        let (cx, cy) = (x0 + (m.x + w / 2.0) * scale, y0 + (h / 2.0 - m.y) * scale);
        let (l, t) = (d.bar.length * 0.3 * scale, d.bar.width * 0.3 * scale);
        let (rx, ry) = if [0, 3, 6].contains(&k) {
            (l, t)
        } else {
            (t, l)
        };
        let (mut on, mut of) = (0, 0);
        for y in (cy - ry) as usize..(cy + ry) as usize {
            for x in (cx - rx) as usize..(cx + rx) as usize {
                of += 1;
                on += usize::from(lit(all[y * wide + x]));
            }
        }
        let part = f64::from(on as u32) / f64::from(of as u32);
        assert!(!(0.05..0.95).contains(&part), "bar {k} is {part} lit");
        part > 0.5
    })
}

#[test]
fn every_digit_shows_exactly_the_bars_of_its_mask() {
    let b = Bench::new(3.6);
    let t = read(UP.as_bytes()).expect("a trace");
    for f in t.frames() {
        let (png, legend) = b.shot(&t, f.sample, 180.0);
        assert_eq!(
            read_off(&png, &b.d),
            segments(f.mask),
            "sample {}",
            f.sample
        );
        assert!(legend.iter().any(|l| l.contains("TEST DATA (FIXTURE)")));
        assert!(!legend.iter().any(|l| l.contains("USUAL")));
    }
}

#[test]
fn a_mask_unlike_its_digit_is_shown_as_it_is_and_said() {
    let b = Bench::new(3.6);
    let t = read(ODD.as_bytes()).expect("a trace");
    let (png, legend) = b.shot(&t, 2, 180.0);
    // Digit 7 with f on too: a, b, c and f.
    assert_eq!(
        read_off(&png, &b.d),
        [true, true, true, false, false, true, false]
    );
    let said = legend
        .iter()
        .any(|l| l.contains("NOT THE USUAL SHAPE OF 7"));
    assert!(said, "{legend:?}");
}

#[test]
fn a_digit_stopped_halfway_shows_what_it_runs_into() {
    let t = read(UP.as_bytes()).expect("a trace");
    let red = |file: &[u8]| {
        let of = |p: &[u8; 3]| p[0] > 170 && p[1] < 80 && p[2] < 80;
        pixels(file).1.iter().filter(|p| of(p)).count()
    };
    let (bad, good) = (Bench::new(1.0), Bench::new(3.6));
    // From 0 to 1: a, d, e and f turn at once.
    let (png, legend) = bad.shot(&t, 2, 90.0);
    assert!(
        legend.iter().any(|l| l.contains("A / F SHARE")),
        "{legend:?}"
    );
    assert!(
        legend
            .iter()
            .any(|l| l.contains("STOPPED AT 90 OF 180 DEG: ADEF"))
    );
    let marked = red(&png);
    let (png, legend) = good.shot(&t, 2, 90.0);
    assert!(!legend.iter().any(|l| l.contains("SHARE")), "{legend:?}");
    // What is left of red is the patch before the line on test data, and the X of the axes.
    assert!(marked > red(&png) + 40, "{marked} against {}", red(&png));
}

/// With every bar on edge the eight corners all collide: four are named, and the rest counted.
#[test]
fn a_picture_says_how_many_collisions_it_does_not_name() {
    let b = Bench::new(1.0);
    let angles = [90.0; 7];
    let met = met(&b.ctx, &b.d, b.made(), &angles).expect("tried");
    assert_eq!(met.len(), 8);
    let s = Standing {
        angles,
        met: &met,
        playing: None,
    };
    let look = Look {
        views: vec![View::Top],
        swept: false,
    };
    let (_, legend) = pictures(&b.ctx, &b.d, &b.e, &look, &s, "TEST", STYLE).expect("drawn");
    let named = |w: &str| legend.iter().filter(|l| l.contains(w)).count();
    assert_eq!(named("AT THIS ANGLE"), 4, "{legend:?}");
    assert_eq!(named("AND 4 MORE SHARE ROOM"), 1, "{legend:?}");
}

#[test]
fn seven_names_are_seven_bars() {
    assert_eq!(SEGMENTS.concat(), morph_one::trace::ORDER);
}
