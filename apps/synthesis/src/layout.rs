//! The mechanism: three disc cams on one shaft, one over the other, and what takes their three pushes
//! to one tool.
//!
//! The lowest cam pushes a slide out along x. On a rail across the end of that slide runs a carrier,
//! and the second cam pushes a slide along y whose arm takes the carrier along that rail by a pin in
//! a slot. So the carrier goes by x and y at once. The tool is a rod that goes up and down in the
//! carrier and hangs by a collar on a plate, and the third cam lifts that plate by a slanted slot.
//! No part is told where to go but the shaft.
//!
//! Everything is laid out from the strokes, the sizes of the cams and a few widths; nothing here
//! knows what is drawn. Lengths are in mm, in axes whose origin is on the shaft, at the underside of
//! the lowest cam: u and v along x and y of the target's frame, w up.

use std::f64::consts::FRAC_1_SQRT_2;

use parametric::expr::number;
use parametric::motion::{KEPT, SCHEMA as MOTION};
use parametric::target::Target;
use serde_json::{Map, Value, json};

use crate::law::Law;
use crate::profile::{Drawn, Sizes, Stretch, tidy};

/// Of the shaft and of the pins that go in slots, radius.
pub(crate) const SHAFT: f64 = 5.0;
const PIN: f64 = 3.0;
/// Bars are twice this wide, and this high.
const HALF: f64 = 5.0;
const HIGH: f64 = 8.0;
/// Guides are this long along what they guide.
const GUIDE: f64 = 16.0;
/// The least material beside an opening.
const WALL: f64 = 4.0;
/// The rod of the tool is twice this wide, and its round end this wide.
pub const ROD: f64 = 3.0;
/// The base, the plate the tool hangs on, and its collar.
pub(crate) const BASE: f64 = 8.0;
const PLATE: f64 = 5.0;
const COLLAR: f64 = 4.0;
/// How far a slot goes on past where its pin ever comes, at each end.
const SPARE: f64 = 1.0;
/// How far the collar lies over the edge of the opening it covers, at least.
const LAP: f64 = 3.0;
/// How far a joined piece reaches into the one it is joined to.
const INTO: f64 = 1.0;
/// Of a contact between two faces that lie on each other.
const DEEP: f64 = 0.001;
/// How far the place of a contact goes on past the faces that touch.
const ROUND: f64 = 0.5;

/// What the sizes of all parts hang on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub sizes: Sizes,
    /// Of x, y and z.
    pub strokes: [f64; 3],
    /// How thick a cam is.
    pub thick: f64,
    /// Between parts that pass each other.
    pub gap: f64,
    /// On each side of what slides or turns in something.
    pub play: f64,
}

/// Where everything is. Names of heights begin with w, of places along x with u, along y with v.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub f: Frame,
    /// The radius of a roller's pin.
    pub core: f64,
    column: [f64; 2],
    side_column: [f64; 2],
    rail: f64,
    /// The rod's axis at the least x, and half the opening across.
    pub rod: f64,
    across: f64,
    bar: [f64; 3],
    pub cams: [f64; 3],
    arm: f64,
    arm_half: f64,
    lug: f64,
    plate: f64,
    collar: [f64; 2],
    blade: [f64; 2],
    /// The middle of the slanted slot: along x and up.
    slot: [f64; 2],
    bracket: f64,
    bearing: f64,
}

/// The least radius of the roller's axis for which the roller, its pin and the cam have room beside
/// the shaft.
pub fn least_base(roller: f64, gap: f64) -> f64 {
    let cam = roller + SHAFT + WALL;
    let bar = SHAFT + gap + core(roller) + LAP;
    cam.max(bar)
}

fn core(roller: f64) -> f64 {
    (roller / 2.0).max(1.0)
}

impl Layout {
    pub fn of(f: Frame) -> Layout {
        let Frame {
            sizes,
            strokes: [sx, sy, sz],
            thick,
            gap,
            play,
        } = f;
        let most = sx.max(sy).max(sz);
        let core = core(sizes.roller);
        let past = sizes.base + most + sizes.roller + gap;
        let column = [past, past + GUIDE];
        let half = HALF + play + WALL + LAP;
        let arm_half = PIN + play + WALL;
        let arm = half + gap + arm_half;
        let near = past.max(arm + arm_half + sy + gap);
        let side_column = [near, near + GUIDE];
        // Heights.
        let bar_x = thick + gap;
        let cam_y = bar_x + HIGH + gap;
        let bar_y = cam_y + thick + gap;
        let plate = bar_y + HIGH + INTO + gap;
        let bar_z = plate + PLATE + COLLAR + sz + gap;
        let cam_z = bar_z - gap - thick;
        // The blade with the slanted slot, and the lug whose pin is in it.
        let end = SPARE * FRAC_1_SQRT_2 + PIN + play;
        let blade = [sz + 2.0 * (end + WALL), sz + 2.0 * (end + WALL)];
        let slot = [column[1] + gap + blade[0] / 2.0, bar_z + blade[1] / 2.0];
        let lug = slot[0] + sz / 2.0;
        let collar = [ROD + gap + sx + LAP, ROD + gap + sy + LAP];
        // The rail lies where the carrier's inner wall has room before it and the collar beside the lug.
        let head = HIGH + play + WALL + play + ROD;
        let rail = column[1] + gap + HIGH + gap + WALL + INTO + play;
        let rail = rail.max(lug + 2.0 * PIN + gap + collar[0] - head);
        let bracket = bar_z + blade[1] + gap;
        Layout {
            f,
            core,
            column,
            side_column,
            rail,
            rod: rail + head,
            across: 2.0 * WALL + sy / 2.0 + gap,
            bar: [bar_x, bar_y, bar_z],
            cams: [0.0, cam_y, cam_z],
            arm,
            arm_half,
            lug,
            plate,
            collar,
            blade,
            slot,
            bracket,
            bearing: bar_z + HIGH + gap,
        }
    }

    /// How long, wide and high a box has to be that holds all of it at every angle, mm. No size is
    /// less for a larger roller, a larger radius or a longer stroke.
    pub fn room(&self) -> [f64; 3] {
        let [sx, sy, sz] = self.f.strokes;
        let wall = self.f.sizes.base + sx.max(sy).max(sz) - self.f.sizes.roller;
        let outer = [
            self.arm_end() + 0.0,
            self.rod + sx + self.collar[0],
            self.rod + sx + ROD + self.f.play + WALL,
        ];
        let long = outer.into_iter().fold(0.0, f64::max) + wall.max(GUIDE);
        let far = self.side_column[1] + 2.0 + sy;
        let back = wall
            .max(GUIDE)
            .max(self.across + 7.0)
            .max(self.collar[1] + sy / 2.0);
        let up = (self.bearing + HIGH + 15.0).max(self.bracket + 12.0 + sz);
        [long, far + back, up + self.f.gap + BASE]
    }

    fn arm_end(&self) -> f64 {
        self.rod + self.f.strokes[0] + SPARE + PIN + self.f.play + WALL
    }

    /// Where the shaft stands in the target's frame.
    pub fn origin(&self, laws: &[Law; 3]) -> [f64; 3] {
        let [x, y, z] = [0, 1, 2].map(|k| laws[k].least);
        [
            x - self.rod,
            y + self.f.strokes[1] / 2.0,
            z + BASE + self.f.gap,
        ]
    }
}

fn n(v: f64) -> Value {
    number(tidy(v))
}

fn at(p: [f64; 3]) -> Value {
    json!(p.map(n))
}

fn param(id: &str) -> Value {
    json!({ "param": id })
}

/// Profiles and features of one part, by name.
#[derive(Default)]
struct Shape {
    profiles: Map<String, Value>,
    features: Map<String, Value>,
}

impl Shape {
    /// A run of straight edges, drawn up from `from` to `to`.
    fn prism(&mut self, id: &str, corners: &[[f64; 2]], holes: Vec<Value>, h: [f64; 2]) {
        let mut loops = Map::new();
        let corners: Vec<Value> = corners.iter().map(|c| json!(c.map(n))).collect();
        loops.insert("edge".into(), json!({ "polygon": corners }));
        for (k, hole) in holes.into_iter().enumerate() {
            loops.insert(format!("hole_{}", k + 1), hole);
        }
        self.extrude(id, json!({ "loops": loops }), h);
    }

    fn block(&mut self, id: &str, u: [f64; 2], v: [f64; 2], w: [f64; 2]) {
        self.prism(id, &rectangle(u, v), Vec::new(), w);
    }

    fn round(&mut self, id: &str, c: [f64; 2], radius: f64, w: [f64; 2]) {
        self.extrude(id, json!({ "loops": { "edge": circle(c, radius) } }), w);
    }

    fn extrude(&mut self, id: &str, profile: Value, [from, to]: [f64; 2]) {
        self.profiles.insert(id.into(), profile);
        let f = json!({ "op": "extrude", "profile": id, "from": n(from), "to": n(to) });
        self.features.insert(id.into(), f);
    }

    /// An outline in the plane of x and z, drawn along y from `v[0]` to `v[1]`.
    fn upright(&mut self, id: &str, mut profile: Value, v: [f64; 2]) {
        profile["plane"] = json!({ "normal": [0, -1, 0], "x": [1, 0, 0] });
        self.extrude(id, profile, [-v[1], -v[0]]);
    }

    fn union(&mut self, id: &str, of: &[&str]) {
        self.features
            .insert(id.into(), json!({ "op": "union", "of": of }));
    }

    fn cut(&mut self, id: &str, from: &str, tools: &[&str]) {
        let f = json!({ "op": "cut", "from": from, "tools": tools });
        self.features.insert(id.into(), f);
    }

    fn part(self, title: &str, body: &str) -> Value {
        json!({
            "title": title,
            "profiles": self.profiles,
            "features": self.features,
            "body": body,
        })
    }
}

fn rectangle(u: [f64; 2], v: [f64; 2]) -> [[f64; 2]; 4] {
    [[u[0], v[0]], [u[1], v[0]], [u[1], v[1]], [u[0], v[1]]]
}

fn circle(c: [f64; 2], radius: f64) -> Value {
    json!({ "circle": { "center": c.map(n), "diameter": n(2.0 * radius) } })
}

fn opening(u: [f64; 2], v: [f64; 2]) -> Value {
    json!({ "polygon": rectangle(u, v).map(|c| c.map(n)) })
}

/// A slot about `c` along `way`, a unit vector, its two round ends `half` from its middle.
fn slot(c: [f64; 2], way: [f64; 2], half: f64, radius: f64) -> Value {
    let on = |t: f64, s: f64| {
        json!([
            n(c[0] + t * way[0] - s * way[1]),
            n(c[1] + t * way[1] + s * way[0])
        ])
    };
    json!({ "path": {
        "start": on(-half, -radius),
        "segments": [
            { "line": on(half, -radius) },
            { "arc": { "through": on(half + radius, 0.0), "to": on(half, radius) } },
            { "line": on(-half, radius) },
            { "arc": { "through": on(-half - radius, 0.0), "to": on(-half, -radius) } },
        ],
    } })
}

/// The wall of a cam as a closed outline.
fn wall(d: &Drawn) -> Value {
    if d.stretches.is_empty() {
        return circle([0.0, 0.0], d.start[0]);
    }
    let there = |p: [f64; 2]| json!(p.map(number));
    let segments = d.stretches.iter().map(|s| match *s {
        Stretch::Line { to } => json!({ "line": there(to) }),
        Stretch::Arc { through, to } => {
            json!({ "arc": { "through": there(through), "to": there(to) } })
        }
    });
    json!({ "path": { "start": there(d.start), "segments": segments.collect::<Vec<_>>() } })
}

/// The ids of what is placed. The frame has the name the target gives it, and no other may have that.
struct Ids(String);

impl Ids {
    fn of(&self, id: &str) -> String {
        if id == self.0 {
            format!("{id}_1")
        } else {
            id.into()
        }
    }
}

/// The three coordinates: what is said of each, and the way its slide goes, as an angle.
pub const AXES: [&str; 3] = ["x", "y", "z"];
const TURNED: [f64; 3] = [0.0, 90.0, 0.0];

/// The model of it, with `target` beside it. `lift` is how far each slide is out at angle 0.
pub fn model(l: &Layout, t: &Target, laws: &[Law; 3], walls: &[Drawn; 3], lift: [f64; 3]) -> Value {
    let Frame {
        sizes: Sizes { base, .. },
        strokes: [sx, sy, sz],
        thick,
        gap,
        play,
    } = l.f;
    let ids = Ids(t.frame.clone());
    let (column, side) = (l.column, l.side_column);
    let [wx, wy, wz] = l.bar;
    let origin = l.origin(laws);
    let ring = [INTO, thick - INTO];
    let boss = base - l.core - LAP;
    let half = HALF + play + WALL + LAP;
    let floor = [-gap - BASE, -gap];
    let mut parts = Map::new();

    // The frame, in the target's own axes.
    let [ou, ov, ow] = origin;
    let mut s = Shape::default();
    let on = |a: [f64; 2], o: f64| a.map(|v| v + o);
    let mut solid = |id: &str, u: [f64; 2], v: [f64; 2], w: [f64; 2]| {
        s.block(id, on(u, ou), on(v, ov), on(w, ow));
    };
    let under = [floor[1] - INTO, 0.0];
    solid("base", [-GUIDE, column[1]], [-GUIDE, side[1]], floor);
    let top = l.bracket + 10.0;
    solid("column", column, [-half, half], [under[0], top]);
    solid(
        "side_column",
        [-half, half],
        side,
        [under[0], wy + HIGH + play + WALL + LAP],
    );
    let bearing = [l.bearing, l.bearing + HIGH];
    solid("bearing", [-half, column[0] + INTO], [-half, half], bearing);
    let lug = ([l.lug - 2.0 * PIN, l.lug + 2.0 * PIN], {
        let v = HALF + gap;
        [v, v + 2.0 * PIN]
    });
    let wide = |a: [f64; 2], by: f64| [a[0] - by, a[1] + by];
    let held = play + WALL + LAP - INTO;
    solid(
        "bracket",
        [column[0], lug.0[1] + held],
        wide(lug.1, held),
        [l.bracket, top],
    );
    // What is taken out of it: the ways of the three slides and of the lift, and the two bores.
    let open = |h: f64| [h - play, h + HIGH + play];
    let slide = HALF + play;
    solid("way_x", wide(column, 1.0), [-slide, slide], open(wx));
    solid("way_z", wide(column, 1.0), [-slide, slide], open(wz));
    solid("way_y", [-slide, slide], wide(side, 1.0), open(wy));
    solid(
        "way_lift",
        wide(lug.0, play),
        wide(lug.1, play),
        [l.bracket - 1.0, top + 1.0],
    );
    let bore = SHAFT + play;
    s.round(
        "bore",
        [ou, ov],
        bore,
        on([floor[0] - 1.0, bearing[1] + 1.0], ow),
    );
    let solids = ["base", "column", "side_column", "bearing", "bracket"];
    s.union("all", &solids);
    let ways = ["way_x", "way_z", "way_y", "way_lift", "bore"];
    s.cut("made", "all", &ways);
    parts.insert(
        "frame".into(),
        s.part("Khung: đế, hai cột dẫn hướng, hai gối trục", "made"),
    );

    let mut s = Shape::default();
    s.round(
        "bar",
        [0.0, 0.0],
        SHAFT,
        [floor[0] + 0.5, bearing[1] + 15.0],
    );
    parts.insert("shaft".into(), s.part("Trục quay duy nhất", "bar"));

    for (k, axis) in AXES.iter().enumerate() {
        let mut s = Shape::default();
        let loops = json!({ "wall": wall(&walls[k]), "bore": circle([0.0, 0.0], SHAFT) });
        s.extrude("disc", json!({ "loops": loops }), [0.0, thick]);
        let title = format!("Cam đĩa trục {}", axis.to_uppercase());
        parts.insert(format!("cam_{axis}"), s.part(&title, "disc"));
    }
    let mut s = Shape::default();
    let loops = json!({
        "rim": { "circle": { "diameter": { "mul": [2, param("roller_r")] } } },
        "bore": circle([0.0, 0.0], l.core),
    });
    s.extrude("ring", json!({ "loops": loops }), ring);
    parts.insert("roller".into(), s.part("Con lăn", "ring"));

    // The slide along x, with the rail across its end.
    let mut s = Shape::default();
    let plate = column[1] + gap;
    let (outer, w) = (l.across + 7.0, [wx, wx + HIGH]);
    let corners = [
        [boss, -HALF],
        [plate, -HALF],
        [plate, -outer],
        [l.rail + HIGH, -outer],
        [l.rail + HIGH, outer],
        [plate, outer],
        [plate, HALF],
        [boss, HALF],
    ];
    let hole = opening([plate + HIGH, l.rail], [-l.across, l.across]);
    s.prism("bar", &corners, vec![hole], w);
    s.round("pin", [base, 0.0], l.core, [INTO / 2.0, w[0] + INTO]);
    s.union("made", &["bar", "pin"]);
    parts.insert(
        "slide_x".into(),
        s.part("Con trượt X, có ray ngang ở đầu", "made"),
    );

    // The slide along y, with the arm that takes the carrier along.
    let mut s = Shape::default();
    let stem = (l.arm - l.arm_half - 2.0).min(boss);
    let (low, high) = (l.arm - l.arm_half, l.arm + l.arm_half);
    let (end, tail) = (l.arm_end(), side[1] + 2.0);
    let corners = [
        [-HALF, stem],
        [HALF, stem],
        [HALF, low],
        [end, low],
        [end, high],
        [HALF, high],
        [HALF, tail],
        [-HALF, tail],
    ];
    let reach = [sx / 2.0 + SPARE, sz * FRAC_1_SQRT_2 + SPARE];
    let taken = [l.rod + sx / 2.0, l.arm];
    let hole = slot(taken, [1.0, 0.0], reach[0], PIN + play);
    s.prism("arm", &corners, vec![hole], [wy, wy + HIGH]);
    let pin = [wy - gap - thick + INTO / 2.0, wy + INTO];
    s.round("pin", [0.0, base], l.core, pin);
    s.union("made", &["arm", "pin"]);
    parts.insert(
        "slide_y".into(),
        s.part("Con trượt Y, có tay kéo bàn mang", "made"),
    );

    // The slide of the third cam, with the slanted slot at its end.
    let mut s = Shape::default();
    let (from, tip) = (column[1] + gap, column[1] + gap + l.blade[0]);
    let corners = [
        [boss, wz],
        [tip, wz],
        [tip, wz + l.blade[1]],
        [from, wz + l.blade[1]],
        [from, wz + HIGH],
        [boss, wz + HIGH],
    ]
    .map(|c| c.map(n));
    let hole = slot(
        l.slot,
        [FRAC_1_SQRT_2, -FRAC_1_SQRT_2],
        // The pin goes as far along x as it goes up.
        reach[1],
        PIN + play,
    );
    let outline = json!({ "loops": { "edge": { "polygon": corners }, "slot": hole } });
    s.upright("blade", outline, [-HALF, HALF]);
    let pin = [wz - gap - thick + INTO / 2.0, wz + INTO];
    s.round("pin", [base, 0.0], l.core, pin);
    s.union("made", &["blade", "pin"]);
    parts.insert(
        "slide_z".into(),
        s.part("Con trượt Z, có rãnh chéo 45° để nâng", "made"),
    );

    // The carrier: about the rail, about the rod, and with the pin the arm takes it by.
    let mut s = Shape::default();
    let (deep, over) = (wx - play - WALL, wx + HIGH + play + WALL);
    let inner = l.rail - play - WALL - INTO;
    let outer = l.rod + ROD + play + WALL;
    s.block(
        "body",
        [inner, outer],
        [-2.0 * WALL, 2.0 * WALL],
        [deep, over],
    );
    let ear = [l.rod - HALF, l.rod + HALF];
    let taken = l.arm + sy / 2.0;
    s.block("ear", ear, [2.0 * WALL - INTO, taken + HALF], [deep, over]);
    s.round("pin", [l.rod, taken], PIN, [over - INTO, wy + HIGH + INTO]);
    s.union("all", &["body", "ear", "pin"]);
    s.block(
        "way_rail",
        [l.rail - play, l.rail + HIGH + play],
        [-2.0 * WALL - 1.0, 2.0 * WALL + 1.0],
        open(wx),
    );
    let rod = ROD + play;
    s.block(
        "way_rod",
        [l.rod - rod, l.rod + rod],
        [-rod, rod],
        [deep - 1.0, over + 1.0],
    );
    s.cut("made", "all", &["way_rail", "way_rod"]);
    parts.insert(
        "carrier".into(),
        s.part("Bàn mang: chạy trên ray của X, bị tay Y kéo", "made"),
    );

    // The lift: the plate the tool hangs on, and the lug with the pin in the slanted slot.
    let mut s = Shape::default();
    let edge = ROD + gap;
    let rim = edge + 2.0 * PIN;
    let across = (sy / 2.0 + rim).max(lug.1[1]);
    let hole = opening(
        [l.rod - edge, l.rod + sx + edge],
        [-sy / 2.0 - edge, sy / 2.0 + edge],
    );
    let corners = rectangle([lug.0[0], l.rod + sx + rim], [-across, across]);
    let on_top = l.plate + PLATE;
    s.prism("plate", &corners, vec![hole], [l.plate, on_top]);
    s.block("lug", lug.0, lug.1, [l.plate + INTO, top + 2.0]);
    // The pin is drawn across, at the height it has where the slide is at its least.
    let pin = json!({ "loops": { "edge": circle([l.lug, l.slot[1] - sz / 2.0], PIN) } });
    s.upright("pin", pin, [-HALF - gap, lug.1[0] + INTO]);
    s.union("made", &["plate", "lug", "pin"]);
    parts.insert(
        "lift".into(),
        s.part("Bàn nâng, đỡ vai của đầu công tác", "made"),
    );

    // The tool: its point is its own origin.
    let mut s = Shape::default();
    let hung = on_top + gap + BASE;
    let (cu, cv) = (l.collar[0], l.collar[1]);
    s.round("point", [0.0, 0.0], ROD / 2.0, [0.0, 2.0 * WALL]);
    s.block("rod", [-ROD, ROD], [-ROD, ROD], [WALL, hung + INTO]);
    s.block("collar", [-cu, cu], [-cv, cv], [hung, hung + COLLAR]);
    s.union("made", &["point", "rod", "collar"]);
    parts.insert(
        "tool".into(),
        s.part("Đầu công tác: mũi, thân vuông và vai tựa", "made"),
    );

    // Where each stands at angle 0.
    let phase = |k: usize| {
        let p = param(&format!("phase_{}", AXES[k]));
        match TURNED[k] {
            0.0 => p,
            by => json!({ "add": [p, { "deg": n(by) }] }),
        }
    };
    let put = |by: [f64; 3]| json!([{ "translate": at([0, 1, 2].map(|k| origin[k] + by[k])) }]);
    let mut placed = Map::new();
    let mut place = |id: &str, part: &str, title: &str, steps: Option<Value>| {
        let mut o = json!({ "part": part, "title": title });
        if let Some(steps) = steps {
            o["place"] = steps;
        }
        placed.insert(id.into(), o);
    };
    place(&t.frame, "frame", "Khung, đứng yên", None);
    let shaft = ids.of("shaft");
    place(&shaft, "shaft", "Trục", Some(put([0.0; 3])));
    let [x, y, z] = lift;
    let mut joints = Map::new();
    let start = |k: usize| origin[k];
    joints.insert(
        "turn".into(),
        json!({
            "type": "revolute",
            "title": "Trục quay trong hai gối của khung",
            "base": { "on": t.frame, "origin": at([start(0), start(1), start(2)]) },
            "moving": { "on": shaft },
        }),
    );
    let out = [[x, 0.0], [0.0, y], [z, 0.0]];
    for (k, axis) in AXES.iter().enumerate() {
        let (cam, roller, slide) = (
            ids.of(&format!("cam_{axis}")),
            ids.of(&format!("roller_{axis}")),
            ids.of(&format!("slide_{axis}")),
        );
        let up = l.cams[k];
        let name = axis.to_uppercase();
        let mut steps = vec![json!({ "rotate": { "axis": [0, 0, 1], "angle": phase(k) } })];
        steps.extend(
            put([0.0, 0.0, up])
                .as_array()
                .cloned()
                .into_iter()
                .flatten(),
        );
        place(
            &cam,
            &format!("cam_{axis}"),
            &format!("Cam {name}"),
            Some(json!(steps)),
        );
        let [du, dv] = out[k];
        place(
            &slide,
            &format!("slide_{axis}"),
            &format!("Con trượt {name}"),
            Some(put([du, dv, 0.0])),
        );
        let (axle, way, side) = if k == 1 {
            ([0.0, base, up], json!([0, 1, 0]), json!([1, 0, 0]))
        } else {
            ([base, 0.0, up], json!([1, 0, 0]), json!([0, 1, 0]))
        };
        let there = put([axle[0] + du, axle[1] + dv, up]);
        place(&roller, "roller", &format!("Con lăn {name}"), Some(there));
        joints.insert(
            format!("key_{axis}"),
            json!({
                "type": "fixed",
                "title": format!("Cam {name} gắn cứng trên trục, lỗ khít trục; đổi pha bằng phase_{axis}"),
                "base": { "on": shaft },
                "moving": { "on": cam },
            }),
        );
        joints.insert(
            format!("guide_{axis}"),
            json!({
                "type": "prismatic",
                "title": format!("Con trượt {name} chạy trong cột của khung"),
                "base": { "on": t.frame, "origin": at(origin), "axis": way, "x": side },
                "moving": { "on": slide, "axis": way, "x": side },
            }),
        );
        joints.insert(
            format!("axle_{axis}"),
            json!({
                "type": "fixed",
                "title": format!("Con lăn {name} gắn cứng trên chốt: vật tì tròn lý tưởng, chưa mô phỏng quay tự do"),
                "base": { "on": slide },
                "moving": { "on": roller },
            }),
        );
        joints.insert(
            format!("push_{axis}"),
            json!({
                "type": "cam_roller",
                "title": format!("Cam {name} đẩy con lăn; có gì đó luôn ép chúng vào nhau"),
                "cam": { "on": cam, "origin": at([0.0, 0.0, thick / 2.0]) },
                "roller": { "on": roller, "origin": at([0.0, 0.0, thick / 2.0]) },
                "radius": param("roller_r"),
                "kept": KEPT,
                "maxPressureAngle": param("pressure_max"),
            }),
        );
    }
    let (carrier, lift_id, tool) = (ids.of("carrier"), ids.of("lift"), ids.of("tool"));
    place(
        &carrier,
        "carrier",
        "Bàn mang",
        Some(put([x, y - sy / 2.0, 0.0])),
    );
    place(&lift_id, "lift", "Bàn nâng", Some(put([0.0, 0.0, z])));
    place(
        &tool,
        "tool",
        "Đầu công tác",
        Some(put([l.rod + x, y - sy / 2.0, z - gap - BASE])),
    );
    let up = json!([0, 0, 1]);
    joints.insert(
        "rail".into(),
        json!({
            "type": "prismatic",
            "title": "Bàn mang chạy theo Y trên ray của con trượt X",
            "base": { "on": ids.of("slide_x"), "axis": [0, 1, 0] },
            "moving": { "on": carrier, "axis": [0, 1, 0] },
        }),
    );
    joints.insert(
        "take_y".into(),
        json!({
            "type": "pin_in_slot",
            "title": "Chốt của bàn mang trong rãnh dọc X của tay Y",
            "pin": { "on": carrier, "origin": at([l.rod, taken, wy]) },
            "slot": { "on": ids.of("slide_y"), "origin": at([l.rod + sx / 2.0, l.arm, wy]) },
            "min": n(-reach[0]),
            "max": n(reach[0]),
        }),
    );
    joints.insert(
        "rod".into(),
        json!({
            "type": "prismatic",
            "title": "Đầu công tác lên xuống trong bàn mang",
            "base": { "on": carrier, "origin": at([l.rod, 0.0, 0.0]), "axis": up },
            "moving": { "on": tool, "axis": up },
        }),
    );
    joints.insert(
        "stem".into(),
        json!({
            "type": "prismatic",
            "title": "Bàn nâng lên xuống trong giá của khung",
            "base": { "on": t.frame, "origin": at(origin), "axis": up },
            "moving": { "on": lift_id, "axis": up },
        }),
    );
    let slanted = json!([1, 0, -1]);
    joints.insert(
        "take_z".into(),
        json!({
            "type": "pin_in_slot",
            "title": "Chốt của bàn nâng trong rãnh chéo của con trượt Z",
            "pin": { "on": lift_id, "origin": at([l.lug, 0.0, l.slot[1] - sz / 2.0]), "axis": [0, 1, 0], "x": slanted },
            "slot": { "on": ids.of("slide_z"), "origin": at([l.slot[0], 0.0, l.slot[1]]), "axis": [0, 1, 0], "x": slanted },
            "min": n(-reach[1]),
            "max": n(reach[1]),
        }),
    );
    joints.insert(
        "rest".into(),
        json!({
            "type": "point_on_plane",
            "title": "Vai của đầu công tác tựa trên bàn nâng; có gì đó luôn ép nó xuống",
            "point": { "on": tool, "origin": at([0.0, 0.0, hung]) },
            "plane": { "on": lift_id, "origin": at([l.rod, 0.0, on_top]) },
            "kept": KEPT,
        }),
    );
    let mut probes = Map::new();
    probes.insert(
        t.tool.clone(),
        json!({ "title": "Mũi của đầu công tác", "on": tool, "in": t.frame }),
    );
    // What holds the cams on the shaft and the rollers on their pins: one round face in another.
    let mut contacts = Map::new();
    for axis in AXES {
        let [cam, roller, slide] =
            ["cam", "roller", "slide"].map(|part| ids.of(&format!("{part}_{axis}")));
        let name = axis.to_uppercase();
        for (id, title, [on, held], r) in [
            (
                "key",
                format!("Lỗ cam {name} ôm trục"),
                [&cam, &shaft],
                SHAFT,
            ),
            (
                "axle",
                format!("Lỗ con lăn {name} ôm chốt"),
                [&roller, &slide],
                l.core,
            ),
        ] {
            contacts.insert(
                format!("{id}_{axis}"),
                json!({
                    "title": title,
                    "between": [on, held],
                    "region": {
                        "on": on,
                        "origin": [0, 0, 0],
                        "radius": n(r + ROUND),
                        "from": n(-ROUND),
                        "to": n(thick + ROUND),
                    },
                    "depth": DEEP,
                }),
            );
        }
    }
    contacts.insert(
        "rest".into(),
        json!({
            "title": "Vai tựa trên bàn nâng",
            "between": [tool, lift_id],
            "region": {
                "on": tool,
                "origin": at([0.0, 0.0, hung]),
                "radius": n(cu.hypot(cv).ceil() + 1.0),
                "from": -ROUND,
                "to": ROUND,
            },
            "depth": DEEP,
        }),
    );
    json!({
        "parameters": {},
        "parts": parts,
        "occurrences": placed,
        "motion": {
            "schema": MOTION,
            "title": "Ba cam đĩa trên một trục đưa một đầu công tác theo X, Y và Z",
            "ground": [t.frame],
            "joints": joints,
            "driver": { "joint": "turn", "from": 0, "to": 360, "endless": true },
            "probes": probes,
            "contacts": contacts,
        },
        "target": t.value(),
    })
}
