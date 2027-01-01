//! What is handed over of a saved digit, for reference only: a ZIP with a STEP file of the tray, one
//! of the bar, and one of all eight parts standing as chosen, the figures, and a manifest that says
//! of each part how it stands, whether it is on, and what was checked in which way. It is made in
//! one go from one revision, examined and built again for it, and opened and checked again before
//! anyone gets it.

use lightdock::archive::{
    FileEntry, MANIFEST, Packed, Unpacked, alike, format, listed, pretty, step_name, zipped,
};
use lightdock::build::{LENGTH_TOLERANCE, VOLUME_TOLERANCE};
use lightdock::review::{Finding, Severity};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::build::{Digit, Failure, TRAY, at, placing};
use crate::review::{Examined, Motion, NOT_CHECKED, PAIRS, examine, met, named};
use crate::spec::{DigitSpec, SEGMENTS, across, content_hash, mm};
use crate::stand::{Side, Stand};
use crate::step::{BAR, ReadBack, assembly, part, verify_assembly, verify_part};
use crate::trace::PINS;

pub const FORMAT: &str = "morph-one/package";
/// What the package is, in every place it is named.
pub const REFERENCE: &str = "Mô hình hình học tham khảo";

fn statement() -> String {
    format!(
        "{REFERENCE}: khối danh nghĩa của khay và bảy thanh ở một tư thế. Chưa có cơ cấu truyền động, và đây không phải kết luận in được, lắp được hay đủ bền."
    )
}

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
    pub spec: DigitSpec,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub schema_version: u32,
    pub label: String,
    pub statement: String,
    pub project: String,
    pub revision: String,
    pub revision_name: String,
    pub content_hash: String,
    pub unit: String,
    pub angle_unit: String,
    /// Which way things run and what the angles are, see [`axes`].
    pub axes: Value,
    pub stand: Stand,
    /// Each part by its name: where it stands, how far it has turned, and whether it is on.
    pub elements: Value,
    /// What was checked, in which way, and what each way covers.
    pub checks: Value,
    pub cautions: Vec<String>,
    pub not_checked: Vec<String>,
    pub exported_at: String,
    pub kernel_version: String,
    pub kernel_source: String,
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
    /// The digit breaks its shape or a rule.
    Blocked(Vec<Finding>),
    /// Parts share room where the bars were to stand.
    Meet(Vec<Finding>),
    Kernel(Failure),
    /// The finished archive did not read back as what went in.
    Archive(Vec<String>),
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageError::Altered => write!(f, "Mốc không còn nguyên vẹn."),
            PackageError::Blocked(all) => write!(
                f,
                "Mốc này còn {} chỗ chưa đạt nên không xuất được.",
                all.len()
            ),
            PackageError::Meet(all) => {
                let words: Vec<&str> = all.iter().map(|f| f.message.as_str()).collect();
                write!(
                    f,
                    "Không xuất được ở tư thế này: có khối chiếm chung chỗ. {}",
                    words.join(" ")
                )
            }
            PackageError::Kernel(e) => write!(f, "Đã dừng tạo gói. {e}"),
            PackageError::Archive(why) => write!(
                f,
                "Đã dừng tạo gói vì gói đọc lại không khớp. {}",
                why.join(" ")
            ),
        }
    }
}

/// Which way things run.
pub fn axes() -> Value {
    json!({
        "x": "right, as the digit is read",
        "y": "up the digit",
        "z": "towards the reader; the bars turn about axes in z = 0",
        "origin": "the middle of bar g",
        "turn": "0 with the light side to the reader, 180 with the dark side; right-handed about +x for a, d, g and about +y for b, c, e, f",
        "unit": "mm",
    })
}

/// Each part as it stands in the file of the whole. A point p of the bar's own file is at
/// `rotation`·p + `origin` there, `rotation` given by rows.
fn elements(d: &DigitSpec, s: &Stand) -> Value {
    let angles = s.angles();
    let bars = (0..SEGMENTS.len()).map(|k| {
        let to = placing(d, k, angles[k]);
        json!({
            "id": SEGMENTS[k],
            "title": named(SEGMENTS[k]),
            "of": BAR,
            "bit": k,
            "pin": PINS[k],
            "on": s.on(k),
            "angleDegrees": angles[k],
            "sideToReader": Side::at(angles[k]),
            "axis": if across(k) { "x" } else { "y" },
            "origin": to.t.to_array(),
            "rotation": to.r,
        })
    });
    let tray = json!({
        "id": TRAY,
        "title": named(TRAY),
        "of": TRAY,
        "origin": [0.0, 0.0, 0.0],
        "rotation": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    });
    json!(bars.chain([tray]).collect::<Vec<_>>())
}

/// What was checked. One stand, stands 5° apart and the whole turn are three things: `covers` says
/// which of them a line is about.
fn checks(d: &DigitSpec, m: &Motion, solids: usize, worst: f64) -> Value {
    let apart = m.swept_apart();
    json!([
        {
            "kind": "stand",
            "title": "Tư thế trong tệp",
            "holds": true,
            "pairs": PAIRS,
            "sharedMm3": 0.0,
            "covers": "Đúng một tư thế này: không hai khối nào chiếm chung chỗ.",
        },
        {
            "kind": "steps",
            "title": "Lật thử từng góc",
            "holds": true,
            "stepDegrees": m.step_degrees,
            "positions": m.positions,
            "tried": m.tried,
            "leastGapMm": m.least_gap(),
            "askedMm": d.rules.min_gap,
            "covers": "Chỉ các góc đã thử. Không chứng minh các góc ở giữa.",
        },
        {
            "kind": "sweptRooms",
            "title": "Bao quét cả vòng lật",
            "holds": apart,
            "covers": if apart {
                "Mọi góc, với khối danh nghĩa: các bao quét tách rời nhau và tách khỏi khung."
            } else {
                "Có bao quét chạm nhau, nên chưa loại trừ va chạm ở góc chưa thử."
            },
        },
        {
            "kind": "stepReadBack",
            "title": "Đọc lại tệp STEP",
            "holds": true,
            "solids": solids,
            "largestDeviationMm": worst,
            "covers": "Từng góc khối đọc lại trùng số liệu, bằng chính kernel đã viết tệp.",
        },
    ])
}

fn cautions(e: &Examined) -> Vec<String> {
    let one = |f: &Finding| format!("{}. {}", f.title, f.message);
    e.findings.iter().map(one).collect()
}

fn report(e: &Examined, m: &Motion) -> Value {
    json!({ "findings": e.findings, "motion": m, "notChecked": NOT_CHECKED })
}

/// What parts share room at `s`, as findings.
fn meeting(ctx: &Ctx, d: &DigitSpec, e: &Examined, s: &Stand) -> Result<Vec<Finding>, Failure> {
    let Some((made, _)) = &e.made else {
        return Ok(Vec::new());
    };
    let hits = met(ctx, d, made, &s.angles()).map_err(at("Thử tư thế xuất"))?;
    let one = |m: &crate::review::Met| {
        let (a, b) = (named(m.a), named(m.b).to_lowercase());
        let text = format!("{a} và {b} chiếm chung {} mm³.", mm(m.shared_mm3));
        let mut f = Finding::new(
            "standCollision",
            Severity::Rule,
            format!("{a} đụng {b}"),
            text,
        );
        f.unit = "mm3";
        f.of(&[m.a, m.b]).at(m.shared_mm3, 0.0)
    };
    Ok(hits.iter().map(one).collect())
}

/// The bar, the tray and the whole.
const HOLDS: [&str; 3] = [BAR, TRAY, "assembly"];

/// What is in a package beside its STEP files and its manifest.
const DATA: [&str; 2] = ["project.json", "review.json"];

/// Reads the STEP file of `holds` back, the file of the whole being called `name`.
fn read_back(
    ctx: &Ctx,
    text: &[u8],
    d: &DigitSpec,
    made: &Digit,
    s: &Stand,
    name: &str,
    holds: &str,
) -> Result<ReadBack, Failure> {
    match holds {
        "assembly" => verify_assembly(ctx, text, d, made, s, name),
        id => verify_part(ctx, text, d, made, id),
    }
}

/// Every STEP file of `d` standing at `s`, each written, read back and held against the figures.
pub fn files_read_back(
    ctx: &Ctx,
    d: &DigitSpec,
    made: &Digit,
    s: &Stand,
    name: &str,
) -> Result<Vec<(&'static str, String, ReadBack)>, Failure> {
    let one = |holds: &'static str| {
        let text = match holds {
            "assembly" => assembly(ctx, d, made, s, name)?,
            id => part(ctx, made, id)?,
        };
        let back = read_back(ctx, text.as_bytes(), d, made, s, name, holds)?;
        Ok((holds, text, back))
    };
    HOLDS.into_iter().map(one).collect()
}

fn whole<'a>(all: impl Iterator<Item = &'a ReadBack>) -> (usize, f64) {
    all.fold((0, 0.0), |(n, off), r| {
        (n + r.solids, off.max(r.largest_deviation_mm))
    })
}

/// What the files of `saved` standing at `s` are called after.
fn stem(saved: &Saved, s: &Stand) -> String {
    let of = lightdock::archive::stem(&saved.project, &saved.revision);
    format!("{of}_{}", s.tag())
}

/// Makes the package of `saved` standing at `s`, as of `now`. Any doubt on the way stops it: there
/// is no partial package.
pub fn package(ctx: &Ctx, saved: &Saved, s: &Stand, now: &str) -> Result<Package, PackageError> {
    if content_hash(&saved.spec) != saved.content_hash {
        return Err(PackageError::Altered);
    }
    let d = &saved.spec;
    let e = examine(ctx, d).map_err(PackageError::Kernel)?;
    let (Some((made, motion)), true) = (&e.made, e.passes()) else {
        return Err(PackageError::Blocked(e.blocking().cloned().collect()));
    };
    let hits = meeting(ctx, d, &e, s).map_err(PackageError::Kernel)?;
    if !hits.is_empty() {
        return Err(PackageError::Meet(hits));
    }
    let stem = stem(saved, s);
    let step = files_read_back(ctx, d, made, s, &stem).map_err(PackageError::Kernel)?;
    let (solids, worst) = whole(step.iter().map(|f| &f.2));
    let mut files: Vec<Packed> = Vec::new();
    for (holds, text, _) in step {
        let path = step_name(&stem, holds);
        files.push((path, Some(holds.into()), text.into_bytes()));
    }
    let [project, review] = DATA;
    files.push((project.into(), None, pretty(saved)));
    files.push((review.into(), None, pretty(&report(&e, motion))));
    let manifest = Manifest {
        format: FORMAT.into(),
        schema_version: 1,
        label: REFERENCE.into(),
        statement: statement(),
        project: saved.project.clone(),
        revision: saved.revision.clone(),
        revision_name: saved.name.clone(),
        content_hash: saved.content_hash.clone(),
        unit: "mm".into(),
        angle_unit: "degree".into(),
        axes: axes(),
        stand: s.clone(),
        elements: elements(d, s),
        checks: checks(d, motion, solids, worst),
        cautions: cautions(&e),
        not_checked: NOT_CHECKED.map(String::from).to_vec(),
        exported_at: now.into(),
        kernel_version: springrep::VERSION.into(),
        kernel_source: springrep::SOURCE.into(),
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
/// their code, the review made again, the bars tried where they stand, and every STEP file against
/// the figures. No checksum covers the manifest itself, so what it says is worked out again too.
pub fn verify(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Vec<String>> {
    let one = |m: &str| vec![m.to_string()];
    let failed = |e: Failure| vec![format!("{e}.")];
    let files = Unpacked::new(bytes)?;
    let manifest: Manifest = files.json(MANIFEST)?;
    if manifest.format != FORMAT || manifest.schema_version != 1 {
        return Err(one("Không phải gói MORPH ONE đọc được ở đây."));
    }
    let wrong = files.amiss(&manifest.files, &HOLDS, &DATA);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let saved: Saved = files.json("project.json")?;
    if content_hash(&saved.spec) != saved.content_hash
        || manifest.content_hash != saved.content_hash
        || manifest.project != saved.project
        || manifest.revision != saved.revision
        || manifest.revision_name != saved.name
    {
        return Err(one(
            "Tên hoặc mã nội dung trong manifest.json và project.json không khớp nhau.",
        ));
    }
    let (d, s) = (&saved.spec, &manifest.stand);
    if !s.sound() {
        return Err(one("Tư thế ghi trong manifest.json không có thật."));
    }
    let stem = stem(&saved, s);
    let wrong = Unpacked::misnamed(&manifest.files, &HOLDS, &stem);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let e = examine(ctx, d).map_err(failed)?;
    let Some((made, motion)) = e.made.as_ref().filter(|_| e.passes()) else {
        return Err(one("Số liệu trong project.json không đạt khi soát lại."));
    };
    if !meeting(ctx, d, &e, s).map_err(failed)?.is_empty() {
        return Err(one(
            "Ở tư thế ghi trong manifest.json có khối chiếm chung chỗ.",
        ));
    }
    let mut wrong = Vec::new();
    if !files.says("review.json", &report(&e, motion)) {
        wrong.push("review.json khác kết quả soát lại.".into());
    }
    let mut back = Vec::new();
    for holds in HOLDS {
        let path = step_name(&stem, holds);
        let text = files.get(&path).unwrap_or_default();
        match read_back(ctx, text, d, made, s, &stem, holds) {
            Ok(b) => back.push((holds.to_string(), b)),
            Err(e) => wrong.push(format!("{path}: {e}.")),
        }
    }
    let (solids, worst) = whole(back.iter().map(|b| &b.1));
    let said = json!([
        manifest.label,
        manifest.statement,
        manifest.unit,
        manifest.angle_unit,
        manifest.axes,
        manifest.elements,
        manifest.checks,
        manifest.cautions,
        manifest.not_checked,
    ]);
    let found = json!([
        REFERENCE,
        statement(),
        "mm",
        "degree",
        axes(),
        elements(d, s),
        checks(d, motion, solids, worst),
        cautions(&e),
        NOT_CHECKED,
    ]);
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
