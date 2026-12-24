//! The package for the shop: a ZIP made in one go from one saved revision, reviewed and built
//! again for it, and opened and checked again before anyone gets it.

use std::io::{Cursor, Read, Write};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::approval::Evidence;
use crate::dxf;
use crate::evaluate::{Evaluation, Finding, Severity, Tightest, evaluate};
use crate::kernel::{
    Failure, Kernel, LENGTH_TOLERANCE, Springrep, VOLUME_TOLERANCE, Verified, build, verify_step,
};
use crate::model::{Hole, UNIT, holes, sha256_hex};
use crate::num;
use crate::project::{ExportRecord, Project, Revision, one_line};
use crate::sheet::{self, About, NOT_CHECKED};
use crate::texts;

/// What a manifest says it is.
pub const FORMAT: &str = "plate-studio/package";
/// The version of the manifest this build writes and reads.
const MANIFEST_VERSION: u32 = 1;
const MANIFEST: &str = "manifest.json";
/// All that a package says of the plate as a whole.
const STATEMENT: &str =
    "Hình học danh nghĩa đạt các ngưỡng người dùng nhập. Đây không phải bản duyệt để sản xuất.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestRevision {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub parent: Option<String>,
    pub baseline: Option<String>,
    pub content_hash: String,
    pub revision_hash: String,
}

impl ManifestRevision {
    fn of(r: &Revision) -> ManifestRevision {
        ManifestRevision {
            id: r.id.clone(),
            name: r.name.clone(),
            created_at: r.created_at.clone(),
            parent: r.parent.clone(),
            baseline: r.baseline.clone(),
            content_hash: r.content_hash.clone(),
            revision_hash: r.revision_hash.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestKernel {
    pub name: String,
    pub version: String,
    /// The digest of the kernel's sources: one digest, one geometry.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestStep {
    pub schema: String,
    pub solids: usize,
    pub through_holes: u64,
    pub volume_mm3: f64,
    pub expected_volume_mm3: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    /// The furthest any axis, diameter or side read back from the file lies from the project.
    pub largest_deviation_mm: f64,
    pub length_tolerance_mm: f64,
    pub volume_tolerance_relative: f64,
}

impl ManifestStep {
    /// What was measured on the STEP file `v` was read from.
    fn of(v: &Verified, e: &Evaluation) -> ManifestStep {
        let (m, off) = (&v.measured, &v.deviation);
        ManifestStep {
            schema: "AP214".into(),
            solids: m.solids,
            through_holes: m.through_holes,
            volume_mm3: m.volume,
            expected_volume_mm3: e.expected_volume.unwrap_or_default(),
            bbox_min: m.bbox_min,
            bbox_max: m.bbox_max,
            largest_deviation_mm: off.axis.max(off.diameter).max(off.bbox),
            length_tolerance_mm: LENGTH_TOLERANCE,
            volume_tolerance_relative: VOLUME_TOLERANCE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifestLayers {
    pub outline: String,
    pub holes: String,
}

/// What the DXF drawing is. Its version is the format's own; the package's stays as it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifestDrawing {
    pub format: String,
    pub version: String,
    pub unit: String,
    /// Millimetres of the plate to one of the drawing.
    pub scale: u32,
    pub layers: ManifestLayers,
    pub circles: usize,
}

impl ManifestDrawing {
    fn of(holes: &[Hole]) -> ManifestDrawing {
        ManifestDrawing {
            format: "DXF".into(),
            version: dxf::VERSION.into(),
            unit: UNIT.into(),
            scale: 1,
            layers: ManifestLayers {
                outline: dxf::OUTLINE.into(),
                holes: dxf::HOLES.into(),
            },
            circles: holes.len(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestReview {
    /// Always `rulesMet`: a plate that breaks a rule gets no package. It is not an approval.
    pub result: String,
    pub statement: String,
    pub min_hole_gap: Tightest,
    pub min_edge_gap: Tightest,
    pub rule_source: String,
    pub sample_rules: bool,
    pub cautions: Vec<String>,
    pub not_checked: Vec<String>,
}

impl ManifestReview {
    /// What the review `e` of `r` says of a plate that breaks no rule, and nothing of one that does.
    fn of(r: &Revision, e: &Evaluation) -> Option<ManifestReview> {
        let cautions = e
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Caution);
        Some(ManifestReview {
            result: e.passes().then_some("rulesMet")?.into(),
            statement: STATEMENT.into(),
            min_hole_gap: e.tightest_hole.clone()?,
            min_edge_gap: e.tightest_edge.clone()?,
            rule_source: r.spec.rules.source.clone(),
            sample_rules: r.spec.rules.sample,
            cautions: cautions
                .map(|f| format!("{}. {}", f.title, f.message))
                .collect(),
            not_checked: NOT_CHECKED.map(String::from).to_vec(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: String,
    pub schema_version: u32,
    pub app_version: String,
    pub project: String,
    pub revision: ManifestRevision,
    pub unit: String,
    pub exported_at: String,
    pub kernel: ManifestKernel,
    pub review: ManifestReview,
    pub step: ManifestStep,
    /// Packages made before there was a drawing have none, and stay as good as they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<ManifestDrawing>,
    /// Who said yes to the figures, and against what. Packages made before that was asked have
    /// none, and are not taken as approved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<Evidence>,
    /// Every other file of the package.
    pub files: Vec<FileEntry>,
}

pub struct Package {
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub record: ExportRecord,
    pub manifest: Manifest,
    pub milliseconds: f64,
}

#[derive(Clone, Debug)]
pub enum PackageError {
    NoRevision(String),
    /// The revision's figures and its codes disagree.
    Altered(Vec<String>),
    /// The plate breaks its shape or a rule.
    Blocked(Vec<Finding>),
    Kernel(Failure),
    /// The finished archive did not read back as what went in.
    Archive(Vec<String>),
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageError::NoRevision(id) => write!(f, "Không có mốc {id} trong dự án."),
            PackageError::Altered(why) => write!(f, "Mốc không còn nguyên vẹn. {}", why.join(" ")),
            PackageError::Blocked(findings) => write!(
                f,
                "Mốc này còn {} chỗ chưa đạt nên không xuất được bộ gửi xưởng.",
                findings.len()
            ),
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

/// A letter without its Vietnamese marks.
fn plain_letter(c: char) -> Option<char> {
    const GROUPS: [(char, &str); 7] = [
        ('a', "àáảãạăằắẳẵặâầấẩẫậ"),
        ('e', "èéẻẽẹêềếểễệ"),
        ('i', "ìíỉĩị"),
        ('o', "òóỏõọôồốổỗộơờớởỡợ"),
        ('u', "ùúủũụưừứửữự"),
        ('y', "ỳýỷỹỵ"),
        ('d', "đ"),
    ];
    if c.is_ascii_alphanumeric() {
        return Some(c);
    }
    let low = c.to_lowercase().next()?;
    let (to, _) = GROUPS.iter().find(|(_, g)| g.contains(low))?;
    Some(if c.is_uppercase() {
        to.to_ascii_uppercase()
    } else {
        *to
    })
}

/// `name` as a part of a file name any system takes: letters, digits and single dashes.
pub fn file_stem(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match plain_letter(c) {
            Some(c) => out.push(c),
            // Marks written as characters of their own.
            None if ('\u{300}'..='\u{36f}').contains(&c) => {}
            None if !out.is_empty() && !out.ends_with('-') => out.push('-'),
            None => {}
        }
        if out.len() >= 48 {
            break;
        }
    }
    let out = out.trim_matches('-');
    if out.is_empty() {
        "du-an".into()
    } else {
        out.into()
    }
}

/// A text cell: quoted, and with nothing a spreadsheet would take for a formula at its start.
fn cell(text: &str) -> String {
    let guard = text.starts_with(['=', '+', '-', '@', '\t', '\r', '\n']);
    let text = text.replace('"', "\"\"").replace(['\r', '\n'], " ");
    format!("\"{}{text}\"", if guard { "'" } else { "" })
}

/// The holes as a table other programs read: decimal points, millimetres.
pub fn holes_csv(holes: &[Hole]) -> String {
    let mut s = String::from("id,cluster,x,y,diameter,type,unit\r\n");
    for h in holes {
        s += &format!(
            "{},{},{},{},{},through,{UNIT}\r\n",
            cell(&h.id),
            cell(h.cluster.name()),
            num::point(h.x),
            num::point(h.y),
            num::point(h.d)
        );
    }
    s
}

fn kernel_facts() -> ManifestKernel {
    ManifestKernel {
        name: springrep::step::WRITER.into(),
        version: springrep::VERSION.into(),
        source: springrep::SOURCE.into(),
    }
}

/// The review of a revision against the one it was compared with when it was saved.
pub fn review_revision(project: &Project, r: &Revision) -> Evaluation {
    let base = project.as_baseline(r.baseline.as_deref());
    evaluate(&r.spec, &r.locks, base.as_ref())
}

/// The revision's printable sheet.
fn sheet_of(project: &Project, r: &Revision, e: &Evaluation) -> String {
    sheet::draw(&About {
        project: &project.name,
        state: &format!("{} • {}", r.id, r.name),
        at: &format!(
            "Lưu {} UTC",
            r.created_at.replace('T', " ").trim_end_matches('Z')
        ),
        note: &r.note,
        spec: &r.spec,
        evaluation: e,
        fault: false,
    })
}

/// The sheets a package of this revision can hold: the one drawn now and, where the rules became
/// or ceased to be the sample ones, the one of the first builds, which did not list that change.
fn sheets_of(project: &Project, r: &Revision, e: &Evaluation) -> Vec<String> {
    let mut all = vec![sheet_of(project, r, e)];
    let mut before = e.clone();
    if let Some(d) = &mut before.diff
        && let Some(k) = d.params.iter().position(|p| p.path == "rules.sample")
    {
        d.params.remove(k);
        all.push(sheet_of(project, r, &before));
    }
    all
}

/// What the files of revision `r` are called, before what tells one from another.
fn stem(project: &Project, r: &Revision) -> String {
    format!("{}_{}", file_stem(&project.name), r.id)
}

/// Makes the package of revision `id`, reviewing it, building it and reading its STEP back anew.
/// Any doubt on the way stops it: there is no partial package. It says nothing of an approval: what
/// goes out of a data folder is made by [`approved`].
pub fn package(
    kernel: &dyn Kernel,
    ctx: &Ctx,
    project: &Project,
    id: &str,
    now: &str,
) -> Result<Package, PackageError> {
    made(kernel, ctx, project, id, now, None)
}

/// [`package`], with the approval of the revision in it.
pub fn approved(
    kernel: &dyn Kernel,
    ctx: &Ctx,
    project: &Project,
    id: &str,
    now: &str,
    approval: Evidence,
) -> Result<Package, PackageError> {
    made(kernel, ctx, project, id, now, Some(approval))
}

fn made(
    kernel: &dyn Kernel,
    ctx: &Ctx,
    project: &Project,
    id: &str,
    now: &str,
    approval: Option<Evidence>,
) -> Result<Package, PackageError> {
    let started = Instant::now();
    let snapshot = project
        .snapshot(id)
        .ok_or_else(|| PackageError::NoRevision(id.into()))?;
    let problems = snapshot.problems();
    if !problems.is_empty() {
        return Err(PackageError::Altered(problems));
    }
    let r = snapshot
        .revision(id)
        .ok_or_else(|| PackageError::NoRevision(id.into()))?;
    let e = review_revision(&snapshot, r);
    if !e.passes() {
        return Err(PackageError::Blocked(e.blocking().cloned().collect()));
    }
    let stem = stem(&snapshot, r);
    let built = build(kernel, ctx, &r.spec, &stem).map_err(PackageError::Kernel)?;
    let review = ManifestReview::of(r, &e).ok_or_else(|| PackageError::Blocked(Vec::new()))?;
    let files: Vec<(String, Vec<u8>)> = vec![
        (format!("{stem}.step"), built.step.into_bytes()),
        ("project.json".into(), snapshot.to_json().into_bytes()),
        ("holes.csv".into(), holes_csv(&e.holes).into_bytes()),
        ("review.svg".into(), sheet_of(&snapshot, r, &e).into_bytes()),
        (
            format!("{stem}.dxf"),
            dxf::write(&r.spec.plate, &e.holes).into_bytes(),
        ),
    ];
    let manifest = Manifest {
        format: FORMAT.into(),
        schema_version: MANIFEST_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        project: snapshot.name.clone(),
        revision: ManifestRevision::of(r),
        unit: UNIT.into(),
        exported_at: now.into(),
        kernel: kernel_facts(),
        review,
        step: ManifestStep::of(&built.step_read_back, &e),
        drawing: Some(ManifestDrawing::of(&e.holes)),
        approval,
        files: files
            .iter()
            .map(|(path, bytes)| FileEntry {
                path: path.clone(),
                bytes: bytes.len() as u64,
                sha256: sha256_hex(bytes),
            })
            .collect(),
    };
    let bytes = archive(&files, &manifest)
        .map_err(|e| PackageError::Archive(vec![format!("Không ghi được ZIP: {e}.")]))?;
    let checked = verify(&bytes, ctx);
    match checked {
        Ok(_) => {}
        Err(why) => return Err(PackageError::Archive(why)),
    }
    let record = ExportRecord {
        revision: r.id.clone(),
        exported_at: now.into(),
        file_name: format!("{stem}.zip"),
        package_sha256: sha256_hex(&bytes),
        step_sha256: manifest.files[0].sha256.clone(),
        kernel_version: manifest.kernel.version.clone(),
        kernel_source: manifest.kernel.source.clone(),
    };
    Ok(Package {
        bytes,
        file_name: record.file_name.clone(),
        record,
        manifest,
        milliseconds: started.elapsed().as_secs_f64() * 1e3,
    })
}

fn archive(files: &[(String, Vec<u8>)], manifest: &Manifest) -> zip::result::ZipResult<Vec<u8>> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut text = serde_json::to_vec_pretty(manifest).expect("a manifest is JSON");
    text.push(b'\n');
    let whole = [(MANIFEST.to_string(), text)];
    for (name, bytes) in files.iter().chain(&whole) {
        z.start_file(name.as_str(), options)?;
        z.write_all(bytes)?;
    }
    Ok(z.finish()?.into_inner())
}

/// What a package that reads back whole holds.
pub struct Opened {
    pub manifest: Manifest,
    pub project: Project,
    /// The fields of the manifest this build does not know, so that nobody looked at them.
    pub unread: Vec<String>,
    /// The STEP file is not to the letter what this build writes for the same figures. Its solid is
    /// right, or the package would not have passed. Another kernel may write one otherwise, and so
    /// may a person: nobody looked at the flat copy of each edge that a file has beside the solid.
    pub other_step: bool,
}

/// The most a file of a package may unpack to.
const MAX_FILE: u64 = 64 * 1024 * 1024;

type Files = Vec<(String, Vec<u8>)>;

fn get<'a>(files: &'a Files, name: &str) -> Option<&'a [u8]> {
    files.iter().find(|f| f.0 == name).map(|f| f.1.as_slice())
}

/// The files of a ZIP that every program unpacks alike: each once, by a plain name, and the same
/// whether the archive is read from its list or from its start.
fn unpacked(bytes: &[u8]) -> Result<Files, Vec<String>> {
    let one = |m: String| vec![m];
    let broken = |e: zip::result::ZipError| one(format!("ZIP hỏng: {e}."));
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    if z.has_duplicate_names() {
        return Err(one("Gói có hai mục trùng tên.".into()));
    }
    z.validate_header_consistency().map_err(broken)?;
    let mut files = Vec::new();
    for k in 0..z.len() {
        let mut f = z.by_index(k).map_err(broken)?;
        let name = f.name().map_err(broken)?.into_owned();
        if name.contains(['/', '\\', ':']) {
            return Err(one(format!("{name:?} không phải tên tệp trơn.")));
        }
        let mut data = Vec::new();
        f.by_ref()
            .take(MAX_FILE + 1)
            .read_to_end(&mut data)
            .map_err(|e| one(format!("Không giải nén được {name}: {e}.")))?;
        if data.len() as u64 > MAX_FILE {
            return Err(one(format!("{name} quá lớn.")));
        }
        files.push((name, data));
    }
    Ok(files)
}

/// What of the files is other than `entries`, the manifest's list of them, say.
fn amiss(files: &Files, entries: &[FileEntry]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (k, f) in entries.iter().enumerate() {
        match get(files, &f.path) {
            _ if entries[..k].iter().any(|g| g.path == f.path) => {
                wrong.push(format!("Manifest kê {} hai lần.", f.path));
            }
            None => wrong.push(format!("Thiếu {}.", f.path)),
            Some(b) if sha256_hex(b) != f.sha256 => {
                wrong.push(format!("{} không khớp checksum.", f.path));
            }
            Some(b) if b.len() as u64 != f.bytes => wrong.push(format!(
                "{} dài {} byte, manifest ghi {}.",
                f.path,
                b.len(),
                f.bytes
            )),
            Some(_) => {}
        }
    }
    for (name, _) in files {
        if name != MANIFEST && !entries.iter().any(|f| f.path == *name) {
            wrong.push(format!("{name} không có trong manifest."));
        }
    }
    wrong
}

/// Whether two values are the same, their numbers but for the last digits, which another system
/// may round its own way.
fn near(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b))
        }
        (Value::Number(a), Value::Number(b)) => {
            let both = a.as_f64().zip(b.as_f64());
            both.is_some_and(|(a, b)| (a - b).abs() <= VOLUME_TOLERANCE * b.abs().max(1.0))
        }
        (Value::Object(a), Value::Object(b)) => {
            let same = |(k, v): (&String, &Value)| b.get(k).is_some_and(|w| near(v, w));
            a.len() == b.len() && a.iter().all(same)
        }
        _ => a == b,
    }
}

/// Each field of `part` of the manifest that is other than what was `found` here. Only what was
/// measured may differ, and in its last digits: the solid, and the least gaps, which an earlier
/// build worked out another way.
fn differing(part: &str, said: &impl Serialize, found: &impl Serialize) -> Vec<String> {
    let (said, found) = (json!(said), json!(found));
    let same = |field: &str, v: &Value| {
        let measured = match part {
            "step." => !field.contains("Tolerance"),
            "review." => field.starts_with("min"),
            _ => false,
        };
        said[field] == *v || (measured && near(&said[field], v))
    };
    let short = |v: &Value| -> String { one_line(&v.to_string()).chars().take(80).collect() };
    let fields = found.as_object().into_iter().flatten();
    fields
        .filter(|(field, v)| !same(field, v))
        .map(|(field, v)| {
            let (is, due) = (short(&said[field.as_str()]), short(v));
            format!("Manifest ghi {part}{field} là {is}, soát lại là {due}.")
        })
        .collect()
}

/// The fields of `said` that `known` does not have: `known` is the same as this build reads it.
fn unread(said: &Value, known: &Value, part: &str) -> Vec<String> {
    let fields = said.as_object().into_iter().flatten();
    fields
        .flat_map(|(field, v)| match known.get(field) {
            Some(known) => unread(v, known, &format!("{part}{field}.")),
            None => vec![format!("{part}{field}")],
        })
        .collect()
}

/// Opens a package as its receiver would and holds all that is in it to one project: each file to
/// its checksum, the project to its codes, and then the STEP solid, the table of holes, the DXF
/// drawing, the sheet and what the manifest says of them to the figures of that project.
///
/// Whoever changes one file can work its checksum out again, and is found. Whoever makes the whole
/// package anew from other figures is not: that is a sound package of another plate, and only a
/// signature would tell who made it. A package has none. Nor can it be known here whether the
/// manifest is right about when, by which build and on which kernel the package was made.
pub fn verify(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Vec<String>> {
    let one = |m: String| vec![m];
    let files = unpacked(bytes)?;
    let text = get(&files, MANIFEST).ok_or_else(|| one(format!("Thiếu {MANIFEST}.")))?;
    let broken = |e: serde_json::Error| one(format!("{MANIFEST} hỏng: {e}."));
    let told: Value = serde_json::from_slice(text).map_err(broken)?;
    let kind = json!({ "format": FORMAT, "schemaVersion": MANIFEST_VERSION });
    let wrong = differing("", &told, &kind);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let manifest: Manifest = serde_json::from_slice(text).map_err(broken)?;
    let mut wrong = amiss(&files, &manifest.files);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let project = get(&files, "project.json")
        .ok_or_else(|| one("Thiếu project.json.".into()))
        .and_then(|b| Project::from_json(b).map_err(|e| one(e.to_string())))?;
    let id = &manifest.revision.id;
    let Some(r) = project.revision(id) else {
        return Err(one(format!(
            "Manifest ghi revision.id là {id:?}, project.json không có mốc này."
        )));
    };
    if project.snapshot(id).as_ref() != Some(&project) {
        wrong.push(format!(
            "project.json giữ nhiều hơn mốc {id}, hoặc có bản nháp khác mốc đó."
        ));
    }
    // No checksum covers the manifest itself, so what it says of the plate is worked out again.
    let whole = json!({ "project": project.name, "unit": UNIT });
    wrong.extend(differing("", &told, &whole));
    wrong.extend(differing(
        "revision.",
        &manifest.revision,
        &ManifestRevision::of(r),
    ));
    let e = review_revision(&project, r);
    match ManifestReview::of(r, &e) {
        Some(found) => wrong.extend(differing("review.", &manifest.review, &found)),
        None => wrong.push("Số liệu trong gói không đạt khi soát lại.".into()),
    }
    if manifest
        .approval
        .as_ref()
        .is_some_and(|a| !a.fits(&r.id, &r.spec))
    {
        wrong.push("Bằng chứng duyệt trong manifest không khớp mốc này.".into());
    }

    let stem = stem(&project, r);
    let [step, drawing] = ["step", "dxf"].map(|end| format!("{stem}.{end}"));
    let own = [&step, "project.json", "holes.csv", "review.svg", &drawing];
    for f in &manifest.files {
        if !own.contains(&f.path.as_str()) {
            wrong.push(format!("{} không thuộc gói {stem}.", f.path));
        }
    }
    let text = |name: &str| {
        let text = get(&files, name).map(std::str::from_utf8);
        match text {
            Some(Ok(text)) => return Some(text),
            Some(Err(_)) => wrong.push(format!("{name} không phải văn bản UTF-8.")),
            None => wrong.push(format!("Thiếu {name}.")),
        }
        None
    };
    let [step, table, sheet] = [&step, "holes.csv", "review.svg"].map(text);
    let want = holes(&r.spec);
    if let Some(text) = table {
        wrong.extend(texts::table("holes.csv", text, &holes_csv(&want)));
    }
    if let Some(text) = sheet {
        let drawn = sheets_of(&project, r, &e);
        let tried = drawn.iter().map(|s| texts::sheet("review.svg", text, s));
        wrong.extend(tried.min_by_key(Vec::len).unwrap_or_default());
    }
    match step.map(|text| verify_step(ctx, text, &r.spec)) {
        Some(Ok(v)) => {
            wrong.extend(differing(
                "step.",
                &manifest.step,
                &ManifestStep::of(&v, &e),
            ));
            if v.product.as_ref() != Some(&stem) {
                wrong.push(format!(
                    "Tệp STEP gọi chi tiết là {:?}, cần {stem}.",
                    v.product.unwrap_or_default()
                ));
            }
        }
        Some(Err(e)) => wrong.push(format!("{e}.")),
        None => {}
    }
    let drawn: Vec<&FileEntry> = manifest
        .files
        .iter()
        .filter(|f| f.path.to_ascii_lowercase().ends_with(".dxf"))
        .collect();
    match (&manifest.drawing, &drawn[..]) {
        (None, []) => {}
        (Some(said), [f]) => {
            if *said != ManifestDrawing::of(&want) {
                wrong.push("Manifest mô tả bản vẽ DXF không đúng.".into());
            }
            match get(&files, &f.path).map(std::str::from_utf8) {
                Some(Ok(text)) => {
                    if let Err(why) = dxf::verify(text, &r.spec.plate, &want) {
                        wrong.push(format!("Đọc lại DXF: {}.", why.join("; ")));
                    }
                }
                _ => wrong.push("Tệp DXF không đọc được.".into()),
            }
        }
        (Some(_), []) => wrong.push("Manifest ghi có bản vẽ DXF nhưng gói không có tệp.".into()),
        (None, [f]) => wrong.push(format!("Manifest không mô tả bản vẽ {}.", f.path)),
        (_, more) => wrong.push(format!("Gói có {} tệp DXF, cần nhiều nhất 1.", more.len())),
    }
    if wrong.is_empty() {
        let unread = unread(&told, &json!(manifest), "");
        let solid = Springrep.solid(ctx, &r.spec);
        let ours = solid.and_then(|b| Springrep.step(ctx, &b, &stem));
        let other_step = ours.ok().as_deref() != step;
        Ok(Opened {
            manifest,
            project,
            unread,
            other_step,
        })
    } else {
        Err(wrong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_hold_no_marks_no_paths_and_no_devices() {
        assert_eq!(file_stem("Đổi cụm gá • 01"), "Doi-cum-ga-01");
        assert_eq!(file_stem("../../etc/passwd"), "etc-passwd");
        assert_eq!(file_stem("C:\\Dự án\\Mới?*"), "C-Du-an-Moi");
        assert_eq!(file_stem("ga\u{301} ma\u{301}y"), "ga-may");
        assert_eq!(file_stem("•••"), "du-an");
        assert!(file_stem(&"ấ".repeat(500)).len() <= 48);
    }

    #[test]
    fn text_cells_start_no_formula() {
        assert_eq!(cell("=1+1"), "\"'=1+1\"");
        assert_eq!(cell("@SUM(A1)"), "\"'@SUM(A1)\"");
        assert_eq!(cell("a\"b\nc"), "\"a\"\"b c\"");
        assert_eq!(cell("A.NE"), "\"A.NE\"");
    }
}
