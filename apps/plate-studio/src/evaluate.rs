//! The closed-form review of a plate: every pair of holes, every hole against the four edges, and
//! what each shortfall means. It reads the same list of holes the kernel builds from.

use serde::{Deserialize, Serialize};
use springrep::tol;

use crate::diff::{Diff, diff};
use crate::kernel::expected_volume;
use crate::model::{Cluster, Hole, Locks, PlateSpec, content_hash, holes, length};
use crate::num;
use crate::search::{Search, search};

/// Rounding in the sums below, in mm: a distance this close to a limit is at the limit. It is
/// about the arithmetic of numbers near 1000, not about what a shop may hold.
pub const ARITHMETIC_SLACK: f64 = 1e-9;
/// Two rims, or a rim and an edge, this close touch: the kernel's own measure of one point.
pub const TOUCHING: f64 = tol::LINEAR;
/// A gap that meets its rule by less than this is pointed out as near the limit, in mm.
pub const NEAR_LIMIT: f64 = 0.05;

/// The ranges the app accepts, in mm.
pub mod domain {
    pub const PLATE: (f64, f64) = (1.0, 1000.0);
    pub const THICKNESS: (f64, f64) = (0.1, 200.0);
    pub const PITCH: (f64, f64) = (0.1, 1000.0);
    pub const DIAMETER: (f64, f64) = (0.1, 500.0);
    pub const CENTER: (f64, f64) = (-1000.0, 1000.0);
    pub const GAP: (f64, f64) = (0.0, 100.0);
    pub const ROTATIONS: [u16; 4] = [0, 90, 180, 270];
    /// The longest texts a project may hold, in characters.
    pub const NAME: usize = 80;
    pub const SOURCE: usize = 160;
    pub const NOTE: usize = 600;
}

/// How much a finding weighs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// A figure the app cannot use.
    Input,
    /// The shape is not one sound plate.
    Geometry,
    /// The shape is sound and breaks a rule the user gave.
    Rule,
    /// Something a person has to check.
    Caution,
    /// Worth knowing, nothing to do.
    Note,
}

impl Severity {
    /// Whether it stops a package for the shop.
    pub fn blocks(self) -> bool {
        matches!(self, Severity::Input | Severity::Geometry | Severity::Rule)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The value, limit and shortfall as shown to a reader.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub value: String,
    pub limit: String,
    pub short: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// `code:id:id`, the same for the same problem in every request.
    pub key: String,
    pub code: String,
    pub severity: Severity,
    pub title: String,
    pub message: String,
    /// The holes involved.
    pub holes: Vec<String>,
    /// The plate's edge involved: `left`, `right`, `top` or `bottom`.
    pub edge: Option<String>,
    /// The two measured points, on the rims or on the rim and the edge. None where two centres
    /// coincide: there is then no direction to measure along.
    pub segment: Option<[Point; 2]>,
    /// Where two centres coincide.
    pub same_center: Option<Point>,
    pub value: Option<f64>,
    pub limit: Option<f64>,
    pub shortfall: Option<f64>,
    pub shown: Shown,
    /// Where the limit comes from.
    pub source: Option<String>,
    /// The inputs that change this figure.
    pub affects: Vec<String>,
}

/// The least material of one kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tightest {
    pub value: f64,
    pub shown: String,
    pub limit: f64,
    pub holes: Vec<String>,
    pub edge: Option<String>,
    pub segment: Option<[Point; 2]>,
}

/// The smallest plate that keeps every hole where it is and clears the edge rule, grown alike on
/// both sides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlateHint {
    pub width: f64,
    pub height: f64,
    pub text: String,
}

/// What to say in one look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Headline {
    pub lead: String,
    /// The question that decides what comes next, for the user to put to someone.
    pub question: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evaluation {
    pub content_hash: String,
    pub holes: Vec<Hole>,
    pub findings: Vec<Finding>,
    /// Every figure is one the app can use.
    pub input_ok: bool,
    /// The outline is one plate with eight separate holes inside it.
    pub shape_ok: bool,
    /// Every distance meets the user's rules.
    pub rules_ok: bool,
    pub tightest_hole: Option<Tightest>,
    pub tightest_edge: Option<Tightest>,
    pub plate_hint: Option<PlateHint>,
    pub expected_volume: Option<f64>,
    pub headline: Headline,
    pub diff: Option<Diff>,
    pub search: Option<Search>,
}

impl Evaluation {
    /// Whether the plate may go into a package for the shop, as far as arithmetic can tell.
    pub fn passes(&self) -> bool {
        self.input_ok && self.shape_ok && self.rules_ok
    }

    pub fn blocking(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|f| f.severity.blocks())
    }

    /// The least material over its own limit, the smaller of the two kinds.
    pub fn least_surplus(&self) -> f64 {
        [&self.tightest_hole, &self.tightest_edge]
            .into_iter()
            .flatten()
            .map(|t| t.value - t.limit)
            .fold(f64::INFINITY, f64::min)
    }

    /// The figure nearest to breaking its limit, or furthest past it.
    pub fn tightest(&self) -> Option<&Tightest> {
        [&self.tightest_hole, &self.tightest_edge]
            .into_iter()
            .flatten()
            .min_by(|a, b| (a.value - a.limit).total_cmp(&(b.value - b.limit)))
    }
}

/// What a plate is compared with: a saved revision and its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Baseline {
    pub label: String,
    pub spec: PlateSpec,
}

fn finding(code: &str, severity: Severity, title: String, message: String) -> Finding {
    Finding {
        key: code.to_string(),
        code: code.to_string(),
        severity,
        title,
        message,
        holes: Vec::new(),
        edge: None,
        segment: None,
        same_center: None,
        value: None,
        limit: None,
        shortfall: None,
        shown: Shown::default(),
        source: None,
        affects: Vec::new(),
    }
}

/// Every figure the app cannot use, one finding each.
pub fn input_findings(spec: &PlateSpec) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut check = |path: &str, label: &str, v: f64, (lo, hi): (f64, f64)| {
        let (code, message) = if !v.is_finite() {
            ("I_NOT_A_NUMBER", format!("{label} không phải là một số."))
        } else if lo > 0.0 && v <= 0.0 {
            (
                "I_NOT_POSITIVE",
                format!("{label} phải lớn hơn 0, đang là {} mm.", num::dim(v)),
            )
        } else if v < lo || v > hi {
            (
                "I_OUT_OF_RANGE",
                format!(
                    "{label} đang là {} mm. Ứng dụng nhận từ {} đến {} mm.",
                    num::dim(v),
                    num::dim(lo),
                    num::dim(hi)
                ),
            )
        } else {
            return;
        };
        let mut f = finding(
            code,
            Severity::Input,
            format!("{label} chưa dùng được"),
            message,
        );
        f.key = format!("{code}:{path}");
        f.affects = vec![path.to_string()];
        out.push(f);
    };
    let p = &spec.plate;
    check("plate.width", "Chiều rộng phôi", p.width, domain::PLATE);
    check("plate.height", "Chiều cao phôi", p.height, domain::PLATE);
    check(
        "plate.thickness",
        "Chiều dày phôi",
        p.thickness,
        domain::THICKNESS,
    );
    for (n, c, q) in [("a", "A", &spec.a), ("b", "B", &spec.b)] {
        let mut one = |field: &str, label: &str, v, range| {
            check(&format!("{n}.{field}"), &format!("{label} {c}"), v, range);
        };
        one("pitchX", "Bước X của", q.pitch_x, domain::PITCH);
        one("pitchY", "Bước Y của", q.pitch_y, domain::PITCH);
        one("diameter", "Đường kính lỗ", q.diameter, domain::DIAMETER);
        one("centerX", "Tâm X của", q.center_x, domain::CENTER);
        one("centerY", "Tâm Y của", q.center_y, domain::CENTER);
    }
    let r = &spec.rules;
    check(
        "rules.minHoleGap",
        "Khoảng tối thiểu giữa hai lỗ",
        r.min_hole_gap,
        domain::GAP,
    );
    check(
        "rules.minEdgeGap",
        "Khoảng tối thiểu tới mép",
        r.min_edge_gap,
        domain::GAP,
    );
    for (n, c, q) in [("a", "A", &spec.a), ("b", "B", &spec.b)] {
        if !domain::ROTATIONS.contains(&q.rotation) {
            let mut f = finding(
                "I_ROTATION",
                Severity::Input,
                format!("Hướng của {c} chưa dùng được"),
                format!(
                    "Hướng của {c} đang là {}°. Ứng dụng nhận 0, 90, 180 hoặc 270°.",
                    q.rotation
                ),
            );
            f.key = format!("I_ROTATION:{n}.rotation");
            f.affects = vec![format!("{n}.rotation")];
            out.push(f);
        }
    }
    if r.source.chars().count() > domain::SOURCE {
        let mut f = finding(
            "I_TOO_LONG",
            Severity::Input,
            "Nguồn quy tắc quá dài".into(),
            format!("Nguồn quy tắc nhận tối đa {} ký tự.", domain::SOURCE),
        );
        f.key = "I_TOO_LONG:rules.source".into();
        f.affects = vec!["rules.source".into()];
        out.push(f);
    }
    out
}

/// One distance between a rim and another rim or an edge, before anyone judges it.
struct Gap {
    value: f64,
    holes: Vec<String>,
    edge: Option<&'static str>,
    segment: Option<[Point; 2]>,
    same_center: Option<Point>,
    /// One hole lies wholly in the other, or wholly past the edge.
    swallowed: bool,
    affects: Vec<String>,
}

fn pattern_inputs(c: Cluster) -> impl Iterator<Item = String> {
    let n = c.name().to_lowercase();
    ["pitchX", "pitchY", "diameter", "centerX", "centerY"]
        .into_iter()
        .map(move |f| format!("{n}.{f}"))
}

/// The gap between two rims: the distance of their centres, less both radii.
fn between(a: &Hole, b: &Hole) -> Gap {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let d = length(dx, dy);
    let same = d <= TOUCHING;
    let segment = (!same).then(|| {
        let (ux, uy) = (dx / d, dy / d);
        [
            Point {
                x: a.x + ux * a.r(),
                y: a.y + uy * a.r(),
            },
            Point {
                x: b.x - ux * b.r(),
                y: b.y - uy * b.r(),
            },
        ]
    });
    let mut affects: Vec<String> = Vec::new();
    if a.cluster == b.cluster {
        // A pattern's own holes: its centre and turn move them together.
        affects.extend(pattern_inputs(a.cluster).take(3));
    } else {
        affects.extend(pattern_inputs(a.cluster));
        affects.extend(pattern_inputs(b.cluster));
        affects.push("b.rotation".into());
    }
    Gap {
        value: d - a.r() - b.r(),
        holes: vec![a.id.clone(), b.id.clone()],
        edge: None,
        segment,
        same_center: same.then_some(Point { x: a.x, y: a.y }),
        swallowed: d <= (a.r() - b.r()).abs(),
        affects,
    }
}

/// The gaps from a rim to the four edges: `W/2 ± x − r` and `H/2 ± y − r`.
fn to_edges(h: &Hole, spec: &PlateSpec) -> [Gap; 4] {
    let (w, t, r) = (spec.plate.width / 2.0, spec.plate.height / 2.0, h.r());
    let gap = |edge, value: f64, rim: Point, foot: Point, size: &str| Gap {
        value,
        holes: vec![h.id.clone()],
        edge: Some(edge),
        segment: Some([rim, foot]),
        same_center: None,
        swallowed: value <= -2.0 * r,
        affects: std::iter::once(size.to_string())
            .chain(pattern_inputs(h.cluster))
            .chain([format!("{}.rotation", h.cluster.name().to_lowercase())])
            .collect(),
    };
    let at = |x, y| Point { x, y };
    [
        gap(
            "left",
            w + h.x - r,
            at(h.x - r, h.y),
            at(-w, h.y),
            "plate.width",
        ),
        gap(
            "right",
            w - h.x - r,
            at(h.x + r, h.y),
            at(w, h.y),
            "plate.width",
        ),
        gap(
            "bottom",
            t + h.y - r,
            at(h.x, h.y - r),
            at(h.x, -t),
            "plate.height",
        ),
        gap(
            "top",
            t - h.y - r,
            at(h.x, h.y + r),
            at(h.x, t),
            "plate.height",
        ),
    ]
}

fn edge_name(edge: &str) -> &'static str {
    match edge {
        "left" => "mép trái",
        "right" => "mép phải",
        "top" => "mép trên",
        _ => "mép dưới",
    }
}

/// The finding a gap makes, if it breaks the shape or a rule. The shape is judged first and apart
/// from the rules, so a rule of 0 does not let two holes touch.
fn judge(gap: &Gap, spec: &PlateSpec) -> Option<Finding> {
    let (limit, code, what) = match gap.edge {
        None => (spec.rules.min_hole_gap, "HOLE", "giữa hai mép lỗ"),
        Some(_) => (spec.rules.min_edge_gap, "EDGE", "từ lỗ tới mép phôi"),
    };
    let first = &gap.holes[0];
    let other = match gap.edge {
        None => gap.holes[1].clone(),
        Some(e) => edge_name(e).to_string(),
    };
    let v = gap.value;
    let past = num::length(-v);
    let mut f = if gap.same_center.is_some() {
        finding(
            "G_SAME_CENTER",
            Severity::Geometry,
            format!("{first} và {other} trùng tâm"),
            format!(
                "Hai lỗ {first} và {other} cùng một tâm, nên không có đoạn vật liệu nào để đo giữa chúng."
            ),
        )
    } else if v < -TOUCHING {
        let (code, title, message) = match (gap.edge.is_some(), gap.swallowed) {
            (false, true) => (
                "G_HOLES_CROSS",
                format!("{first} và {other} nằm lồng nhau"),
                format!("Một trong hai lỗ {first} và {other} nằm trọn trong lỗ kia."),
            ),
            (false, false) => (
                "G_HOLES_CROSS",
                format!("{first} cắt vào {other}"),
                format!(
                    "Hai lỗ {first} và {other} chồng lên nhau {past} mm, không còn vật liệu ở giữa."
                ),
            ),
            (true, true) => (
                "G_HOLE_OUTSIDE",
                format!("{first} nằm ngoài phôi"),
                format!("Lỗ {first} ở ngoài hẳn {other} của phôi."),
            ),
            (true, false) => (
                "G_EDGE_CUT",
                format!("{first} vượt {other}"),
                format!("Lỗ {first} cắt qua {other} {past} mm."),
            ),
        };
        finding(code, Severity::Geometry, title, message)
    } else if v <= TOUCHING {
        finding(
            if gap.edge.is_some() {
                "G_EDGE_TOUCH"
            } else {
                "G_HOLES_TOUCH"
            },
            Severity::Geometry,
            format!("{first} chạm {other}"),
            format!("Lỗ {first} tiếp xúc {other}, vật liệu còn lại bằng 0."),
        )
    } else if v < limit - ARITHMETIC_SLACK {
        let shown = num::beside(v, limit, ARITHMETIC_SLACK);
        finding(
            &format!("R_{code}_GAP"),
            Severity::Rule,
            match gap.edge {
                None => format!("{first} và {other} chỉ còn {shown} mm"),
                Some(_) => format!("{first} cách {other} chỉ {shown} mm"),
            },
            format!(
                "Phần vật liệu {what} là {shown} mm. Quy tắc cần ít nhất {} mm, thiếu {} mm.",
                num::dim(limit),
                num::beside(limit - v, 0.0, ARITHMETIC_SLACK),
            ),
        )
    } else {
        return None;
    };
    f.key = match gap.edge {
        None => format!("{}:{first}:{other}", f.code),
        Some(e) => format!("{}:{first}:{e}", f.code),
    };
    f.holes = gap.holes.clone();
    f.edge = gap.edge.map(str::to_string);
    f.segment = gap.segment.clone();
    f.same_center = gap.same_center.clone();
    f.value = Some(v);
    f.affects = gap.affects.clone();
    if f.severity == Severity::Rule {
        f.limit = Some(limit);
        f.shortfall = Some(limit - v);
        f.source = Some(spec.rules.source.clone());
        f.affects.push(
            match gap.edge {
                None => "rules.minHoleGap",
                Some(_) => "rules.minEdgeGap",
            }
            .to_string(),
        );
    }
    f.shown = Shown {
        value: num::beside(v, limit, ARITHMETIC_SLACK),
        limit: num::dim(limit),
        short: if limit > v {
            num::beside(limit - v, 0.0, ARITHMETIC_SLACK)
        } else {
            String::new()
        },
    };
    Some(f)
}

fn tightest(gaps: &[Gap], limit: f64) -> Option<Tightest> {
    let g = gaps.iter().min_by(|a, b| a.value.total_cmp(&b.value))?;
    Some(Tightest {
        value: g.value,
        shown: num::beside(g.value, limit, ARITHMETIC_SLACK),
        limit,
        holes: g.holes.clone(),
        edge: g.edge.map(str::to_string),
        segment: g.segment.clone(),
    })
}

/// The next thousandth of a millimetre at or above `v`, past rounding in `v`.
fn up_to_thousandth(v: f64) -> f64 {
    ((v - ARITHMETIC_SLACK) * 1000.0).ceil() / 1000.0
}

/// The smallest plate, no smaller than the present one, that clears the edge rule with every hole
/// where it is.
pub fn plate_for_edges(spec: &PlateSpec) -> (f64, f64) {
    let reach = |at: fn(&Hole) -> f64| {
        holes(spec)
            .iter()
            .map(|h| at(h).abs() + h.r())
            .fold(0.0, f64::max)
    };
    let least = |r: f64| up_to_thousandth(2.0 * (r + spec.rules.min_edge_gap));
    (
        least(reach(|h| h.x)).max(spec.plate.width),
        least(reach(|h| h.y)).max(spec.plate.height),
    )
}

fn plate_hint(spec: &PlateSpec, findings: &[Finding]) -> Option<PlateHint> {
    let blocking: Vec<&Finding> = findings.iter().filter(|f| f.severity.blocks()).collect();
    // Only where the edges are all that is wrong: a bigger plate moves no hole off another.
    if blocking.is_empty() || blocking.iter().any(|f| f.edge.is_none()) {
        return None;
    }
    let (width, height) = plate_for_edges(spec);
    if width > domain::PLATE.1 || height > domain::PLATE.1 {
        return None;
    }
    // A rule of 0 leaves a hole touching the edge: no plate of the least size is sound.
    if spec.rules.min_edge_gap <= TOUCHING {
        return None;
    }
    Some(PlateHint {
        width,
        height,
        text: format!(
            "Nếu giữ nguyên tâm lỗ và mở phôi đều hai phía, phôi nhỏ nhất đạt quy tắc mép là {} × {} mm.",
            num::dim(width),
            num::dim(height)
        ),
    })
}

/// `R1`'s name in front of a comparison, or nothing.
fn moved_text(diff: Option<&Diff>) -> Option<String> {
    let d = diff?;
    let groups: Vec<String> = d
        .groups
        .iter()
        .filter(|g| g.moved > 0)
        .map(|g| g.text.clone())
        .collect();
    match groups.len() {
        0 => None,
        _ => Some(format!("{}.", groups.join(", "))),
    }
}

fn headline(e: &Evaluation, spec: &PlateSpec, locks: &Locks, turned: bool) -> Headline {
    let moved = moved_text(e.diff.as_ref());
    let say = |rest: String| match &moved {
        Some(m) => format!("{m} {rest}"),
        None => rest,
    };
    let blocking: Vec<&Finding> = e.blocking().collect();
    if !e.input_ok {
        return Headline {
            lead: match blocking.len() {
                1 => blocking[0].message.clone(),
                n => format!("{} số chưa dùng được. Sửa để soát tiếp.", num::count(n)),
            },
            question: None,
        };
    }
    let pairs = blocking.iter().filter(|f| f.edge.is_none()).count();
    let asks_turn = blocking
        .iter()
        .any(|f| f.holes.iter().any(|h| h.starts_with("A.")) && f.holes.len() == 2);
    let question = if pairs > 0 && asks_turn && locks.b_rotation {
        Some("Hỏi khách: thiết bị B có được xoay 90° không?".to_string())
    } else if pairs > 0 {
        e.search
            .as_ref()
            .filter(|s| !s.options.is_empty())
            .map(|_| "Có phương án trong phạm vi được phép. Xem trước rồi quyết định.".to_string())
            .or_else(|| {
                Some("Hỏi khách: có đổi được bước lỗ, tâm hoặc đường kính không?".to_string())
            })
    } else if let Some(h) = &e.plate_hint {
        Some(format!(
            "Hỏi khách hoặc xưởng: phôi có được tăng lên {} × {} mm không?",
            num::dim(h.width),
            num::dim(h.height)
        ))
    } else if turned && blocking.is_empty() {
        Some("Cần khách xác nhận hướng mới của thiết bị B trước khi gửi hỏi giá.".to_string())
    } else if spec.rules.sample && blocking.is_empty() {
        Some("Thay số mẫu bằng quy tắc của xưởng trước khi dựa vào kết quả.".to_string())
    } else {
        None
    };
    let lead = if !e.shape_ok {
        let first = blocking
            .iter()
            .find(|f| f.severity == Severity::Geometry)
            .map_or(String::new(), |f| f.title.clone());
        let more = blocking.len().saturating_sub(1);
        say(match more {
            0 => format!("Hình chưa dựng được: {first}."),
            n => format!("Hình chưa dựng được: {first} và {n} chỗ khác."),
        })
    } else if let Some(t) = e.tightest() {
        let limit = num::dim(t.limit);
        if e.rules_ok {
            say(format!(
                "Đạt quy tắc đã nhập. Chỗ sát nhất còn {} mm, quy tắc cần {limit} mm.",
                t.shown
            ))
        } else {
            say(format!(
                "Phần vật liệu còn lại chỉ {} mm, quy tắc cần {limit} mm.",
                t.shown
            ))
        }
    } else {
        String::new()
    };
    Headline { lead, question }
}

/// Reviews `spec` alone: no comparison and no alternatives.
pub fn review(spec: &PlateSpec) -> Evaluation {
    let mut findings = input_findings(spec);
    let input_ok = findings.is_empty();
    let mut e = Evaluation {
        content_hash: content_hash(spec),
        holes: Vec::new(),
        findings: Vec::new(),
        input_ok,
        shape_ok: false,
        rules_ok: false,
        tightest_hole: None,
        tightest_edge: None,
        plate_hint: None,
        expected_volume: None,
        headline: Headline {
            lead: String::new(),
            question: None,
        },
        diff: None,
        search: None,
    };
    if input_ok {
        let hs = holes(spec);
        let mut pairs = Vec::new();
        for i in 0..hs.len() {
            for j in i + 1..hs.len() {
                pairs.push(between(&hs[i], &hs[j]));
            }
        }
        let edges: Vec<Gap> = hs.iter().flat_map(|h| to_edges(h, spec)).collect();
        findings.extend(pairs.iter().chain(&edges).filter_map(|g| judge(g, spec)));
        findings.sort_by(|a, b| {
            let v = |f: &Finding| f.value.unwrap_or(f64::NEG_INFINITY);
            (a.severity.cmp(&b.severity))
                .then(v(a).total_cmp(&v(b)))
                .then(a.key.cmp(&b.key))
        });
        e.shape_ok = !findings.iter().any(|f| f.severity == Severity::Geometry);
        e.rules_ok = !findings.iter().any(|f| f.severity.blocks());
        e.tightest_hole = tightest(&pairs, spec.rules.min_hole_gap);
        e.tightest_edge = tightest(&edges, spec.rules.min_edge_gap);
        e.plate_hint = plate_hint(spec, &findings);
        e.expected_volume = e.shape_ok.then(|| expected_volume(spec));
        for t in [&e.tightest_hole, &e.tightest_edge].into_iter().flatten() {
            let over = t.value - t.limit;
            if e.rules_ok && t.limit > 0.0 && over < NEAR_LIMIT {
                let what = match &t.edge {
                    None => format!("{} và {}", t.holes[0], t.holes[1]),
                    Some(edge) => format!("{} tới {}", t.holes[0], edge_name(edge)),
                };
                let mut f = finding(
                    "N_NEAR_LIMIT",
                    Severity::Note,
                    format!("{what} đạt nhưng sát ngưỡng"),
                    format!(
                        "Còn {} mm so với ngưỡng {} mm. Đây là kích thước danh nghĩa, chưa trừ dung sai.",
                        t.shown,
                        num::dim(t.limit)
                    ),
                );
                f.key = format!("N_NEAR_LIMIT:{}", t.edge.as_deref().unwrap_or("holes"));
                f.holes = t.holes.clone();
                f.edge = t.edge.clone();
                f.segment = t.segment.clone();
                f.value = Some(t.value);
                f.limit = Some(t.limit);
                f.shown = Shown {
                    value: t.shown.clone(),
                    limit: num::dim(t.limit),
                    short: String::new(),
                };
                findings.push(f);
            }
        }
        e.holes = hs;
    }
    if spec.rules.sample {
        let mut f = finding(
            "W_SAMPLE_RULES",
            Severity::Caution,
            "Đang dùng quy tắc mẫu".into(),
            "Hai ngưỡng này chỉ để thử ứng dụng. Nhập số của xưởng và ghi nguồn trước khi dựa vào kết quả.".into(),
        );
        f.affects = vec!["rules.minHoleGap".into(), "rules.minEdgeGap".into()];
        f.source = Some(spec.rules.source.clone());
        findings.push(f);
    } else if spec.rules.source.trim().is_empty() {
        let mut f = finding(
            "W_NO_RULE_SOURCE",
            Severity::Caution,
            "Quy tắc chưa ghi nguồn".into(),
            "Ghi ai đưa ra hai ngưỡng này và khi nào, để người nhận biết chúng từ đâu.".into(),
        );
        f.affects = vec!["rules.source".into()];
        findings.push(f);
    }
    e.findings = findings;
    e
}

/// Reviews `spec`, compares it with `baseline`, and where it fails looks for an alternative among
/// what `locks` leave open.
pub fn evaluate(spec: &PlateSpec, locks: &Locks, baseline: Option<&Baseline>) -> Evaluation {
    let mut e = review(spec);
    let mut turned = false;
    if let Some(base) = baseline {
        e.diff = Some(diff(base, spec));
        for (c, was, now) in [
            ("A", base.spec.a.rotation, spec.a.rotation),
            ("B", base.spec.b.rotation, spec.b.rotation),
        ] {
            if was == now {
                continue;
            }
            turned |= c == "B";
            let mut f = finding(
                "W_DEVICE_TURNED",
                Severity::Caution,
                format!("Hướng thiết bị {c} đổi {was}° → {now}°"),
                format!(
                    "So với {}, thiết bị {c} được xoay. Cần kiểm tra cổng nối, đường dây, chiều lắp và khoảng thao tác với khách.",
                    base.label
                ),
            );
            f.key = format!("W_DEVICE_TURNED:{c}");
            f.affects = vec![format!("{}.rotation", c.to_lowercase())];
            f.holes = e
                .holes
                .iter()
                .filter(|h| h.cluster.name() == c)
                .map(|h| h.id.clone())
                .collect();
            e.findings.push(f);
        }
        e.findings.sort_by_key(|f| f.severity);
    }
    if e.input_ok && !e.passes() {
        e.search = Some(search(spec, locks));
    }
    e.headline = headline(&e, spec, locks, turned);
    e
}
