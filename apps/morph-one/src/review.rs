//! Whether the bars can turn: first what the figures alone say, then what the kernel measures on
//! the solids as they turn.
//!
//! Two neighbours are tried turning at once the same way, at once opposite ways, and one alone, at
//! angles [`STEP`] apart: a bar is the same solid every half turn, so those are all the ways two
//! bars that move together can stand. What lies between two of those angles is not tried. Beside
//! that, the room a whole turn of a bar is held in is measured against its neighbours' and the
//! tray: where such rooms stand apart no angle can bring the nominal solids together.

use std::time::Instant;

use lightdock::review::{Finding, Severity};
use serde::Serialize;
use springrep::{
    ctx::{self, Ctx},
    math::{Aabb, Transform},
    overlap::{Body, Meeting},
    topo::Brep,
};

use crate::build::{Digit, Failure, TRAY, at, digit, moved, placing};
use crate::spec::{DigitSpec, FIGURES, SEGMENTS, content_hash, domain, mm};

/// How far a gap set by the figures themselves may come out below them, by rounding.
const EPS: f64 = 1e-6;
/// From one angle tried to the next, in degrees.
pub const STEP: f64 = 5.0;
/// How many angles are tried, both ends of the half turn among them.
pub const POSITIONS: usize = 37;

/// The bars that come to a corner side by side, and the two pairs in line, by place in
/// [`SEGMENTS`].
pub const NEIGHBOURS: [(usize, usize); 10] = [
    (0, 1),
    (0, 5),
    (1, 2),
    (1, 6),
    (2, 3),
    (2, 6),
    (3, 4),
    (4, 5),
    (4, 6),
    (5, 6),
];

/// What is never looked at here.
pub const NOT_CHECKED: [&str; 8] = [
    "Các góc nằm giữa hai góc đã thử: kiểm tra rời rạc không chứng minh cả hành trình",
    "Động cơ, trục, ổ đỡ, truyền động và dây: mô hình chưa có các phần này",
    "Lực, mô-men, tốc độ, độ rơ và độ võng khi lật",
    "Dung sai, độ co và khả năng in hoặc gia công",
    "Độ bền, độ cứng và mài mòn",
    "Độ sáng, độ tương phản và khả năng đọc thật",
    "Thời gian lật và khớp nhịp với firmware: mẫu chỉ là số thứ tự",
    "An toàn điện, nhiệt và phù hợp tiêu chuẩn",
];

/// How two bars turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// Both at once, right-handed about +x and +y, or both the other way.
    Alike,
    /// Both at once, one right-handed and one left-handed.
    Opposite,
    /// The first alone, the second at rest.
    First,
    Second,
}

impl Way {
    pub const ALL: [Way; 4] = [Way::Alike, Way::Opposite, Way::First, Way::Second];

    /// The angles of the two bars when the ones that turn have turned by `t`.
    pub fn angles(self, t: f64) -> [f64; 2] {
        match self {
            Way::Alike => [t, t],
            Way::Opposite => [t, -t],
            Way::First => [t, 0.0],
            Way::Second => [0.0, t],
        }
    }

    pub fn words(self, a: &str, b: &str) -> String {
        match self {
            Way::Alike => "lật cùng lúc, cùng chiều".into(),
            Way::Opposite => "lật cùng lúc, ngược chiều".into(),
            Way::First => format!("chỉ {a} lật"),
            Way::Second => format!("chỉ {b} lật"),
        }
    }
}

/// What was seen of two parts over the angles tried.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub a: &'static str,
    pub b: &'static str,
    /// None for a bar turning in the tray.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub way: Option<Way>,
    /// The least gap at an angle tried, nothing where they met.
    pub gap_mm: f64,
    /// The angle of it, or of the most room shared.
    pub at_degrees: f64,
    /// The gap with both at rest.
    pub rest_gap_mm: f64,
    /// The most room shared at one angle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_mm3: Option<f64>,
    /// At how many of the angles tried they share room, and the first and last of those.
    pub hits: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_to_degrees: Option<[f64; 2]>,
    pub ok: bool,
}

/// How often two parts met, over every way they were turned.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Every {
    pub ways: usize,
    /// At how many angles, all ways together.
    pub tried: usize,
    pub hits: usize,
    /// The first and the last angle at which any of the ways brought them together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_to_degrees: Option<[f64; 2]>,
}

/// Two parts in one line: the way of turning them that went worst, and what all ways gave. The
/// ways that share the most room at one angle need not be the ones that meet over the widest range,
/// so the range of one of them alone would tell too little.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worst {
    #[serde(flatten)]
    pub run: Run,
    pub every_way: Every,
}

/// Whether `o` went worse than `w`: it failed, it shared more room, it met at more angles, or it
/// came nearer.
fn worse(o: &Run, w: &Run) -> bool {
    let (p, q) = (o.shared_mm3.unwrap_or(0.0), w.shared_mm3.unwrap_or(0.0));
    if o.ok != w.ok {
        w.ok
    } else if (p - q).abs() > 1e-9 * p.max(q) {
        p > q
    } else if o.hits != w.hits {
        o.hits > w.hits
    } else {
        o.gap_mm < w.gap_mm - 1e-9
    }
}

/// Sums up `runs`, in which those of the same two parts stand together.
fn summed(runs: &[Run], positions: usize) -> Vec<Worst> {
    let of = |r: &Run| (r.a, r.b);
    let same = runs.chunk_by(|p, q| of(p) == of(q));
    same.map(|all| {
        let run = all
            .iter()
            .fold(&all[0], |w, o| if worse(o, w) { o } else { w });
        let ends = all.iter().filter_map(|r| r.from_to_degrees);
        Worst {
            run: run.clone(),
            every_way: Every {
                ways: all.len(),
                tried: all.len() * positions,
                hits: all.iter().map(|r| r.hits).sum(),
                from_to_degrees: ends.reduce(|p, q| [p[0].min(q[0]), p[1].max(q[1])]),
            },
        }
    })
    .collect()
}

/// The gap between the rooms that whole turns are held in: of two bars, or of a bar and the tray.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Swept {
    pub a: &'static str,
    pub b: &'static str,
    /// Nothing where they meet.
    pub gap_mm: f64,
    pub apart: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Motion {
    pub step_degrees: f64,
    pub positions: usize,
    /// How many placed pairs were tried.
    pub tried: usize,
    pub pairs: Vec<Run>,
    /// The same two by two.
    pub worst: Vec<Worst>,
    pub tray: Vec<Run>,
    pub swept: Vec<Swept>,
    /// The pairs left out because their rooms stand farther apart than any rule asks, and how far
    /// at least.
    pub far_pairs: usize,
    pub far_mm: f64,
}

impl Motion {
    pub fn runs(&self) -> impl Iterator<Item = &Run> {
        self.pairs.iter().chain(&self.tray)
    }

    /// The least gap at an angle tried.
    pub fn least_gap(&self) -> f64 {
        self.runs().map(|r| r.gap_mm).fold(f64::INFINITY, f64::min)
    }

    /// Whether every room a turn is held in stands clear of its neighbours'.
    pub fn swept_apart(&self) -> bool {
        self.swept.iter().all(|s| s.apart)
    }
}

/// A digit examined: its findings, and where its figures make a shape, the solids and what was
/// measured on them.
#[derive(Clone, Debug)]
pub struct Examined {
    pub content_hash: String,
    pub findings: Vec<Finding>,
    pub made: Option<(Digit, Motion)>,
    pub milliseconds: f64,
}

impl Examined {
    pub fn blocking(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|f| f.severity.blocks())
    }

    pub fn passes(&self) -> bool {
        self.made.is_some() && self.blocking().next().is_none()
    }

    /// How the digit stands: a word for a program to go by.
    pub fn status(&self) -> &'static str {
        let has = |s| self.findings.iter().any(|f| f.severity == s);
        if has(Severity::Input) {
            "badFigures"
        } else if has(Severity::Geometry) {
            "noShape"
        } else if has(Severity::Rule) {
            "breaksRules"
        } else {
            "meetsRules"
        }
    }
}

/// What a part is called.
pub fn named(id: &str) -> String {
    if id == TRAY {
        "Khung".into()
    } else {
        format!("Thanh {id}")
    }
}

/// Every figure out of its range, and every word too long.
fn inputs(d: &DigitSpec) -> Vec<Finding> {
    let whole = serde_json::to_value(d).expect("a digit is JSON");
    let mut out = Vec::new();
    for (path, name, (lo, hi)) in &FIGURES {
        let at = whole.pointer(&format!("/{}", path.replace('.', "/")));
        // What is no number JSON writes as null.
        let v = at.and_then(serde_json::Value::as_f64);
        if !v.is_some_and(|v| (*lo..=*hi).contains(&v)) {
            let said = v.map_or("không phải số".into(), mm);
            let m = format!("{name} là {said}, cần từ {} đến {}.", mm(*lo), mm(*hi));
            let f = Finding::new("range", Severity::Input, "Số ngoài khoảng", m);
            out.push(f.by(&[path]));
        }
    }
    if d.rules.source.chars().count() > domain::SOURCE {
        let m = format!("Nguồn ngưỡng dài tối đa {} ký tự.", domain::SOURCE);
        let f = Finding::new("range", Severity::Input, "Chữ quá dài", m);
        out.push(f.by(&["rules.source"]));
    }
    out
}

/// Why the figures make no digit, if they do not.
fn shapes(d: &DigitSpec) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut no = |ok: bool, figures: &[&'static str], m: String| {
        if !ok {
            let f = Finding::new("shape", Severity::Geometry, "Không thành khối", m);
            out.push(f.by(figures));
        }
    };
    no(
        d.bar.length - d.bar.width > 1e-3,
        &["bar.length", "bar.width"],
        "Thanh phải dài hơn bề rộng của nó thì hai mũi nhọn 45° mới có chỗ.".into(),
    );
    no(
        d.tray.depth - d.bar.thickness / 2.0 > EPS,
        &["tray.depth", "bar.thickness"],
        format!(
            "Đáy khung cách trục {} mm, trong khi nửa bề dày thanh đã là {} mm.",
            mm(d.tray.depth),
            mm(d.bar.thickness / 2.0)
        ),
    );
    out
}

/// What the figures of `d` say without making it.
pub fn figures(d: &DigitSpec) -> Vec<Finding> {
    let mut out = inputs(d);
    if out.is_empty() {
        out = shapes(d);
    }
    out
}

/// Tries `a` and `b` at every angle, `place` saying where each stands at it.
fn run(
    ctx: &Ctx,
    [a, b]: [(&'static str, &Body); 2],
    way: Option<Way>,
    least: f64,
    place: impl Fn(f64) -> [Transform; 2],
) -> springrep::Result<Run> {
    let mut gap = (f64::INFINITY, 0.0);
    let (mut most, mut hits, mut ends) = ((0.0, 0.0), 0, None);
    let mut rest = 0.0;
    for i in 0..POSITIONS {
        let t = STEP * i as f64;
        let [pa, pb] = place(t);
        let is = match ctx::overlap::meeting(ctx, a.1, b.1, &pb.then(&pa.inverse()))? {
            Meeting::Shared(v) => {
                hits += 1;
                ends = Some([ends.map_or(t, |e: [f64; 2]| e[0]), t]);
                // The middle angle of a run of the same comes out of rounding: take the first.
                if v > most.0 * (1.0 + 1e-9) {
                    most = (v, t);
                }
                0.0
            }
            Meeting::Touching => 0.0,
            Meeting::Apart(gap) => gap,
        };
        if i == 0 {
            rest = is;
        }
        if is < gap.0 - 1e-9 {
            gap = (is, t);
        }
    }
    let shared = (hits > 0).then_some(most.0);
    Ok(Run {
        a: a.0,
        b: b.0,
        way,
        gap_mm: gap.0,
        at_degrees: if hits > 0 { most.1 } else { gap.1 },
        rest_gap_mm: rest,
        shared_mm3: shared,
        hits,
        from_to_degrees: ends,
        ok: hits == 0 && gap.0 >= least - EPS,
    })
}

fn box_gap(a: &Aabb, b: &Aabb) -> f64 {
    let (p, q) = (a.min - b.max, b.min - a.max);
    let along = |p: f64, q: f64| p.max(q).max(0.0);
    along(p.x, q.x)
        .hypot(along(p.y, q.y))
        .hypot(along(p.z, q.z))
}

/// Turns the bars of `made`, and measures how near they come to each other and to the tray.
pub fn motion(ctx: &Ctx, d: &DigitSpec, made: &Digit) -> springrep::Result<Motion> {
    let bar = Body::new(made.shape.whole.as_ref().clone())?;
    let room = Body::new(made.shape.swept.as_ref().clone())?;
    // The axes all lie at one height, and the rooms are as far apart as their cuts there.
    let section = Body::new(made.shape.section.as_ref().clone())?;
    let tray = Body::new(made.tray.as_ref().clone())?;
    let least = d.rules.min_gap;
    let mut boxes = Vec::new();
    for k in 0..SEGMENTS.len() {
        let there = moved(&made.shape.swept, &placing(d, k, 0.0));
        boxes.push(ctx::measure::bbox(ctx, &there)?);
    }
    let (mut pairs, mut rooms) = (Vec::new(), Vec::new());
    let (mut far_pairs, mut far_mm) = (0, f64::INFINITY);
    let mut swept = |a, b, [one, other]: [&Body; 2], rel: &Transform| -> springrep::Result<()> {
        let gap = match ctx::overlap::meeting(ctx, one, other, rel)? {
            Meeting::Shared(_) | Meeting::Touching => 0.0,
            Meeting::Apart(gap) => gap,
        };
        rooms.push(Swept {
            a,
            b,
            gap_mm: gap,
            apart: gap > EPS,
        });
        Ok(())
    };
    for a in 0..SEGMENTS.len() {
        for b in a + 1..SEGMENTS.len() {
            // Bars whose rooms' boxes stand apart by more than is asked never come nearer.
            let away = box_gap(&boxes[a], &boxes[b]);
            if !NEIGHBOURS.contains(&(a, b)) && away > least.max(EPS) {
                far_pairs += 1;
                far_mm = far_mm.min(away);
                continue;
            }
            let two = [(SEGMENTS[a], &bar), (SEGMENTS[b], &bar)];
            for way in Way::ALL {
                let place = |t: f64| {
                    let [s, u] = way.angles(t);
                    [placing(d, a, s), placing(d, b, u)]
                };
                pairs.push(run(ctx, two, Some(way), least, place)?);
            }
            let rel = placing(d, b, 0.0).then(&placing(d, a, 0.0).inverse());
            swept(SEGMENTS[a], SEGMENTS[b], [&section, &section], &rel)?;
        }
    }
    let mut walls = Vec::new();
    for (k, id) in SEGMENTS.into_iter().enumerate() {
        let place = |t: f64| [placing(d, k, t), Transform::IDENTITY];
        let two = [(id, &bar), (TRAY, &tray)];
        walls.push(run(ctx, two, None, least, place)?);
        swept(id, TRAY, [&room, &tray], &placing(d, k, 0.0).inverse())?;
    }
    Ok(Motion {
        step_degrees: STEP,
        positions: POSITIONS,
        tried: (pairs.len() + walls.len()) * POSITIONS,
        worst: summed(&pairs, POSITIONS),
        pairs,
        tray: walls,
        swept: rooms,
        far_pairs,
        far_mm: if far_pairs > 0 { far_mm } else { 0.0 },
    })
}

/// The room that two parts share with the bars at `angles`: which two, how much and where.
#[derive(Clone, Debug)]
pub struct Met {
    pub a: &'static str,
    pub b: &'static str,
    pub shared_mm3: f64,
    pub room: Brep,
}

/// How many pairs [`met`] tries: any two bars, and each bar in the tray.
pub const PAIRS: usize = 28;

/// What the bars run into standing at `angles`, in degrees.
pub fn met(
    ctx: &Ctx,
    d: &DigitSpec,
    made: &Digit,
    angles: &[f64; 7],
) -> springrep::Result<Vec<Met>> {
    let stand: Vec<Brep> = (0..SEGMENTS.len())
        .map(|k| moved(&made.shape.whole, &placing(d, k, angles[k])))
        .collect();
    let mut out = Vec::new();
    let mut one = |a: usize, b: &'static str, other: &Brep| -> springrep::Result<()> {
        if let Meeting::Shared(v) = ctx::overlap::between(ctx, &stand[a], other)? {
            out.push(Met {
                a: SEGMENTS[a],
                b,
                shared_mm3: v,
                room: ctx::boolean::intersection(ctx, &stand[a], other)?,
            });
        }
        Ok(())
    };
    for a in 0..SEGMENTS.len() {
        for b in a + 1..SEGMENTS.len() {
            one(a, SEGMENTS[b], &stand[b])?;
        }
        one(a, TRAY, &made.tray)?;
    }
    Ok(out)
}

/// What is measured, as findings where it is wrong: one of any two parts, however many ways of
/// turning them fail.
fn faults(d: &DigitSpec, m: &Motion) -> Vec<Finding> {
    let mut out = Vec::new();
    let tray = summed(&m.tray, m.positions);
    for Worst { run: r, every_way } in m.worst.iter().chain(&tray).filter(|w| !w.run.ok) {
        let (a, b) = (named(r.a), named(r.b));
        let how = match r.way {
            Some(w) => format!("khi {}", w.words(&named(r.a), &named(r.b)).to_lowercase()),
            None => format!("khi {} lật", a.to_lowercase()),
        };
        let figures: &[&'static str] = if r.b == TRAY {
            &["tray.side", "tray.depth"]
        } else {
            &["bar.gap", "bar.thickness"]
        };
        let mut f = if let (Some(v), Some([from, to])) = (r.shared_mm3, every_way.from_to_degrees) {
            let rest = if r.rest_gap_mm > EPS {
                format!(" Khi đứng yên chúng cách nhau {} mm.", mm(r.rest_gap_mm))
            } else {
                String::new()
            };
            let over = if every_way.ways > 1 {
                format!("Qua {} cách lật đã thử, chúng", every_way.ways)
            } else {
                "Chúng".into()
            };
            let text = format!(
                "{how}, cùng chiếm tới {} mm³ ở {}°. {over} đụng nhau ở {} trong {} tư thế, các góc từ {}° tới {}°.{rest}",
                mm(v),
                mm(r.at_degrees),
                every_way.hits,
                every_way.tried,
                mm(from),
                mm(to),
            );
            let mut f = Finding::new(
                "turnCollision",
                Severity::Rule,
                format!("{a} đụng {}", b.to_lowercase()),
                capital(&text),
            );
            f.unit = "mm3";
            f.at(v, 0.0)
        } else {
            let text = format!(
                "{how}, khe nhỏ nhất đo được là {} mm ở {}°, cần ít nhất {} mm.",
                mm(r.gap_mm),
                mm(r.at_degrees),
                mm(d.rules.min_gap)
            );
            Finding::new(
                "turnClearance",
                Severity::Rule,
                format!("{a} sát {} khi lật", b.to_lowercase()),
                capital(&text),
            )
            .at(r.gap_mm, d.rules.min_gap)
        };
        f = f.of(&[r.a, r.b]).by(figures);
        out.push(f);
    }
    out
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// What to bear in mind whatever was found.
fn cautions(d: &DigitSpec, m: &Motion) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut mind = |code, title: &str, message: String| {
        out.push(Finding::new(code, Severity::Caution, title, message));
    };
    let met: Vec<String> = m
        .swept
        .iter()
        .filter(|s| !s.apart)
        // Told of as a collision already.
        .filter(|s| !m.runs().any(|r| (r.a, r.b) == (s.a, s.b) && r.hits > 0))
        .map(|s| format!("{} và {}", named(s.a), named(s.b).to_lowercase()))
        .collect();
    if !met.is_empty() {
        let text = format!(
            "Vùng quét giao nhau: {}. Các góc đã thử không thấy va chạm, nhưng chưa loại trừ được ở góc chưa thử.",
            met.join("; ")
        );
        mind("sweptMeets", "Vùng quét còn giao nhau", text);
    }
    let text = format!(
        "Đã thử {} vị trí: mỗi cặp ở {} góc, cách nhau {}°. Kiểm tra rời rạc không chứng minh toàn hành trình.",
        m.tried,
        m.positions,
        mm(m.step_degrees)
    );
    mind("discrete", "Chỉ thử ở các góc rời rạc", text);
    if d.rules.sample {
        let text = "Mọi kích thước và khe tối thiểu chỉ để minh họa. Mô hình chưa có trục, ổ đỡ hay động cơ.";
        mind("sampleRules", "Số liệu minh họa", text.into());
    }
    out
}

/// Examines `d`: its figures, and where they make a shape, its solids as they turn.
pub fn examine(ctx: &Ctx, d: &DigitSpec) -> Result<Examined, Failure> {
    let t = Instant::now();
    let mut findings = figures(d);
    let made = if findings.is_empty() {
        let made = digit(ctx, d)?;
        let m = motion(ctx, d, &made).map_err(at("Thử lật thanh"))?;
        findings = faults(d, &m);
        findings.extend(cautions(d, &m));
        Some((made, m))
    } else {
        None
    };
    Ok(Examined {
        content_hash: content_hash(d),
        findings,
        made,
        milliseconds: t.elapsed().as_secs_f64() * 1e3,
    })
}
