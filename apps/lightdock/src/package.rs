//! What is handed over of a saved dock: a ZIP with a STEP file of each part that is made, one of
//! the whole, the figures, and what each element is and where it goes. It is made in one go from
//! one revision, examined and built again for it, and opened and checked again before anyone gets
//! it. Traces and what the LED does are no part of it.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::build::{BASE, Failure, LED, LENGTH_TOLERANCE, LID, Role, SENSOR, VOLUME_TOLERANCE};
use crate::review::{Examined, Facts, Finding, NOT_CHECKED, examine, named};
use crate::spec::{DockSpec, content_hash, sha256_hex};
use crate::step::{ReadBack, assembly, part, verify_assembly, verify_part};
use crate::trace::{INPUT, SIGNAL};

pub const FORMAT: &str = "lightdock/package";
/// The most a file of a package may unpack to.
const MAX_FILE: u64 = 64 * 1024 * 1024;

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
pub struct FileEntry {
    pub path: String,
    /// The element a STEP file holds, or `assembly`.
    pub holds: Option<String>,
    pub bytes: u64,
    pub sha256: String,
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

fn pretty(v: &impl Serialize) -> Vec<u8> {
    let mut out = serde_json::to_vec_pretty(v).expect("it is JSON");
    out.push(b'\n');
    out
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

/// Whether `said` in a package is what is `found` here. The machine that made it may work out the
/// last digits of a measure otherwise, so numbers are held to the tolerances the manifest states;
/// all else is the same or it is not.
fn alike(said: &Value, found: &Value) -> bool {
    match (said, found) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64(), b.as_f64());
            a.zip(b).is_some_and(|(a, b)| close(a, b))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            let same = |(k, v): (&String, &Value)| {
                let gap = a.get("gapMm").and_then(Value::as_f64);
                match (k.as_str(), gap) {
                    // Two sides that run along each other are nearest in many places, and which
                    // one is told is chance. Its ends are as far apart as the gap all the same.
                    ("span", Some(gap)) => b.contains_key(k) && spans(v, gap),
                    _ => b.get(k).is_some_and(|w| alike(v, w)),
                }
            };
            a.len() == b.len() && a.iter().all(same)
        }
        _ => said == found,
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= LENGTH_TOLERANCE.max(VOLUME_TOLERANCE * b.abs())
}

/// Whether the two ends in `v` are `gap` apart.
fn spans(v: &Value, gap: f64) -> bool {
    let ends = <[[f64; 3]; 2]>::deserialize(v);
    ends.is_ok_and(|[a, b]| {
        let far: f64 = a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum();
        close(far.sqrt(), gap)
    })
}

/// Makes the package of `saved` as of `now`, its files called after `stem`. Any doubt on the way
/// stops it: there is no partial package.
pub fn package(ctx: &Ctx, saved: &Saved, stem: &str, now: &str) -> Result<Package, PackageError> {
    if content_hash(&saved.spec) != saved.content_hash {
        return Err(PackageError::Altered);
    }
    let d = &saved.spec;
    let e = examine(ctx, d).map_err(PackageError::Kernel)?;
    let (Some((made, facts)), true) = (&e.made, e.passes()) else {
        return Err(PackageError::Blocked(e.blocking().cloned().collect()));
    };
    let mut files: Vec<(String, Option<String>, Vec<u8>)> = Vec::new();
    let mut worst = 0.0f64;
    for id in [BASE, LID] {
        let text = part(ctx, made.get(id)).map_err(PackageError::Kernel)?;
        let back = verify_part(ctx, text.as_bytes(), d, id).map_err(PackageError::Kernel)?;
        worst = worst.max(back.largest_deviation_mm);
        files.push((
            format!("{stem}_{id}.step"),
            Some(id.into()),
            text.into_bytes(),
        ));
    }
    let text = assembly(ctx, d, made, stem).map_err(PackageError::Kernel)?;
    let back = verify_assembly(ctx, text.as_bytes(), made).map_err(PackageError::Kernel)?;
    worst = worst.max(back.largest_deviation_mm);
    let whole = format!("{stem}_assembly.step");
    files.push((whole, Some("assembly".into()), text.into_bytes()));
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
        statement: "Hình học danh nghĩa không có chỗ giao nhau và đạt các khoảng cách đã nhập. Đây không phải kết luận in được, lắp vừa hay đủ bền.".into(),
        cautions: e
            .findings
            .iter()
            .map(|f| format!("{}. {}", f.title, f.message))
            .collect(),
        not_checked: NOT_CHECKED.map(String::from).to_vec(),
        largest_deviation_mm: worst,
        length_tolerance_mm: LENGTH_TOLERANCE,
        volume_tolerance_relative: VOLUME_TOLERANCE,
        files: files
            .iter()
            .map(|(path, holds, bytes)| FileEntry {
                path: path.clone(),
                holds: holds.clone(),
                bytes: bytes.len() as u64,
                sha256: sha256_hex(bytes),
            })
            .collect(),
    };
    let bytes = archive(&files, &manifest)
        .map_err(|e| PackageError::Archive(vec![format!("Không ghi được ZIP: {e}.")]))?;
    verify(&bytes, ctx).map_err(PackageError::Archive)?;
    Ok(Package {
        bytes,
        file_name: format!("{stem}.zip"),
        manifest,
    })
}

fn archive(
    files: &[(String, Option<String>, Vec<u8>)],
    manifest: &Manifest,
) -> zip::result::ZipResult<Vec<u8>> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let whole = ("manifest.json".to_string(), None, pretty(manifest));
    for (name, _, bytes) in files.iter().chain([&whole]) {
        z.start_file(name.as_str(), options)?;
        z.write_all(bytes)?;
    }
    Ok(z.finish()?.into_inner())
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
    let read = || -> Option<Value> {
        let mut z = ZipArchive::new(Cursor::new(bytes)).ok()?;
        let f = z.by_name("manifest.json").ok()?;
        serde_json::from_reader(f.take(MAX_FILE)).ok()
    };
    read().is_some_and(|m| m["format"] == FORMAT)
}

/// Opens a package as its receiver would: every file against the manifest, the figures against
/// their code, the review made again, and every STEP file against the figures.
pub fn verify(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Vec<String>> {
    let one = |m: String| vec![m];
    let broken = |e: zip::result::ZipError| one(format!("ZIP hỏng: {e}."));
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for k in 0..z.len() {
        let mut f = z.by_index(k).map_err(broken)?;
        let name = f.name().map_err(broken)?.into_owned();
        let mut data = Vec::new();
        let read = f.by_ref().take(MAX_FILE + 1).read_to_end(&mut data);
        read.map_err(|e| one(format!("Không giải nén được {name}: {e}.")))?;
        if data.len() as u64 > MAX_FILE {
            return Err(one(format!("{name} quá lớn.")));
        }
        files.push((name, data));
    }
    let get = |name: &str| files.iter().find(|f| f.0 == name).map(|f| f.1.as_slice());
    let need = |name: &str| get(name).ok_or_else(|| one(format!("Thiếu {name}.")));
    let manifest: Manifest = serde_json::from_slice(need("manifest.json")?)
        .map_err(|e| one(format!("manifest.json hỏng: {e}.")))?;
    if manifest.format != FORMAT || manifest.schema_version != 1 {
        return Err(one("Không phải gói LightDock đọc được ở đây.".into()));
    }
    let mut wrong = Vec::new();
    for f in &manifest.files {
        match get(&f.path) {
            None => wrong.push(format!("Thiếu {}.", f.path)),
            Some(b) if sha256_hex(b) != f.sha256 || b.len() as u64 != f.bytes => {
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
    let saved: Saved = serde_json::from_slice(need("project.json")?)
        .map_err(|e| one(format!("project.json hỏng: {e}.")))?;
    // No checksum covers the manifest itself, so what it says of the dock is worked out again.
    if content_hash(&saved.spec) != saved.content_hash
        || manifest.content_hash != saved.content_hash
        || manifest.project != saved.project
        || manifest.revision != saved.revision
        || manifest.revision_name != saved.name
    {
        return Err(one("Tên hoặc mã nội dung trong gói không khớp nhau.".into()));
    }
    let d = &saved.spec;
    let e = examine(ctx, d).map_err(|e| one(format!("{e}.")))?;
    let Some((made, facts)) = e.made.as_ref().filter(|_| e.passes()) else {
        return Err(one("Số liệu trong gói không đạt khi soát lại.".into()));
    };
    let says = |name: &str, found: &Value| {
        let said = get(name).and_then(|b| serde_json::from_slice(b).ok());
        said.is_some_and(|said| alike(&said, found))
    };
    let about = json!({ "axes": axes(), "elements": elements(d, &e) });
    if !says("elements.json", &about) {
        wrong.push("elements.json khác kết quả dựng lại.".into());
    }
    if !says("review.json", &report(facts, &e.findings)) {
        wrong.push("review.json khác kết quả soát lại.".into());
    }
    let mut read_back = Vec::new();
    for holds in [BASE, LID, "assembly"] {
        let entry = manifest
            .files
            .iter()
            .find(|f| f.holds.as_deref() == Some(holds));
        let Some(text) = entry.and_then(|f| get(&f.path)) else {
            wrong.push(format!("Thiếu tệp STEP của {holds}."));
            continue;
        };
        let back = match holds {
            "assembly" => verify_assembly(ctx, text, made),
            id => verify_part(ctx, text, d, id),
        };
        match back {
            Ok(b) => read_back.push((holds.to_string(), b)),
            Err(e) => wrong.push(format!("{e}.")),
        }
    }
    if wrong.is_empty() {
        Ok(Opened {
            manifest,
            saved,
            read_back,
        })
    } else {
        Err(wrong)
    }
}
