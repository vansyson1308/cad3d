//! What a model comes to: each part measured, each part in its place, and every two that come near
//! each other tried for shared room. Measured on the kernel's own solids. It says nothing of
//! strength, fit or whether anything can be made.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use serde_json::{Value, json};
use springrep::{
    Error,
    ctx::{self, Ctx},
    distance::Selection,
    geom::Surface,
    math::{Aabb, Transform, Vec3},
    overlap::{Body, Meeting},
    topo::{Brep, FaceId},
};

use crate::build::{self, Canceled, FeatureReport, moved};
use crate::expr::{number, said};
use crate::judged::{self, Judged, Subject};
use crate::model::Model;
use crate::moving::{self, Study};
use crate::problem::Problem;
use crate::resolve::{Placed, REACH, Resolved, resolve};

/// Two parts whose boxes are farther apart than this are not tried against each other.
pub const NEAR: f64 = 1.0;
/// Added to it, so that boxes just that far apart are near on every machine.
const LAST_DIGITS: f64 = 1e-6;
/// The most round walls told of one part.
const MAX_ROUNDS: usize = 256;

const STILL: &str = "Chuyển động: đây là cụm tĩnh ở đúng một vị trí";
/// What the review of a mechanism leaves open: it looks at the solids in one place only.
const UNSWEPT: &str = "Va chạm ở các góc khác vị trí đặt: chỉ có khi quét hành trình";

pub const NOT_CHECKED: [&str; 6] = [
    "Độ bền, tải trọng và vật liệu",
    "Dung sai, kiểu lắp và khe hở cần có khi gia công",
    "Khả năng gia công, in hoặc lắp ráp thật",
    STILL,
    "Mối ghép, ren, keo hay lực giữ các chi tiết",
    "Khối lượng, trừ chi tiết có khối lượng riêng do người dùng khai",
];

/// A round wall: every cylindrical face about one axis, of one radius, on one side of the material.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    /// `hole` where the material is outside it, `boss` where it is inside.
    pub side: &'static str,
    pub diameter_mm: f64,
    /// The point of its axis nearest the origin.
    pub through: [f64; 3],
    pub direction: [f64; 3],
    /// From where to where it runs along `direction`, from `through`.
    pub span: [f64; 2],
    /// How many faces of the solid it is in. A bore cut by another is one round wall of several.
    pub faces: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measures {
    pub volume_mm3: f64,
    pub area_mm2: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub faces: usize,
    pub cylinder_faces: usize,
    /// Independent ways through it, from its topology: not the number of round faces.
    pub through_holes: u64,
    pub closed_voids: u64,
    pub rounds: Vec<Round>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mass_grams: Option<f64>,
}

/// A part as declared once.
#[derive(Clone, Debug)]
pub struct PartReport {
    pub id: String,
    pub title: String,
    /// About its own origin, where it was made.
    pub body: Option<Arc<Brep>>,
    pub measures: Option<Measures>,
    pub features: Vec<FeatureReport>,
    pub quantity: usize,
    pub milliseconds: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Contact {
    Apart,
    Touching,
    /// They take up the same room.
    Overlapping,
}

/// How two placed parts meet.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub a: String,
    pub b: String,
    pub contact: Contact,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_mm3: Option<f64>,
    /// The corners of the room both take, or where they are nearest, on each.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<[[f64; 3]; 2]>,
}

#[derive(Clone, Debug)]
pub struct Assembly {
    /// The box round each placed part, in the order of [`Resolved::placed`].
    pub boxes: Vec<Option<Aabb>>,
    /// Those near each other.
    pub pairs: Vec<Pair>,
    pub pairs_in_all: usize,
    pub milliseconds: u64,
}

#[derive(Clone, Debug)]
pub struct Examined {
    /// What it was all found of.
    pub model: Arc<Model>,
    pub content_hash: String,
    /// See [`Model::moving_hash`].
    pub moving_hash: String,
    pub problems: Vec<Problem>,
    /// None where the model could not be worked out.
    pub resolved: Option<Resolved>,
    pub parts: Vec<PartReport>,
    pub assembly: Option<Assembly>,
    /// How it moves, where the model says so.
    pub study: Option<Study>,
    /// What came of every requirement, where the model has any.
    pub judged: Option<Judged>,
    /// Notes on round cuts that are no holes of their own while nothing says whether that is
    /// meant. They stand in nobody's way, and are told by [`Examined::report`] alone.
    pub undetermined: Vec<Problem>,
    pub milliseconds: u64,
}

/// Every cylindrical wall of `b`, each once however many faces it is in.
fn rounds(b: &Brep) -> (usize, Vec<Round>) {
    let mut out: Vec<Round> = Vec::new();
    let mut faces = 0;
    for f in b.face_ids() {
        let face = b.face(f);
        let Surface::Cylinder(c) = &face.surface else {
            continue;
        };
        faces += 1;
        let z = c.frame.z;
        // One line has one direction: the first figure of it that is not nothing is above it.
        let ahead = z
            .to_array()
            .into_iter()
            .find(|v| v.abs() > 1e-9)
            .unwrap_or(1.0)
            > 0.0;
        let z = if ahead { z } else { -z };
        let o = c.frame.origin;
        let through = o - z * o.dot(z);
        let along = heights(b, f, z);
        let side = if face.reversed { "hole" } else { "boss" };
        let same = |r: &&mut Round| {
            let at = |[x, y, z]: [f64; 3]| Vec3::new(x, y, z);
            let (p, d) = (at(r.through), at(r.direction));
            r.side == side
                && (r.diameter_mm - 2.0 * c.radius).abs() <= 1e-6
                && d.cross(z).norm() <= 1e-9
                && (p - through).norm() <= 1e-6
        };
        match out.iter_mut().find(same) {
            Some(r) => {
                r.faces += 1;
                r.span = [r.span[0].min(along[0]), r.span[1].max(along[1])];
            }
            None => out.push(Round {
                side,
                diameter_mm: 2.0 * c.radius,
                through: plain(through),
                direction: plain(z),
                span: along,
                faces: 1,
            }),
        }
    }
    out.truncate(MAX_ROUNDS);
    (faces, out)
}

/// A point without a minus before nothing.
pub fn plain(p: Vec3) -> [f64; 3] {
    p.to_array().map(|v| v + 0.0)
}

/// The least and most of face `f` along `z`, by the ends and middles of its edges.
fn heights(b: &Brep, f: FaceId, z: Vec3) -> [f64; 2] {
    let mut out = [f64::INFINITY, f64::NEG_INFINITY];
    let edges = b.face(f).loops.iter().flat_map(|l| &b.lp(*l).coedges);
    for e in edges.map(|c| b.edge(b.coedge(*c).edge)) {
        let middle = e
            .curve
            .as_ref()
            .map(|c| c.eval((e.range.0 + e.range.1) / 2.0));
        let ends = [e.start, e.end].map(|v| b.vertex(v).point);
        for p in ends.into_iter().chain(middle) {
            let h = p.dot(z);
            out = [out[0].min(h), out[1].max(h)];
        }
    }
    out
}

fn stopped<T>(r: springrep::Result<T>) -> Result<Result<T, Error>, Canceled> {
    match r {
        Err(Error::Canceled) => Err(Canceled),
        r => Ok(r),
    }
}

pub fn measured(ctx: &Ctx, b: &Brep, density: Option<f64>) -> springrep::Result<Measures> {
    let (volume, room) = (ctx::measure::volume(ctx, b)?, ctx::measure::bbox(ctx, b)?);
    let [_, through_holes, closed_voids] = ctx::measure::betti(ctx, b)?;
    let (cylinder_faces, rounds) = rounds(b);
    Ok(Measures {
        volume_mm3: volume,
        area_mm2: ctx::measure::area(ctx, b)?,
        bbox_min: plain(room.min),
        bbox_max: plain(room.max),
        faces: b.face_count(),
        cylinder_faces,
        through_holes,
        closed_voids,
        rounds,
        mass_grams: density.map(|d| d * volume / 1000.0),
    })
}

/// How two placed parts meet, with where they are nearest.
pub fn between(ctx: &Ctx, a: (&str, &Brep), b: (&str, &Brep)) -> springrep::Result<Pair> {
    let mut pair = Pair {
        a: a.0.into(),
        b: b.0.into(),
        contact: Contact::Touching,
        gap_mm: Some(0.0),
        shared_mm3: None,
        span: None,
    };
    match ctx::overlap::between(ctx, a.1, b.1)? {
        Meeting::Shared(v) => {
            pair.contact = Contact::Overlapping;
            pair.gap_mm = None;
            pair.shared_mm3 = Some(v);
            let both = ctx::boolean::intersection(ctx, a.1, b.1)?;
            let room = ctx::measure::bbox(ctx, &both)?;
            pair.span = Some([plain(room.min), plain(room.max)]);
        }
        Meeting::Touching => {}
        Meeting::Apart(gap) => {
            pair.contact = Contact::Apart;
            pair.gap_mm = Some(gap);
            let (sa, sb) = (Selection::body(a.1), Selection::body(b.1));
            let near = ctx::distance::closest(ctx, a.1, &sa, b.1, &sb)?;
            pair.span = Some([plain(near.on_a), plain(near.on_b)]);
        }
    }
    Ok(pair)
}

/// The box round `b` where `to` puts it.
fn room(ctx: &Ctx, b: &Brep, to: &Transform) -> springrep::Result<Aabb> {
    if *to == Transform::IDENTITY {
        ctx::measure::bbox(ctx, b)
    } else {
        ctx::measure::bbox(ctx, &moved(b, to))
    }
}

fn gap_of(a: &Aabb, b: &Aabb) -> f64 {
    let (lo, hi) = (a.min.to_array(), a.max.to_array());
    let (low, high) = (b.min.to_array(), b.max.to_array());
    let far = |k: usize| (low[k] - hi[k]).max(lo[k] - high[k]).max(0.0);
    far(0).hypot(far(1)).hypot(far(2))
}

fn interference(a: &Placed, b: &Placed, pair: &Pair) -> Problem {
    let shared = pair.shared_mm3.unwrap_or_default();
    Problem::new(
        "interference",
        format!("occurrences.{}", b.occurrence),
        format!("“{}” và “{}” chiếm chung {} mm³.", a.id, b.id, said(shared)),
        "Sửa vị trí hoặc kích thước một trong hai. Tiếp xúc mặt không bị tính là giao thoa.",
    )
    .with(json!({
        "a": a.id,
        "b": b.id,
        "sharedMm3": shared,
        "room": pair.span,
    }))
}

/// The solids of the parts, each meshed once however often and wherever it stands.
type Ready<'a> = BTreeMap<&'a str, Result<Body, Error>>;

/// Tries every two parts that are near each other where they stand.
fn assembled<'a>(
    ctx: &Ctx,
    placed: &'a [Placed],
    made: &BTreeMap<&str, Arc<Brep>>,
    ready: &mut Ready<'a>,
    problems: &mut Vec<Problem>,
) -> Result<Assembly, Canceled> {
    let began = Instant::now();
    let mut boxes = Vec::new();
    for p in placed {
        let at = match made.get(p.part.as_str()) {
            Some(b) => stopped(room(ctx, b, &p.to))?.ok(),
            None => None,
        };
        if at.is_some_and(|r| {
            let far = |v: Vec3| v.to_array().iter().any(|c| c.abs() > REACH);
            far(r.min) || far(r.max)
        }) {
            let path = format!("occurrences.{}", p.occurrence);
            let m = format!("“{}” nằm ra ngoài {REACH} mm tính từ gốc cụm.", p.id);
            let fix = "Đặt cụm gần gốc tọa độ: kernel chỉ bảo đảm dung sai trong giới hạn này.";
            problems.push(Problem::new("out_of_range", path, m, fix));
        }
        boxes.push(at);
    }
    let mut pairs = Vec::new();
    for (j, b) in placed.iter().enumerate() {
        for (i, a) in placed[..j].iter().enumerate() {
            let near = |x: &Aabb, y: &Aabb| gap_of(x, y) <= NEAR + LAST_DIGITS;
            if !boxes[i]
                .as_ref()
                .zip(boxes[j].as_ref())
                .is_some_and(|(x, y)| near(x, y))
            {
                continue;
            }
            for id in [&a.part, &b.part] {
                if !ready.contains_key(id.as_str()) {
                    let body = stopped(Body::new((*made[id.as_str()]).clone()))?;
                    ready.insert(id, body);
                }
            }
            let rel = b.to.then(&a.to.inverse());
            let met = match (&ready[a.part.as_str()], &ready[b.part.as_str()]) {
                (Ok(x), Ok(y)) => stopped(ctx::overlap::meeting(ctx, x, y, &rel))?,
                (Err(e), _) | (_, Err(e)) => Err(e.clone()),
            };
            let mut pair = Pair {
                a: a.id.clone(),
                b: b.id.clone(),
                contact: Contact::Touching,
                gap_mm: Some(0.0),
                shared_mm3: None,
                span: None,
            };
            match met {
                Ok(Meeting::Touching) => {}
                Ok(Meeting::Apart(gap)) => {
                    (pair.contact, pair.gap_mm) = (Contact::Apart, Some(gap));
                }
                Ok(Meeting::Shared(v)) => {
                    (pair.contact, pair.gap_mm) = (Contact::Overlapping, None);
                    pair.shared_mm3 = Some(v);
                    let there = |p: &Placed| moved(&made[p.part.as_str()], &p.to);
                    let both = ctx::boolean::intersection(ctx, &there(a), &there(b));
                    if let Ok(both) = stopped(both)?
                        && let Ok(r) = stopped(ctx::measure::bbox(ctx, &both))?
                    {
                        pair.span = Some([plain(r.min), plain(r.max)]);
                    }
                    problems.push(interference(a, b, &pair));
                }
                Err(e) => {
                    let path = format!("occurrences.{}", b.occurrence);
                    let m = format!("Không thử được “{}” với “{}”: {e}.", a.id, b.id);
                    let fix = "Chưa kết luận được hai chi tiết có giao nhau hay không. Đổi nhẹ vị trí rồi thử lại.";
                    problems.push(Problem::new("feature_failed", path, m, fix));
                    continue;
                }
            }
            pairs.push(pair);
        }
    }
    Ok(Assembly {
        boxes,
        pairs,
        pairs_in_all: placed.len() * placed.len().saturating_sub(1) / 2,
        milliseconds: began.elapsed().as_millis() as u64,
    })
}

/// Works out, makes and measures all of `m`.
pub fn examine(ctx: &Ctx, m: &Model) -> Result<Examined, Canceled> {
    let began = Instant::now();
    let mut out = Examined {
        model: Arc::new(m.clone()),
        content_hash: m.content_hash(),
        moving_hash: m.moving_hash(),
        problems: Vec::new(),
        resolved: None,
        parts: Vec::new(),
        assembly: None,
        study: None,
        judged: None,
        undetermined: Vec::new(),
        milliseconds: 0,
    };
    let mut r = match resolve(m) {
        Ok(r) => r,
        Err(problems) => {
            out.problems = problems;
            out.milliseconds = began.elapsed().as_millis() as u64;
            return Ok(out);
        }
    };
    out.judged = r.asked.as_ref().map(|_| Judged::default());
    let mut asked = Vec::new();
    for (id, p) in &r.parts {
        let built = build::part(ctx, id, p)?;
        out.problems.extend(built.problems);
        let subject = Subject {
            id,
            part: p,
            body: built.body.as_deref(),
            made: &built.made,
        };
        let held = judged::part(ctx, &subject, r.asked.as_ref())?;
        if let Some(all) = &mut out.judged {
            all.add(held.judged);
        }
        asked.extend(held.problems);
        out.undetermined.extend(held.undetermined);
        let measures = match &built.body {
            Some(b) => match stopped(measured(ctx, b, m.parts[id].density))? {
                Ok(found) => Some(found),
                Err(e) => {
                    let m = format!("Không đo được chi tiết: {e}.");
                    let path = format!("parts.{id}.features.{}", p.body);
                    out.problems.push(Problem::new(
                        "feature_failed",
                        path,
                        m,
                        "Thử dựng cách khác.",
                    ));
                    None
                }
            },
            None => None,
        };
        out.parts.push(PartReport {
            id: id.clone(),
            title: m.part_title(id),
            body: built.body.filter(|_| measures.is_some()),
            measures,
            features: built.features,
            quantity: r.placed.iter().filter(|o| o.part == *id).count(),
            milliseconds: built.milliseconds,
        });
    }
    let made: BTreeMap<&str, Arc<Brep>> = out
        .parts
        .iter()
        .filter_map(|p| Some((p.id.as_str(), p.body.clone()?)))
        .collect();
    if let Some(plan) = r.plan.clone() {
        let own = |p: &Placed| made.get(p.part.as_str()).cloned();
        let solids: Vec<Option<Arc<Brep>>> = r.placed.iter().map(own).collect();
        let study = Study::of(ctx, plan, &solids, &out.content_hash)?;
        // Followers stand where what presses them has them, in every picture and every file.
        for (p, to) in r.placed.iter_mut().zip(study.settled.iter().flatten()) {
            p.to = *to;
        }
        out.study = Some(study);
    }
    let mut problems = Vec::new();
    out.assembly = Some(assembled(
        ctx,
        &r.placed,
        &made,
        &mut Ready::new(),
        &mut problems,
    )?);
    out.problems.extend(problems);
    out.problems
        .extend(out.study.iter().flat_map(|s| s.problems.iter().cloned()));
    out.problems.extend(asked);
    out.problems.extend(r.cautions.iter().cloned());
    out.problems.sort_by_key(|p| !p.is_error());
    out.resolved = Some(r);
    out.milliseconds = began.elapsed().as_millis() as u64;
    Ok(out)
}

/// How the parts meet in one pose, and what is wrong there.
pub struct Met {
    pub assembly: Assembly,
    pub problems: Vec<Problem>,
}

/// How the parts of `e` meet in each of `poses`, the place of each placed part in turn. None at all
/// where a part was not made: then nothing can be said of the pairs.
pub fn at_poses(ctx: &Ctx, e: &Examined, poses: &[&[Transform]]) -> Result<Vec<Met>, Canceled> {
    let made: BTreeMap<&str, Arc<Brep>> = e
        .parts
        .iter()
        .filter_map(|p| Some((p.id.as_str(), p.body.clone()?)))
        .collect();
    if e.placed()
        .iter()
        .any(|p| !made.contains_key(p.part.as_str()))
    {
        return Ok(Vec::new());
    }
    let there: Vec<Vec<Placed>> = poses
        .iter()
        .map(|bodies| {
            let one = |(p, to): (&Placed, &Transform)| Placed {
                to: *to,
                ..p.clone()
            };
            e.placed().iter().zip(*bodies).map(one).collect()
        })
        .collect();
    let mut ready = Ready::new();
    let mut out = Vec::new();
    for placed in &there {
        let mut problems = Vec::new();
        let assembly = assembled(ctx, placed, &made, &mut ready, &mut problems)?;
        out.push(Met { assembly, problems });
    }
    Ok(out)
}

impl Examined {
    pub fn errors(&self) -> impl Iterator<Item = &Problem> {
        self.problems.iter().filter(|p| p.is_error())
    }

    pub fn cautions(&self) -> impl Iterator<Item = &Problem> {
        self.problems.iter().filter(|p| !p.is_error())
    }

    /// Whether it may be saved and exported: every part made, no two in one place, and everything
    /// required of them shown to be so.
    pub fn passes(&self) -> bool {
        self.resolved.is_some() && self.errors().next().is_none()
    }

    /// `invalid` where it could not be worked out, `failed` where a part could not be made,
    /// `interference` where parts share room, `unmet` where all is made and something required of
    /// it is not so or was not shown, `ready` where nothing stands in the way.
    pub fn status(&self) -> &'static str {
        let asked = |p: &&Problem| {
            let of = [
                "requirement",
                "motion",
                "joint",
                "driver",
                "probe",
                "contact",
            ];
            of.contains(&p.object.kind)
        };
        if self.resolved.is_none() {
            "invalid"
        } else if self
            .errors()
            .any(|p| p.code != "interference" && !asked(&p))
        {
            "failed"
        } else if self.errors().any(|p| p.code == "interference") {
            "interference"
        } else if self.errors().next().is_some() {
            "unmet"
        } else {
            "ready"
        }
    }

    pub fn placed(&self) -> &[Placed] {
        self.resolved.as_ref().map_or(&[], |r| &r.placed)
    }

    pub fn part(&self, id: &str) -> Option<&PartReport> {
        self.parts.iter().find(|p| p.id == id)
    }

    /// The solid of the placed part `p` where it stands.
    pub fn there(&self, p: &Placed) -> Option<Brep> {
        let body = self.part(&p.part)?.body.as_ref()?;
        Some(moved(body, &p.to))
    }

    /// The same parts, each where `to` says instead: a pose to write down. What was found of the parts
    /// where they are placed is not of it, and is left out.
    pub(crate) fn standing(&self, to: &[Transform]) -> Examined {
        let mut e = self.clone();
        if let Some(r) = &mut e.resolved {
            for (p, to) in r.placed.iter_mut().zip(to) {
                p.to = *to;
            }
        }
        e.assembly = None;
        e
    }

    /// The same parts in another pose, with what is found of them there and not where they are placed.
    pub fn posed(&self, ctx: &Ctx, to: &[Transform]) -> Result<Examined, Canceled> {
        let mut e = self.standing(to);
        e.problems.retain(|p| p.code != "interference");
        if let Some(met) = at_poses(ctx, self, &[to])?.pop() {
            e.assembly = Some(met.assembly);
            e.problems.extend(met.problems);
            e.problems.sort_by_key(|p| !p.is_error());
        }
        Ok(e)
    }

    /// The box round all that was made.
    pub fn room(&self) -> Option<Aabb> {
        let mut all = Aabb::EMPTY;
        let boxes = &self.assembly.as_ref()?.boxes;
        for b in boxes.iter().flatten() {
            all.add(b.min);
            all.add(b.max);
        }
        boxes.iter().any(Option::is_some).then_some(all)
    }

    /// One line for each part: how often it is there, and where.
    pub fn bom(&self) -> Value {
        let line = |(k, p): (usize, &PartReport)| {
            let ids: Vec<&str> = self
                .placed()
                .iter()
                .filter(|o| o.part == p.id)
                .map(|o| o.id.as_str())
                .collect();
            let mut v = json!({
                "item": k + 1,
                "part": p.id,
                "title": p.title,
                "quantity": p.quantity,
                "occurrences": ids,
                "volumeMm3": p.measures.as_ref().map(|m| m.volume_mm3),
            });
            if let Some(g) = p.measures.as_ref().and_then(|m| m.mass_grams) {
                v["massGrams"] = json!(g);
            }
            v
        };
        self.parts.iter().enumerate().map(line).collect()
    }

    /// The parameters as worked out, each in its unit.
    pub fn values(&self) -> Value {
        let one = |(id, (n, kind)): (&String, &(f64, crate::expr::Kind))| {
            let told = json!({ "value": number(*n), "kind": kind.name(), "unit": kind.symbol() });
            (id.clone(), told)
        };
        let all = self.resolved.iter().flat_map(|r| &r.values);
        Value::Object(all.map(one).collect())
    }

    /// Everything found, for a program, and how long each step took.
    pub fn report(&self) -> Value {
        let mut out = self.facts();
        out["milliseconds"] = json!(self.milliseconds);
        if let (Some(a), Some(v)) = (&self.assembly, out.get_mut("assembly")) {
            v["milliseconds"] = json!(a.milliseconds);
        }
        for (k, p) in self.parts.iter().enumerate() {
            out["parts"][k]["milliseconds"] = json!(p.milliseconds);
        }
        out["undetermined"] = json!(self.undetermined);
        out
    }

    /// What nobody looked at, which is not the same for a mechanism as for parts that stand still.
    pub fn not_checked(&self) -> Vec<&'static str> {
        let Some(_) = &self.study else {
            return NOT_CHECKED.to_vec();
        };
        let still = NOT_CHECKED.iter().filter(|n| **n != STILL).copied();
        let mut all: Vec<&str> = still.collect();
        all.push(UNSWEPT);
        all.extend(moving::NOT_CHECKED);
        all
    }

    /// Everything found: the same for the same model, whenever it is made.
    pub fn facts(&self) -> Value {
        let parts: Vec<Value> = self
            .parts
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "title": p.title,
                    "status": if p.body.is_some() { "built" } else { "failed" },
                    "quantity": p.quantity,
                    "measures": p.measures,
                    "features": p.features,
                })
            })
            .collect();
        let boxes = self
            .assembly
            .as_ref()
            .map(|a| a.boxes.as_slice())
            .unwrap_or_default();
        let placed: Vec<Value> = self
            .placed()
            .iter()
            .zip(boxes)
            .map(|(p, b)| {
                json!({
                    "id": p.id,
                    "occurrence": p.occurrence,
                    "copy": p.number,
                    "part": p.part,
                    "origin": plain(p.to.t),
                    "rotation": rows(&p.to),
                    "bboxMin": b.map(|b| plain(b.min)),
                    "bboxMax": b.map(|b| plain(b.max)),
                })
            })
            .collect();
        let mut out = json!({
            "contentHash": self.content_hash,
            "status": self.status(),
            "blocking": self.errors().count(),
            "problems": self.problems,
            "values": self.values(),
            "parts": parts,
            "occurrences": placed,
            "bom": self.bom(),
            "notChecked": self.not_checked(),
        });
        if let Some(s) = &self.study {
            out["motion"] = s.facts();
        }
        if let Some(t) = &self.model.target {
            out["target"] = json!({
                "sha256": t.sha256(),
                "frame": t.frame,
                "tool": t.tool,
                "segments": t.segments.len(),
            });
        }
        if let Some(a) = &self.assembly {
            let volume: f64 = self
                .parts
                .iter()
                .filter_map(|p| Some(p.measures.as_ref()?.volume_mm3 * p.quantity as f64))
                .sum();
            let room = self.room();
            out["assembly"] = json!({
                "definitions": self.parts.len(),
                "solids": boxes.iter().flatten().count(),
                "volumeMm3": volume,
                "bboxMin": room.map(|r| plain(r.min)),
                "bboxMax": room.map(|r| plain(r.max)),
                "size": room.map(|r| plain(r.max - r.min)),
            });
            out["pairs"] = json!({
                "inAll": a.pairs_in_all,
                "near": a.pairs,
                "nearMeansMm": NEAR,
                "interfering": a.pairs.iter().filter(|p| p.contact == Contact::Overlapping).count(),
            });
        }
        if let Some(j) = &self.judged {
            out["requirements"] = j.value();
        }
        out
    }
}

/// The rows of a turn, without a minus before nothing.
pub fn rows(t: &Transform) -> [[f64; 3]; 3] {
    t.r.map(|r| r.map(|v| v + 0.0))
}

/// Which way things run and what is in which unit.
pub fn axes() -> Value {
    json!({
        "x": "right, seen from above",
        "y": "away from the viewer, seen from above",
        "z": "up",
        "handed": "right",
        "turn": "above zero is counter-clockwise seen from the tip of the axis, looking back along it",
        "place": "a point p of a part's own file is at rotation·p + origin in the assembly, rotation given by rows",
        "lengthUnit": "mm",
        "angleUnit": "deg",
    })
}
