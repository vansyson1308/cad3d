//! One worker for everything the kernel does, so typing never waits on a build. A page's newer
//! request takes the place of its older one, waiting or running, and the queue is short.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use springrep::ctx::Ctx;

use crate::kernel::{Failure, Kernel};

/// The most jobs that wait. A page has at most one, so this is a number of open pages.
pub const MAX_WAITING: usize = 8;

type Work = Box<dyn FnOnce(&dyn Kernel, &Ctx) + Send>;

struct Job {
    /// Jobs of one lane replace each other; a job without one is always done.
    lane: Option<String>,
    ctx: Ctx,
    work: Work,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<Job>,
    running: Option<(Option<String>, Ctx)>,
    stopped: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The queue is full.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Busy;

pub struct Queue {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Queue {
    pub fn new(kernel: Arc<dyn Kernel>) -> Queue {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
        });
        let own = Arc::clone(&shared);
        let worker = std::thread::spawn(move || run(&own, &*kernel));
        Queue {
            shared,
            worker: Some(worker),
        }
    }

    /// Queues `work` and returns where its answer comes. In a lane, it cancels the job running
    /// there and takes the place of the one waiting; a job dropped so answers
    /// [`Failure::Canceled`].
    pub fn submit<T: Send + 'static>(
        &self,
        lane: Option<&str>,
        work: impl FnOnce(&dyn Kernel, &Ctx) -> Result<T, Failure> + Send + 'static,
    ) -> Result<Answer<T>, Busy> {
        let (tx, rx) = channel();
        let ctx = Ctx::new();
        let job = Job {
            lane: lane.map(str::to_string),
            ctx,
            work: Box::new(move |k, ctx| {
                let done = catch_unwind(AssertUnwindSafe(|| work(k, ctx)));
                let done = done.unwrap_or_else(|_| {
                    Err(Failure::Kernel {
                        stage: "Kernel",
                        reason: "dừng đột ngột khi đang tính".into(),
                    })
                });
                // Nobody waits any more where the page was closed.
                let _ = tx.send(if ctx.is_canceled() {
                    Err(Failure::Canceled)
                } else {
                    done
                });
            }),
        };
        let mut s = self.shared.lock();
        if job.lane.is_some() {
            if let Some((l, ctx)) = &s.running
                && *l == job.lane
            {
                ctx.cancel();
            }
            s.waiting.retain(|j| j.lane != job.lane);
        }
        if s.waiting.len() >= MAX_WAITING {
            return Err(Busy);
        }
        s.waiting.push_back(job);
        drop(s);
        self.shared.changed.notify_all();
        Ok(Answer(rx))
    }

    /// Stops the job of `lane`, waiting or running. It answers [`Failure::Canceled`]. Whether
    /// there was one.
    pub fn cancel(&self, lane: &str) -> bool {
        let mut s = self.shared.lock();
        let is = |l: &Option<String>| l.as_deref() == Some(lane);
        let before = s.waiting.len();
        s.waiting.retain(|j| !is(&j.lane));
        let mut found = s.waiting.len() < before;
        if let Some((l, ctx)) = &s.running
            && is(l)
        {
            ctx.cancel();
            found = true;
        }
        found
    }
}

/// Where a job's answer comes.
pub struct Answer<T>(Receiver<Result<T, Failure>>);

impl<T> Answer<T> {
    /// Waits for the answer. A job another took the place of was dropped unanswered: canceled.
    pub fn wait(self) -> Result<T, Failure> {
        self.0.recv().unwrap_or(Err(Failure::Canceled))
    }
}

fn run(shared: &Shared, kernel: &dyn Kernel) {
    loop {
        let mut s = shared.lock();
        let job = loop {
            if s.stopped {
                return;
            }
            match s.waiting.pop_front() {
                Some(job) => break job,
                None => {
                    s = shared
                        .changed
                        .wait(s)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            }
        };
        s.running = Some((job.lane.clone(), job.ctx.clone()));
        drop(s);
        (job.work)(kernel, &job.ctx);
        shared.lock().running = None;
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        let mut s = self.shared.lock();
        s.stopped = true;
        s.waiting.clear();
        if let Some((_, ctx)) = &s.running {
            ctx.cancel();
        }
        drop(s);
        self.shared.changed.notify_all();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
