//! What meets what. Each pair is said beforehand to be one that may touch, by design, or one that
//! may not; what is found is then held against that.
//!
//! A turn is looked at whole, not at some angles: first by the room a bar is held in at every
//! angle, and where such a room comes too near, by [`through`]. Taking the parts out is looked at
//! by all the room each fills on its way up. All of it is on nominal solids.

use std::time::Instant;

use morph_one::review::{NEIGHBOURS, Way};
use morph_one::spec::SEGMENTS;
use serde::Serialize;
use springrep::{
    ctx::{self, Ctx},
    math::Transform,
    overlap::{Body, Meeting},
};

use crate::build::{ENDS, Failure, Made, at, bearing_at, beside, made};
use crate::spec::Bench;
use crate::turn::{Through, Turned, through};

/// How far a gap set by the figures themselves may come out off them, by rounding.
const EPS: f64 = 1e-6;
/// A half turn: a bar is the same solid every half turn, and goes back the way it came.
pub const HALF: f64 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Turning,
    Standing,
    TakingOut,
}

/// What two parts are to each other, said before anything is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Meant {
    /// Never to touch, and to keep this phase's gap.
    Apart,
    /// The shaft in its bore: may touch, and is drawn with the clearance between.
    Bearing,
    /// One standing on the other: must touch.
    Seated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    /// By the room a whole turn is held in, so for every angle of either at once.
    WholeRoom,
    /// By following the turn with no angle left out: of the one that turns, or of two that turn
    /// together in each of the four ways.
    Followed,
    /// By all the room a part fills on its way up.
    WayUp,
    /// The same, with the neighbouring bar at rest and not at any angle.
    WayUpAtRest,
    AsTheyStand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Clear,
    /// Touching, or as near as drawn, where that is meant.
    MeantContact,
    /// Apart, but nearer than the rule asks.
    TooClose,
    /// Apart as drawn, but the play in the bearings may close the gap.
    WithinPlay,
    /// Touching where that is not meant.
    StrayContact,
    Collision,
    NotSeated,
    /// Neither shown to be free nor found to meet.
    NotShown,
}

impl Verdict {
    pub fn ok(self) -> bool {
        matches!(self, Verdict::Clear | Verdict::MeantContact)
    }

    pub fn words(self) -> &'static str {
        match self {
            Verdict::Clear => "Trống",
            Verdict::MeantContact => "Tiếp xúc chủ đích",
            Verdict::TooClose => "Sát hơn ngưỡng",
            Verdict::WithinPlay => "Rơ gối có thể làm chạm",
            Verdict::StrayContact => "Chạm ngoài ý muốn",
            Verdict::Collision => "Va chạm",
            Verdict::NotSeated => "Không tựa vào nhau",
            Verdict::NotShown => "Chưa chứng minh được",
        }
    }
}

/// Two parts followed through a half turn.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Followed {
    /// How the two turn, where both can.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub way: Option<Way>,
    #[serde(flatten)]
    pub turned: Turned,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub phase: Phase,
    pub a: String,
    pub b: String,
    pub meant: Meant,
    pub how: How,
    /// The least gap found, nothing where they meet.
    pub gap_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_mm3: Option<f64>,
    /// What the play in the bearings leaves of the gap at worst.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_after_play_mm: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub followed: Vec<Followed>,
    pub verdict: Verdict,
}

#[derive(Clone, Debug)]
pub struct Reviewed {
    pub made: Made,
    pub pairs: Vec<Pair>,
    pub milliseconds: f64,
}

impl Reviewed {
    /// Whether nothing was found wrong on the nominal solids. It says no more than that.
    pub fn nominally_clear(&self) -> bool {
        self.pairs.iter().all(|p| p.verdict.ok())
    }

    pub fn wrong(&self) -> impl Iterator<Item = &Pair> {
        self.pairs.iter().filter(|p| !p.verdict.ok())
    }
}

/// The bars that come to a corner with bar `k`, those in line with it too.
pub fn neighbours(k: usize) -> Vec<usize> {
    let other = |&(a, b): &(usize, usize)| (a == k).then_some(b).or((b == k).then_some(a));
    let mut out: Vec<usize> = NEIGHBOURS.iter().filter_map(other).collect();
    out.sort_unstable();
    out
}

/// The solids of one mount, ready to be tried.
struct Parts {
    bar: Body,
    shaft: Body,
    support: Body,
    cap: Body,
    room: Body,
    section: Body,
    cap_way: Body,
    bar_way: Body,
    shaft_way: Body,
    frame: Body,
}

/// One solid where it stands, by name.
struct Thing<'a> {
    name: String,
    body: &'a Body,
    at: Transform,
}

/// The parts of a mount that never turn, or look the same as they do.
fn still<'a>(b: &Bench, p: &'a Parts, whole: &Transform, of: &str) -> Vec<Thing<'a>> {
    let mut out = vec![Thing {
        name: format!("trục{of}"),
        body: &p.shaft,
        at: *whole,
    }];
    for (end, side) in ENDS {
        for (name, body) in [("gối", &p.support), ("nắp gối", &p.cap)] {
            out.push(Thing {
                name: format!("{name}{of} {end}"),
                body,
                at: bearing_at(b, side).then(whole),
            });
        }
    }
    out
}

struct Trial<'a> {
    ctx: &'a Ctx,
    b: &'a Bench,
    own: usize,
    parts: &'a Parts,
    pairs: Vec<Pair>,
}

impl Trial<'_> {
    fn gap(&self, a: &Thing, b: &Thing) -> springrep::Result<(f64, Option<f64>, bool)> {
        let rel = b.at.then(&a.at.inverse());
        Ok(
            match ctx::overlap::meeting(self.ctx, a.body, b.body, &rel)? {
                Meeting::Shared(v) => (0.0, Some(v), false),
                Meeting::Touching => (0.0, None, true),
                Meeting::Apart(g) => (g, None, false),
            },
        )
    }

    /// Tries `a` and `b` as they stand, or on the way up if one of them is such a room.
    fn stand(
        &mut self,
        phase: Phase,
        how: How,
        meant: Meant,
        a: &Thing,
        b: &Thing,
    ) -> springrep::Result<()> {
        let (gap, shared, touching) = self.gap(a, b)?;
        let verdict = match (meant, shared, touching) {
            (_, Some(_), _) => Verdict::Collision,
            (Meant::Apart, _, true) => Verdict::StrayContact,
            (Meant::Apart, _, false) => Verdict::Clear,
            (Meant::Seated, _, true) => Verdict::MeantContact,
            (Meant::Seated, _, false) => Verdict::NotSeated,
            // Drawn with the clearance between, and found so.
            (Meant::Bearing, ..) if (gap - self.b.mount.clearance).abs() <= EPS => {
                Verdict::MeantContact
            }
            (Meant::Bearing, ..) => Verdict::NotShown,
        };
        self.pairs.push(Pair {
            phase,
            a: a.name.clone(),
            b: b.name.clone(),
            meant,
            how,
            gap_mm: gap,
            shared_mm3: shared,
            gap_after_play_mm: None,
            followed: Vec::new(),
            verdict,
        });
        Ok(())
    }

    /// Tries bar `k` through its turn against `other`: a part that does not turn, or bar `k2`.
    /// `loose` says how many of the two can move by the play of their bearings.
    fn turn(
        &mut self,
        k: usize,
        name: String,
        other: &Thing,
        other_bar: Option<usize>,
        loose: f64,
    ) -> springrep::Result<()> {
        let (b, parts) = (self.b, self.parts);
        let asked = b.digit.rules.min_gap;
        let room = |k| beside(b, k, 0.0);
        let (gap, _, _) = match other_bar {
            // Two such rooms are as far apart as their cuts: see `morph_one::build`.
            Some(n) => {
                let cut = |k| Thing {
                    name: String::new(),
                    body: &parts.section,
                    at: room(k),
                };
                self.gap(&cut(k), &cut(n))?
            }
            None => {
                let whole = Thing {
                    name: String::new(),
                    body: &parts.room,
                    at: room(k),
                };
                self.gap(&whole, other)?
            }
        };
        let mut pair = Pair {
            phase: Phase::Turning,
            a: name,
            b: other.name.clone(),
            meant: Meant::Apart,
            how: How::WholeRoom,
            gap_mm: gap,
            shared_mm3: None,
            gap_after_play_mm: None,
            followed: Vec::new(),
            verdict: Verdict::Clear,
        };
        if gap < asked.max(EPS) - EPS / 2.0 {
            pair.how = How::Followed;
            let reach = b.digit.reach();
            let two = [&parts.bar, other.body];
            let mut all = Vec::new();
            if let Some(n) = other_bar {
                for way in Way::ALL {
                    let both = matches!(way, Way::Alike | Way::Opposite);
                    let reach = if both { 2.0 * reach } else { reach };
                    let place = |t: f64| {
                        let [s, u] = way.angles(t);
                        [beside(b, k, s), beside(b, n, u)]
                    };
                    all.push((
                        Some(way),
                        through(self.ctx, two, HALF, reach, asked, place)?,
                    ));
                }
            } else {
                let place = |t: f64| [beside(b, k, t), other.at];
                all.push((None, through(self.ctx, two, HALF, reach, asked, place)?));
            }
            pair.gap_mm = all
                .iter()
                .map(|t| t.1.least_mm)
                .fold(f64::INFINITY, f64::min);
            let any = |f: fn(&Through) -> bool| all.iter().any(|t| f(&t.1.through));
            pair.verdict = if any(|t| matches!(t, Through::Meet { .. })) {
                Verdict::Collision
            } else if any(|t| matches!(t, Through::Slide { .. })) {
                Verdict::StrayContact
            } else if any(|t| matches!(t, Through::Open { .. })) {
                Verdict::NotShown
            } else if any(|t| matches!(t, Through::Close { .. })) {
                Verdict::TooClose
            } else {
                Verdict::Clear
            };
            let whole = all.into_iter();
            pair.followed = whole
                .map(|(way, turned)| Followed { way, turned })
                .collect();
        }
        let left = pair.gap_mm - loose * b.play();
        pair.gap_after_play_mm = Some(left.max(0.0));
        if pair.verdict == Verdict::Clear && left <= EPS {
            pair.verdict = Verdict::WithinPlay;
        }
        self.pairs.push(pair);
        Ok(())
    }

    fn all(&mut self) -> springrep::Result<()> {
        let (b, p, own) = (self.b, self.parts, self.own);
        let thing = |name: &str, body, at| Thing {
            name: name.into(),
            body,
            at,
        };
        let here = Transform::IDENTITY;
        let frame = thing("khung", &p.frame, here);
        let mine = still(b, p, &here, "");
        let (shaft, bearings) = mine.split_first().expect("a shaft comes first");
        let bar = "thanh";

        // The turn, against what is its own and the frame.
        for other in bearings.iter().chain([&frame]) {
            self.turn(own, bar.into(), other, None, 1.0)?;
        }
        // The shaft is round: as it stands is how it is at every angle.
        self.stand(Phase::Turning, How::WholeRoom, Meant::Apart, shaft, &frame)?;
        for other in bearings {
            self.stand(Phase::Turning, How::WholeRoom, Meant::Bearing, shaft, other)?;
        }

        // What stands on what.
        let stands = (Phase::Standing, How::AsTheyStand);
        for k in 0..ENDS.len() {
            let (support, cap) = (&bearings[2 * k], &bearings[2 * k + 1]);
            self.stand(stands.0, stands.1, Meant::Seated, support, &frame)?;
            self.stand(stands.0, stands.1, Meant::Seated, cap, support)?;
            self.stand(stands.0, stands.1, Meant::Apart, cap, &frame)?;
        }

        // The way out: the caps first, straight up, with the bar at rest; then bar and shaft.
        let up = (Phase::TakingOut, How::WayUp);
        let mut ways = Vec::new();
        for (end, side) in ENDS {
            let name = format!("nắp gối {end}, nhấc ra");
            ways.push(thing(&name, &p.cap_way, bearing_at(b, side)));
        }
        let rest = thing("thanh lúc nghỉ", &p.bar, here);
        for (k, way) in ways.iter().enumerate() {
            self.stand(up.0, up.1, Meant::Apart, way, &frame)?;
            self.stand(up.0, up.1, Meant::Apart, way, &rest)?;
            self.stand(up.0, up.1, Meant::Bearing, way, shaft)?;
            self.stand(up.0, up.1, Meant::Seated, way, &bearings[2 * k])?;
        }
        ways.push(thing("thanh, nhấc ra", &p.bar_way, here));
        ways.push(thing("trục, nhấc ra", &p.shaft_way, here));
        for k in 0..ENDS.len() {
            let support = &bearings[2 * k];
            self.stand(up.0, up.1, Meant::Apart, &ways[2], support)?;
            self.stand(up.0, up.1, Meant::Bearing, &ways[3], support)?;
        }
        self.stand(up.0, up.1, Meant::Apart, &ways[2], &frame)?;
        self.stand(up.0, up.1, Meant::Apart, &ways[3], &frame)?;

        for n in neighbours(own) {
            let id = SEGMENTS[n];
            let there = beside(b, n, 0.0);
            let theirs = still(b, p, &there, &format!(" {id}"));
            let their_bar = thing(&format!("thanh {id}"), &p.bar, there);
            self.turn(own, bar.into(), &their_bar, Some(n), 2.0)?;
            for (k, other) in theirs.iter().enumerate() {
                // Their shaft has play of its own.
                let loose = if k == 0 { 2.0 } else { 1.0 };
                self.turn(own, bar.into(), other, None, loose)?;
            }
            for (k, other) in mine.iter().enumerate() {
                let loose = if k == 0 { 2.0 } else { 1.0 };
                self.turn(n, their_bar.name.clone(), other, None, loose)?;
                for theirs in &theirs {
                    self.stand(stands.0, stands.1, Meant::Apart, other, theirs)?;
                }
            }
            let any_angle = thing(&format!("thanh {id} ở mọi góc"), &p.room, there);
            for way in &ways {
                for theirs in &theirs {
                    self.stand(up.0, up.1, Meant::Apart, way, theirs)?;
                }
                let before = self.pairs.len();
                self.stand(up.0, up.1, Meant::Apart, way, &any_angle)?;
                if !self.pairs[before].verdict.ok() {
                    self.pairs.pop();
                    self.stand(up.0, How::WayUpAtRest, Meant::Apart, way, &their_bar)?;
                }
            }
        }
        Ok(())
    }
}

/// Makes the solids of `b` and tries them all. The figures were found to make a trial.
pub fn review(ctx: &Ctx, b: &Bench) -> Result<Reviewed, Failure> {
    let start = Instant::now();
    let made = made(ctx, b)?;
    let kernel = at("Thử va chạm");
    let u = &made.unit;
    let body = |s: &springrep::topo::Brep| Body::new(s.clone()).map_err(&kernel);
    let parts = Parts {
        bar: body(&u.bar)?,
        shaft: body(&u.shaft)?,
        support: body(&u.support)?,
        cap: body(&u.cap)?,
        room: body(&u.room)?,
        section: body(&u.section)?,
        cap_way: body(&u.cap_way)?,
        bar_way: body(&u.bar_way)?,
        shaft_way: body(&u.shaft_way)?,
        frame: body(&made.frame)?,
    };
    let mut trial = Trial {
        ctx,
        b,
        own: b.bar().expect("the figures were looked at first"),
        parts: &parts,
        pairs: Vec::new(),
    };
    trial.all().map_err(&kernel)?;
    let pairs = trial.pairs;
    Ok(Reviewed {
        made,
        pairs,
        milliseconds: start.elapsed().as_secs_f64() * 1000.0,
    })
}
