//! From what a model says to numbers: every parameter worked out, every figure in its unit, every
//! reference found, every loop closed. Whatever is wrong is told here, before the kernel is asked
//! for anything, and nothing is put right in silence.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use serde_json::json;
use springrep::math::{Frame, Transform, Vec2, Vec3};
use springrep::profile::Profile;
use springrep::tol;

use crate::expr::{Expr, Kind, Values, said, turned};
use crate::model::{
    FeatureOp, Loop, MAX_PROBLEMS, Model, Move, Parameter, PartDef, Plane, Segment, Sketch, Turns,
    join,
};
use crate::moving::Plan;
use crate::problem::Problem;
use crate::requirements::Asked;
use crate::sketch::{self, Edge, Ring};

/// The farthest a figure may reach, mm: the kernel's tolerances are sized for a model this large.
pub const REACH: f64 = tol::MODEL_SIZE;
/// The most copies of one pattern, solids of one part under way, and placed parts.
pub const MAX_COPIES: usize = 128;
pub const MAX_BODIES: usize = 512;
pub const MAX_PLACED: usize = 128;
/// How far two directions may be from square to each other, as a cosine.
const SQUARE: f64 = 1e-9;

/// One feature in numbers.
#[derive(Clone, Debug)]
pub enum Step {
    Extrude {
        profile: Profile,
        frame: Frame,
        length: f64,
        volume: f64,
    },
    Revolve {
        profile: Profile,
        frame: Frame,
        origin: Vec3,
        direction: Vec3,
        radians: f64,
        volume: f64,
    },
    Cut {
        from: String,
        tools: Vec<String>,
    },
    Union(Vec<String>),
    Pattern {
        of: String,
        copies: Vec<Copy>,
    },
}

/// A copy of a pattern by its number, and how it is turned.
#[derive(Clone, Debug, PartialEq)]
pub struct Copy {
    pub number: u32,
    pub to: Transform,
}

#[derive(Clone, Debug)]
pub struct Part {
    /// The features its body needs, each after those it is made of.
    pub order: Vec<String>,
    pub steps: BTreeMap<String, Step>,
    pub body: String,
}

/// One part in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The occurrence's id, and after a dot the number of the copy where it is a pattern.
    pub id: String,
    pub occurrence: String,
    pub number: Option<u32>,
    pub part: String,
    pub to: Transform,
}

/// A model in numbers.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub values: Values,
    pub parts: BTreeMap<String, Part>,
    pub placed: Vec<Placed>,
    /// How they move, where the model says so.
    pub plan: Option<Plan>,
    /// What the model says its shapes are for, where it says so.
    pub asked: Option<Asked>,
    pub cautions: Vec<Problem>,
}

/// A turn by `degrees` about the unit vector `axis` through `origin`, exact at right angles.
pub fn turn(origin: Vec3, axis: Vec3, degrees: f64) -> Transform {
    let (s, c) = turned(degrees);
    let k = axis.to_array();
    let cross = [[0.0, -k[2], k[1]], [k[2], 0.0, -k[0]], [-k[1], k[0], 0.0]];
    let r: [[f64; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let along = k[i] * k[j];
            // Written so that the axis itself stays where it is to the last digit.
            let same = if i == j {
                along + c * (1.0 - along)
            } else {
                (1.0 - c) * along
            };
            same + s * cross[i][j]
        })
    });
    let mut out = Transform { r, t: Vec3::ZERO };
    out.t = origin - out.vector(origin);
    out
}

/// Where a cycle of references comes back to its start, and an order in which each follows what it
/// needs, of what `roots` need.
fn ordered<'a>(
    roots: impl Iterator<Item = &'a str>,
    needs: &impl Fn(&str) -> Vec<&'a str>,
) -> Result<Vec<&'a str>, Vec<String>> {
    fn visit<'a>(
        id: &'a str,
        needs: &impl Fn(&str) -> Vec<&'a str>,
        done: &mut BTreeSet<&'a str>,
        way: &mut Vec<&'a str>,
        out: &mut Vec<&'a str>,
    ) -> Result<(), Vec<String>> {
        if done.contains(id) {
            return Ok(());
        }
        if let Some(from) = way.iter().position(|w| *w == id) {
            return Err(way[from..]
                .iter()
                .chain([&id])
                .map(|s| s.to_string())
                .collect());
        }
        way.push(id);
        for next in needs(id) {
            visit(next, needs, done, way, out)?;
        }
        way.pop();
        done.insert(id);
        out.push(id);
        Ok(())
    }
    let (mut done, mut out) = (BTreeSet::new(), Vec::new());
    for id in roots {
        visit(id, needs, &mut done, &mut Vec::new(), &mut out)?;
    }
    Ok(out)
}

fn cycle(path: &str, what: &str, round: &[String]) -> Problem {
    Problem::new(
        "reference_cycle",
        path,
        format!("Vòng tham chiếu giữa các {what}: {}.", round.join(" → ")),
        "Cho một mục trong vòng một giá trị hoặc hình không phụ thuộc mục khác.",
    )
    .with(json!({ "cycle": round }))
}

/// The parameters worked out, each after those it refers to.
fn values(all: &BTreeMap<String, Parameter>) -> Result<Values, Vec<Problem>> {
    let mut problems = Vec::new();
    for (id, p) in all {
        let mut named = Vec::new();
        p.value.parameters(&mut named);
        for n in named.into_iter().filter(|n| !all.contains_key(*n)) {
            problems.push(missing(
                &format!("parameters.{id}.value"),
                "tham số",
                n,
                all.keys(),
            ));
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let needs = |id: &str| {
        let mut out = Vec::new();
        all[id].value.parameters(&mut out);
        out
    };
    let order = ordered(all.keys().map(String::as_str), &needs).map_err(|round| {
        vec![cycle(
            &format!("parameters.{}.value", round[0]),
            "tham số",
            &round,
        )]
    })?;
    let mut out = Values::new();
    for id in order {
        let p = &all[id];
        let path = format!("parameters.{id}.value");
        // What needs one that failed is not told of again.
        let known = |n: &&str| out.contains_key(*n);
        if !needs(id).iter().all(known) {
            continue;
        }
        match p.value.eval(p.kind, &out, &path) {
            Ok(n) => {
                let (min, max) = (p.min.unwrap_or(f64::MIN), p.max.unwrap_or(f64::MAX));
                if n < min || n > max {
                    let unit = p.kind.symbol();
                    let told = |b: Option<f64>| b.map_or("không giới hạn".into(), said);
                    problems.push(
                        Problem::new(
                            "out_of_range",
                            &path,
                            format!(
                                "{id} = {} {unit} ngoài khoảng khai báo từ {} đến {}.",
                                said(n),
                                told(p.min),
                                told(p.max)
                            ),
                            "Chọn giá trị trong khoảng, hoặc đổi min, max nếu người dùng muốn.",
                        )
                        .with(json!({ "value": n, "min": p.min, "max": p.max })),
                    );
                }
                out.insert(id.into(), (n, p.kind));
            }
            Err(p) => problems.push(*p),
        }
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

pub(crate) fn missing<'a>(
    path: &str,
    what: &str,
    id: &str,
    known: impl Iterator<Item = &'a String>,
) -> Problem {
    let known: Vec<&str> = known.map(String::as_str).take(40).collect();
    let there = if known.is_empty() {
        "chưa có mục nào".into()
    } else {
        known.join(", ")
    };
    Problem::new(
        "reference_missing",
        path,
        format!("Không có {what} “{}”.", cad3d_model::names::one_line(id)),
        format!("Hiện có: {there}."),
    )
    .with(json!({ "id": id }))
}

/// Works out figures and keeps every problem on the way.
pub(crate) struct Reader<'a> {
    values: &'a Values,
    pub(crate) problems: Vec<Problem>,
}

impl Reader<'_> {
    pub(crate) fn no(
        &mut self,
        code: &'static str,
        path: &str,
        reason: impl Into<String>,
        fix: &str,
    ) {
        self.problems.push(Problem::new(code, path, reason, fix));
    }

    pub(crate) fn push(&mut self, p: Problem) {
        self.problems.push(p);
    }

    pub(crate) fn figure(&mut self, e: &Expr, kind: Kind, path: &str) -> Option<f64> {
        match e.eval(kind, self.values, path) {
            Ok(n) => Some(n),
            Err(p) => {
                self.problems.push(*p);
                None
            }
        }
    }

    pub(crate) fn length(&mut self, e: &Expr, path: &str) -> Option<f64> {
        let n = self.figure(e, Kind::Length, path)?;
        if n.abs() <= REACH {
            return Some(n);
        }
        let m = format!("{} mm vượt giới hạn {REACH} mm của kernel.", said(n));
        self.no(
            "out_of_range",
            path,
            m,
            "Giữ mọi tọa độ và kích thước trong giới hạn này.",
        );
        None
    }

    fn all<const N: usize>(&mut self, p: &[Expr; N], kind: Kind, path: &str) -> Option<[f64; N]> {
        let mut out = [0.0; N];
        let mut whole = true;
        for (k, e) in p.iter().enumerate() {
            let at = join(path, &k.to_string());
            let n = match kind {
                Kind::Length => self.length(e, &at),
                kind => self.figure(e, kind, &at),
            };
            whole &= n.is_some();
            out[k] = n.unwrap_or_default();
        }
        whole.then_some(out)
    }

    fn flat(&mut self, p: &[Expr; 2], path: &str) -> Option<Vec2> {
        self.all(p, Kind::Length, path)
            .map(|[x, y]| Vec2::new(x, y))
    }

    pub(crate) fn place(&mut self, p: &[Expr; 3], path: &str) -> Option<Vec3> {
        self.all(p, Kind::Length, path)
            .map(|[x, y, z]| Vec3::new(x, y, z))
    }

    /// A direction as a unit vector.
    pub(crate) fn way(&mut self, p: &[Expr; 3], code: &'static str, path: &str) -> Option<Vec3> {
        let [x, y, z] = self.all(p, Kind::Number, path)?;
        let v = Vec3::new(x, y, z);
        let unit = (v.norm() > SQUARE).then(|| v.unit()).flatten();
        if unit.is_none() {
            self.no(
                code,
                path,
                "Hướng này bằng không.",
                "Gửi một véctơ hướng khác 0, ví dụ [0, 0, 1].",
            );
        }
        unit
    }

    /// The plane's frame at its origin.
    fn plane(&mut self, p: &Plane, path: &str) -> Option<Frame> {
        let origin = self.place(&p.origin, &join(path, "origin"));
        let z = self.way(&p.normal, "plane_invalid", &join(path, "normal"));
        let x = self.way(&p.x, "plane_invalid", &join(path, "x"));
        let (origin, z, x) = (origin?, z?, x?);
        if z.dot(x).abs() > SQUARE {
            let m = "normal và x của mặt phẳng không vuông góc nhau.";
            let fix = "Chọn x nằm trong mặt phẳng. Mặc định normal [0,0,1], x [1,0,0].";
            self.no("plane_invalid", path, m, fix);
            return None;
        }
        // The kernel draws x from its hint square to z.
        Frame::new(origin, z, x).ok()
    }

    fn ring(&mut self, id: &str, l: &Loop, path: &str) -> Option<Ring> {
        let edges = match l {
            Loop::Circle { center, diameter } => {
                let at = join(path, "circle");
                let center = self.flat(center, &join(&at, "center"));
                let at = join(&at, "diameter");
                let d = self.length(diameter, &at)?;
                if d <= 0.0 {
                    let m = format!("Đường kính {} mm phải lớn hơn 0.", said(d));
                    self.no("extent_invalid", &at, m, "Kiểm tham số của đường kính.");
                    return None;
                }
                vec![Edge::Arc {
                    center: center?,
                    radius: d / 2.0,
                    start: 0.0,
                    sweep: TAU,
                }]
            }
            Loop::Polygon(points) => {
                let at = join(path, "polygon");
                let all: Vec<Option<Vec2>> = points
                    .iter()
                    .enumerate()
                    .map(|(k, p)| self.flat(p, &join(&at, &k.to_string())))
                    .collect();
                let all = all.into_iter().collect::<Option<Vec<Vec2>>>()?;
                let n = all.len();
                let line = |k: usize| Edge::Line {
                    a: all[k],
                    b: all[(k + 1) % n],
                };
                (0..n).map(line).collect()
            }
            Loop::Path { start, segments } => {
                let at = join(path, "path");
                let start = self.flat(start, &join(&at, "start"));
                self.path(start?, segments, &at)?
            }
        };
        Some(Ring {
            id: id.into(),
            edges,
        })
    }

    fn path(&mut self, start: Vec2, segments: &[Segment], path: &str) -> Option<Vec<Edge>> {
        let mut here = start;
        let mut out = Vec::new();
        for (k, s) in segments.iter().enumerate() {
            let at = join(path, &format!("segments.{k}"));
            let there = match s {
                Segment::Line(to) => {
                    let to = self.flat(to, &join(&at, "line"))?;
                    out.push(Edge::Line { a: here, b: to });
                    to
                }
                Segment::Turn { center, turn } => {
                    let at = join(&at, "arc");
                    let c = self.flat(center, &join(&at, "center"));
                    let degrees = self.figure(turn, Kind::Angle, &join(&at, "turn"));
                    let (c, degrees) = (c?, degrees?);
                    let r = here - c;
                    if degrees == 0.0 || degrees.abs() >= 360.0 || r.norm() <= tol::LINEAR {
                        let m = format!(
                            "Cung quay {}° với bán kính {} mm không dựng được.",
                            said(degrees),
                            said(r.norm())
                        );
                        let fix = "turn phải khác 0 và nhỏ hơn 360; tâm phải cách điểm đầu. Vòng tròn đủ dùng circle.";
                        self.no("profile_invalid", &at, m, fix);
                        return None;
                    }
                    let (sin, cos) = turned(degrees);
                    out.push(Edge::Arc {
                        center: c,
                        radius: r.norm(),
                        start: r.y.atan2(r.x),
                        sweep: degrees.to_radians(),
                    });
                    c + Vec2::new(r.x * cos - r.y * sin, r.x * sin + r.y * cos)
                }
                Segment::Through { through, to } => {
                    let at = join(&at, "arc");
                    let m = self.flat(through, &join(&at, "through"));
                    let to = self.flat(to, &join(&at, "to"));
                    let (m, to) = (m?, to?);
                    let Some(arc) = through_three(here, m, to) else {
                        let why = "Ba điểm của cung trùng nhau hoặc thẳng hàng.";
                        let fix = "Chọn through lệch khỏi đường nối hai đầu, hoặc dùng line.";
                        self.no("profile_invalid", &at, why, fix);
                        return None;
                    };
                    out.push(arc);
                    to
                }
            };
            if let Some(Edge::Line { a, b }) = out.last()
                && (*b - *a).norm() <= tol::LINEAR
            {
                let m = "Đoạn thẳng này không có độ dài.";
                self.no(
                    "profile_invalid",
                    &at,
                    m,
                    "Bỏ đoạn trùng điểm, hoặc kiểm tham số.",
                );
                return None;
            }
            here = there;
        }
        let gap = (here - start).norm();
        if gap > tol::LINEAR {
            self.problems.push(
                Problem::new(
                    "profile_open",
                    path,
                    format!(
                        "Biên dạng hở: bắt đầu ở ({}; {}) nhưng kết thúc ở ({}; {}), cách {} mm.",
                        said(start.x),
                        said(start.y),
                        said(here.x),
                        said(here.y),
                        said(gap)
                    ),
                    "Thêm đoạn cuối quay về đúng điểm start.",
                )
                .with(
                    json!({ "start": [start.x, start.y], "end": [here.x, here.y], "gapMm": gap }),
                ),
            );
            return None;
        }
        Some(out)
    }

    fn sketch(&mut self, s: &Sketch, path: &str) -> Option<(Frame, Vec<Ring>, Profile)> {
        let frame = self.plane(&s.plane, &join(path, "plane"));
        let at = join(path, "loops");
        let all: Vec<Option<Ring>> = s
            .loops
            .iter()
            .map(|(id, l)| self.ring(id, l, &join(&at, id)))
            .collect();
        let rings = all.into_iter().collect::<Option<Vec<Ring>>>()?;
        for r in &rings {
            if r.area().abs() <= tol::LINEAR * tol::LINEAR {
                let m = "Vòng này không bao diện tích nào.";
                self.no(
                    "profile_invalid",
                    &join(&at, &r.id),
                    m,
                    "Kiểm lại các điểm.",
                );
                return None;
            }
        }
        match sketch::profile(&rings) {
            Ok(p) => {
                if let Some(id) = outside(&p) {
                    let m = format!("Vòng “{id}” không nằm trong vùng của vòng lớn nhất.");
                    let fix = "Một biên dạng là một vùng: một đường bao và các lỗ rời nhau bên trong. Vùng rời hãy tách thành biên dạng khác.";
                    self.no("profile_invalid", &join(&at, &id), m, fix);
                    return None;
                }
                Some((frame?, rings, p))
            }
            Err(e) => {
                let m = "Các vòng của biên dạng cắt nhau hoặc tự cắt.";
                let p = Problem::new(
                    "profile_invalid",
                    &at,
                    m,
                    "Kiểm thứ tự điểm và vị trí các lỗ.",
                );
                self.problems
                    .push(p.with(json!({ "kernel": e.to_string() })));
                None
            }
        }
    }

    /// The copies of a pattern, `base` being what each starts from.
    fn copies(&mut self, t: &Turns, path: &str) -> Option<Vec<Copy>> {
        let axis = join(path, "axis");
        let origin = self.place(&t.origin, &join(&axis, "origin"));
        let way = self.way(&t.direction, "axis_invalid", &join(&axis, "direction"));
        let count = self.figure(&t.count, Kind::Count, &join(path, "count"));
        let step = self.figure(&t.step, Kind::Angle, &join(path, "step"));
        let start = self.figure(&t.start, Kind::Angle, &join(path, "start"));
        let (origin, way, count, step, start) = (origin?, way?, count?, step?, start?);
        if !(1.0..=MAX_COPIES as f64).contains(&count) {
            let m = format!("Pattern có {count} bản, cần từ 1 đến {MAX_COPIES}.");
            self.no("limit_exceeded", &join(path, "count"), m, "Sửa số bản.");
            return None;
        }
        let count = count as u32;
        // Two copies k apart stand at one angle where k steps are whole turns.
        let whole = |k: u32| {
            let turns = step * f64::from(k) / 360.0;
            (turns - turns.round()).abs() * 360.0 < 1e-7
        };
        if let Some(k) = (1..count).find(|k| whole(*k)) {
            let m = format!(
                "Bước {}° làm bản 1 và bản {} trùng góc nhau.",
                said(step),
                k + 1
            );
            let fix = "Chia đều một vòng thì step = 360°/count.";
            self.no("copies_coincide", &join(path, "step"), m, fix);
            return None;
        }
        let strange = t.skip.iter().find(|k| !(1..=count).contains(*k));
        if strange.is_some() || t.skip.len() as u32 >= count {
            let m = match strange {
                Some(k) => format!("Không có bản số {k} để bỏ qua: chỉ có 1 đến {count}."),
                None => "Bỏ qua hết mọi bản của pattern.".into(),
            };
            self.no(
                "skip_invalid",
                &join(path, "skip"),
                m,
                "Sửa skip theo số bản hiện tại.",
            );
            return None;
        }
        let one = |number: u32| Copy {
            number,
            to: turn(origin, way, start + step * f64::from(number - 1)),
        };
        Some(
            (1..=count)
                .filter(|k| !t.skip.contains(k))
                .map(one)
                .collect(),
        )
    }

    fn part(&mut self, p: &PartDef, path: &str, cautions: &mut Vec<Problem>) -> Option<Part> {
        let before = self.problems.len();
        let at = |id: &str| format!("{path}.features.{id}");
        for (id, f) in &p.features {
            for (field, need) in f.op.needs() {
                if !p.features.contains_key(need) {
                    let place = join(&at(id), &field);
                    self.problems
                        .push(missing(&place, "feature", need, p.features.keys()));
                } else if (field == "from" || matches!(f.op, FeatureOp::CircularPattern { .. }))
                    && matches!(p.features[need].op, FeatureOp::CircularPattern { .. })
                {
                    let m =
                        format!("“{need}” là một pattern gồm nhiều khối, chỗ này cần một khối.");
                    let fix = "Gộp pattern bằng một feature union trước.";
                    self.no("reference_is_group", &join(&at(id), &field), m, fix);
                }
            }
            if let Some(need) = f.op.profile().filter(|n| !p.profiles.contains_key(*n)) {
                let place = join(&at(id), "profile");
                self.problems
                    .push(missing(&place, "biên dạng", need, p.profiles.keys()));
            }
        }
        let body = join(path, "body");
        match p.features.get(&p.body) {
            None => self
                .problems
                .push(missing(&body, "feature", &p.body, p.features.keys())),
            Some(f) if matches!(f.op, FeatureOp::CircularPattern { .. }) => {
                let m = format!(
                    "“{}” là một pattern gồm nhiều khối, không phải chi tiết.",
                    p.body
                );
                self.no(
                    "reference_is_group",
                    &body,
                    m,
                    "Dùng nó trong cut hoặc union.",
                );
            }
            _ => {}
        }
        let mut sketches = BTreeMap::new();
        for (id, s) in &p.profiles {
            if let Some(s) = self.sketch(s, &format!("{path}.profiles.{id}")) {
                sketches.insert(id.as_str(), s);
            }
        }
        let mut steps = BTreeMap::new();
        for (id, f) in &p.features {
            if let Some(s) = self.step(&f.op, &sketches, &at(id)) {
                steps.insert(id.clone(), s);
            }
        }
        if self.problems.len() > before {
            return None;
        }
        let needs = |id: &str| -> Vec<&str> {
            p.features[id].op.needs().into_iter().map(|n| n.1).collect()
        };
        // Every feature, so that a cycle beside the body is told of too.
        if let Err(round) = ordered(p.features.keys().map(String::as_str), &needs) {
            self.problems.push(cycle(&at(&round[0]), "feature", &round));
            return None;
        }
        let order = ordered(std::iter::once(p.body.as_str()), &needs).expect("no cycle");
        let mut bodies = 0;
        for id in &order {
            bodies += match &steps[*id] {
                Step::Pattern { copies, .. } => copies.len(),
                _ => 1,
            };
        }
        if bodies > MAX_BODIES {
            let m = format!("Chi tiết cần {bodies} khối trung gian, tối đa {MAX_BODIES}.");
            self.no("limit_exceeded", path, m, "Giảm số bản của các pattern.");
            return None;
        }
        let unused = |what: &str, id: &str| {
            Problem::new(
                "feature_unused",
                format!("{path}.{what}.{id}"),
                "Không góp vào body của chi tiết nên không được dựng.",
                "Nối nó vào cây feature của body, hoặc xóa đi.",
            )
            .caution()
        };
        for id in p.features.keys().filter(|id| !order.contains(&id.as_str())) {
            cautions.push(unused("features", id));
        }
        let drawn: BTreeSet<&str> = order
            .iter()
            .filter_map(|id| p.features[*id].op.profile())
            .collect();
        for id in p.profiles.keys().filter(|id| !drawn.contains(id.as_str())) {
            cautions.push(unused("profiles", id));
        }
        Some(Part {
            order: order.into_iter().map(String::from).collect(),
            steps,
            body: p.body.clone(),
        })
    }

    fn step(
        &mut self,
        op: &FeatureOp,
        sketches: &BTreeMap<&str, (Frame, Vec<Ring>, Profile)>,
        path: &str,
    ) -> Option<Step> {
        Some(match op {
            FeatureOp::Extrude { profile, from, to } => {
                let (low, high) = (
                    self.length(from, &join(path, "from")),
                    self.length(to, &join(path, "to")),
                );
                let (low, high) = (low?, high?);
                let length = high - low;
                if length <= tol::LINEAR {
                    let m = format!(
                        "Đùn từ {} đến {} mm không có bề dày dương.",
                        said(low),
                        said(high)
                    );
                    let fix = "to phải lớn hơn from. Muốn đùn ngược hướng normal thì đặt from âm.";
                    self.no("extent_invalid", &join(path, "to"), m, fix);
                    return None;
                }
                let (frame, rings, profile) = sketches.get(profile.as_str())?;
                let mut frame = *frame;
                frame.origin += frame.z * low;
                Step::Extrude {
                    profile: profile.clone(),
                    frame,
                    length,
                    volume: sketch::area(rings) * length,
                }
            }
            FeatureOp::Revolve {
                profile,
                origin,
                direction,
                angle,
            } => {
                let axis = join(path, "axis");
                let o = self.flat(origin, &join(&axis, "origin"));
                let at = join(&axis, "direction");
                let d = self.all(direction, Kind::Number, &at);
                let degrees = self.figure(angle, Kind::Angle, &join(path, "angle"));
                let (o, [x, y], degrees) = (o?, d?, degrees?);
                let long = x.hypot(y);
                if long <= SQUARE {
                    let m = "Trục quay không có hướng.";
                    self.no(
                        "axis_invalid",
                        &at,
                        m,
                        "Gửi hướng khác 0 trong mặt phẳng, ví dụ [0, 1].",
                    );
                    return None;
                }
                if !(degrees > 0.0 && degrees <= 360.0) {
                    let m = format!(
                        "Góc tròn xoay {}° phải trên 0 và không quá 360.",
                        said(degrees)
                    );
                    self.no(
                        "extent_invalid",
                        &join(path, "angle"),
                        m,
                        "Bỏ angle để quay đủ vòng.",
                    );
                    return None;
                }
                let along = Vec2::new(x / long, y / long);
                let (frame, rings, profile) = sketches.get(profile.as_str())?;
                let radians = if degrees == 360.0 {
                    TAU
                } else {
                    degrees.to_radians()
                };
                Step::Revolve {
                    profile: profile.clone(),
                    frame: *frame,
                    origin: frame.origin + frame.x * o.x + frame.y * o.y,
                    direction: frame.x * along.x + frame.y * along.y,
                    radians,
                    volume: sketch::turned_volume(rings, o, along, radians),
                }
            }
            FeatureOp::Cut { from, tools } => Step::Cut {
                from: from.clone(),
                tools: tools.clone(),
            },
            FeatureOp::Union(of) => Step::Union(of.clone()),
            FeatureOp::CircularPattern { of, turns } => Step::Pattern {
                of: of.clone(),
                copies: self.copies(turns, path)?,
            },
        })
    }

    fn moved(&mut self, m: &Move, path: &str) -> Option<Transform> {
        match m {
            Move::Translate(by) => self
                .place(by, &join(path, "translate"))
                .map(Transform::translation),
            Move::Rotate {
                axis,
                angle,
                through,
            } => {
                let at = join(path, "rotate");
                let axis = self.way(axis, "axis_invalid", &join(&at, "axis"));
                let angle = self.figure(angle, Kind::Angle, &join(&at, "angle"));
                let through = self.place(through, &join(&at, "through"));
                Some(turn(through?, axis?, angle?))
            }
        }
    }
}

/// The arc from `a` through `m` to `b`: the circle round the three, the way that passes `m`.
fn through_three(a: Vec2, m: Vec2, b: Vec2) -> Option<Edge> {
    let (u, v) = (m - a, b - a);
    let d = 2.0 * u.cross(v);
    let long = u.norm().max(v.norm());
    // Nearer to one line than the kernel tells two points apart.
    if long <= tol::LINEAR || d.abs() <= 2.0 * tol::LINEAR * long || (b - m).norm() <= tol::LINEAR {
        return None;
    }
    let (uu, vv) = (u.dot(u), v.dot(v));
    let c = a + Vec2::new(v.y * uu - u.y * vv, u.x * vv - v.x * uu) * (1.0 / d);
    let at = |p: Vec2| (p.y - c.y).atan2(p.x - c.x);
    let whole = (at(b) - at(a)).rem_euclid(TAU);
    // The three run counter-clockwise where the cross is above zero.
    let sweep = if d > 0.0 { whole } else { whole - TAU };
    Some(Edge::Arc {
        center: c,
        radius: (a - c).norm(),
        start: at(a),
        sweep,
    })
}

/// The first hole of a normalized profile that does not lie within its outline, or that lies within
/// another hole. No two of its loops cross, so one point of a loop tells for all of it.
fn outside(p: &Profile) -> Option<String> {
    let points: Vec<Vec<Vec2>> = p
        .loops
        .iter()
        .map(|l| {
            l.segments
                .iter()
                .flat_map(|s| rounded(&s.segment))
                .collect()
        })
        .collect();
    let name = |k: usize| p.loops[k].segments[0].label();
    let far = |k: usize| points[k][0];
    (1..points.len()).find_map(|k| {
        let in_outline = winds(&points[0], far(k));
        let in_hole = (1..points.len()).any(|j| j != k && winds(&points[j], far(k)));
        (!in_outline || in_hole).then(|| name(k))
    })
}

/// Points along a segment, close enough together to tell inside from outside.
fn rounded(s: &springrep::profile::Segment) -> Vec<Vec2> {
    use springrep::profile::Segment;
    let arc = |c: Vec2, r: f64, start: f64, sweep: f64| {
        let n = 256;
        (0..n)
            .map(|k| {
                let a = start + sweep * f64::from(k) / f64::from(n);
                Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect()
    };
    match *s {
        Segment::Line { a, .. } => vec![a],
        Segment::Arc {
            center,
            radius,
            start,
            sweep,
        } => arc(center, radius, start, sweep),
        Segment::Circle {
            center,
            radius,
            ccw,
        } => arc(center, radius, 0.0, if ccw { TAU } else { -TAU }),
        _ => Vec::new(),
    }
}

/// Whether the closed run of `ring` goes round `p`.
fn winds(ring: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    for (k, a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            odd ^= x > p.x;
        }
    }
    odd
}

/// Works out all of a model, or every problem found.
pub fn resolve(m: &Model) -> Result<Resolved, Vec<Problem>> {
    let values = values(&m.parameters)?;
    let mut cautions = Vec::new();
    let mut r = Reader {
        values: &values,
        problems: Vec::new(),
    };
    let mut parts = BTreeMap::new();
    for (id, p) in &m.parts {
        if let Some(p) = r.part(p, &format!("parts.{id}"), &mut cautions) {
            parts.insert(id.clone(), p);
        }
    }
    let mut placed = Vec::new();
    for (id, o) in &m.occurrences {
        let path = format!("occurrences.{id}");
        if !m.parts.contains_key(&o.part) {
            r.problems.push(missing(
                &join(&path, "part"),
                "chi tiết",
                &o.part,
                m.parts.keys(),
            ));
        }
        let steps: Vec<Option<Transform>> = o
            .place
            .iter()
            .enumerate()
            .map(|(k, s)| r.moved(s, &format!("{path}.place.{k}")))
            .collect();
        let copies = o
            .pattern
            .as_ref()
            .map(|t| r.copies(t, &join(&path, "pattern")));
        let Some(steps) = steps.into_iter().collect::<Option<Vec<Transform>>>() else {
            continue;
        };
        let to = steps.iter().fold(Transform::IDENTITY, |all, s| all.then(s));
        let one = |number: Option<u32>, to: Transform| Placed {
            id: number.map_or(id.clone(), |k| format!("{id}.{k}")),
            occurrence: id.clone(),
            number,
            part: o.part.clone(),
            to,
        };
        match copies {
            None => placed.push(one(None, to)),
            Some(Some(all)) => {
                placed.extend(all.iter().map(|c| one(Some(c.number), to.then(&c.to))));
            }
            Some(None) => {}
        }
    }
    if placed.len() > MAX_PLACED {
        let why = format!(
            "Cụm có {} chi tiết được đặt, tối đa {MAX_PLACED}.",
            placed.len()
        );
        r.no("limit_exceeded", "occurrences", why, "Giảm số lần đặt.");
    }
    // Only where every part has its place: a joint on one that has none would be told of twice.
    let plan = match &m.motion {
        Some(motion) if r.problems.is_empty() => r.plan(motion, &placed),
        _ => None,
    };
    let asked = m
        .requirements
        .as_ref()
        .map(|q| q.resolved(&mut r, &m.parts));
    if !r.problems.is_empty() {
        r.problems.truncate(MAX_PROBLEMS);
        return Err(r.problems);
    }
    for id in m
        .parts
        .keys()
        .filter(|id| !m.occurrences.values().any(|o| o.part == **id))
    {
        let why = "Chi tiết này chưa được đặt vào cụm lần nào.";
        let p = Problem::new(
            "part_not_placed",
            format!("parts.{id}"),
            why,
            "Thêm một occurrence, hoặc xóa chi tiết.",
        );
        cautions.push(p.caution());
    }
    let used = m.used_parameters();
    for id in m.parameters.keys().filter(|id| !used.contains(id.as_str())) {
        let why = "Không giá trị nào dùng tham số này: đổi nó không đổi hình.";
        let p = Problem::new(
            "parameter_unused",
            format!("parameters.{id}"),
            why,
            "Dùng nó trong mô hình, hoặc xóa đi.",
        );
        cautions.push(p.caution());
    }
    Ok(Resolved {
        values,
        parts,
        placed,
        plan,
        asked,
        cautions,
    })
}
