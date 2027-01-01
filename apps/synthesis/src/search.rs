//! Tries sizes until some keep to every limit, or shows that none can.

use parametric::expr::{number, said};
use parametric::model::{Model, SCHEMA};
use parametric::problem::Problem;
use parametric::target::{Segment, Target};
use serde_json::{Value, json};

use crate::law::{Law, Moved};
use crate::layout::{AXES, Frame, Layout, ROD, least_base, model};
use crate::limits::{Limits, STEPS, STRETCHES};
use crate::profile::{Drawn, Sizes, drawn, tidy};

/// Places of a segment at which a figure is looked for before it is looked for more closely.
pub(crate) const PLACES: usize = 200;
/// What the arcs of a wall may take of the least tolerance of the target.
pub(crate) const SHARE: f64 = 0.1;
/// What a pressure angle has to stay below its limit for a proof over stretches of the turn to show
/// it, degrees.
const TO_SHOW: f64 = 0.05;

/// How the search went.
#[derive(Clone, Debug, PartialEq)]
pub struct Search {
    pub tried: usize,
    pub fitting: usize,
    pub budget: usize,
    /// How many there are to try.
    pub space: usize,
    /// How many of those tried went over which limit.
    pub over: Vec<(&'static str, usize)>,
}

impl Search {
    pub fn told(&self) -> Value {
        let over = self.over.iter().map(|(k, n)| (k.to_string(), json!(n)));
        json!({
            "tried": self.tried,
            "fitting": self.fitting,
            "budget": self.budget,
            "space": self.space,
            "over": over.collect::<serde_json::Map<_, _>>(),
        })
    }
}

/// A mechanism, and all that is to be said of how it came about.
#[derive(Clone, Debug)]
pub struct Made {
    pub model: Model,
    pub search: Search,
    pub chosen: Vec<Value>,
    pub cams: Vec<Value>,
    pub assumptions: Vec<Value>,
}

#[derive(Clone, Debug)]
pub enum Refused {
    /// It is shown that nothing of this kind keeps to the limits.
    Infeasible(Vec<Problem>),
    /// All that the budget allowed was tried, and none does. There may be one.
    Exhausted {
        search: Search,
        nearest: Value,
        problem: Box<Problem>,
    },
}

/// What is known of the three laws before any size is.
pub(crate) struct Need {
    laws: [Law; 3],
    /// The tangent of the largest pressure angle.
    steep: f64,
    /// The least radius of the roller's axis for which no push is steeper than that.
    base: f64,
}

impl Need {
    fn of(t: &Target, l: &Limits) -> Need {
        let laws = [0, 1, 2].map(|k| Law::of(t, k));
        let steep = l.pressure_angle.is.to_radians().tan();
        let need = |m: &Moved| m.d.abs() / steep - m.s;
        let base = laws.iter().map(|law| law.greatest(PLACES, need).2);
        let base = base.fold(0.0, f64::max);
        Need { laws, steep, base }
    }

    fn strokes(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| self.laws[k].stroke)
    }

    fn longest(&self) -> f64 {
        self.strokes().into_iter().fold(0.0, f64::max)
    }
}

/// The most the radius of the roller's axis may be, and which limit says so.
fn most_base(l: &Limits, longest: f64) -> (f64, &'static str) {
    let by_cam = l.cam_diameter.is / 2.0 - longest + l.roller_radius.is[1];
    if by_cam < l.base_radius.is[1] {
        (by_cam, "camDiameterMm")
    } else {
        (l.base_radius.is[1], "baseRadiusMm")
    }
}

/// `m` brought into one turn, degrees.
fn degrees(angle: f64) -> f64 {
    let a = tidy(angle.to_degrees());
    if a >= 360.0 { a - 360.0 } else { a }
}

fn on(s: &Segment, index: usize, angle: f64) -> Value {
    json!({
        "angle": number(degrees(angle)),
        "segment": { "index": index, "id": s.id, "kind": s.kind.name() },
    })
}

/// Why no mechanism of this kind can do it, where that is certain.
fn hopeless(t: &Target, l: &Limits, need: &Need) -> Vec<Problem> {
    let mut out = Vec::new();
    let (most, by) = most_base(l, need.longest());
    // The push is the steeper the nearer the roller is to the shaft. So where it is too steep at the
    // farthest that is allowed, it is at every other.
    for (k, law) in need.laws.iter().enumerate() {
        for (i, leg) in law.legs.iter().enumerate() {
            let one = Law {
                legs: vec![*leg],
                ..law.clone()
            };
            let (_, m, base) = one.greatest(PLACES, |m| m.d.abs() / need.steep - m.s);
            if leg.is_still() || base <= most {
                continue;
            }
            let s = &t.segments[i];
            let far = (most + m.s).max(0.0);
            let (is, limit) = (m.d.abs().atan2(far).to_degrees(), l.pressure_angle.is);
            // How fast it has to go falls with how long the segment is.
            let long = (s.to - s.from) * m.d.abs() / (need.steep * far.max(1e-9));
            let axis = AXES[k];
            let why = format!(
                "Đoạn “{}” ({}° đến {}°) bắt cam {} đi {} mm trong {}°: ở {}° góc áp lực là {}° dù bán kính đường tâm con lăn đã lớn nhất được phép, {} mm ({by}). Giới hạn là {}°, cần bán kính trên {} mm, thêm vài phần trăm cho sai lệch của các cung vẽ.",
                s.id,
                said(s.from),
                said(s.to),
                axis.to_uppercase(),
                said((leg.end - leg.start).abs()),
                said(s.to - s.from),
                said(degrees(m.angle)),
                said(two(is)),
                said(two(most)),
                said(limit),
                said(up(base)),
            );
            let mut fix = String::new();
            if long < 360.0 {
                fix = format!(
                    "Kéo dài đoạn này lên khoảng {}° trở lên, hoặc rút ngắn quãng đường, ",
                    said(long.ceil())
                );
            }
            fix += &format!(
                "hoặc nới {by} hay pressureAngleDeg nếu cam to hơn, dốc hơn là chấp nhận được."
            );
            let mut details = on(s, i, m.angle);
            details["cam"] = json!(axis);
            details["from"] = number(s.from);
            details["to"] = number(s.to);
            details["travelMm"] = number(tidy(leg.end - leg.start));
            details["pressureAngleDeg"] = number(tidy(is));
            details["limitDeg"] = number(limit);
            details["baseRadiusMm"] =
                json!({ "needed": number(tidy(base)), "most": number(tidy(most)), "limit": by });
            details["segmentDegAtLeast"] = (long < 360.0).then(|| long.ceil()).into();
            out.push(
                Problem::new(
                    "pressure_angle_exceeded",
                    format!("target.segments.{i}"),
                    why,
                    fix,
                )
                .with(details),
            );
        }
    }
    let least = least_base(l.roller_radius.is[0], l.gap.is);
    // With a cam as wide as it may be: what is left between its lowest place and the shaft.
    let heel = l.cam_diameter.is / 2.0 - need.longest();
    let bare = least_base(l.roller_radius.is[0], l.gap.is) - l.roller_radius.is[0];
    let small = (least > l.base_radius.is[1], heel < bare.min(least));
    if out.is_empty() && (small.0 || small.1) {
        let by = if small.0 {
            "baseRadiusMm"
        } else {
            "camDiameterMm"
        };
        let m = format!(
            "Cam không có chỗ cho trục: đường tâm con lăn cần cách trục ít nhất {} mm, cộng hành trình {} mm.",
            said(up(least)),
            said(two(need.longest()))
        );
        let fix = format!("Tăng {by}, hoặc giảm bán kính con lăn, hoặc rút ngắn hành trình.");
        let p = Problem::new("cam_too_small", format!("limits.{by}"), m, fix);
        out.push(p.with(json!({
            "baseRadiusMm": { "needed": number(tidy(least)), "most": number(l.base_radius.is[1]) },
            "camDiameterMm": number(l.cam_diameter.is),
            "strokeMm": number(tidy(need.longest())),
        })));
    }
    if let Some(room) = l.room.is.filter(|_| out.is_empty()) {
        // No size of it is less for a larger radius, so this is the least there can be.
        let base = least.max(need.base).max(l.base_radius.is[0]);
        let is = Layout::of(frame(l, need, base, l.roller_radius.is[0])).room();
        for (k, axis) in AXES.iter().enumerate() {
            if is[k] > room[k] {
                let m = format!(
                    "Cụm nhỏ nhất của kiểu này đã dài {} mm theo {}, giới hạn là {} mm.",
                    said(up(is[k])),
                    axis.to_uppercase(),
                    said(room[k])
                );
                let fix = "Nới roomMm, hoặc rút ngắn hành trình, hoặc cho góc áp lực lớn hơn.";
                let p = Problem::new("room_too_small", format!("limits.roomMm.{k}"), m, fix);
                out.push(
                    p.with(json!({ "needed": number(tidy(is[k])), "limit": number(room[k]) })),
                );
            }
        }
    }
    out.truncate(parametric::model::MAX_PROBLEMS);
    out
}

fn two(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn up(v: f64) -> f64 {
    (v * 100.0).ceil() / 100.0
}

fn frame(l: &Limits, need: &Need, base: f64, roller: f64) -> Frame {
    Frame {
        sizes: Sizes { base, roller },
        strokes: need.strokes(),
        thick: l.cam_thickness.is,
        gap: l.gap.is,
        play: l.play.is,
    }
}

/// The figures from `from` to `to`, `step` apart.
fn steps([from, to]: [f64; 2], step: f64) -> Vec<f64> {
    let n = ((to - from) / step + 1e-9).floor() as usize;
    (0..=n).map(|k| from + k as f64 * step).collect()
}

/// The first sizes that keep to every limit, with what was worked out to find them.
pub(crate) struct Fitting {
    need: Need,
    pub(crate) sizes: Sizes,
    walls: [Drawn; 3],
    within: f64,
    search: Search,
}

/// Looks for a mechanism that brings the tool of `t` along it and keeps to `l`, trying no more than
/// `budget` of them.
pub fn synthesize(t: &Target, l: &Limits, budget: usize) -> Result<Made, Refused> {
    let f = sized(t, l, budget)?;
    Ok(made(t, l, f.need, f.sizes, f.walls, f.within, f.search))
}

pub(crate) fn sized(t: &Target, l: &Limits, budget: usize) -> Result<Fitting, Refused> {
    let need = Need::of(t, l);
    let never = hopeless(t, l, &need);
    if !never.is_empty() {
        return Err(Refused::Infeasible(never));
    }
    let mut all = Vec::new();
    for base in steps(l.base_radius.is, STEPS[0]) {
        for roller in steps(l.roller_radius.is, STEPS[1]) {
            all.push(Sizes { base, roller });
        }
    }
    // The smallest first; of two as small the one with the larger roller.
    let small = |s: &Sizes| s.base + s.roller;
    all.sort_by(|a, b| {
        small(a)
            .total_cmp(&small(b))
            .then(b.roller.total_cmp(&a.roller))
    });
    let mut search = Search {
        tried: 0,
        fitting: 0,
        budget,
        space: all.len(),
        over: [
            "pressureAngleDeg",
            "curvatureMm",
            "camDiameterMm",
            "besideShaft",
            "roomMm",
            "stretches",
        ]
        .map(|n| (n, 0))
        .to_vec(),
    };
    let strokes = need.strokes();
    // How sharply the way of a roller's axis bends hangs on the radius alone.
    let mut bends: Vec<(f64, f64)> = Vec::new();
    let mut nearest: Option<(f64, Sizes, Vec<&'static str>)> = None;
    let mut fitting = Vec::new();
    for s in all.into_iter().take(budget) {
        search.tried += 1;
        let bend = match bends.iter().find(|b| b.0 == s.base) {
            Some(b) => b.1,
            None => {
                let one = |law: &Law| law.greatest(PLACES, |m| s.bend(m)).2;
                let b = need.laws.iter().map(one).fold(0.0, f64::max);
                bends.push((s.base, b));
                b
            }
        };
        let far = s.base + need.longest() - s.roller;
        let room = Layout::of(frame(l, &need, s.base, s.roller)).room();
        let least = least_base(s.roller, l.gap.is);
        // By how much of itself each limit is gone over.
        let over = [
            need.base / s.base - 1.0,
            (l.curvature.is + s.roller) * bend - 1.0,
            2.0 * far / l.cam_diameter.is - 1.0,
            least / s.base - 1.0,
            l.room.is.map_or(-1.0, |m| {
                let k = (0..3).map(|k| room[k] / m[k] - 1.0);
                k.fold(-1.0, f64::max)
            }),
        ];
        let wrong: Vec<usize> = (0..over.len()).filter(|&k| over[k] > 1e-12).collect();
        if wrong.is_empty() {
            fitting.push(s);
            continue;
        }
        let by: f64 = wrong.iter().map(|&k| over[k]).sum();
        for &k in &wrong {
            search.over[k].1 += 1;
        }
        if nearest.as_ref().is_none_or(|n| by < n.0) {
            let names = wrong.iter().map(|&k| search.over[k].0).collect();
            nearest = Some((by, s, names));
        }
    }
    search.fitting = fitting.len();
    let tolerance = t.tolerance.least();
    let within = l.profile.is.min(SHARE * tolerance);
    for s in fitting {
        let walls = [0, 1, 2].map(|k| drawn(&need.laws[k], &s, within, STRETCHES));
        let [Some(a), Some(b), Some(c)] = walls else {
            search.fitting -= 1;
            search.over[5].1 += 1;
            nearest.get_or_insert((1.0, s, vec![search.over[5].0]));
            continue;
        };
        // What pushes is the wall as it is drawn, which is a little aslant of the exact one.
        let walls = [a, b, c];
        let steep = (0..3).map(|k| pushes(&need.laws[k], &s, &walls[k]));
        let steep = steep.fold(0.0, f64::max) + TO_SHOW;
        if steep > l.pressure_angle.is {
            search.fitting -= 1;
            search.over[0].1 += 1;
            nearest.get_or_insert((steep / l.pressure_angle.is - 1.0, s, vec![search.over[0].0]));
            continue;
        }
        return Ok(Fitting {
            need,
            sizes: s,
            walls,
            within,
            search,
        });
    }
    let nearest = match nearest {
        Some((_, s, over)) => json!({
            "baseRadiusMm": number(s.base),
            "rollerRadiusMm": number(s.roller),
            "strokesMm": strokes.map(|v| number(tidy(v))),
            "over": over,
        }),
        None => Value::Null,
    };
    let left = search.space.saturating_sub(search.tried);
    let m = format!(
        "Đã thử {} trong {} phương án mà chưa phương án nào giữ được mọi giới hạn. Đây không phải chứng minh là không thể.",
        search.tried, search.space
    );
    let fix = if left > 0 {
        format!(
            "Tăng budget.candidates: còn {left} phương án chưa thử. Hoặc nới giới hạn mà over cho thấy bị vượt nhiều nhất."
        )
    } else {
        "Nới giới hạn mà over cho thấy bị vượt nhiều nhất, hoặc kéo dài các đoạn dốc.".into()
    };
    let p = Problem::new("search_exhausted", "limits", m, fix);
    let p = p.with(json!({ "search": search.told(), "nearest": nearest }));
    Err(Refused::Exhausted {
        search,
        nearest,
        problem: Box::new(p),
    })
}

/// The largest pressure angle a wall as it is drawn can come to, degrees.
fn pushes(law: &Law, s: &Sizes, wall: &Drawn) -> f64 {
    let exact = law.greatest(PLACES, |m| s.pressure(m).abs()).2;
    (exact + wall.aslant).to_degrees()
}

/// The model of a mechanism of these sizes.
pub(crate) fn built(
    t: &Target,
    laws: &[Law; 3],
    layout: &Layout,
    walls: &[Drawn; 3],
    pressure: f64,
) -> Result<Model, Vec<Problem>> {
    let Sizes { base, roller } = layout.f.sizes;
    // Where each roller rests at angle 0 on the wall as it is drawn.
    let lift = [0, 1, 2].map(|k| {
        let stops = walls[k].curve.stops([0.0, 0.0], [1.0, 0.0], roller);
        let far = stops.last().copied().unwrap_or(base);
        far - base
    });
    let mut v = model(layout, t, laws, walls, lift);
    v["schema"] = json!(SCHEMA);
    let phase = |axis: &str| json!({ "kind": "angle", "title": format!("Pha của cam {axis} trên trục; đổi riêng nó là đổi đường đi"), "value": 0 });
    v["parameters"] = json!({
        "phase_x": phase("X"),
        "phase_y": phase("Y"),
        "phase_z": phase("Z"),
        "roller_r": { "kind": "length", "title": "Bán kính con lăn; đổi riêng nó mà không tổng hợp lại là lệch đường", "value": number(roller) },
        "pressure_max": { "kind": "angle", "title": "Góc áp lực lớn nhất cho phép", "value": number(pressure) },
    });
    Model::read(&v)
}

fn made(
    t: &Target,
    l: &Limits,
    need: Need,
    s: Sizes,
    walls: [Drawn; 3],
    within: f64,
    search: Search,
) -> Made {
    let layout = Layout::of(frame(l, &need, s.base, s.roller));
    let model = built(t, &need.laws, &layout, &walls, l.pressure_angle.is);
    let model = model.unwrap_or_else(|p| panic!("a mechanism that is no model: {p:#?}"));
    let cams = (0..3).map(|k| cam(t, &need.laws[k], &s, &walls[k], k, l));
    Made {
        cams: cams.collect(),
        chosen: chosen(l, &s, &layout, within),
        assumptions: assumptions(),
        model,
        search,
    }
}

/// What is to be said of one cam, from the exact wall and from the arcs it is drawn with.
fn cam(t: &Target, law: &Law, s: &Sizes, d: &Drawn, k: usize, l: &Limits) -> Value {
    let place = |(leg, m): (usize, Moved)| {
        let i = law.legs[leg].segment;
        on(&t.segments[i], i, m.angle)
    };
    let (leg, m, steep) = law.greatest(PLACES, |m| s.pressure(m).abs());
    let (bulge, at, bend) = law.greatest(PLACES, |m| s.bend(m));
    let (hollow, there, dent) = law.greatest(PLACES, |m| -s.bend(m));
    let mut steepest = place((leg, m));
    steepest["is"] = number(tidy(steep.to_degrees()));
    steepest["atMost"] = number(tidy((steep + d.aslant).to_degrees()));
    steepest["limit"] = number(l.pressure_angle.is);
    let mut convex = place((bulge, at));
    convex["is"] = number(tidy(1.0 / bend - s.roller));
    convex["least"] = number(l.curvature.is);
    let concave = (dent > 0.0).then(|| {
        let mut v = place((hollow, there));
        v["is"] = number(tidy(-1.0 / dent - s.roller));
        v
    });
    // The square to the way of the axis never points at the shaft or past it, so the wall goes round
    // the shaft once and does not cross itself.
    let (_, _, near) = law.greatest(PLACES, |m| s.roller - (s.base + m.s) * s.pressure(m).cos());
    let curve = &d.curve;
    let corner = (0..curve.pieces().len()).map(|k| curve.corner(k).abs());
    let ends = [law.legs[0], law.legs[law.legs.len() - 1]];
    json!({
        "part": format!("cam_{}", AXES[k]),
        "moves": AXES[k],
        "phase": format!("parameters.phase_{}.value", AXES[k]),
        "strokeMm": number(tidy(law.stroke)),
        "baseRadiusMm": number(s.base),
        "diameterMm": number(tidy(2.0 * (s.base + law.stroke - s.roller))),
        "stretches": d.stretches.len().max(1),
        "pressureAngleDeg": steepest,
        "convexRadiusMm": convex,
        "hollowRadiusMm": concave,
        "undercut": bend > 0.0 && 1.0 / bend <= s.roller,
        "crossesItself": near >= 0.0,
        "sharpestCornerDeg": number(tidy(corner.fold(0.0, f64::max).to_degrees())),
        "seam": {
            "angle": number(degrees(ends[0].from)),
            "offMm": number(tidy((ends[0].start - ends[1].end).abs())),
        },
        "offExactMm": { "is": number(tidy(d.off)), "limit": number(l.profile.is) },
    })
}

fn chosen(l: &Limits, s: &Sizes, layout: &Layout, within: f64) -> Vec<Value> {
    let one = |id: &str, value: Value, unit: &str, limit: Value, told: bool, why: &str| {
        let by = if told { "caller" } else { "program" };
        json!({ "id": id, "value": value, "unit": unit, "limit": limit, "limitBy": by, "why": why })
    };
    let pair = |v: [f64; 2]| json!(v.map(number));
    let room = layout.room();
    let mut out = vec![
        one(
            "baseRadiusMm",
            number(s.base),
            "mm",
            pair(l.base_radius.is),
            l.base_radius.told,
            "Cụm nhỏ nhất trong các phương án giữ được mọi giới hạn. Ba cam dùng chung.",
        ),
        one(
            "rollerRadiusMm",
            number(s.roller),
            "mm",
            pair(l.roller_radius.is),
            l.roller_radius.told,
            "Như trên; hai cụm bằng nhau thì lấy con lăn lớn hơn.",
        ),
        one(
            "camThicknessMm",
            number(l.cam_thickness.is),
            "mm",
            number(l.cam_thickness.is),
            l.cam_thickness.told,
            "Lấy đúng giới hạn: không tính lực nên không có cơ sở để đổi.",
        ),
        one(
            "pressureAngleDeg",
            number(l.pressure_angle.is),
            "deg",
            number(l.pressure_angle.is),
            l.pressure_angle.told,
            "Mức quen dùng cho con trượt tịnh tiến là 30°. Đây là ràng buộc hình học, không phải tính lực.",
        ),
        one(
            "curvatureMm",
            number(l.curvature.is),
            "mm",
            number(l.curvature.is),
            l.curvature.told,
            "Trên 0 thì con lăn không cắt lẹm. Phần dư là để không có cung quá nhọn.",
        ),
        one(
            "camDiameterMm",
            number(tidy(2.0 * (s.base - s.roller + l_longest(layout)))),
            "mm",
            number(l.cam_diameter.is),
            l.cam_diameter.told,
            "Theo hai bán kính và hành trình dài nhất.",
        ),
        one(
            "gapMm",
            number(l.gap.is),
            "mm",
            number(l.gap.is),
            l.gap.told,
            "Khe giữa các tầng và các chi tiết đi ngang nhau.",
        ),
        one(
            "playMm",
            number(l.play.is),
            "mm",
            number(l.play.is),
            l.play.told,
            "Khe mỗi bên trong ổ trục, dẫn hướng và rãnh. Bộ giải coi khớp là lý tưởng, không có độ rơ.",
        ),
        one(
            "profileMm",
            number(tidy(within)),
            "mm",
            number(l.profile.is),
            l.profile.told,
            "Không quá một phần mười dung sai chặt nhất của mục tiêu, để còn chỗ cho nội suy, xuất, đọc lại và giải tiếp xúc.",
        ),
    ];
    let room_limit = l.room.is.map_or(Value::Null, |r| json!(r.map(number)));
    out.push(one(
        "roomMm",
        json!(room.map(|v| number(up(v)))),
        "mm",
        room_limit,
        l.room.told,
        "Hộp chứa cả cụm ở mọi góc.",
    ));
    out
}

fn l_longest(l: &Layout) -> f64 {
    l.f.strokes.into_iter().fold(0.0, f64::max)
}

/// What is taken for granted of every mechanism of this kind, beside what the model itself says.
fn assumptions() -> Vec<Value> {
    let one = |id: &str, says: &str, of: &[&str]| json!({ "id": id, "says": says, "of": of });
    vec![
        one(
            "ideal_return",
            "Có gì đó luôn ép ba con lăn vào cam và vai đầu công tác xuống bàn nâng. Lò xo hay rãnh giữ chưa vẽ, lực ép chưa tính.",
            &["push_x", "push_y", "push_z", "rest"],
        ),
        one(
            "cams_fixed_on_shaft",
            "Lỗ của ba cam khít trên trục và chúng không xoay trượt. Khít tới đâu thì đủ kéo cam đi, hay cần thêm then hoặc vít, chưa xét.",
            &["key_x", "key_y", "key_z"],
        ),
        one(
            "rollers_on_pins",
            "Con lăn được khai gắn cứng (fixed) trên chốt, khít và đồng tâm, không có khớp quay nào. Ở đây nó là vật tì tròn lý tưởng, trượt không ma sát trên cam. Tròn và đồng tâm nên quay hay không thì đường đi vẫn vậy, nhưng nó có quay tự do được không, ma sát và ổ lăn thì chưa mô phỏng.",
            &["axle_x", "axle_y", "axle_z"],
        ),
        one(
            "ideal_joints",
            "Mọi khớp là lý tưởng: không độ rơ, không ma sát, không biến dạng.",
            &[],
        ),
        one(
            "tool_end",
            &format!(
                "Đầu công tác tận cùng bằng một trụ tròn đường kính {ROD} mm, mặt đầu phẳng, chưa có ngòi hay chỗ kẹp. Mọi sai lệch tính cho tâm của mặt đó: nét thật to bằng cái gắn vào đấy. Mặt dưới của đế ngang với chỗ thấp nhất mà mũi xuống tới, nên mặt để vẽ phải ở ngoài đế."
            ),
            &["tool", "frame"],
        ),
        one(
            "not_assembled",
            "Chưa xét thứ tự lắp, chặn dọc trục, động cơ, mặt bàn hay vật được vẽ lên.",
            &[],
        ),
    ]
}
