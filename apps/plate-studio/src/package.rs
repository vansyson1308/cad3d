//! The package for the shop: a ZIP made in one go from one saved revision, reviewed and built
//! again for it, and opened and checked again before anyone gets it.

use std::io::{Cursor, Read, Write};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use springrep::ctx::Ctx;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::approval::Evidence;
use crate::dxf;
use crate::evaluate::{Evaluation, Finding, Severity, Tightest, evaluate};
use crate::kernel::{
    Deviation, Failure, Kernel, LENGTH_TOLERANCE, VOLUME_TOLERANCE, build, verify_step,
};
use crate::model::{Hole, UNIT, holes, sha256_hex};
use crate::num;
use crate::project::{ExportRecord, Project, Revision};
use crate::sheet::{self, About, NOT_CHECKED};

/// What a manifest says it is.
pub const FORMAT: &str = "plate-studio/package";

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

fn largest(d: &Deviation) -> f64 {
    d.axis.max(d.diameter).max(d.bbox)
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
    let stem = format!("{}_{}", file_stem(&snapshot.name), r.id);
    let built = build(kernel, ctx, &r.spec, &stem).map_err(PackageError::Kernel)?;
    let (Some(hole), Some(edge)) = (e.tightest_hole.clone(), e.tightest_edge.clone()) else {
        return Err(PackageError::Blocked(Vec::new()));
    };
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
    let back = &built.step_read_back;
    let manifest = Manifest {
        format: FORMAT.into(),
        schema_version: 1,
        app_version: env!("CARGO_PKG_VERSION").into(),
        project: snapshot.name.clone(),
        revision: ManifestRevision::of(r),
        unit: UNIT.into(),
        exported_at: now.into(),
        kernel: kernel_facts(),
        review: ManifestReview {
            result: "rulesMet".into(),
            statement: "Hình học danh nghĩa đạt các ngưỡng người dùng nhập. Đây không phải bản duyệt để sản xuất.".into(),
            min_hole_gap: hole,
            min_edge_gap: edge,
            rule_source: r.spec.rules.source.clone(),
            sample_rules: r.spec.rules.sample,
            cautions: e
                .findings
                .iter()
                .filter(|f| f.severity == Severity::Caution)
                .map(|f| format!("{}. {}", f.title, f.message))
                .collect(),
            not_checked: NOT_CHECKED.map(String::from).to_vec(),
        },
        step: ManifestStep {
            schema: "AP214".into(),
            solids: back.measured.solids,
            through_holes: back.measured.through_holes,
            volume_mm3: back.measured.volume,
            expected_volume_mm3: e.expected_volume.unwrap_or_default(),
            bbox_min: back.measured.bbox_min,
            bbox_max: back.measured.bbox_max,
            largest_deviation_mm: largest(&back.deviation),
            length_tolerance_mm: LENGTH_TOLERANCE,
            volume_tolerance_relative: VOLUME_TOLERANCE,
        },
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
    let whole = [("manifest.json".to_string(), text)];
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
}

/// The most a file of a package may unpack to.
const MAX_FILE: u64 = 64 * 1024 * 1024;

/// Opens a package as its receiver would and checks every file against the manifest, the project
/// against its codes, and the STEP solid, the table of holes and the DXF drawing against the
/// project.
pub fn verify(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Vec<String>> {
    let one = |m: String| vec![m];
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(|e| one(format!("ZIP hỏng: {e}.")))?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for k in 0..z.len() {
        let mut f = z.by_index(k).map_err(|e| one(format!("ZIP hỏng: {e}.")))?;
        let mut data = Vec::new();
        let name = f
            .name()
            .map_err(|e| one(format!("ZIP hỏng: {e}.")))?
            .into_owned();
        f.by_ref()
            .take(MAX_FILE + 1)
            .read_to_end(&mut data)
            .map_err(|e| one(format!("Không giải nén được {name}: {e}.")))?;
        if data.len() as u64 > MAX_FILE {
            return Err(one(format!("{name} quá lớn.")));
        }
        files.push((name, data));
    }
    let get = |name: &str| files.iter().find(|f| f.0 == name).map(|f| f.1.as_slice());
    let manifest: Manifest = get("manifest.json")
        .ok_or_else(|| one("Thiếu manifest.json.".into()))
        .and_then(|b| {
            serde_json::from_slice(b).map_err(|e| one(format!("manifest.json hỏng: {e}.")))
        })?;
    let mut wrong = Vec::new();
    for f in &manifest.files {
        match get(&f.path) {
            None => wrong.push(format!("Thiếu {}.", f.path)),
            Some(b) if sha256_hex(b) != f.sha256 => {
                wrong.push(format!("{} không khớp checksum.", f.path));
            }
            Some(_) => {}
        }
    }
    for (name, _) in &files {
        if name != "manifest.json" && !manifest.files.iter().any(|f| f.path == *name) {
            wrong.push(format!("{name} không có trong manifest."));
        }
    }
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let project = get("project.json")
        .ok_or_else(|| one("Thiếu project.json.".into()))
        .and_then(|b| Project::from_json(b).map_err(|e| one(e.to_string())))?;
    let Some(r) = project.revision(&manifest.revision.id) else {
        return Err(one("project.json không có mốc ghi trong manifest.".into()));
    };
    // No checksum covers the manifest itself, so what it says of the plate is worked out again.
    if manifest.revision != ManifestRevision::of(r) || manifest.project != project.name {
        wrong.push("Tên hoặc mã phiên bản trong manifest khác project.json.".into());
    }
    let e = review_revision(&project, r);
    let said = &manifest.review;
    if !e.passes()
        || e.tightest_hole.as_ref() != Some(&said.min_hole_gap)
        || e.tightest_edge.as_ref() != Some(&said.min_edge_gap)
        || (&r.spec.rules.source, r.spec.rules.sample) != (&said.rule_source, said.sample_rules)
    {
        wrong.push("Kết quả soát trong manifest khác kết quả soát lại.".into());
    }
    if manifest
        .approval
        .as_ref()
        .is_some_and(|a| !a.fits(&r.id, &r.spec))
    {
        wrong.push("Bằng chứng duyệt trong manifest không khớp mốc này.".into());
    }
    let want = holes(&r.spec);
    if get("holes.csv") != Some(holes_csv(&want).as_bytes()) {
        wrong.push("holes.csv khác tọa độ trong project.json.".into());
    }
    let step = manifest
        .files
        .iter()
        .find(|f| f.path.ends_with(".step"))
        .and_then(|f| get(&f.path));
    match step.map(std::str::from_utf8) {
        Some(Ok(text)) => match verify_step(ctx, text, &r.spec) {
            Err(e) => wrong.push(format!("{e}.")),
            Ok(v)
                if (v.measured.volume - manifest.step.volume_mm3).abs()
                    > VOLUME_TOLERANCE * v.measured.volume =>
            {
                wrong.push("Thể tích trong manifest khác thể tích của tệp STEP.".into());
            }
            Ok(_) => {}
        },
        _ => wrong.push("Thiếu tệp STEP đọc được.".into()),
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
            match get(&f.path).map(std::str::from_utf8) {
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
        Ok(Opened { manifest, project })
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
