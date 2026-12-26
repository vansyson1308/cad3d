//! Whether a finished part is what its model says it is for: every requirement comes to met, failed
//! or unproven, with what it was shown by and how far that goes. What cannot be shown is never told
//! as met. Beside that, notes on round cutters that leave no hole of their own where nobody said
//! what was meant.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use serde_json::{Value, json};
use springrep::{ctx::Ctx, math::Vec3, rays::Rays, topo::Brep};

use crate::build::{Body, Canceled};
use crate::expr::said;
use crate::openings::{Axis, Found, Least, No, Opening, Round, SAME, Solid, Thinness, Wall};
use crate::openings::{is_whole, rounds, said_at, span};
use crate::problem::Problem;
use crate::requirements::{Asked, Hole, HoleKind, SCHEMA, TOLERANCE};
use crate::resolve::{Part, Step};
use crate::review::plain;

/// The most round cutters of one part looked at for the notes on what nobody said.
pub const MAX_LOOKED: usize = 256;
/// The most holes, copies or places told one by one.
const MAX_TOLD: usize = 128;
/// The most of them a sentence names.
const MAX_NAMED: usize = 8;

/// One finished part, and what it was made by.
pub(crate) struct Subject<'a> {
    pub id: &'a str,
    pub part: &'a Part,
    pub body: Option<&'a Brep>,
    pub made: &'a BTreeMap<String, Vec<Body>>,
}

/// What came out of every requirement.
#[derive(Clone, Debug, Default)]
pub struct Judged {
    pub holes: BTreeMap<String, Value>,
    pub walls: BTreeMap<String, Value>,
}

/// What was found of one part.
#[derive(Default)]
pub(crate) struct Out {
    pub judged: Judged,
    pub problems: Vec<Problem>,
    /// Round cutters that leave no hole of their own, with nothing that says what is meant.
    pub undetermined: Vec<Problem>,
}

impl Judged {
    pub(crate) fn add(&mut self, mut o: Judged) {
        self.holes.append(&mut o.holes);
        self.walls.append(&mut o.walls);
    }

    /// What was asked and what was shown, as one line of the checks of a package.
    pub fn check(&self) -> Value {
        let one = |of: &str, id: &String, v: &Value| {
            json!({
                "of": of,
                "id": id,
                "part": v["part"],
                "required": v["required"],
                "state": v["state"],
                "expected": v["expected"],
            })
        };
        let holes = self.holes.iter().map(|(id, v)| one("holes", id, v));
        let walls = self.walls.iter().map(|(id, v)| one("walls", id, v));
        let items: Vec<Value> = holes.chain(walls).collect();
        let count = |required: bool, met: bool| {
            let is = |v: &&Value| {
                v["required"] == json!(required) && (!met || v["state"] == json!("met"))
            };
            items.iter().filter(is).count()
        };
        json!({
            "kind": "requirements",
            "title": "Yêu cầu mục đích đã khai",
            "holds": count(true, true) == count(true, false),
            "required": count(true, false),
            "requiredMet": count(true, true),
            "optional": count(false, false),
            "optionalMet": count(false, true),
            "items": items,
            "covers": "Lỗ, rãnh và bề dày thành mà mô hình khai là bắt buộc đều được chứng minh đúng trên khối đã dựng. Mục không bắt buộc chỉ được nêu trạng thái. Giới hạn của từng phép kiểm nằm trong review.json.",
        })
    }

    pub fn value(&self) -> Value {
        json!({ "schema": SCHEMA, "holes": self.holes, "walls": self.walls })
    }
}

/// Which hole is meant: the one a tool cuts, or the one at a point.
#[derive(Clone, Debug, Default, PartialEq)]
struct Who {
    feature: Option<String>,
    copy: Option<u32>,
    at: Option<Vec3>,
    /// A point of the axis of one that was found and that nobody named.
    on: Option<Vec3>,
}

impl Who {
    fn tool(f: &str, copy: Option<u32>) -> Who {
        Who {
            feature: Some(f.into()),
            copy,
            ..Who::default()
        }
    }

    fn put(&self, v: &mut Value) {
        if let Some(f) = &self.feature {
            v["feature"] = json!(f);
        }
        if let Some(n) = self.copy {
            v["copy"] = json!(n);
        }
        if let Some(p) = self.at {
            v["at"] = json!(plain(p));
        }
    }

    fn with(&self, mut v: Value) -> Value {
        self.put(&mut v);
        v
    }
}

/// Several of them as a sentence names them: tools with their copies, then points.
fn named<'a>(all: impl IntoIterator<Item = &'a Who>) -> String {
    let mut tools: Vec<(&str, Vec<u32>)> = Vec::new();
    let mut points = Vec::new();
    for w in all {
        match (&w.feature, w.at) {
            (Some(f), _) => {
                let k = tools.iter().position(|t| t.0 == f).unwrap_or_else(|| {
                    tools.push((f, Vec::new()));
                    tools.len() - 1
                });
                if let Some(n) = w.copy.filter(|n| !tools[k].1.contains(n)) {
                    tools[k].1.push(n);
                }
            }
            (None, Some(p)) => points.push(format!("chỗ ({})", said_at(p))),
            (None, None) => points.extend(w.on.map(|p| format!("lỗ ở ({})", said_at(p)))),
        }
    }
    let cut = |all: Vec<String>, by: &str| {
        let more = all.len().saturating_sub(MAX_NAMED);
        let first: Vec<String> = all.into_iter().take(MAX_NAMED).collect();
        let first = first.join(by);
        if more == 0 {
            first
        } else {
            format!("{first} và {more} nơi khác")
        }
    };
    let mut out: Vec<String> = Vec::new();
    for (f, copies) in tools {
        let copies: Vec<String> = copies.iter().map(u32::to_string).collect();
        out.push(if copies.is_empty() {
            format!("“{f}”")
        } else {
            format!("“{f}” (bản {})", cut(copies, ", "))
        });
    }
    out.extend(points);
    if out.is_empty() {
        return "chi tiết này".into();
    }
    cut(out, ", ")
}

/// One thing that is not as asked, of one hole or of all.
struct Fault {
    code: &'static str,
    /// The field of the requirement it goes against, where it is one.
    field: Option<&'static str>,
    who: Vec<Who>,
    note: String,
    told: Value,
}

/// A round wall of a tool, or of the part where no tool was named.
#[derive(Clone, Debug)]
struct Shaft {
    axis: Axis,
    radius: f64,
    /// Where it runs, or None where it is looked for along the whole axis.
    span: Option<[f64; 2]>,
    whole: bool,
}

/// The round walls of one copy of a feature, with its number where that is a pattern.
type Copied = (Option<u32>, Vec<Shaft>);

/// One hole to look for.
#[derive(Clone, Debug)]
struct Target {
    who: Who,
    shafts: Vec<Shaft>,
}

/// What the requirement comes to while it is found out.
struct Verdict<'a> {
    h: &'a Hole,
    faults: Vec<Fault>,
    unclear: Vec<String>,
    expected: Option<usize>,
    found: Vec<Hold>,
    /// Openings that were met with and are not as asked.
    wrong: Vec<Hold>,
    /// The tools the holes come from, their unions opened.
    tools: BTreeSet<String>,
    /// Round walls of the size asked for that turned out to be no such holes, where all of the
    /// part was looked through.
    others: Vec<Value>,
    limits: Vec<String>,
}

/// A hole that was found and is one of those asked for.
struct Hold {
    opening: usize,
    who: Vec<Who>,
    nearest: Option<Least>,
}

fn guarded<T>(f: impl FnOnce() -> Result<T, No>) -> Result<Result<T, String>, Canceled> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(v)) => Ok(Ok(v)),
        Ok(Err(No::Canceled)) => Err(Canceled),
        Ok(Err(No::Unclear(why))) => Ok(Err(why)),
        Err(_) => Ok(Err("Kernel dừng đột ngột khi kiểm hình này.".into())),
    }
}

fn point(p: Vec3) -> Value {
    json!(plain(p))
}

fn nearest(l: &Least) -> Value {
    json!({ "gapMm": l.mm, "span": l.span.map(plain) })
}

impl<'a> Subject<'a> {
    /// The features come to from `first`, each once however many ways lead to it, in the order they
    /// are made.
    fn reached<'s>(
        &'s self,
        first: impl IntoIterator<Item = &'s str>,
        next: impl Fn(&'s Step) -> Vec<&'s String>,
    ) -> Vec<&'s str> {
        let mut out: BTreeSet<&str> = BTreeSet::new();
        let mut left: Vec<&str> = first.into_iter().collect();
        while let Some(f) = left.pop() {
            if out.insert(f) {
                left.extend(next(&self.part.steps[f]).into_iter().map(String::as_str));
            }
        }
        let order = self.part.order.iter().map(String::as_str);
        order.filter(|f| out.contains(f)).collect()
    }

    /// What `tools` are made of where they stand: their unions opened.
    fn opened<'s>(&'s self, tools: impl IntoIterator<Item = &'s str>) -> Vec<&'s str> {
        let mut all = self.reached(tools, |s| match s {
            Step::Union(of) => of.iter().collect(),
            _ => Vec::new(),
        });
        all.retain(|f| !matches!(self.part.steps[*f], Step::Union(_)));
        all
    }

    /// The features whose material is in the body where they were made: from the body back through
    /// what is cut and what is joined, and no further than a pattern, which moves what it is of.
    fn way(&self) -> Vec<&str> {
        self.reached([self.part.body.as_str()], |s| match s {
            Step::Cut { from, .. } => vec![from],
            Step::Union(of) => of.iter().collect(),
            _ => Vec::new(),
        })
    }

    /// Every feature that is a tool of a cut on that way.
    fn tools(&self) -> Vec<&str> {
        let of = |f: &str| match &self.part.steps[f] {
            Step::Cut { tools, .. } => tools.as_slice(),
            _ => &[],
        };
        let all = self.way().into_iter().flat_map(of);
        self.reached(all.map(String::as_str), |_| Vec::new())
    }

    /// Whether feature `f` is made of `id`, by whatever steps.
    fn is_of(&self, f: &str, id: &str) -> bool {
        let all = self.reached([f], |s| match s {
            Step::Cut { from, tools } => tools.iter().chain([from]).collect(),
            Step::Union(of) => of.iter().collect(),
            Step::Pattern { of, .. } => vec![of],
            _ => Vec::new(),
        });
        f != id && all.contains(&id)
    }

    /// The round walls of the solids of tool `f`, about their material.
    fn shafts(&self, f: &str) -> Vec<Copied> {
        let of = |b: &Brep| {
            let one = |r: Round| Shaft {
                axis: r.axis,
                radius: r.radius,
                span: Some(span(b, &r)),
                whole: is_whole(b, &r),
            };
            rounds(b, true).into_iter().map(one).collect()
        };
        let all = self.made.get(f).into_iter().flatten();
        all.map(|b| (b.number, of(&b.brep))).collect()
    }

    /// The round walls of every tool of the part, each with whose it is.
    fn cutters(&self) -> Vec<(Who, Shaft)> {
        let mut out = Vec::new();
        for f in self.opened(self.tools()) {
            for (copy, shafts) in self.shafts(f) {
                let who = Who::tool(f, copy);
                out.extend(shafts.into_iter().map(|s| (who.clone(), s)));
            }
        }
        out
    }

    /// The holes the solids of feature `f` have in themselves, as a plate drawn with them has.
    fn drawn(&self, ctx: &Ctx, f: &str) -> Result<Vec<Copied>, No> {
        let whole = self.body.filter(|_| f == self.part.body);
        let all = self.made.get(f).into_iter().flatten();
        let all = all.map(|b| (b.number, &b.brep));
        let mut out = Vec::new();
        for (copy, b) in all.chain(whole.map(|b| (None, b))) {
            for o in Solid::new(ctx, b)?.openings {
                let ends = &o.core[..if o.is_slot() { 2 } else { 1 }];
                let one = |p: &Vec3| Shaft {
                    axis: Axis::new(*p, o.axis.way),
                    radius: o.radius,
                    span: Some(o.span),
                    whole: !o.is_slot(),
                };
                out.push((copy, ends.iter().map(one).collect()));
            }
        }
        Ok(out)
    }

    /// Where the holes of feature `f` have to be, or why it has none.
    fn targets(&self, ctx: &Ctx, v: &mut Verdict<'a>, f: &str) -> Result<Vec<Target>, Canceled> {
        let h = v.h;
        let mut no = |note: String| {
            v.faults.push(Fault {
                code: "requirement_invalid",
                field: Some("feature"),
                who: vec![Who::tool(f, None)],
                note,
                told: json!({ "feature": f }),
            });
            Ok(Vec::new())
        };
        if !self.part.order.iter().any(|o| o == f) {
            return no("không được dùng để dựng chi tiết, nên không có lỗ nào từ nó".into());
        }
        let (way, tools) = (self.way(), self.tools());
        let used = self.opened(tools.iter().copied());
        let (from, is_cut) = match &self.part.steps[f] {
            Step::Cut { tools, .. } if way.contains(&f) => {
                (self.opened(tools.iter().map(String::as_str)), true)
            }
            _ if tools.contains(&f) || used.contains(&f) => (self.opened([f]), true),
            _ if way.contains(&f) => (vec![f], false),
            _ => {
                let all = way.iter().chain(&used).copied();
                let of = |g: &&str| {
                    matches!(self.part.steps[*g], Step::Pattern { .. }) && self.is_of(g, f)
                };
                return no(match all.into_iter().find(of) {
                    Some(id) => format!(
                        "chỉ là mẫu của “{id}”, bản thân nó không đứng trong chi tiết; ghi feature là “{id}”"
                    ),
                    None => "không trực tiếp cắt hay tạo nên chi tiết".into(),
                });
            }
        };
        let mut out: Vec<Target> = Vec::new();
        for t in &from {
            let of = if is_cut {
                self.shafts(t)
            } else {
                match guarded(|| self.drawn(ctx, t))? {
                    Ok(all) => all,
                    Err(why) => {
                        v.unclear.push(why);
                        return Ok(Vec::new());
                    }
                }
            };
            for (copy, shafts) in of {
                let who = Who::tool(t, copy);
                if h.kind == HoleKind::Slot || shafts.iter().all(|s| !s.whole) {
                    if !shafts.is_empty() {
                        out.push(Target { who, shafts });
                    }
                    continue;
                }
                // Of a stepped tool the narrowest wall on each axis is the hole.
                let mut one: Vec<Shaft> = Vec::new();
                for s in shafts.into_iter().filter(|s| s.whole) {
                    let fits = |s: &Shaft| h.diameter.is_some_and(|d| h.is(2.0 * s.radius, d));
                    match one.iter_mut().find(|o| o.axis.same(&s.axis)) {
                        Some(o) if fits(o) => {}
                        Some(o) if fits(&s) || s.radius < o.radius => *o = s,
                        Some(_) => {}
                        None => one.push(s),
                    }
                }
                out.extend(one.into_iter().map(|s| Target {
                    who: who.clone(),
                    shafts: vec![s],
                }));
            }
        }
        if out.is_empty() {
            return no("không có mặt trụ nào, nên không tạo ra lỗ tròn hay rãnh".into());
        }
        // Where there are several sizes or sorts, those asked for are meant.
        if !is_cut {
            let slot = |t: &Target| (t.shafts.len() > 1) == (h.kind == HoleKind::Slot);
            if out.iter().any(slot) {
                out.retain(slot);
            }
        }
        if let Some(d) = h.diameter {
            let fits = |t: &Target| t.shafts.iter().any(|s| h.is(2.0 * s.radius, d));
            let left: Vec<Who> = out
                .iter()
                .filter(|t| !fits(t))
                .map(|t| t.who.clone())
                .collect();
            if out.iter().any(fits) && !left.is_empty() {
                v.limits.push(format!(
                    "“{f}” còn tạo ra lỗ cỡ khác {} mm, không được xét ở đây: {}.",
                    said(d),
                    named(&left)
                ));
                out.retain(fits);
            }
        }
        v.tools = out.iter().filter_map(|t| t.who.feature.clone()).collect();
        Ok(out)
    }
}

impl Hole {
    /// Whether a size found is the one asked for.
    fn is(&self, found: f64, due: f64) -> bool {
        (found - due).abs() <= self.tolerance.max(SAME)
    }
}

/// Points are given to the holes nearest them, each hole one point, the nearest pair first.
fn give(targets: &mut Vec<Target>, at: &[Vec3]) {
    let middle = |t: &Target| {
        let sum = t.shafts.iter().fold(Vec3::ZERO, |s, x| s + x.axis.through);
        Axis::new(sum * (1.0 / t.shafts.len() as f64), t.shafts[0].axis.way)
    };
    let mut pairs = Vec::new();
    for (i, t) in targets.iter().enumerate() {
        let axis = middle(t);
        pairs.extend(at.iter().enumerate().map(|(k, p)| (axis.off(*p), k, i)));
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut done = BTreeSet::new();
    for (_, k, i) in pairs {
        if targets[i].who.at.is_none() && done.insert(k) {
            targets[i].who.at = Some(at[k]);
        }
    }
    for (_, p) in at.iter().enumerate().filter(|x| !done.contains(&x.0)) {
        targets.push(Target {
            who: Who {
                at: Some(*p),
                ..Who::default()
            },
            shafts: Vec::new(),
        });
    }
}

/// The holes to look for where only points are given: at each the nearest round wall of the part.
fn at_points(s: &Solid, h: &Hole) -> Vec<Target> {
    let one = |p: &Vec3| {
        // The axis of the hole or slot a wall is of, and how far from it a point is still in it.
        let of = |w: &Wall| match &w.found {
            Found::Opening(k) => {
                let o = &s.openings[*k];
                (o.axis, o.length() / 2.0)
            }
            _ => (w.axis, w.radius),
        };
        let key = |w: &Wall| {
            let axis = of(w).0;
            let off = axis.off(*p);
            let near = off <= h.tolerance.max(SAME);
            let along = h.axis.is_none_or(|v| axis.along(v));
            let fits = h.diameter.is_none_or(|d| h.is(2.0 * w.radius, d));
            ((!near, !along, !fits), if near { 0.0 } else { off })
        };
        // Of several on one axis the narrowest.
        let best = s.walls.iter().min_by(|a, b| {
            let ((x, off), (y, far)) = (key(a), key(b));
            let first = x.cmp(&y).then(off.total_cmp(&far));
            first.then(a.radius.total_cmp(&b.radius))
        });
        let best = best.filter(|w| of(w).0.off(*p) <= of(w).1);
        Target {
            who: Who {
                at: Some(*p),
                ..Who::default()
            },
            shafts: best
                .map(|w| Shaft {
                    axis: w.axis,
                    radius: w.radius,
                    span: None,
                    whole: true,
                })
                .into_iter()
                .collect(),
        }
    };
    h.at.iter().map(one).collect()
}

struct Work<'a, 'b> {
    ctx: &'a Ctx,
    s: &'a Solid<'b>,
    cutters: &'a [(Who, Shaft)],
    /// Whether nothing stands in an opening, once it was asked.
    clear: BTreeMap<usize, Result<bool, String>>,
}

impl Work<'_, '_> {
    /// The walls of the part that the wall `x` of a tool left.
    fn walls(&self, x: &Shaft) -> Vec<&Wall> {
        let there = |w: &&Wall| {
            let over = x
                .span
                .is_none_or(|s| w.span[0] < s[1] + SAME && s[0] < w.span[1] + SAME);
            over && (w.radius - x.radius).abs() <= SAME && w.axis.same(&x.axis)
        };
        self.s.walls.iter().filter(there).collect()
    }

    fn is_clear(&mut self, k: usize) -> Result<Result<bool, String>, Canceled> {
        if let Some(r) = self.clear.get(&k) {
            return Ok(r.clone());
        }
        let (ctx, s) = (self.ctx, self.s);
        let r = guarded(|| s.is_clear(ctx, &s.openings[k]))?;
        self.clear.insert(k, r.clone());
        Ok(r)
    }

    /// The tools whose walls these arcs of a cut are.
    fn whose(&self, arcs: &[(Vec3, f64)], axis: &Axis) -> Vec<Who> {
        let mut out: Vec<Who> = Vec::new();
        for (who, s) in self.cutters {
            let on = |a: &(Vec3, f64)| (a.1 - s.radius).abs() <= SAME && s.axis.off(a.0) <= SAME;
            if s.axis.along(axis.way) && arcs.iter().any(on) && !out.contains(who) {
                out.push(who.clone());
            }
        }
        out
    }

    /// What is told of a wall that is neither a hole nor a slot.
    fn spoilt(&self, w: &Wall, who: &Who, kind: HoleKind) -> Option<Fault> {
        let hole = json!({
            "through": plain(w.axis.through),
            "direction": plain(w.axis.way),
            "diameterMm": 2.0 * w.radius,
            "span": w.span,
        });
        let fault = |code, note: String, more: Value| {
            let mut told = who.with(hole.clone());
            for (k, v) in more.as_object().into_iter().flatten() {
                told[k] = v.clone();
            }
            Some(Fault {
                code,
                field: None,
                who: vec![who.clone()],
                note,
                told,
            })
        };
        match &w.found {
            Found::Edge { at, open } if *open > 0.0 => fault(
                "hole_breaks_edge",
                format!(
                    "vỡ ra ngoài mép chi tiết: vách hở {}° của vòng tròn, nên không còn là lỗ",
                    said((open * 10.0).round() / 10.0)
                ),
                json!({ "openDeg": open, "point": plain(*at) }),
            ),
            Found::Edge { at, .. } => fault(
                "hole_breaks_edge",
                "có miệng chạy ra một cạnh của chi tiết, nên không còn mép bao kín".into(),
                json!({ "openDeg": 0.0, "point": plain(*at) }),
            ),
            Found::Joined(arcs) if kind == HoleKind::Slot => fault(
                "slot_wrong",
                "không phải rãnh hai đầu tròn nối bằng hai cạnh thẳng".into(),
                json!({ "arcs": arcs.len() }),
            ),
            Found::Joined(arcs) => {
                let with = self.whose(arcs, &w.axis);
                let note = if with.len() > 1 {
                    format!("{} thông nhau thành một lỗ", named(&with))
                } else {
                    "thông với một chỗ cắt khác thành một lỗ không tròn".into()
                };
                let with: Vec<Value> = with.iter().map(|w| w.with(json!({}))).collect();
                fault("holes_merged", note, json!({ "with": with }))
            }
            Found::Opening(_) | Found::Unclear(_) => None,
        }
    }

    /// Whether opening `k` is of the kind and size asked for.
    fn check(&mut self, v: &mut Verdict, k: usize, t: &Target) -> Result<bool, Canceled> {
        let s = self.s;
        let (h, o) = (v.h, &s.openings[k]);
        let who = &t.who;
        let before = (v.faults.len(), v.unclear.len());
        let mut fault = |code, field, note: String, more: Value| {
            let mut told = who.with(told(o));
            for (k, v) in more.as_object().into_iter().flatten() {
                told[k] = v.clone();
            }
            v.faults.push(Fault {
                code,
                field,
                who: vec![who.clone()],
                note,
                told,
            });
        };
        let off = |is: f64, due: Option<f64>| due.filter(|d| (is - d).abs() > h.tolerance);
        match (h.kind, o.is_slot()) {
            (HoleKind::Slot, false) => fault(
                "slot_wrong",
                Some("kind"),
                "là lỗ tròn, không phải rãnh".into(),
                json!({}),
            ),
            (HoleKind::Slot, true) => {
                for (field, name, is, due) in [
                    ("diameter", "rộng", 2.0 * o.radius, h.diameter),
                    ("length", "dài", o.length(), h.length),
                ] {
                    if let Some(due) = off(is, due) {
                        let note =
                            format!("là rãnh {name} {} mm, yêu cầu {} mm", said(is), said(due));
                        let told = json!({ "expectedMm": due, "foundMm": is });
                        fault("slot_wrong", Some(field), note, told);
                    }
                }
            }
            (_, true) => {
                let own = t.shafts.iter().any(|s| s.whole) && who.feature.is_some();
                let arcs = o.core.map(|p| (p, o.radius));
                let with = self.whose(&arcs, &o.axis);
                let list: Vec<Value> = with.iter().map(|w| w.with(json!({}))).collect();
                let with = named(&with);
                if own {
                    let note =
                        format!("{with} thông nhau thành một rãnh, không phải lỗ tròn riêng");
                    fault("holes_merged", None, note, json!({ "with": list }));
                } else {
                    let note = format!("là rãnh dài {} mm, không phải lỗ tròn", said(o.length()));
                    fault("slot_wrong", Some("kind"), note, json!({}));
                }
            }
            (_, false) => {
                let is = 2.0 * o.radius;
                if let Some(due) = off(is, h.diameter) {
                    let note = format!("có đường kính {} mm, yêu cầu {} mm", said(is), said(due));
                    let told = json!({ "expectedMm": due, "foundMm": is });
                    fault("hole_diameter_wrong", Some("diameter"), note, told);
                }
            }
        }
        if let Some(way) = h.axis {
            // As far as the axis strays over the depth of the hole.
            let turn = o.axis.way.cross(way).norm();
            if turn * (o.span[1] - o.span[0]).max(1.0) > h.tolerance {
                let deg = turn.min(1.0).asin().to_degrees();
                let note = format!("có trục nghiêng {}° so với hướng yêu cầu", said(deg));
                let told = json!({ "tiltDeg": deg, "asked": plain(way) });
                fault("hole_misplaced", Some("axis"), note, told);
            }
        }
        let open = o.open();
        if !h.through {
            if open == [true, true] {
                let note = "xuyên thủng cả hai đầu, không còn đáy".into();
                fault("hole_not_blind", Some("kind"), note, json!({}));
            } else if open != [false, false] && !s.is_shut(o) {
                let note = "có đáy hoặc vách bị một chỗ cắt khác làm thủng".into();
                fault("hole_not_blind", Some("kind"), note, json!({}));
            }
        } else if open != [true, true] && open != [false, false] {
            let left = s.left(o);
            let note = match left {
                Some(l) => format!("không xuyên: đáy còn {} mm vật liệu", said(l)),
                None => "không xuyên: một đầu còn đáy".into(),
            };
            fault(
                "hole_not_through",
                Some("kind"),
                note,
                json!({ "leftMm": left }),
            );
        }
        if open == [false, false] {
            let note = "kín cả hai đầu, không mở ra ngoài".into();
            fault("hole_blocked", Some("kind"), note, json!({}));
        }
        match self.is_clear(k)? {
            Ok(true) => {}
            Ok(false) => {
                let note = "có vật liệu nằm trong lòng lỗ".into();
                fault("hole_blocked", None, note, json!({}));
            }
            Err(why) => v.unclear.push(why),
        }
        if h.through && open == [true, true] && !s.is_around(o) {
            v.unclear.push(format!(
                "Một miệng của {} mở vào một hốc không có lối ra nào khác, nên chưa rõ đó có phải lỗ xuyên như ý.",
                named([who])
            ));
        }
        v.faults.extend(misplaced(h, o, who));
        Ok((v.faults.len(), v.unclear.len()) == before)
    }

    /// Finds the holes asked for, one by one.
    fn seek(&mut self, v: &mut Verdict, targets: &[Target]) -> Result<(), Canceled> {
        let s = self.s;
        let mut spoilt = 0;
        for t in targets {
            let before = v.faults.len();
            let unclear = v.unclear.len();
            let mut here: BTreeSet<usize> = BTreeSet::new();
            let mut any = false;
            for x in &t.shafts {
                for w in self.walls(x) {
                    any = true;
                    match &w.found {
                        Found::Opening(k) => {
                            here.insert(*k);
                        }
                        Found::Unclear(why) => v.unclear.push(why.clone()),
                        _ => {
                            let new = self.spoilt(w, &t.who, v.h.kind);
                            let old =
                                |f: &Fault| v.faults[before..].iter().any(|o| o.code == f.code);
                            if let Some(f) = new.filter(|f| !old(f)) {
                                v.faults.push(f);
                            }
                        }
                    }
                }
            }
            if !any {
                v.faults.push(self.missing(t));
            }
            // A point tells which of several on one axis is meant, where it lies in one.
            if let Some(p) = t.who.at.filter(|_| here.len() > 1) {
                let within = |k: &usize| {
                    let o = &s.openings[*k];
                    let h = p.dot(o.axis.way);
                    o.span[0] - SAME <= h && h <= o.span[1] + SAME
                };
                if here.iter().any(within) {
                    here.retain(within);
                }
            }
            if v.faults.len() > before || v.unclear.len() > unclear {
                spoilt += 1;
                continue;
            }
            let mut good = true;
            for k in here {
                // What was found of one hole is told once, however many tools lead to it.
                let is = |f: &Hold| f.opening == k;
                if let Some(old) = v.found.iter().position(is) {
                    let Some(f) = misplaced(v.h, &s.openings[k], &t.who) else {
                        v.found[old].who.push(t.who.clone());
                        continue;
                    };
                    v.faults.push(f);
                    good = false;
                    // A slot has one place, whichever of the tools of it was given the point. Of
                    // two round holes only this one is out of its place.
                    if v.h.kind == HoleKind::Slot {
                        let mut old = v.found.remove(old);
                        old.who.push(t.who.clone());
                        v.wrong.push(old);
                    }
                    continue;
                }
                let told = v.h.kind == HoleKind::Slot || t.who.at.is_none();
                if let Some(old) = v.wrong.iter_mut().find(|f| told && is(f)) {
                    old.who.push(t.who.clone());
                    continue;
                }
                let one = Hold {
                    opening: k,
                    who: vec![t.who.clone()],
                    nearest: None,
                };
                if self.check(v, k, t)? {
                    v.found.push(one);
                } else {
                    v.wrong.push(one);
                    good = false;
                }
            }
            spoilt += usize::from(!good);
        }
        self.count(v, targets, spoilt);
        Ok(())
    }

    /// Finds every hole of the kind and size in the part, where nothing says which are meant.
    fn seek_all(&mut self, v: &mut Verdict) -> Result<(), Canceled> {
        let s = self.s;
        let h = v.h;
        let near = |is: f64, due: Option<f64>| due.is_none_or(|d| (is - d).abs() <= h.tolerance);
        let mut order: Vec<usize> = (0..s.openings.len()).collect();
        order.sort_by_key(|k| {
            let round = |v: f64| (v * 1e6).round() as i64;
            let o = &s.openings[*k];
            let (p, w) = (o.axis.through.to_array(), o.axis.way.to_array());
            (w.map(round), p.map(round), round(o.span[0]))
        });
        for k in order {
            let o = &s.openings[k];
            let slot = h.kind == HoleKind::Slot;
            let long = !slot || near(o.length(), h.length);
            if o.is_slot() != slot || !near(2.0 * o.radius, h.diameter) || !long {
                continue;
            }
            // A bore whose floor another cut goes through is neither.
            if h.through != o.is_through() || !h.through && !s.is_shut(o) {
                continue;
            }
            let who = Who {
                on: Some(o.axis.through),
                ..Who::default()
            };
            let t = Target {
                who: who.clone(),
                shafts: Vec::new(),
            };
            // What is no hole after all is not counted, and is told where the count is wrong.
            let mut one = Verdict::new(h);
            if self.check(&mut one, k, &t)? {
                v.found.push(Hold {
                    opening: k,
                    who: vec![who],
                    nearest: None,
                });
            }
            v.unclear.append(&mut one.unclear);
            v.others.extend(one.faults.into_iter().map(|f| f.told));
        }
        for w in &s.walls {
            if !near(2.0 * w.radius, h.diameter) {
                continue;
            }
            match &w.found {
                Found::Unclear(why) => v.unclear.push(why.clone()),
                Found::Opening(_) => {}
                _ => {
                    let f = self.spoilt(w, &Who::default(), h.kind);
                    v.others.extend(f.map(|f| f.told));
                }
            }
        }
        self.count(v, &[], 0);
        Ok(())
    }

    /// What is told of a hole that is not there at all.
    fn missing(&self, t: &Target) -> Fault {
        let mut told = t.who.with(json!({}));
        let over = t.shafts.first().and_then(|x| {
            told["through"] = point(x.axis.through);
            told["direction"] = point(x.axis.way);
            told["diameterMm"] = json!(2.0 * x.radius);
            let wider = |w: &&Wall| w.radius > x.radius && w.axis.same(&x.axis);
            self.s.walls.iter().find(wider)
        });
        let note = match (over, t.shafts.is_empty()) {
            (Some(w), _) => {
                told["insideDiameterMm"] = json!(2.0 * w.radius);
                let wide = said(2.0 * w.radius);
                format!("không còn vách: nằm lọt trong lỗ đường kính {wide} mm cùng trục")
            }
            (None, false) => {
                "không để lại vách lỗ nào: dao không chạm vật liệu, hoặc chỗ nó cắt đã bị cắt hết"
                    .into()
            }
            (None, true) => "không có lỗ nào".into(),
        };
        Fault {
            code: "hole_missing",
            field: None,
            who: vec![t.who.clone()],
            note,
            told,
        }
    }

    /// Holds the number of holes against the number asked for. Those with a fault of their own are
    /// told by it, and are no count of their own.
    fn count(&self, v: &mut Verdict, targets: &[Target], spoilt: usize) {
        let h = v.h;
        let from_tools = h.feature.is_some() && h.at.is_empty();
        let due = match (h.count, h.at.len()) {
            (Some(n), 0) => Some(n),
            (Some(n), at) if n != at => {
                v.faults.push(Fault {
                    code: "requirement_invalid",
                    field: Some("count"),
                    who: Vec::new(),
                    note: format!("Yêu cầu nói {n} lỗ mà “at” có {at} điểm."),
                    told: json!({ "count": n, "at": at }),
                });
                return;
            }
            (_, at) if at > 0 => Some(at),
            _ if from_tools && h.kind != HoleKind::Slot => Some(targets.len()),
            // Several rounds may be the ends of one slot, unless each tool has both of its own.
            _ if from_tools => targets
                .iter()
                .all(|t| t.shafts.len() > 1)
                .then_some(targets.len()),
            _ => None,
        };
        v.expected = due;
        let Some(due) = due else {
            return;
        };
        let is = v.found.len();
        if is + spoilt == due {
            return;
        }
        let all = v.found.iter().chain(&v.wrong);
        let shared: Vec<&Hold> = all.filter(|f| f.who.len() > 1).collect();
        let mut note = format!("Có {is} lỗ đạt yêu cầu, cần {due}.");
        if spoilt > 0 {
            note = format!("Có {is} lỗ đạt và {spoilt} chỗ không đạt, cần {due} lỗ.");
        }
        for f in shared.iter().take(MAX_NAMED) {
            note.push_str(&format!(" {} trùng một chỗ, chỉ là một lỗ.", named(&f.who)));
        }
        let shared: Vec<Value> = shared
            .iter()
            .map(|f| f.who.iter().map(|w| w.with(json!({}))).collect())
            .collect();
        let mut told =
            json!({ "expected": due, "found": is, "failing": spoilt, "atOnePlace": shared });
        if !v.others.is_empty() {
            note.push_str(&format!(
                " Có {} vách tròn khác không phải lỗ đúng loại, xem details.",
                v.others.len()
            ));
            v.others.truncate(MAX_TOLD);
            told["notHoles"] = json!(v.others);
        }
        v.faults.push(Fault {
            code: "hole_count_wrong",
            field: h.count.is_some().then_some("count"),
            who: Vec::new(),
            note,
            told,
        });
    }

    /// Whether every hole found has the material round it that is asked for.
    fn edges(&mut self, v: &mut Verdict) -> Result<(), Canceled> {
        let Some(due) = v.h.edge else {
            return Ok(());
        };
        let need = due - v.h.tolerance;
        let (ctx, s) = (self.ctx, self.s);
        let mut faults = Vec::new();
        for f in &mut v.found {
            let o = &s.openings[f.opening];
            match guarded(|| s.least(ctx, o, need))? {
                Ok(l) => {
                    f.nearest = l;
                    let Some(l) = l.filter(|l| l.mm < need) else {
                        continue;
                    };
                    let mut told = f.who.first().cloned().unwrap_or_default().with(told(o));
                    told["expectedMm"] = json!(due);
                    told["nearest"] = nearest(&l);
                    let note = format!(
                        "chỉ còn {} mm vật liệu tới mặt gần nhất, yêu cầu ít nhất {} mm",
                        said(l.mm),
                        said(due)
                    );
                    faults.push(Fault {
                        code: "wall_too_thin",
                        field: Some("edge"),
                        who: f.who.clone(),
                        note,
                        told,
                    });
                }
                Err(why) => v.unclear.push(why),
            }
        }
        v.faults.append(&mut faults);
        Ok(())
    }
}

/// How far opening `o` is from the point it was asked for at.
fn misplaced(h: &Hole, o: &Opening, who: &Who) -> Option<Fault> {
    let by = o.axis.off(who.at?);
    (by > h.tolerance).then(|| {
        let mut told = who.with(told(o));
        told["offMm"] = json!(by);
        Fault {
            code: "hole_misplaced",
            field: Some("at"),
            who: vec![who.clone()],
            note: format!("lệch trục {} mm so với điểm yêu cầu", said(by)),
            told,
        }
    })
}

/// An opening in figures.
fn told(o: &Opening) -> Value {
    let kind = match (o.is_slot(), o.open()) {
        (true, _) => "slot",
        (_, [true, true]) => "through_hole",
        _ => "blind_hole",
    };
    let mut v = json!({
        "kind": kind,
        "through": plain(o.axis.through),
        "direction": plain(o.axis.way),
        "diameterMm": 2.0 * o.radius,
        "span": o.span,
        "faces": o.faces.len(),
    });
    if o.is_slot() {
        v["lengthMm"] = json!(o.length());
    }
    if o.pieces() > 1 {
        v["pieces"] = json!(o.pieces());
    }
    if o.windows > 0 {
        v["windows"] = json!(o.windows);
    }
    v
}

fn remedy(code: &str) -> &'static str {
    match code {
        "hole_count_wrong" => {
            "Sửa số bản của mẫu lặp hoặc vị trí dao trùng nhau; nếu hai dao cố ý tạo chung một lỗ thì ghi count bằng số lỗ thật."
        }
        "hole_diameter_wrong" => {
            "Sửa đường kính dao cắt, hoặc sửa diameter của yêu cầu nếu con số đó mới đúng."
        }
        "hole_misplaced" => "Dời trục dao cắt về điểm yêu cầu, hoặc sửa at, axis của yêu cầu.",
        "hole_missing" => "Kiểm vị trí, chiều dài và đường kính dao cắt.",
        "hole_not_through" => {
            "Kéo dài dao cắt qua hẳn mặt bên kia; nếu lỗ kín đáy là có ý thì khai kind là blind_hole, với rãnh thì khai through là false."
        }
        "hole_not_blind" => {
            "Rút ngắn dao cắt hoặc dời chỗ cắt làm thủng; nếu xuyên là có ý thì khai kind là through_hole, với rãnh thì bỏ through."
        }
        "hole_blocked" => "Bỏ phần vật liệu nằm trong lỗ, hoặc cắt lỗ sau khi đã nối các khối.",
        "holes_merged" => {
            "Tăng khoảng cách giữa các trục, giảm đường kính hoặc bớt số lỗ; nếu muốn một rãnh thì dựng rãnh và khai kind là slot."
        }
        "hole_breaks_edge" => "Dời trục vào trong, giảm đường kính, hoặc nới mép chi tiết ra.",
        "slot_wrong" => {
            "Sửa biên dạng dao cắt theo đúng loại và cỡ yêu cầu, hoặc sửa yêu cầu nếu hình đang dựng mới đúng."
        }
        "wall_too_thin" => {
            "Dời lỗ ra xa, giảm đường kính hoặc tăng bề dày chi tiết cho tới khi đủ mức yêu cầu."
        }
        "requirement_invalid" => "Sửa lại yêu cầu này cho khớp với mô hình.",
        _ => {
            "Xem bản nháp, tự kiểm chỗ này rồi dựng cách đơn giản hơn, hoặc bỏ trường không chứng minh được khỏi yêu cầu."
        }
    }
}

/// `s` with its first letter as a sentence begins.
fn begun(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The faults of one requirement as problems, one for each code and field, the holes told together.
fn problems(faults: &[Fault], path: &str) -> Vec<Problem> {
    let mut kinds: Vec<(&str, Option<&str>)> = Vec::new();
    for f in faults {
        if !kinds.contains(&(f.code, f.field)) {
            kinds.push((f.code, f.field));
        }
    }
    let mut out = Vec::new();
    for (code, field) in kinds {
        let all: Vec<&Fault> = faults
            .iter()
            .filter(|f| (f.code, f.field) == (code, field))
            .collect();
        let mut notes: Vec<(&str, Vec<&Who>)> = Vec::new();
        for f in &all {
            match notes.iter_mut().find(|n| n.0 == f.note) {
                Some(n) => n.1.extend(&f.who),
                None => notes.push((&f.note, f.who.iter().collect())),
            }
        }
        let more = notes.len().saturating_sub(MAX_NAMED);
        let mut said: Vec<String> = notes
            .iter()
            .take(MAX_NAMED)
            .map(|(note, who)| {
                if who.is_empty() {
                    note.to_string()
                } else if note.starts_with('“') {
                    // Those that run together are named in it already.
                    format!("{note}.")
                } else {
                    format!("{} {note}.", begun(&named(who.iter().copied())))
                }
            })
            .collect();
        if more > 0 {
            said.push(format!("Còn {more} chỗ khác tương tự, xem details."));
        }
        let told = match (all.as_slice(), field) {
            // Of the whole requirement, not of one hole.
            ([f], _) if f.who.is_empty() => f.told.clone(),
            _ => {
                let holes: Vec<&Value> = all.iter().take(MAX_TOLD).map(|f| &f.told).collect();
                json!({ "holes": holes, "holesInAll": all.len() })
            }
        };
        let at = match field {
            Some(f) => format!("{path}.{f}"),
            None => path.to_string(),
        };
        let code = crate::problem::CODES
            .iter()
            .find(|c| c.0 == code)
            .map_or("requirement_unproven", |c| c.0);
        out.push(Problem::new(code, at, said.join(" "), remedy(code)).with(told));
    }
    out
}

/// The problem of a requirement nothing speaks against and that was still not shown.
fn unproven(path: &str, why: &[String]) -> Problem {
    let mut told: Vec<&String> = Vec::new();
    for w in why {
        if !told.contains(&w) {
            told.push(w);
        }
    }
    let first: Vec<&str> = told.iter().take(MAX_NAMED).map(|w| w.as_str()).collect();
    let m = format!("Chưa chứng minh được yêu cầu này. {}", first.join(" "));
    let code = "requirement_unproven";
    Problem::new(code, path, m, remedy(code)).with(json!({ "why": told }))
}

fn state(faults: usize, unclear: usize) -> &'static str {
    match (faults, unclear) {
        (0, 0) => "met",
        (0, _) => "unproven",
        _ => "failed",
    }
}

fn may(v: &mut Value, name: &str, of: Option<Value>) {
    if let Some(of) = of {
        v[name] = of;
    }
}

impl<'a> Verdict<'a> {
    fn new(h: &'a Hole) -> Verdict<'a> {
        Verdict {
            h,
            faults: Vec::new(),
            unclear: Vec::new(),
            expected: None,
            found: Vec::new(),
            wrong: Vec::new(),
            tools: BTreeSet::new(),
            others: Vec::new(),
            limits: Vec::new(),
        }
    }

    /// The answer as it is given out, and the problems that go with it.
    fn told(&self, s: Option<&Solid>) -> (Value, Vec<Problem>) {
        let h = self.h;
        let path = format!("requirements.holes.{}", h.id);
        let mut all = problems(&self.faults, &path);
        if all.is_empty() && !self.unclear.is_empty() {
            all.push(unproven(&path, &self.unclear));
        }
        if !h.required {
            all = all.into_iter().map(Problem::caution).collect();
        }
        let state = state(self.faults.len(), self.unclear.len());
        let mut expected = json!({ "toleranceMm": h.tolerance });
        may(&mut expected, "count", self.expected.map(|n| json!(n)));
        may(&mut expected, "diameterMm", h.diameter.map(|d| json!(d)));
        may(&mut expected, "lengthMm", h.length.map(|d| json!(d)));
        may(&mut expected, "edgeMm", h.edge.map(|d| json!(d)));
        may(&mut expected, "axis", h.axis.map(point));
        if !h.at.is_empty() {
            expected["at"] = h.at.iter().map(|p| point(*p)).collect();
        }
        let holes: Vec<Value> = self
            .found
            .iter()
            .take(MAX_TOLD)
            .filter_map(|f| {
                let o = s?.openings.get(f.opening)?;
                let mut v = f.who.first().cloned().unwrap_or_default().with(told(o));
                if let Some(p) = f.who.iter().find_map(|w| w.at) {
                    v["at"] = json!(plain(p));
                    v["offMm"] = json!(o.axis.off(p));
                }
                may(&mut v, "nearest", f.nearest.as_ref().map(nearest));
                Some(v)
            })
            .collect();
        let mut out = json!({
            "state": state,
            "required": h.required,
            "part": h.part,
            "kind": h.kind.name(),
            "expected": expected,
            "found": { "count": self.found.len(), "holes": holes },
            "evidence": if state == "met" { self.evidence() } else { Vec::new() },
            "limits": self.limits(s),
            "problems": all.iter().map(|p| p.code).collect::<BTreeSet<_>>(),
        });
        may(&mut out, "title", h.title.as_ref().map(|t| json!(t)));
        may(&mut out, "feature", h.feature.as_ref().map(|t| json!(t)));
        if state == "unproven" {
            out["why"] = all[0].details["why"].clone();
        }
        (out, all)
    }

    fn evidence(&self) -> Vec<&'static str> {
        let h = self.h;
        let mut out = vec![match h.kind {
            HoleKind::Slot => {
                "Mỗi rãnh được xác định bằng mặt cắt chính xác qua mọi đoạn cao: hai nửa vòng tròn và hai cạnh thẳng, mép ở hai đầu khép kín quanh trục giữa."
            }
            _ => {
                "Mỗi lỗ được xác định bằng cách lần theo cạnh của khối: vách đi trọn một vòng quanh trục giữa hai mép khép kín, dù vách nằm trong bao nhiêu mặt trụ."
            }
        }];
        out.push(
            "Không mặt nào của khối lọt vào lòng lỗ: đã thử bằng một lõi nhỏ hơn lỗ không quá 0,0001 mm trên suốt chiều sâu.",
        );
        out.push(match h.through {
            false => {
                "Một đầu mở, đầu kia là đáy; đi theo các mặt từ vách và đáy không tới được mặt ngoài nào nếu không qua miệng lỗ."
            }
            _ => "Hai đầu đều mở, và từ miệng này tới được miệng kia theo mặt ngoài của khối.",
        });
        if self.expected.is_some() {
            out.push("Đếm số lỗ rời nhau thật có, không đếm mặt trụ hay số dao cắt.");
        }
        if h.edge.is_some() {
            out.push(
                "Không có đoạn thẳng nào trong vật liệu, từ vách hay đáy lỗ ra một mặt khác, ngắn hơn mức yêu cầu: theo khoảng cách chính xác tới từng mặt, trừ mặt phẳng chứa miệng lỗ.",
            );
        }
        out
    }

    fn limits(&self, s: Option<&Solid>) -> Vec<String> {
        let h = self.h;
        let mut out = vec![
            "So kích thước danh nghĩa của mô hình, không phải dung sai gia công hay độ bền."
                .to_string(),
        ];
        if h.kind == HoleKind::Slot {
            out.push(
                "Chỉ nhận rãnh thẳng hai đầu tròn; rãnh cong chưa kiểm được. Hướng dài của rãnh không được so."
                    .into(),
            );
        }
        if h.count.is_none() && h.at.is_empty() {
            out.push("Không khai count hay at: số lỗ cần có lấy theo số dao cắt.".into());
        }
        if h.at.is_empty() {
            out.push("Không khai at: vị trí trục không được so.".into());
        }
        if h.diameter.is_none() {
            out.push("Không khai diameter: đường kính không được so.".into());
        }
        if h.kind == HoleKind::Slot && h.length.is_none() {
            out.push("Không khai length: chiều dài rãnh không được so.".into());
        }
        if h.edge.is_none() {
            out.push("Không khai edge: khoảng cách tới mép và tới lỗ khác không được so.".into());
        } else {
            out.push(
                "edge đo từ vách của chính lỗ này, không từ phần khoét rộng hơn cùng trục.".into(),
            );
        }
        if let Some(s) = s {
            let of = |f: &&Hold| s.openings[f.opening].windows > 0;
            let crossed: Vec<&Who> = self.found.iter().filter(of).flat_map(|f| &f.who).collect();
            if !crossed.is_empty() {
                out.push(format!(
                    "Vách của {} bị chỗ cắt khác đi ngang qua: hai miệng vẫn nguyên, giữa vách có cửa.",
                    named(crossed)
                ));
            }
        }
        out.extend(self.limits.iter().cloned());
        out
    }
}

/// Two requirements that name different tools and come to one opening: neither has a hole of its
/// own.
fn shared(all: &mut [Verdict]) {
    let mut twice: Vec<(usize, usize, usize)> = Vec::new();
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate().skip(i + 1) {
            let apart = !a.tools.is_empty() && !b.tools.is_empty() && a.tools.is_disjoint(&b.tools);
            if !apart {
                continue;
            }
            let both = a.found.iter().filter(|f| {
                let same = |g: &Hold| g.opening == f.opening;
                b.found.iter().any(same)
            });
            let n = both.count();
            if n > 0 {
                twice.push((i, j, n));
            }
        }
    }
    for (i, j, n) in twice {
        for (one, other) in [(i, j), (j, i)] {
            let id = all[other].h.id.clone();
            let v = &mut all[one];
            v.faults.push(Fault {
                code: "hole_count_wrong",
                field: None,
                who: Vec::new(),
                note: format!(
                    "{n} lỗ của yêu cầu này cũng chính là lỗ của yêu cầu “{id}”: hai dao cắt trùng một chỗ, chỉ là một lỗ."
                ),
                told: json!({ "sharedWith": id, "shared": n }),
            });
        }
    }
}

/// What is told of round cutters that leave no hole of their own and that no requirement speaks of.
fn unsaid(
    w: &mut Work,
    s: &Subject,
    said: &BTreeSet<String>,
    mut seen: BTreeMap<usize, Option<Who>>,
) -> Result<Vec<Problem>, Canceled> {
    let mut faults: Vec<(String, Fault)> = Vec::new();
    let (mut looked, mut left) = (0, 0);
    for f in s.tools() {
        if said.contains(f) {
            continue;
        }
        for (k, (copy, shafts)) in s.shafts(f).into_iter().enumerate() {
            // The narrowest of each axis, where the tool is solid there: a ring is no drill.
            let mut one: Vec<Shaft> = Vec::new();
            for x in shafts.into_iter().filter(|x| x.whole) {
                match one.iter_mut().find(|o| o.axis.same(&x.axis)) {
                    Some(o) if x.radius < o.radius => *o = x,
                    Some(_) => {}
                    None => one.push(x),
                }
            }
            if one.is_empty() {
                continue;
            }
            if looked + one.len() > MAX_LOOKED {
                left += one.len();
                continue;
            }
            looked += one.len();
            let rays = s.made.get(f).and_then(|b| Rays::new(&b[k].brep).ok());
            let who = Who::tool(f, copy);
            for x in one {
                let [a, b] = x.span.unwrap_or_default();
                let solid = rays
                    .as_ref()
                    .and_then(|r| r.holds(x.axis.at((a + b) / 2.0)));
                if solid != Some(true) {
                    continue;
                }
                let t = Target {
                    who: who.clone(),
                    shafts: vec![x.clone()],
                };
                let walls = w.walls(&x);
                if walls.is_empty() {
                    faults.push((f.into(), w.missing(&t)));
                    continue;
                }
                let spoilt = walls
                    .iter()
                    .find_map(|x| w.spoilt(x, &who, HoleKind::Through));
                if let Some(fault) = spoilt {
                    faults.push((f.into(), fault));
                    continue;
                }
                let holes: BTreeSet<usize> = walls
                    .iter()
                    .filter_map(|x| match x.found {
                        Found::Opening(k) => Some(k),
                        _ => None,
                    })
                    .collect();
                for k in holes {
                    let o = &w.s.openings[k];
                    if let Some(first) = seen.get(&k) {
                        let Some(first) = first else {
                            continue;
                        };
                        let both = [first.clone(), who.clone()];
                        let note = format!("{} trùng một chỗ, chỉ là một lỗ", named(&both));
                        let with: Vec<Value> = both.iter().map(|w| w.with(json!({}))).collect();
                        let mut told = who.with(told(o));
                        told["with"] = json!(with);
                        faults.push((
                            f.into(),
                            Fault {
                                code: "hole_count_wrong",
                                field: None,
                                who: vec![who.clone()],
                                note,
                                told,
                            },
                        ));
                        continue;
                    }
                    seen.insert(k, Some(who.clone()));
                    if o.is_slot() {
                        let arcs = o.core.map(|p| (p, o.radius));
                        let with = w.whose(&arcs, &o.axis);
                        let note = format!("{} thông nhau thành một rãnh", named(&with));
                        let fault = Fault {
                            code: "holes_merged",
                            field: None,
                            who: vec![who.clone()],
                            note,
                            told: who.with(told(o)),
                        };
                        faults.push((f.into(), fault));
                    } else if !o.is_through() {
                        let left = w.s.left(o);
                        let mut told = who.with(told(o));
                        told["leftMm"] = json!(left);
                        let note = match left {
                            Some(l) => format!("không xuyên: đáy còn {} mm vật liệu", said_mm(l)),
                            None => "không xuyên: một đầu còn đáy".into(),
                        };
                        let fault = Fault {
                            code: "hole_not_through",
                            field: None,
                            who: vec![who.clone()],
                            note,
                            told,
                        };
                        faults.push((f.into(), fault));
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut order: Vec<String> = Vec::new();
    for (f, _) in &faults {
        if !order.contains(f) {
            order.push(f.clone());
        }
    }
    let mut by: BTreeMap<String, Vec<Fault>> = BTreeMap::new();
    for (f, fault) in faults {
        by.entry(f).or_default().push(fault);
    }
    for f in order {
        for mut p in problems(&by[&f], &format!("parts.{}.features.{f}", s.id)) {
            let kind = match p.code {
                "hole_not_through" => HoleKind::Blind,
                _ => HoleKind::Through,
            };
            p.reason
                .push_str(" Mô hình không nói như vậy có đúng ý không.");
            p.remedy = undeclared(p.code).into();
            // What to add to the model so that this is held to what is meant.
            p.details["declare"] = json!({
                "requirements": {
                    "schema": SCHEMA,
                    "holes": { f.clone(): { "part": s.id, "feature": f, "kind": kind.name() } },
                },
            });
            out.push(p.caution());
        }
    }
    if left > 0 {
        let m = format!(
            "Còn {left} dao cắt tròn chưa được xem, quá mức {MAX_LOOKED} cho một chi tiết."
        );
        let fix = "Khai requirements.holes cho các lỗ quan trọng: yêu cầu đã khai luôn được kiểm.";
        let p = Problem::new("requirement_unproven", format!("parts.{}", s.id), m, fix);
        let told = json!({ "looked": looked, "left": left });
        out.push(p.with(told).caution());
    }
    Ok(out)
}

fn said_mm(n: f64) -> String {
    said(n)
}

/// What to do about a cut nobody spoke of.
fn undeclared(code: &str) -> &'static str {
    match code {
        "hole_not_through" => {
            "Nếu lỗ kín đáy là có ý, khai trong requirements.holes với kind là blind_hole; nếu phải xuyên, khai through_hole và kéo dài dao cắt."
        }
        "holes_merged" => {
            "Nếu đây phải là các lỗ riêng, khai requirements.holes với kind là through_hole để bản sai bị chặn; nếu là rãnh có ý thì dựng rãnh và khai slot."
        }
        "hole_count_wrong" => {
            "Nếu cần đủ số lỗ, khai requirements.holes với count; nếu hai dao cố ý tạo chung một lỗ thì count là 1."
        }
        "hole_missing" => {
            "Nếu phải có lỗ ở đây, khai requirements.holes cho dao này; nếu không cần thì bỏ dao đi."
        }
        _ => {
            "Nếu đây phải là lỗ tròn nguyên, khai requirements.holes với kind là through_hole để bản sai bị chặn; nếu khuyết hở là có ý thì cứ để vậy."
        }
    }
}

/// Holds the part `s` against everything asked of it.
pub(crate) fn part(ctx: &Ctx, s: &Subject, asked: Option<&Asked>) -> Result<Out, Canceled> {
    let mut out = Out::default();
    let holes: Vec<&Hole> = asked
        .iter()
        .flat_map(|a| &a.holes)
        .filter(|h| h.part == s.id)
        .collect();
    let walls: Vec<_> = asked
        .iter()
        .flat_map(|a| &a.walls)
        .filter(|w| w.part == s.id)
        .collect();
    let cutters = match s.body {
        Some(_) => guarded(|| Ok(s.cutters()))?.unwrap_or_default(),
        None => Vec::new(),
    };
    let nothing = holes.is_empty() && walls.is_empty() && !cutters.iter().any(|c| c.1.whole);
    if nothing {
        return Ok(out);
    }
    let solid = match s.body {
        Some(b) => guarded(|| Solid::new(ctx, b))?,
        None => Err("Chi tiết này chưa dựng được, nên chưa có hình để kiểm.".into()),
    };
    let mut work = solid.as_ref().ok().map(|solid| Work {
        ctx,
        s: solid,
        cutters: &cutters,
        clear: BTreeMap::new(),
    });
    let mut verdicts = Vec::new();
    for h in holes {
        let mut v = Verdict::new(h);
        match &mut work {
            None => v.unclear.extend(solid.as_ref().err().cloned()),
            Some(w) => {
                let targets = match &h.feature {
                    Some(f) => {
                        let mut all = s.targets(ctx, &mut v, f)?;
                        if !all.is_empty() && !h.at.is_empty() {
                            give(&mut all, &h.at);
                        }
                        all
                    }
                    None => at_points(w.s, h),
                };
                if !targets.is_empty() {
                    w.seek(&mut v, &targets)?;
                } else if h.feature.is_none() {
                    w.seek_all(&mut v)?;
                }
                w.edges(&mut v)?;
            }
        }
        verdicts.push(v);
    }
    shared(&mut verdicts);
    for v in &verdicts {
        let (answer, mut found) = v.told(solid.as_ref().ok());
        out.judged.holes.insert(v.h.id.clone(), answer);
        out.problems.append(&mut found);
    }
    for w in walls {
        let need = w.least - TOLERANCE;
        let found = match &solid {
            Ok(s) => guarded(|| s.thinness(ctx, need))?,
            Err(why) => Err(why.clone()),
        };
        let path = format!("requirements.walls.{}", w.id);
        let mut found_mm = Value::Null;
        let mut why = Vec::new();
        let problem = match found {
            Ok(Thinness::Enough) => None,
            Ok(Thinness::Thin(all)) => {
                let l = &all[0];
                found_mm = nearest(l);
                let m = format!(
                    "Có chỗ chi tiết chỉ dày {} mm, yêu cầu ít nhất {} mm, gần ({}).",
                    said(l.mm),
                    said(w.least),
                    said_at(l.span[0])
                );
                let told =
                    json!({ "expectedMm": w.least, "nearest": found_mm, "places": all.len() });
                let p = Problem::new(
                    "wall_too_thin",
                    format!("{path}.least"),
                    m,
                    remedy("wall_too_thin"),
                );
                Some(p.with(told))
            }
            Err(e) => {
                why.push(e);
                Some(unproven(&path, &why))
            }
        };
        let state = match (&problem, why.is_empty()) {
            (None, _) => "met",
            (_, true) => "failed",
            _ => "unproven",
        };
        let mut answer = json!({
            "state": state,
            "required": w.required,
            "part": w.part,
            "expected": { "leastMm": w.least, "toleranceMm": TOLERANCE },
            "found": {},
            "evidence": if state == "met" {
                vec!["Mọi cặp mặt của khối được loại từng cặp: bằng khoảng cách chính xác, bằng hướng của chúng, hoặc bằng lưới có tính cả sai lệch của lưới."]
            } else {
                Vec::new()
            },
            "limits": [
                "Thành là chỗ hai mặt đối nhau gần song song, lệch không quá khoảng 11°, hoặc hai mặt phẳng không gặp nhau và mở ra dưới 45°, có vật liệu ở giữa. Góc nhọn và chỗ mỏng dần về một cạnh không tính là thành.",
                "So kích thước danh nghĩa của mô hình, không phải độ bền hay khả năng gia công.",
            ],
            "problems": problem.iter().map(|p| p.code).collect::<Vec<_>>(),
        });
        may(&mut answer, "title", w.title.as_ref().map(|t| json!(t)));
        if !found_mm.is_null() {
            answer["found"] = json!({ "nearest": found_mm });
        }
        if !why.is_empty() {
            answer["why"] = json!(why);
        }
        out.judged.walls.insert(w.id.clone(), answer);
        out.problems
            .extend(problem.map(|p| if w.required { p } else { p.caution() }));
    }
    if let Some(w) = &mut work {
        // Of a requirement all its tools are spoken of, and the patterns and unions they are in.
        let mut said: BTreeSet<String> = verdicts.iter().flat_map(|v| v.tools.clone()).collect();
        for t in s.tools() {
            if s.opened([t]).iter().any(|f| said.contains(*f)) {
                said.insert(t.into());
            }
        }
        let held = verdicts.iter().flat_map(|v| &v.found);
        // One found by its place or its count is spoken of too, whichever tool made it.
        let tool = |f: &Hold| f.who.iter().find(|w| w.feature.is_some()).cloned();
        let seen = held.map(|f| (f.opening, tool(f))).collect();
        let notes = catch_unwind(AssertUnwindSafe(|| unsaid(w, s, &said, seen)));
        out.undetermined = notes.unwrap_or_else(|_| Ok(Vec::new()))?;
    }
    Ok(out)
}
