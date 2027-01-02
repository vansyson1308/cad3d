//! Changes an agent puts forward and has not made: what the project would be, held for the one
//! version of the one project it was made from. They are kept in the data folder too, one file for
//! each kind of project, so that a proposal is still there after a restart; what was applied is
//! known from the project's own list of changes. Nothing here applies one.
//!
//! Of the file only what can be checked is believed. An id is a code of what its proposal says,
//! and each entry has a code of the whole of it, so one that was altered is dropped. A disk that
//! takes nothing costs no more than that: the proposals live as long as the program. Where another
//! program puts a file back while this one runs, what can be believed of it is taken in before the
//! next is written.

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::calls::Call;
use crate::model::{Locks, PlateSpec, sha256_hex};
use crate::origins::Origins;
use crate::search::Hold;
use crate::shelf::{self, Part, StoreError};

/// How many are held at once, over all projects. The oldest go first.
const KEPT: usize = 200;
const FORMAT: &str = "plate-studio-proposals";
const SCHEMA_VERSION: u64 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Proposal {
    /// Putting the same thing forward twice gives the same one, see [`PutForward::code`].
    pub id: String,
    pub project: String,
    /// The version it was made from, the only one it can be applied to.
    pub base_version: u64,
    /// The draft it was made from, see [`draft_code`].
    pub base: String,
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

/// A proposal of one kind of project.
pub trait PutForward: Clone + Serialize + DeserializeOwned {
    /// The file they are kept in.
    const FILE: &'static str;
    fn id(&self) -> &str;
    /// The id it should have: a code of all it says, whichever way its figures were written.
    fn code(&self) -> String;
}

impl PutForward for Proposal {
    const FILE: &'static str = "plates.json";

    fn id(&self) -> &str {
        &self.id
    }

    fn code(&self) -> String {
        id_of(&json!([
            "plate-studio/proposal@2",
            self.project,
            self.base_version,
            self.spec,
            self.locks,
            self.origins,
            self.from,
            self.note,
            self.label,
        ]))
    }
}

/// The id of a proposal that says `what`.
pub fn id_of(what: &Value) -> String {
    format!("q-{}", &sha256_hex(what.to_string().as_bytes())[..16])
}

/// A code of all of `draft`. The number of a version does not tell two drafts apart where a copy of
/// a project was put back while no program had it open.
pub fn draft_code(draft: &impl Serialize) -> String {
    sha256_hex(json!(draft).to_string().as_bytes())
}

/// Refuses a proposal made from the draft with the code `base` where the one of `version` is `now`.
/// A version is only a number, and a copy of the project put back can have the same one.
pub fn made_from(
    base: &str,
    now: &str,
    version: u64,
    log: &[shelf::Entry],
) -> Result<(), StoreError> {
    if now == base {
        return Ok(());
    }
    Err(StoreError::Conflict {
        current: version,
        last: log.last().cloned(),
    })
}

/// One proposal in the file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    /// A code of the whole of it. The id leaves out what does not change what is applied.
    check: String,
    proposal: Value,
}

impl Entry {
    fn of(p: &impl Serialize) -> Entry {
        let proposal = json!(p);
        Entry {
            check: sha256_hex(proposal.to_string().as_bytes()),
            proposal,
        }
    }

    /// The proposal, if it is the one that was put down.
    fn read<P: PutForward>(entry: Value) -> Option<P> {
        let e: Entry = serde_json::from_value(entry).ok()?;
        let p: P = serde_json::from_value(e.proposal).ok()?;
        (Entry::of(&p).check == e.check && p.code() == p.id()).then_some(p)
    }
}

/// All that the file holds.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Whole {
    format: String,
    schema_version: u64,
    proposals: Vec<Value>,
}

/// The entries of a file that holds `bytes`, or nothing where they are none of this program's.
fn entries(bytes: &[u8]) -> Option<Vec<Value>> {
    let whole: Whole = serde_json::from_slice(bytes).ok()?;
    (whole.format == FORMAT && whole.schema_version == SCHEMA_VERSION).then_some(whole.proposals)
}

struct Held<P> {
    all: VecDeque<P>,
    /// What the file held when it was read or written last, if there was one.
    file: Option<Vec<u8>>,
    /// A file is there that could not be read. It is not written over.
    strange: bool,
}

impl<P: PutForward> Held<P> {
    /// Takes in what the file at `path` holds, if that is not what was read or written last.
    fn read(&mut self, path: &Path) {
        let now = match fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => {
                self.strange = true;
                return;
            }
        };
        if now == self.file {
            return;
        }
        let entries = now.as_deref().map_or(Some(Vec::new()), entries);
        self.strange = entries.is_none();
        let theirs = entries.into_iter().flatten().filter_map(Entry::read::<P>);
        // Those held here come after them, as the newer ones.
        for p in theirs.chain(std::mem::take(&mut self.all)) {
            put(&mut self.all, p);
        }
        self.file = now;
    }
}

/// The proposals of one kind of project.
pub struct Proposals<P = Proposal> {
    held: Mutex<Held<P>>,
    path: PathBuf,
    part: Part,
}

impl<P: PutForward> Proposals<P> {
    /// Those kept in the folder of `part`, as far as they can be believed.
    pub fn open(part: Part) -> Proposals<P> {
        let path = part.dir.join(P::FILE);
        let mut held = Held {
            all: VecDeque::new(),
            file: None,
            strange: false,
        };
        held.read(&path);
        Proposals {
            held: Mutex::new(held),
            path,
            part,
        }
    }

    /// Holds `p`, in place of an earlier one that says the same. It is held whatever the disk says;
    /// what goes wrong there is told in words for the user. Only where the `call` it comes from was
    /// taken back is it held nowhere.
    pub fn hold(&self, p: P, call: Option<&Call>) -> Result<Option<String>, StoreError> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let before = held.all.clone();
        put(&mut held.all, p);
        let done = self.write(&mut held, call);
        // Where the disk took nothing, the call is still to be settled.
        if call.is_some_and(|c| !c.commit()) {
            held.all = before;
            // Another program's may have been read meanwhile.
            held.file = None;
            held.read(&self.path);
            return Err(StoreError::Canceled);
        }
        Ok(done.err().map(|e| {
            format!("{e} Đề xuất này chỉ nằm trong bộ nhớ, khởi động lại bàn làm việc là mất.")
        }))
    }

    pub fn get(&self, id: &str) -> Option<P> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.all.iter().find(|p| p.id() == id).cloned()
    }

    fn write(&self, held: &mut Held<P>, call: Option<&Call>) -> Result<(), StoreError> {
        fs::create_dir_all(&self.part.dir)?;
        held.read(&self.path);
        if held.strange {
            fs::rename(&self.path, self.aside())?;
            (held.strange, held.file) = (false, None);
        }
        let whole = Whole {
            format: FORMAT.into(),
            schema_version: SCHEMA_VERSION,
            proposals: held.all.iter().map(|p| json!(Entry::of(p))).collect(),
        };
        let text = serde_json::to_vec(&whole).expect("proposals are JSON");
        self.part
            .write(&self.path, &text, held.file.as_deref(), call)?;
        held.file = Some(text);
        Ok(())
    }

    /// A free name for a file that could not be read.
    fn aside(&self) -> PathBuf {
        let name = |n: u32| self.path.with_extension(format!("unread-{n}.json"));
        (1..).map(name).find(|p| !p.exists()).expect("a free name")
    }
}

fn put<P: PutForward>(all: &mut VecDeque<P>, p: P) {
    all.retain(|o| o.id() != p.id());
    all.push_back(p);
    while all.len() > KEPT {
        all.pop_front();
    }
}
