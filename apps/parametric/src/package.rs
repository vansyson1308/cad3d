//! What is handed over of a saved model: a ZIP with a STEP file of each part, one of the whole, the
//! list of parts, the review, the model itself to be opened again, and a manifest that says where
//! each occurrence stands and what was checked. It is made in one go from one revision, built again
//! for it, and opened and checked again before anyone gets it.

use lightdock::archive::{
    FileEntry, MANIFEST, Packed, Unpacked, alike, format, listed, pretty, step_name, zipped,
};
use lightdock::build::{Failure, LENGTH_TOLERANCE, VOLUME_TOLERANCE};
use lightdock::spec::sha256_hex;
use lightdock::step::ReadBack;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::build::Canceled;
use crate::model::{Model, SCHEMA};
use crate::moving::pose_hash;
use crate::problem::Problem;
use crate::record;
use crate::review::{Examined, axes, examine, plain, rows};
use crate::step;
use crate::sweep::Seen;

pub const FORMAT: &str = "cad3d-parametric/package";
pub const APPROVAL_SCHEMA: &str = "hsa.model-approval/v1";
/// The STEP file of the whole, as the manifest calls it.
pub const ASSEMBLY: &str = "assembly";

const PROJECT: &str = "project.json";
const REVIEW: &str = "review.json";
const BOM: &str = "bom.csv";
const DATA: [&str; 3] = [PROJECT, REVIEW, BOM];
const LABEL: &str = "Hồ sơ hình học tham số";

/// What the pose of a package means.
const ONE_POSE: &str = "Tệp STEP của cụm chỉ ghi một tư thế, tư thế các chi tiết được đặt. Nó không chứa chuyển động; hành trình có hồ sơ riêng.";
const STATEMENT: &str = "Khối danh nghĩa của từng chi tiết và của cụm tĩnh ở đúng một vị trí, dựng và đo bằng kernel. Đây không phải kết luận lắp vừa, đủ bền hay gia công được.";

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
    pub model: Value,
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
    pub approved_at: String,
    /// A code of all of the above, so that one part of it is not changed by itself. It is no
    /// signature: whoever writes a package can work it out.
    pub evidence: String,
    /// Of a model that moves: what was known of its way when it was approved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Seen>,
    /// The code of `sources.json` as it was then: who gave which figure, and what was taken for
    /// granted. A yes from before that went with one has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources_sha256: Option<String>,
}

impl Evidence {
    pub const MEANING: &'static str = "Người vận hành đã xem và đồng ý lưu đúng nội dung này. Đây không phải duyệt gia công hay kết luận kỹ thuật.";

    pub fn new(
        project: &str,
        revision: &str,
        content_hash: &str,
        design_version: u64,
        approved_at: &str,
    ) -> Evidence {
        let mut e = Evidence {
            schema: APPROVAL_SCHEMA.into(),
            meaning: Self::MEANING.into(),
            project: project.into(),
            revision: revision.into(),
            content_hash: content_hash.into(),
            design_version,
            approved_at: approved_at.into(),
            evidence: String::new(),
            path: None,
            sources_sha256: None,
        };
        e.evidence = e.code();
        e
    }

    /// The same with the code of the sources it was given on.
    pub fn with_sources(mut self, sha256: Option<String>) -> Evidence {
        self.sources_sha256 = sha256;
        self.evidence = self.code();
        self
    }

    /// The same for a model that moves, with what was known of its way.
    pub fn with_path(mut self, path: Option<Seen>) -> Evidence {
        self.path = path;
        self.evidence = self.code();
        self
    }

    fn code(&self) -> String {
        let mut all = json!([
            self.schema,
            self.meaning,
            self.project,
            self.revision,
            self.content_hash,
            self.design_version,
            self.approved_at,
        ]);
        // Of a still model it is the code it always was.
        if let (Some(all), Some(path)) = (all.as_array_mut(), &self.path) {
            all.push(json!(path));
        }
        if let (Some(all), Some(sources)) = (all.as_array_mut(), &self.sources_sha256) {
            all.push(json!({ "sources": sources }));
        }
        sha256_hex(all.to_string().as_bytes())
    }

    /// Whether it is whole, and of `s`.
    pub(crate) fn is_of(&self, s: &Saved) -> bool {
        self.schema == APPROVAL_SCHEMA
            && self.meaning == Self::MEANING
            && self.evidence == self.code()
            && self.path.is_some() == s.model.get("motion").is_some_and(|m| !m.is_null())
            && (&self.project, &self.revision, &self.content_hash)
                == (&s.project, &s.revision, &s.content_hash)
    }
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
    pub revision: String,
    pub revision_name: String,
    pub content_hash: String,
    pub approval: Evidence,
    pub unit: String,
    pub angle_unit: String,
    pub axes: Value,
    /// Each parameter as worked out.
    pub parameters: Value,
    /// Each part once: its file, how often it stands, its measures.
    pub definitions: Value,
    /// Each occurrence: its part, and where it stands in the file of the whole.
    pub occurrences: Value,
    /// Of a model that moves: the one pose the file of the whole holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<Value>,
    pub assembly: Value,
    pub checks: Value,
    pub cautions: Vec<Value>,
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

/// Why a package could not be made.
#[derive(Clone, Debug)]
pub enum PackageError {
    Canceled,
    /// The model and its code disagree, or the approval is not of it.
    Altered,
    /// Something stands in the way of handing it over.
    Blocked(Vec<Problem>),
    Kernel(Failure),
    /// The finished archive did not read back as what went in.
    Archive(Vec<Fault>),
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageError::Canceled => write!(f, "Đã hủy tạo gói."),
            PackageError::Altered => write!(f, "Mốc không còn nguyên vẹn."),
            PackageError::Blocked(all) => write!(
                f,
                "Mốc này còn {} chỗ chưa đạt nên không xuất được. {}",
                all.len(),
                all.first().map(|p| p.reason.as_str()).unwrap_or_default()
            ),
            PackageError::Kernel(e) => write!(f, "Đã dừng tạo gói. {e}"),
            PackageError::Archive(why) => {
                let words: Vec<&str> = why.iter().map(|w| w.message.as_str()).collect();
                write!(
                    f,
                    "Đã dừng tạo gói vì gói đọc lại không khớp. {}",
                    words.join(" ")
                )
            }
        }
    }
}

impl From<Failure> for PackageError {
    fn from(e: Failure) -> PackageError {
        match e {
            Failure::Canceled => PackageError::Canceled,
            e => PackageError::Kernel(e),
        }
    }
}

impl From<Canceled> for PackageError {
    fn from(_: Canceled) -> PackageError {
        PackageError::Canceled
    }
}

/// One thing wrong with a package: a code that stays the same, the file it is in, and a sentence
/// that may change.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fault {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub message: String,
}

/// Every code of a [`Fault`], and when it is given.
pub const FAULTS: [(&str, &str); 11] = [
    (
        "archive_unreadable",
        "the ZIP is broken, or two programs would unpack it differently",
    ),
    (
        "format_unknown",
        "the manifest is of another kind or version",
    ),
    (
        "files_mismatch",
        "a file is missing, extra, misnamed or not what its checksum says",
    ),
    (
        "identity_mismatch",
        "project, revision or content hash differ between the files",
    ),
    (
        "approval_mismatch",
        "the approval is not whole or is of another content",
    ),
    (
        "model_invalid",
        "the model in project.json does not read or is not in its written form",
    ),
    (
        "model_blocked",
        "the model, made again, has something that bars its export",
    ),
    (
        "review_mismatch",
        "review.json is not what the model comes to",
    ),
    (
        "bom_mismatch",
        "bom.csv is not the list of the model's parts",
    ),
    (
        "manifest_mismatch",
        "the manifest says something the model does not come to",
    ),
    (
        "step_mismatch",
        "a STEP file does not hold what the model comes to",
    ),
];

pub(crate) fn fault(code: &'static str, file: Option<&str>, message: impl Into<String>) -> Fault {
    let mut listed = FAULTS.iter().chain(&crate::journey::FAULTS);
    let mut later = record::FAULTS.iter().chain(&crate::handed::FAULTS);
    debug_assert!(
        listed.any(|f| f.0 == code) || later.any(|f| f.0 == code),
        "{code} is not listed"
    );
    Fault {
        code,
        file: file.map(String::from),
        message: message.into(),
    }
}

/// What the STEP file of the part `id` is called after.
fn holds(id: &str) -> String {
    format!("part-{id}")
}

fn stem(s: &Saved) -> String {
    lightdock::archive::stem(&s.project, &s.revision)
}

/// One field of a table: in quotes where it must be, and never a formula to a spreadsheet.
fn cell(text: &str) -> String {
    let safe = if text.starts_with(['=', '+', '-', '@', '\t']) {
        format!("'{text}")
    } else {
        text.into()
    };
    if safe.contains([',', '"', '\n', '\r', ';']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// The list of parts as a table. The figures are those of the review, told to six places.
fn bom(e: &Examined, stem: &str) -> String {
    let mut out =
        String::from("item,part,title,quantity,occurrences,volume_mm3,mass_g,step_file\n");
    for (k, p) in e.parts.iter().enumerate() {
        let ids: Vec<&str> = e
            .placed()
            .iter()
            .filter(|o| o.part == p.id)
            .map(|o| o.id.as_str())
            .collect();
        let m = p.measures.as_ref();
        let line = [
            (k + 1).to_string(),
            cell(&p.id),
            cell(&p.title),
            p.quantity.to_string(),
            ids.join(" "),
            m.map(|m| format!("{:.6}", m.volume_mm3))
                .unwrap_or_default(),
            m.and_then(|m| m.mass_grams)
                .map(|g| format!("{g:.6}"))
                .unwrap_or_default(),
            cell(&step_name(stem, &holds(&p.id))),
        ];
        out += &line.join(",");
        out.push('\n');
    }
    out
}

fn definitions(e: &Examined, stem: &str) -> Value {
    let one = |p: &crate::review::PartReport| {
        json!({
            "id": p.id,
            "title": p.title,
            "file": step_name(stem, &holds(&p.id)),
            "quantity": p.quantity,
            "measures": p.measures,
        })
    };
    e.parts.iter().map(one).collect()
}

/// Which pose of its motion the parts are placed in. The file says nothing of the others.
fn pose(e: &Examined) -> Option<Value> {
    let s = e.study.as_ref()?;
    let m = &s.plan.mechanism;
    let angle = s.solver.as_ref()?.placed_angle();
    Some(json!({
        "angle": angle,
        "poseHash": pose_hash(&e.content_hash, angle),
        "unit": "degree",
        "driver": m.joints[m.driver].id,
        "statement": ONE_POSE,
    }))
}

fn occurrences(e: &Examined) -> Value {
    let one = |p: &crate::resolve::Placed| {
        json!({
            "id": p.id,
            "occurrence": p.occurrence,
            "copy": p.number,
            "part": p.part,
            "origin": plain(p.to.t),
            "rotation": rows(&p.to),
        })
    };
    e.placed().iter().map(one).collect()
}

fn assembly(e: &Examined, stem: &str) -> Value {
    let room = e.room();
    json!({
        "file": step_name(stem, ASSEMBLY),
        "structure": "stepAssembly",
        "definitions": e.parts.iter().filter(|p| p.quantity > 0).count(),
        "occurrences": e.placed().len(),
        "sharedDefinitions": true,
        "bboxMin": room.map(|r| plain(r.min)),
        "bboxMax": room.map(|r| plain(r.max)),
        "says": "Mỗi chi tiết được ghi một lần thành một product, mỗi lần đặt tham chiếu product đó với phép đặt riêng.",
    })
}

/// What was checked, and what each check covers.
fn checks(e: &Examined, back: &[(String, ReadBack)]) -> Value {
    let a = e.assembly.as_ref();
    let pairs = a.map(|a| a.pairs.as_slice()).unwrap_or_default();
    let gap = pairs
        .iter()
        .filter_map(|p| p.gap_mm)
        .fold(f64::INFINITY, f64::min);
    let off = back
        .iter()
        .map(|b| b.1.largest_deviation_mm)
        .fold(0.0, f64::max);
    let mut all = json!([
        {
            "kind": "closedForm",
            "title": "Khối đùn và tròn xoay",
            "holds": true,
            "covers": "Thể tích từng khối đùn, tròn xoay trùng giá trị giải tích tính riêng từ biên dạng.",
        },
        {
            "kind": "oneSoundSolid",
            "title": "Từng chi tiết",
            "holds": true,
            "parts": e.parts.len(),
            "covers": "Mỗi chi tiết là đúng một khối kín, không tự cắt, theo phép kiểm của kernel.",
        },
        {
            "kind": "interference",
            "title": "Giao thoa trong cụm",
            "holds": true,
            "pairsInAll": a.map_or(0, |a| a.pairs_in_all),
            "pairsNear": pairs.len(),
            "leastGapMm": gap.is_finite().then_some(gap),
            "covers": "Đúng một vị trí tĩnh này: không hai chi tiết nào chiếm chung thể tích. Chạm mặt được phép.",
        },
        {
            "kind": "stepReadBack",
            "title": "Đọc lại tệp STEP",
            "holds": true,
            "files": back.len(),
            "solids": back.iter().map(|b| b.1.solids).sum::<usize>(),
            "largestDeviationMm": off,
            "covers": "Từng mặt và cạnh đọc lại trùng khối vừa dựng, bằng chính kernel đã viết tệp.",
        },
    ]);
    // A model that asks for nothing has the four it always had.
    if let (Some(j), Some(all)) = (&e.judged, all.as_array_mut()) {
        all.push(j.check());
    }
    all
}

fn cautions(e: &Examined) -> Vec<Value> {
    e.problems.iter().map(|p| json!(p)).collect()
}

/// Every STEP file of `e`, each written, read back and held against the solids.
fn steps(ctx: &Ctx, e: &Examined, stem: &str) -> Result<Vec<(String, String, ReadBack)>, Failure> {
    let mut out = Vec::new();
    for p in &e.parts {
        let body = p.body.as_deref().expect("it passes");
        let text = step::part(ctx, &p.id, body)?;
        let back = step::verify_part(ctx, text.as_bytes(), &p.id, body)?;
        out.push((holds(&p.id), text, back));
    }
    let text = step::assembly(ctx, e, stem)?;
    let back = step::verify_assembly(ctx, text.as_bytes(), e, stem)?;
    out.push((ASSEMBLY.into(), text, back));
    Ok(out)
}

/// Reads the model of `s` and makes it, if it is still what its code says.
fn opened(ctx: &Ctx, s: &Saved) -> Result<Result<Examined, Vec<Problem>>, Canceled> {
    let m = match Model::read(&s.model) {
        Ok(m) => m,
        Err(p) => return Ok(Err(p)),
    };
    let e = examine(ctx, &m)?;
    Ok(if e.passes() {
        Ok(e)
    } else {
        Err(e.errors().cloned().collect())
    })
}

/// Whether `sources` are what `approval` was given on. One from before there were any was given on
/// none, and what is made of it is a package as they were then.
pub(crate) fn go_together(approval: &Evidence, sources: Option<&Value>) -> bool {
    approval.sources_sha256 == sources.map(record::sha256)
}

/// The form of a package with `sources` in it: the first has none, the second tells of a target as a
/// whole, the third of each place of it.
pub(crate) fn form(sources: Option<&Value>) -> u32 {
    match sources {
        None => 1,
        Some(s) if !record::has_places(s) => 2,
        Some(_) => LAST_FORM,
    }
}

/// The last form of packages that is read here.
pub(crate) const LAST_FORM: u32 = 3;

/// What is wrong with the `sources.json` of a package of `m` that says to be of the form `due`.
pub(crate) fn amiss_in(
    files: &Unpacked,
    m: &Model,
    approval: Option<&Evidence>,
    due: u32,
) -> Vec<Fault> {
    let wrong = |why: Vec<String>| -> Vec<Fault> {
        let one = |m| fault("sources_mismatch", Some(record::FILE), m);
        why.into_iter().map(one).collect()
    };
    let said: Value = match files.json(record::FILE) {
        Ok(v) => v,
        Err(why) => return wrong(why),
    };
    if form(Some(&said)) != due {
        let m = "Dạng của sources.json không phải dạng mà manifest.json nói.";
        return wrong(vec![m.into()]);
    }
    let mut why = record::amiss(&said, m);
    let there = files.get(record::FILE).unwrap_or_default();
    let of = approval.map(|a| a.sources_sha256.as_deref());
    if of.is_some_and(|of| of != Some(sha256_hex(there).as_str())) {
        why.push("Bằng chứng duyệt không phải của nguồn số trong gói này.".into());
    }
    wrong(why)
}

/// Makes the package of `saved`, as of `now`, with who gave its figures in `sources`. Any doubt on
/// the way stops it: there is no partial package.
pub fn package(
    ctx: &Ctx,
    saved: &Saved,
    approval: &Evidence,
    sources: Option<&Value>,
    now: &str,
) -> Result<Package, PackageError> {
    let whole = Model::read(&saved.model)
        .is_ok_and(|m| m.content_hash() == saved.content_hash && m.value() == saved.model);
    if !whole || !approval.is_of(saved) || !go_together(approval, sources) {
        return Err(PackageError::Altered);
    }
    let e = opened(ctx, saved)?.map_err(PackageError::Blocked)?;
    let stem = stem(saved);
    let mut files: Vec<Packed> = Vec::new();
    let mut back = Vec::new();
    for (holds, text, one) in steps(ctx, &e, &stem)? {
        files.push((
            step_name(&stem, &holds),
            Some(holds.clone()),
            text.into_bytes(),
        ));
        back.push((holds, one));
    }
    files.push((PROJECT.into(), None, pretty(saved)));
    files.push((REVIEW.into(), None, pretty(&e.facts())));
    files.push((BOM.into(), None, bom(&e, &stem).into_bytes()));
    if let Some(s) = sources {
        files.push((record::FILE.into(), None, record::bytes(s)));
    }
    let manifest = Manifest {
        format: FORMAT.into(),
        schema_version: form(sources),
        model_schema: SCHEMA.into(),
        label: LABEL.into(),
        statement: STATEMENT.into(),
        project: saved.project.clone(),
        revision: saved.revision.clone(),
        revision_name: saved.name.clone(),
        content_hash: saved.content_hash.clone(),
        approval: approval.clone(),
        unit: "mm".into(),
        angle_unit: "degree".into(),
        axes: axes(),
        parameters: e.values(),
        definitions: definitions(&e, &stem),
        occurrences: occurrences(&e),
        pose: pose(&e),
        assembly: assembly(&e, &stem),
        checks: checks(&e, &back),
        cautions: cautions(&e),
        not_checked: e.not_checked().into_iter().map(String::from).collect(),
        exported_at: now.into(),
        kernel_version: springrep::VERSION.into(),
        kernel_source: springrep::SOURCE.into(),
        length_tolerance_mm: LENGTH_TOLERANCE,
        volume_tolerance_relative: VOLUME_TOLERANCE,
        files: listed(&files),
    };
    let bytes = zipped(&files, &manifest).map_err(|why| {
        PackageError::Archive(
            why.into_iter()
                .map(|m| fault("archive_unreadable", None, m))
                .collect(),
        )
    })?;
    verify(&bytes, ctx).map_err(|e| match e {
        Refused::Canceled => PackageError::Canceled,
        Refused::Faults(all) => PackageError::Archive(all),
    })?;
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
    pub examined: Examined,
    /// Who gave its figures, where it tells of that.
    pub sources: Option<Value>,
}

#[derive(Clone, Debug)]
pub enum Refused {
    Canceled,
    Faults(Vec<Fault>),
}

impl From<Canceled> for Refused {
    fn from(_: Canceled) -> Refused {
        Refused::Canceled
    }
}

/// Whether `bytes` say they are a package of this kind.
pub fn is_package(bytes: &[u8]) -> bool {
    format(bytes).is_some_and(|f| f == FORMAT)
}

/// Opens a package as its receiver would: every file against the manifest, the model against its
/// code, the whole made and measured again, and every STEP file, the table and the manifest held
/// against that. No checksum covers the manifest itself, so what it says is worked out again too.
pub fn verify(bytes: &[u8], ctx: &Ctx) -> Result<Opened, Refused> {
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
        let m = "Không phải gói mô hình tham số đọc được ở đây.";
        return Err(one("format_unknown", Some(MANIFEST), m));
    }
    let saved: Saved = files
        .json(PROJECT)
        .map_err(|why| all("model_invalid", Some(PROJECT), why))?;
    let m = Model::read(&saved.model).map_err(|p| {
        let why = p
            .iter()
            .map(|p| format!("{}: {}", p.path, p.reason))
            .collect();
        all("model_invalid", Some(PROJECT), why)
    })?;
    if m.value() != saved.model {
        let m = "Mô hình trong project.json không ở dạng ghi chuẩn.";
        return Err(one("model_invalid", Some(PROJECT), m));
    }
    let due: Vec<String> = m
        .parts
        .keys()
        .map(|id| holds(id))
        .chain([ASSEMBLY.into()])
        .collect();
    let due: Vec<&str> = due.iter().map(String::as_str).collect();
    let stem = stem(&saved);
    let mut data = DATA.to_vec();
    data.extend((form > 1).then_some(record::FILE));
    let mut wrong = files.amiss(&manifest.files, &due, &data);
    if wrong.is_empty() {
        wrong = Unpacked::misnamed(&manifest.files, &due, &stem);
    }
    if !wrong.is_empty() {
        return Err(all("files_mismatch", None, wrong));
    }
    if m.content_hash() != saved.content_hash
        || manifest.content_hash != saved.content_hash
        || manifest.project != saved.project
        || manifest.revision != saved.revision
        || manifest.revision_name != saved.name
    {
        let m = "Tên hoặc mã nội dung trong manifest.json và project.json không khớp nhau.";
        return Err(one("identity_mismatch", None, m));
    }
    if !manifest.approval.is_of(&saved) {
        let m = "Bằng chứng duyệt trong manifest.json không phải của đúng nội dung này.";
        return Err(one("approval_mismatch", Some(MANIFEST), m));
    }
    let why = match form {
        1 if manifest.approval.sources_sha256.is_none() => Vec::new(),
        1 => vec![fault(
            "sources_mismatch",
            None,
            "Bằng chứng duyệt nêu nguồn số mà gói không có tệp nguồn.",
        )],
        _ => amiss_in(&files, &m, Some(&manifest.approval), form),
    };
    if !why.is_empty() {
        return Err(Refused::Faults(why));
    }
    let e = opened(ctx, &saved)?.map_err(|p| {
        let why = p
            .iter()
            .map(|p| format!("{}: {}", p.path, p.reason))
            .collect();
        all("model_blocked", Some(PROJECT), why)
    })?;
    let mut wrong = Vec::new();
    if !files.says(REVIEW, &e.facts()) {
        let m = "review.json khác kết quả soát lại.";
        wrong.push(fault("review_mismatch", Some(REVIEW), m));
    }
    if files.get(BOM) != Some(bom(&e, &stem).as_bytes()) {
        let m = "bom.csv khác bảng chi tiết soát lại.";
        wrong.push(fault("bom_mismatch", Some(BOM), m));
    }
    let mut back = Vec::new();
    for holds in &due {
        let path = step_name(&stem, holds);
        let text = files.get(&path).unwrap_or_default();
        let read = match holds.strip_prefix("part-") {
            Some(id) => {
                let body = e
                    .part(id)
                    .and_then(|p| p.body.as_deref())
                    .expect("it passes");
                step::verify_part(ctx, text, id, body)
            }
            None => step::verify_assembly(ctx, text, &e, &stem),
        };
        match read {
            Ok(b) => back.push((holds.to_string(), b)),
            Err(Failure::Canceled) => return Err(Refused::Canceled),
            Err(e) => wrong.push(fault("step_mismatch", Some(&path), format!("{path}: {e}."))),
        }
    }
    let said = json!([
        manifest.label,
        manifest.statement,
        manifest.unit,
        manifest.angle_unit,
        manifest.axes,
        manifest.parameters,
        manifest.definitions,
        manifest.occurrences,
        manifest.pose,
        manifest.assembly,
        manifest.checks,
        manifest.cautions,
        manifest.not_checked,
    ]);
    let found = json!([
        LABEL,
        STATEMENT,
        "mm",
        "degree",
        axes(),
        e.values(),
        definitions(&e, &stem),
        occurrences(&e),
        pose(&e),
        assembly(&e, &stem),
        checks(&e, &back),
        cautions(&e),
        e.not_checked(),
    ]);
    let bounds = (
        manifest.length_tolerance_mm,
        manifest.volume_tolerance_relative,
    );
    if !alike(&said, &found) || bounds != (LENGTH_TOLERANCE, VOLUME_TOLERANCE) {
        let m = "manifest.json khác kết quả soát lại.";
        wrong.push(fault("manifest_mismatch", Some(MANIFEST), m));
    }
    if wrong.is_empty() {
        Ok(Opened {
            manifest,
            saved,
            read_back: back,
            examined: e,
            sources: files.json(record::FILE).ok(),
        })
    } else {
        Err(Refused::Faults(wrong))
    }
}
