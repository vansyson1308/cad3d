//! One pair of bodies over the whole way: which pieces are settled, and how. See `scan.rs` for what
//! is told in the end, and `near.rs` for what is proved over a piece.
//!
//! What a piece is settled by:
//!
//! - All pieces of the two surfaces stay apart: clear. That neither body lies inside the other is
//!   looked up once for each run of such pieces: while the surfaces never meet it cannot change.
//! - Some pieces of surface may meet, but only so that they slide on each other: then nothing is
//!   shared at any angle if nothing is at one, which the exact shapes are asked for.
//! - Some may meet inside a contact that was told of, and in the middle the exact shapes share
//!   nothing, or something that lies in the contact and is not too deep (see `shared.rs`). What both
//!   hold at another angle came in through surfaces that meet in the contact, and got no deeper
//!   than anything can have moved square to a face there meanwhile. Where all that meets in the
//!   contact only slides on each other, as two flat faces do, nothing comes in at all.
//! - The two are a cam and the roller on it, and their solids are such that the joint between them
//!   says it all: see `wall.rs`. Then no piece has to be looked at.
//! - The exact shapes share something else: an overlap, whose ends are then looked for.
//!
//! Anything else is halved until it is one of these or as short as pieces get.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use springrep::math::Transform;
use springrep::overlap::Meeting;

use crate::enclose::{Span, Way};
use crate::mechanism::Joint;
use crate::near::{Ask, Kept, Look, Motion, Place, is_thin};
use crate::scan::{
    Budget, Contact, Effort, Method, Overlap, Pair, Piece, SAME, Scene, Seen, State, Status,
    Stopped, Why, first_least,
};
use crate::shared::{Held, Lump};
use crate::skin::{LEVELS, NoSkin, Skin};
use crate::solve::SOLVED_MM;

/// Two bodies that were seen to touch at both ends and in the middle of a piece this long, as a part
/// of [`crate::scan::Settings::longest`], are not looked at in between.
const TOUCH_PITCH: f64 = 1.0 / 8.0;
/// So often in a row a piece is halved further where the triangles cannot tell the two apart in its
/// middle and the exact shapes can.
const HAIR_TRIES: u8 = 3;
/// What counts as a hair's gap, mm.
const HAIR: f64 = 4.0 * LEVELS[LEVELS.len() - 1];
/// A clear piece is halved further until its bound comes this near to the least distance seen. So the
/// bounds that two scans of the same tell, each cut up in its own way, are no further from each other
/// than that.
pub const TIGHT: f64 = 0.9;
/// And no more than this often in all.
const TIGHTENED: u32 = 4096;
/// Nothing is looked at more closely that is this near to the least distance seen.
const WANTED: f64 = 0.95;
/// Contacts are only halved with triangles at least as fine as this: smaller ones face more nearly
/// one way each.
const DRIFT_LEVEL: usize = 1;
/// How many times the shortest piece may be left open beside an overlap and still count as where it
/// begins or ends.
const MARGIN: f64 = 64.0;

/// What is told where the exact shapes share something in a contact, of a kind whose depth has no
/// bound here.
const UNSURE: &str = "what they share could not be shown to be the contact that was told of";

/// What the exact shapes say at one angle.
#[derive(Clone, Debug, PartialEq)]
enum Answer {
    /// So much is shared, mm³, and that is not what was meant.
    Shared(f64),
    /// All that is shared lies in the contacts that were told of, no deeper than this.
    Meant(f64, Arc<[Lump]>),
    /// Something is shared, and it could not be shown to be either.
    Unsure,
    Touching,
    Apart(f64),
    Failed(String),
}

/// How deep in each other two bodies may get in their contacts over a piece.
#[derive(Clone, Copy, Debug)]
struct Deep {
    /// At any angle, as long as they are no deeper than allowed in the middle.
    most: f64,
    /// More than they are in the middle.
    more: f64,
    /// Where all that meets in the contacts only slides on each other: how deep at most, if they
    /// share nothing in the middle.
    beside: Option<f64>,
}

impl Deep {
    /// How deep, where it is `now` in the middle.
    fn from(self, now: f64) -> f64 {
        self.most.min(now + self.more)
    }
}

/// A piece still to be gone over.
#[derive(Clone, Copy, Debug)]
struct Task {
    from: f64,
    to: f64,
    /// How fine the triangles are taken.
    level: usize,
    /// How many of the pieces it was cut from were too near in the middle for the triangles.
    hair: u8,
    /// All of a stretch without holes at once, by what never changes. `to` is not halved then: the
    /// pieces it is made of come next.
    whole: bool,
}

#[derive(Clone, Debug)]
struct Done {
    from: f64,
    to: f64,
    state: State,
    level: usize,
    /// How far apart the triangles are in the middle, where that is near.
    near: Option<f64>,
}

enum Step {
    Settled(State, Option<f64>),
    Halve {
        hair: bool,
    },
    Finer,
    /// The exact shapes have to be asked, and no more calls are left for now.
    Wait,
}

pub(crate) struct Course<'a> {
    scene: &'a Scene<'a>,
    a: usize,
    b: usize,
    contacts: Vec<Contact>,
    still: bool,
    /// The joint right between the two, if any.
    joint: Option<&'a Joint>,
    /// How deep they get, where a joint says all there is to say of the two.
    seated: Option<f64>,
    left: Vec<Task>,
    waiting: Vec<Task>,
    done: Vec<Done>,
    /// How far apart the two are to be shown to stay, mm, where that is what is asked.
    aim: Option<f64>,
    /// Clear pieces whose bounds are to be made tighter are looked for from here on.
    loose: usize,
    tightened: u32,
    tight: bool,
    kept: BTreeMap<usize, Arc<Kept>>,
    /// Whether either body has walls about as thin as a contact may be deep, or sharp edges.
    thin: Option<bool>,
    answers: BTreeMap<u64, (f64, Answer)>,
    /// The distances between the triangles in the middle of each piece that was looked at, and where.
    looks: Vec<(f64, f64)>,
    /// The least of them.
    least: Option<f64>,
    /// How many calls of the exact shapes may have been made by now.
    calls_until: u64,
    ran_out: Budget,
    /// Whether anything was left as it is for want of time, a bound that could be tighter with it.
    late: bool,
    seen: Option<Seen>,
    overlaps: Vec<Overlap>,
    methods: BTreeSet<Method>,
    measured: bool,
    effort: Effort,
}

impl<'a> Course<'a> {
    pub fn new(scene: &'a Scene<'a>, a: usize, b: usize, contacts: &[Contact]) -> Course<'a> {
        let own = |c: &&Contact| (c.a, c.b) == (a, b) || (c.a, c.b) == (b, a);
        let joints = &scene.solver.mechanism().joints;
        let first = scene.base.first().and_then(|&(x, y)| scene.span(x, y));
        // Without one pose there is no telling, but for two that are both the ground.
        let bodies = &scene.solver.mechanism().bodies;
        let still = match &first {
            Some(s) => {
                s.path(scene.solver, a, b).is_still() || s.way(scene.solver, a, b) == Way::Still
            }
            None => bodies[a].ground && bodies[b].ground,
        };
        let whole = |from: f64, to: f64| Task {
            from,
            to,
            level: 0,
            hair: 0,
            whole: true,
        };
        let mut left = Vec::new();
        if still {
            left.push(whole(scene.settings.from, scene.settings.to));
        } else {
            for &(x, y) in &scene.base {
                match left.last_mut() {
                    Some(last) if last.to == x => last.to = y,
                    _ => left.push(whole(x, y)),
                }
            }
            left.reverse();
        }
        Course {
            scene,
            a,
            b,
            contacts: contacts.iter().filter(own).cloned().collect(),
            still,
            joint: joints
                .iter()
                .find(|j| (j.a, j.b) == (a, b) || (j.a, j.b) == (b, a)),
            seated: scene.seated.get(&(a, b)).copied(),
            left,
            waiting: Vec::new(),
            done: Vec::new(),
            aim: None,
            loose: 0,
            tightened: 0,
            tight: false,
            kept: BTreeMap::new(),
            thin: None,
            answers: BTreeMap::new(),
            looks: Vec::new(),
            least: None,
            calls_until: 0,
            ran_out: Budget::KernelCalls,
            late: false,
            seen: None,
            overlaps: Vec::new(),
            methods: BTreeSet::new(),
            measured: false,
            effort: Effort::default(),
        }
    }

    /// The same, to show that the two stay `mm` apart.
    pub fn aimed(self, mm: f64) -> Course<'a> {
        Course {
            aim: Some(mm),
            ..self
        }
    }

    /// How much of the way, degrees, has no pose this pair could be looked at in.
    pub fn hopeless(&self) -> f64 {
        if self.still {
            0.0
        } else {
            self.scene.no_pose.iter().map(|p| p.1 - p.0).sum()
        }
    }

    pub fn is_done(&self) -> bool {
        self.left.is_empty() && self.waiting.is_empty() && self.tight
    }

    /// Told where time runs out between two turns.
    pub fn out_of_time(&mut self) {
        if !self.is_done() {
            (self.ran_out, self.late) = (Budget::WallTime, true);
        }
    }

    pub fn is_late(&self) -> bool {
        self.late
    }

    /// Calls of the exact shapes, and pairs of boxes looked at.
    pub fn spent(&self) -> [u64; 2] {
        [self.effort.kernel_calls, self.effort.node_visits]
    }

    /// Goes on for as long as `share` of both budgets lasts. `each` is told how many degrees are
    /// settled.
    pub fn go(&mut self, share: [u64; 2], each: &dyn Fn(f64)) -> Result<(), Stopped> {
        let began = Instant::now();
        let done = self.gone(share, each);
        self.effort.milliseconds += began.elapsed().as_secs_f64() * 1e3;
        done
    }

    fn gone(&mut self, share: [u64; 2], each: &dyn Fn(f64)) -> Result<(), Stopped> {
        self.calls_until = self.effort.kernel_calls + share[0];
        let visits_until = self.effort.node_visits + share[1];
        if share[0] > 0 {
            self.left.append(&mut self.waiting);
        }
        while let Some(task) = self.left.pop() {
            self.scene.check()?;
            let out = if self.scene.late() {
                Some(Budget::WallTime)
            } else if self.effort.node_visits >= visits_until {
                Some(Budget::NodeVisits)
            } else {
                None
            };
            if let Some(out) = out {
                (self.ran_out, self.late) = (out, out == Budget::WallTime);
                self.left.push(task);
                return Ok(());
            }
            self.effort.intervals += 1;
            match self.attempt(&task)? {
                Step::Settled(state, near) => {
                    each(task.to - task.from);
                    self.done.push(Done {
                        from: task.from,
                        to: task.to,
                        state,
                        level: task.level,
                        near,
                    });
                }
                Step::Finer => self.left.push(Task {
                    level: task.level + 1,
                    ..task
                }),
                Step::Halve { .. } if task.whole => {
                    let within = |p: &&(f64, f64)| p.0 >= task.from && p.1 <= task.to;
                    let pieces = self.scene.base.iter().filter(within);
                    self.left.extend(pieces.rev().map(|&(from, to)| Task {
                        from,
                        to,
                        level: task.level,
                        hair: 0,
                        whole: false,
                    }));
                }
                Step::Halve { hair } => {
                    let mid = task.from + (task.to - task.from) / 2.0;
                    let half = |from, to| Task {
                        from,
                        to,
                        hair: if hair { task.hair + 1 } else { 0 },
                        ..task
                    };
                    self.left.push(half(mid, task.to));
                    self.left.push(half(task.from, mid));
                }
                Step::Wait => self.waiting.push(task),
            }
        }
        if !self.waiting.is_empty() {
            self.ran_out = Budget::KernelCalls;
            return Ok(());
        }
        self.tighten(visits_until)
    }

    /// Whether `task` is as short as a piece may be.
    fn is_shortest(&self, task: &Task) -> bool {
        !task.whole && task.to - task.from < 2.0 * self.scene.settings.shortest
    }

    /// Both skins at `level`.
    fn skins(&self, level: usize) -> Result<[Arc<Skin>; 2], NoSkin> {
        Ok([
            self.scene.skin(self.a, level)?,
            self.scene.skin(self.b, level)?,
        ])
    }

    /// Whether the triangles get nearer to either surface after `level`.
    fn gets_finer(&self, level: usize) -> bool {
        if level + 1 >= LEVELS.len() {
            return false;
        }
        match (self.skins(level), self.skins(level + 1)) {
            (Ok(now), Ok(next)) => (0..2).any(|k| !Arc::ptr_eq(&now[k], &next[k])),
            _ => false,
        }
    }

    /// How `b` moves against `a` over `span`.
    fn motion(&self, span: &Span, skins: &[Arc<Skin>; 2]) -> Motion {
        let (solver, a, b) = (self.scene.solver, self.a, self.b);
        let path = span.path(solver, a, b);
        let way = span.way(solver, a, b);
        // Said by a joint that closes a loop, it holds as well as that joint is solved for.
        let slip = match self.joint {
            Some(j) if way != path.way() => {
                let far = |s: &Skin| s.nodes[0].middle.norm() + s.nodes[0].half.norm();
                let own = far(&skins[0]) + far(&skins[1]);
                let joint = j.on_a.origin.norm() + j.on_b.origin.norm();
                4.0 * SOLVED_MM * (1.0 + own + joint)
            }
            _ => 0.0,
        };
        let back = span.path(solver, b, a);
        Motion::new([&path, &back], &way, slip, span.place(a), span.place(b))
    }

    /// The contacts that were told of, in the axes of `a`, with `to` taking those of `b` there.
    fn places(&self, to: &Transform) -> Vec<Place> {
        let one = |c: &Contact| {
            let r = &c.region;
            let rides = c.on == self.b;
            let axis = r.axis.unit_or_zero();
            let (at, axis) = if rides {
                (to.point(r.origin), to.vector(axis))
            } else {
                (r.origin, axis)
            };
            Place {
                at,
                axis,
                radius: r.radius,
                from: r.from,
                to: r.to,
                rides,
            }
        };
        self.contacts.iter().map(one).collect()
    }

    /// How deep a contact may be: of several the least counts.
    fn allowed(&self) -> f64 {
        let depths = self.contacts.iter().map(|c| c.depth);
        depths.fold(f64::INFINITY, f64::min)
    }

    /// Tries to settle `task` as it is.
    fn attempt(&mut self, task: &Task) -> Result<Step, Stopped> {
        if let Some(depth) = self.seated {
            // The joint holds wherever there is a pose, and only there is anything gone over.
            self.methods.insert(Method::HeldByJoint);
            let elsewhere = false;
            return Ok(Step::Settled(State::Contact { depth, elsewhere }, None));
        }
        let skins = match self.skins(task.level) {
            Ok(s) => s,
            Err(NoSkin::Kernel(springrep::Error::Canceled)) => return Err(Stopped::Canceled),
            Err(NoSkin::Kernel(e)) => {
                return Ok(Step::Settled(
                    State::Unsettled(Why::NoSkin(e.to_string())),
                    None,
                ));
            }
            Err(NoSkin::Open) => {
                let why = Why::NoSkin("its triangles do not close".into());
                return Ok(Step::Settled(State::Unsettled(why), None));
            }
        };
        self.measured |= skins.iter().any(|s| s.measured);
        if self.still {
            return self.once(task, &skins);
        }
        let first = |p: &&(f64, f64)| p.0 >= task.from;
        let span = if task.whole {
            let first = self.scene.base.iter().find(first);
            first.and_then(|&(x, y)| self.scene.span(x, y))
        } else {
            self.scene.span(task.from, task.to)
        };
        let Some(span) = span else {
            return Ok(if self.is_shortest(task) {
                Step::Settled(State::Unsettled(Why::NoPose), None)
            } else {
                Step::Halve { hair: false }
            });
        };
        let motion = self.motion(&span, &skins);
        if task.whole && matches!(motion.way(), Way::Free) {
            return Ok(Step::Halve { hair: false });
        }
        let mid = span.from + (span.to - span.from) / 2.0;
        let (look, near, deep) = self.look(task, &skins, &motion, mid);
        let step = self.weigh(task, &motion, (&look, near, deep), mid)?;
        if let Step::Settled(..) = step {
            self.methods.insert(if task.whole {
                Method::Unchanging
            } else {
                Method::Bounds
            });
        }
        // A bound that never changes can be far below the distance there is.
        if let Step::Settled(State::Clear { at_least }, near) = &step
            && task.whole
            && *at_least < TIGHT * near.unwrap_or(self.scene.settings.told_to)
        {
            return Ok(Step::Halve { hair: false });
        }
        Ok(step)
    }

    /// Looks at the two over a span. Besides, how far apart the triangles are in the middle, and how
    /// deep in each other they may get in their contacts.
    fn look(
        &mut self,
        task: &Task,
        skins: &[Arc<Skin>; 2],
        motion: &Motion,
        mid: f64,
    ) -> (Look, Option<f64>, Deep) {
        let [a, b] = [&*skins[0], &*skins[1]];
        let kept = self
            .kept
            .entry(task.level)
            .or_insert_with(|| Arc::new(Kept::new(a, b, motion)))
            .clone();
        let places = self.places(&motion.to);
        let (told_to, gap) = (self.scene.settings.told_to, self.scene.settings.gap);
        let mut ask = Ask {
            a,
            b,
            kept: &kept,
            motion,
            gap,
            want: self
                .least
                .map_or(told_to, |l| l.max(4.0 * gap).min(told_to)),
            places: &places,
            unchanging: false,
        };
        let near = ask.nearest(&mut self.effort.node_visits);
        if let Some(mm) = near {
            self.looks.push((mm, mid));
            self.least = Some(self.least.map_or(mm, |l| l.min(mm)));
        }
        let least = self.least.unwrap_or(told_to);
        ask.want = (WANTED * least)
            .max(2.0 * ask.gap)
            .max(self.aim.unwrap_or(0.0));
        ask.unchanging = task.whole && !self.still;
        let look = ask.look();
        self.effort.node_visits += look.visits;
        let mut deep = Deep {
            most: f64::INFINITY,
            more: f64::INFINITY,
            beside: None,
        };
        let allowed = self.allowed();
        if look.held && !look.bites && kept.slack() <= allowed {
            deep.beside = Some(kept.slack());
        }
        if look.held && look.open == 0 && !task.whole && !self.still {
            let thin = *self
                .thin
                .get_or_insert_with(|| skins.iter().any(|s| is_thin(s, 2.0 * allowed)));
            deep.most = ask.deepest(allowed, thin, &mut self.effort.node_visits);
            // The other way is only gone where this one does not do, or where it is exact.
            let exact = matches!(motion.way(), Way::Straight { .. } | Way::Round { .. });
            if deep.most > allowed || exact {
                deep.more = ask.deepens(allowed, thin, &mut self.effort.node_visits);
            }
        }
        (look, near, deep)
    }

    /// What `look` at `task`, whose middle is at `mid`, settles.
    fn weigh(
        &mut self,
        task: &Task,
        motion: &Motion,
        (look, near, deep): (&Look, Option<f64>, Deep),
        mid: f64,
    ) -> Result<Step, Stopped> {
        let settled = |state| Ok(Step::Settled(state, near));
        let shortest = self.is_shortest(task);
        if look.open == 0 && !look.skims && !look.held {
            let at_least = look.least.min(self.scene.settings.told_to);
            return settled(State::Clear { at_least });
        }
        if look.open > 0 && look.finer && !look.crossing && self.gets_finer(task.level) {
            return Ok(Step::Finer);
        }
        if look.open > 0 && task.whole {
            return Ok(Step::Halve { hair: false });
        }
        // Only the span is too long for the contact, unless it is known that they share more.
        let first = task.to - task.from > self.scene.settings.longest / 2.0;
        if look.long > 0 && !shortest && !first && !self.shares_in(task) {
            return Ok(Step::Halve { hair: false });
        }
        let gap = self.scene.settings.gap;
        let unclear = look.murky || look.crossing || near.is_some_and(|d| d <= gap);
        if look.open > 0 && !unclear {
            return Ok(match (shortest, self.shares_in(task)) {
                (false, _) => Step::Halve { hair: false },
                (true, true) => Step::Settled(State::Overlap, near),
                (true, false) => Step::Settled(State::Unsettled(Why::Shortest), near),
            });
        }
        // What to do where they may get deeper than there is room for.
        let (finer, least) = (
            task.level < DRIFT_LEVEL && self.gets_finer(task.level),
            self.scene.settings.shortest,
        );
        let allowed = self.allowed();
        let too_deep = |now: f64| {
            if look.open > 0 || !look.held || deep.from(now) <= allowed {
                return None;
            }
            if finer {
                return Some(Step::Finer);
            }
            // It goes down with the length of the piece at the least.
            let long = task.to - task.from;
            Some(
                if !shortest && deep.more * least <= 4.0 * (allowed - now) * long {
                    Step::Halve { hair: false }
                } else {
                    Step::Settled(State::Unsettled(Why::Shortest), near)
                },
            )
        };
        if deep.beside.is_none()
            && let Some(step @ (Step::Finer | Step::Halve { .. })) = too_deep(0.0)
        {
            return Ok(step);
        }
        let Some(answer) = self.answer(mid)? else {
            return Ok(Step::Wait);
        };
        // Where a contact was told of, pieces show whether they touch in it.
        if task.whole && !self.contacts.is_empty() {
            let finer = matches!(answer, Answer::Apart(_)) && look.rough;
            return Ok(if finer && self.gets_finer(task.level) {
                Step::Finer
            } else {
                Step::Halve { hair: false }
            });
        }
        match answer {
            Answer::Shared(_) => {
                if task.whole {
                    return Ok(Step::Halve { hair: false });
                }
                let (Some(x), Some(y)) = (self.answer(task.from)?, self.answer(task.to)?) else {
                    return Ok(Step::Wait);
                };
                let shared = |a: &Answer| matches!(a, Answer::Shared(_));
                if shortest || (shared(&x) && shared(&y)) {
                    return settled(State::Overlap);
                }
                Ok(Step::Halve { hair: false })
            }
            Answer::Failed(m) => {
                if shortest || task.whole || task.hair >= HAIR_TRIES {
                    return settled(State::Unsettled(Why::Kernel(m)));
                }
                Ok(Step::Halve { hair: true })
            }
            Answer::Unsure => {
                if shortest || task.hair >= HAIR_TRIES {
                    return settled(State::Unsettled(Why::Kernel(UNSURE.into())));
                }
                Ok(Step::Halve { hair: !task.whole })
            }
            _ if look.long > 0 && !shortest => Ok(Step::Halve { hair: false }),
            // Coarse triangles can be in each other's way where the solids are not.
            _ if look.open > 0 && self.gets_finer(task.level) => Ok(Step::Finer),
            answer if look.open == 0 => {
                let hair = matches!(answer, Answer::Apart(d) if d <= HAIR);
                if !look.held && matches!(answer, Answer::Meant(..)) {
                    return settled(State::Unsettled(Why::Kernel(UNSURE.into())));
                }
                if !look.held {
                    // Nothing is shared. Shorter pieces may still show that they do not even touch.
                    let touches = answer == Answer::Touching;
                    if !touches && look.rough && self.gets_finer(task.level) {
                        return Ok(Step::Finer);
                    }
                    return if touches || shortest || task.hair >= HAIR_TRIES {
                        settled(State::Touching { proved: true })
                    } else {
                        Ok(Step::Halve { hair })
                    };
                }
                let beside = deep
                    .beside
                    .filter(|_| matches!(answer, Answer::Touching | Answer::Apart(_)));
                let depth = match &answer {
                    Answer::Meant(depth, lumps) => {
                        // What is in both now has to stay in the contact.
                        let stays = |l: &Lump| motion.travel(l.centre, l.radius) < l.room;
                        if !lumps.iter().all(stays) {
                            return if shortest {
                                settled(State::Unsettled(Why::Shortest))
                            } else {
                                Ok(Step::Halve { hair: false })
                            };
                        }
                        *depth
                    }
                    _ => 0.0,
                };
                let depth = match beside {
                    Some(slack) => slack,
                    None => {
                        if let Some(step) = too_deep(depth) {
                            return Ok(step);
                        }
                        deep.from(depth)
                    }
                };
                // Whether they really touch elsewhere, shorter pieces may tell.
                let elsewhere = look.skims;
                if elsewhere && !look.skims_now && !shortest && task.hair < HAIR_TRIES {
                    return Ok(Step::Halve { hair: true });
                }
                self.methods.insert(Method::Drift);
                settled(State::Contact { depth, elsewhere })
            }
            Answer::Touching => {
                let (Some(x), Some(y)) = (self.answer(task.from)?, self.answer(task.to)?) else {
                    return Ok(Step::Wait);
                };
                // Beside a contact that was told of, shorter pieces may show that all is in it.
                let part = if look.held {
                    TOUCH_PITCH / 16.0
                } else {
                    TOUCH_PITCH
                };
                let pitch = self.scene.settings.longest * part;
                let all = x == Answer::Touching && y == Answer::Touching;
                if self.shares_in(task) && shortest {
                    return settled(State::Overlap);
                }
                if shortest || (all && task.to - task.from <= pitch * (1.0 + 1e-9)) {
                    return settled(State::Touching { proved: false });
                }
                Ok(Step::Halve { hair: false })
            }
            Answer::Apart(_) | Answer::Meant(..) => {
                if shortest && self.shares_in(task) {
                    return settled(State::Overlap);
                }
                if shortest || task.hair >= HAIR_TRIES {
                    return settled(State::Unsettled(Why::Coarse));
                }
                Ok(Step::Halve { hair: true })
            }
        }
    }

    /// Two bodies that never move against each other: one look, and one answer of the exact shapes
    /// where they are near.
    fn once(&mut self, task: &Task, skins: &[Arc<Skin>; 2]) -> Result<Step, Stopped> {
        self.methods.insert(Method::ExactOnce);
        let bodies = &self.scene.solver.mechanism().bodies;
        let motion = Motion::none(&bodies[self.a].placed, &bodies[self.b].placed);
        let (look, near, _) = self.look(task, skins, &motion, task.from);
        let clear = look.open == 0 && !look.held;
        if clear && near.is_none() {
            let at_least = look.least.min(self.scene.settings.told_to);
            return Ok(Step::Settled(State::Clear { at_least }, None));
        }
        let Some(answer) = self.answer(task.from)? else {
            return Ok(Step::Wait);
        };
        let state = match answer {
            Answer::Shared(_) => State::Overlap,
            Answer::Meant(depth, _) => State::Contact {
                depth,
                elsewhere: look.open > 0,
            },
            Answer::Unsure => State::Unsettled(Why::Kernel(UNSURE.into())),
            Answer::Failed(m) if !clear => State::Unsettled(Why::Kernel(m)),
            Answer::Failed(_) => State::Clear {
                at_least: look.least,
            },
            // By the kernel's own tolerance.
            Answer::Apart(d) => State::Clear {
                at_least: d - springrep::tol::LINEAR,
            },
            Answer::Touching if look.open == 0 => State::Contact {
                depth: 0.0,
                elsewhere: false,
            },
            Answer::Touching => {
                if look.finer && self.gets_finer(task.level) {
                    return Ok(Step::Finer);
                }
                State::Touching { proved: true }
            }
        };
        Ok(Step::Settled(state, near))
    }

    /// Whether the exact shapes were seen to share something anywhere in `task`.
    fn shares_in(&self, task: &Task) -> bool {
        let mut all = self.answers.values();
        all.any(|(at, a)| matches!(a, Answer::Shared(_)) && (task.from..=task.to).contains(at))
    }

    /// Where the two bodies are at `angle`. Two that never move against each other are taken as they
    /// were placed.
    fn stand(&self, angle: f64) -> Result<[Transform; 2], String> {
        let bodies = &self.scene.solver.mechanism().bodies;
        if self.still {
            return Ok([bodies[self.a].placed, bodies[self.b].placed]);
        }
        match self.scene.solver.pose(angle) {
            Ok(p) => Ok([p.bodies[self.a], p.bodies[self.b]]),
            Err(_) => Err("there is no pose".into()),
        }
    }

    /// What the exact shapes say at `angle`, if that was asked before or may still be.
    fn answer(&mut self, angle: f64) -> Result<Option<Answer>, Stopped> {
        if let Some((_, a)) = self.answers.get(&angle.to_bits()) {
            return Ok(Some(a.clone()));
        }
        if self.effort.kernel_calls >= self.calls_until {
            return Ok(None);
        }
        self.scene.check()?;
        self.effort.kernel_calls += 1;
        self.methods.insert(Method::ExactPoses);
        let answer = match self.stand(angle) {
            Err(m) => Answer::Failed(m),
            Ok([a, b]) => {
                let rel = b.then(&a.inverse());
                let began = Instant::now();
                let met = self.scene.meeting([self.a, self.b], &rel);
                self.effort.kernel_milliseconds += began.elapsed().as_secs_f64() * 1e3;
                match met {
                    Ok(Meeting::Shared(v)) if self.contacts.is_empty() => Answer::Shared(v),
                    Ok(Meeting::Shared(v)) => match self.held(&rel) {
                        Ok(Held::Past) => Answer::Shared(v),
                        Ok(Held::Meant { depth, lumps }) => Answer::Meant(depth, lumps.into()),
                        Ok(Held::Unsure) => Answer::Unsure,
                        Err(springrep::Error::Canceled) => return Err(Stopped::Canceled),
                        Err(e) => Answer::Failed(e.to_string()),
                    },
                    Ok(Meeting::Touching) => Answer::Touching,
                    Ok(Meeting::Apart(d)) => Answer::Apart(d),
                    Err(springrep::Error::Canceled) => return Err(Stopped::Canceled),
                    Err(e) => Answer::Failed(e.to_string()),
                }
            }
        };
        self.answers
            .insert(angle.to_bits(), (angle, answer.clone()));
        Ok(Some(answer))
    }

    /// Whether what the exact shapes share, with `b` placed by `rel` in the axes of `a`, is a contact
    /// that was told of.
    fn held(&mut self, rel: &Transform) -> springrep::Result<Held> {
        self.effort.kernel_calls += 1;
        let began = Instant::now();
        let (places, allowed) = (self.places(rel), self.allowed());
        let held = self.scene.held([self.a, self.b], rel, &places, allowed);
        self.effort.kernel_milliseconds += began.elapsed().as_secs_f64() * 1e3;
        held
    }

    /// Halves clear pieces, or takes finer triangles for them, until what is proved of them comes
    /// near to the least distance that was seen.
    fn tighten(&mut self, visits_until: u64) -> Result<(), Stopped> {
        while let Some(d) = self.done.get(self.loose) {
            let told_to = self.scene.settings.told_to;
            let enough = TIGHT * self.least.unwrap_or(told_to).min(told_to);
            let enough = self.aim.unwrap_or(enough);
            let long = d.to - d.from >= 2.0 * self.scene.settings.shortest;
            let loose = matches!(d.state, State::Clear { at_least } if at_least < enough);
            if !loose || !long || self.still {
                self.loose += 1;
                continue;
            }
            if self.tightened >= TIGHTENED {
                break;
            }
            self.scene.check()?;
            if self.effort.node_visits >= visits_until {
                return Ok(());
            }
            if self.scene.late() {
                self.late = true;
                return Ok(());
            }
            self.tightened += 1;
            let d = d.clone();
            let mid = d.from + (d.to - d.from) / 2.0;
            let mut level = d.level;
            // What the triangles alone take off does not get less with shorter pieces.
            if let (Ok(skins), Some(span)) = (self.skins(level), self.scene.span(d.from, d.to)) {
                let stopped = self.motion(&span, &skins).stopped();
                let task = Task {
                    from: d.from,
                    to: d.to,
                    level,
                    hair: 0,
                    whole: false,
                };
                let (look, _, _) = self.look(&task, &skins, &stopped, mid);
                let bulged = look.open > 0 || look.least < (1.0 + TIGHT) / 2.0 * enough / TIGHT;
                if bulged && self.gets_finer(level) {
                    level += 1;
                }
            }
            let pieces = if level > d.level {
                vec![(d.from, d.to)]
            } else {
                vec![(d.from, mid), (mid, d.to)]
            };
            let mut better = Vec::with_capacity(2);
            for (from, to) in pieces {
                self.effort.intervals += 1;
                let task = Task {
                    from,
                    to,
                    level,
                    hair: 0,
                    whole: false,
                };
                let found = match self.attempt(&task)? {
                    Step::Settled(State::Clear { at_least: now }, near) => (now, near),
                    _ => (0.0, None),
                };
                let State::Clear { at_least } = d.state else {
                    unreachable!("only clear pieces come here")
                };
                better.push(Done {
                    from,
                    to,
                    // What held for the longer piece holds for each part of it.
                    state: State::Clear {
                        at_least: found.0.max(at_least),
                    },
                    level,
                    near: found.1,
                });
            }
            self.done.splice(self.loose..=self.loose, better);
        }
        self.tight = true;
        Ok(())
    }

    /// Puts all that was found in order, and asks the exact shapes for what is told besides.
    pub fn finish(&mut self) -> Result<(), Stopped> {
        let began = Instant::now();
        let left = std::mem::take(&mut self.left);
        let waiting = std::mem::take(&mut self.waiting);
        let budget = State::Unsettled(Why::Budget(self.ran_out));
        let all = left.iter().map(|t| (t, budget.clone()));
        let calls = State::Unsettled(Why::Budget(Budget::KernelCalls));
        let all = all.chain(waiting.iter().map(|t| (t, calls.clone())));
        let open = |(t, state): (&Task, State)| Done {
            from: t.from,
            to: t.to,
            state,
            level: t.level,
            near: None,
        };
        self.done.extend(all.map(open));
        if !self.still {
            let none = self.scene.no_pose.iter().map(|&(from, to)| Done {
                from,
                to,
                state: State::Unsettled(Why::NoPose),
                level: 0,
                near: None,
            });
            self.done.extend(none);
        }
        self.done.sort_by(|x, y| x.from.total_cmp(&y.from));
        // From here on a few calls are always made.
        self.calls_until = u64::MAX;
        self.within()?;
        self.stretches()?;
        self.measure()?;
        self.effort.milliseconds += began.elapsed().as_secs_f64() * 1e3;
        Ok(())
    }

    /// Whether one body lies inside the other, for each run of clear pieces.
    fn within(&mut self) -> Result<(), Stopped> {
        let clear = |d: &Done| matches!(d.state, State::Clear { .. });
        let mut k = 0;
        while k < self.done.len() {
            if !clear(&self.done[k]) {
                k += 1;
                continue;
            }
            let more = self.done[k..].iter().take_while(|d| clear(d)).count();
            let run = k..k + more;
            k = run.end;
            self.scene.check()?;
            let d = &self.done[run.start];
            let mid = d.from + (d.to - d.from) / 2.0;
            let state = match (self.skins(d.level), self.stand(mid)) {
                (Ok([a, b]), Ok([x, y])) => {
                    let rel = y.then(&x.inverse());
                    let back = rel.inverse();
                    let in_a = b.sheets.iter().any(|p| a.holds(rel.point(*p)));
                    if !in_a && !a.sheets.iter().any(|p| b.holds(back.point(*p))) {
                        continue;
                    }
                    match self.answer(mid)? {
                        Some(Answer::Shared(_)) => State::Overlap,
                        _ => State::Unsettled(Why::Kernel(
                            "one seems to lie inside the other, and the exact shapes do not say so"
                                .into(),
                        )),
                    }
                }
                _ => State::Unsettled(Why::NoPose),
            };
            // What they share is the same body throughout, but where it is seen counts too.
            if state == State::Overlap {
                let ends = [self.done[run.start].from, self.done[run.end - 1].to];
                for at in ends {
                    self.answer(at)?;
                }
            }
            for d in &mut self.done[run] {
                d.state = state.clone();
            }
        }
        Ok(())
    }

    /// The stretches over which something is shared.
    fn stretches(&mut self) -> Result<(), Stopped> {
        let mut k = 0;
        while k < self.done.len() {
            // Where there is no pose nothing can be shared.
            let open = |d: &Done| match &d.state {
                State::Overlap => true,
                State::Unsettled(Why::NoPose) => false,
                state => !state.is_settled(),
            };
            if !open(&self.done[k]) {
                k += 1;
                continue;
            }
            let more = self.done[k..].iter().take_while(|d| open(d)).count();
            let run = k..k + more;
            k = run.end;
            let (from, to) = (self.done[run.start].from, self.done[run.end - 1].to);
            let seen = self.answers.values().filter_map(|(at, a)| match a {
                Answer::Shared(v) if (from..=to).contains(at) => Some((*at, *v)),
                _ => None,
            });
            let mut seen: Vec<(f64, f64)> = seen.collect();
            seen.sort_by(|x, y| x.0.total_cmp(&y.0));
            let (Some(first), Some(last)) = (seen.first(), seen.last()) else {
                continue;
            };
            let shared: Vec<(f64, f64)> = seen.iter().map(|&(at, v)| (-v, at)).collect();
            let most = seen.iter().map(|s| s.1).fold(1.0, f64::max);
            let most = first_least(&shared, SAME * most).map_or(*first, |(v, at)| (at, -v));
            let (first, last) = if self.still {
                ((from, from), (to, to))
            } else {
                ((from, first.0), (last.0, to))
            };
            self.effort.kernel_calls += 1;
            let room = match self.stand(most.0) {
                Ok([a, b]) => match self.scene.room([self.a, self.b], [&a, &b]) {
                    Ok(room) => Some(room),
                    Err(springrep::Error::Canceled) => return Err(Stopped::Canceled),
                    Err(_) => None,
                },
                Err(_) => None,
            };
            self.overlaps.push(Overlap {
                first,
                last,
                witness: most.0,
                shared_mm3: most.1,
                room,
            });
            // The few pieces right beside it that are too short to tell are where it begins or ends,
            // which is told.
            let margin = MARGIN * self.scene.settings.shortest;
            let inner: Vec<usize> = run
                .clone()
                .filter(|&k| self.done[k].state == State::Overlap)
                .collect();
            for &at in &inner {
                let before = (run.start..at).rev().collect::<Vec<_>>();
                let after = (at + 1..run.end).collect::<Vec<_>>();
                for side in [before, after] {
                    let mut long = 0.0;
                    for k in side {
                        let d = &mut self.done[k];
                        long += d.to - d.from;
                        let small = match &d.state {
                            State::Unsettled(Why::Shortest | Why::Coarse)
                            | State::Touching { proved: false } => true,
                            State::Unsettled(Why::Kernel(why)) => why == UNSURE,
                            _ => false,
                        };
                        if !small || long > margin {
                            break;
                        }
                        d.state = State::Overlap;
                    }
                }
            }
        }
        Ok(())
    }

    /// The least distance there is by the exact shapes at the angle where the triangles are nearest.
    fn measure(&mut self) -> Result<(), Stopped> {
        if !self.overlaps.is_empty() {
            return Ok(());
        }
        let touch = self.answers.values();
        let touch = touch.filter(|(_, a)| *a == Answer::Touching);
        if let Some(at) = touch.map(|(at, _)| *at).min_by(f64::total_cmp) {
            self.seen = Some(Seen { mm: 0.0, at });
            return Ok(());
        }
        let near = self.done.iter().filter_map(|d| {
            let mid = if self.still {
                d.from
            } else {
                d.from + (d.to - d.from) / 2.0
            };
            Some((d.near?, mid))
        });
        let near: Vec<(f64, f64)> = near.chain(self.looks.iter().copied()).collect();
        let Some((_, at)) = first_least(&near, SAME) else {
            return Ok(());
        };
        let Ok([x, y]) = self.stand(at) else {
            return Ok(());
        };
        self.effort.kernel_calls += 1;
        let gaps = self.answers.values().filter_map(|(at, a)| match a {
            Answer::Apart(mm) => Some((*mm, *at)),
            _ => None,
        });
        let mut gaps: Vec<(f64, f64)> = gaps.collect();
        match self.scene.distance([self.a, self.b], &y.then(&x.inverse())) {
            Ok(mm) => gaps.push((mm, at)),
            Err(springrep::Error::Canceled) => return Err(Stopped::Canceled),
            Err(_) => return Ok(()),
        }
        self.seen = first_least(&gaps, SAME).map(|(mm, at)| Seen { mm, at });
        Ok(())
    }

    /// What is told of the pair.
    pub fn told(self) -> Pair {
        let mut pieces: Vec<Piece> = Vec::new();
        for d in self.done {
            let joined = pieces
                .last_mut()
                .is_some_and(|p| p.to == d.from && join(&mut p.state, &d.state));
            match pieces.last_mut() {
                Some(p) if joined => p.to = d.to,
                _ => pieces.push(Piece {
                    from: d.from,
                    to: d.to,
                    state: d.state,
                }),
            }
        }
        let is = |f: &dyn Fn(&State) -> bool| pieces.iter().any(|p| f(&p.state));
        let touches = |s: &State| {
            matches!(
                s,
                State::Touching { .. }
                    | State::Contact {
                        elsewhere: true,
                        ..
                    }
            )
        };
        let status = if !self.overlaps.is_empty() {
            Status::Overlap
        } else if is(&|s| matches!(s, State::Unsettled(_))) {
            Status::Inconclusive
        } else if is(&touches) {
            Status::Touching
        } else if is(&|s| matches!(s, State::Contact { .. })) {
            Status::Contact
        } else {
            Status::Clear
        };
        let clear = pieces.iter().filter_map(|p| match p.state {
            State::Clear { at_least } => Some(at_least),
            _ => None,
        });
        let deep = pieces.iter().filter_map(|p| match p.state {
            State::Contact { depth, .. } => Some(depth),
            _ => None,
        });
        let touch = pieces.iter().filter(|p| touches(&p.state)).find_map(|p| {
            let at = self.answers.values().filter(|(at, a)| {
                *a == Answer::Touching && (self.still || (p.from..=p.to).contains(at))
            });
            at.map(|(at, _)| *at).min_by(f64::total_cmp)
        });
        let throughout = pieces.iter().all(|p| touches(&p.state));
        let open: Vec<&Piece> = pieces.iter().filter(|p| !p.state.is_settled()).collect();
        Pair {
            a: self.a,
            b: self.b,
            status,
            at_least: clear.reduce(f64::min),
            seen: self.seen,
            depth: deep.reduce(f64::max),
            overlaps: self.overlaps,
            touches: touch.map(|at| (at, throughout)),
            unsettled: open.len(),
            unsettled_degrees: open.iter().map(|p| p.to - p.from).sum(),
            methods: self.methods.into_iter().collect(),
            measured_skin: self.measured,
            effort: self.effort,
            pieces,
        }
    }
}

/// Makes `a` say what holds of both, where the two are of one kind.
fn join(a: &mut State, b: &State) -> bool {
    match (a, b) {
        (State::Clear { at_least: x }, State::Clear { at_least: y }) => *x = x.min(*y),
        (
            State::Contact {
                depth: x,
                elsewhere: p,
            },
            State::Contact {
                depth: y,
                elsewhere: q,
            },
        ) => {
            *x = x.max(*y);
            *p |= *q;
        }
        (a, b) => return a == b,
    }
    true
}
