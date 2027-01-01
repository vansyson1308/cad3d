//! MORPH ONE digits as stored: the present figures and the steps back and forward. A digit has no
//! revisions and nothing to export: it shows how bars turn, and is no part to be made. A segment
//! trace is no part of one either: see [`crate::traces`].

use morph_one::spec::DigitSpec;
use serde::{Deserialize, Serialize};

use crate::shelf::{Entry, Kept, Mark};
use crate::store::MAX_HISTORY;

/// One state to go back or forward to, and what the step was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DigitStep {
    pub label: String,
    pub spec: DigitSpec,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DigitFile {
    pub id: String,
    pub version: u64,
    pub saved_at: String,
    pub name: String,
    pub spec: DigitSpec,
    pub undo: Vec<DigitStep>,
    pub redo: Vec<DigitStep>,
    pub log: Vec<Entry>,
}

impl Kept for DigitFile {
    const PREFIX: &'static str = "m-";
    const KIND: &'static str = "digit";

    fn read(bytes: &[u8]) -> Result<DigitFile, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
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

impl DigitFile {
    /// A project yet to be stored.
    pub fn new(name: &str, spec: DigitSpec) -> DigitFile {
        DigitFile {
            id: String::new(),
            version: 0,
            saved_at: String::new(),
            name: name.into(),
            spec,
            undo: Vec::new(),
            redo: Vec::new(),
            log: Vec::new(),
        }
    }

    /// Puts `spec` in the place of the present figures, which become a step back called `label`.
    pub fn step_to(&mut self, label: &str, spec: DigitSpec) {
        self.undo.push(DigitStep {
            label: label.into(),
            spec: std::mem::replace(&mut self.spec, spec),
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
        });
        Ok(step.label)
    }
}
