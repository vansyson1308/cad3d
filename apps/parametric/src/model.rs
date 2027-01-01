//! The declared model, `hsa.parametric-model/v1`: parameters, parts made of sketches and features,
//! and where each part stands. Everything has an id of its own, and nothing is told by its place in
//! a list. This reads the JSON strictly, with every problem told by its place, and writes it back in
//! one form, so that one model has one code.

use std::collections::{BTreeMap, BTreeSet};

use lightdock::spec::sha256_hex;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use serde_json::{Map, Value, json};

use crate::expr::{self, Expr, Kind, number};
use crate::motion::Motion;
use crate::problem::Problem;
use crate::requirements::Requirements;
use crate::target::Target;

pub const SCHEMA: &str = "hsa.parametric-model/v1";
/// The blocks a model may have beside its shapes, each with a schema and a version of its own. A
/// model without them reads, writes and is coded as it was before there were any.
pub const EXTENSIONS: [&str; 3] = ["motion", "requirements", "target"];

/// The most a model may have of each thing.
pub const MAX_PARAMETERS: usize = 100;
pub const MAX_PARTS: usize = 24;
pub const MAX_PROFILES: usize = 64;
pub const MAX_LOOPS: usize = 64;
pub const MAX_SEGMENTS: usize = 256;
pub const MAX_FEATURES: usize = 64;
pub const MAX_OCCURRENCES: usize = 64;
pub const MAX_MOVES: usize = 8;
/// Nodes of all expressions together.
pub const MAX_NODES: usize = 20_000;
/// The longest a model may be in its written form, in bytes.
pub const MAX_BYTES: usize = 256 * 1024;
/// The most problems told at once.
pub const MAX_PROBLEMS: usize = 32;
const MAX_TITLE: usize = 120;
/// The most placed parts one list names.
pub const MAX_NAMED: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub parameters: BTreeMap<String, Parameter>,
    pub parts: BTreeMap<String, PartDef>,
    pub occurrences: BTreeMap<String, Occurrence>,
    /// How the placed parts are joined and driven.
    pub motion: Option<Motion>,
    /// What its shapes are for, as far as it was said.
    pub requirements: Option<Requirements>,
    /// Where a tool is wanted for every angle of a turn. Nothing that is made of the model, and
    /// nothing that solves its motion, reads it: it is only held against what came out.
    pub target: Option<Target>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    pub title: Option<String>,
    pub kind: Kind,
    pub value: Expr,
    /// Its bounds, in the unit of its kind.
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartDef {
    pub title: Option<String>,
    /// Grams per cubic centimetre, where the user gave it.
    pub density: Option<f64>,
    pub profiles: BTreeMap<String, Sketch>,
    pub features: BTreeMap<String, Feature>,
    /// The feature that is the finished part.
    pub body: String,
}

/// Closed loops on a plane. The one round most room is the outline and the others are holes in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sketch {
    pub title: Option<String>,
    pub plane: Plane,
    pub loops: BTreeMap<String, Loop>,
}

/// A plane of a part: where its own (0, 0) is, which way it faces, and which way its x runs. Its y
/// is normal × x.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub origin: [Expr; 3],
    pub normal: [Expr; 3],
    pub x: [Expr; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Loop {
    Circle {
        center: [Expr; 2],
        diameter: Expr,
    },
    /// Corners in order, the last joined to the first.
    Polygon(Vec<[Expr; 2]>),
    /// A run of lines and arcs that must end where it started.
    Path {
        start: [Expr; 2],
        segments: Vec<Segment>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Line([Expr; 2]),
    /// Round `center` from where the last ended, by `turn` degrees, counter-clockwise above zero.
    Turn {
        center: [Expr; 2],
        turn: Expr,
    },
    Through {
        through: [Expr; 2],
        to: [Expr; 2],
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub title: Option<String>,
    pub op: FeatureOp,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FeatureOp {
    /// A profile drawn along its plane's normal, between two heights over the plane.
    Extrude {
        profile: String,
        from: Expr,
        to: Expr,
    },
    /// A profile turned about a line of its plane.
    Revolve {
        profile: String,
        origin: [Expr; 2],
        direction: [Expr; 2],
        angle: Expr,
    },
    Cut {
        from: String,
        tools: Vec<String>,
    },
    Union(Vec<String>),
    /// Copies of a feature, turned about an axis of the part.
    CircularPattern {
        of: String,
        turns: Turns,
    },
}

/// Copies about an axis: number k, from 1, is turned by `start` + (k − 1) × `step`.
#[derive(Clone, Debug, PartialEq)]
pub struct Turns {
    pub origin: [Expr; 3],
    pub direction: [Expr; 3],
    pub count: Expr,
    pub step: Expr,
    pub start: Expr,
    /// The numbers left out.
    pub skip: Vec<u32>,
}

/// One step of putting a part in its place, in the axes of the assembly.
#[derive(Clone, Debug, PartialEq)]
pub enum Move {
    Rotate {
        axis: [Expr; 3],
        angle: Expr,
        through: [Expr; 3],
    },
    Translate([Expr; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    pub title: Option<String>,
    pub part: String,
    /// Done first to last.
    pub place: Vec<Move>,
    /// Copies of the part so placed.
    pub pattern: Option<Turns>,
}

impl FeatureOp {
    pub fn name(&self) -> &'static str {
        match self {
            FeatureOp::Extrude { .. } => "extrude",
            FeatureOp::Revolve { .. } => "revolve",
            FeatureOp::Cut { .. } => "cut",
            FeatureOp::Union(_) => "union",
            FeatureOp::CircularPattern { .. } => "circular_pattern",
        }
    }

    /// The features it is made of, each with the field that names it.
    pub fn needs(&self) -> Vec<(String, &str)> {
        let list = |field: &str, all: &'_ [String]| -> Vec<String> {
            (0..all.len()).map(|k| format!("{field}.{k}")).collect()
        };
        match self {
            FeatureOp::Extrude { .. } | FeatureOp::Revolve { .. } => Vec::new(),
            FeatureOp::Cut { from, tools } => std::iter::once("from".to_string())
                .chain(list("tools", tools))
                .zip(std::iter::once(from).chain(tools).map(String::as_str))
                .collect(),
            FeatureOp::Union(of) => list("of", of)
                .into_iter()
                .zip(of.iter().map(String::as_str))
                .collect(),
            FeatureOp::CircularPattern { of, .. } => vec![("of".into(), of)],
        }
    }

    pub fn profile(&self) -> Option<&str> {
        match self {
            FeatureOp::Extrude { profile, .. } | FeatureOp::Revolve { profile, .. } => {
                Some(profile)
            }
            _ => None,
        }
    }
}

pub(crate) fn zero() -> Expr {
    Expr::Number(0.0)
}

pub(crate) fn way(x: f64, y: f64, z: f64) -> [Expr; 3] {
    [x, y, z].map(Expr::Number)
}

impl Default for Plane {
    fn default() -> Plane {
        Plane {
            origin: way(0.0, 0.0, 0.0),
            normal: way(0.0, 0.0, 1.0),
            x: way(1.0, 0.0, 0.0),
        }
    }
}

/// Reads JSON and keeps every problem it meets.
pub(crate) struct Reader {
    problems: Vec<Problem>,
    nodes: usize,
}

pub(crate) type Fields<'a> = &'a Map<String, Value>;

impl Reader {
    pub(crate) fn new() -> Reader {
        Reader {
            problems: Vec::new(),
            nodes: 0,
        }
    }

    /// What was read, where nothing was wrong with it.
    pub(crate) fn done<T>(mut self, found: Option<T>) -> Result<T, Vec<Problem>> {
        match found {
            Some(t) if self.problems.is_empty() => Ok(t),
            _ => {
                self.problems.truncate(MAX_PROBLEMS);
                Err(self.problems)
            }
        }
    }

    pub(crate) fn tell(&mut self, p: Problem) {
        self.problems.push(p);
    }

    pub(crate) fn no(&mut self, code: &'static str, path: &str, reason: String, remedy: &str) {
        self.problems.push(Problem::new(code, path, reason, remedy));
    }

    /// The object at `path`, which has no field but `known`.
    pub(crate) fn object<'a>(
        &mut self,
        v: &'a Value,
        path: &str,
        known: &[&str],
    ) -> Option<Fields<'a>> {
        let Some(o) = v.as_object() else {
            let m = format!("Cần một đối tượng JSON có {}.", known.join(", "));
            self.no(
                "type_wrong",
                path,
                m,
                "Gửi đối tượng, không phải giá trị trần.",
            );
            return None;
        };
        for k in o.keys().filter(|k| !known.contains(&k.as_str())) {
            let m = format!("Không có trường “{k}” ở đây.");
            let fix = format!("Các trường dùng được: {}.", known.join(", "));
            self.no("field_unknown", &join(path, k), m, &fix);
        }
        Some(o)
    }

    pub(crate) fn field<'a>(&mut self, o: Fields<'a>, path: &str, name: &str) -> Option<&'a Value> {
        let found = o.get(name);
        if found.is_none() {
            let m = format!("Thiếu trường “{name}”.");
            self.no("field_missing", &join(path, name), m, "Bổ sung trường này.");
        }
        found
    }

    pub(crate) fn expr(&mut self, v: &Value, path: &str) -> Option<Expr> {
        if self.nodes > MAX_NODES {
            return None;
        }
        match expr::read(v, path, &mut self.nodes) {
            Ok(_) if self.nodes > MAX_NODES => {
                let m = format!("Mô hình có quá {MAX_NODES} giá trị.");
                self.no(
                    "limit_exceeded",
                    path,
                    m,
                    "Dùng pattern thay cho nhiều hình chép tay.",
                );
                None
            }
            Ok(e) => Some(e),
            Err(p) => {
                self.problems.push(*p);
                None
            }
        }
    }

    pub(crate) fn expr_field(&mut self, o: Fields, path: &str, name: &str) -> Option<Expr> {
        let v = self.field(o, path, name)?;
        self.expr(v, &join(path, name))
    }

    /// The figure `name`, or `otherwise` where it is left out.
    pub(crate) fn expr_or(
        &mut self,
        o: Fields,
        path: &str,
        name: &str,
        otherwise: f64,
    ) -> Option<Expr> {
        match o.get(name) {
            Some(v) => self.expr(v, &join(path, name)),
            None => Some(Expr::Number(otherwise)),
        }
    }

    pub(crate) fn point<const N: usize>(&mut self, v: &Value, path: &str) -> Option<[Expr; N]> {
        let Some(a) = v.as_array().filter(|a| a.len() == N) else {
            let m = format!("Cần mảng {N} tọa độ, nhận {}.", kind_of(v));
            let fix = if N == 2 {
                "Ví dụ [10, {\"param\": \"y\"}]."
            } else {
                "Ví dụ [0, 0, 8]."
            };
            self.no("type_wrong", path, m, fix);
            return None;
        };
        let all: Vec<Option<Expr>> = a
            .iter()
            .enumerate()
            .map(|(k, v)| self.expr(v, &join(path, &k.to_string())))
            .collect();
        let all: Option<Vec<Expr>> = all.into_iter().collect();
        all?.try_into().ok()
    }

    pub(crate) fn point_field<const N: usize>(
        &mut self,
        o: Fields,
        path: &str,
        name: &str,
    ) -> Option<[Expr; N]> {
        let v = self.field(o, path, name)?;
        self.point(v, &join(path, name))
    }

    pub(crate) fn point_or<const N: usize>(
        &mut self,
        o: Fields,
        path: &str,
        name: &str,
        otherwise: [Expr; N],
    ) -> Option<[Expr; N]> {
        match o.get(name) {
            Some(v) => self.point(v, &join(path, name)),
            None => Some(otherwise),
        }
    }

    /// Whether a block says it is of the schema `name`, the only one read here.
    pub(crate) fn versioned(&mut self, o: Fields, path: &str, name: &str) -> Option<()> {
        if o.get("schema").and_then(Value::as_str) == Some(name) {
            return Some(());
        }
        let m = format!("Khối “{path}” phải ghi \"schema\": \"{name}\".");
        let fix = "Ghi đúng tên và phiên bản schema. Phiên bản khác không được đọc thử.";
        self.no("schema_unsupported", &join(path, "schema"), m, fix);
        None
    }

    /// A list of the ids of placed parts, each once.
    pub(crate) fn placed_list(&mut self, o: Fields, path: &str, name: &str) -> Option<Vec<String>> {
        let at = join(path, name);
        let v = self.field(o, path, name)?;
        let list: Option<Vec<String>> = v
            .as_array()
            .filter(|a| (1..=MAX_NAMED).contains(&a.len()))
            .and_then(|a| a.iter().map(|v| v.as_str().map(String::from)).collect());
        let Some(list) = list else {
            let m = format!("“{name}” cần mảng từ 1 đến {MAX_NAMED} ID của chi tiết được đặt.");
            let fix = "Ví dụ [\"khung\"]; bản sao của pattern có tên dạng chot.2.";
            self.no("type_wrong", &at, m, fix);
            return None;
        };
        for (k, id) in list.iter().enumerate() {
            if list[..k].contains(id) {
                let m = format!("“{}” có mặt hai lần.", cad3d_model::names::one_line(id));
                let at = join(&at, &k.to_string());
                self.no("reference_repeated", &at, m, "Bỏ lần lặp.");
            }
        }
        Some(list)
    }

    pub(crate) fn text(&mut self, o: Fields, path: &str, name: &str) -> Option<String> {
        let v = self.field(o, path, name)?;
        if v.is_string() {
            return v.as_str().map(String::from);
        }
        let m = format!("“{name}” cần một chuỗi, nhận {}.", kind_of(v));
        self.no(
            "type_wrong",
            &join(path, name),
            m,
            "Gửi chuỗi trong ngoặc kép.",
        );
        None
    }

    pub(crate) fn title(&mut self, o: Fields, path: &str) -> Option<String> {
        o.get("title")?;
        let t = cad3d_model::names::one_line(&self.text(o, path, "title")?);
        if t.chars().count() > MAX_TITLE {
            let m = format!("Tên hiển thị dài quá {MAX_TITLE} ký tự.");
            self.no("limit_exceeded", &join(path, "title"), m, "Rút ngắn tên.");
        }
        (!t.is_empty()).then_some(t)
    }

    /// The things of the object `name`, each under its id.
    pub(crate) fn each<T>(
        &mut self,
        o: Fields,
        path: &str,
        name: &str,
        most: usize,
        one: impl Fn(&mut Reader, &Value, &str) -> Option<T>,
    ) -> Option<BTreeMap<String, T>> {
        let at = join(path, name);
        let v = self.field(o, path, name)?;
        let Some(all) = v.as_object() else {
            let m = format!("“{name}” cần đối tượng có khóa là ID, nhận {}.", kind_of(v));
            self.no(
                "type_wrong",
                &at,
                m,
                "Ví dụ {\"id_1\": {…}, \"id_2\": {…}}.",
            );
            return None;
        };
        if all.len() > most {
            let m = format!("Có {} mục trong {name}, tối đa {most}.", all.len());
            self.no("limit_exceeded", &at, m, "Bớt mục, hoặc dùng pattern.");
            return None;
        }
        let mut out = BTreeMap::new();
        let mut whole = true;
        for (id, v) in all {
            let at = join(&at, id);
            if !is_id(id) {
                let m = format!("ID “{}” không hợp lệ.", cad3d_model::names::one_line(id));
                let fix =
                    "Bắt đầu bằng chữ cái không dấu, sau đó chữ, số, _ hoặc -, tối đa 40 ký tự.";
                self.no("id_invalid", &at, m, fix);
                whole = false;
                continue;
            }
            match one(self, v, &at) {
                Some(t) => {
                    out.insert(id.clone(), t);
                }
                None => whole = false,
            }
        }
        whole.then_some(out)
    }

    /// Ids that name files, which some systems tell apart by more than the case of their letters.
    pub(crate) fn apart(&mut self, at: &str, ids: Vec<&String>) {
        let mut seen: BTreeMap<String, &String> = BTreeMap::new();
        for id in ids {
            if let Some(first) = seen.insert(id.to_lowercase(), id) {
                let m = format!("“{id}” và “{first}” chỉ khác nhau chữ hoa chữ thường.");
                self.no(
                    "id_taken",
                    &join(at, id),
                    m,
                    "Đặt ID khác hẳn cho một trong hai.",
                );
            }
        }
    }

    pub(crate) fn references(
        &mut self,
        o: Fields,
        path: &str,
        name: &str,
        least: usize,
    ) -> Option<Vec<String>> {
        let at = join(path, name);
        let v = self.field(o, path, name)?;
        let list: Option<Vec<String>> = v
            .as_array()
            .and_then(|a| a.iter().map(|v| v.as_str().map(String::from)).collect());
        let Some(list) = list.filter(|l| (least..=MAX_FEATURES).contains(&l.len())) else {
            let m = format!("“{name}” cần mảng từ {least} đến {MAX_FEATURES} ID của feature.");
            self.no("type_wrong", &at, m, "Ví dụ [\"lo_tam\", \"vong_lo\"].");
            return None;
        };
        for (k, id) in list.iter().enumerate() {
            if list[..k].contains(id) {
                let m = format!("“{id}” có mặt hai lần.");
                self.no(
                    "reference_repeated",
                    &join(&at, &k.to_string()),
                    m,
                    "Bỏ lần lặp.",
                );
            }
        }
        Some(list)
    }

    fn parameter(&mut self, v: &Value, path: &str) -> Option<Parameter> {
        let o = self.object(v, path, &["title", "kind", "value", "min", "max"])?;
        let title = self.title(o, path);
        let kind = self.text(o, path, "kind").and_then(|k| {
            let found = Kind::ALL.into_iter().find(|x| x.name() == k);
            if found.is_none() {
                let m = format!("Không có loại tham số “{k}”.");
                let fix = "Dùng length (mm), angle (độ), count (số nguyên từ 0) hoặc number.";
                self.no("type_wrong", &join(path, "kind"), m, fix);
            }
            found
        });
        let value = self.expr_field(o, path, "value");
        let mut bound = |name: &str| -> Option<Option<f64>> {
            let Some(v) = o.get(name) else {
                return Some(None);
            };
            match v.as_f64().filter(|n| n.is_finite()) {
                Some(n) => Some(Some(n + 0.0)),
                None => {
                    let m = format!("“{name}” cần một số hữu hạn.");
                    self.no(
                        "type_wrong",
                        &join(path, name),
                        m,
                        "Biên không nhận biểu thức.",
                    );
                    None
                }
            }
        };
        let (min, max) = (bound("min")?, bound("max")?);
        Some(Parameter {
            title,
            kind: kind?,
            value: value?,
            min,
            max,
        })
    }

    fn sketch(&mut self, v: &Value, path: &str) -> Option<Sketch> {
        let o = self.object(v, path, &["title", "plane", "loops"])?;
        let title = self.title(o, path);
        let plane = match o.get("plane") {
            None => Some(Plane::default()),
            Some(v) => self.plane(v, &join(path, "plane")),
        };
        let loops = self.each(o, path, "loops", MAX_LOOPS, Reader::outline);
        if loops.as_ref().is_some_and(BTreeMap::is_empty) {
            let m = "Biên dạng chưa có vòng kín nào.".to_string();
            self.no(
                "field_missing",
                &join(path, "loops"),
                m,
                "Thêm ít nhất một vòng.",
            );
        }
        Some(Sketch {
            title,
            plane: plane?,
            loops: loops?,
        })
    }

    fn plane(&mut self, v: &Value, path: &str) -> Option<Plane> {
        let o = self.object(v, path, &["origin", "normal", "x"])?;
        let otherwise = Plane::default();
        let origin = self.point_or(o, path, "origin", otherwise.origin);
        let normal = self.point_or(o, path, "normal", otherwise.normal);
        let x = self.point_or(o, path, "x", otherwise.x);
        Some(Plane {
            origin: origin?,
            normal: normal?,
            x: x?,
        })
    }

    /// The one field of an object that says what it is.
    pub(crate) fn one_of<'a>(
        &mut self,
        v: &'a Value,
        path: &str,
        known: &[&'static str],
    ) -> Option<(&'static str, &'a Value)> {
        let one = v.as_object().filter(|o| o.len() == 1).and_then(|o| {
            let (k, v) = o.iter().next()?;
            Some((*known.iter().find(|n| *n == k)?, v))
        });
        if one.is_none() {
            let m = format!(
                "Cần đối tượng có đúng một trong các khóa {}.",
                known.join(", ")
            );
            let fix = format!("Ví dụ {{\"{}\": …}}.", known[0]);
            self.no("type_wrong", path, m, &fix);
        }
        one
    }

    fn outline(&mut self, v: &Value, path: &str) -> Option<Loop> {
        let (is, of) = self.one_of(v, path, &["circle", "polygon", "path"])?;
        let at = join(path, is);
        match is {
            "circle" => {
                let o = self.object(of, &at, &["center", "diameter"])?;
                let center = self.point_or(o, &at, "center", [zero(), zero()]);
                let diameter = self.expr_field(o, &at, "diameter");
                Some(Loop::Circle {
                    center: center?,
                    diameter: diameter?,
                })
            }
            "polygon" => {
                let all = self.list(of, &at, 3, "đỉnh")?;
                let all: Vec<Option<[Expr; 2]>> = all
                    .iter()
                    .enumerate()
                    .map(|(k, v)| self.point(v, &join(&at, &k.to_string())))
                    .collect();
                all.into_iter().collect::<Option<_>>().map(Loop::Polygon)
            }
            _ => {
                let o = self.object(of, &at, &["start", "segments"])?;
                let start = self.point_field(o, &at, "start");
                let v = self.field(o, &at, "segments")?;
                let at = join(&at, "segments");
                let all = self.list(v, &at, 1, "đoạn")?;
                let all: Vec<Option<Segment>> = all
                    .iter()
                    .enumerate()
                    .map(|(k, v)| self.segment(v, &join(&at, &k.to_string())))
                    .collect();
                let segments = all.into_iter().collect::<Option<_>>();
                Some(Loop::Path {
                    start: start?,
                    segments: segments?,
                })
            }
        }
    }

    fn list<'a>(
        &mut self,
        v: &'a Value,
        path: &str,
        least: usize,
        what: &str,
    ) -> Option<&'a Vec<Value>> {
        let all = v
            .as_array()
            .filter(|a| (least..=MAX_SEGMENTS).contains(&a.len()));
        if all.is_none() {
            let m = format!("Cần mảng từ {least} đến {MAX_SEGMENTS} {what}.");
            let code = match v.as_array() {
                Some(a) if a.len() > MAX_SEGMENTS => "limit_exceeded",
                _ => "type_wrong",
            };
            self.no(code, path, m, "Kiểm số phần tử của mảng.");
        }
        all
    }

    fn segment(&mut self, v: &Value, path: &str) -> Option<Segment> {
        let (is, of) = self.one_of(v, path, &["line", "arc"])?;
        let at = join(path, is);
        if is == "line" {
            return self.point(of, &at).map(Segment::Line);
        }
        let through = of.get("through").is_some() || of.get("to").is_some();
        if through {
            let o = self.object(of, &at, &["through", "to"])?;
            let (through, to) = (
                self.point_field(o, &at, "through"),
                self.point_field(o, &at, "to"),
            );
            return Some(Segment::Through {
                through: through?,
                to: to?,
            });
        }
        let o = self.object(of, &at, &["center", "turn"])?;
        let (center, turn) = (
            self.point_field(o, &at, "center"),
            self.expr_field(o, &at, "turn"),
        );
        Some(Segment::Turn {
            center: center?,
            turn: turn?,
        })
    }

    fn part(&mut self, v: &Value, path: &str) -> Option<PartDef> {
        let known = ["title", "density", "profiles", "features", "body"];
        let o = self.object(v, path, &known)?;
        let title = self.title(o, path);
        let density = o.get("density").and_then(|v| {
            let n = v.as_f64().filter(|n| *n > 0.0 && *n <= 30.0);
            if n.is_none() {
                let m = "Khối lượng riêng cần một số trên 0 và không quá 30 g/cm³.".to_string();
                let fix = "Chỉ ghi khi người dùng cho biết; không có thì bỏ trường này.";
                self.no("out_of_range", &join(path, "density"), m, fix);
            }
            n
        });
        let profiles = self.each(o, path, "profiles", MAX_PROFILES, Reader::sketch);
        let features = self.each(o, path, "features", MAX_FEATURES, Reader::feature);
        let body = self.text(o, path, "body");
        Some(PartDef {
            title,
            density,
            profiles: profiles?,
            features: features?,
            body: body?,
        })
    }

    fn feature(&mut self, v: &Value, path: &str) -> Option<Feature> {
        let op = v.get("op").and_then(Value::as_str);
        let known: &[&str] = match op {
            Some("extrude") => &["op", "title", "profile", "from", "to"],
            Some("revolve") => &["op", "title", "profile", "axis", "angle"],
            Some("cut") => &["op", "title", "from", "tools"],
            Some("union") => &["op", "title", "of"],
            Some("circular_pattern") => &[
                "op", "title", "of", "axis", "count", "step", "start", "skip",
            ],
            _ => {
                let m = match op {
                    Some(op) => {
                        format!("Không có phép dựng “{}”.", cad3d_model::names::one_line(op))
                    }
                    None => "Feature cần trường “op”.".into(),
                };
                let fix = "Dùng extrude, revolve, cut, union hoặc circular_pattern.";
                self.no("type_wrong", &join(path, "op"), m, fix);
                return None;
            }
        };
        let o = self.object(v, path, known)?;
        let title = self.title(o, path);
        let op = match op? {
            "extrude" => {
                let profile = self.text(o, path, "profile");
                let from = self.expr_or(o, path, "from", 0.0);
                let to = self.expr_field(o, path, "to");
                FeatureOp::Extrude {
                    profile: profile?,
                    from: from?,
                    to: to?,
                }
            }
            "revolve" => {
                let profile = self.text(o, path, "profile");
                let angle = self.expr_or(o, path, "angle", 360.0);
                let axis = self.field(o, path, "axis")?;
                let at = join(path, "axis");
                let a = self.object(axis, &at, &["origin", "direction"])?;
                let origin = self.point_or(a, &at, "origin", [zero(), zero()]);
                let direction = self.point_field(a, &at, "direction");
                FeatureOp::Revolve {
                    profile: profile?,
                    origin: origin?,
                    direction: direction?,
                    angle: angle?,
                }
            }
            "cut" => {
                let from = self.text(o, path, "from");
                let tools = self.references(o, path, "tools", 1);
                FeatureOp::Cut {
                    from: from?,
                    tools: tools?,
                }
            }
            "union" => FeatureOp::Union(self.references(o, path, "of", 1)?),
            _ => {
                let of = self.text(o, path, "of");
                let turns = self.turns(o, path);
                FeatureOp::CircularPattern {
                    of: of?,
                    turns: turns?,
                }
            }
        };
        Some(Feature { title, op })
    }

    fn turns(&mut self, o: Fields, path: &str) -> Option<Turns> {
        let count = self.expr_field(o, path, "count");
        let step = self.expr_field(o, path, "step");
        let start = self.expr_or(o, path, "start", 0.0);
        let mut skip = Vec::new();
        if let Some(v) = o.get("skip") {
            let list: Option<Vec<u32>> = v.as_array().and_then(|a| {
                let one = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
                a.iter().map(one).collect()
            });
            match list {
                Some(l) => skip = l,
                None => {
                    let m = "“skip” cần mảng số thứ tự từ 1.".to_string();
                    self.no("type_wrong", &join(path, "skip"), m, "Ví dụ [2, 5].");
                }
            }
            skip.sort_unstable();
            skip.dedup();
        }
        let axis = self.field(o, path, "axis")?;
        let at = join(path, "axis");
        let a = self.object(axis, &at, &["origin", "direction"])?;
        let origin = self.point_or(a, &at, "origin", way(0.0, 0.0, 0.0));
        let direction = self.point_or(a, &at, "direction", way(0.0, 0.0, 1.0));
        Some(Turns {
            origin: origin?,
            direction: direction?,
            count: count?,
            step: step?,
            start: start?,
            skip,
        })
    }

    fn occurrence(&mut self, v: &Value, path: &str) -> Option<Occurrence> {
        let o = self.object(v, path, &["title", "part", "place", "pattern"])?;
        let title = self.title(o, path);
        let part = self.text(o, path, "part");
        let at = join(path, "place");
        let place = match o.get("place") {
            None => Some(Vec::new()),
            Some(v) => match v.as_array().filter(|a| a.len() <= MAX_MOVES) {
                Some(all) => {
                    let all: Vec<Option<Move>> = all
                        .iter()
                        .enumerate()
                        .map(|(k, v)| self.step(v, &join(&at, &k.to_string())))
                        .collect();
                    all.into_iter().collect()
                }
                None => {
                    let m = format!("“place” cần mảng không quá {MAX_MOVES} bước đặt.");
                    let fix = "Ví dụ [{\"rotate\": {\"axis\": [0,0,1], \"angle\": 90}}, {\"translate\": [10,0,0]}].";
                    self.no("type_wrong", &at, m, fix);
                    None
                }
            },
        };
        let pattern = match o.get("pattern") {
            None => Some(None),
            Some(v) => {
                let at = join(path, "pattern");
                let p = self.object(v, &at, &["axis", "count", "step", "start", "skip"])?;
                self.turns(p, &at).map(Some)
            }
        };
        Some(Occurrence {
            title,
            part: part?,
            place: place?,
            pattern: pattern?,
        })
    }

    fn step(&mut self, v: &Value, path: &str) -> Option<Move> {
        let (is, of) = self.one_of(v, path, &["rotate", "translate"])?;
        let at = join(path, is);
        if is == "translate" {
            return self.point(of, &at).map(Move::Translate);
        }
        let o = self.object(of, &at, &["axis", "angle", "through"])?;
        let axis = self.point_field(o, &at, "axis");
        let angle = self.expr_field(o, &at, "angle");
        let through = self.point_or(o, &at, "through", way(0.0, 0.0, 0.0));
        Some(Move::Rotate {
            axis: axis?,
            angle: angle?,
            through: through?,
        })
    }
}

pub fn join(path: &str, step: &str) -> String {
    if path.is_empty() {
        step.into()
    } else {
        format!("{path}.{step}")
    }
}

pub fn is_id(id: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    (1..=40).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_alphabetic())
        && id.chars().all(word)
}

pub(crate) fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "true hoặc false",
        Value::Number(_) => "một số",
        Value::String(_) => "một chuỗi",
        Value::Array(_) => "một mảng",
        Value::Object(_) => "một đối tượng",
    }
}

fn list<T>(all: &[T], one: impl Fn(&T) -> Value) -> Value {
    all.iter().map(one).collect()
}

pub(crate) fn point<const N: usize>(p: &[Expr; N]) -> Value {
    list(p, Expr::value)
}

/// An object under way, in which what is left out has the value it has when left out.
pub(crate) struct Out(Map<String, Value>);

impl Out {
    pub(crate) fn new() -> Out {
        Out(Map::new())
    }

    pub(crate) fn put(mut self, name: &str, v: Value) -> Out {
        self.0.insert(name.into(), v);
        self
    }

    pub(crate) fn may(self, name: &str, v: Option<Value>) -> Out {
        match v {
            Some(v) => self.put(name, v),
            None => self,
        }
    }

    pub(crate) fn title(self, t: &Option<String>) -> Out {
        self.may("title", t.as_ref().map(|t| json!(t)))
    }

    pub(crate) fn turns(self, t: &Turns) -> Out {
        let axis = Out::new()
            .may(
                "origin",
                (t.origin != way(0.0, 0.0, 0.0)).then(|| point(&t.origin)),
            )
            .put("direction", point(&t.direction));
        self.put("axis", axis.done())
            .put("count", t.count.value())
            .put("step", t.step.value())
            .may("start", (!t.start.is(0.0)).then(|| t.start.value()))
            .may("skip", (!t.skip.is_empty()).then(|| json!(t.skip)))
    }

    pub(crate) fn done(self) -> Value {
        Value::Object(self.0)
    }
}

pub(crate) fn each<T>(all: &BTreeMap<String, T>, one: impl Fn(&T) -> Value) -> Value {
    Value::Object(all.iter().map(|(id, t)| (id.clone(), one(t))).collect())
}

impl Parameter {
    fn value(&self) -> Value {
        Out::new()
            .title(&self.title)
            .put("kind", json!(self.kind.name()))
            .put("value", self.value.value())
            .may("min", self.min.map(number))
            .may("max", self.max.map(number))
            .done()
    }
}

impl Sketch {
    fn value(&self) -> Value {
        let (p, plain) = (&self.plane, Plane::default());
        let plane = Out::new()
            .may(
                "origin",
                (p.origin != plain.origin).then(|| point(&p.origin)),
            )
            .may(
                "normal",
                (p.normal != plain.normal).then(|| point(&p.normal)),
            )
            .may("x", (p.x != plain.x).then(|| point(&p.x)));
        Out::new()
            .title(&self.title)
            .may("plane", (*p != plain).then(|| plane.done()))
            .put("loops", each(&self.loops, Loop::value))
            .done()
    }
}

impl Turns {
    fn expressions(&self) -> impl Iterator<Item = &Expr> {
        let ends = [&self.count, &self.step, &self.start];
        self.origin.iter().chain(&self.direction).chain(ends)
    }
}

impl Loop {
    fn value(&self) -> Value {
        match self {
            Loop::Circle { center, diameter } => {
                json!({ "circle": { "center": point(center), "diameter": diameter.value() } })
            }
            Loop::Polygon(all) => json!({ "polygon": list(all, point) }),
            Loop::Path { start, segments } => {
                let one = |s: &Segment| match s {
                    Segment::Line(to) => json!({ "line": point(to) }),
                    Segment::Turn { center, turn } => {
                        json!({ "arc": { "center": point(center), "turn": turn.value() } })
                    }
                    Segment::Through { through, to } => {
                        json!({ "arc": { "through": point(through), "to": point(to) } })
                    }
                };
                json!({ "path": { "start": point(start), "segments": list(segments, one) } })
            }
        }
    }
}

impl Feature {
    fn value(&self) -> Value {
        let out = Out::new()
            .title(&self.title)
            .put("op", json!(self.op.name()));
        match &self.op {
            FeatureOp::Extrude { profile, from, to } => out
                .put("profile", json!(profile))
                .may("from", (!from.is(0.0)).then(|| from.value()))
                .put("to", to.value()),
            FeatureOp::Revolve {
                profile,
                origin,
                direction,
                angle,
            } => {
                let axis = Out::new()
                    .may(
                        "origin",
                        (*origin != [zero(), zero()]).then(|| point(origin)),
                    )
                    .put("direction", point(direction));
                out.put("profile", json!(profile))
                    .put("axis", axis.done())
                    .may("angle", (!angle.is(360.0)).then(|| angle.value()))
            }
            FeatureOp::Cut { from, tools } => {
                out.put("from", json!(from)).put("tools", json!(tools))
            }
            FeatureOp::Union(of) => out.put("of", json!(of)),
            FeatureOp::CircularPattern { of, turns } => out.put("of", json!(of)).turns(turns),
        }
        .done()
    }
}

impl PartDef {
    fn value(&self) -> Value {
        Out::new()
            .title(&self.title)
            .may("density", self.density.map(number))
            .put("profiles", each(&self.profiles, Sketch::value))
            .put("features", each(&self.features, Feature::value))
            .put("body", json!(self.body))
            .done()
    }
}

impl Occurrence {
    fn value(&self) -> Value {
        let one = |m: &Move| match m {
            Move::Translate(by) => json!({ "translate": point(by) }),
            Move::Rotate {
                axis,
                angle,
                through,
            } => {
                let turn = Out::new()
                    .put("axis", point(axis))
                    .put("angle", angle.value())
                    .may(
                        "through",
                        (*through != way(0.0, 0.0, 0.0)).then(|| point(through)),
                    );
                json!({ "rotate": turn.done() })
            }
        };
        Out::new()
            .title(&self.title)
            .put("part", json!(self.part))
            .may(
                "place",
                (!self.place.is_empty()).then(|| list(&self.place, one)),
            )
            .may(
                "pattern",
                self.pattern.as_ref().map(|p| Out::new().turns(p).done()),
            )
            .done()
    }
}

impl Model {
    /// Reads a model as strictly as it is described, with every problem found. References and units
    /// are looked at by [`crate::resolve::resolve`].
    pub fn read(v: &Value) -> Result<Model, Vec<Problem>> {
        let mut r = Reader::new();
        let model = r.model(v);
        let long = model.as_ref().map_or(0, |m| m.value().to_string().len());
        if long > MAX_BYTES {
            let m = format!("Mô hình dài {long} byte, tối đa {MAX_BYTES}.");
            let fix = "Dùng pattern hoặc tham số thay cho chép lại, hoặc tách thành nhiều dự án.";
            r.no("limit_exceeded", "", m, fix);
        }
        r.done(model)
    }

    /// The model in its one written form: ids in order, whole numbers without a point, and whatever
    /// has the value it has when left out, left out.
    pub fn value(&self) -> Value {
        Out::new()
            .put("schema", json!(SCHEMA))
            .put("parameters", each(&self.parameters, Parameter::value))
            .put("parts", each(&self.parts, PartDef::value))
            .put("occurrences", each(&self.occurrences, Occurrence::value))
            .may("motion", self.motion.as_ref().map(Motion::value))
            .may(
                "requirements",
                self.requirements.as_ref().map(Requirements::value),
            )
            .may("target", self.target.as_ref().map(Target::value))
            .done()
    }

    /// The model without what is said beside its shapes: what is made of it is the same for all
    /// models of one such code.
    pub fn shapes(&self) -> Model {
        Model {
            motion: None,
            requirements: None,
            target: None,
            ..self.clone()
        }
    }

    /// A code of all that what is found of its way depends on: the model without what is asked of its
    /// parts. The target stays in it, since a scan of the whole way holds the tool against that too.
    /// What was scanned of one content is good for any other of the same code.
    pub fn moving_hash(&self) -> String {
        let bare = Model {
            requirements: None,
            ..self.clone()
        };
        bare.content_hash()
    }

    /// A code of everything the model says.
    pub fn content_hash(&self) -> String {
        sha256_hex(format!("{SCHEMA}\n{}", self.value()).as_bytes())
    }

    /// Every parameter something refers to.
    pub fn used_parameters(&self) -> BTreeSet<&str> {
        let mut out = Vec::new();
        for e in self.expressions() {
            e.parameters(&mut out);
        }
        out.into_iter().collect()
    }

    /// Every expression there is, outside those of its parameters and in them.
    fn expressions(&self) -> Vec<&Expr> {
        let mut out: Vec<&Expr> = self.parameters.values().map(|p| &p.value).collect();
        for p in self.parts.values() {
            for s in p.profiles.values() {
                out.extend(
                    s.plane
                        .origin
                        .iter()
                        .chain(&s.plane.normal)
                        .chain(&s.plane.x),
                );
                for l in s.loops.values() {
                    match l {
                        Loop::Circle { center, diameter } => {
                            out.extend(center);
                            out.push(diameter);
                        }
                        Loop::Polygon(all) => out.extend(all.iter().flatten()),
                        Loop::Path { start, segments } => {
                            out.extend(start);
                            for s in segments {
                                match s {
                                    Segment::Line(to) => out.extend(to),
                                    Segment::Turn { center, turn } => {
                                        out.extend(center);
                                        out.push(turn);
                                    }
                                    Segment::Through { through, to } => {
                                        out.extend(through.iter().chain(to));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for f in p.features.values() {
                match &f.op {
                    FeatureOp::Extrude { from, to, .. } => out.extend([from, to]),
                    FeatureOp::Revolve {
                        origin,
                        direction,
                        angle,
                        ..
                    } => {
                        out.extend(origin.iter().chain(direction));
                        out.push(angle);
                    }
                    FeatureOp::CircularPattern { turns, .. } => out.extend(turns.expressions()),
                    FeatureOp::Cut { .. } | FeatureOp::Union(_) => {}
                }
            }
        }
        for o in self.occurrences.values() {
            for m in &o.place {
                match m {
                    Move::Translate(by) => out.extend(by),
                    Move::Rotate {
                        axis,
                        angle,
                        through,
                    } => {
                        out.extend(axis.iter().chain(through));
                        out.push(angle);
                    }
                }
            }
            out.extend(o.pattern.iter().flat_map(Turns::expressions));
        }
        out.extend(self.motion.iter().flat_map(Motion::expressions));
        out.extend(self.requirements.iter().flat_map(Requirements::expressions));
        out
    }

    /// What the part `id` is called.
    pub fn part_title(&self, id: &str) -> String {
        let named = self.parts.get(id).and_then(|p| p.title.clone());
        named.unwrap_or_else(|| id.into())
    }
}

impl Serialize for Model {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.value().serialize(s)
    }
}

impl<'d> Deserialize<'d> for Model {
    fn deserialize<D: Deserializer<'d>>(d: D) -> Result<Model, D::Error> {
        Model::read(&Value::deserialize(d)?).map_err(|p| {
            let first = p.first().map(ToString::to_string).unwrap_or_default();
            D::Error::custom(first)
        })
    }
}

impl Reader {
    fn model(&mut self, v: &Value) -> Option<Model> {
        let known = [
            "schema",
            "parameters",
            "parts",
            "occurrences",
            "motion",
            "requirements",
            "target",
        ];
        let o = self.object(v, "", &known)?;
        if o.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
            let m = format!("Mô hình phải ghi \"schema\": \"{SCHEMA}\".");
            self.no(
                "schema_unsupported",
                "schema",
                m,
                "Ghi đúng tên và phiên bản schema.",
            );
            return None;
        }
        let parameters = match o.get("parameters") {
            None => Some(BTreeMap::new()),
            Some(_) => self.each(o, "", "parameters", MAX_PARAMETERS, Reader::parameter),
        };
        let parts = self.each(o, "", "parts", MAX_PARTS, Reader::part);
        let occurrences = self.each(o, "", "occurrences", MAX_OCCURRENCES, Reader::occurrence);
        for (name, none) in [
            ("parts", parts.as_ref().is_some_and(BTreeMap::is_empty)),
            (
                "occurrences",
                occurrences.as_ref().is_some_and(BTreeMap::is_empty),
            ),
        ] {
            if none {
                let m = format!("“{name}” chưa có mục nào.");
                self.no("field_missing", name, m, "Thêm ít nhất một mục.");
            }
        }
        for name in ["parts", "occurrences"] {
            if let Some(all) = o.get(name).and_then(Value::as_object) {
                self.apart(name, all.keys().collect());
            }
        }
        // `null` says there is none, which is not the same as saying nothing where one was before.
        let said = |name: &str| o.get(name).filter(|v| !v.is_null());
        let motion = said("motion").map(|v| Motion::read(self, v, "motion"));
        let requirements =
            said("requirements").map(|v| Requirements::read(self, v, "requirements"));
        let target = said("target").map(|v| Target::read(self, v, "target"));
        Some(Model {
            parameters: parameters?,
            parts: parts?,
            occurrences: occurrences?,
            motion: match motion {
                None => None,
                Some(m) => Some(m?),
            },
            requirements: match requirements {
                None => None,
                Some(r) => Some(r?),
            },
            target: match target {
                None => None,
                Some(t) => Some(t?),
            },
        })
    }
}
