//! A person's yes to the figures of a plate: which figures, from which source, in which design of
//! which project in which folder. Without one that holds, a draft is not saved as a revision and a
//! revision is not packed. It says that somebody held the numbers against the drawing. It does not
//! say that the part may be made.
//!
//! It is given on a page of the workbench, see [`crate::approve`], and nowhere else. What is kept of
//! it carries a seal, made with a key that stays in the data folder, so that a record changed or
//! copied by hand is told from one written here. Whoever can read the key can make a seal, and a
//! program that runs as the user can: this keeps tools honest and accidents out, no more.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::clock;
use crate::key::Key;
use crate::model::{content_hash, sha256_hex};
use crate::origins::{Origins, figures};
use crate::project::Project;
use crate::source::Source;
use crate::store::{Barred, StoreError, Stored};

/// The contract this keeps, see docs/round7-contract.json.
pub const SCHEMA: &str = "hsa.plate-approval/v1";
pub const VERSION: u32 = 1;

/// What of the contract is kept here, for whoever packs or starts these programs to go by.
pub fn contract() -> Value {
    json!({
        "schema": SCHEMA,
        "version": VERSION,
        "fieldOrigins": true,
        "approvalInWorkbench": true,
        "exportsApprovedOnly": true,
        "linkedDrawing": true,
        "proposalsOutliveRestart": true,
        "imports": ["plate", "lightdock", "digit"],
    })
}

/// A yes as it is stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Approval {
    /// The code of the folder it was given in.
    pub workspace: String,
    pub project: String,
    /// The revision it is of, or none of a draft.
    pub revision: Option<String>,
    pub content_hash: String,
    /// See [`Trail::design_version`].
    pub design_version: u64,
    pub source: Source,
    pub field_origins: Origins,
    /// The figures nobody was known to have given, each with the value the person confirmed.
    pub confirmed: BTreeMap<String, f64>,
    pub approved_at: String,
    pub seal: String,
}

/// What is kept of where a project's figures come from and of who said yes to them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trail {
    /// Of the draft.
    pub field_origins: Origins,
    pub source: Source,
    /// The version of the last write that changed the figures, their rules or their source: 0 where
    /// that was before this was kept. A new name or a note is no new design.
    pub design_version: u64,
    /// The last yes to the draft, whether or not it still holds.
    pub approval: Option<Approval>,
    /// Of each revision, by its id.
    pub revisions: BTreeMap<String, Kept>,
}

impl Trail {
    /// Of a project the program made up whole, revisions and all.
    pub fn made_up(p: &Project) -> Trail {
        let kept = Kept {
            field_origins: Origins::DEFAULTED,
            approval: None,
        };
        Trail {
            revisions: p
                .revisions
                .iter()
                .map(|r| (r.id.clone(), kept.clone()))
                .collect(),
            ..Trail::started(Origins::DEFAULTED)
        }
    }

    /// Of a new project whose figures come from `field_origins`.
    pub fn started(field_origins: Origins) -> Trail {
        Trail {
            field_origins,
            ..Trail::default()
        }
    }

    /// Of a copy: the figures come from where they did, and nobody approved the copy.
    pub fn copied(mut self) -> Trail {
        self.approval = None;
        for kept in self.revisions.values_mut() {
            kept.approval = None;
        }
        self
    }
}

/// What a revision keeps for good.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Kept {
    pub field_origins: Origins,
    pub approval: Option<Approval>,
}

/// How a draft or a revision stands with its approval.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// A draft nobody approved.
    Pending,
    Approved,
    /// Approved once, and not as it is now.
    Stale,
    /// A revision without a record of an approval.
    Legacy,
}

/// A state, why it is so, and the record it goes by.
pub struct Standing<'a> {
    pub state: State,
    /// Empty where it is approved.
    pub reason: &'static str,
    pub approval: Option<&'a Approval>,
}

/// What an approval is asked for of: the draft, or a revision by its id.
pub type Of<'a> = Option<&'a str>;

/// An approval that cannot be given as asked.
fn barred(code: &'static str, message: String, more: Value) -> StoreError {
    StoreError::Barred(Box::new(Barred {
        status: 422,
        code,
        message,
        more,
    }))
}

/// The key seals are made with, made the first time one is needed.
struct Sealer {
    dir: PathBuf,
    key: Mutex<Option<Key>>,
}

/// HMAC-SHA-256, as RFC 2104 gives it. The key is a text of 64 letters, one block.
fn hmac(key: &str, text: &str) -> String {
    let pad = |with: u8| {
        let mut block = [with; 64];
        for (b, k) in block.iter_mut().zip(key.bytes()) {
            *b ^= k;
        }
        block
    };
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(text);
    let outer = Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner.finalize());
    outer
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Sealer {
    const FILE: &'static str = "approval.key";

    /// `f` with the key, or nothing where there is none yet.
    fn with<T>(&self, f: impl FnOnce(&Key) -> T) -> Option<T> {
        let mut key = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        if key.is_none() {
            *key = Key::at(&self.dir.join(Self::FILE));
        }
        key.as_ref().map(f)
    }

    /// Makes a key where there is none.
    fn ready(&self) -> io::Result<()> {
        if self.with(|_| ()).is_some() {
            return Ok(());
        }
        let (new, at) = (Key::new()?, self.dir.join(Self::FILE));
        match new.put_first(&at) {
            // Put back with a copy of the folder meanwhile, or a file that holds no key. One is what
            // the approvals of that copy were sealed with, and nothing makes it again.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if self.with(|_| ()).is_some() {
                    return Ok(());
                }
                new.put(&at)?;
            }
            done => done?,
        }
        *self.key.lock().unwrap_or_else(PoisonError::into_inner) = Some(new);
        Ok(())
    }
}

/// Everything of `a` but its seal, as one text.
fn sealed(a: &Approval) -> String {
    json!([
        "plate-studio/approval@1",
        a.workspace,
        a.project,
        a.revision,
        a.content_hash,
        a.design_version,
        a.source,
        a.field_origins,
        a.confirmed,
        a.approved_at,
    ])
    .to_string()
}

/// Gives, moves and checks the approvals of one data folder.
pub struct Approvals {
    place: String,
    sealer: Sealer,
}

impl Approvals {
    pub fn new(dir: PathBuf, place: &str) -> Approvals {
        Approvals {
            place: place.into(),
            sealer: Sealer {
                dir,
                key: Mutex::new(None),
            },
        }
    }

    fn seal(&self, a: &Approval) -> Option<String> {
        self.seal_of(&sealed(a))
    }

    /// The seal of a record that reads `text`, or nothing where there is no key yet.
    pub(crate) fn seal_of(&self, text: &str) -> Option<String> {
        self.sealer.with(|k| hmac(k.show(), text))
    }

    /// The same, with a key made for it where there is none.
    pub(crate) fn seal_new(&self, text: &str) -> Result<String, StoreError> {
        self.sealer.ready()?;
        let seal = self.seal_of(text);
        seal.ok_or_else(|| "Chưa có khóa để ghi lần duyệt.".into())
    }

    /// The code of the folder its approvals are given in.
    pub(crate) fn place(&self) -> &str {
        &self.place
    }

    /// Why `a` does not count for `of` in `s` at all, wherever its figures stand.
    fn foreign(&self, s: &Stored, of: Of, a: &Approval) -> Option<&'static str> {
        if a.workspace != self.place {
            return Some("movedStore");
        }
        let ours = self.seal(a).is_some_and(|seal| seal == a.seal);
        // The draft's figures may be given again since; a revision's cannot.
        let origins = of.is_none() || a.field_origins == Self::origins(s, of);
        let fits = ours && origins && a.project == s.id && a.revision.as_deref() == of;
        (!fits).then_some("altered")
    }

    /// How `of` stands in `s`. There must be such a revision.
    pub fn standing<'a>(&self, s: &'a Stored, of: Of) -> Standing<'a> {
        let t = &s.trail;
        let (approval, content) = match of {
            None => (t.approval.as_ref(), content_hash(&s.project.draft.spec)),
            Some(r) => (
                t.revisions.get(r).and_then(|k| k.approval.as_ref()),
                s.project
                    .revision(r)
                    .map_or_else(String::new, |r| r.content_hash.clone()),
            ),
        };
        let Some(a) = approval else {
            let (state, reason) = match of {
                None => (State::Pending, "never"),
                Some(_) => (State::Legacy, "noEvidence"),
            };
            return Standing {
                state,
                reason,
                approval,
            };
        };
        let moved_on = || {
            if of.is_none() && a.source != t.source {
                return Some("sourceChanged");
            }
            let same =
                a.content_hash == content && (of.is_some() || a.design_version == t.design_version);
            (!same).then_some(if of.is_none() { "edited" } else { "altered" })
        };
        match self.foreign(s, of, a).or_else(moved_on) {
            None => Standing {
                state: State::Approved,
                reason: "",
                approval,
            },
            Some(reason) => Standing {
                state: State::Stale,
                reason,
                approval,
            },
        }
    }

    /// The origins of `of` in `s`.
    pub fn origins(s: &Stored, of: Of) -> Origins {
        match of {
            None => s.trail.field_origins,
            Some(r) => s
                .trail
                .revisions
                .get(r)
                .map(|k| k.field_origins)
                .unwrap_or_default(),
        }
    }

    /// The figures of `of` that nobody is known to have given and that no approval of this project
    /// with the same source has confirmed at the value they have. A person must, by their value.
    pub fn to_confirm(&self, s: &Stored, of: Of) -> Vec<(&'static str, f64)> {
        let spec = match of {
            None => &s.project.draft.spec,
            Some(r) => match s.project.revision(r) {
                Some(r) => &r.spec,
                None => return Vec::new(),
            },
        };
        let before = self.confirmed(s);
        Self::origins(s, of)
            .unsaid(spec)
            .filter(|(path, value)| !before.contains(&(path.to_string(), value.to_bits())))
            .collect()
    }

    /// Every figure and value that an approval of `s` with its present source confirmed.
    fn confirmed(&self, s: &Stored) -> Vec<(String, u64)> {
        let t = &s.trail;
        let draft = t.approval.iter().map(|a| (None, a));
        let saved = t.revisions.iter();
        let saved = saved.filter_map(|(r, k)| Some((Some(r.as_str()), k.approval.as_ref()?)));
        draft
            .chain(saved)
            .filter(|(of, a)| a.source == t.source && self.foreign(s, *of, a).is_none())
            .flat_map(|(_, a)| a.confirmed.iter().map(|(p, v)| (p.clone(), v.to_bits())))
            .collect()
    }

    /// Records a yes to `of`, which stands as the person saw it. `confirmed` is what they confirmed
    /// now; what earlier approvals did is added. Every figure that needs it must be there.
    pub fn approve(
        &self,
        s: &mut Stored,
        of: Of,
        confirmed: &BTreeMap<String, f64>,
        at: &str,
    ) -> Result<(), StoreError> {
        if self.standing(s, of).state == State::Approved {
            return Err("Đã duyệt rồi, không cần duyệt lại.".into());
        }
        if s.trail.source == Source::None {
            return Err(barred(
                "noSource",
                "Chọn ảnh bản vẽ để đối chiếu, hoặc xác nhận là nhập tay không có bản vẽ.".into(),
                json!({}),
            ));
        }
        let open = self.to_confirm(s, of);
        let still: Vec<&str> = open
            .iter()
            .filter(|(path, value)| confirmed.get(*path) != Some(value))
            .map(|(path, _)| *path)
            .collect();
        if !still.is_empty() {
            let message = format!(
                "Còn {} số chưa ai nhập, cần xác nhận từng giá trị: {}.",
                still.len(),
                still.join(", ")
            );
            return Err(barred(
                "unconfirmed",
                message,
                json!({ "toConfirm": still }),
            ));
        }
        let origins = Self::origins(s, of);
        let (spec, content) = match of {
            None => {
                let spec = &s.project.draft.spec;
                (spec, content_hash(spec))
            }
            Some(r) => {
                let r = s.project.revision(r).ok_or(StoreError::NotFound)?;
                (&r.spec, r.content_hash.clone())
            }
        };
        let confirmed = origins.unsaid(spec).map(|(p, v)| (p.to_string(), v));
        let mut a = Approval {
            workspace: self.place.clone(),
            project: s.id.clone(),
            revision: of.map(String::from),
            content_hash: content,
            design_version: s.trail.design_version,
            source: s.trail.source.clone(),
            field_origins: origins,
            confirmed: confirmed.collect(),
            approved_at: at.into(),
            seal: String::new(),
        };
        a.seal = self.seal_new(&sealed(&a))?;
        match of {
            None => s.trail.approval = Some(a),
            Some(r) => s.trail.revisions.entry(r.into()).or_default().approval = Some(a),
        }
        Ok(())
    }

    /// Gives the revision `r`, just saved from the draft, what the draft had: its origins and its
    /// approval, which from here on is that of the revision alone.
    pub fn hand_on(&self, s: &mut Stored, r: &str) {
        let mut approval = s.trail.approval.clone();
        if let Some(a) = &mut approval {
            a.revision = Some(r.into());
            a.seal = self.seal(a).unwrap_or_default();
        }
        // As the person saw them: the draft may have been given a figure again since, at its value.
        let seen = approval.as_ref().map(|a| a.field_origins);
        let field_origins = seen.unwrap_or(s.trail.field_origins);
        let kept = Kept {
            field_origins,
            approval,
        };
        s.trail.revisions.insert(r.into(), kept);
    }

    /// The figures of `of`, where they come from, and how they stand, as every answer tells it.
    pub fn told_whole(&self, s: &Stored, of: Of) -> Value {
        let spec = match of {
            None => Some(&s.project.draft.spec),
            Some(r) => s.project.revision(r).map(|r| &r.spec),
        };
        json!({
            "figures": spec.map(figures),
            "fieldOrigins": Self::origins(s, of),
            "approval": self.told(s, of),
        })
    }

    /// Lets `of` through if it is approved as it is, and says what is missing if not.
    pub fn gate(&self, s: &Stored, of: Of) -> Result<(), StoreError> {
        let standing = self.standing(s, of);
        let (status, code, message) = match (standing.state, of) {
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
                "Bản nháp đã đổi sau lần duyệt trước nên cần duyệt lại.".into(),
            ),
            (State::Stale, Some(r)) => (
                409,
                "stale_approval",
                format!("Lần duyệt ghi cho mốc {r} không còn dùng được nên cần duyệt lại."),
            ),
        };
        let mut more = self.told(s, of);
        more["project"] = json!(s.id);
        more["of"] = json!(of.unwrap_or("draft"));
        Err(StoreError::Barred(Box::new(Barred {
            status,
            code,
            message,
            more,
        })))
    }

    /// How `of` stands, as every answer tells it. No seal and nothing of the folder is in it.
    pub fn told(&self, s: &Stored, of: Of) -> Value {
        let now = self.standing(s, of);
        let content = match of {
            None => content_hash(&s.project.draft.spec),
            Some(r) => s
                .project
                .revision(r)
                .map_or_else(String::new, |r| r.content_hash.clone()),
        };
        let mut v = json!({
            "state": now.state,
            "contentHash": content,
            "toConfirm": self.to_confirm(s, of).iter().map(|(p, _)| *p).collect::<Vec<_>>(),
            "page": page(&s.id, of),
        });
        if !now.reason.is_empty() {
            v["reason"] = json!(now.reason);
        }
        if of.is_none() {
            v["designVersion"] = json!(s.trail.design_version);
        }
        if let Some(a) = now.approval {
            v["approvedAt"] = json!(a.approved_at);
            v["source"] = json!(a.source);
            if now.state == State::Approved && of.is_some() {
                v["designVersion"] = json!(a.design_version);
                v["evidence"] = json!(Evidence::of(a).map(|e| e.evidence));
            }
        }
        v
    }
}

/// Where `of` in project `id` is approved, from the workbench's address on.
pub fn page(id: &str, of: Of) -> String {
    match of {
        None => format!("approve.html#project={id}"),
        Some(r) => format!("approve.html#project={id}&revision={r}"),
    }
}

/// What a package says of the approval of its revision: nothing of the folder or the person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    pub schema: String,
    pub meaning: String,
    pub project: String,
    pub revision: String,
    pub content_hash: String,
    pub design_version: u64,
    pub source: Source,
    pub field_origins: Origins,
    pub confirmed: BTreeMap<String, f64>,
    pub approved_at: String,
    /// A code of all of the above, so that one part of it is not changed by itself. It is no
    /// signature: whoever writes a package can work it out.
    pub evidence: String,
}

impl Evidence {
    const MEANING: &'static str =
        "Người vận hành đã đối chiếu các số này với nguồn. Đây không phải duyệt gia công.";

    /// Of the approval of a revision.
    pub fn of(a: &Approval) -> Option<Evidence> {
        let mut e = Evidence {
            schema: SCHEMA.into(),
            meaning: Self::MEANING.into(),
            project: a.project.clone(),
            revision: a.revision.clone()?,
            content_hash: a.content_hash.clone(),
            design_version: a.design_version,
            source: a.source.clone(),
            field_origins: a.field_origins,
            confirmed: a.confirmed.clone(),
            approved_at: a.approved_at.clone(),
            evidence: String::new(),
        };
        e.evidence = e.code();
        Some(e)
    }

    fn code(&self) -> String {
        let all = json!([
            self.schema,
            self.meaning,
            self.project,
            self.revision,
            self.content_hash,
            self.design_version,
            self.source,
            self.field_origins,
            self.confirmed,
            self.approved_at,
        ]);
        sha256_hex(all.to_string().as_bytes())
    }

    /// Whether it says what an approval of revision `id`, with these figures, says.
    pub fn fits(&self, id: &str, spec: &crate::model::PlateSpec) -> bool {
        let unsaid = self.field_origins.unsaid(spec);
        let confirmed: BTreeMap<String, f64> = unsaid.map(|(p, v)| (p.to_string(), v)).collect();
        self.schema == SCHEMA
            && self.meaning == Self::MEANING
            && self.revision == id
            && self.content_hash == content_hash(spec)
            && self.source.sound()
            && clock::is_iso(&self.approved_at)
            && self.confirmed == confirmed
            && self.evidence == self.code()
    }
}

#[cfg(test)]
mod tests {
    use super::{Evidence, SCHEMA, hmac};
    use crate::model::{content_hash, sample_spec};
    use crate::origins::Origins;
    use crate::source::Source;

    #[test]
    fn evidence_is_in_the_form_it_is_written_in() {
        let spec = sample_spec();
        let drawing = |sha256: &str| Source::Drawing {
            sha256: sha256.into(),
            bytes: 24,
            media_type: "image/png".into(),
            width: 1,
            height: 1,
        };
        let manual = |id: &str| Source::Manual { id: id.into() };
        let fits = |source: Source, at: &str| {
            let mut e = Evidence {
                schema: SCHEMA.into(),
                meaning: Evidence::MEANING.into(),
                project: "p-0123456789ab".into(),
                revision: "R1".into(),
                content_hash: content_hash(&spec),
                design_version: 1,
                source,
                field_origins: Origins::DEFAULTED,
                confirmed: Default::default(),
                approved_at: at.into(),
                evidence: String::new(),
            };
            let all = Origins::DEFAULTED.unsaid(&spec);
            e.confirmed = all.map(|(path, v)| (path.to_string(), v)).collect();
            e.evidence = e.code();
            // Whatever it says, telling it is no trouble.
            let _ = e.source.words();
            e.fits("R1", &spec)
        };
        let at = "2026-12-24T09:00:00Z";
        assert!(fits(manual("manual-0123abcd"), at));
        assert!(fits(drawing(&"0a".repeat(32)), at));
        assert!(!fits(Source::None, at));
        for no in [
            "",
            "a\u{1ea5}\u{1ea5}\u{1ea5}\u{1ea5}\u{1ea5}",
            &"0".repeat(63),
            &"\n".repeat(64),
        ] {
            assert!(!fits(drawing(no), at), "{no:?}");
        }
        for no in ["", "manual-", "manual-0123abc\n", "manual-0123abcd, by us"] {
            assert!(!fits(manual(no), at), "{no:?}");
        }
        for no in ["", "2026-12-24", "2026-12-24T09:00:00Z\n  Approved."] {
            assert!(!fits(manual("manual-0123abcd"), no), "{no:?}");
        }
    }

    #[test]
    fn the_seal_is_hmac_sha_256() {
        // RFC 4231, the second case: a key shorter than a block.
        assert_eq!(
            hmac("Jefe", "what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
