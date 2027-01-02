//! What is wrong with a dock. First what its figures alone say, then what the kernel measures on
//! the solids made from them: which parts take up the same room, how far apart the others stand,
//! and whether the lid, the plug and the board can be moved out along their ways.

use std::collections::BTreeSet;
use std::time::Instant;

use serde::Serialize;
use springrep::{
    ctx::{self, Ctx},
    distance::Selection,
    math::Vec3,
    overlap::{Body, Meeting, Sweep},
    topo::Brep,
};

use crate::build::{
    BASE, BOARD, CAVITY, Dock, Failure, LED, LID, LIP, OPENING, PLUG, SENSOR, at, dock,
};
use crate::posts::{self, Change, How, Touch, Wall};
use crate::spec::{DockSpec, FIGURES, RULE_FIGURES, content_hash, domain, label, mm};

/// How far a gap set by the figures themselves may come out below them, by rounding.
const EPS: f64 = 1e-6;
/// The finest thing a move is tried against, mm: narrower than this across the way may slip by.
pub const CELL: f64 = 0.1;

/// What is never looked at here.
pub const NOT_CHECKED: [&str; 8] = [
    "Độ bền, độ cứng và va đập",
    "Dung sai, độ co và khả năng in hoặc gia công",
    "Lắp vừa với linh kiện thật khi kích thước còn là minh họa",
    "Dây dẫn, mối hàn, đầu nối trong vỏ và cách giữ bo mạch, LED, cảm biến",
    "Cách giữ nắp: chỉ xét nắp nhấc thẳng lên có vướng hay không",
    "Nhiệt, an toàn điện và chống nước, bụi",
    "Độ sáng, góc nhìn và ánh sáng thật tới cảm biến",
    "Phù hợp tiêu chuẩn hoặc yêu cầu của khách hàng",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// A figure out of its range.
    Input,
    /// The figures make no sound shape.
    Geometry,
    /// A rule is broken.
    Rule,
    Caution,
}

impl Severity {
    pub fn blocks(self) -> bool {
        self != Severity::Caution
    }

    /// Whether the figures still make a shape, so that they can be kept as a revision.
    pub fn keeps(self) -> bool {
        matches!(self, Severity::Rule | Severity::Caution)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub title: String,
    pub message: String,
    /// The parts it is about.
    pub elements: Vec<&'static str>,
    /// The one feature of the part it is about, by the name its faces have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The figures it is about, by path.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    pub unit: &'static str,
    /// Where it is: the ends of the gap, or the corners of the room both take.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<[[f64; 3]; 2]>,
}

impl Finding {
    pub fn new(
        code: &'static str,
        severity: Severity,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> Finding {
        Finding {
            code,
            severity,
            title: title.into(),
            message: message.into(),
            elements: Vec::new(),
            feature: None,
            figures: Vec::new(),
            value: None,
            limit: None,
            unit: "mm",
            span: None,
        }
    }

    pub fn of(mut self, elements: &[&'static str]) -> Finding {
        self.elements = elements.to_vec();
        self
    }

    pub fn by(mut self, figures: &[&'static str]) -> Finding {
        self.figures = figures.to_vec();
        self
    }

    pub fn at(mut self, value: f64, limit: f64) -> Finding {
        (self.value, self.limit) = (Some(value), Some(limit));
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Contact {
    Apart,
    Touching,
    /// They take up the same room.
    Overlapping,
}

/// How two parts stand to each other.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub a: &'static str,
    pub b: &'static str,
    pub contact: Contact,
    pub gap_mm: f64,
    /// The least gap asked for; none where they may touch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_mm3: Option<f64>,
    /// Where they are nearest, on each, or the corners of the room both take.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<[[f64; 3]; 2]>,
    pub ok: bool,
}

/// A gap between two sides rather than two whole parts.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub id: &'static str,
    pub title: &'static str,
    pub elements: [&'static str; 2],
    pub gap_mm: f64,
    pub limit_mm: f64,
    pub span: [[f64; 3]; 2],
    pub ok: bool,
}

/// What stands in the way of a move, and after how far.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub element: &'static str,
    pub after_mm: f64,
}

/// A move tried: parts slid straight on without end past others that stay.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Way {
    pub id: &'static str,
    pub title: &'static str,
    pub moving: Vec<&'static str>,
    pub past: Vec<&'static str>,
    pub direction: [f64; 3],
    pub clear: bool,
    pub hits: Vec<Hit>,
    pub cell_mm: f64,
}

/// What the kernel measured on the solids.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub pairs: Vec<Pair>,
    pub gaps: Vec<Gap>,
    pub ways: Vec<Way>,
}

/// A dock examined: its findings, and where its figures make a shape, the solids and what was
/// measured on them.
#[derive(Clone, Debug)]
pub struct Examined {
    pub content_hash: String,
    pub findings: Vec<Finding>,
    pub made: Option<(Dock, Facts)>,
    pub milliseconds: f64,
}

impl Examined {
    pub fn blocking(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|f| f.severity.blocks())
    }

    pub fn passes(&self) -> bool {
        self.made.is_some() && self.blocking().next().is_none()
    }

    /// How the dock stands: a word for a program to go by.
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

/// Every figure out of its range, and every word too long.
fn inputs(d: &DockSpec) -> Vec<Finding> {
    let whole = serde_json::to_value(d).expect("a dock is JSON");
    let mut out = Vec::new();
    for (path, name, (lo, hi)) in FIGURES.iter().chain(&RULE_FIGURES) {
        let at = whole.pointer(&format!("/{}", path.replace('.', "/")));
        // What is no number JSON writes as null.
        let v = at.and_then(serde_json::Value::as_f64);
        if !v.is_some_and(|v| (*lo..=*hi).contains(&v)) {
            let said = v.map_or("không phải số".into(), mm);
            let message = format!("{name} là {said}, cần từ {} đến {}.", mm(*lo), mm(*hi));
            let f = Finding::new("range", Severity::Input, "Số ngoài khoảng", message);
            out.push(f.by(&[path]));
        }
    }
    if d.rules.source.chars().count() > domain::SOURCE {
        let message = format!("Nguồn ngưỡng dài tối đa {} ký tự.", domain::SOURCE);
        let f = Finding::new("range", Severity::Input, "Chữ quá dài", message);
        out.push(f.by(&["rules.source"]));
    }
    out
}

/// Why the figures make no sound shape, if they do not.
fn shapes(d: &DockSpec) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut no = |ok: bool, elements: &[&'static str], figures: &[&'static str], m: String| {
        if !ok {
            let f = Finding::new("shape", Severity::Geometry, "Không thành khối", m);
            out.push(f.of(elements).by(figures));
        }
    };
    let (s, l, o) = (&d.shell, &d.lid, &d.opening);
    no(
        d.outside().sound(),
        &[BASE, LID],
        &["shell.corner"],
        "Hai lần bán kính góc phải nhỏ hơn cạnh ngắn của vỏ.".into(),
    );
    no(
        d.cavity().sound() && s.floor < s.height,
        &[BASE],
        &["shell.wall", "shell.floor"],
        "Thành và đáy dày hết vỏ, không còn khoang bên trong.".into(),
    );
    let within = d.within_lip();
    no(
        d.lip().sound() && within.sound(),
        &[LID],
        &["lid.gap", "lid.lipWidth"],
        "Gờ nắp không còn chỗ trong lòng đế.".into(),
    );
    no(
        l.lip_depth < s.height - s.floor,
        &[LID, BASE],
        &["lid.lipDepth", "shell.height"],
        format!(
            "Gờ nắp sâu {} chạm đáy: lòng đế chỉ cao {}.",
            mm(l.lip_depth),
            mm(s.height - s.floor)
        ),
    );
    let (led, sensor) = (d.foot(&d.led), d.foot(&d.sensor));
    for (id, name, path, c, wide) in [
        (LED, "Cửa sổ LED", "lid.ledWindow", led, l.led_window),
        (
            SENSOR,
            "Lỗ cảm biến",
            "lid.sensorHole",
            sensor,
            l.sensor_hole,
        ),
    ] {
        no(
            within.round_room(c.x, c.y, wide / 2.0) > EPS,
            &[LID, id],
            &[path],
            format!(
                "{name} Ø{} tại ({}; {}) không nằm gọn trong lòng gờ nắp.",
                mm(wide),
                mm(c.x),
                mm(c.y)
            ),
        );
    }
    no(
        (led.x - sensor.x).hypot(led.y - sensor.y) > (l.led_window + l.sensor_hole) / 2.0 + EPS,
        &[LID],
        &["lid.ledWindow", "lid.sensorHole"],
        "Cửa sổ LED và lỗ cảm biến dính vào nhau.".into(),
    );
    no(
        d.board_z() <= s.height,
        &[BASE],
        &["mount.standoff", "shell.height"],
        format!(
            "Trụ đỡ cao tới {} mm, vượt mép vỏ ở {} mm.",
            mm(d.board_z()),
            mm(s.height)
        ),
    );
    let straight = s.depth / 2.0 - s.corner.max(s.wall);
    no(
        o.y.abs() + o.width / 2.0 < straight - EPS
            && o.z - o.height / 2.0 > s.floor + EPS
            && o.z + o.height / 2.0 < s.height - EPS,
        &[BASE],
        &["opening.y", "opening.z", "opening.width", "opening.height"],
        format!(
            "Lỗ đầu cắm phải nằm gọn trên phần thẳng của thành phải: Y trong ±{}, Z từ {} đến {}.",
            mm(straight),
            mm(s.floor),
            mm(s.height)
        ),
    );
    no(
        2.0 * d.mount.post < d.board.length.min(d.board.width),
        &[BASE],
        &["mount.post"],
        "Trụ đỡ phải nhỏ hơn nửa cạnh ngắn của bo mạch.".into(),
    );
    out
}

/// Where a post stands under the board.
fn corner(post: &str) -> &'static str {
    match post {
        "NE" => "góc phải phía sau",
        "NW" => "góc trái phía sau",
        "SW" => "góc trái phía trước",
        _ => "góc phải phía trước",
    }
}

fn wall(of: Wall) -> String {
    match of {
        Wall::Right => "thành phải".into(),
        Wall::Left => "thành trái".into(),
        Wall::Back => "thành sau".into(),
        Wall::Front => "thành trước".into(),
        Wall::Corner(at) => format!("{} của lòng đế", corner(at)),
    }
}

/// One change of a figure, as it is put to whoever is to approve it.
fn change(c: &Change) -> String {
    let (by, name, to) = (mm(c.by.abs()), label(c.path), mm(c.to));
    let (how, past) = match (c.path, c.by > 0.0) {
        ("mount.x", true) => ("dời bo mạch sang phải", "từ"),
        ("mount.x", false) => ("dời bo mạch sang trái", "tối đa"),
        ("mount.y", true) => ("dời bo mạch ra sau", "từ"),
        ("mount.y", false) => ("dời bo mạch ra trước", "tối đa"),
        ("shell.width", _) => ("nới vỏ rộng thêm", "từ"),
        _ => ("nới vỏ sâu thêm", "từ"),
    };
    format!("{how} ít nhất {by} mm (“{name}” {past} {to})")
}

/// Every post too near to the wall for a base that a STEP file can hold, each named, with what would
/// clear it. The reasons are in [`posts`]; nothing is changed here.
fn posts_at_walls(d: &DockSpec) -> Vec<Finding> {
    let mut out = Vec::new();
    // Without a room or with posts that run into each other there is no wall to speak of.
    if !d.cavity().sound() || 2.0 * d.mount.post >= d.board.length.min(d.board.width) {
        return out;
    }
    let all = posts::touches(d);
    let others = shapes(d).len();
    let ways = posts::ways(d, |to| inputs(to).is_empty() && shapes(to).len() <= others);
    let told: Vec<String> = ways
        .iter()
        .map(|w| {
            let one: Vec<String> = w.iter().map(change).collect();
            one.join(" và ")
        })
        .collect();
    let advice = if told.is_empty() {
        "Chỉ dời bo mạch hay chỉ nới vỏ thì không gỡ được, phải sửa cả số khác.".to_string()
    } else {
        let (gap, told) = (mm(posts::asked(d)), told.join("; hoặc "));
        format!("Cần bạn duyệt một cách để bo mạch hở thành ít nhất {gap} mm: {told}.")
    };
    let mut figures: Vec<&'static str> = ways.iter().flatten().map(|c| c.path).collect();
    if figures.is_empty() {
        figures = vec!["mount.x", "mount.y", "shell.width", "shell.depth"];
    }
    for (post, _, _) in d.posts() {
        let of = |how| all.iter().filter(move |t| t.post == post && t.how == how);
        let (how, seen): (How, Vec<&Touch>) = match of(How::Touches).collect::<Vec<_>>() {
            some if !some.is_empty() => (How::Touches, some),
            _ => (How::Sliver, of(How::Sliver).collect()),
        };
        let Some(first) = seen.first() else { continue };
        let mut walls: Vec<String> = seen.iter().map(|t| wall(t.wall)).collect();
        walls.dedup();
        let walls = walls.join(" và ");
        let name = format!("Trụ đỡ {post}");
        let (title, what) = match how {
            How::Touches => (
                format!("{name} vừa chạm {walls}"),
                format!("vừa chạm {walls} dọc một đường"),
            ),
            How::Sliver => (
                format!("{name} bị {walls} cắt còn một lát quá mỏng"),
                format!("bị {walls} cắt sát mép, còn một lát mỏng dưới mức kernel phân biệt được"),
            ),
        };
        let message = format!(
            "{name} ở {} bo mạch {what}, nên đế không thành một khối mà tệp STEP giữ được. Chưa \
             dựng, chưa xuất và chưa đổi số nào. {advice} Đổi cỡ trụ không đưa bo mạch ra xa thành.",
            corner(post)
        );
        let mut f = Finding::new("shape", Severity::Geometry, title, message);
        // What adding up the figures left is no gap.
        let gap = (first.gap * 1e9).round() / 1e9 + 0.0;
        f = f.of(&[BASE]).by(&figures).at(gap, posts::asked(d));
        f.feature = Some(format!("post.{post}"));
        let [x, y] = first.at;
        f.span = Some([[x, y, d.shell.floor], [x, y, d.board_z()]]);
        out.push(f);
    }
    out
}

/// What the figures alone say of walls and of how it will look.
fn figures_rules(d: &DockSpec) -> Vec<Finding> {
    let mut out = Vec::new();
    let (s, l, o) = (&d.shell, &d.lid, &d.opening);
    let least = d.rules.min_wall;
    let (led, sensor) = (d.foot(&d.led), d.foot(&d.sensor));
    let between = (led.x - sensor.x).hypot(led.y - sensor.y) - (l.led_window + l.sensor_hole) / 2.0;
    for (name, v, element, path) in [
        ("Thành đế", s.wall, BASE, "shell.wall"),
        ("Đáy đế", s.floor, BASE, "shell.floor"),
        ("Nắp", l.thickness, LID, "lid.thickness"),
        ("Gờ nắp", l.lip_width, LID, "lid.lipWidth"),
        (
            "Dải thành trên lỗ đầu cắm",
            s.height - o.z - o.height / 2.0,
            BASE,
            "opening.z",
        ),
        (
            "Dải thành dưới lỗ đầu cắm",
            o.z - o.height / 2.0 - s.floor,
            BASE,
            "opening.z",
        ),
        (
            "Phần nắp giữa cửa sổ LED và lỗ cảm biến",
            between,
            LID,
            "lid.ledWindow",
        ),
    ] {
        if v < least - EPS {
            let message = format!("{name} dày {} mm, cần ít nhất {} mm.", mm(v), mm(least));
            let f = Finding::new("thinWall", Severity::Rule, "Thành mỏng", message);
            out.push(f.of(&[element]).by(&[path]).at(v, least));
        }
    }
    let mut mind = |code, title: &str, message: String, elements: &[&'static str]| {
        let f = Finding::new(code, Severity::Caution, title, message);
        out.push(f.of(elements));
    };
    let top = led.z + d.led.height;
    if top < s.height - EPS {
        let deep = mm(s.height - top);
        let m = format!("Đỉnh LED thấp hơn mặt dưới nắp {deep} mm, nhìn xiên có thể không thấy.");
        mind("ledLow", "LED nằm sâu dưới cửa sổ", m, &[LED]);
    } else if top > d.top_z() + EPS {
        let m = format!("Đỉnh LED cao hơn mặt trên nắp {} mm.", mm(top - d.top_z()));
        mind("ledHigh", "LED nhô khỏi nắp", m, &[LED]);
    }
    for (id, name, r) in [(LED, "LED", &d.led), (SENSOR, "Cảm biến", &d.sensor)] {
        let (past_x, past_y) = (
            r.x.abs() - d.board.length / 2.0,
            r.y.abs() - d.board.width / 2.0,
        );
        let half = r.diameter / 2.0;
        // One wholly off the board is found by measuring.
        let on = past_x.max(0.0).hypot(past_y.max(0.0)) < half;
        if on && past_x.max(past_y) > EPS - half {
            let m = format!(
                "{name} nhô ra ngoài mép bo mạch {} mm.",
                mm(past_x.max(past_y) + half)
            );
            mind("offBoard", &format!("{name} nhô khỏi bo mạch"), m, &[id]);
        }
    }
    let out_by = d.board_end() + d.plug.reach - s.width / 2.0;
    if out_by <= EPS {
        let m = "Bao hình đầu cắm nằm hết trong vỏ, không có chỗ nắm để rút.".into();
        mind("plugShort", "Đầu cắm không ra khỏi vỏ", m, &[PLUG]);
    }
    let drawn: Vec<(&str, &'static str)> = [
        (d.measured.board, "bo mạch", BOARD),
        (d.measured.plug, "đầu cắm", PLUG),
        (d.measured.led, "LED", LED),
        (d.measured.sensor, "cảm biến", SENSOR),
    ]
    .into_iter()
    .filter(|m| !m.0)
    .map(|m| (m.1, m.2))
    .collect();
    if !drawn.is_empty() {
        let names: Vec<&str> = drawn.iter().map(|d| d.0).collect();
        let ids: Vec<&'static str> = drawn.iter().map(|d| d.1).collect();
        let m = format!(
            "Kích thước {} chỉ để minh họa, chưa ai đo trên linh kiện thật.",
            names.join(", ")
        );
        mind("notMeasured", "Kích thước minh họa", m, &ids);
    }
    if d.rules.sample {
        let m = "Các khoảng cách đang dùng chỉ để minh họa.".into();
        mind("sampleRules", "Ngưỡng minh họa", m, &[]);
    }
    out
}

/// Whether one part lies on the other: the lid on the rim, the board on its posts, and the rest
/// on the board.
fn rests(a: &str, b: &str) -> bool {
    let is = |x, y| (a, b) == (x, y) || (a, b) == (y, x);
    is(BASE, LID) || is(BASE, BOARD) || is(BOARD, PLUG) || is(BOARD, LED) || is(BOARD, SENSOR)
}

/// The least gap asked for between two parts, or none where they are to touch.
fn limit(d: &DockSpec, a: &str, b: &str) -> Option<f64> {
    (!rests(a, b)).then_some(d.rules.min_clearance)
}

fn pair(ctx: &Ctx, d: &DockSpec, made: &Dock, a: usize, b: usize) -> springrep::Result<Pair> {
    let (a, b) = (&made.elements[a], &made.elements[b]);
    let limit = limit(d, a.id, b.id);
    let mut p = Pair {
        a: a.id,
        b: b.id,
        contact: Contact::Touching,
        gap_mm: 0.0,
        limit_mm: limit,
        shared_mm3: None,
        span: None,
        ok: limit.is_none_or(|l| l <= 0.0),
    };
    match ctx::overlap::between(ctx, &a.placed, &b.placed)? {
        Meeting::Shared(v) => {
            p.contact = Contact::Overlapping;
            p.shared_mm3 = Some(v);
            p.ok = false;
            let both = ctx::boolean::intersection(ctx, &a.placed, &b.placed)?;
            let room = ctx::measure::bbox(ctx, &both)?;
            if !room.is_empty() {
                p.span = Some([room.min.to_array(), room.max.to_array()]);
            }
        }
        Meeting::Touching => {}
        Meeting::Apart(gap) => {
            p.contact = Contact::Apart;
            p.gap_mm = gap;
            let (one, two) = (Selection::body(&a.placed), Selection::body(&b.placed));
            let c = ctx::distance::closest(ctx, &a.placed, &one, &b.placed, &two)?;
            p.span = Some([c.on_a.to_array(), c.on_b.to_array()]);
            // What is to lie on the other and does not hangs in the air.
            p.ok = limit.is_some_and(|l| gap >= l - EPS);
        }
    }
    Ok(p)
}

/// The upright sides that the feature called `name` made.
fn sides(b: &Brep, name: &str) -> Selection {
    let own = |n: String| {
        let part = n.strip_prefix(name).and_then(|r| r.strip_prefix('.'));
        part.is_some_and(|p| p != "start" && p != "end")
    };
    Selection::faces(b.face_ids().filter(|f| {
        let names = &b.face(*f).names;
        names.iter().any(|n| own(n.to_string()))
    }))
}

/// All four faces round the opening, its sill and its head too.
fn all_of(b: &Brep, name: &str) -> Selection {
    Selection::faces(b.face_ids().filter(|f| {
        let names = &b.face(*f).names;
        names.iter().any(|n| {
            n.to_string()
                .strip_prefix(name)
                .is_some_and(|r| r.starts_with('.'))
        })
    }))
}

fn gaps(ctx: &Ctx, d: &DockSpec, made: &Dock, pairs: &[Pair]) -> springrep::Result<Vec<Gap>> {
    let part = |id| made.get(id).placed.as_ref();
    let (base, lid, board, plug) = (part(BASE), part(LID), part(BOARD), part(PLUG));
    let walls = sides(base, CAVITY);
    let r = &d.rules;
    let mut out = Vec::new();
    for (id, title, elements, limit, one, other) in [
        (
            "lid_lip",
            "Gờ nắp tới thành đế",
            [LID, BASE],
            r.min_lid_gap,
            (lid, sides(lid, LIP)),
            (base, walls.clone()),
        ),
        (
            "board_wall",
            "Bo mạch tới thành đế",
            [BOARD, BASE],
            r.min_clearance,
            (board, Selection::body(board)),
            (base, walls),
        ),
        (
            "plug_opening",
            "Đầu cắm tới mép lỗ",
            [PLUG, BASE],
            r.min_clearance,
            (plug, Selection::body(plug)),
            (base, all_of(base, OPENING)),
        ),
    ] {
        // Two that take up the same room are told of as that.
        let overlap = pairs.iter().any(|p| {
            p.contact == Contact::Overlapping && elements.contains(&p.a) && elements.contains(&p.b)
        });
        if overlap {
            continue;
        }
        let c = ctx::distance::closest(ctx, one.0, &one.1, other.0, &other.1)?;
        out.push(Gap {
            id,
            title,
            elements,
            gap_mm: c.distance,
            limit_mm: limit,
            span: [c.on_a.to_array(), c.on_b.to_array()],
            ok: c.distance >= limit - EPS,
        });
    }
    Ok(out)
}

/// Slides `moving` straight along `way` past `past`, and says what it runs into. Parts that take
/// up the same room to begin with are in the way from the start.
pub fn slide(
    ctx: &Ctx,
    moving: &[(&'static str, &Body)],
    past: &[(&'static str, &Body)],
    way: Vec3,
    pairs: &[Pair],
) -> springrep::Result<Vec<Hit>> {
    let m: Vec<&Body> = moving.iter().map(|b| b.1).collect();
    let p: Vec<&Body> = past.iter().map(|b| b.1).collect();
    // As the kernel tries it by itself, but for the cell, which is told with the answer.
    let own = Sweep::default();
    let how = Sweep::new(own.inside, CELL, own.slack);
    let met = ctx::overlap::swept_contacts(ctx, &m, &p, way, &how)?;
    let mut out = Vec::new();
    for ((id, _), hit) in past.iter().zip(met) {
        let jammed = pairs.iter().any(|p| {
            let other = |x: &str| moving.iter().any(|m| m.0 == x);
            p.contact == Contact::Overlapping
                && ((p.a == *id && other(p.b)) || (p.b == *id && other(p.a)))
        });
        let after = if jammed { Some(0.0) } else { hit };
        out.extend(after.map(|after_mm| Hit {
            element: id,
            after_mm,
        }));
    }
    Ok(out)
}

fn ways(ctx: &Ctx, made: &Dock, pairs: &[Pair]) -> springrep::Result<Vec<Way>> {
    let mut bodies = Vec::new();
    for e in &made.elements {
        bodies.push((e.id, Body::new(e.placed.as_ref().clone())?));
    }
    let named = |ids: &[&'static str]| -> Vec<(&'static str, &Body)> {
        bodies
            .iter()
            .filter(|b| ids.contains(&b.0))
            .map(|b| (b.0, &b.1))
            .collect()
    };
    let mut out = Vec::new();
    for (id, title, moving, past, way) in [
        (
            "lid_off",
            "Nhấc nắp thẳng lên",
            vec![LID],
            vec![BASE, BOARD, PLUG, LED, SENSOR],
            Vec3::Z,
        ),
        (
            "plug_out",
            "Rút đầu cắm sang phải",
            vec![PLUG],
            vec![BASE, LID],
            Vec3::X,
        ),
        (
            "board_out",
            "Nhấc bo mạch lên khi đã bỏ nắp và rút đầu cắm",
            vec![BOARD, LED, SENSOR],
            vec![BASE],
            Vec3::Z,
        ),
    ] {
        let hits = slide(ctx, &named(&moving), &named(&past), way, pairs)?;
        out.push(Way {
            id,
            title,
            moving,
            past,
            direction: way.to_array(),
            clear: hits.is_empty(),
            hits,
            cell_mm: CELL,
        });
    }
    Ok(out)
}

/// What is measured, as findings where it is wrong.
fn faults(f: &Facts) -> Vec<Finding> {
    let mut out = Vec::new();
    let rule =
        |code, title: String, message: String| Finding::new(code, Severity::Rule, title, message);
    for p in f.pairs.iter().filter(|p| !p.ok) {
        let (a, b) = (named(p.a), named(p.b));
        let mut one = if let Some(v) = p.shared_mm3 {
            let m = format!("{a} và {b} cùng chiếm {} mm³.", mm(v));
            Finding {
                unit: "mm3",
                ..rule("interference", format!("{a} vướng {b}"), m).at(v, 0.0)
            }
        } else if let Some(least) = p.limit_mm {
            let m = format!(
                "{a} và {b} cách nhau {} mm, cần ít nhất {} mm.",
                mm(p.gap_mm),
                mm(least)
            );
            rule("clearance", format!("{a} sát {b}"), m).at(p.gap_mm, least)
        } else {
            let title = match (p.a, p.b) {
                (BASE, BOARD) => "Bo mạch không nằm trên trụ đỡ".into(),
                (BOARD, PLUG) => "Đầu cắm không gắn vào bo mạch".into(),
                (BOARD, LED) => "LED không đứng trên bo mạch".into(),
                (BOARD, SENSOR) => "Cảm biến không đứng trên bo mạch".into(),
                _ => format!("{a} rời {b}"),
            };
            let m = format!("{title}: hai khối cách nhau {} mm.", mm(p.gap_mm));
            rule("loose", title, m).at(p.gap_mm, 0.0)
        };
        one.elements = vec![p.a, p.b];
        one.span = p.span;
        out.push(one);
    }
    // A gap that the whole parts already fail by as much is told of once.
    let told: BTreeSet<(&str, &str, u64)> = f
        .pairs
        .iter()
        .filter(|p| !p.ok)
        .flat_map(|p| {
            [
                (p.a, p.b, p.gap_mm.to_bits()),
                (p.b, p.a, p.gap_mm.to_bits()),
            ]
        })
        .collect();
    for g in f.gaps.iter().filter(|g| !g.ok) {
        let [a, b] = g.elements;
        if told.contains(&(a, b, g.gap_mm.to_bits())) {
            continue;
        }
        let m = format!(
            "Khe đo được {} mm, cần ít nhất {} mm.",
            mm(g.gap_mm),
            mm(g.limit_mm)
        );
        let mut one = rule("clearance", format!("{}: khe hẹp", g.title), m);
        one = one.of(&g.elements).at(g.gap_mm, g.limit_mm);
        one.span = Some(g.span);
        out.push(one);
    }
    for w in &f.ways {
        // What takes up the same room from the start has been told of above. What only touches
        // and is in the way at once has not.
        let jammed = |h: &&Hit| {
            let two = |a, b| w.moving.contains(&a) && b == h.element;
            f.pairs
                .iter()
                .any(|p| p.contact == Contact::Overlapping && (two(p.a, p.b) || two(p.b, p.a)))
        };
        for h in w.hits.iter().filter(|h| !jammed(h)) {
            let m = format!(
                "{}: chạm {} sau {} mm.",
                w.title,
                named(h.element),
                mm(h.after_mm)
            );
            let mut one = rule("wayBlocked", "Đường tháo bị chặn".into(), m).at(h.after_mm, 0.0);
            one.elements = w.moving.iter().copied().chain([h.element]).collect();
            out.push(one);
        }
    }
    out
}

/// What a part is called.
pub fn named(id: &str) -> &'static str {
    match id {
        BASE => "Đế",
        LID => "Nắp",
        BOARD => "Bo mạch",
        PLUG => "Đầu cắm",
        LED => "LED",
        SENSOR => "Cảm biến",
        _ => "Chi tiết",
    }
}

/// What the figures of `d` say without making it.
pub fn figures(d: &DockSpec) -> Vec<Finding> {
    let mut out = inputs(d);
    if out.is_empty() {
        out = shapes(d);
        out.extend(posts_at_walls(d));
    }
    if out.is_empty() {
        out = figures_rules(d);
    }
    out
}

/// Measures how the parts of `made` stand to each other.
pub fn facts(ctx: &Ctx, d: &DockSpec, made: &Dock) -> Result<Facts, Failure> {
    let mut pairs = Vec::new();
    for a in 0..made.elements.len() {
        for b in a + 1..made.elements.len() {
            pairs.push(pair(ctx, d, made, a, b).map_err(at("Đo khoảng cách"))?);
        }
    }
    let gaps = gaps(ctx, d, made, &pairs).map_err(at("Đo khe"))?;
    let ways = ways(ctx, made, &pairs).map_err(at("Thử đường tháo"))?;
    Ok(Facts { pairs, gaps, ways })
}

/// Examines `d`: its figures, and where they make a shape, its solids.
pub fn examine(ctx: &Ctx, d: &DockSpec) -> Result<Examined, Failure> {
    let t = Instant::now();
    let mut findings = figures(d);
    let made = if findings.iter().all(|f| f.severity.keeps()) {
        let made = dock(ctx, d)?;
        let facts = facts(ctx, d, &made)?;
        findings.splice(0..0, faults(&facts));
        Some((made, facts))
    } else {
        None
    };
    findings.sort_by_key(|f| !f.severity.blocks());
    Ok(Examined {
        content_hash: content_hash(d),
        findings,
        made,
        milliseconds: t.elapsed().as_secs_f64() * 1e3,
    })
}
