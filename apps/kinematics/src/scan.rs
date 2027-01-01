//! Whether the bodies of a mechanism run into each other anywhere on the driver's way, and not only
//! at angles that were looked at.
//!
//! Every pair of bodies is gone over on its own, and every pair is told of. A pair's way is taken in
//! pieces. For a piece it is either proved from the two skins that the surfaces stay apart (see
//! `near.rs`), or the exact shapes are asked where the skins cannot tell, or the piece is halved. No
//! piece is let go of without an answer: where the calls, the time or the least length of a piece run
//! out, what is left is told as not shown.
//!
//! What is said here is of the nominal shapes of rigid bodies on ideal joints. Nothing is said of
//! forces, of speed, of play or of tolerances of making, and nothing is called safe.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use springrep::ctx::{self, Ctx};
use springrep::distance::Selection;
use springrep::math::{Transform, Vec3};
use springrep::overlap::{Body as Exact, Meeting};
use springrep::topo::Brep;

use crate::course::Course;
pub use crate::course::TIGHT;
use crate::enclose::Span;
use crate::mechanism::{Kind, between};
use crate::near::Place;
use crate::num::Interval;
use crate::shared::{Held, Two};
use crate::skin::{LEVELS, NoSkin, Skin};
use crate::solve::{NoPose, Solver};
use crate::wall::{self, Unfit};

/// Named with every report: another version may cut the way up otherwise.
pub const VERSION: &str = "scan/1";
/// How far past its bound a travel, mm, or an angle, radians, still counts as at it.
pub const BOUND_MM: f64 = 1e-6;
pub const BOUND_RAD: f64 = 1e-9;

/// Where two bodies are meant to touch: a round space that goes with one of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// In the axes of the body it goes with.
    pub origin: Vec3,
    pub axis: Vec3,
    pub radius: f64,
    /// Its ends along the axis, from the origin.
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub a: usize,
    pub b: usize,
    /// The body the region goes with: `a` or `b`.
    pub on: usize,
    pub region: Region,
    /// How deep one may go into the other there, mm: how far a point that both hold may be from the
    /// surface of either.
    pub depth: f64,
}

#[derive(Clone, Debug)]
pub struct Settings {
    /// The part of the driver's way to go over, degrees.
    pub from: f64,
    pub to: f64,
    /// Bodies that keep more than this between them are clear, mm.
    pub gap: f64,
    /// No piece is made shorter than this, degrees.
    pub shortest: f64,
    /// Nor is any begun with that is longer.
    pub longest: f64,
    /// Gaps are told up to this, mm. One that is wider is told as at least as wide.
    pub told_to: f64,
    /// How often the exact shapes may be asked in all, to settle pieces. A few more calls for each
    /// pair that is near go to telling the least distance and what is shared.
    pub kernel_calls: u64,
    /// How many pairs of boxes may be looked at in all.
    pub node_visits: u64,
    /// How long it may take. A report that ran into this can come out otherwise the next time.
    pub wall_time: Option<Duration>,
    pub threads: usize,
    /// Told how much of the way is settled so far over all pairs, in parts of [`WHOLE`]. It never goes
    /// down, and ends at [`WHOLE`] where there is a report.
    pub progress: Option<Arc<AtomicU32>>,
}

/// What [`Settings::progress`] comes to in the end.
pub const WHOLE: u32 = 10_000;

impl Settings {
    pub fn over(from: f64, to: f64) -> Settings {
        Settings {
            from,
            to,
            gap: 1e-6,
            shortest: 1e-4,
            longest: 22.5,
            told_to: 1.0,
            kernel_calls: 20_000,
            node_visits: 2_000_000_000,
            wall_time: None,
            threads: 4,
            progress: None,
        }
    }
}

/// How two bodies stand to each other over the whole way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Proved to keep more than the least gap between them at every angle.
    Clear,
    /// They touch where no contact was told of, and were not seen to share anything.
    Touching,
    /// They touch where they are meant to, no deeper than was allowed, and are clear elsewhere.
    Contact,
    /// They take up the same room at some angle: there is a witness.
    Overlap,
    /// Neither shown clear nor seen to overlap somewhere on the way.
    Inconclusive,
}

/// Which budget ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Budget {
    KernelCalls,
    NodeVisits,
    WallTime,
}

/// Why nothing was shown of a piece.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The mechanism has no pose there, or none that could be proved.
    NoPose,
    Budget(Budget),
    /// The piece is as short as they are made.
    Shortest,
    /// The two are nearer than the finest triangles can tell, though the exact shapes are apart at the
    /// angles that were asked.
    Coarse,
    /// The exact shapes could not be asked.
    Kernel(String),
    /// A solid could not be made into triangles that close.
    NoSkin(String),
}

/// What is known of a pair over a piece of the way.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// They come no nearer than this, mm.
    Clear {
        at_least: f64,
    },
    /// They touch, or may. Where it is proved, they share nothing at any angle of the piece; else
    /// that was only seen at the angles asked.
    Touching {
        proved: bool,
    },
    /// They touch, or may, inside a contact that was told of, no deeper than this, mm. Where
    /// `elsewhere`, they may touch outside it too, without sharing anything there.
    Contact {
        depth: f64,
        elsewhere: bool,
    },
    /// They share something at angles of this piece.
    Overlap,
    Unsettled(Why),
}

impl State {
    pub fn is_settled(&self) -> bool {
        !matches!(
            self,
            State::Unsettled(_) | State::Touching { proved: false }
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Degrees.
    pub from: f64,
    pub to: f64,
    pub state: State,
}

/// A stretch over which two bodies share material.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlap {
    /// The first angle at which they do lies in here, degrees. Both ends are one where they do from
    /// the start.
    pub first: (f64, f64),
    /// And the last in here.
    pub last: (f64, f64),
    /// The angle at which they were seen to share the most, the smallest where several tie.
    pub witness: f64,
    /// How much that is, mm³, by the exact shapes.
    pub shared_mm3: f64,
    /// The box round what they share there, in the axes of the world.
    pub room: Option<[Vec3; 2]>,
}

/// The least distance that was measured, by the exact shapes, and the smallest angle at which it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub mm: f64,
    pub at: f64,
}

/// How something was found out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Method {
    /// The two never move against each other: the exact shapes were asked once.
    ExactOnce,
    /// Bounds on the distance over whole pieces of the way, from triangles and boxes.
    Bounds,
    /// What never changes between two bodies that go in one plane, along one line or about one.
    Unchanging,
    /// The exact shapes at single angles.
    ExactPoses,
    /// How much deeper any point can get in a contact, from an angle at which it is known how deep
    /// they are.
    Drift,
    /// The joint keeps the roller on the wall of its cam, and neither solid has anything that could
    /// get past the other there: see [`crate::wall::seat`].
    HeldByJoint,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::ExactOnce => "exact-once",
            Method::Bounds => "certified-bounds",
            Method::Unchanging => "unchanging-separation",
            Method::ExactPoses => "exact-poses",
            Method::Drift => "bounded-drift",
            Method::HeldByJoint => "held-by-joint",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effort {
    /// Pieces of the way that were tried.
    pub intervals: u64,
    pub node_visits: u64,
    pub kernel_calls: u64,
    /// Of a pair: how long was worked on it. Of a report: from beginning to end.
    pub milliseconds: f64,
    /// How much of the work the exact shapes took, all threads together.
    pub kernel_milliseconds: f64,
}

/// The triangles a scan was done with: each skin that was made, at every fineness, once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mesh {
    /// Solids that got one. Bodies that share a solid share its skins.
    pub solids: usize,
    pub triangles: usize,
    /// The most triangles of any one skin.
    pub largest: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub a: usize,
    pub b: usize,
    pub status: Status,
    /// The whole way asked for, in order, without holes. Neighbours of one kind are joined.
    pub pieces: Vec<Piece>,
    /// Over all clear pieces, how near they come at most, mm: a proved bound.
    pub at_least: Option<f64>,
    pub seen: Option<Seen>,
    /// How deep a contact may be at most, mm.
    pub depth: Option<f64>,
    pub overlaps: Vec<Overlap>,
    /// The smallest angle at which the exact shapes were seen to touch, where they do in no contact that was told of, and
    /// whether every piece of the way is such.
    pub touches: Option<(f64, bool)>,
    /// Pieces of which nothing is shown, and how long they are together, degrees.
    pub unsettled: usize,
    pub unsettled_degrees: f64,
    pub methods: Vec<Method>,
    /// Some triangles were measured at points against a surface that has no closed form here.
    pub measured_skin: bool,
    pub effort: Effort,
}

/// Whether a joint keeps within its bounds.
#[derive(Clone, Debug, PartialEq)]
pub enum Bounds {
    /// It has none.
    Free,
    Within,
    /// It goes past one: the first angle at which it does lies in `first`. `at` is where it was seen
    /// farthest past, the smallest angle where several tie, and `value` what it is there.
    Past {
        first: (f64, f64),
        at: f64,
        value: f64,
    },
    /// Nothing is shown over these pieces, and it was not seen to go past.
    Unsettled(Vec<(f64, f64)>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct JointReach {
    pub joint: usize,
    /// All values it has where the way was proved: radians, or mm.
    pub values: Option<Interval>,
    pub bounds: Bounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// Every pair is settled by proof over the whole way asked for. Not that none overlaps.
    Continuous,
    Partial,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub version: &'static str,
    pub from: f64,
    pub to: f64,
    pub coverage: Coverage,
    /// Pieces of the way over which no pose is proved, and why the way ends there where it does.
    pub no_pose: Vec<(f64, f64)>,
    pub ends: Option<NoPose>,
    /// All pairs there are, `a` before `b`, in order.
    pub pairs: Vec<Pair>,
    /// Bodies without a solid: no pair of theirs is told of.
    pub without_solid: Vec<usize>,
    /// Cams and rollers whose solids are not of the kind their joint alone settles: their pairs were
    /// gone over like all others.
    pub unfit: Vec<(usize, Unfit)>,
    pub joints: Vec<JointReach>,
    /// Over all pairs: pieces not settled, and how long they are together, degrees.
    pub unsettled: usize,
    pub unsettled_degrees: f64,
    /// Whether time ran out before all was done: with more of it some piece might be settled, or
    /// some bound told tighter.
    pub out_of_time: bool,
    pub effort: Effort,
    pub mesh: Mesh,
}

impl Report {
    pub fn pair(&self, a: usize, b: usize) -> Option<&Pair> {
        let (a, b) = (a.min(b), a.max(b));
        self.pairs.iter().find(|p| (p.a, p.b) == (a, b))
    }

    pub fn count(&self, status: Status) -> usize {
        self.pairs.iter().filter(|p| p.status == status).count()
    }

    /// The report without what differs from run to run: how long things took.
    pub fn untimed(&self) -> Report {
        let mut out = self.clone();
        let own = out.pairs.iter_mut().map(|p| &mut p.effort);
        for e in own.chain([&mut out.effort]) {
            (e.milliseconds, e.kernel_milliseconds) = (0.0, 0.0);
        }
        out
    }
}

/// Why there is no report.
#[derive(Clone, Debug, PartialEq)]
pub enum Stopped {
    Canceled,
    /// What was asked for makes no sense.
    Wrong(String),
}

/// One solid, however many bodies are made of it.
pub(crate) struct Made {
    brep: Arc<Brep>,
    skins: [OnceLock<Result<Arc<Skin>, NoSkin>>; LEVELS.len()],
    exact: OnceLock<Result<Exact, springrep::Error>>,
}

/// Spans that were asked for, by the bits of both ends, and nothing where there is no proof.
type Spans = BTreeMap<(u64, u64), Option<Arc<Span>>>;

/// What all pairs share.
pub(crate) struct Scene<'a> {
    pub ctx: &'a Ctx,
    pub solver: &'a Solver,
    pub settings: &'a Settings,
    made: Vec<Made>,
    /// Per body, its solid.
    of: Vec<Option<usize>>,
    /// Pieces of the way that are proved to have poses, degrees.
    pub base: Vec<(f64, f64)>,
    pub no_pose: Vec<(f64, f64)>,
    /// Pairs, the smaller first, of a cam and its roller that can only meet where the joint has
    /// them, and how deep they get there at most, mm.
    pub seated: BTreeMap<(usize, usize), f64>,
    spans: Mutex<Spans>,
    began: Instant,
}

impl Scene<'_> {
    /// The skin of `body` at `level`, or the finest there is before it.
    pub fn skin(&self, body: usize, level: usize) -> Result<Arc<Skin>, NoSkin> {
        let m = &self.made[self.of[body].expect("only bodies with a solid are paired")];
        m.skins[level]
            .get_or_init(|| {
                if level > 0 {
                    let before = self.skin(body, level - 1)?;
                    // All that is flat is as good as it gets, and there is an end to how many
                    // triangles are worth it.
                    if before.most() <= FLAT || before.leaves.len() > MOST_LEAVES {
                        return Ok(before);
                    }
                }
                Skin::new(self.ctx, &m.brep, LEVELS[level]).map(Arc::new)
            })
            .clone()
    }

    /// The triangles there are by now.
    fn mesh(&self) -> Mesh {
        let mut out = Mesh::default();
        for m in &self.made {
            let made = m.skins.iter().filter_map(|s| s.get()?.as_ref().ok());
            // Where a skin could not get better, the next level is the same one again.
            let mut skins: Vec<&Arc<Skin>> = made.collect();
            skins.dedup_by(|b, a| Arc::ptr_eq(a, b));
            let sizes = skins.iter().map(|s| s.leaves.len());
            out.solids += usize::from(!skins.is_empty());
            out.triangles += sizes.clone().sum::<usize>();
            out.largest = out.largest.max(sizes.max().unwrap_or(0));
        }
        out
    }

    /// The exact shapes of `a` and `b`, with `b` placed by `rel` in the axes of `a`.
    pub fn meeting(&self, [a, b]: [usize; 2], rel: &Transform) -> springrep::Result<Meeting> {
        let exact = |body: usize| {
            let m = &self.made[self.of[body].expect("only bodies with a solid are paired")];
            let made = m.exact.get_or_init(|| Exact::new((*m.brep).clone()));
            made.as_ref().map_err(Clone::clone)
        };
        ctx::overlap::meeting(self.ctx, exact(a)?, exact(b)?, rel)
    }

    /// What the exact shapes share, held against `places` and the depth `allowed` in them.
    pub fn held(
        &self,
        [a, b]: [usize; 2],
        rel: &Transform,
        places: &[Place],
        allowed: f64,
    ) -> springrep::Result<Held> {
        let of = |body: usize| {
            &*self.made[self.of[body].expect("only bodies with a solid are paired")].brep
        };
        let skin = |body: usize| self.skin(body, FINE_ENOUGH);
        let (Ok(x), Ok(y)) = (skin(a), skin(b)) else {
            return Ok(Held::Unsure);
        };
        let two = Two {
            ctx: self.ctx,
            breps: [of(a), of(b)],
            skins: [&x, &y],
            rel: *rel,
        };
        two.held(places, allowed)
    }

    /// How far apart the exact shapes are.
    pub fn distance(&self, [a, b]: [usize; 2], rel: &Transform) -> springrep::Result<f64> {
        let of = |body: usize| {
            &self.made[self.of[body].expect("only bodies with a solid are paired")].brep
        };
        distance(self.ctx, of(a), of(b), rel)
    }

    /// The box round what the two share, in the axes of the world.
    pub fn room(&self, [a, b]: [usize; 2], at: [&Transform; 2]) -> springrep::Result<[Vec3; 2]> {
        let placed = |body: usize, t: &Transform| {
            let m = &self.made[self.of[body].expect("only bodies with a solid are paired")];
            let mut b = (*m.brep).clone();
            b.transform(t);
            b
        };
        let both = ctx::boolean::intersection(self.ctx, &placed(a, at[0]), &placed(b, at[1]))?;
        let room = ctx::measure::bbox(self.ctx, &both)?;
        Ok([room.min, room.max])
    }

    pub fn span(&self, from: f64, to: f64) -> Option<Arc<Span>> {
        let key = (from.to_bits(), to.to_bits());
        let kept = self.spans.lock().expect("no thread stops holding it");
        if let Some(s) = kept.get(&key) {
            return s.clone();
        }
        drop(kept);
        // Two threads may both work it out: they come to the same.
        let made = self.solver.span(from, to).ok().flatten().map(Arc::new);
        let mut kept = self.spans.lock().expect("no thread stops holding it");
        kept.insert(key, made.clone());
        made
    }

    pub fn check(&self) -> Result<(), Stopped> {
        if self.ctx.is_canceled() {
            Err(Stopped::Canceled)
        } else {
            Ok(())
        }
    }

    pub fn late(&self) -> bool {
        let most = self.settings.wall_time;
        most.is_some_and(|t| self.began.elapsed() >= t)
    }
}

/// Triangles this near to the surface are not made finer, mm.
const FLAT: f64 = 1e-9;
/// Nor are more than this many: ten times as many may come of it.
const MOST_LEAVES: usize = 40_000;
/// The level of the skins that are asked how deep a point is.
const FINE_ENOUGH: usize = 2;
/// Figures that differ by no more than this, mm or radians, count as one where the angle of the least
/// or the most is told. At mirrored angles they are the same but for the last digits, and which of
/// them is lower there is not the same on every machine.
pub(crate) const SAME: f64 = 1e-9;

/// Of `(figure, angle)` the one at the smallest angle of all whose figure is the least or no more than
/// `same` above it. It takes all of them at once: one that went from each to the next lower one would
/// hang on their order.
pub(crate) fn first_least(all: &[(f64, f64)], same: f64) -> Option<(f64, f64)> {
    let least = all.iter().map(|x| x.0).reduce(f64::min)?;
    let tied = all.iter().filter(|x| x.0 <= least + same);
    tied.min_by(|x, y| x.1.total_cmp(&y.1).then(x.0.total_cmp(&y.0)))
        .copied()
}

/// How much of the way has been gone over by all pairs together.
struct Gone<'a> {
    told: Option<&'a AtomicU32>,
    whole: f64,
    now: Mutex<f64>,
}

impl Gone<'_> {
    fn add(&self, degrees: f64) {
        let Some(told) = self.told else {
            return;
        };
        let mut now = self.now.lock().expect("no thread stops holding it");
        *now += degrees;
        // The last part is only told once the report is there.
        let part = (*now / self.whole).min(1.0) * f64::from(WHOLE - 1);
        told.fetch_max(part as u32, Ordering::Relaxed);
    }
}

fn wrong<T>(m: impl Into<String>) -> Result<T, Stopped> {
    Err(Stopped::Wrong(m.into()))
}

fn sound(
    solver: &Solver,
    solids: usize,
    contacts: &[Contact],
    s: &Settings,
) -> Result<(), Stopped> {
    let n = solver.mechanism().bodies.len();
    if solids != n {
        return wrong(format!("{n} bodies and {solids} solids"));
    }
    let (least, most) = solver.range();
    if !(s.from < s.to && s.from >= least && s.to <= most) {
        return wrong("the way asked for is not within the one the mechanism was made ready for");
    }
    let positive = [s.shortest, s.longest, s.told_to];
    if !(positive.iter().all(|v| v.is_finite() && *v > 0.0) && s.gap >= 0.0 && s.gap < s.told_to) {
        return wrong("a length of a piece or a gap is not above nothing");
    }
    for c in contacts {
        let r = &c.region;
        let joined = c.a != c.b && c.a < n && c.b < n && (c.on == c.a || c.on == c.b);
        let round = r.radius > 0.0 && r.from < r.to && r.axis.unit().is_some();
        if !joined || !round || c.depth.is_nan() || c.depth < 0.0 {
            return wrong("a contact is not between two bodies, or its region is empty");
        }
    }
    Ok(())
}

/// Goes over the way of `solver` from `settings.from` to `settings.to`, degrees, with body `k` made
/// of `solids[k]` in that body's own axes. Bodies given the same solid share its triangles.
pub fn scan(
    ctx: &Ctx,
    solver: &Solver,
    solids: &[Option<Arc<Brep>>],
    contacts: &[Contact],
    settings: &Settings,
) -> Result<Report, Stopped> {
    let began = Instant::now();
    sound(solver, solids.len(), contacts, settings)?;
    let (from, to) = (settings.from, settings.to);
    let (scene, unfit) = scene(ctx, solver, solids, settings, began)?;
    let joints = joints(&scene)?;
    let n = solids.len();
    let there = |k: &usize| solids[*k].is_some();
    let couples: Vec<(usize, usize)> = (0..n)
        .filter(there)
        .flat_map(|a| (a + 1..n).filter(there).map(move |b| (a, b)))
        .collect();
    let gone = Gone {
        told: settings.progress.as_deref(),
        whole: couples.len() as f64 * (to - from),
        now: Mutex::new(0.0),
    };
    let mut courses: Vec<Course> = couples
        .iter()
        .map(|&(a, b)| Course::new(&scene, a, b, contacts))
        .collect();
    for c in &courses {
        gone.add(c.hopeless());
    }
    // Everyone gets an even share of the budgets. What some leave over goes to those whose share
    // was not enough, so that it does not matter who came first.
    let (mut calls, mut visits) = (settings.kernel_calls, settings.node_visits);
    loop {
        let open = courses.iter().filter(|c| !c.is_done()).count() as u64;
        let share = |left: u64| left.checked_div(open).unwrap_or(0);
        if scene.late() {
            courses.iter_mut().for_each(Course::out_of_time);
            break;
        }
        if open == 0 || (share(calls) == 0 && share(visits) == 0) {
            break;
        }
        let share = [share(calls), share(visits)];
        let before: Vec<[u64; 2]> = courses.iter().map(Course::spent).collect();
        on_threads(settings.threads, &mut courses, |c| {
            c.go(share, &|degrees| gone.add(degrees))
        })?;
        let mut moved = false;
        for (c, b) in courses.iter().zip(before) {
            let now = c.spent();
            calls = calls.saturating_sub(now[0] - b[0]);
            visits = visits.saturating_sub(now[1] - b[1]);
            moved |= now != b;
        }
        if !moved {
            break;
        }
    }
    on_threads(settings.threads, &mut courses, Course::finish)?;
    let out_of_time = courses.iter().any(Course::is_late);
    let pairs: Vec<Pair> = courses.into_iter().map(Course::told).collect();
    let mut effort = Effort::default();
    for p in &pairs {
        effort.intervals += p.effort.intervals;
        effort.node_visits += p.effort.node_visits;
        effort.kernel_calls += p.effort.kernel_calls;
        effort.kernel_milliseconds += p.effort.kernel_milliseconds;
    }
    effort.milliseconds = began.elapsed().as_secs_f64() * 1e3;
    let unsettled = pairs.iter().map(|p| p.unsettled).sum();
    let whole = scene.no_pose.is_empty() && unsettled == 0;
    let reach = solver.reach();
    let past = |end: Option<(f64, NoPose)>| end.map(|e| e.1);
    let report = Report {
        version: VERSION,
        from,
        to,
        coverage: if whole {
            Coverage::Continuous
        } else {
            Coverage::Partial
        },
        ends: match scene.no_pose.is_empty() {
            true => None,
            false => past(reach.above).or(past(reach.below)),
        },
        no_pose: scene.no_pose.clone(),
        without_solid: (0..n).filter(|k| solids[*k].is_none()).collect(),
        unfit,
        joints,
        unsettled,
        unsettled_degrees: pairs.iter().map(|p| p.unsettled_degrees).sum(),
        pairs,
        out_of_time,
        effort,
        mesh: scene.mesh(),
    };
    if let Some(told) = &settings.progress {
        told.fetch_max(WHOLE, Ordering::Relaxed);
    }
    Ok(report)
}

/// How far apart `a` and `b` are, with `b` placed by `rel` in the axes of `a`.
fn distance(ctx: &Ctx, a: &Brep, b: &Brep, rel: &Transform) -> springrep::Result<f64> {
    let mut placed = b.clone();
    placed.transform(rel);
    let (on_a, on_b) = (Selection::body(a), Selection::body(&placed));
    Ok(ctx::distance::closest(ctx, a, &on_a, &placed, &on_b)?.distance)
}

/// All that is looked at, and what [`seats`] says of the cams that are not such.
#[allow(clippy::type_complexity)]
fn scene<'a>(
    ctx: &'a Ctx,
    solver: &'a Solver,
    solids: &[Option<Arc<Brep>>],
    settings: &'a Settings,
    began: Instant,
) -> Result<(Scene<'a>, Vec<(usize, Unfit)>), Stopped> {
    let pieces = [settings.longest, settings.shortest];
    let cover = solver
        .cover(settings.from, settings.to, pieces, |_| !ctx.is_canceled())
        .ok_or(Stopped::Canceled)?;
    let mut made: Vec<Made> = Vec::new();
    let mut of = Vec::with_capacity(solids.len());
    for s in solids {
        let Some(s) = s else {
            of.push(None);
            continue;
        };
        let known = made.iter().position(|m| Arc::ptr_eq(&m.brep, s));
        of.push(Some(known.unwrap_or_else(|| {
            made.push(Made {
                brep: s.clone(),
                skins: Default::default(),
                exact: OnceLock::new(),
            });
            made.len() - 1
        })));
    }
    let (seated, unfit) = seats(solver, solids, settings.gap);
    let base: Vec<(f64, f64)> = cover.proved.iter().map(|s| (s.from, s.to)).collect();
    let kept = cover.proved.into_iter();
    let spans = kept.map(|s| ((s.from.to_bits(), s.to.to_bits()), Some(Arc::new(s))));
    let scene = Scene {
        ctx,
        solver,
        settings,
        made,
        of,
        base,
        no_pose: cover.left,
        seated,
        spans: Mutex::new(spans.collect()),
        began,
    };
    Ok((scene, unfit))
}

/// How far apart the bodies `a` and `b` are at `angle`, degrees, by the exact shapes: what
/// [`Seen::mm`] is at [`Seen::at`]. `None` where there is no such pose, or a solid is missing.
pub fn apart_at(
    ctx: &Ctx,
    solver: &Solver,
    solids: &[Option<Arc<Brep>>],
    [a, b]: [usize; 2],
    angle: f64,
) -> springrep::Result<Option<f64>> {
    let (Some(Some(on)), Some(Some(other)), Ok(p)) =
        (solids.get(a), solids.get(b), solver.pose(angle))
    else {
        return Ok(None);
    };
    distance(ctx, on, other, &p.bodies[b].then(&p.bodies[a].inverse())).map(Some)
}

/// Whether the bodies `a` and `b` are shown to stay at least `mm` apart from `settings.from` to
/// `settings.to`, which is cut up as finely as that takes. What a scan tells as [`Pair::at_least`]
/// hangs on how it happened to cut up the way; this is for one that was told by another. What it looks
/// at is taken off `settings.node_visits`, and where that runs out nothing is shown.
pub fn stays_apart(
    ctx: &Ctx,
    solver: &Solver,
    solids: &[Option<Arc<Brep>>],
    contacts: &[Contact],
    settings: &mut Settings,
    [a, b]: [usize; 2],
    mm: f64,
) -> Result<bool, Stopped> {
    sound(solver, solids.len(), contacts, settings)?;
    let there = |k: usize| solids.get(k).is_some_and(Option::is_some);
    if a == b || !there(a) || !there(b) || !(0.0..=settings.told_to).contains(&mm) {
        return Ok(false);
    }
    let (scene, _) = scene(ctx, solver, solids, settings, Instant::now())?;
    if !scene.no_pose.is_empty() {
        return Ok(false);
    }
    let mut course = Course::new(&scene, a.min(b), a.max(b), contacts).aimed(mm);
    course.go([settings.kernel_calls, settings.node_visits], &|_| {})?;
    course.finish()?;
    let found = course.told();
    drop(scene);
    settings.node_visits = settings
        .node_visits
        .saturating_sub(found.effort.node_visits);
    Ok(found.status == Status::Clear && found.at_least.is_some_and(|least| least >= mm))
}

/// Each cam and its roller: those whose joint alone says that they share nothing, and why the others
/// are not such.
#[allow(clippy::type_complexity)]
fn seats(
    solver: &Solver,
    solids: &[Option<Arc<Brep>>],
    gap: f64,
) -> (BTreeMap<(usize, usize), f64>, Vec<(usize, Unfit)>) {
    let m = solver.mechanism();
    let (mut seated, mut unfit) = (BTreeMap::new(), Vec::new());
    for (k, j) in m.joints.iter().enumerate() {
        let (Some(cam), Some(a), Some(b)) = (&j.cam, &solids[j.a], &solids[j.b]) else {
            continue;
        };
        let rel = between(j, &m.bodies[j.a].placed, &m.bodies[j.b].placed);
        match wall::seat(cam, (a, &j.on_a), (b, &j.on_b), &rel, gap) {
            Ok(deep) => {
                let old = seated.insert((j.a.min(j.b), j.a.max(j.b)), deep);
                // Two joints between one pair both hold: the one that says more counts.
                if let Some(old) = old.filter(|o| *o < deep) {
                    seated.insert((j.a.min(j.b), j.a.max(j.b)), old);
                }
            }
            Err(why) => unfit.push((k, why)),
        }
    }
    (seated, unfit)
}

/// The cams of `solver` whose solids are not such that the roller touches them as its joint says it
/// does, and why. Told by the solids, in the order of the bodies, and by no pose: it is so at every
/// angle.
pub fn unfit(solver: &Solver, solids: &[Option<Arc<Brep>>]) -> Vec<(usize, Unfit)> {
    seats(solver, solids, Settings::over(0.0, 0.0).gap).1
}

/// Does `work` on all of `items`, on at most `threads` threads. What comes of an item does not
/// depend on which thread has it, nor on when.
fn on_threads<T: Send>(
    threads: usize,
    items: &mut [T],
    work: impl Fn(&mut T) -> Result<(), Stopped> + Sync,
) -> Result<(), Stopped> {
    let there = std::thread::available_parallelism().map_or(1, |n| n.get());
    let threads = threads.clamp(1, there).min(items.len().max(1));
    let queue: Vec<Mutex<&mut T>> = items.iter_mut().map(Mutex::new).collect();
    let next = AtomicUsize::new(0);
    let run = || -> Result<(), Stopped> {
        while let Some(item) = queue.get(next.fetch_add(1, Ordering::Relaxed)) {
            work(&mut item.lock().expect("each item is taken once"))?;
        }
        Ok(())
    };
    std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(run)).collect();
        let own = run();
        let mut all = vec![own];
        for o in others {
            match o.join() {
                Ok(done) => all.push(done),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        all.into_iter().collect()
    })
}

/// Whether each joint keeps within its bounds over the part of the way that has poses.
fn joints(scene: &Scene) -> Result<Vec<JointReach>, Stopped> {
    let all = &scene.solver.mechanism().joints;
    let mut out = Vec::with_capacity(all.len());
    for (k, j) in all.iter().enumerate() {
        let spans = scene.base.iter().filter_map(|&(a, b)| scene.span(a, b));
        let values = spans.map(|s| s.values[k]).reduce(|x, y| Interval {
            lo: x.lo.min(y.lo),
            hi: x.hi.max(y.hi),
        });
        let bounds = if !j.kind.has_value() || (j.min.is_none() && j.max.is_none()) {
            Bounds::Free
        } else {
            let slack = match j.kind {
                Kind::Revolute => BOUND_RAD,
                _ => BOUND_MM,
            };
            let least = j.min.unwrap_or(f64::NEG_INFINITY) - slack;
            let most = j.max.unwrap_or(f64::INFINITY) + slack;
            keeps(scene, k, least, most)?
        };
        out.push(JointReach {
            joint: k,
            values: values.filter(|_| j.kind.has_value()),
            bounds,
        });
    }
    Ok(out)
}

fn keeps(scene: &Scene, joint: usize, least: f64, most: f64) -> Result<Bounds, Stopped> {
    // How far past a bound the joint is: nothing or less where it is within.
    let past = |v: f64| (least - v).max(v - most);
    let at = |deg: f64| scene.solver.pose(deg).ok().map(|p| p.joints[joint].value);
    let mut gone: Vec<(f64, f64)> = Vec::new();
    let mut first: Option<(f64, f64)> = None;
    let mut open: Vec<(f64, f64)> = scene.no_pose.clone();
    for &(a, b) in &scene.base {
        let mut left = vec![(a, b)];
        while let Some((a, b)) = left.pop() {
            scene.check()?;
            let span = scene.span(a, b);
            if span.is_some_and(|s| past(s.values[joint].lo).max(past(s.values[joint].hi)) <= 0.0) {
                continue;
            }
            for deg in [a, a + (b - a) / 2.0, b] {
                if let Some(v) = at(deg)
                    && past(v) > 0.0
                {
                    gone.push((-past(v), deg));
                    // All before this piece is within, or was not shown to be.
                    if first.is_none_or(|f| deg < f.1) {
                        first = Some((first.map_or(a, |f| f.0.min(a)), deg));
                    }
                }
            }
            let known = first.is_some_and(|f| a >= f.1);
            if known || b - a <= scene.settings.shortest {
                if first.is_none() {
                    open.push((a, b));
                }
                continue;
            }
            // Nothing before `a` goes past, so the first angle is in here or later.
            if let Some(f) = &mut first {
                f.0 = f.0.max(a);
            }
            let mid = a + (b - a) / 2.0;
            left.extend([(mid, b), (a, mid)]);
        }
    }
    let worst = first_least(&gone, SAME).and_then(|(_, deg)| Some((deg, at(deg)?)));
    Ok(match (first, worst) {
        (Some(first), Some((at, value))) => Bounds::Past { first, at, value },
        _ if open.is_empty() => Bounds::Within,
        _ => {
            open.sort_by(|x, y| x.0.total_cmp(&y.0));
            Bounds::Unsettled(open)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_of_tied_angles_is_told_in_any_order() {
        let up = 0.1_f64.next_up();
        // Which of two mirrored angles is lower by the last digit makes no difference, nor does
        // which of them comes first.
        for (x, y) in [(0.1, up), (up, 0.1), (0.1, 0.1)] {
            let mut all = vec![(x, 146.25), (0.4, 20.0), (y, 213.75), (0.1 + 3e-9, 90.0)];
            for _ in 0..all.len() {
                all.rotate_left(1);
                assert_eq!(first_least(&all, SAME), Some((x, 146.25)));
                let back: Vec<_> = all.iter().rev().copied().collect();
                assert_eq!(first_least(&back, SAME), Some((x, 146.25)));
            }
        }
        // Small steps do not add up: each is within reach of the next, and the last not of the first.
        let mut steps: Vec<_> = (0..5)
            .map(|k| (f64::from(k) * 0.6 * SAME, 50.0 - f64::from(k)))
            .collect();
        assert_eq!(first_least(&steps, SAME).unwrap().1, 49.0);
        steps.reverse();
        assert_eq!(first_least(&steps, SAME).unwrap().1, 49.0);
        // Below zero too.
        assert_eq!(
            first_least(&[(0.1, -5.0), (up, -9.0)], SAME),
            Some((up, -9.0))
        );
        assert_eq!(first_least(&[], SAME), None);
    }
}
