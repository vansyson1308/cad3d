//! MORPH ONE digits as stored: the present figures, the steps back and forward, the revisions, which
//! never change, and what was handed over of them. A segment trace is no part of one: see
//! [`crate::traces`].

use morph_one::review::Examined;
use morph_one::spec::{DigitSpec, content_hash};
use morph_one::stand::Stand;
use serde::{Deserialize, Serialize};

use crate::clock;
use crate::docks::{MAX_EXPORTS, next_revision};
use crate::shelf::{Entry, Kept, Mark};
use crate::store::MAX_HISTORY;

/// One state to go back or forward to, and what the step was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DigitStep {
    pub label: String,
    pub spec: DigitSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DigitRevision {
    /// R1, R2 and on.
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub by: String,
    pub parent: Option<String>,
    pub note: String,
    pub spec: DigitSpec,
    pub content_hash: String,
    /// How it stood when it was saved, see [`Examined::status`].
    pub status: String,
}

/// A package handed over, and how the bars stood in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DigitExport {
    pub revision: String,
    pub stand: Stand,
    pub exported_at: String,
    pub by: String,
    pub file_name: String,
    pub package_sha256: String,
}

/// What came with the revisions is left out of a file that has none of it: digits were stored
/// before there were any.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DigitFile {
    pub id: String,
    pub version: u64,
    pub saved_at: String,
    pub name: String,
    pub spec: DigitSpec,
    /// The revision the present figures go on from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<DigitRevision>,
    pub undo: Vec<DigitStep>,
    pub redo: Vec<DigitStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exports: Vec<DigitExport>,
    pub log: Vec<Entry>,
}

impl Kept for DigitFile {
    const PREFIX: &'static str = "m-";
    const KIND: &'static str = "digit";

    fn read(bytes: &[u8]) -> Result<DigitFile, String> {
        let f: DigitFile = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let mut altered = f.revisions.iter().filter(|r| !r.intact());
        match altered.next() {
            Some(r) => Err(format!("Mốc {} không còn nguyên vẹn.", r.id)),
            None => Ok(f),
        }
    }

    fn text(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(self).expect("a digit is JSON")
    }

    fn mark(&mut self) -> Mark<'_> {
        Mark {
            id: &mut self.id,
            version: &mut self.version,
            saved_at: &mut self.saved_at,
            log: &mut self.log,
            name: &mut self.name,
        }
    }
}

impl DigitRevision {
    /// Whether its figures are still the ones that were saved.
    pub fn intact(&self) -> bool {
        content_hash(&self.spec) == self.content_hash
    }
}

impl DigitFile {
    /// A project yet to be stored.
    pub fn new(name: &str, spec: DigitSpec) -> DigitFile {
        DigitFile {
            id: String::new(),
            version: 0,
            saved_at: String::new(),
            name: name.into(),
            spec,
            parent: None,
            note: String::new(),
            revisions: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            exports: Vec::new(),
            log: Vec::new(),
        }
    }

    pub fn revision(&self, id: &str) -> Option<&DigitRevision> {
        self.revisions.iter().find(|r| r.id == id)
    }

    /// Puts `spec` in the place of the present figures, which become a step back called `label`.
    pub fn step_to(&mut self, label: &str, spec: DigitSpec, parent: Option<String>) {
        self.undo.push(DigitStep {
            label: label.into(),
            spec: std::mem::replace(&mut self.spec, spec),
            parent: std::mem::replace(&mut self.parent, parent),
        });
        let extra = self.undo.len().saturating_sub(MAX_HISTORY);
        self.undo.drain(..extra);
        self.redo.clear();
    }

    /// Goes one step back, or with `forward` one step forward again, and says which.
    pub fn walk(&mut self, forward: bool) -> Result<String, String> {
        let (from, to) = if forward {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let step = from.pop().ok_or(if forward {
            "Không có gì để làm lại."
        } else {
            "Không có gì để hoàn tác."
        })?;
        to.push(DigitStep {
            label: step.label.clone(),
            spec: std::mem::replace(&mut self.spec, step.spec),
            parent: std::mem::replace(&mut self.parent, step.parent),
        });
        Ok(step.label)
    }

    /// Keeps the present figures as a revision, for good. `e` is how they were found to stand.
    pub fn save_revision(&mut self, name: &str, by: &str, e: &Examined) -> Result<(), String> {
        let there = self.revisions.iter();
        let there = there.map(|r| [&r.id, &r.name, &r.content_hash].map(String::as_str));
        let keeps = e.findings.iter().all(|f| f.severity.keeps());
        let (id, name) = next_revision(
            name,
            [&content_hash(&self.spec), &e.content_hash],
            keeps,
            there,
        )?;
        self.revisions.push(DigitRevision {
            id: id.clone(),
            name,
            created_at: clock::now(),
            by: by.into(),
            parent: self.parent.replace(id),
            note: std::mem::take(&mut self.note),
            spec: self.spec.clone(),
            content_hash: e.content_hash.clone(),
            status: e.status().into(),
        });
        Ok(())
    }

    pub fn note_export(&mut self, x: DigitExport) {
        self.exports.push(x);
        let extra = self.exports.len().saturating_sub(MAX_EXPORTS);
        self.exports.drain(..extra);
    }
}
