//! A project: revisions that never change once saved, one draft on top of them, and a record of
//! what was exported. Its JSON is the file a user keeps and sends.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::clock;
use crate::evaluate::{Baseline, domain, input_findings};
use crate::model::{Locks, PlateSpec, SCHEMA_VERSION, UNIT, content_hash, sample_spec, sha256_hex};

/// What a project file says it is.
pub const FORMAT: &str = "plate-studio/project";
/// The most revisions one project holds.
pub const MAX_REVISIONS: usize = 500;
/// The name of the project the app starts with.
pub const SAMPLE_NAME: &str = "Đổi cụm gá • 01";

/// A saved state. `content_hash` covers the plate and its rules; `revision_hash` covers the whole
/// record and its parent's hash, so a file edited by hand is told from one the app wrote.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Revision {
    /// `R1`, `R2` and on, in the order saved.
    pub id: String,
    pub name: String,
    pub created_at: String,
    /// The revision its draft started from.
    pub parent: Option<String>,
    /// The revision it was compared with.
    pub baseline: Option<String>,
    pub spec: PlateSpec,
    pub locks: Locks,
    pub note: String,
    pub content_hash: String,
    pub revision_hash: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub spec: PlateSpec,
    pub locks: Locks,
    pub note: String,
    pub parent: Option<String>,
    pub baseline: Option<String>,
}

/// One package made for a revision, so that the file sent can be told again later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportRecord {
    pub revision: String,
    pub exported_at: String,
    pub file_name: String,
    pub package_sha256: String,
    pub step_sha256: String,
    pub kernel_version: String,
    pub kernel_source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub format: String,
    pub schema_version: u32,
    pub unit: String,
    pub name: String,
    pub created_at: String,
    /// Whether the app made it as the sample to try.
    pub sample: bool,
    pub revisions: Vec<Revision>,
    pub draft: Draft,
    pub exports: Vec<ExportRecord>,
}

/// Why a file or a request is not a project the app can open, in words for the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Invalid {
    /// Not JSON, or not of this shape.
    Malformed(String),
    /// Written by a later version of the app.
    Newer(u64),
    /// Of the right shape, with contents that contradict each other or a limit.
    Inconsistent(Vec<String>),
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Invalid::Malformed(m) => write!(f, "Tệp không đọc được: {m}"),
            Invalid::Newer(v) => write!(
                f,
                "Tệp dùng định dạng phiên bản {v}, ứng dụng này đọc tới phiên bản {SCHEMA_VERSION}. Hãy mở bằng bản Plate Studio mới hơn."
            ),
            Invalid::Inconsistent(reasons) => {
                write!(f, "Tệp có nội dung không khớp: {}", reasons.join(" "))
            }
        }
    }
}

/// `text` without the characters a one-line name cannot hold, its ends trimmed.
pub fn one_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A name the app accepts, or why not.
pub fn checked_name(text: &str) -> Result<String, String> {
    let name = one_line(text);
    if name.is_empty() {
        return Err("Tên không được để trống.".into());
    }
    if name.chars().count() > domain::NAME {
        return Err(format!("Tên dài tối đa {} ký tự.", domain::NAME));
    }
    Ok(name)
}

fn revision_hash(r: &Revision, parent_hash: &str) -> String {
    let quote = |s: &str| serde_json::to_string(s).expect("a string is JSON");
    let or_none = |s: &Option<String>| s.clone().unwrap_or_else(|| "-".into());
    let l = &r.locks;
    sha256_hex(
        format!(
            "plate-studio/revision@1\nid={}\nname={}\ncreatedAt={}\nparent={}\nparentHash={parent_hash}\nbaseline={}\nlocks={},{},{},{}\nnote={}\ncontent={}\n",
            r.id,
            quote(&r.name),
            r.created_at,
            or_none(&r.parent),
            or_none(&r.baseline),
            l.a_pattern,
            l.b_pattern,
            l.b_rotation,
            l.plate_size,
            quote(&r.note),
            content_hash(&r.spec),
        )
        .as_bytes(),
    )
}

/// `R7` as 7.
fn number(id: &str) -> Option<u32> {
    let n = id.strip_prefix('R')?;
    let v: u32 = n.parse().ok()?;
    (v > 0 && v.to_string() == n).then_some(v)
}

impl Project {
    /// A project whose draft is `spec`, with no revision yet.
    pub fn new(name: &str, spec: PlateSpec) -> Project {
        Project {
            format: FORMAT.into(),
            schema_version: SCHEMA_VERSION,
            unit: UNIT.into(),
            name: name.into(),
            created_at: clock::now(),
            sample: false,
            revisions: Vec::new(),
            draft: Draft {
                spec,
                locks: Locks::default(),
                note: String::new(),
                parent: None,
                baseline: None,
            },
            exports: Vec::new(),
        }
    }

    /// The project the app starts with: the sample plate, saved as R1.
    pub fn sample() -> Project {
        let mut p = Project::new(SAMPLE_NAME, sample_spec());
        p.sample = true;
        p.save_revision("Bản khách đã duyệt trước khi đổi B")
            .expect("the sample is in range");
        p
    }

    pub fn revision(&self, id: &str) -> Option<&Revision> {
        self.revisions.iter().find(|r| r.id == id)
    }

    fn hash_of(&self, id: Option<&str>) -> String {
        id.and_then(|id| self.revision(id))
            .map_or_else(|| "-".into(), |r| r.revision_hash.clone())
    }

    /// The revision called `id` as something to compare with.
    pub fn as_baseline(&self, id: Option<&str>) -> Option<Baseline> {
        let r = self.revision(id?)?;
        Some(Baseline {
            label: r.id.clone(),
            spec: r.spec.clone(),
        })
    }

    /// Freezes the draft as the next revision. A plate that breaks a rule can be saved, and stays
    /// marked as one; a plate with figures the app cannot use cannot.
    pub fn save_revision(&mut self, name: &str) -> Result<&Revision, String> {
        let name = checked_name(name)?;
        if let Some(f) = input_findings(&self.draft.spec).first() {
            return Err(f.message.clone());
        }
        if self.revisions.len() >= MAX_REVISIONS {
            return Err(format!("Một dự án giữ tối đa {MAX_REVISIONS} mốc."));
        }
        if let Some(r) = self.revisions.iter().find(|r| r.name == name) {
            return Err(format!("Mốc {} đã dùng tên này. Chọn tên khác.", r.id));
        }
        let content = content_hash(&self.draft.spec);
        if let Some(p) = self.draft.parent.as_deref().and_then(|p| self.revision(p))
            && p.content_hash == content
        {
            return Err(format!(
                "Bản đang sửa giống hệt {}. Chưa có gì để lưu.",
                p.id
            ));
        }
        let next = self.revisions.iter().filter_map(|r| number(&r.id)).max();
        let mut r = Revision {
            id: format!("R{}", next.unwrap_or(0) + 1),
            name,
            created_at: clock::now(),
            parent: self.draft.parent.clone(),
            baseline: self.draft.baseline.clone(),
            spec: self.draft.spec.clone(),
            locks: self.draft.locks.clone(),
            note: self.draft.note.clone(),
            content_hash: content,
            revision_hash: String::new(),
        };
        r.revision_hash = revision_hash(&r, &self.hash_of(r.parent.as_deref()));
        self.draft.parent = Some(r.id.clone());
        if self.draft.baseline.is_none() {
            self.draft.baseline = Some(r.id.clone());
        }
        self.draft.note = String::new();
        self.revisions.push(r);
        Ok(self.revisions.last().expect("just pushed"))
    }

    /// Every way the project contradicts itself, a limit, or its own codes.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.format != FORMAT {
            out.push("Đây không phải tệp dự án Plate Studio.".to_string());
        }
        if self.unit != UNIT {
            out.push(format!(
                "Đơn vị “{}” không được hỗ trợ, chỉ nhận mm.",
                self.unit
            ));
        }
        if checked_name(&self.name).as_ref() != Ok(&self.name) {
            out.push("Tên dự án trống, quá dài hoặc có ký tự điều khiển.".into());
        }
        if self.revisions.len() > MAX_REVISIONS {
            out.push(format!("Có hơn {MAX_REVISIONS} mốc."));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut last = 0;
        for r in &self.revisions {
            let id = &r.id;
            match number(id) {
                Some(n) if n > last => last = n,
                _ => out.push(format!("Mã mốc “{id}” sai dạng, trùng hoặc sai thứ tự.")),
            }
            for (what, other) in [("gốc", &r.parent), ("so sánh", &r.baseline)] {
                if let Some(o) = other
                    && !seen.contains(o.as_str())
                {
                    out.push(format!(
                        "Mốc {id} trỏ tới mốc {what} {o} không có trước nó."
                    ));
                }
            }
            seen.insert(id);
            if checked_name(&r.name).as_ref() != Ok(&r.name) {
                out.push(format!(
                    "Tên mốc {id} trống, quá dài hoặc có ký tự điều khiển."
                ));
            }
            if r.note.chars().count() > domain::NOTE {
                out.push(format!(
                    "Ghi chú của mốc {id} dài quá {} ký tự.",
                    domain::NOTE
                ));
            }
            for f in input_findings(&r.spec) {
                out.push(format!("Mốc {id}: {}", f.message));
            }
            if r.content_hash != content_hash(&r.spec) {
                out.push(format!(
                    "Số liệu của mốc {id} không khớp mã nội dung đã lưu."
                ));
            } else if r.revision_hash != revision_hash(r, &self.hash_of(r.parent.as_deref())) {
                out.push(format!(
                    "Hồ sơ của mốc {id} không khớp mã phiên bản đã lưu."
                ));
            }
        }
        out.extend(self.draft_problems(&self.draft));
        for x in &self.exports {
            if !seen.contains(x.revision.as_str()) {
                out.push(format!("Bản ghi xuất trỏ tới mốc {} không có.", x.revision));
            }
        }
        out
    }

    /// Every way `draft` cannot be this project's draft. Figures out of range are not one: a draft
    /// is work under way, and is kept as typed with its review saying what is wrong.
    pub fn draft_problems(&self, draft: &Draft) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if draft.spec.rules.source.chars().count() > domain::SOURCE {
            out.push(format!("Nguồn quy tắc dài quá {} ký tự.", domain::SOURCE));
        }
        for (what, other) in [("gốc", &draft.parent), ("so sánh", &draft.baseline)] {
            if let Some(o) = other
                && self.revision(o).is_none()
            {
                out.push(format!("Bản đang sửa trỏ tới mốc {what} {o} không có."));
            }
        }
        if draft.note.chars().count() > domain::NOTE {
            out.push(format!("Ghi chú dài quá {} ký tự.", domain::NOTE));
        }
        if !(draft.locks.a_pattern && draft.locks.b_pattern) {
            out.push("Bộ lỗ A và bước lỗ B phải khóa khi tìm phương án.".into());
        }
        out
    }

    /// The project as it stood at revision `id`: that revision, all it rests on or was compared
    /// with, and a draft equal to it. Nothing later or beside it goes along.
    pub fn snapshot(&self, id: &str) -> Option<Project> {
        let mut keep: BTreeSet<String> = BTreeSet::new();
        let mut todo = vec![id.to_string()];
        while let Some(id) = todo.pop() {
            let r = self.revision(&id)?;
            if keep.insert(id) {
                todo.extend(r.parent.clone());
                todo.extend(r.baseline.clone());
            }
        }
        let r = self.revision(id)?;
        let mut p = self.clone();
        p.revisions.retain(|r| keep.contains(&r.id));
        p.exports.clear();
        p.draft = Draft {
            spec: r.spec.clone(),
            locks: r.locks.clone(),
            note: String::new(),
            parent: Some(r.id.clone()),
            baseline: r.baseline.clone().or_else(|| Some(r.id.clone())),
        };
        Some(p)
    }

    /// The project as the text of a file.
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("a project is JSON");
        s.push('\n');
        s
    }

    /// Reads a project file, refusing what a later version wrote and what was changed since.
    pub fn from_json(text: &[u8]) -> Result<Project, Invalid> {
        let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
        let value: Value =
            serde_json::from_slice(text).map_err(|e| Invalid::Malformed(place(&e)))?;
        if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(Invalid::Malformed(
                "đây không phải tệp dự án Plate Studio".into(),
            ));
        }
        match value.get("schemaVersion").and_then(Value::as_u64) {
            Some(v) if v > u64::from(SCHEMA_VERSION) => return Err(Invalid::Newer(v)),
            Some(v) if v == u64::from(SCHEMA_VERSION) => {}
            _ => {
                return Err(Invalid::Malformed("thiếu hoặc sai schemaVersion".into()));
            }
        }
        let project: Project =
            serde_json::from_slice(text).map_err(|e| Invalid::Malformed(place(&e)))?;
        match project.problems() {
            p if p.is_empty() => Ok(project),
            p => Err(Invalid::Inconsistent(p)),
        }
    }
}

/// Where a file is no JSON of the shape wanted, and why.
pub(crate) fn place(e: &serde_json::Error) -> String {
    format!("lỗi ở dòng {}, cột {} ({e})", e.line(), e.column())
}

/// `wanted`, or `wanted (2)` and on where `taken` says it is.
pub fn free_name(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(wanted) {
        return wanted.into();
    }
    (2u32..)
        .map(|n| {
            let tail = format!(" ({n})");
            let room = domain::NAME - tail.chars().count();
            let head: String = wanted.chars().take(room).collect();
            format!("{}{tail}", head.trim_end())
        })
        .find(|n| !taken(n))
        .expect("some number is free")
}
