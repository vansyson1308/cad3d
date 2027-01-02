//! The way a tool is wanted to go over one turn of a shaft, `hsa.path-target/v1`: where it is at
//! certain angles, and how it gets from one to the next. It is what somebody asks for and no more.
//! Nothing that works out where a mechanism really goes may read it: the crate `kinematics` does not
//! know that there is such a thing, and [`crate::moving`] never looks here.
//!
//! Between two ends each coordinate goes by s(u) = 10u³ − 15u⁴ + 6u⁵ of the way, u being the part of
//! the angle that is behind: at rest in place, speed and acceleration at both ends. It is the 3-4-5
//! polynomial of R. L. Norton, Cam Design and Manufacturing Handbook, 2nd ed., 2009, ch. 3.

use lightdock::spec::sha256_hex;
use serde_json::{Value, json};

use crate::expr::{number, said};
use crate::model::{Out, Reader, is_id, join};
use crate::problem::Problem;

pub const SCHEMA: &str = "hsa.path-target/v1";
/// The one way there is from end to end.
pub const LAW: &str = "poly345";
/// The one way the shaft turns: right-handed about +Z.
pub const TURN: &str = "ccw_seen_from_plus_z";

/// A turn has at least this many segments, and at most that many.
pub const SEGMENTS: [usize; 2] = [2, 64];
/// The shortest a segment may be, degrees.
pub const SHORTEST: f64 = 0.01;
/// The farthest a coordinate may lie from the frame's origin, mm.
pub const FARTHEST: f64 = 200.0;
/// Two angles or two coordinates are the same within this.
const SAME: f64 = 1e-9;

/// What a segment is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Along x and y with the tool down: this is what is left on the work.
    Draw,
    /// Along x and y with the tool up.
    Travel,
    /// Straight up from down.
    Lift,
    /// Straight down from up.
    Lower,
    /// Nothing moves.
    Dwell,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Draw,
        Kind::Travel,
        Kind::Lift,
        Kind::Lower,
        Kind::Dwell,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Draw => "draw",
            Kind::Travel => "travel",
            Kind::Lift => "lift",
            Kind::Lower => "lower",
            Kind::Dwell => "dwell",
        }
    }

    fn of(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// How near it has to be kept to, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// The farthest off in x and y together, at any angle.
    pub xy_max: f64,
    /// The root of the mean square of that, over angles 0.1 degree apart.
    pub xy_rms: f64,
    /// The farthest off in z, at any angle.
    pub z_max: f64,
    /// How far from the drawing level it may be while it draws.
    pub z_drawing: f64,
    /// How far off in x and y while it goes straight up or down.
    pub xy_lifting: f64,
    /// How far the end of a turn may be from its beginning, in x, y and z together.
    pub closing: f64,
}

/// The heights that hold where they are left out, by name.
pub(crate) const USUAL_LEVELS: [(&str, f64); 2] = [("drawing", 0.0), ("clear", 2.0)];
/// What holds where a tolerance is left out, and its name.
pub(crate) const TOLERANCES: [(&str, f64); 6] = [
    ("xyMax", 0.1),
    ("xyRms", 0.05),
    ("zMax", 0.1),
    ("zDrawing", 0.05),
    ("xyLifting", 0.05),
    ("closing", 0.01),
];
/// The least and the most one may be, mm.
pub const TOLERANCE: [f64; 2] = [0.001, 1.0];

impl Tolerance {
    fn from(v: [f64; 6]) -> Tolerance {
        let [xy_max, xy_rms, z_max, z_drawing, xy_lifting, closing] = v;
        Tolerance {
            xy_max,
            xy_rms,
            z_max,
            z_drawing,
            xy_lifting,
            closing,
        }
    }

    pub(crate) fn all(&self) -> [f64; 6] {
        [
            self.xy_max,
            self.xy_rms,
            self.z_max,
            self.z_drawing,
            self.xy_lifting,
            self.closing,
        ]
    }

    /// What holds where nothing is said.
    pub fn usual() -> Tolerance {
        Tolerance::from(TOLERANCES.map(|t| t.1))
    }

    /// The least of them, mm.
    pub fn least(&self) -> f64 {
        self.all().into_iter().fold(f64::INFINITY, f64::min)
    }

    /// Those that are wider than the usual ones, by name.
    pub fn loose(&self) -> Vec<&'static str> {
        let of = self.all();
        let wider = TOLERANCES.iter().zip(of).filter(|(t, v)| *v > t.1);
        wider.map(|(t, _)| t.0).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub id: String,
    pub title: Option<String>,
    pub kind: Kind,
    /// Where it begins, degrees and mm: the end of the one before.
    pub from: f64,
    pub start: [f64; 3],
    pub to: f64,
    pub at: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub title: Option<String>,
    /// The placed part that stands still and in whose axes all of it is told.
    pub frame: String,
    /// The point that is to go there, a probe of the motion.
    pub tool: String,
    /// The angle of the shaft at which the first segment begins.
    pub phase: f64,
    pub segments: Vec<Segment>,
    /// The height at which it draws, and the least at which it may go from one place to another.
    pub drawing: f64,
    pub clear: f64,
    pub tolerance: Tolerance,
}

/// Where it is wanted at one angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wanted {
    pub at: [f64; 3],
    /// How fast it goes there, mm for each degree of the shaft.
    pub rate: [f64; 3],
    /// Which segment it is on, by its place.
    pub segment: usize,
}

/// s(u) and its first two derivatives.
pub fn law(u: f64) -> [f64; 3] {
    [
        u * u * u * (10.0 + u * (6.0 * u - 15.0)),
        30.0 * u * u * (1.0 - u) * (1.0 - u),
        60.0 * u * (1.0 - u) * (1.0 - 2.0 * u),
    ]
}

fn apart(a: [f64; 3], b: [f64; 3]) -> (bool, bool) {
    let off = |k: usize| (a[k] - b[k]).abs() > SAME;
    (off(0) || off(1), off(2))
}

impl Segment {
    /// Where it is wanted `angle` degrees into the turn, where that lies within it.
    pub fn at(&self, angle: f64) -> ([f64; 3], [f64; 3]) {
        let long = self.to - self.from;
        let [s, d, _] = law(((angle - self.from) / long).clamp(0.0, 1.0));
        let way: [f64; 3] = std::array::from_fn(|k| self.at[k] - self.start[k]);
        // Written so that a coordinate that stays is the same to the last digit all the way.
        let at = std::array::from_fn(|k| self.start[k] + s * way[k]);
        (at, way.map(|w| d * w / long))
    }

    pub fn told(&self) -> Value {
        json!({ "id": self.id, "kind": self.kind.name(), "from": self.from, "to": self.to })
    }
}

/// The finite number at `v`.
fn figure(r: &mut Reader, v: &Value, path: &str, unit: &str) -> Option<f64> {
    let n = v.as_f64().filter(|n| n.is_finite());
    if n.is_none() {
        let m = format!("Cần một số hữu hạn, đơn vị {unit}.");
        let fix = "Ghi số trần, không ghi chuỗi, null hay tham số.";
        r.no("type_wrong", path, m, fix);
    }
    n.map(|n| n + 0.0)
}

fn place(r: &mut Reader, v: &Value, path: &str) -> Option<[f64; 3]> {
    let Some(a) = v.as_array().filter(|a| a.len() == 3) else {
        let m = "Cần mảng ba tọa độ [x, y, z], đơn vị mm.".to_string();
        r.no("type_wrong", path, m, "Ví dụ [-4, -2, 2.5].");
        return None;
    };
    let mut out = [0.0; 3];
    let mut all = true;
    for (k, v) in a.iter().enumerate() {
        let at = join(path, &k.to_string());
        match figure(r, v, &at, "mm") {
            Some(n) if n.abs() <= FARTHEST => out[k] = n,
            Some(n) => {
                let m = format!("Tọa độ {} mm xa gốc hơn {FARTHEST} mm.", said(n));
                r.no(
                    "out_of_range",
                    &at,
                    m,
                    "Kiểm lại đơn vị: tọa độ ghi bằng mm.",
                );
                all = false;
            }
            None => all = false,
        }
    }
    all.then_some(out)
}

impl Target {
    /// Reads it by itself, as it is sent to be made a mechanism of.
    pub fn alone(v: &Value) -> Result<Target, Vec<Problem>> {
        let mut r = Reader::new();
        let t = Target::read(&mut r, v, "target");
        r.done(t)
    }

    pub(crate) fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Target> {
        let known = [
            "schema",
            "title",
            "frame",
            "tool",
            "units",
            "turn",
            "law",
            "start",
            "segments",
            "levels",
            "tolerance",
        ];
        let o = r.object(v, path, &known)?;
        r.versioned(o, path, SCHEMA)?;
        let title = r.title(o, path);
        let mut named = |name: &str| {
            let id = r.text(o, path, name)?;
            if !is_id(&id) {
                let m = format!("“{name}” cần một ID.");
                let fix = "Một chữ cái rồi chữ cái, chữ số, _ hoặc -, tối đa 40 ký tự.";
                r.no("id_invalid", &join(path, name), m, fix);
                return None;
            }
            Some(id)
        };
        let (frame, tool) = (named("frame"), named("tool"));
        // What is always so has to be said all the same: whoever means inches or the other way round
        // is told here and not by a part that came out wrong.
        let units = json!({ "length": "mm", "angle": "deg" });
        for (name, must) in [
            ("units", &units),
            ("turn", &json!(TURN)),
            ("law", &json!(LAW)),
        ] {
            if r.field(o, path, name).is_some_and(|v| v != must) {
                let m = format!("“{name}” phải là {must}.");
                let fix = "Bản này chỉ có một lựa chọn. Đổi số cho đúng quy ước này trước khi gửi.";
                r.no("target_unsupported", &join(path, name), m, fix);
            }
        }
        let (drawing, clear) = Target::levels(r, o.get("levels"), &join(path, "levels"));
        let tolerance = Target::near(r, o.get("tolerance"), &join(path, "tolerance"));
        let start = r.field(o, path, "start").and_then(|v| {
            let at = join(path, "start");
            let o = r.object(v, &at, &["angle", "at"])?;
            let angle = r
                .field(o, &at, "angle")
                .and_then(|v| figure(r, v, &join(&at, "angle"), "độ"));
            let here = r
                .field(o, &at, "at")
                .and_then(|v| place(r, v, &join(&at, "at")));
            Some((angle?, here?))
        });
        let ends = r.field(o, path, "segments").and_then(|v| {
            let at = join(path, "segments");
            let [least, most] = SEGMENTS;
            let Some(all) = v.as_array().filter(|a| (least..=most).contains(&a.len())) else {
                let code = match v.as_array() {
                    Some(a) if a.len() > most => "limit_exceeded",
                    _ => "type_wrong",
                };
                let m = format!("“segments” cần mảng từ {least} đến {most} đoạn.");
                r.no(code, &at, m, "Mỗi đoạn là {\"kind\", \"to\", \"at\"}.");
                return None;
            };
            let all: Vec<Option<Segment>> = all
                .iter()
                .enumerate()
                .map(|(k, v)| Target::segment(r, v, k, &join(&at, &k.to_string())))
                .collect();
            all.into_iter().collect::<Option<Vec<Segment>>>()
        });
        let ((phase, first), mut segments) = (start?, ends?);
        if phase.abs() > 360.0 {
            let m = format!("Gốc pha {}° ngoài khoảng −360° đến 360°.", said(phase));
            let fix = "Trừ hoặc cộng 360° vào mọi góc.";
            r.no("out_of_range", &join(path, "start.angle"), m, fix);
            return None;
        }
        let (mut angle, mut at) = (phase, first);
        for s in &mut segments {
            (s.from, s.start) = (angle, at);
            (angle, at) = (s.to, s.at);
        }
        let out = Target {
            title,
            frame: frame?,
            tool: tool?,
            phase,
            segments,
            drawing: drawing?,
            clear: clear?,
            tolerance: tolerance?,
        };
        out.check(r, path).then_some(out)
    }

    fn levels(r: &mut Reader, v: Option<&Value>, path: &str) -> (Option<f64>, Option<f64>) {
        let [low, high] = USUAL_LEVELS;
        let Some(v) = v else {
            return (Some(low.1), Some(high.1));
        };
        let Some(o) = r.object(v, path, &["drawing", "clear"]) else {
            return (None, None);
        };
        let mut one = |name: &str, usual: f64| match o.get(name) {
            None => Some(usual),
            Some(v) => figure(r, v, &join(path, name), "mm"),
        };
        let (drawing, clear) = (one(low.0, low.1), one(high.0, high.1));
        if let (Some(d), Some(c)) = (drawing, clear)
            && c <= d
        {
            let m = format!(
                "Mức nhấc {} mm không cao hơn mức vẽ {} mm.",
                said(c),
                said(d)
            );
            r.no("extent_invalid", &join(path, "clear"), m, "Tăng clear.");
            return (None, None);
        }
        (drawing, clear)
    }

    fn near(r: &mut Reader, v: Option<&Value>, path: &str) -> Option<Tolerance> {
        let Some(v) = v else {
            return Some(Tolerance::usual());
        };
        let known = TOLERANCES.map(|t| t.0);
        let o = r.object(v, path, &known)?;
        let mut all = [Some(0.0); 6];
        for (k, (name, usual)) in TOLERANCES.into_iter().enumerate() {
            let at = join(path, name);
            all[k] = match o.get(name) {
                None => Some(usual),
                Some(v) => figure(r, v, &at, "mm"),
            };
            let [least, most] = TOLERANCE;
            if let Some(n) = all[k].filter(|n| !(least..=most).contains(n)) {
                let m = format!(
                    "Dung sai {name} = {} mm ngoài khoảng {} đến {} mm.",
                    said(n),
                    said(least),
                    said(most)
                );
                r.no("out_of_range", &at, m, "Bỏ trường này để dùng mức thường.");
                all[k] = None;
            }
        }
        let [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)] = all else {
            return None;
        };
        Some(Tolerance::from([a, b, c, d, e, f]))
    }

    fn segment(r: &mut Reader, v: &Value, k: usize, path: &str) -> Option<Segment> {
        let o = r.object(v, path, &["id", "title", "kind", "to", "at"])?;
        let title = r.title(o, path);
        let id = match o.get("id") {
            None => Some(format!("s{}", k + 1)),
            Some(_) => r.text(o, path, "id").filter(|id| {
                let ok = is_id(id);
                if !ok {
                    let m = "ID của đoạn không hợp lệ.".to_string();
                    let fix = "Một chữ cái rồi chữ cái, chữ số, _ hoặc -, tối đa 40 ký tự.";
                    r.no("id_invalid", &join(path, "id"), m, fix);
                }
                ok
            }),
        };
        let kind = r.text(o, path, "kind").and_then(|name| {
            let kind = Kind::of(&name);
            if kind.is_none() {
                let m = format!(
                    "Không có loại đoạn “{}”.",
                    cad3d_model::names::one_line(&name)
                );
                let all = Kind::ALL.map(Kind::name).join(", ");
                r.no(
                    "target_segment_wrong",
                    &join(path, "kind"),
                    m,
                    &format!("Dùng {all}."),
                );
            }
            kind
        });
        let to = r
            .field(o, path, "to")
            .and_then(|v| figure(r, v, &join(path, "to"), "độ"));
        let at = r
            .field(o, path, "at")
            .and_then(|v| place(r, v, &join(path, "at")));
        Some(Segment {
            id: id?,
            title,
            kind: kind?,
            from: 0.0,
            start: [0.0; 3],
            to: to?,
            at: at?,
        })
    }

    /// Whether the segments make one whole turn, and each is what it is called. Every one that is not
    /// is told.
    fn check(&self, r: &mut Reader, path: &str) -> bool {
        let mut sound = true;
        let mut no = |r: &mut Reader, code, at: String, m: String, fix: &str, more: Value| {
            r.tell(Problem::new(code, at, m, fix).with(more));
            sound = false;
        };
        for (k, s) in self.segments.iter().enumerate() {
            let at = format!("{path}.segments.{k}");
            if self.segments[..k].iter().any(|t| t.id == s.id) {
                let m = format!("Hai đoạn cùng ID “{}”.", s.id);
                let fix = "Đặt ID khác. Đoạn không ghi id thì được đặt s1, s2 … theo thứ tự.";
                no(
                    r,
                    "id_taken",
                    join(&at, "id"),
                    m,
                    fix,
                    json!({ "segment": k }),
                );
            }
            let long = s.to - s.from;
            let told =
                json!({ "segment": k, "id": s.id, "from": s.from, "to": s.to, "least": SHORTEST });
            if long < SHORTEST {
                let (m, fix) = if long < 0.0 {
                    let m = format!(
                        "Đoạn “{}” kết thúc ở {}°, trước góc bắt đầu {}° của nó.",
                        s.id,
                        said(s.to),
                        said(s.from)
                    );
                    (
                        m,
                        "Góc cuối các đoạn phải tăng dần, không quay về 0 giữa chu kỳ.",
                    )
                } else {
                    let m = format!(
                        "Đoạn “{}” chỉ dài {}°, ngắn hơn {SHORTEST}°.",
                        s.id,
                        said(long)
                    );
                    (m, "Bỏ đoạn này hoặc cho nó một khoảng góc thật.")
                };
                no(r, "target_angles", join(&at, "to"), m, fix, told);
                continue;
            }
            if let Err((m, more)) = self.is_kind(s) {
                let fix = "Sửa kind cho đúng hai đầu đoạn, hoặc sửa tọa độ. Chỉ nâng, hạ khi x và y đứng yên.";
                let mut told = told;
                told["found"] = more;
                no(r, "target_segment_wrong", at, m, fix, told);
            }
        }
        let last = self.segments.last().expect("there are at least two");
        let turn = last.to - self.phase;
        let at = format!("{path}.segments.{}", self.segments.len() - 1);
        if (turn - 360.0).abs() > SAME {
            let m = format!(
                "Chu kỳ dài {}°, phải đúng 360° kể từ góc bắt đầu {}°.",
                said(turn),
                said(self.phase)
            );
            let fix = format!("Cho đoạn cuối kết thúc ở {}°.", said(self.phase + 360.0));
            let more = json!({ "turn": turn, "due": 360 });
            no(r, "target_open", join(&at, "to"), m, &fix, more);
        }
        let first = self.segments[0].start;
        if apart(last.at, first) != (false, false) {
            let m = "Đoạn cuối không về đúng điểm bắt đầu của chu kỳ.".to_string();
            let fix = "Cho “at” của đoạn cuối bằng “start.at”.";
            let more = json!({ "ends": last.at, "due": first });
            no(r, "target_open", join(&at, "at"), m, fix, more);
        }
        sound
    }

    /// Whether the two ends of `s` are those of a segment of its kind; else what is wrong.
    fn is_kind(&self, s: &Segment) -> Result<(), (String, Value)> {
        let (across, up) = apart(s.start, s.at);
        let [a, b] = [s.start[2], s.at[2]];
        let down = |z: f64| (z - self.drawing).abs() <= SAME;
        let high = |z: f64| z >= self.clear - SAME;
        let found = match (across, up) {
            (true, true) => "both",
            (true, false) if down(a) => "draw",
            (true, false) if high(a) => "travel",
            (true, false) => "between",
            (false, true) if b > a => "lift",
            (false, true) => "lower",
            (false, false) => "dwell",
        };
        let more =
            json!({ "is": found, "z": [a, b], "drawing": self.drawing, "clear": self.clear });
        if found != s.kind.name() {
            let what = match found {
                "both" => "đổi cả xy lẫn z cùng lúc".into(),
                "between" => format!(
                    "đi ngang ở z = {} mm, không phải mức vẽ {} mm cũng chưa tới mức nhấc {} mm",
                    said(a),
                    said(self.drawing),
                    said(self.clear)
                ),
                f => format!("có hai đầu của một đoạn {f}"),
            };
            return Err((
                format!("Đoạn “{}” ghi là {} nhưng {what}.", s.id, s.kind.name()),
                more,
            ));
        }
        let level = match s.kind {
            Kind::Lift => down(a) && high(b),
            Kind::Lower => high(a) && down(b),
            Kind::Dwell => down(a) || high(a),
            Kind::Draw | Kind::Travel => true,
        };
        if level {
            return Ok(());
        }
        let m = format!(
            "Đoạn “{}” đi từ z = {} mm tới {} mm, phải nối mức vẽ {} mm với một mức từ {} mm trở lên.",
            s.id,
            said(a),
            said(b),
            said(self.drawing),
            said(self.clear)
        );
        Err((m, more))
    }

    /// It in its one written form: the text of this is what its code is of.
    pub fn value(&self) -> Value {
        let first = &self.segments[0];
        let segments: Vec<Value> = self
            .segments
            .iter()
            .map(|s| {
                Out::new()
                    .put("id", json!(s.id))
                    .title(&s.title)
                    .put("kind", json!(s.kind.name()))
                    .put("to", number(s.to))
                    .put("at", s.at.map(number).into_iter().collect())
                    .done()
            })
            .collect();
        let near = TOLERANCES.iter().zip(self.tolerance.all());
        Out::new()
            .put("schema", json!(SCHEMA))
            .title(&self.title)
            .put("frame", json!(self.frame))
            .put("tool", json!(self.tool))
            .put("units", json!({ "length": "mm", "angle": "deg" }))
            .put("turn", json!(TURN))
            .put("law", json!(LAW))
            .put(
                "start",
                json!({
                    "angle": number(self.phase),
                    "at": first.start.map(number),
                }),
            )
            .put("segments", json!(segments))
            .put(
                "levels",
                json!({ "drawing": number(self.drawing), "clear": number(self.clear) }),
            )
            .put(
                "tolerance",
                near.map(|(t, v)| (t.0.to_string(), number(v))).collect(),
            )
            .done()
    }

    /// The bytes its code is of: its written form without a space, ids in order, no line end.
    pub fn bytes(&self) -> Vec<u8> {
        self.value().to_string().into_bytes()
    }

    pub fn sha256(&self) -> String {
        sha256_hex(&self.bytes())
    }

    /// `angle` brought into the turn that begins at the phase, with how many whole turns it is off.
    pub fn within(&self, angle: f64) -> f64 {
        let into = (angle - self.phase).rem_euclid(360.0);
        // A remainder may come out as the whole.
        self.phase + if into >= 360.0 { 0.0 } else { into }
    }

    /// Where the tool is wanted at `angle` degrees, of any turn. An end belongs to the segment that
    /// begins there.
    pub fn at(&self, angle: f64) -> Wanted {
        let a = self.within(angle);
        let k = self.segments.partition_point(|s| s.to <= a);
        let segment = k.min(self.segments.len() - 1);
        let (at, rate) = self.segments[segment].at(a);
        Wanted { at, rate, segment }
    }
}

/// What a program can know of targets before it sends one.
pub fn limits() -> Value {
    json!({
        "schema": SCHEMA,
        "law": LAW,
        "turn": TURN,
        "segmentsFromTo": SEGMENTS,
        "shortestSegmentDeg": SHORTEST,
        "farthestMm": number(FARTHEST),
        "toleranceMm": TOLERANCES.iter().map(|t| (t.0.to_string(), number(t.1))).collect::<serde_json::Map<_, _>>(),
        "toleranceMmFromTo": TOLERANCE.map(number),
        "kinds": Kind::ALL.map(Kind::name),
    })
}
