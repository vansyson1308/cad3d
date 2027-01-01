//! LightDock projects as stored: the present figures, the steps back and forward, and the
//! revisions, which never change. A light trace is no part of one: see [`crate::traces`].

use lightdock::review::Examined;
use lightdock::spec::{DockLocks, DockSpec, content_hash, domain};
use serde::{Deserialize, Serialize};

use crate::clock;
use crate::project::{checked_name, one_line};
use crate::shelf::{Entry, Kept, Mark};
use crate::store::MAX_HISTORY;

pub const MAX_REVISIONS: usize = 200;
pub(crate) const MAX_EXPORTS: usize = 200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockDraft {
    pub spec: DockSpec,
    pub locks: DockLocks,
    /// The revision it goes on from.
    pub parent: Option<String>,
    pub note: String,
}

/// One state to go back or forward to, and what the step was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockStep {
    pub label: String,
    pub spec: DockSpec,
    pub locks: DockLocks,
    pub parent: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockRevision {
    /// R1, R2 and on.
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub by: String,
    pub parent: Option<String>,
    pub note: String,
    pub spec: DockSpec,
    pub locks: DockLocks,
    pub content_hash: String,
    /// How it stood when it was saved, see [`Examined::status`].
    pub status: String,
}

/// A package handed over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockExport {
    pub revision: String,
    pub exported_at: String,
    pub by: String,
    pub file_name: String,
    pub package_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockFile {
    pub id: String,
    pub version: u64,
    pub saved_at: String,
    pub name: String,
    pub draft: DockDraft,
    pub revisions: Vec<DockRevision>,
    pub undo: Vec<DockStep>,
    pub redo: Vec<DockStep>,
    pub exports: Vec<DockExport>,
    pub log: Vec<Entry>,
}

impl Kept for DockFile {
    const PREFIX: &'static str = "d-";
    const KIND: &'static str = "lightdock";

    fn read(bytes: &[u8]) -> Result<DockFile, String> {
        let f: DockFile = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let mut altered = f.revisions.iter().filter(|r| !r.intact());
        match altered.next() {
            Some(r) => Err(format!("Mốc {} không còn nguyên vẹn.", r.id)),
            None => Ok(f),
        }
    }

    fn text(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(self).expect("a dock is JSON")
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

impl DockRevision {
    /// Whether its figures are still the ones that were saved.
    pub fn intact(&self) -> bool {
        content_hash(&self.spec) == self.content_hash
    }
}

impl DockFile {
    /// A project yet to be stored.
    pub fn new(name: &str, spec: DockSpec) -> DockFile {
        DockFile {
            id: String::new(),
            version: 0,
            saved_at: String::new(),
            name: name.into(),
            draft: DockDraft {
                spec,
                locks: DockLocks::default(),
                parent: None,
                note: String::new(),
            },
            revisions: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            exports: Vec::new(),
            log: Vec::new(),
        }
    }

    pub fn revision(&self, id: &str) -> Option<&DockRevision> {
        self.revisions.iter().find(|r| r.id == id)
    }

    /// Puts `spec` and `locks` in the place of the draft's, which become a step back called
    /// `label`.
    pub fn step_to(
        &mut self,
        label: &str,
        spec: DockSpec,
        locks: DockLocks,
        parent: Option<String>,
    ) {
        let d = &mut self.draft;
        self.undo.push(DockStep {
            label: label.into(),
            spec: std::mem::replace(&mut d.spec, spec),
            locks: std::mem::replace(&mut d.locks, locks),
            parent: std::mem::replace(&mut d.parent, parent),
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
        let d = &mut self.draft;
        to.push(DockStep {
            label: step.label.clone(),
            spec: std::mem::replace(&mut d.spec, step.spec),
            locks: std::mem::replace(&mut d.locks, step.locks),
            parent: std::mem::replace(&mut d.parent, step.parent),
        });
        Ok(step.label)
    }

    /// Keeps the draft as a revision, for good. `e` is how it was found to stand.
    pub fn save_revision(&mut self, name: &str, by: &str, e: &Examined) -> Result<(), String> {
        let there = self.revisions.iter();
        let there = there.map(|r| [&r.id, &r.name, &r.content_hash].map(String::as_str));
        let keeps = e.findings.iter().all(|f| f.severity.keeps());
        let d = &mut self.draft;
        let (id, name) = next_revision(
            name,
            [&content_hash(&d.spec), &e.content_hash],
            keeps,
            there,
        )?;
        self.revisions.push(DockRevision {
            id: id.clone(),
            name,
            created_at: clock::now(),
            by: by.into(),
            parent: d.parent.replace(id),
            note: std::mem::take(&mut d.note),
            spec: d.spec.clone(),
            locks: d.locks.clone(),
            content_hash: e.content_hash.clone(),
            status: e.status().into(),
        });
        Ok(())
    }

    pub fn note_export(&mut self, x: DockExport) {
        self.exports.push(x);
        let extra = self.exports.len().saturating_sub(MAX_EXPORTS);
        self.exports.drain(..extra);
    }
}

/// The id and the name of the next revision, where one may be kept: the figures `now` have the code
/// that was `reviewed` and make a shape, and neither the name nor the content is `there` already,
/// each by its id, name and code.
pub(crate) fn next_revision<'a>(
    name: &str,
    [now, reviewed]: [&str; 2],
    keeps: bool,
    there: impl DoubleEndedIterator<Item = [&'a str; 3]> + ExactSizeIterator + Clone,
) -> Result<(String, String), String> {
    let name = checked_name(name)?;
    if now != reviewed {
        return Err("Bản nháp khác bản đã soát. Hãy soát lại rồi lưu.".into());
    }
    if !keeps {
        return Err("Số liệu chưa tạo thành khối nên chưa lưu mốc được.".into());
    }
    if there.clone().any(|r| r[1] == name) {
        return Err(format!("Đã có mốc tên “{name}”. Chọn tên khác."));
    }
    if there.len() >= MAX_REVISIONS {
        return Err(format!("Mỗi dự án giữ tối đa {MAX_REVISIONS} mốc."));
    }
    if let Some([id, name, _]) = there.clone().rev().find(|r| r[2] == reviewed) {
        return Err(format!("Nội dung này đã được lưu là {id} “{name}”."));
    }
    Ok((format!("R{}", there.len() + 1), name))
}

/// A note as it is kept.
pub fn checked_note(text: &str) -> Result<String, String> {
    if text.chars().count() > domain::NOTE {
        return Err(format!("Ghi chú dài tối đa {} ký tự.", domain::NOTE));
    }
    Ok(text.lines().map(one_line).collect::<Vec<_>>().join("\n"))
}

/// What of a dock may be held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockHold {
    /// The distances asked for. Always held.
    Rules,
    /// The board, the plug, the LED and the sensor.
    Components,
    /// The base's width and depth.
    Footprint,
}

impl DockHold {
    pub fn words(self) -> &'static str {
        match self {
            DockHold::Rules => "ngưỡng khoảng cách",
            DockHold::Components => "kích thước và chỗ của linh kiện",
            DockHold::Footprint => "chiều rộng và chiều sâu của vỏ",
        }
    }
}

/// What `locks` holds and `to` changes all the same.
pub fn held(from: &DockSpec, to: &DockSpec, locks: &DockLocks) -> Vec<DockHold> {
    let parts = |s: &DockSpec| {
        let s = s.clone();
        (s.board, s.plug, s.led, s.sensor)
    };
    let foot = |s: &DockSpec| (s.shell.width, s.shell.depth);
    let mut out = Vec::new();
    if from.rules != to.rules {
        out.push(DockHold::Rules);
    }
    if locks.components && parts(from) != parts(to) {
        out.push(DockHold::Components);
    }
    if locks.footprint && foot(from) != foot(to) {
        out.push(DockHold::Footprint);
    }
    out
}
