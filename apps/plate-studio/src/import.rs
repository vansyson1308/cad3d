//! A LightDock, a digit or a declared model out of a file, which is what the program keeps of one in its folder and
//! what the page saves of it. The file is only read: what comes of it is a project of its own,
//! under a new id and at version 1. The lists of its changes and its packages stay behind, for they
//! tell of the other one.
//!
//! What is in the file is held to what the program holds itself to as it writes one. A revision's
//! figures are checked against their code. The word on how it stood is not: every package examines
//! its revision anew.
//!
//! The marks that the user measured a part come along, in the draft as in the revisions. They are
//! part of a revision's code, so without them it would be another revision. They are the user's own
//! word, and so is this: only the page brings a file in, as only the page sets a mark, and a program
//! is refused both.

use std::collections::BTreeSet;

use lightdock::review::{Finding, Severity};
use lightdock::spec::{DockSpec, domain};
use morph_one::spec::DigitSpec;
use parametric::model::Model;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::agent::LABEL;
use crate::clock::is_iso;
use crate::digits::DigitFile;
use crate::docks::{DockFile, MAX_EXPORTS, MAX_REVISIONS};
use crate::model::SCHEMA_VERSION;
use crate::models::ModelFile;
use crate::project::{FORMAT, Invalid, checked_name, place};
use crate::shelf::{Kept, MAX_LOG};
use crate::store::{MAX_HISTORY, Stored};

/// The longest name of who made a change, see [`crate::server`].
const BY: usize = 60;
/// How many reasons one refusal gives.
const REASONS: usize = 6;

/// Figures, and the revision they go on from.
type State<'a, S> = (&'a S, &'a Option<String>);

struct Revision<'a, S> {
    id: &'a str,
    name: &'a str,
    created_at: &'a str,
    by: &'a str,
    note: &'a str,
    now: State<'a, S>,
    content_hash: &'a str,
    status: &'a str,
}

/// What a project of either kind holds, as far as it is checked.
pub struct Contents<'a, S> {
    name: &'a str,
    note: &'a str,
    now: State<'a, S>,
    revisions: Vec<Revision<'a, S>>,
    /// Back, then forward: what each step is called and what it goes to.
    steps: [Vec<(&'a str, State<'a, S>)>; 2],
    exports: usize,
    log: usize,
}

/// A kind of project that can be brought in from a file.
pub trait Brought: Kept + DeserializeOwned {
    type Spec;
    /// What its page is called.
    const PAGE: &'static str;
    fn contents(&self) -> Contents<'_, Self::Spec>;
    /// What is found of figures without making anything of them.
    fn findings(spec: &Self::Spec) -> Vec<Finding>;
    fn code(spec: &Self::Spec) -> String;
    /// Whether a revision is kept of one that stood so.
    fn kept_as(status: &str) -> bool {
        // A draft that makes no shape or has a figure out of range is not kept as a revision.
        ["meetsRules", "breaksRules"].contains(&status)
    }
    /// Leaves out what tells of the project the file was saved from.
    fn leave_behind(&mut self);
}

impl Brought for DockFile {
    type Spec = DockSpec;
    const PAGE: &'static str = "LightDock";

    fn contents(&self) -> Contents<'_, DockSpec> {
        Contents {
            name: &self.name,
            note: &self.draft.note,
            now: (&self.draft.spec, &self.draft.parent),
            revisions: (self.revisions.iter())
                .map(|r| Revision {
                    id: &r.id,
                    name: &r.name,
                    created_at: &r.created_at,
                    by: &r.by,
                    note: &r.note,
                    now: (&r.spec, &r.parent),
                    content_hash: &r.content_hash,
                    status: &r.status,
                })
                .collect(),
            steps: [&self.undo, &self.redo].map(|steps| {
                let steps = steps.iter();
                let one = steps.map(|s| (s.label.as_str(), (&s.spec, &s.parent)));
                one.collect()
            }),
            exports: self.exports.len(),
            log: self.log.len(),
        }
    }

    fn findings(spec: &DockSpec) -> Vec<Finding> {
        lightdock::review::figures(spec)
    }

    fn code(spec: &DockSpec) -> String {
        lightdock::spec::content_hash(spec)
    }

    fn leave_behind(&mut self) {
        self.exports.clear();
        self.log.clear();
    }
}

impl Brought for DigitFile {
    type Spec = DigitSpec;
    const PAGE: &'static str = "MORPH ONE";

    fn contents(&self) -> Contents<'_, DigitSpec> {
        Contents {
            name: &self.name,
            note: &self.note,
            now: (&self.spec, &self.parent),
            revisions: (self.revisions.iter())
                .map(|r| Revision {
                    id: &r.id,
                    name: &r.name,
                    created_at: &r.created_at,
                    by: &r.by,
                    note: &r.note,
                    now: (&r.spec, &r.parent),
                    content_hash: &r.content_hash,
                    status: &r.status,
                })
                .collect(),
            steps: [&self.undo, &self.redo].map(|steps| {
                let steps = steps.iter();
                let one = steps.map(|s| (s.label.as_str(), (&s.spec, &s.parent)));
                one.collect()
            }),
            exports: self.exports.len(),
            log: self.log.len(),
        }
    }

    fn findings(spec: &DigitSpec) -> Vec<Finding> {
        morph_one::review::figures(spec)
    }

    fn code(spec: &DigitSpec) -> String {
        morph_one::spec::content_hash(spec)
    }

    fn leave_behind(&mut self) {
        self.exports.clear();
        self.log.clear();
    }
}

impl Brought for ModelFile {
    type Spec = Model;
    const PAGE: &'static str = "Thiết kế tự do";

    fn contents(&self) -> Contents<'_, Model> {
        Contents {
            name: &self.name,
            note: &self.note,
            now: (&self.model, &self.parent),
            revisions: (self.revisions.iter())
                .map(|r| Revision {
                    id: &r.id,
                    name: &r.name,
                    created_at: &r.created_at,
                    by: &r.by,
                    note: &r.note,
                    now: (&r.model, &r.parent),
                    content_hash: &r.content_hash,
                    status: &r.status,
                })
                .collect(),
            steps: [&self.undo, &self.redo].map(|steps| {
                let steps = steps.iter();
                let one = steps.map(|s| (s.label.as_str(), (&s.model, &s.parent)));
                one.collect()
            }),
            exports: self.exports.len(),
            log: self.log.len(),
        }
    }

    /// Reading a model already refuses what is out of bounds.
    fn findings(_: &Model) -> Vec<Finding> {
        Vec::new()
    }

    fn code(spec: &Model) -> String {
        spec.content_hash()
    }

    fn kept_as(status: &str) -> bool {
        status == "ready"
    }

    /// What it holds was approved in another project, so here it is not approved. Whoever gave its
    /// figures did not do it here either, and anyone may have written into the file that they did.
    fn leave_behind(&mut self) {
        self.exports.clear();
        self.log.clear();
        self.approval = None;
        self.design_version = 1;
        self.sources.clear();
        for r in &mut self.revisions {
            r.approval = None;
            r.sources.clear();
        }
        for s in self.undo.iter_mut().chain(&mut self.redo) {
            s.sources.clear();
        }
    }
}

/// Which page opens the file `v`, where that can be told.
fn page_of(v: &Value) -> Option<&'static str> {
    let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
    if v.get("format").and_then(Value::as_str) == Some(FORMAT) || id.starts_with(Stored::PREFIX) {
        Some("Plate Studio")
    } else if id.starts_with(DockFile::PREFIX) {
        Some(DockFile::PAGE)
    } else if id.starts_with(DigitFile::PREFIX) {
        Some(DigitFile::PAGE)
    } else if id.starts_with(ModelFile::PREFIX) {
        Some(ModelFile::PAGE)
    } else {
        None
    }
}

/// The project in `text`, ready to be stored as another.
pub fn read<T: Brought>(text: &[u8]) -> Result<T, Invalid> {
    let malformed = |e: serde_json::Error| Invalid::Malformed(place(&e));
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
    let v: Value = serde_json::from_slice(text).map_err(malformed)?;
    match page_of(&v) {
        Some(page) if page == T::PAGE => {}
        Some(page) => {
            let why = format!("đây là tệp dự án {page}, mở nó ở trang {page}");
            return Err(Invalid::Malformed(why));
        }
        None => {
            let why = format!("đây không phải tệp dự án {}", T::PAGE);
            return Err(Invalid::Malformed(why));
        }
    }
    // These files have had no mark of their form so far. One that has is from later on.
    match v.get("schemaVersion").and_then(Value::as_u64) {
        Some(v) if v > u64::from(SCHEMA_VERSION) => return Err(Invalid::Newer(v)),
        _ => {}
    }
    let mut project: T = serde_json::from_slice(text).map_err(malformed)?;
    let mut why = problems::<T>(&project.contents());
    if !why.is_empty() {
        let more = why.len().saturating_sub(REASONS);
        why.truncate(REASONS);
        why.extend((more > 0).then(|| format!("Và {more} chỗ khác.")));
        return Err(Invalid::Inconsistent(why));
    }
    project.leave_behind();
    Ok(project)
}

/// Every way a project contradicts itself, a limit, or the codes of its revisions.
fn problems<T: Brought>(c: &Contents<'_, T::Spec>) -> Vec<String> {
    let [undo, redo] = &c.steps;
    let many = [
        (c.revisions.len(), MAX_REVISIONS, "mốc"),
        (undo.len(), MAX_HISTORY, "bước hoàn tác"),
        (redo.len(), MAX_HISTORY, "bước làm lại"),
        (c.exports, MAX_EXPORTS, "lần xuất"),
        (c.log, MAX_LOG, "dòng trong danh sách thay đổi"),
    ];
    let mut out: Vec<String> = many
        .iter()
        .filter(|(n, most, _)| n > most)
        .map(|(n, most, what)| format!("Có {n} {what}, nhiều hơn {most}."))
        .collect();
    if !out.is_empty() {
        // The rest of such a file is not worth the while.
        return out;
    }
    let sound = |name: &str| checked_name(name).is_ok_and(|n| n == name);
    if !sound(c.name) {
        out.push("Tên dự án trống, quá dài hoặc có ký tự điều khiển.".into());
    }
    let (mut ids, mut names) = (BTreeSet::new(), BTreeSet::new());
    for (n, r) in c.revisions.iter().enumerate() {
        let id = r.id;
        if id != format!("R{}", n + 1) {
            out.push(format!("Mã mốc “{id}” sai dạng, trùng hoặc sai thứ tự."));
        }
        state::<T>(&mut out, &format!("Mốc {id}"), r.now, &ids, r.note);
        ids.insert(id);
        if !sound(r.name) {
            out.push(format!(
                "Tên mốc {id} trống, quá dài hoặc có ký tự điều khiển."
            ));
        } else if !names.insert(r.name) {
            out.push(format!("Tên “{}” được dùng cho hai mốc.", r.name));
        }
        if r.content_hash != T::code(r.now.0) {
            out.push(format!(
                "Số liệu của mốc {id} không khớp mã nội dung đã lưu."
            ));
        }
        let by = r.by.chars().count();
        let stood = T::kept_as(r.status);
        if !is_iso(r.created_at) || by == 0 || by > BY || !stood {
            out.push(format!("Hồ sơ của mốc {id} sai dạng."));
        }
    }
    state::<T>(&mut out, "Bản đang sửa", c.now, &ids, c.note);
    for (label, at) in undo.iter().chain(redo) {
        let short: String = label.chars().take(LABEL).collect();
        if short != *label {
            out.push(format!("Tên bước “{short}…” dài quá {LABEL} ký tự."));
        }
        state::<T>(&mut out, &format!("Bước “{short}”"), *at, &ids, "");
    }
    out
}

/// What is wrong with figures, the revision they go on from, one of `there`, and their note.
fn state<T: Brought>(
    out: &mut Vec<String>,
    of: &str,
    (spec, parent): State<'_, T::Spec>,
    there: &BTreeSet<&str>,
    note: &str,
) {
    // Figures that make no shape are work under way. Figures out of range nobody can enter.
    let all = T::findings(spec).into_iter();
    let bad = all.filter(|f| f.severity == Severity::Input);
    out.extend(bad.map(|f| format!("{of}: {}", f.message)));
    if let Some(p) = parent
        && !there.contains(p.as_str())
    {
        out.push(format!("{of} trỏ tới mốc gốc {p} không có trước nó."));
    }
    if note.chars().count() > domain::NOTE {
        out.push(format!("{of}: ghi chú dài quá {} ký tự.", domain::NOTE));
    }
}
