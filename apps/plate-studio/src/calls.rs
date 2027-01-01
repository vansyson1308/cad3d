//! The calls of other programs that are under way, so that one can be taken back.
//!
//! A call and the word that takes it back come on lines of their own, in either order. So a call is
//! known here from the moment its head is read, before its body is asked for (see
//! [`crate::http::ask_if`]), and until its line is done with. Whether it is still wanted is asked
//! before it is begun, before and after it takes its turn at the kernel, and a last time where the
//! file it makes is whole and is about to get its name: there the call is settled, once and for good.
//! A word that comes sooner leaves nothing of the call. One that comes later changes nothing and is
//! told so.
//!
//! A word for a call that is not here is told that, and is not kept: it can neither pile up nor hit
//! a later call of the same name.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const OPEN: u8 = 0;
const CANCELED: u8 = 1;
const COMMITTED: u8 = 2;

/// One call of a program, from its head to its answer.
#[derive(Debug)]
pub struct Call {
    /// Whose it is and what they call it, as the kernel's queue has it too.
    lane: String,
    at: AtomicU8,
}

/// Where a call stands once it was to be taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It writes nothing, now or later.
    Stopped,
    /// It was at its writing before the word came. Its answer tells what came of that.
    Committed,
}

impl Call {
    fn settle(&self, to: u8) -> u8 {
        let order = Ordering::SeqCst;
        match self.at.compare_exchange(OPEN, to, order, order) {
            Ok(_) => to,
            Err(was) => was,
        }
    }

    /// Asked right before the first thing the call writes gets its name: whether it may. From then on
    /// it cannot be taken back, and whatever else it writes belongs to the same.
    pub fn commit(&self) -> bool {
        self.settle(COMMITTED) == COMMITTED
    }

    fn cancel(&self) -> Standing {
        match self.settle(CANCELED) {
            COMMITTED => Standing::Committed,
            _ => Standing::Stopped,
        }
    }

    pub fn canceled(&self) -> bool {
        self.at.load(Ordering::SeqCst) == CANCELED
    }

    pub fn committed(&self) -> bool {
        self.at.load(Ordering::SeqCst) == COMMITTED
    }
}

/// Every call that is under way.
#[derive(Default)]
pub struct Calls(Mutex<Vec<Arc<Call>>>);

/// A call for as long as it is under way.
pub struct Begun<'a> {
    calls: &'a Calls,
    call: Arc<Call>,
}

impl Begun<'_> {
    pub fn call(&self) -> &Arc<Call> {
        &self.call
    }
}

impl Drop for Begun<'_> {
    fn drop(&mut self) {
        self.calls.all().retain(|c| !Arc::ptr_eq(c, &self.call));
    }
}

impl Calls {
    fn all(&self) -> MutexGuard<'_, Vec<Arc<Call>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new call of `lane`.
    pub fn begin(&self, lane: String) -> Begun<'_> {
        let at = AtomicU8::new(OPEN);
        let call = Arc::new(Call { lane, at });
        self.all().push(Arc::clone(&call));
        Begun { calls: self, call }
    }

    fn of(&self, lane: &str) -> Vec<Arc<Call>> {
        let all = self.all();
        all.iter().filter(|c| c.lane == lane).cloned().collect()
    }

    /// Takes back the call of `lane`: where it stands now, or nothing where there is none. A program
    /// that has two calls of one name takes back both, and is told of a stop only if both are.
    pub fn cancel(&self, lane: &str) -> Option<Standing> {
        let all: Vec<Standing> = self.of(lane).iter().map(|c| c.cancel()).collect();
        let written = all.contains(&Standing::Committed);
        let one = if written {
            Standing::Committed
        } else {
            Standing::Stopped
        };
        (!all.is_empty()).then_some(one)
    }

    /// Whether the call of `lane` was taken back, and is not one of two of which the other stands.
    pub fn canceled(&self, lane: &str) -> bool {
        let all = self.of(lane);
        !all.is_empty() && all.iter().all(|c| c.canceled())
    }

    /// Whether the call of `lane` has come to its writing.
    pub fn committed(&self, lane: &str) -> bool {
        self.of(lane).iter().any(|c| c.committed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_to_settle_a_call_settles_it_for_good() {
        let calls = Calls::default();
        let a = calls.begin("a".into());
        assert_eq!(calls.cancel("a"), Some(Standing::Stopped));
        assert!(!a.call().commit());
        assert_eq!(calls.cancel("a"), Some(Standing::Stopped));
        let b = calls.begin("b".into());
        assert!(b.call().commit() && b.call().commit());
        assert_eq!(calls.cancel("b"), Some(Standing::Committed));
        assert!(b.call().committed() && !b.call().canceled());
    }

    #[test]
    fn a_word_for_no_call_is_forgotten_and_a_call_with_its_end() {
        let calls = Calls::default();
        assert_eq!(calls.cancel("a"), None);
        let a = calls.begin("a".into());
        assert!(!calls.canceled("a") && a.call().commit());
        drop(a);
        assert_eq!(calls.cancel("a"), None);
        assert!(calls.all().is_empty());
    }

    /// Of a word and a writing that come at once exactly one is right, and both know which.
    #[test]
    fn a_word_and_a_writing_at_once_never_both_have_it() {
        for _ in 0..2000 {
            let calls = Calls::default();
            let a = calls.begin("a".into());
            let (said, wrote) = std::thread::scope(|s| {
                let said = s.spawn(|| calls.cancel("a"));
                let wrote = a.call().commit();
                (said.join().expect("it ends"), wrote)
            });
            let stopped = said == Some(Standing::Stopped);
            assert_eq!(stopped, !wrote);
        }
    }
}
