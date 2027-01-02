//! What has changed, told as it happens. A page or an agent asks for what came after the last it
//! heard of, and the answer waits until there is something.

use std::collections::VecDeque;
use std::io;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::shelf::Act;

/// How many changes are remembered for those who come back late.
const KEPT: usize = 200;

/// One change to something kept.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    #[serde(skip)]
    number: u64,
    /// What kind of thing it is, such as `project`.
    pub kind: &'static str,
    pub id: String,
    pub name: String,
    pub version: u64,
    pub by: String,
    pub what: String,
}

/// What came after a mark.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    /// What to ask with next.
    pub mark: String,
    pub changes: Vec<Change>,
    /// The mark is not known here: changes may have been missed, so read afresh.
    pub lost: bool,
}

#[derive(Default)]
struct State {
    number: u64,
    last: VecDeque<Change>,
    shut: bool,
}

pub struct Feed {
    /// This run of the workbench, told by [`Feed::run`]: a mark from another one says nothing here.
    run: String,
    state: Mutex<State>,
    changed: Condvar,
}

impl Feed {
    /// The feed of a run that begins now, named by 64 bits from the system's own source.
    pub fn new() -> io::Result<Feed> {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Feed {
            run: bytes.iter().map(|b| format!("{b:02x}")).collect(),
            state: Mutex::default(),
            changed: Condvar::new(),
        })
    }

    /// What tells this run of the workbench from every other, on whatever folder and port. All who
    /// work through the workbench are told it, and it lets nobody in: whoever is told the same one
    /// by two sides that are open knows that both work in one store. It comes of nothing on this
    /// machine, is kept nowhere, and is over when the workbench ends. Each mark begins with it and
    /// a dash.
    pub fn run(&self) -> &str {
        &self.run
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn tell(&self, kind: &'static str, id: &str, name: &str, version: u64, act: &Act) {
        let mut s = self.lock();
        s.number += 1;
        let number = s.number;
        s.last.push_back(Change {
            number,
            kind,
            id: id.into(),
            name: name.into(),
            version,
            by: act.by.clone(),
            what: act.what.clone(),
        });
        while s.last.len() > KEPT {
            s.last.pop_front();
        }
        drop(s);
        self.changed.notify_all();
    }

    /// What came after `mark`, waiting for it as long as `patience`. A mark this run did not give,
    /// such as `now`, is answered at once with one it knows.
    pub fn after(&self, mark: &str, patience: Duration) -> News {
        let mut s = self.lock();
        let seen = mark
            .strip_prefix(&self.run)
            .and_then(|m| m.strip_prefix('-'))
            .and_then(|m| m.parse::<u64>().ok())
            // Between it and the oldest remembered nothing may be missing.
            .filter(|m| *m <= s.number && s.last.front().is_none_or(|o| o.number <= m + 1));
        let mark = |s: &State| format!("{}-{}", self.run, s.number);
        let Some(seen) = seen else {
            return News {
                mark: mark(&s),
                changes: Vec::new(),
                lost: true,
            };
        };
        let until = Instant::now() + patience;
        while s.number == seen && !s.shut {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            s = self
                .changed
                .wait_timeout(s, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        News {
            mark: mark(&s),
            changes: s.last.iter().filter(|c| c.number > seen).cloned().collect(),
            lost: false,
        }
    }

    /// Lets everyone go who waits, now and from now on.
    pub fn shut(&self) {
        self.lock().shut = true;
        self.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const NOW: Duration = Duration::ZERO;
    const LONG: Duration = Duration::from_secs(60);

    fn tell(f: &Feed, version: u64) {
        f.tell("project", "p-1", "gá", version, &Act::new("ai", "sửa"));
    }

    #[test]
    fn a_waiter_hears_of_the_next_change_and_of_none_twice() {
        let f = Arc::new(Feed::new().expect("a feed"));
        let first = f.after("now", LONG);
        assert!(first.lost && first.changes.is_empty());
        let (g, mark) = (Arc::clone(&f), first.mark.clone());
        let waiting = std::thread::spawn(move || g.after(&mark, LONG));
        tell(&f, 2);
        let heard = waiting.join().expect("an answer");
        assert_eq!((heard.lost, heard.changes.len()), (false, 1));
        assert_eq!(heard.changes[0].version, 2);
        tell(&f, 3);
        tell(&f, 4);
        let more = f.after(&heard.mark, LONG);
        let versions: Vec<u64> = more.changes.iter().map(|c| c.version).collect();
        assert_eq!(versions, [3, 4]);
        assert_eq!(f.after(&more.mark, NOW).changes, []);
        // One who comes back after more than is remembered is told to read afresh.
        for v in 0..KEPT as u64 {
            tell(&f, v);
        }
        assert!(!f.after(&more.mark, NOW).lost);
        tell(&f, 0);
        assert!(f.after(&more.mark, NOW).lost);
        // As is one who heard it from another run.
        let other = Feed::new().expect("a feed");
        assert_ne!(other.run(), f.run());
        assert!(other.after(&more.mark, NOW).lost);
    }

    #[test]
    fn nobody_is_kept_waiting_by_the_end() {
        let f = Arc::new(Feed::new().expect("a feed"));
        let mark = f.after("now", NOW).mark;
        let (g, m) = (Arc::clone(&f), mark.clone());
        let waiting = std::thread::spawn(move || g.after(&m, LONG));
        f.shut();
        assert!(waiting.join().expect("an answer").changes.is_empty());
        assert!(f.after(&mark, LONG).changes.is_empty());
    }
}
