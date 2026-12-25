//! What is handed over of a saved dock: a ZIP with a STEP file of each part that is made, one of
//! the whole, the figures, and what each element is and where it goes. It is made in one go from
//! one revision, examined and built again for it, and opened and checked again before anyone gets
//! it. Traces and what the LED does are no part of it.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::archive::{
    MANIFEST, Packed, Unpacked, alike, format, listed, pretty, stem, step_name, zipped,
};
use crate::build::{
    BASE, Dock, Failure, LED, LENGTH_TOLERANCE, LID, Role, SENSOR, VOLUME_TOLERANCE,
};
use crate::review::{Examined, Facts, Finding, NOT_CHECKED, examine, named};
use crate::spec::{DockSpec, content_hash};
use crate::step::{ReadBack, assembly, part, verify_assembly, verify_part};
use crate::trace::{INPUT, SIGNAL};

pub use crate::archive::FileEntry;

pub const FORMAT: &str = "lightdock/package";

const STATEMENT: &str = "Hình học danh nghĩa không có chỗ giao nhau và đạt các khoảng cách đã nhập. Đây không phải kết luận in được, lắp vừa hay đủ bền.";
/// What a STEP file holds.
const HOLDS: [&str; 3] = [BASE, LID, "assembly"];
/// What is in a package beside its STEP files and its manifest.
const DATA: [&str; 3] = ["project.json", "elements.json", "review.json"];

/// What is packed: one saved revision of one project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Saved {
    pub project: String,
    /// R1, R2 and on.
    pub revision: String,
    pub name: String,
    pub note: String,
    pub created_at: String,
    pub content_hash: String,
    pub spec: DockSpec,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub schema_version: u32,
    pub project: String,
    pub revision: String,
    pub revision_name: String,
    pub content_hash: String,
    pub unit: String,
    pub exported_at: String,
    pub kernel_version: String,
    pub kernel_source: String,
    pub statement: String,
    pub cautions: Vec<String>,
    pub not_checked: Vec<String>,
    /// The worst of all STEP files, read back.
    pub largest_deviation_mm: f64,
    pub length_tolerance_mm: f64,
    pub volume_tolerance_relative: f64,
    /// Every other file.
    pub files: Vec<FileEntry>,
}

#[derive(Clone, Debug)]
pub struct Package {
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub manifest: Manifest,
}

#[derive(Clone, Debug)]
pub enum PackageError {
    /// The figures and their code disagree.
    Altered,
    /// The dock breaks its shape or a rule.
    Blocked(Vec<Finding>),
    Kernel(Failure),
    /// The finished archive did not read back as what went in.
    Archive(Vec<String>),
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageError::Altered => write!(f, "Mốc không còn nguyên vẹn."),
            PackageError::Blocked(all) => {
                write!(
                    f,
                    "Mốc này còn {} chỗ chưa đạt nên không xuất được.",
                    all.len()
                )
            }
            PackageError::Kernel(e) => write!(f, "Đã dừng tạo gói. {e}"),
            PackageError::Archive(why) => {
                write!(
                    f,
                    "Đã dừng tạo gói vì gói đọc lại không khớp. {}",
                    why.join(" ")
                )
            }
        }
    }
}

/// Each element: what it is, where its own origin goes, and which signal it stands for.
pub fn elements(d: &DockSpec, e: &Examined) -> Value {
    let Some((made, _)) = &e.made else {
        return json!([]);
    };
    let all: Vec<Value> = made
        .elements
        .iter()
        .map(|e| {
            let signal = match e.id {
                LED => Some(json!({ "name": SIGNAL, "way": "output" })),
                SENSOR => Some(json!({ "name": INPUT, "way": "input" })),
                _ => None,
            };
            let size = match (e.role, d.is_measured(e.id)) {
                (Role::Made, _) => "designed",
                (Role::Envelope, true) => "measured",
                (Role::Envelope, false) => "illustrative",
            };
            json!({
                "id": e.id,
                "title": named(e.id),
                "role": e.role,
                "size": size,
                "origin": e.at.to_array(),
                "rotationDegrees": [0, 0, 0],
                "signal": signal,
                "measures": e.measures,
            })
        })
        .collect();
    json!(all)
}

/// Where the axes run and what the origin is, for every file of the package.
pub fn axes() -> Value {
    json!({
        "unit": "mm",
        "origin": "Tâm mặt dưới của đế",
        "x": "sang phải, phía đầu cắm",
        "y": "ra sau",
        "z": "lên trên",
        "placing": "điểm trong cụm = điểm của chi tiết + origin; không chi tiết nào bị xoay",
    })
}

fn report(facts: &Facts, findings: &[Finding]) -> Value {
    json!({
        "findings": findings,
        "pairs": facts.pairs,
        "gaps": facts.gaps,
        "ways": facts.ways,
        "notChecked": NOT_CHECKED,
    })
}

fn cautions(e: &Examined) -> Vec<String> {
    let one = |f: &Finding| format!("{}. {}", f.title, f.message);
    e.findings.iter().map(one).collect()
}

/// Reads the STEP file of `holds` back, the file of the whole being called `name`.
fn read_back(
    ctx: &Ctx,
    text: &[u8],
    d: &DockSpec,
    made: &Dock,
    name: &str,
    holds: &str,
) -> Result<ReadBack, Failure> {
    match holds {
        "assembly" => verify_assembly(ctx, text, d, made, name),
        id => verify_part(ctx, text, d, made.get(id)),
    }
}

/// Every STEP file of `made`, each written, read back and held against the figures.
pub fn files_read_back(
    ctx: &Ctx,
    d: &DockSpec,
    made: &Dock,
    name: &str,
) -> Result<Vec<(&'static str, String, ReadBack)>, Failure> {
    let one = |holds: &'static str| {
        let text = match holds {
            "assembly" => assembly(ctx, d, made, name)?,
            id => part(ctx, made.get(id))?,
        };
        let back = read_back(ctx, text.as_bytes(), d, made, name, holds)?;
        Ok((holds, text, back))
    };
    HOLDS.into_iter().map(one).collect()
}

/// Makes the package of `saved` as of `now`. Any doubt on the way stops it: there is no partial
/// package.
pub fn package(ctx: &Ctx, saved: &Saved, now: &str) -> Result<Package, PackageError> {
    if content_hash(&saved.spec) != saved.content_hash {
        return Err(PackageError::Altered);
    }
    let d = &saved.spec;
    let e = examine(ctx, d).map_err(PackageError::Kernel)?;
    let (Some((made, facts)), true) = (&e.made, e.passes()) else {
        return Err(PackageError::Blocked(e.blocking().cloned().collect()));
    };
    let stem = stem(&saved.project, &saved.revision);
    let mut files: Vec<Packed> = Vec::new();
    let mut worst = 0.0f64;
    for (holds, text, back) in files_read_back(ctx, d, made, &stem).map_err(PackageError::Kernel)? {
        worst = worst.max(back.largest_deviation_mm);
        let path = step_name(&stem, holds);
        files.push((path, Some(holds.into()), text.into_bytes()));
    }
    files.push(("project.json".into(), None, pretty(saved)));
    let about = json!({ "axes": axes(), "elements": elements(d, &e) });
    files.push(("elements.json".into(), None, pretty(&about)));
    files.push((
        "review.json".into(),
        None,
        pretty(&report(facts, &e.findings)),
    ));
    let manifest = Manifest {
        format: FORMAT.into(),
        schema_version: 1,
        project: saved.project.clone(),
        revision: saved.revision.clone(),
        revision_name: saved.name.clone(),
        content_hash: saved.content_hash.clone(),
        unit: "mm".into(),
        exported_at: now.into(),
        kernel_version: springrep::VERSION.into(),
        kernel_source: springrep::SOURCE.into(),
        statement: STATEMENT.into(),
        cautions: cautions(&e),
        not_checked: NOT_CHECKED.map(String::from).to_vec(),
        largest_deviation_mm: worst,
        length_tolerance_mm: LENGTH_TOLERANCE,
        volume_tolerance_relative: VOLUME_TOLERANCE,
        files: listed(&files),
    };
    let bytes = zipped(&files, &manifest).map_err(PackageError::Archive)?;
    verify(&bytes, ctx).map_err(PackageError::Archive)?;
    Ok(Package {
        bytes,
        file_name: format!("{stem}.zip"),
        manifest,
    })
}

/// What a package that reads back whole holds.
#[derive(Clone, Debug)]
pub struct Opened {
    pub manifest: Manifest,
    pub saved: Saved,
    pub read_back: Vec<(String, ReadBack)>,
}

/// Whether `bytes` say they are a package of this kind.
pub fn is_package(bytes: &[u8]) -> bool {
    format(bytes).is_some_and(|f| f == FORMAT)
}

/// Opens a package as its receiver would: every file against the manifest, the figures against
/// their code, the review made again, and every STEP file against the figures.
pub fn verify(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Vec<String>> {
    let one = |m: String| vec![m];
    let files = Unpacked::new(bytes)?;
    let manifest: Manifest = files.json(MANIFEST)?;
    if manifest.format != FORMAT || manifest.schema_version != 1 {
        return Err(one("Không phải gói LightDock đọc được ở đây.".into()));
    }
    let wrong = files.amiss(&manifest.files, &HOLDS, &DATA);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let saved: Saved = files.json("project.json")?;
    // No checksum covers the manifest itself, so what it says of the dock is worked out again.
    if content_hash(&saved.spec) != saved.content_hash
        || manifest.content_hash != saved.content_hash
        || manifest.project != saved.project
        || manifest.revision != saved.revision
        || manifest.revision_name != saved.name
    {
        return Err(one(
            "Tên hoặc mã nội dung trong manifest.json và project.json không khớp nhau.".into(),
        ));
    }
    let stem = stem(&saved.project, &saved.revision);
    let wrong = Unpacked::misnamed(&manifest.files, &HOLDS, &stem);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let d = &saved.spec;
    let e = examine(ctx, d).map_err(|e| one(format!("{e}.")))?;
    let Some((made, facts)) = e.made.as_ref().filter(|_| e.passes()) else {
        return Err(one(
            "Số liệu trong project.json không đạt khi soát lại.".into()
        ));
    };
    let mut wrong = Vec::new();
    let about = json!({ "axes": axes(), "elements": elements(d, &e) });
    if !files.says("elements.json", &about) {
        wrong.push("elements.json khác kết quả dựng lại.".into());
    }
    if !files.says("review.json", &report(facts, &e.findings)) {
        wrong.push("review.json khác kết quả soát lại.".into());
    }
    let mut back = Vec::new();
    for holds in HOLDS {
        let path = step_name(&stem, holds);
        let text = files.get(&path).unwrap_or_default();
        match read_back(ctx, text, d, made, &stem, holds) {
            Ok(b) => back.push((holds.to_string(), b)),
            Err(e) => wrong.push(format!("{path}: {e}.")),
        }
    }
    let worst = back
        .iter()
        .fold(0.0, |w: f64, r| w.max(r.1.largest_deviation_mm));
    let said = json!([
        manifest.unit,
        manifest.statement,
        manifest.cautions,
        manifest.not_checked,
        manifest.largest_deviation_mm,
    ]);
    let found = json!(["mm", STATEMENT, cautions(&e), NOT_CHECKED, worst]);
    let bounds = (
        manifest.length_tolerance_mm,
        manifest.volume_tolerance_relative,
    );
    if !alike(&said, &found) || bounds != (LENGTH_TOLERANCE, VOLUME_TOLERANCE) {
        wrong.push("manifest.json khác kết quả soát lại.".into());
    }
    if wrong.is_empty() {
        Ok(Opened {
            manifest,
            saved,
            read_back: back,
        })
    } else {
        Err(wrong)
    }
}
