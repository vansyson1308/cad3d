//! The scans of motions: work that may take minutes, so it is started, watched and stopped, and
//! has a worker of its own beside the one that answers the page. A scan is of one content and one
//! stretch of the driver. It holds what it found by that content's code and nothing else, so it can
//! never be taken for what is found of another: a model that has changed since has no scan yet.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use parametric::review::Examined;
use parametric::sweep::{Limits, NoSweep, Swept, sweep};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::jobs::Queue;
use crate::kernel::{Failure, Kernel};
use crate::model::sha256_hex;

/// How long a scan may take before it ends with what it has shown until then.
pub const LONGEST: Duration = Duration::from_secs(600);
/// How many scans are remembered, the ones going on among them.
const REMEMBERED: usize = 16;

#[derive(Clone)]
enum State {
    Waiting,
    Running,
    Done(Arc<Swept>),
    Canceled,
    Failed(String),
}

/// One scan, from its start on.
pub struct Scan {
    pub id: String,
    /// The project it was asked in.
    pub project: String,
    pub content_hash: String,
    /// See [`parametric::model::Model::moving_hash`].
    moving_hash: String,
    /// The stretch of the driver, degrees.
    pub from: f64,
    pub to: f64,
    state: Mutex<State>,
    changed: Condvar,
    /// How much of the work is done, in ten thousandths.
    done: Arc<AtomicU32>,
    begun: Instant,
    /// How long it took, once it is over.
    took: OnceLock<f64>,
}

impl Scan {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes it to `to`, unless it is over.
    fn turn(&self, to: State) {
        let mut s = self.lock();
        if !Scan::is_over(&s) {
            *s = to;
        }
        if Scan::is_over(&s) {
            self.took.get_or_init(|| self.begun.elapsed().as_secs_f64());
        }
        drop(s);
        self.changed.notify_all();
    }

    fn work(&self, ctx: &Ctx, e: &Examined) {
        self.turn(State::Running);
        let limits = Limits {
            wall_time: Some(LONGEST),
            progress: Some(Arc::clone(&self.done)),
        };
        self.turn(match sweep(ctx, e, (self.from, self.to), limits) {
            Ok(s) => State::Done(Arc::new(s)),
            Err(NoSweep::Canceled) => State::Canceled,
            Err(NoSweep::Problem(p)) => State::Failed(p.to_string()),
        });
    }

    fn is_over(s: &State) -> bool {
        !matches!(s, State::Waiting | State::Running)
    }

    /// Waits until it is over, no longer than `patience`.
    pub fn wait(&self, patience: Duration) {
        let s = self.lock();
        let going = |s: &mut State| !Scan::is_over(s);
        drop(self.changed.wait_timeout_while(s, patience, going));
    }

    /// What it found, once it has gone through.
    pub fn found(&self) -> Option<Arc<Swept>> {
        match &*self.lock() {
            State::Done(s) => Some(Arc::clone(s)),
            _ => None,
        }
    }

    /// Whether there is something to be had from it, now or later.
    fn is_good(&self) -> bool {
        !matches!(*self.lock(), State::Canceled | State::Failed(_))
    }

    /// How it stands, as every answer tells it.
    pub fn told(&self) -> Value {
        let s = self.lock().clone();
        let (state, why) = match &s {
            State::Waiting => ("waiting", None),
            State::Running => ("running", None),
            State::Done(_) => ("done", None),
            State::Canceled => ("canceled", None),
            State::Failed(why) => ("failed", Some(why)),
        };
        let progress = match s {
            State::Done(_) => 1.0,
            _ => f64::from(self.done.load(Ordering::Relaxed)) / 1e4,
        };
        // Beside what was found and never in it: the code of a report is of what is so, and not of
        // what it took to find out.
        let mesh = match &s {
            State::Done(s) => {
                let m = &s.report.mesh;
                json!({ "solids": m.solids, "triangles": m.triangles, "largestSkin": m.largest })
            }
            _ => Value::Null,
        };
        let took = self.took.get().copied();
        let took = took.unwrap_or_else(|| self.begun.elapsed().as_secs_f64());
        json!({
            "id": self.id,
            "contentHash": self.content_hash,
            "from": self.from,
            "to": self.to,
            "state": state,
            "progress": progress,
            "seconds": (took * 1e3).round() / 1e3,
            "why": why,
            "mesh": mesh,
        })
    }
}

/// Says that a scan broke off where nothing else was said of it: nobody waits for one for ever.
struct BrokenOff(Arc<Scan>);

impl Drop for BrokenOff {
    fn drop(&mut self) {
        let why = "Phép quét dừng đột ngột khi đang tính.";
        self.0.turn(State::Failed(why.into()));
    }
}

/// Puts `scan` with `all`, and lets the oldest go that are over where there are too many.
fn remember(all: &mut VecDeque<Arc<Scan>>, scan: &Arc<Scan>) {
    all.push_back(Arc::clone(scan));
    while all.len() > REMEMBERED {
        let Some(over) = all.iter().position(|s| Scan::is_over(&s.lock())) else {
            break;
        };
        all.remove(over);
    }
}

/// The scans of a workbench.
pub struct Scans {
    queue: Queue,
    all: Mutex<VecDeque<Arc<Scan>>>,
    started: AtomicU64,
}

impl Scans {
    pub fn new(kernel: Arc<dyn Kernel>) -> Scans {
        Scans {
            queue: Queue::new(kernel),
            all: Mutex::default(),
            started: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Arc<Scan>>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn get(&self, id: &str) -> Option<Arc<Scan>> {
        self.lock().iter().find(|s| s.id == id).cloned()
    }

    /// The scan of the content of `e` that covers all of `from` to `to`, going on or gone through.
    /// One of a content that moves alike and has gone through does, as one of this content.
    pub fn of(&self, project: &str, e: &Examined, way: (f64, f64)) -> Option<Arc<Scan>> {
        let covers = |s: &Scan| s.from <= way.0 && s.to >= way.1 && s.is_good();
        let same = |s: &&Arc<Scan>| s.content_hash == e.content_hash && covers(s);
        let there = self.lock().iter().rev().find(same).cloned();
        there.or_else(|| self.alike(project, e, covers))
    }

    /// What a scan that `fits` found of a content with the same solids and joints as `e`, as a scan
    /// of `e`. What is asked of a model has no part in how it moves.
    fn alike(
        &self,
        project: &str,
        e: &Examined,
        fits: impl Fn(&Scan) -> bool,
    ) -> Option<Arc<Scan>> {
        let mut all = self.lock();
        let from = |s: &Arc<Scan>| {
            let found = (s.moving_hash == e.moving_hash && fits(s)).then(|| s.found())?;
            Some((Arc::clone(s), found?))
        };
        let (s, found) = all.iter().rev().find_map(from)?;
        let scan = self.new_scan(project, e, (s.from, s.to));
        let _ = scan.took.set(s.took.get().copied().unwrap_or_default());
        scan.turn(State::Done(Arc::new(found.of_content(&e.content_hash))));
        let scan = Arc::new(scan);
        remember(&mut all, &scan);
        Some(scan)
    }

    fn new_scan(&self, project: &str, e: &Examined, (from, to): (f64, f64)) -> Scan {
        let number = self.started.fetch_add(1, Ordering::Relaxed);
        let name = json!([e.content_hash, from, to, number]).to_string();
        Scan {
            id: format!("s-{}", &sha256_hex(name.as_bytes())[..16]),
            project: project.into(),
            content_hash: e.content_hash.clone(),
            moving_hash: e.moving_hash.clone(),
            from,
            to,
            state: Mutex::new(State::Waiting),
            changed: Condvar::new(),
            done: Arc::default(),
            begun: Instant::now(),
            took: OnceLock::new(),
        }
    }

    /// Scans the motion of `e` from `from` to `to`, or gives the scan that does so already.
    /// `None` where too many wait.
    pub fn start(
        &self,
        project: &str,
        e: &Arc<Examined>,
        (from, to): (f64, f64),
    ) -> Option<Arc<Scan>> {
        let same = |s: &&Arc<Scan>| {
            let of = (s.project.as_str(), &s.content_hash, s.from, s.to);
            of == (project, &e.content_hash, from, to) && s.is_good()
        };
        let there = self.lock().iter().rev().find(same).cloned();
        let exactly = |s: &Scan| (s.from, s.to) == (from, to);
        let there = there.or_else(|| self.alike(project, e, exactly));
        if there.is_some() {
            return there;
        }
        let scan = Arc::new(self.new_scan(project, e, (from, to)));
        let (own, of) = (BrokenOff(Arc::clone(&scan)), Arc::clone(e));
        let work = move |_: &dyn Kernel, ctx: &Ctx| {
            own.0.work(ctx, &of);
            Ok::<(), Failure>(())
        };
        // Its lane is its own, so nothing takes its place.
        self.queue.submit(Some(&scan.id), work).ok()?;
        remember(&mut self.lock(), &scan);
        Some(scan)
    }

    /// Stops a scan. What it had shown is gone. Whether it was still going.
    pub fn cancel(&self, scan: &Scan) -> bool {
        let going = !Scan::is_over(&scan.lock());
        scan.turn(State::Canceled);
        self.queue.cancel(&scan.id);
        going
    }
}
