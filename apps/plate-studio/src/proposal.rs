//! Changes an agent puts forward and has not made: what the plate would be, held for the one
//! version of the one project it was made from. They live only as long as the program does; what
//! was applied is known from the project's own list of changes.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use crate::model::{Locks, PlateSpec, sha256_hex};
use crate::origins::Origins;
use crate::search::Hold;

/// How many are held at once, over all projects. The oldest go first.
const KEPT: usize = 200;

#[derive(Clone, Debug)]
pub struct Proposal {
    /// See [`id`]: putting the same thing forward twice gives the same one.
    pub id: String,
    pub project: String,
    /// The version it was made from, the only one it can be applied to.
    pub base_version: u64,
    pub base_spec: PlateSpec,
    pub spec: PlateSpec,
    /// The draft's locks afterwards. Figures of a revision come with the locks they were saved
    /// with; nothing else here opens or shuts one.
    pub locks: Locks,
    /// Where its figures come from: what is named in it was given by hand.
    pub origins: Origins,
    /// The revision it goes on from, if it starts from one.
    pub from: Option<String>,
    pub note: Option<String>,
    /// What to call the step.
    pub label: String,
    /// What was held and is changed all the same, on the user's word.
    pub opened: Vec<Hold>,
}

/// The id of a proposal: a code of all it says, whichever way its figures were written.
pub fn id(p: &Proposal) -> String {
    let text = serde_json::json!([
        "plate-studio/proposal@2",
        p.project,
        p.base_version,
        p.spec,
        p.locks,
        p.origins,
        p.from,
        p.note,
        p.label,
    ]);
    format!("q-{}", &sha256_hex(text.to_string().as_bytes())[..16])
}

/// A proposal of one kind of project.
pub trait PutForward: Clone {
    fn id(&self) -> &str;
}

impl PutForward for Proposal {
    fn id(&self) -> &str {
        &self.id
    }
}

/// The proposals of one kind of project.
pub struct Proposals<P = Proposal>(Mutex<VecDeque<P>>);

impl<P> Default for Proposals<P> {
    fn default() -> Proposals<P> {
        Proposals(Mutex::default())
    }
}

impl<P: PutForward> Proposals<P> {
    /// Holds `p`, in place of an earlier one that says the same.
    pub fn hold(&self, p: P) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|o| o.id() != p.id());
        all.push_back(p);
        while all.len() > KEPT {
            all.pop_front();
        }
    }

    pub fn get(&self, id: &str) -> Option<P> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter().find(|p| p.id() == id).cloned()
    }
}
