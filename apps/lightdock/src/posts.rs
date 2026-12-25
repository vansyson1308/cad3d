//! Where the posts of a base stand to the wall round them. Clear of it a post is a cylinder on the
//! floor, and cut by it a cylinder with a flat side: both are sound. Where it only just touches the
//! wall it is neither, and what the kernel makes of it is no solid that a STEP file can hold. That is
//! told here from the figures, before anything is made.
//!
//! How near is too near follows from the kernel's own tolerance, [`tol::LINEAR`]: two points no
//! farther apart are one point to it. Seen from above, the wall and the post are lines and circles, so
//! every distance below is a closed form. Nothing here moves a post or widens a tolerance.

use springrep::tol;

use crate::spec::{DockSpec, domain};

/// What adding up the figures may leave wrong, mm.
const ROUNDING: f64 = 1e-10;
/// A gap up to this is none: post and wall are one along a line, and an edge there would have four
/// faces round it.
const ONE: f64 = tol::LINEAR + ROUNDING;
/// A sliver up to this thick is no body, be it of the post or of the room beside it: an edge laid
/// between its two sides is within the tolerance of both, so that the kernel cannot tell them apart.
const THIN: f64 = 2.0 * tol::LINEAR + ROUNDING;
/// The strict read of a STEP file takes an edge as meeting a round face from ten times the tolerance
/// off, a flat one only where it does. Two upright edges this near, and not one, are as unsure.
const NEAR: f64 = 10.0 * tol::LINEAR + ROUNDING;
/// The least change worth telling anyone, mm: figures are written to a thousandth.
const STEP: f64 = 1e-3;

/// How a post meets the wall where no sound solid comes of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It touches the wall along a line.
    Touches,
    /// The wall cuts it and leaves a sliver of it, or of the room beside it.
    Sliver,
}

/// The walls of the base and the corners between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    Right,
    Left,
    Back,
    Front,
    Corner(&'static str),
}

/// A post too near to being clear of a wall, or to being cut by it, for a sound solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// NE, NW, SW or SE, as in [`DockSpec::posts`].
    pub post: &'static str,
    pub wall: Wall,
    pub how: How,
    /// From the post to the wall, less than nothing where the wall cuts it.
    pub gap: f64,
    /// Where, seen from above.
    pub at: [f64; 2],
}

/// A figure to change, `to` this or past it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub path: &'static str,
    pub to: f64,
    /// How much more than it was.
    pub by: f64,
}

/// Whether `thick` of something is there, and too little to be a body.
fn sliver(thick: f64) -> bool {
    thick > ROUNDING && thick <= THIN
}

/// Whether two upright edges `off` each other are neither one nor clear by `clear`.
fn beside(off: f64, clear: f64) -> bool {
    off > ROUNDING && off <= clear
}

/// How far from `v`, measured along a wall, a circle of radius `r` crosses that wall, its middle `to`
/// from the wall and `along` it.
fn off(v: f64, to: f64, along: f64, r: f64) -> f64 {
    if to.abs() >= r {
        return f64::INFINITY;
    }
    let half = (r * r - to * to).sqrt();
    (along - half - v).abs().min((along + half - v).abs())
}

/// Every post of `d` that is neither clear of the wall round it nor cut by it.
pub fn touches(d: &DockSpec) -> Vec<Touch> {
    let (room, r, o) = (d.cavity(), d.mount.post / 2.0, &d.opening);
    let (hw, hd, c) = (room.width / 2.0, room.depth / 2.0, room.corner);
    let mut out = Vec::new();
    for (post, x, y) in d.posts() {
        // How far past the end of a flat wall the round of the corner parts from it by no more than a
        // sliver: a circle leaves its tangent by the square of the way over twice its radius. A round
        // smaller than what the kernel resolves is unsure over the whole of it.
        let blend = if c < tol::RESOLVED {
            (2.0 * c * NEAR).sqrt().max(NEAR).max(c)
        } else {
            (2.0 * c * THIN).sqrt()
        };
        let mut one = |wall, how, gap, at| {
            out.push(Touch {
                post,
                wall,
                how,
                gap,
                at,
            });
        };
        for (wall, to, along, end) in [
            (Wall::Right, hw - x, y, hd - c),
            (Wall::Left, hw + x, y, hd - c),
            (Wall::Back, hd - y, x, hw - c),
            (Wall::Front, hd + y, x, hw - c),
        ] {
            let at = match wall {
                Wall::Right => [hw, along],
                Wall::Left => [-hw, along],
                Wall::Back => [along, hd],
                _ => [along, -hd],
            };
            if along.abs() > end + ROUNDING {
                continue;
            }
            if (-THIN..=ONE).contains(&(to - r)) {
                one(wall, How::Touches, to - r, at);
            } else if sliver(to + r) {
                one(wall, How::Sliver, to - r, at);
            }
        }
        // The sides of the opening, where the post stands higher than its sill.
        if d.board_z() > o.z - o.height / 2.0 - NEAR {
            for side in [o.y - o.width / 2.0, o.y + o.width / 2.0] {
                if beside(off(side, hw - x, y, r), NEAR) {
                    one(Wall::Right, How::Sliver, hw - x - r, [hw, side]);
                }
            }
        }
        for (name, sx, sy) in [
            ("NE", 1.0, 1.0),
            ("NW", -1.0, 1.0),
            ("SW", -1.0, -1.0),
            ("SE", 1.0, -1.0),
        ] {
            let wall = Wall::Corner(name);
            let gap = room.round_room(x, y, r);
            // As if every corner were the one to the right at the back.
            let (px, py) = (sx * x, sy * y);
            // Where the round of the corner, or the corner itself, ends the wall at the side and the one
            // at the back.
            let side = off(hd - c, hw - px, py, r);
            let back = off(hw - c, hd - py, px, r);
            if c <= 0.0 {
                // One upright edge of both walls: a cut goes through it, or past it on both.
                if side.min(back) <= NEAR && side.max(back) > ROUNDING {
                    one(wall, How::Sliver, gap, [sx * hw, sy * hd]);
                }
                continue;
            }
            if beside(side, blend) {
                one(wall, How::Sliver, gap, [sx * hw, sy * (hd - c)]);
            }
            if beside(back, blend) {
                one(wall, How::Sliver, gap, [sx * (hw - c), sy * hd]);
            }
            // Out from the middle of the arc. What of the arc is nearest to the post, or farthest into
            // it, lies on the line through both middles: on the post's side of the arc's, or on the
            // other for a post larger than the arc.
            let (vx, vy) = (px - (hw - c), py - (hd - c));
            let q = vx.hypot(vy);
            let at = |far: f64| {
                let far = if q > 0.0 { far / q } else { 0.0 };
                [sx * (hw - c + far * vx), sy * (hd - c + far * vy)]
            };
            if vx >= -blend && vy >= -blend {
                if (-THIN..=NEAR).contains(&(c - r - q)) {
                    one(wall, How::Touches, c - r - q, at(c));
                } else if sliver(c + r - q) {
                    one(wall, How::Sliver, gap, at(c));
                }
            }
            if vx <= blend && vy <= blend && (q + c - r).abs() <= THIN {
                one(wall, How::Sliver, gap, at(-c));
            }
        }
    }
    out
}

/// The gap a corner of the board must have from the wall for the post under it to be clear.
pub fn asked(d: &DockSpec) -> f64 {
    d.rules.min_clearance.max(STEP)
}

/// The corner of the board over each post. A post stands flush under it, so that on a flat wall the
/// board's gap is the post's own, whatever the post's size.
fn board(d: &DockSpec) -> [(f64, f64); 4] {
    let r = d.mount.post / 2.0;
    d.posts().map(|(_, x, y)| {
        let past = |at: f64, middle: f64| at + r.copysign(at - middle);
        (past(x, d.mount.x), past(y, d.mount.y))
    })
}

/// The figure at `path`, one of the four that [`ways`] changes.
fn figure<'a>(d: &'a mut DockSpec, path: &str) -> &'a mut f64 {
    match path {
        "mount.x" => &mut d.mount.x,
        "mount.y" => &mut d.mount.y,
        "shell.width" => &mut d.shell.width,
        _ => &mut d.shell.depth,
    }
}

/// The least number up to `most` that is `enough`, where a greater one is never less so.
fn least(most: u32, enough: impl Fn(u32) -> bool) -> u32 {
    let (mut low, mut high) = (0, most);
    while low < high {
        let middle = low + (high - low) / 2;
        if enough(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

/// What would make every post clear. Each way is one figure to change by itself, the board's place
/// or the base's size, and the least change that lets the board's corners over the posts of
/// [`touches`] stand [`asked`] from the wall; or two figures together, where no one does. They are
/// only told: whoever owns the figures decides. `sound` says whether changed figures are otherwise as
/// good as they were.
pub fn ways(d: &DockSpec, sound: impl Fn(&DockSpec) -> bool) -> Vec<Vec<Change>> {
    let near = touches(d);
    if near.is_empty() {
        return Vec::new();
    }
    let near = d
        .posts()
        .map(|(post, ..)| near.iter().any(|t| t.post == post));
    let gaps = |d: &DockSpec| {
        let inside = d.cavity();
        board(d).map(|(x, y)| inside.round_room(x, y, 0.0))
    };
    let enough = asked(d) - ROUNDING;
    let clear = |d: &DockSpec| (0..4).all(|i| !near[i] || gaps(d)[i] >= enough);
    let before = gaps(d);
    // How a figure turns, and by how many steps at most: a board to the middle of the room, a base to
    // the largest there is.
    let to_middle = |at: f64| (at.abs() / STEP) as u32;
    let to_largest = |v: f64| ((domain::SIDE.1 - v).max(0.0) / STEP) as u32;
    let (m, s) = (&d.mount, &d.shell);
    let x = ("mount.x", m.x < 0.0, to_middle(m.x));
    let y = ("mount.y", m.y < 0.0, to_middle(m.y));
    let width = ("shell.width", true, to_largest(s.width));
    let depth = ("shell.depth", true, to_largest(s.depth));
    // The figure told is a whole number of steps, on the far side of what is needed.
    let turn = |d: &mut DockSpec, (path, up, _): (&'static str, bool, u32), steps: u32| {
        let v = figure(d, path);
        let steps = f64::from(steps);
        *v = if up {
            (*v / STEP - 1e-6).ceil() + steps
        } else {
            (*v / STEP + 1e-6).floor() - steps
        } / 1000.0;
    };
    let way = |figures: &[(&'static str, bool, u32)]| {
        // Each as far as its own flat walls ask, then all on together for a round corner.
        let own: Vec<u32> = figures
            .iter()
            .map(|&f| {
                least(f.2, |n| {
                    let mut to = d.clone();
                    turn(&mut to, f, n);
                    let inside = to.cavity();
                    (0..4).all(|i| {
                        let (x, y) = board(&to)[i];
                        let gap = if matches!(f.0, "mount.x" | "shell.width") {
                            inside.width / 2.0 - x.abs()
                        } else {
                            inside.depth / 2.0 - y.abs()
                        };
                        !near[i] || gap >= enough
                    })
                })
            })
            .collect();
        let changed = |more: u32| {
            let mut to = d.clone();
            for (&f, own) in figures.iter().zip(&own) {
                turn(&mut to, f, own + more);
            }
            to
        };
        let left = figures.iter().zip(&own).map(|(f, own)| f.2 - own).min()?;
        let mut to = changed(least(left, |n| clear(&changed(n))));
        let after = gaps(&to);
        let no_worse = (0..4).all(|i| after[i] >= enough || after[i] >= before[i] - ROUNDING);
        let good = clear(&to) && no_worse && touches(&to).is_empty() && sound(&to);
        good.then(|| {
            let mut was = d.clone();
            let told = figures.iter().map(|&(path, ..)| {
                let now = *figure(&mut to, path);
                let by = now - *figure(&mut was, path);
                Change { path, to: now, by }
            });
            told.collect()
        })
    };
    let one: Vec<_> = [x, y, width, depth]
        .iter()
        .filter_map(|f| way(&[*f]))
        .collect();
    if !one.is_empty() {
        return one;
    }
    [[x, y], [width, depth]]
        .iter()
        .filter_map(|f| way(f))
        .collect()
}
