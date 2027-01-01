//! Declared models as stored: the present one, the steps back and forward, the revisions, which
//! never change, who said yes to which content, and what was handed over. What a model says and what
//! comes of it is `parametric`'s.
//!
//! A person's yes is given on the page, see [`crate::approve`], and is of one content of one project
//! in one folder. It asks for no drawing: there may be none. Any change of the draft makes a design
//! of its own, so a yes to what was there before no longer holds, not even where the change is taken
//! back.

use std::collections::BTreeSet;

use parametric::model::Model;
use parametric::package::Evidence;
use parametric::review::Examined;
use parametric::sweep::Seen;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::approval::{Approvals, Of, State};
use crate::clock;
use crate::docks::{MAX_EXPORTS, next_revision};
use crate::shelf::{Barred, Entry, Kept, Mark, StoreError};
use crate::sources::{self, Sources, kept};
use crate::store::MAX_HISTORY;

/// How much of a file its steps back may take up, and as much its steps forward, in bytes.
const HISTORY_BYTES: usize = 2 * 1024 * 1024;
/// How much its revisions may.
const REVISION_BYTES: usize = 8 * 1024 * 1024;

/// A yes as it is stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelApproval {
    /// The code of the folder it was given in.
    pub workspace: String,
    /// The project's id.
    pub project: String,
    /// The revision it is of, or none of a draft.
    pub revision: Option<String>,
    pub content_hash: String,
    /// See [`ModelFile::design_version`].
    pub design_version: u64,
    pub approved_at: String,
    /// Of a model that moves: what was known of its way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Seen>,
    /// The code of the record of who gave the figures, and of what was taken for granted, that the
    /// person was shown. One given before there was such a record has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources_sha256: Option<String>,
    pub seal: String,
}

impl ModelApproval {
    /// Everything of it but its seal, as one text.
    fn text(&self) -> String {
        let mut all = json!([
            "plate-studio/model-approval@1",
            self.workspace,
            self.project,
            self.revision,
            self.content_hash,
            self.design_version,
            self.approved_at,
        ]);
        // Of a still model it is the text it always was.
        if let (Some(all), Some(path)) = (all.as_array_mut(), &self.path) {
            all.push(json!(path));
        }
        if let (Some(all), Some(sources)) = (all.as_array_mut(), &self.sources_sha256) {
            all.push(json!({ "sources": sources }));
        }
        all.to_string()
    }
}

/// One state to go back or forward to, and what the step was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelStep {
    pub label: String,
    pub model: Model,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Who gave the figures of this very state.
    #[serde(default, skip_serializing_if = "Sources::is_empty")]
    pub sources: Sources,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRevision {
    /// R1, R2 and on.
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub by: String,
    pub parent: Option<String>,
    pub note: String,
    pub model: Model,
    /// Who gave its figures, as far as that was known then.
    #[serde(default, skip_serializing_if = "Sources::is_empty")]
    pub sources: Sources,
    pub content_hash: String,
    /// How it stood when it was saved, see [`Examined::status`].
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<ModelApproval>,
}

/// A package handed over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelExport {
    pub revision: String,
    pub exported_at: String,
    pub by: String,
    pub file_name: String,
    pub package_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelFile {
    pub id: String,
    pub version: u64,
    pub saved_at: String,
    pub name: String,
    pub model: Model,
    /// Who gave the figures of the present model, as far as there is something to show for it. It is
    /// no part of the content, and where nothing is known nothing is written.
    #[serde(default, skip_serializing_if = "Sources::is_empty")]
    pub sources: Sources,
    /// The revision the present model goes on from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Places of the model only the user changes, such as `parameters.D` or `parts.bracket`.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub locks: BTreeSet<String>,
    /// The version of the last write that changed the model. A name or a note is no new design.
    pub design_version: u64,
    /// The last yes to the draft, whether or not it still holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<ModelApproval>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<ModelRevision>,
    pub undo: Vec<ModelStep>,
    pub redo: Vec<ModelStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exports: Vec<ModelExport>,
    pub log: Vec<Entry>,
}

impl Kept for ModelFile {
    const PREFIX: &'static str = "a-";
    const KIND: &'static str = "parametric";

    fn read(bytes: &[u8]) -> Result<ModelFile, String> {
        let mut f: ModelFile = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        // Another program may have put another figure there. The source was not of that one.
        f.sources = kept(&f.sources, &f.model);
        for r in &mut f.revisions {
            r.sources = kept(&r.sources, &r.model);
        }
        for s in f.undo.iter_mut().chain(&mut f.redo) {
            s.sources = kept(&s.sources, &s.model);
        }
        let mut altered = f.revisions.iter().filter(|r| !r.intact());
        match altered.next() {
            Some(r) => Err(format!("Mốc {} không còn nguyên vẹn.", r.id)),
            None => Ok(f),
        }
    }

    fn text(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a model is JSON")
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

    /// The second form has a yes that goes with who gave the figures, the third a word on who gave
    /// each place of a target. A program of before either refuses a file with what it does not know,
    /// rather than lose it.
    fn form(&self) -> u32 {
        let steps = self.undo.iter().chain(&self.redo).map(|s| &s.sources);
        let revisions = self.revisions.iter().map(|r| &r.sources);
        let mut all = steps.chain(revisions).chain([&self.sources]);
        if all.any(sources::is_later) {
            return 3;
        }
        let of = self.revisions.iter().map(|r| &r.approval);
        let mut all = of.chain([&self.approval]).flatten();
        match all.any(|a| a.sources_sha256.is_some()) {
            true => 2,
            false => 1,
        }
    }

    fn settled(&mut self, before: &ModelFile, version: u64) {
        if self.model != before.model {
            self.design_version = version;
        }
    }
}

impl ModelRevision {
    /// Whether its model is still the one that was saved.
    pub fn intact(&self) -> bool {
        self.model.content_hash() == self.content_hash
    }
}

/// How long `m` and what goes with it are as they are written.
fn bytes(m: &Model, sources: &Sources) -> usize {
    m.value().to_string().len() + json!(sources).to_string().len()
}

/// Lets the oldest of `steps` go until the rest is within bounds.
fn trimmed(steps: &mut Vec<ModelStep>) {
    let (mut room, mut keep) = (HISTORY_BYTES, 0);
    for s in steps.iter().rev().take(MAX_HISTORY) {
        let long = bytes(&s.model, &s.sources);
        if long > room {
            break;
        }
        (room, keep) = (room - long, keep + 1);
    }
    steps.drain(..steps.len() - keep);
}

/// How a draft or a revision stands with its approval, and why.
pub struct ModelStanding<'a> {
    pub state: State,
    /// Empty where it is approved.
    pub reason: &'static str,
    pub approval: Option<&'a ModelApproval>,
}

impl ModelFile {
    /// A project yet to be stored.
    pub fn new(name: &str, model: Model) -> ModelFile {
        ModelFile {
            id: String::new(),
            version: 0,
            saved_at: String::new(),
            name: name.into(),
            model,
            sources: Sources::new(),
            parent: None,
            note: String::new(),
            locks: BTreeSet::new(),
            design_version: 1,
            approval: None,
            revisions: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            exports: Vec::new(),
            log: Vec::new(),
        }
    }

    pub fn revision(&self, id: &str) -> Option<&ModelRevision> {
        self.revisions.iter().find(|r| r.id == id)
    }

    /// Puts `model` in the place of the present one, which becomes a step back called `label`, and
    /// `sources` in the place of those that go with it.
    pub fn step_to(&mut self, label: &str, model: Model, parent: Option<String>, sources: Sources) {
        self.undo.push(ModelStep {
            label: label.into(),
            model: std::mem::replace(&mut self.model, model),
            parent: std::mem::replace(&mut self.parent, parent),
            sources: std::mem::replace(&mut self.sources, sources),
        });
        trimmed(&mut self.undo);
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
        to.push(ModelStep {
            label: step.label.clone(),
            model: std::mem::replace(&mut self.model, step.model),
            parent: std::mem::replace(&mut self.parent, step.parent),
            sources: std::mem::replace(&mut self.sources, step.sources),
        });
        trimmed(to);
        Ok(step.label)
    }

    /// Keeps the present model as a revision, for good, with the yes it has. `e` is how it was found
    /// to stand.
    pub fn save_revision(
        &mut self,
        name: &str,
        by: &str,
        e: &Examined,
        approvals: &Approvals,
    ) -> Result<(), StoreError> {
        self.gate(approvals, None)?;
        let there = self.revisions.iter();
        let there = there.map(|r| [&r.id, &r.name, &r.content_hash].map(String::as_str));
        let now = self.model.content_hash();
        let (id, name) = next_revision(name, [&now, &e.content_hash], e.passes(), there)?;
        let revisions = self.revisions.iter();
        let taken: usize = revisions.map(|r| bytes(&r.model, &r.sources)).sum();
        if taken + bytes(&self.model, &self.sources) > REVISION_BYTES {
            let m = "Các mốc của dự án này đã đầy tệp. Mở mốc cần sửa tiếp thành một dự án mới.";
            return Err(m.into());
        }
        // From here on it is that of the revision alone.
        let mut approval = self.approval.clone();
        if let Some(a) = &mut approval {
            a.revision = Some(id.clone());
            a.seal = approvals.seal_new(&a.text())?;
        }
        self.revisions.push(ModelRevision {
            id: id.clone(),
            name,
            created_at: clock::now(),
            by: by.into(),
            parent: self.parent.replace(id),
            note: std::mem::take(&mut self.note),
            model: self.model.clone(),
            sources: self.sources.clone(),
            content_hash: e.content_hash.clone(),
            status: e.status().into(),
            approval,
        });
        Ok(())
    }

    pub fn note_export(&mut self, x: ModelExport) {
        self.exports.push(x);
        let extra = self.exports.len().saturating_sub(MAX_EXPORTS);
        self.exports.drain(..extra);
    }

    /// The code of the content of `of`. There must be such a revision.
    fn content(&self, of: Of) -> String {
        match of {
            None => self.model.content_hash(),
            Some(r) => self
                .revision(r)
                .map_or_else(String::new, |r| r.content_hash.clone()),
        }
    }

    /// Who gave the figures of `of` and what is taken for granted of it. There must be such a revision.
    pub fn record(&self, of: Of) -> Value {
        match of.and_then(|r| self.revision(r)) {
            Some(r) => sources::record(&r.model, &r.sources),
            None => sources::record(&self.model, &self.sources),
        }
    }

    /// How `of` stands.
    pub fn standing(&self, approvals: &Approvals, of: Of) -> ModelStanding<'_> {
        let approval = match of {
            None => self.approval.as_ref(),
            Some(r) => self.revision(r).and_then(|r| r.approval.as_ref()),
        };
        let stands = |state, reason| ModelStanding {
            state,
            reason,
            approval,
        };
        let Some(a) = approval else {
            return match of {
                None => stands(State::Pending, "never"),
                Some(_) => stands(State::Legacy, "noEvidence"),
            };
        };
        if a.workspace != approvals.place() {
            return stands(State::Stale, "movedStore");
        }
        let ours = approvals.seal_of(&a.text()).is_some_and(|s| s == a.seal);
        if !ours || a.project != self.id || a.revision.as_deref() != of {
            return stands(State::Stale, "altered");
        }
        let same = a.content_hash == self.content(of)
            && (of.is_some() || a.design_version == self.design_version);
        if !same {
            let why = of.map_or("edited", |_| "altered");
            return stands(State::Stale, why);
        }
        // Who gave a figure is a part of what was agreed to, though it is none of the content.
        let sources = a.sources_sha256.as_ref();
        match (
            sources.map(|s| *s == parametric::record::sha256(&self.record(of))),
            of,
        ) {
            // A revision keeps the yes it was saved with, as it was given then.
            (Some(true), _) | (None, Some(_)) => stands(State::Approved, ""),
            (Some(false), None) => stands(State::Stale, "sourcesChanged"),
            (Some(false), Some(_)) => stands(State::Stale, "altered"),
            (None, None) => stands(State::Stale, "sourcesUnseen"),
        }
    }

    /// How `of` stands, as every answer tells it. No seal and nothing of the folder is in it.
    pub fn told(&self, approvals: &Approvals, of: Of) -> Value {
        let now = self.standing(approvals, of);
        let mut v = json!({
            "state": now.state,
            "contentHash": self.content(of),
            "page": page(&self.id, of),
        });
        if !now.reason.is_empty() {
            v["reason"] = json!(now.reason);
        }
        if of.is_none() {
            v["designVersion"] = json!(self.design_version);
        }
        if let Some(a) = now.approval {
            v["approvedAt"] = json!(a.approved_at);
            if of.is_some() {
                v["designVersion"] = json!(a.design_version);
            }
            if let Some(path) = &a.path {
                v["path"] = json!(path);
            }
        }
        v
    }

    /// Lets `of` through if a person said yes to it as it is, and says what is missing if not.
    pub fn gate(&self, approvals: &Approvals, of: Of) -> Result<(), StoreError> {
        let (status, code, message) = match (self.standing(approvals, of).state, of) {
            (State::Approved, _) => return Ok(()),
            (State::Pending | State::Legacy, None) => (
                403,
                "approval_required",
                "Bản nháp chưa được người dùng duyệt nên chưa lưu mốc được.".into(),
            ),
            (State::Pending | State::Legacy, Some(r)) => (
                403,
                "approval_required",
                format!("Mốc {r} không có bằng chứng duyệt nên chưa xuất được."),
            ),
            (State::Stale, None) => (
                409,
                "stale_approval",
                match self.standing(approvals, of).reason {
                    "sourcesChanged" => "Nguồn của số liệu đã đổi sau lần duyệt trước nên cần duyệt lại.",
                    "sourcesUnseen" => "Lần duyệt trước chưa kèm nguồn số và giả định nên cần xem lại rồi duyệt lại.",
                    _ => "Bản nháp đã đổi sau lần duyệt trước nên cần duyệt lại.",
                }
                .into(),
            ),
            (State::Stale, Some(r)) => (
                409,
                "stale_approval",
                format!("Lần duyệt ghi cho mốc {r} không còn dùng được nên cần duyệt lại."),
            ),
        };
        let mut more = self.told(approvals, of);
        more["project"] = json!(self.id);
        more["of"] = json!(of.unwrap_or("draft"));
        Err(StoreError::Barred(Box::new(Barred {
            status,
            code,
            message,
            more,
        })))
    }

    /// Whether the yes to `of` holds and was given on something else than `now` of its way.
    pub fn saw_another(&self, approvals: &Approvals, of: Of, now: &Seen) -> bool {
        let s = self.standing(approvals, of);
        s.state == State::Approved && s.approval.is_some_and(|a| a.path.as_ref() != Some(now))
    }

    /// Records a yes to `of`, which stands as the person saw it.
    /// For a model that moves, `path` says what they were shown of its way.
    pub fn approve(
        &mut self,
        approvals: &Approvals,
        of: Of,
        at: &str,
        path: Option<Seen>,
    ) -> Result<(), StoreError> {
        let anew = (path.as_ref()).is_some_and(|p| self.saw_another(approvals, of, p));
        if !anew && self.standing(approvals, of).state == State::Approved {
            return Err("Đã duyệt rồi, không cần duyệt lại.".into());
        }
        let mut a = ModelApproval {
            workspace: approvals.place().into(),
            project: self.id.clone(),
            revision: of.map(String::from),
            content_hash: self.content(of),
            design_version: self.design_version,
            approved_at: at.into(),
            path,
            sources_sha256: Some(parametric::record::sha256(&self.record(of))),
            seal: String::new(),
        };
        a.seal = approvals.seal_new(&a.text())?;
        match of {
            None => self.approval = Some(a),
            Some(r) => {
                let mut all = self.revisions.iter_mut();
                let r = all.find(|x| x.id == r).ok_or(StoreError::NotFound)?;
                r.approval = Some(a);
            }
        }
        Ok(())
    }

    /// What a package says of the approval of revision `r`, or why there is to be no package.
    pub fn evidence(&self, approvals: &Approvals, r: &str) -> Result<Evidence, StoreError> {
        self.gate(approvals, Some(r))?;
        let a = self.standing(approvals, Some(r)).approval;
        let a = a.ok_or(StoreError::NotFound)?;
        Ok(Evidence::new(
            &self.name,
            r,
            &a.content_hash,
            a.design_version,
            &a.approved_at,
        )
        .with_path(a.path.clone())
        .with_sources(a.sources_sha256.clone()))
    }
}

/// Where `of` in project `id` is approved, from the workbench's address on.
pub fn page(id: &str, of: Of) -> String {
    format!("model.html#project={id}&approve={}", of.unwrap_or("draft"))
}

/// The places of `locks` that are changed where `changed` are, each at its own place or at one it
/// lies in.
pub fn held(locks: &BTreeSet<String>, changed: &[String]) -> Vec<String> {
    let within = |a: &str, b: &str| a == b || a.strip_prefix(b).is_some_and(|r| r.starts_with('.'));
    locks
        .iter()
        .filter(|l| changed.iter().any(|c| within(c, l) || within(l, c)))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::held;

    #[test]
    fn a_lock_holds_what_lies_in_it_and_whatever_it_lies_in() {
        let locks = ["parameters.D", "parts.bracket"].map(String::from).into();
        let of = |c: &str| held(&locks, &[c.into()]);
        assert_eq!(of("parameters.D.value"), ["parameters.D"]);
        assert_eq!(of("parameters.D2.value"), [""; 0]);
        assert_eq!(of("parts.bracket.features.plate.to"), ["parts.bracket"]);
        assert_eq!(of("parts"), ["parts.bracket"]);
        assert_eq!(of("occurrences.x"), [""; 0]);
    }
}
