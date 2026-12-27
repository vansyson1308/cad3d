//! What is handed over of a motion: the joints and what came of them, the path as a table, the poses
//! with where each part stands, what the scan of the whole way found, and a STEP file for each pose
//! that was asked for. A STEP file holds one pose and says so in its name: none holds a motion.
//!
//! Of a revision a person approved, it is a package like that of the model, and is opened and worked
//! out again before anyone gets it. Of anything else it is for finding faults: it is called that in
//! its name, its label and its manifest, and has no STEP file in it.

use std::fmt::Write as _;
use std::sync::Arc;

use lightdock::archive::{
    FileEntry, MANIFEST, Packed, Unpacked, alike, format, listed, pretty, step_name, zipped,
};
use lightdock::build::{Failure, LENGTH_TOLERANCE, VOLUME_TOLERANCE};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use kinematics::solve::Pose;

use crate::build::Canceled;
use crate::chance::{self, Chosen};
use crate::conclusion::Conclusion;
use crate::handed;
use crate::model::{Model, SCHEMA};
use crate::moving::{self, Study, told, unit};
use crate::package::{
    Evidence, LAST_FORM, PackageError, Refused, Saved, amiss_in, fault, form, go_together,
};
use crate::problem::Problem;
use crate::proof::{self, Checked, NoCheck};
use crate::record;
use crate::review::{Examined, axes, examine};
use crate::step;
use crate::sweep::{self, Limits, NoSweep, Swept};
use crate::words::{self, finds};

pub const FORMAT: &str = "cad3d-parametric/motion";
/// The most rows of the path one package holds.
pub const MAX_ROWS: usize = 3601;
/// The most places of parts, in all its poses together.
pub const MAX_PLACES: usize = 60_000;
/// The most STEP files.
pub const MAX_STEPS: usize = 12;

const PROJECT: &str = "project.json";
const MOTION: &str = "motion.json";
const POSES: &str = "poses.json";
const SCAN: &str = "scan.json";
const PATH: &str = "path.csv";
const RESIDUALS: &str = "residuals.csv";
const DATA: [&str; 6] = [PROJECT, MOTION, POSES, SCAN, PATH, RESIDUALS];

const LABEL: &str = "Hồ sơ hành trình";
const STATEMENT: &str = "Chuyển động lý tưởng tính từ các khớp đã khai của đúng một mốc đã duyệt, kèm kết quả quét va chạm trên khối danh nghĩa. Mỗi tệp STEP chỉ ghi một tư thế. Đây không phải kết luận lắp vừa, đủ bền, đạt dung sai hay an toàn khi vận hành, và chưa có gì được đo trên vật thật.";
/// Of a motion a person said yes to, whose way is not proved all along.
const OPEN: &str = "Hồ sơ hành trình, CHƯA CHỨNG MINH CẢ HÀNH TRÌNH";
const OPEN_STATEMENT: &str = "Người vận hành đã duyệt để lưu đúng mốc này, nhưng cả hành trình CHƯA được chứng minh: conclusion trong manifest.json nêu tầng nào còn thiếu và vì sao, scan.json nêu từng đoạn. Không được gọi hồ sơ này là đạt. Mỗi tệp STEP chỉ ghi một tư thế, và chưa có gì được đo trên vật thật.";
const DIAGNOSTIC: &str = "CHẨN ĐOÁN, CHƯA ĐẠT";
const DIAGNOSTIC_STATEMENT: &str = "Dữ liệu để tìm lỗi của một nội dung CHƯA được duyệt hoặc chưa đạt. Không dùng làm hồ sơ bàn giao. Không có tệp STEP nào trong gói này.";

/// The codes a package of a motion can be refused with beside [`crate::package::FAULTS`].
pub const FAULTS: [(&str, &str); 2] = [
    (
        "motion_mismatch",
        "a pose, a table or the mechanism is not what the joints come to",
    ),
    (
        "scan_mismatch",
        "scan.json is missing, or is not what a scan of the model finds",
    ),
];

/// Which part of the way to write down.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Course {
    /// Degrees of the driver, in the order they are written.
    pub angles: Vec<f64>,
    /// Those of which there is a STEP file.
    pub steps: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub schema_version: u32,
    pub model_schema: String,
    pub label: String,
    pub statement: String,
    pub project: String,
    /// None of a draft.
    pub revision: Option<String>,
    pub revision_name: String,
    pub content_hash: String,
    /// None where nobody has approved it: then it is for finding faults.
    pub approval: Option<Evidence>,
    pub unit: String,
    pub angle_unit: String,
    pub axes: Value,
    pub course: Course,
    /// The columns of the tables: which joint or point, which way, in what unit.
    pub columns: Value,
    /// Each STEP file: its angle, and where each part stands in it.
    pub poses: Value,
    pub states: Value,
    /// What is concluded of the driver's whole way, layer by layer. A package of the first form has
    /// none: its states said all there was to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conclusion: Option<Value>,
    pub not_checked: Vec<String>,
    pub solver: String,
    pub scanner: String,
    pub kernel_version: String,
    pub kernel_source: String,
    pub length_tolerance_mm: f64,
    pub volume_tolerance_relative: f64,
    pub files: Vec<FileEntry>,
}

#[derive(Clone, Debug)]
pub struct Journey {
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub manifest: Manifest,
}

/// What each STEP file of a pose is called after.
fn holds(k: usize) -> String {
    format!("pose-{:02}", k + 1)
}

/// What a package is called, in its label, its statement and the end of its name.
#[derive(Clone, Copy, PartialEq)]
struct Called([&'static str; 3]);

impl Called {
    /// By whether somebody said yes to it, and by what is concluded of it. The first form did not
    /// tell a way that is proved from one that is not.
    fn new(approved: bool, concluded: Option<&Conclusion>) -> Called {
        Called(match (approved, concluded) {
            (false, _) => [DIAGNOSTIC, DIAGNOSTIC_STATEMENT, "-CHUA-DAT"],
            (true, Some(c)) if !c.passes() => [OPEN, OPEN_STATEMENT, "-CHUA-CHUNG-MINH"],
            (true, _) => [LABEL, STATEMENT, ""],
        })
    }
}

fn stem(s: &Saved, called: Called) -> String {
    let stem = lightdock::archive::stem(&s.project, &s.revision);
    format!("{stem}-motion{}", called.0[2])
}

/// A figure of a table, never as minus nothing.
pub(crate) fn figure(v: f64) -> String {
    let s = format!("{v:.9}");
    match s.trim_start_matches(['-', '0', '.']).is_empty() {
        true => "0.000000000".into(),
        false => s,
    }
}

/// The columns of the path after the angle and the time.
fn columns(s: &Study) -> Value {
    let points = s.plan.watched.iter().flat_map(|w| {
        let of = w.within.map(|b| &s.plan.mechanism.bodies[b].id);
        ["x", "y", "z"].map(|axis| {
            json!({ "name": format!("{}.{axis}", w.id), "probe": w.id, "axis": axis, "in": of, "unit": "mm" })
        })
    });
    let joints = s.plan.mechanism.joints.iter().filter_map(|j| {
        let unit = unit(j)?;
        Some(json!({ "name": format!("{}.{unit}", j.id), "joint": j.id, "unit": unit }))
    });
    json!({
        "path": points.chain(joints).collect::<Vec<_>>(),
        "residuals": s.plan.mechanism.joints.iter().map(|j| json!({ "joint": j.id })).collect::<Vec<_>>(),
    })
}

/// Every row in figures: the angle, the time where there is one, the points, the joints.
fn path(s: &Study, poses: &[Pose]) -> String {
    let mut out = String::from("angle.deg,time.s");
    let names = columns(s);
    for c in names["path"].as_array().into_iter().flatten() {
        write!(out, ",{}", c["name"].as_str().unwrap_or_default()).expect("a text grows");
    }
    out += ",limits\n";
    for p in poses {
        out += &figure(p.angle);
        out.push(',');
        out += &s.seconds(p.angle).map(figure).unwrap_or_default();
        for w in &s.plan.watched {
            let (world, own) = s.watched(p, w);
            for v in own.unwrap_or(world).to_array() {
                out.push(',');
                out += &figure(v);
            }
        }
        for (j, at) in s.plan.mechanism.joints.iter().zip(&p.joints) {
            if unit(j).is_some() {
                out.push(',');
                out += &figure(told(j, at.value));
            }
        }
        out += if p.within_bounds() {
            ",within\n"
        } else {
            ",exceeded\n"
        };
    }
    out
}

/// How well each joint is met at each angle. These are the last digits of the sums, so another
/// machine may find others: they are held to the bound the solver itself keeps to.
fn residuals(s: &Study, poses: &[Pose]) -> String {
    let mut out = String::from("angle.deg,largest.mm,largest.deg");
    for j in &s.plan.mechanism.joints {
        write!(out, ",{0}.mm,{0}.deg", j.id).expect("a text grows");
    }
    out.push('\n');
    for p in poses {
        let w = p.worst();
        write!(
            out,
            "{},{:e},{:e}",
            figure(p.angle),
            w.mm,
            w.rad.to_degrees()
        )
        .expect("a text grows");
        for j in &p.joints {
            write!(out, ",{:e},{:e}", j.off.mm, j.off.rad.to_degrees()).expect("a text grows");
        }
        out.push('\n');
    }
    out
}

/// The numbers of a table, and its first line.
fn table(text: &[u8]) -> Option<(&str, Vec<Vec<&str>>)> {
    let text = std::str::from_utf8(text).ok()?;
    let (head, rest) = text.split_once('\n')?;
    Some((head, rest.lines().map(|l| l.split(',').collect()).collect()))
}

/// Whether two tables say the same: one line for the other, words alike and figures within what the
/// manifest says of lengths.
pub(crate) fn same_table(said: &[u8], found: &str) -> bool {
    let (Some(a), Some(b)) = (table(said), table(found.as_bytes())) else {
        return false;
    };
    let same = |a: &str, b: &str| match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() <= LENGTH_TOLERANCE,
        _ => a == b,
    };
    let row = |(a, b): (&Vec<&str>, &Vec<&str>)| {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
    };
    a.0 == b.0 && a.1.len() == b.1.len() && a.1.iter().zip(&b.1).all(row)
}

fn poses_told(s: &Study, poses: &[Pose]) -> Value {
    let all: Vec<Value> = poses.iter().map(|p| s.told(p)).collect();
    json!({ "schema": "hsa.motion-poses/v1", "convention": s.convention(), "poses": all })
}

fn motion_told(e: &Examined, s: &Study) -> Value {
    json!({
        "schema": crate::motion::SCHEMA,
        "contentHash": e.content_hash,
        "status": e.status(),
        "mechanism": s.facts(),
        "problems": e.problems,
        "convention": s.convention(),
    })
}

/// Where the parts stand in each STEP file.
fn poses_in_files(s: &Study, stem: &str, poses: &[Pose]) -> Value {
    poses
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let mut v = s.told(p);
            v["file"] = json!(step_name(stem, &holds(k)));
            v["says"] = json!("Đúng một tư thế ở góc này, không chứa chuyển động.");
            v
        })
        .collect()
}

/// How things stand by the report `scan`, null where there is none. In a package of the first form
/// the solids count as verified though a joint was not shown to keep its bounds: that is what such a
/// package said, and it is held to that.
fn states(s: &Study, scan: &Value, concluded: Option<&Conclusion>) -> Value {
    let mut out = json!({
        "kinematicSolved": s.is_solved(),
        "geometryVerified": false,
        "pathCoverage": "none",
        "pathVerdict": null,
        "commandSource": "export",
        "physicallyMeasured": false,
    });
    if !scan.is_null() {
        let mut joints = scan["joints"].as_array().into_iter().flatten();
        let clean = scan["coverage"] == "continuous"
            && scan["verdict"] != "overlap"
            && !joints.any(|j| j["bounds"] == "past");
        out["geometryVerified"] = json!(concluded.map_or(clean, Conclusion::passes));
        out["pathCoverage"] = scan["coverage"].clone();
        out["pathVerdict"] = scan["verdict"].clone();
    }
    out
}

fn not_checked(e: &Examined) -> Vec<String> {
    let all = moving::NOT_CHECKED.into_iter().chain(sweep::NOT_CHECKED);
    let mut out: Vec<String> = e.not_checked().into_iter().map(String::from).collect();
    for s in all {
        if !out.iter().any(|o| o == s) {
            out.push(s.into());
        }
    }
    out
}

/// All poses of a course. The first that is not there stops it.
fn solved(s: &Study, angles: &[f64]) -> Result<Vec<Pose>, Box<Problem>> {
    angles.iter().map(|&a| s.pose(a)).collect()
}

fn limits(e: &Examined, c: &Course) -> Result<(), Box<Problem>> {
    let places = c.angles.len() * e.placed().len();
    let fix = "Tăng bước góc, chia khoảng, hoặc bớt góc cần STEP.";
    let no = |m: String| {
        Err(Box::new(Problem::new(
            "limit_exceeded",
            "motion.driver",
            m,
            fix,
        )))
    };
    if c.angles.is_empty() || c.angles.len() > MAX_ROWS {
        return no(format!(
            "Hành trình có {} góc, cần 1 đến {MAX_ROWS}.",
            c.angles.len()
        ));
    }
    if places > MAX_PLACES {
        return no(format!(
            "Hành trình có {places} vị trí chi tiết, tối đa {MAX_PLACES}."
        ));
    }
    if c.steps.len() > MAX_STEPS {
        return no(format!(
            "Hỏi {} tệp STEP, tối đa {MAX_STEPS}.",
            c.steps.len()
        ));
    }
    Ok(())
}

fn study(e: &Examined) -> Result<&Study, Box<Problem>> {
    e.study.as_ref().ok_or_else(|| {
        let m = "Mô hình này chưa khai khớp nào: không có khối motion.";
        Box::new(Problem::new(
            "no_motion",
            "motion",
            m,
            "Thêm khối motion rồi xuất.",
        ))
    })
}

#[expect(clippy::boxed_local, reason = "what the makers of poses hand back")]
fn blocked(p: Box<Problem>) -> PackageError {
    PackageError::Blocked(vec![*p])
}

/// What goes into the archive beside the manifest, and what the manifest says of it.
struct Drawn {
    files: Vec<Packed>,
    columns: Value,
    poses: Value,
}

/// What a package is drawn from.
#[derive(Clone, Copy)]
struct Of<'a> {
    saved: &'a Saved,
    e: &'a Examined,
    swept: Option<&'a Swept>,
    /// Of a model with a target.
    way: Option<&'a Checked>,
    course: &'a Course,
    stem: &'a str,
    sources: Option<&'a Value>,
    approved: bool,
}

/// All that is in it but the solids of its parts, and what goes by the codes of the others.
fn drawn(ctx: &Ctx, of: Of) -> Result<Drawn, PackageError> {
    let Of {
        saved,
        e,
        swept,
        course: c,
        stem,
        ..
    } = of;
    let s = study(e).map_err(blocked)?;
    limits(e, c).map_err(blocked)?;
    let along = solved(s, &c.angles).map_err(blocked)?;
    let stopped = solved(s, &c.steps).map_err(blocked)?;
    let mut files: Vec<Packed> = Vec::new();
    for (k, p) in stopped.iter().enumerate() {
        let there = e.standing(&p.bodies);
        let name = step_name(stem, &holds(k));
        let text = step::assembly(ctx, &there, &name)?;
        step::verify_assembly(ctx, text.as_bytes(), &there, &name)?;
        files.push((name, Some(holds(k)), text.into_bytes()));
    }
    let scan = swept.map_or(Value::Null, Swept::whole_report);
    files.push((PROJECT.into(), None, pretty(saved)));
    files.push((MOTION.into(), None, pretty(&motion_told(e, s))));
    files.push((POSES.into(), None, pretty(&poses_told(s, &along))));
    files.push((SCAN.into(), None, pretty(&scan)));
    files.push((PATH.into(), None, path(s, &along).into_bytes()));
    files.push((RESIDUALS.into(), None, residuals(s, &along).into_bytes()));
    if let Some(s) = of.sources {
        files.push((record::FILE.into(), None, record::bytes(s)));
    }
    if let Some(w) = of.way {
        files.extend(handed::data(e, s, w, of.approved));
    }
    Ok(Drawn {
        files,
        columns: columns(s),
        poses: poses_in_files(s, stem, &stopped),
    })
}

/// How the way of `e` compares with its target, taken from a scan of the whole way where there is one.
fn way(
    ctx: &Ctx,
    e: &Examined,
    swept: Option<&Swept>,
) -> Result<Option<Arc<Checked>>, PackageError> {
    if e.model.target.is_none() {
        return Ok(None);
    }
    if let Some(w) = swept.and_then(|s| s.way.clone()) {
        return Ok(Some(w));
    }
    match proof::check(ctx, e) {
        Ok(w) => Ok(Some(Arc::new(w))),
        Err(NoCheck::Canceled) => Err(PackageError::Canceled),
        Err(NoCheck::Problem(p)) => Err(blocked(p)),
    }
}

/// Packs the motion of `saved`, with who gave its figures in `sources`. With an approval it is of a
/// revision a person said yes to, and must have been scanned over the driver's whole way; without one
/// it is for finding faults. Approved is not proved: where the way is not, it is called so. An
/// approval from before there were sources makes a package of the first form. No time is in
/// it but those of the revision and of the approval, so that the same asked for again is the same
/// file, byte for byte.
pub fn journey(
    ctx: &Ctx,
    (saved, e): (&Saved, &Examined),
    approval: Option<&Evidence>,
    swept: Option<&Swept>,
    mut course: Course,
    sources: Option<&Value>,
) -> Result<Journey, PackageError> {
    let whole = Model::read(&saved.model)
        .is_ok_and(|m| m.content_hash() == saved.content_hash && m.value() == saved.model);
    let same = e.content_hash == saved.content_hash
        && swept.is_none_or(|s| s.content_hash == saved.content_hash);
    let ours = |a: &Evidence| a.is_of(saved) && go_together(a, sources);
    if !whole || !same || approval.is_some_and(|a| !ours(a)) {
        return Err(PackageError::Altered);
    }
    if approval.is_some() {
        if !e.passes() {
            return Err(PackageError::Blocked(e.errors().cloned().collect()));
        }
        let unchecked = || {
            let m = "Hành trình của mốc này chưa được quét đủ khoảng của driver.";
            let fix = "Quét cả hành trình rồi xuất lại.";
            blocked(Box::new(Problem::new(
                "path_unchecked",
                "motion.driver",
                m,
                fix,
            )))
        };
        let swept = swept.filter(|s| s.is_whole()).ok_or_else(unchecked)?;
        let bars: Vec<Problem> = swept
            .problems()
            .into_iter()
            .filter(|p| p.is_error())
            .collect();
        if !bars.is_empty() {
            return Err(PackageError::Blocked(bars));
        }
    } else {
        course.steps.clear();
    }
    let s = study(e).map_err(blocked)?;
    // All that is concluded follows from what is written down, as it does for who opens it.
    let scan = swept.map_or(Value::Null, |s| s.told(0, 0));
    let concluded = sources.map(|_| Conclusion::by(e, &scan));
    let called = Called::new(approval.is_some(), concluded.as_ref());
    let stem = stem(saved, called);
    // The first form was before there were targets, and has nothing of one.
    let way = match sources {
        Some(_) => way(ctx, e, swept)?,
        None => None,
    };
    let approved = approval.is_some();
    let of = Of {
        saved,
        e,
        swept,
        way: way.as_deref(),
        course: &course,
        stem: &stem,
        sources,
        approved,
    };
    let mut d = drawn(ctx, of)?;
    if let Some(w) = &way {
        if approved {
            d.files.extend(handed::geometry(ctx, e, s)?);
        }
        let of = (
            saved.project.as_str(),
            approved.then_some(saved.revision.as_str()),
        );
        let whole = swept.map_or(Value::Null, Swept::whole_report);
        let p = handed::proof(w, of, &whole, &listed(&d.files)).unwrap_or_default();
        d.files.push((handed::PROOF.into(), None, pretty(&p)));
    }
    let manifest = Manifest {
        format: FORMAT.into(),
        schema_version: form(sources),
        model_schema: SCHEMA.into(),
        label: called.0[0].into(),
        statement: called.0[1].into(),
        project: saved.project.clone(),
        revision: approval.map(|_| saved.revision.clone()),
        revision_name: saved.name.clone(),
        content_hash: saved.content_hash.clone(),
        approval: approval.cloned(),
        unit: "mm".into(),
        angle_unit: "degree".into(),
        axes: axes(),
        course,
        columns: d.columns,
        poses: d.poses,
        states: states(s, &scan, concluded.as_ref()),
        conclusion: concluded.as_ref().map(Conclusion::told),
        not_checked: not_checked(e),
        solver: kinematics::solve::VERSION.into(),
        scanner: kinematics::scan::VERSION.into(),
        kernel_version: springrep::VERSION.into(),
        kernel_source: springrep::SOURCE.into(),
        length_tolerance_mm: LENGTH_TOLERANCE,
        volume_tolerance_relative: VOLUME_TOLERANCE,
        files: listed(&d.files),
    };
    let bytes = zipped(&d.files, &manifest).map_err(|why| {
        let all = why
            .into_iter()
            .map(|m| fault("archive_unreadable", None, m));
        PackageError::Archive(all.collect())
    })?;
    // What was scanned for it a moment ago is not scanned again here; who receives it does so.
    check(&bytes, ctx, Known::All(e, swept, way)).map_err(|e| match e {
        Refused::Canceled => PackageError::Canceled,
        Refused::Faults(all) => PackageError::Archive(all),
    })?;
    Ok(Journey {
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
    pub examined: Examined,
    pub swept: Option<Swept>,
    /// What is concluded of the whole way by what the package holds, whichever form it has.
    pub conclusion: Conclusion,
    /// The proof in it, where its model has a target.
    pub proof: Option<Value>,
    /// Who gave its figures, where it tells of that.
    pub sources: Option<Value>,
    /// The sentences in it that this version would put otherwise: the file, and where in it. Nothing
    /// was held against them, see [`words`](crate::words).
    pub other_words: Vec<(&'static str, String)>,
    /// The places in it that tell another of several choices than is told here, each of which was
    /// held to what it says by itself, see [`chance`](crate::chance).
    pub other_choices: Vec<(&'static str, String)>,
}

impl Opened {
    /// What refers to the way in it needs of it: the codes of the target, the table and the proof.
    pub fn path(&self) -> Option<Value> {
        let p = self.proof.as_ref()?;
        Some(json!({
            "targetSha256": p["target"]["sha256"],
            "samplesSha256": p["samples"]["sha256"],
            "proofSha256": handed::proof_code(&self.manifest.files),
            "status": p["status"],
        }))
    }
}

/// Whether `bytes` say they are a package of this kind.
pub fn is_journey(bytes: &[u8]) -> bool {
    format(bytes).is_some_and(|f| f == FORMAT)
}

/// Opens a package as its receiver would: every file against the manifest, the model made again, its
/// joints solved again at every angle that is written down, the whole way scanned again, and every
/// file and the manifest held against that.
pub fn verify(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Refused> {
    check(bytes, ctx, Known::Nothing)
}

/// The same but for the scan, which can take minutes: it is taken as written down, held only to the
/// code of the approval. For a program that got the package from the one that scanned.
pub fn verify_but_for_the_scan(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Refused> {
    check(bytes, ctx, Known::ButForTheScan)
}

/// What a check need not work out anew.
#[derive(Clone)]
enum Known<'a> {
    Nothing,
    ButForTheScan,
    All(&'a Examined, Option<&'a Swept>, Option<Arc<Checked>>),
}

fn check(bytes: &[u8], ctx: &Ctx, known: Known) -> Result<Opened, Refused> {
    let all = |code: &'static str, file: Option<&str>, why: Vec<String>| {
        Refused::Faults(why.into_iter().map(|m| fault(code, file, m)).collect())
    };
    let one = |code, file, m: &str| Refused::Faults(vec![fault(code, file, m)]);
    let files = Unpacked::new(bytes).map_err(|why| all("archive_unreadable", None, why))?;
    let manifest: Manifest = files
        .json(MANIFEST)
        .map_err(|why| all("format_unknown", Some(MANIFEST), why))?;
    let form = manifest.schema_version;
    if manifest.format != FORMAT
        || !(1..=LAST_FORM).contains(&form)
        || manifest.model_schema != SCHEMA
    {
        let m = "Không phải hồ sơ hành trình đọc được ở đây.";
        return Err(one("format_unknown", Some(MANIFEST), m));
    }
    let saved: Saved = files
        .json(PROJECT)
        .map_err(|why| all("model_invalid", Some(PROJECT), why))?;
    let m = Model::read(&saved.model).map_err(|p| {
        let why = p.iter().map(|p| format!("{}: {}", p.path, p.reason));
        all("model_invalid", Some(PROJECT), why.collect())
    })?;
    if m.value() != saved.model {
        let m = "Mô hình trong project.json không ở dạng ghi chuẩn.";
        return Err(one("model_invalid", Some(PROJECT), m));
    }
    let approved = manifest.approval.is_some();
    if manifest.course.steps.len() > MAX_STEPS || (!approved && !manifest.course.steps.is_empty()) {
        let m = "Số tệp STEP trong manifest.json không hợp lệ.";
        return Err(one("manifest_mismatch", Some(MANIFEST), m));
    }
    let due: Vec<String> = (0..manifest.course.steps.len()).map(holds).collect();
    let due: Vec<&str> = due.iter().map(String::as_str).collect();
    let mut data = DATA.to_vec();
    data.extend((form > 1).then_some(record::FILE));
    let more = match form {
        1 => Vec::new(),
        _ => handed::names(&m, approved),
    };
    data.extend(more.iter().map(String::as_str));
    let wrong = files.amiss(&manifest.files, &due, &data);
    if !wrong.is_empty() {
        return Err(all("files_mismatch", None, wrong));
    }
    let revision = approved.then(|| saved.revision.clone());
    if m.content_hash() != saved.content_hash
        || manifest.content_hash != saved.content_hash
        || (&manifest.project, &manifest.revision) != (&saved.project, &revision)
        || manifest.revision_name != saved.name
    {
        let m = "Tên hoặc mã nội dung trong manifest.json và project.json không khớp nhau.";
        return Err(one("identity_mismatch", None, m));
    }
    if manifest.approval.as_ref().is_some_and(|a| !a.is_of(&saved)) {
        let m = "Bằng chứng duyệt trong manifest.json không phải của đúng nội dung này.";
        return Err(one("approval_mismatch", Some(MANIFEST), m));
    }
    let said_so = |a: &Evidence| a.sources_sha256.is_some();
    let sources: Option<Value> = match form {
        1 if manifest.approval.as_ref().is_some_and(said_so) => {
            let m = "Bằng chứng duyệt nêu nguồn số mà gói không có tệp nguồn.";
            return Err(one("sources_mismatch", None, m));
        }
        1 => None,
        _ => {
            let why = amiss_in(&files, &m, manifest.approval.as_ref(), form);
            if !why.is_empty() {
                return Err(Refused::Faults(why));
            }
            let read = files.json(record::FILE);
            Some(read.map_err(|why| all("sources_mismatch", Some(record::FILE), why))?)
        }
    };
    let e = match known {
        Known::All(e, ..) => e.clone(),
        _ => examine(ctx, &m)?,
    };
    if approved && !e.passes() {
        let why = e.errors().map(|p| format!("{}: {}", p.path, p.reason));
        return Err(all("model_blocked", Some(PROJECT), why.collect()));
    }
    let refused = |p: Box<Problem>| one("motion_mismatch", Some(MOTION), &p.reason);
    let s = study(&e).map_err(refused)?;
    let scan: Value = files
        .json(SCAN)
        .map_err(|why| all("scan_mismatch", Some(SCAN), why))?;
    let swept = match known {
        Known::All(_, s, _) => s.cloned(),
        Known::Nothing if !scan.is_null() => Some(scanned_again(ctx, &e, &scan)?),
        _ => None,
    };
    let whole = match known {
        Known::ButForTheScan => scan["wholeRange"] == true,
        _ => swept.as_ref().is_some_and(Swept::is_whole),
    };
    if approved && !whole {
        let m = "Hồ sơ đã duyệt mà không có kết quả quét cả hành trình.";
        return Err(one("scan_mismatch", Some(SCAN), m));
    }
    // By the scan that is in here. It is held against the one made anew below, and that one may have
    // had more time.
    let concluded = Conclusion::by(&e, &scan);
    let new_form = (form > 1).then_some(&concluded);
    let called = Called::new(approved, new_form);
    let stem = stem(&saved, called);
    let wrong = Unpacked::misnamed(&manifest.files, &due, &stem);
    if !wrong.is_empty() {
        return Err(all("files_mismatch", None, wrong));
    }
    let mut wrong = Vec::new();
    let made = || {
        let way = match known {
            Known::All(_, _, way) => way,
            _ if more.is_empty() => None,
            _ => way(ctx, &e, swept.as_ref())?,
        };
        let of = Of {
            saved: &saved,
            e: &e,
            swept: swept.as_ref(),
            way: way.as_deref(),
            course: &manifest.course,
            stem: &stem,
            sources: sources.as_ref(),
            approved,
        };
        Ok((drawn(ctx, of)?, way))
    };
    let (d, way) = match made() {
        Ok(d) => d,
        Err(PackageError::Canceled) => return Err(Refused::Canceled),
        Err(e) => return Err(one("motion_mismatch", Some(MOTION), &e.to_string())),
    };
    let found = |name: &str| {
        let f = d.files.iter().find(|f| f.0 == name);
        f.map_or(&[][..], |f| f.2.as_slice())
    };
    let json_of = |name: &str| serde_json::from_slice::<Value>(found(name)).unwrap_or_default();
    let mut other_words = Vec::new();
    let mut heard = |file, said: &Value, ours: &Value| {
        other_words.extend(words::other(said, ours).into_iter().map(|at| (file, at)));
    };
    let mut other_choices = Vec::new();
    let mut held = |file, c: Chosen| {
        other_choices.extend(c.at.into_iter().map(|at| (file, at)));
        c.said
    };
    let said_in = |name: &str| files.json::<Value>(name).unwrap_or_default();
    for name in [MOTION, POSES] {
        let (said, ours) = (said_in(name), json_of(name));
        heard(name, &said, &ours);
        let said = held(name, chance::motion(s, said, &ours));
        if !finds(&said, &ours) {
            let m = format!("{name} khác kết quả giải lại.");
            wrong.push(fault("motion_mismatch", Some(name), m));
        }
    }
    let seen = manifest.approval.as_ref().and_then(|a| a.path.as_ref());
    let held_scan = match &swept {
        None => scan.clone(),
        Some(swept) => {
            let ours = swept.whole_report();
            let c = chance::scan(ctx, (&e, s), scan.clone(), &ours);
            held(SCAN, c.map_err(|Canceled| Refused::Canceled)?)
        }
    };
    if swept.as_ref().is_some_and(|s| !s.agrees(&held_scan)) {
        let m = "scan.json khác kết quả quét lại.";
        wrong.push(fault("scan_mismatch", Some(SCAN), m));
    } else if seen.is_some_and(|p| !p.is_of(&scan)) {
        let m = "scan.json không phải kết quả quét mà người duyệt đã xem.";
        wrong.push(fault("scan_mismatch", Some(SCAN), m));
    }
    let text = |name: &str| String::from_utf8_lossy(found(name)).into_owned();
    for name in [PATH, RESIDUALS] {
        if !same_table(files.get(name).unwrap_or_default(), &text(name)) {
            let m = format!("{name} khác kết quả giải lại.");
            wrong.push(fault("motion_mismatch", Some(name), m));
        }
    }
    if let Some(s) = &swept {
        heard(SCAN, &scan, &s.whole_report());
    }
    if let Some(w) = &way {
        let of = (manifest.project.as_str(), manifest.revision.as_deref());
        let proof = handed::proof(w, of, &scan, &manifest.files).unwrap_or_default();
        let get = |name: &str| files.get(name).unwrap_or_default();
        let theirs = said_in(handed::PROOF);
        heard(handed::PROOF, &theirs, &proof);
        let theirs = held(handed::PROOF, chance::proof(theirs, &proof));
        let both = [&theirs, &proof];
        let amiss = handed::amiss(ctx, (&e, s), &get, &d.files, both, approved)?;
        wrong.extend(amiss);
        // One that was scanned anew is held against all of the report above.
        if whole && !finds(&scan["way"], &w.told()) {
            let m = "scan.json nói về đường của đầu công tác khác kết quả tính lại.";
            wrong.push(fault("scan_mismatch", Some(SCAN), m));
        }
    }
    let stopped = solved(s, &manifest.course.steps).map_err(refused)?;
    for (k, p) in stopped.iter().enumerate() {
        let name = step_name(&stem, &holds(k));
        let there = e.standing(&p.bodies);
        match step::verify_assembly(ctx, files.get(&name).unwrap_or_default(), &there, &name) {
            Ok(_) => {}
            Err(Failure::Canceled) => return Err(Refused::Canceled),
            Err(e) => wrong.push(fault("step_mismatch", Some(&name), format!("{name}: {e}."))),
        }
    }
    let said = json!([
        manifest.label,
        manifest.statement,
        manifest.unit,
        manifest.angle_unit,
        manifest.axes,
        manifest.columns,
        manifest.poses,
        manifest.states,
        manifest.conclusion,
        manifest.not_checked,
    ]);
    let due = json!([
        called.0[0],
        called.0[1],
        "mm",
        "degree",
        axes(),
        d.columns,
        d.poses,
        states(s, &scan, new_form),
        new_form.map(Conclusion::told),
        not_checked(&e),
    ]);
    let bounds = (
        manifest.length_tolerance_mm,
        manifest.volume_tolerance_relative,
    );
    if !alike(&said, &due) || bounds != (LENGTH_TOLERANCE, VOLUME_TOLERANCE) {
        let m = "manifest.json khác kết quả giải lại.";
        wrong.push(fault("manifest_mismatch", Some(MANIFEST), m));
    }
    if !wrong.is_empty() {
        return Err(Refused::Faults(wrong));
    }
    Ok(Opened {
        manifest,
        saved,
        swept,
        examined: e,
        conclusion: concluded,
        proof: files.json(handed::PROOF).ok(),
        sources: files.json(record::FILE).ok(),
        other_words,
        other_choices,
    })
}

/// The scan of the stretch that `said` is of, made anew.
fn scanned_again(ctx: &Ctx, e: &Examined, said: &Value) -> Result<Swept, Refused> {
    let no = |m: &str| Refused::Faults(vec![fault("scan_mismatch", Some(SCAN), m)]);
    let (Some(from), Some(to)) = (said["from"].as_f64(), said["to"].as_f64()) else {
        return Err(no("scan.json không nói khoảng góc đã quét."));
    };
    match sweep::sweep(ctx, e, (from, to), Limits::default()) {
        Ok(s) => Ok(s),
        Err(NoSweep::Canceled) => Err(Refused::Canceled),
        Err(NoSweep::Problem(p)) => Err(no(&p.reason)),
    }
}

impl From<Canceled> for NoSweep {
    fn from(_: Canceled) -> NoSweep {
        NoSweep::Canceled
    }
}
