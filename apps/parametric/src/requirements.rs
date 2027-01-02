//! What the shapes of a model are for, as far as somebody said it, `hsa.requirements/v1`: a block of
//! its own in the model. Which openings a part must have, how wide, where and how far from an edge,
//! and how thin its walls may be. A model that has none asks for nothing. This reads and writes the
//! block; whether a part is as it says is found out in [`crate::judged`].

use std::collections::BTreeMap;

use serde_json::{Value, json};
use springrep::math::Vec3;

use crate::expr::{Expr, Kind, said};
use crate::model::{Fields, Out, PartDef, Reader, each, join, kind_of, point};
use crate::resolve::{self, missing};

pub const SCHEMA: &str = "hsa.requirements/v1";

/// The most a model may ask for of each, and the most places one entry names.
pub const MAX_HOLES: usize = 64;
pub const MAX_WALLS: usize = 64;
pub const MAX_AT: usize = 128;
/// How far a size or a place may be off where nothing is said, mm. It is for nominal figures held
/// against each other, and no tolerance of any making.
pub const TOLERANCE: f64 = 1e-6;
/// The bounds of what may be said instead: the kernel tells no two points apart below the one, and
/// above the other a hole would pass for its neighbour.
pub const TOLERANCES: [f64; 2] = [1e-7, 1.0];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Requirements {
    pub holes: BTreeMap<String, HoleRule>,
    pub walls: BTreeMap<String, WallRule>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleKind {
    /// Round, and open at both ends.
    Through,
    /// Round, with a floor that nothing goes through.
    Blind,
    /// Two half rounds and two flats between them, open at both ends unless it is said to have a
    /// floor.
    Slot,
}

/// Openings of one kind and size in one part.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleRule {
    pub title: Option<String>,
    pub part: String,
    /// The tool they are cut by, or the pattern of it.
    pub feature: Option<String>,
    pub kind: HoleKind,
    /// Of a slot, whether it has to go through. A round hole says so by its kind.
    pub through: bool,
    /// Whether the model is held back while it is not so.
    pub required: bool,
    pub count: Option<Expr>,
    /// Of a slot, its width.
    pub diameter: Option<Expr>,
    /// Of a slot, from end to end.
    pub length: Option<Expr>,
    /// A point on the axis of each, in the axes of the part.
    pub at: Vec<[Expr; 3]>,
    pub axis: Option<[Expr; 3]>,
    pub tolerance: Expr,
    /// The least material between one and any surface that is not its own mouth.
    pub edge: Option<Expr>,
}

/// How thin a part may be anywhere.
#[derive(Clone, Debug, PartialEq)]
pub struct WallRule {
    pub title: Option<String>,
    pub part: String,
    pub least: Expr,
    pub required: bool,
}

impl HoleKind {
    pub const ALL: [HoleKind; 3] = [HoleKind::Through, HoleKind::Blind, HoleKind::Slot];

    pub fn name(self) -> &'static str {
        match self {
            HoleKind::Through => "through_hole",
            HoleKind::Blind => "blind_hole",
            HoleKind::Slot => "slot",
        }
    }
}

fn may(r: &mut Reader, o: Fields, path: &str, name: &str) -> Option<Option<Expr>> {
    match o.get(name) {
        None => Some(None),
        Some(v) => r.expr(v, &join(path, name)).map(Some),
    }
}

/// Yes or no at `name`, and yes where nothing is said.
fn yes(r: &mut Reader, o: Fields, path: &str, name: &str) -> Option<bool> {
    match o.get(name) {
        None => Some(true),
        Some(Value::Bool(b)) => Some(*b),
        Some(v) => {
            let m = format!("“{name}” cần true hoặc false, nhận {}.", kind_of(v));
            let fix = "Bỏ trường này nếu là có: không ghi gì nghĩa là true.";
            r.no("type_wrong", &join(path, name), m, fix);
            None
        }
    }
}

impl Requirements {
    pub(crate) fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Requirements> {
        let o = r.object(v, path, &["schema", "holes", "walls"])?;
        r.versioned(o, path, SCHEMA)?;
        let holes = match o.get("holes") {
            None => Some(BTreeMap::new()),
            Some(_) => r.each(o, path, "holes", MAX_HOLES, HoleRule::read),
        };
        let walls = match o.get("walls") {
            None => Some(BTreeMap::new()),
            Some(_) => r.each(o, path, "walls", MAX_WALLS, WallRule::read),
        };
        Some(Requirements {
            holes: holes?,
            walls: walls?,
        })
    }

    pub(crate) fn value(&self) -> Value {
        Out::new()
            .put("schema", json!(SCHEMA))
            .may(
                "holes",
                (!self.holes.is_empty()).then(|| each(&self.holes, HoleRule::value)),
            )
            .may(
                "walls",
                (!self.walls.is_empty()).then(|| each(&self.walls, WallRule::value)),
            )
            .done()
    }

    pub(crate) fn expressions(&self) -> Vec<&Expr> {
        let mut out = Vec::new();
        for h in self.holes.values() {
            out.extend(h.count.iter().chain(&h.diameter).chain(&h.length));
            out.extend(h.at.iter().flatten().chain(h.axis.iter().flatten()));
            out.extend(h.edge.iter().chain([&h.tolerance]));
        }
        out.extend(self.walls.values().map(|w| &w.least));
        out
    }
}

impl HoleRule {
    fn read(r: &mut Reader, v: &Value, path: &str) -> Option<HoleRule> {
        let named = v.get("kind").and_then(Value::as_str);
        let Some(kind) = HoleKind::ALL.into_iter().find(|k| Some(k.name()) == named) else {
            let m = match named {
                Some(k) => format!("Không có loại lỗ “{}”.", cad3d_model::names::one_line(k)),
                None => "Yêu cầu về lỗ cần trường “kind”.".into(),
            };
            let fix = "Dùng through_hole, blind_hole hoặc slot.";
            r.no("type_wrong", &join(path, "kind"), m, fix);
            return None;
        };
        let mut known = vec![
            "title",
            "part",
            "feature",
            "kind",
            "required",
            "count",
            "diameter",
            "at",
            "axis",
            "tolerance",
            "edge",
        ];
        if kind == HoleKind::Slot {
            known.extend(["length", "through"]);
        }
        let o = r.object(v, path, &known)?;
        let title = r.title(o, path);
        let part = r.text(o, path, "part");
        let feature = match o.get("feature") {
            None => Some(None),
            Some(_) => r.text(o, path, "feature").map(Some),
        };
        let required = yes(r, o, path, "required");
        let through = match kind {
            HoleKind::Slot => yes(r, o, path, "through"),
            kind => Some(kind == HoleKind::Through),
        };
        let count = may(r, o, path, "count");
        let diameter = may(r, o, path, "diameter");
        let length = may(r, o, path, "length");
        let at = match o.get("at") {
            None => Some(Vec::new()),
            Some(v) => HoleRule::places(r, v, &join(path, "at")),
        };
        let axis = match o.get("axis") {
            None => Some(None),
            Some(v) => r.point(v, &join(path, "axis")).map(Some),
        };
        let tolerance = r.expr_or(o, path, "tolerance", TOLERANCE);
        let edge = may(r, o, path, "edge");
        Some(HoleRule {
            title,
            part: part?,
            feature: feature?,
            kind,
            through: through?,
            required: required?,
            count: count?,
            diameter: diameter?,
            length: length?,
            at: at?,
            axis: axis?,
            tolerance: tolerance?,
            edge: edge?,
        })
    }

    fn places(r: &mut Reader, v: &Value, path: &str) -> Option<Vec<[Expr; 3]>> {
        let Some(all) = v.as_array().filter(|a| (1..=MAX_AT).contains(&a.len())) else {
            let m = format!("“at” cần mảng từ 1 đến {MAX_AT} điểm, mỗi điểm nằm trên trục một lỗ.");
            r.no("type_wrong", path, m, "Ví dụ [[10, 0, 0], [-10, 0, 0]].");
            return None;
        };
        let all: Vec<Option<[Expr; 3]>> = all
            .iter()
            .enumerate()
            .map(|(k, v)| r.point(v, &join(path, &k.to_string())))
            .collect();
        all.into_iter().collect()
    }

    fn value(&self) -> Value {
        let may = |e: &Option<Expr>| e.as_ref().map(Expr::value);
        let blind_slot = self.kind == HoleKind::Slot && !self.through;
        Out::new()
            .title(&self.title)
            .put("part", json!(self.part))
            .may("feature", self.feature.as_ref().map(|f| json!(f)))
            .put("kind", json!(self.kind.name()))
            .may("through", blind_slot.then_some(json!(false)))
            .may("required", (!self.required).then_some(json!(false)))
            .may("count", may(&self.count))
            .may("diameter", may(&self.diameter))
            .may("length", may(&self.length))
            .may(
                "at",
                (!self.at.is_empty()).then(|| self.at.iter().map(point).collect()),
            )
            .may("axis", self.axis.as_ref().map(point))
            .may(
                "tolerance",
                (!self.tolerance.is(TOLERANCE)).then(|| self.tolerance.value()),
            )
            .may("edge", may(&self.edge))
            .done()
    }
}

impl WallRule {
    fn read(r: &mut Reader, v: &Value, path: &str) -> Option<WallRule> {
        let o = r.object(v, path, &["title", "part", "least", "required"])?;
        let title = r.title(o, path);
        let part = r.text(o, path, "part");
        let least = r.expr_field(o, path, "least");
        let required = yes(r, o, path, "required");
        Some(WallRule {
            title,
            part: part?,
            least: least?,
            required: required?,
        })
    }

    fn value(&self) -> Value {
        Out::new()
            .title(&self.title)
            .put("part", json!(self.part))
            .put("least", self.least.value())
            .may("required", (!self.required).then_some(json!(false)))
            .done()
    }
}

/// What is asked, in numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub holes: Vec<Hole>,
    pub walls: Vec<Wall>,
}

/// A [`HoleRule`] in numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub id: String,
    pub title: Option<String>,
    pub part: String,
    pub feature: Option<String>,
    pub kind: HoleKind,
    pub through: bool,
    pub required: bool,
    pub count: Option<usize>,
    pub diameter: Option<f64>,
    pub length: Option<f64>,
    pub at: Vec<Vec3>,
    /// As a unit vector.
    pub axis: Option<Vec3>,
    pub tolerance: f64,
    pub edge: Option<f64>,
}

/// A [`WallRule`] in numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub id: String,
    pub title: Option<String>,
    pub part: String,
    pub least: f64,
    pub required: bool,
}

impl Requirements {
    /// Works out every figure and finds every part and feature named. Whatever is wrong is a
    /// problem of the reader.
    pub(crate) fn resolved(
        &self,
        r: &mut resolve::Reader,
        parts: &BTreeMap<String, PartDef>,
    ) -> Asked {
        let mut out = Asked::default();
        for (id, h) in &self.holes {
            let path = format!("requirements.holes.{id}");
            if let Some(h) = h.resolved(r, id, &path, parts) {
                out.holes.push(h);
            }
        }
        for (id, w) in &self.walls {
            let path = format!("requirements.walls.{id}");
            if !parts.contains_key(&w.part) {
                let at = join(&path, "part");
                r.push(missing(&at, "chi tiết", &w.part, parts.keys()));
            }
            if let Some(least) = above(r, Some(&w.least), &join(&path, "least")).flatten() {
                out.walls.push(Wall {
                    id: id.clone(),
                    title: w.title.clone(),
                    part: w.part.clone(),
                    least,
                    required: w.required,
                });
            }
        }
        out
    }
}

/// A length above nothing, where there is one.
fn above(r: &mut resolve::Reader, e: Option<&Expr>, path: &str) -> Option<Option<f64>> {
    let Some(e) = e else {
        return Some(None);
    };
    let n = r.length(e, path)?;
    if n > 0.0 {
        return Some(Some(n));
    }
    let m = format!("Kích thước yêu cầu {} mm phải lớn hơn 0.", said(n));
    r.no("requirement_invalid", path, m, "Kiểm biểu thức của nó.");
    None
}

impl HoleRule {
    fn resolved(
        &self,
        r: &mut resolve::Reader,
        id: &str,
        path: &str,
        parts: &BTreeMap<String, PartDef>,
    ) -> Option<Hole> {
        match parts.get(&self.part) {
            None => {
                let at = join(path, "part");
                r.push(missing(&at, "chi tiết", &self.part, parts.keys()));
            }
            Some(p) => {
                if let Some(f) = self
                    .feature
                    .as_ref()
                    .filter(|f| !p.features.contains_key(*f))
                {
                    let at = join(path, "feature");
                    r.push(missing(&at, "feature", f, p.features.keys()));
                }
            }
        }
        if self.feature.is_none() && self.at.is_empty() && self.count.is_none() {
            let m = "Yêu cầu này chưa nói lỗ nào: thiếu cả feature, at và count.";
            let fix = "Ghi feature của dao cắt, hoặc at là các điểm trên trục lỗ, hoặc count là số lỗ của cả chi tiết.";
            r.no("requirement_invalid", path, m, fix);
        }
        let count = match &self.count {
            None => Some(None),
            Some(e) => {
                let at = join(path, "count");
                r.figure(e, Kind::Count, &at).and_then(|n| {
                    if n >= 1.0 {
                        return Some(Some(n as usize));
                    }
                    let m = "Số lỗ yêu cầu phải từ 1.";
                    let fix = "Không cần lỗ nào thì bỏ yêu cầu này: đòi 0 lỗ là không đòi gì.";
                    r.no("requirement_invalid", &at, m, fix);
                    None
                })
            }
        };
        let diameter = above(r, self.diameter.as_ref(), &join(path, "diameter"));
        let length = above(r, self.length.as_ref(), &join(path, "length"));
        let edge = above(r, self.edge.as_ref(), &join(path, "edge"));
        if let (Some(Some(d)), Some(Some(l))) = (diameter, length)
            && l <= d
        {
            let m = format!(
                "Rãnh dài {} mm phải dài hơn bề rộng {} mm.",
                said(l),
                said(d)
            );
            let fix = "length là chiều dài phủ bì của rãnh, từ đầu tròn này tới đầu tròn kia.";
            r.no("requirement_invalid", &join(path, "length"), m, fix);
        }
        let at: Vec<Option<Vec3>> = self
            .at
            .iter()
            .enumerate()
            .map(|(k, p)| r.place(p, &format!("{path}.at.{k}")))
            .collect();
        let at: Option<Vec<Vec3>> = at.into_iter().collect();
        let axis = match &self.axis {
            None => Some(None),
            Some(a) => r.way(a, "axis_invalid", &join(path, "axis")).map(Some),
        };
        let tolerance = r.length(&self.tolerance, &join(path, "tolerance"));
        let [low, high] = TOLERANCES;
        if tolerance.is_some_and(|t| !(low..=high).contains(&t)) {
            let m = format!(
                "Sai lệch cho phép phải từ {} đến {} mm.",
                said(low),
                said(high)
            );
            let fix = "Đây là mức so hai con số danh nghĩa, không phải dung sai gia công. Bỏ trường này để dùng 0,000001 mm.";
            r.no("requirement_invalid", &join(path, "tolerance"), m, fix);
        }
        Some(Hole {
            id: id.into(),
            title: self.title.clone(),
            part: self.part.clone(),
            feature: self.feature.clone(),
            kind: self.kind,
            through: self.through,
            required: self.required,
            count: count?,
            diameter: diameter?,
            length: length?,
            at: at?,
            axis: axis?,
            tolerance: tolerance?,
            edge: edge?,
        })
    }
}
