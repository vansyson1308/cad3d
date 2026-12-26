//! What two models differ in: what each says, and what comes of it.

use lightdock::step;
use serde_json::{Map, Value, json};
use springrep::math::Vec3;
use springrep::topo::Brep;

use crate::expr::OPERATORS;
use crate::model::Model;
use crate::problem::object;
use crate::resolve::Placed;
use crate::review::{Examined, Round, plain, rows};

/// The most changes told one by one.
const MAX_CHANGES: usize = 200;

/// A figure, whole as it is written: a number, or a tree of operators.
fn is_figure(v: &Value) -> bool {
    match v {
        Value::Object(o) if o.len() == 1 => o.keys().all(|k| {
            matches!(k.as_str(), "mm" | "deg" | "param") || OPERATORS.iter().any(|x| x.0 == k)
        }),
        _ => false,
    }
}

fn told(path: &str, a: Option<&Value>, b: Option<&Value>, out: &mut Vec<Value>) {
    if a == b {
        return;
    }
    let step = |s: &str| {
        if path.is_empty() {
            s.into()
        } else {
            format!("{path}.{s}")
        }
    };
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y)))
            if !is_figure(a.unwrap()) && !is_figure(b.unwrap()) =>
        {
            let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                told(&step(k), x.get(k), y.get(k), out);
            }
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) if x.len() == y.len() => {
            for (k, (x, y)) in x.iter().zip(y).enumerate() {
                told(&step(&k.to_string()), Some(x), Some(y), out);
            }
        }
        _ => {
            let kind = match (a, b) {
                (None, _) => "added",
                (_, None) => "removed",
                _ => "changed",
            };
            out.push(json!({
                "path": path,
                "object": object(path),
                "change": kind,
                "before": a,
                "after": b,
            }));
        }
    }
}

/// Every place where the models say something else.
pub fn changes(a: &Model, b: &Model) -> Vec<Value> {
    let mut out = Vec::new();
    told("", Some(&a.value()), Some(&b.value()), &mut out);
    out
}

/// How far apart two edges may lie that are one edge, made in another order, mm.
const ONE_PLACE: f64 = 1e-9;

/// Whether two solids are one shape: every face, edge and corner the same to the bit, whatever the
/// features are called that made them, or the same but for the last digits. A hole that is
/// elsewhere may leave each figure of a part as it was, and even its moments.
fn one_shape(a: &Brep, b: &Brep) -> bool {
    let faces = |b: &Brep| -> Vec<_> {
        let all = b.face_ids().map(|f| b.face(f));
        all.map(|f| (f.surface.clone(), f.reversed, f.loops.clone()))
            .collect()
    };
    let exact = a
        .vertex_ids()
        .map(|v| a.vertex(v))
        .eq(b.vertex_ids().map(|v| b.vertex(v)))
        && a.edge_ids()
            .map(|e| a.edge(e))
            .eq(b.edge_ids().map(|e| b.edge(e)))
        && a.coedge_ids()
            .map(|c| a.coedge(c))
            .eq(b.coedge_ids().map(|c| b.coedge(c)))
        && a.loop_ids()
            .map(|l| a.lp(l))
            .eq(b.loop_ids().map(|l| b.lp(l)))
        && faces(a) == faces(b);
    exact || step::same(a, b, "").is_ok_and(|off| off <= ONE_PLACE)
}

fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The angle between two turns, degrees: that of the one turn that makes the one of the other. Its
/// sine and its cosine are both used, for either alone loses the small angles or those near half a
/// turn.
fn turned(a: &Placed, b: &Placed) -> f64 {
    let (a, b) = (&a.to.r, &b.to.r);
    let r = |i: usize, j: usize| -> f64 { (0..3).map(|k| b[i][k] * a[j][k]).sum() };
    let sine = Vec3::new(r(2, 1) - r(1, 2), r(0, 2) - r(2, 0), r(1, 0) - r(0, 1)).norm() / 2.0;
    let cosine = (r(0, 0) + r(1, 1) + r(2, 2) - 1.0) / 2.0;
    sine.atan2(cosine).to_degrees()
}

/// The least turn told of, degrees: more than rounding leaves of none, and too little to take the far
/// end of the largest model by the 1e-7 mm the kernel tells points apart from.
const ONE_TURN: f64 = 1e-9;

/// Each placed part that is elsewhere, new or gone, by its name: what a volume, a box or a count of
/// parts does not tell. A copy of a pattern goes by its number, so a pattern with one copy more may
/// tell of every one of them.
fn placed(a: &[Placed], b: &[Placed]) -> Vec<Value> {
    let at = |p: &Placed| json!({ "origin": plain(p.to.t), "rotation": rows(&p.to) });
    let mut out = Vec::new();
    for p in a {
        let Some(q) = b.iter().find(|q| q.id == p.id) else {
            out.push(json!({ "id": p.id, "part": p.part, "change": "removed", "before": at(p), "after": null }));
            continue;
        };
        // What rounding leaves of no way at all is told as none.
        let told = |way: f64, least: f64| if way > least { way } else { 0.0 };
        let moved = told((q.to.t - p.to.t).norm(), ONE_PLACE);
        let turned = told(turned(p, q), ONE_TURN);
        let change = if p.part != q.part {
            "otherPart"
        } else if moved > 0.0 {
            "moved"
        } else if turned > 0.0 {
            "turned"
        } else {
            continue;
        };
        let mut one = json!({
            "id": q.id,
            "part": q.part,
            "change": change,
            "before": at(p),
            "after": at(q),
            "movedMm": moved,
            "turnedDeg": turned,
        });
        if p.part != q.part {
            one["partBefore"] = json!(p.part);
        }
        out.push(one);
    }
    for q in b.iter().filter(|q| a.iter().all(|p| p.id != q.id)) {
        out.push(json!({ "id": q.id, "part": q.part, "change": "added", "before": null, "after": at(q) }));
    }
    out
}

/// How far the axis of `b` is from that of `a`, where they are round walls of one side, size and
/// direction.
fn apart(a: &Round, b: &Round) -> Option<f64> {
    let alike = a.side == b.side
        && (a.diameter_mm - b.diameter_mm).abs() <= ONE_PLACE
        && (vector(a.direction) - vector(b.direction)).norm() <= ONE_PLACE;
    alike.then(|| (vector(a.through) - vector(b.through)).norm())
}

/// The round walls of a part whose axis is elsewhere, though nothing else of them changed. Nothing
/// says which wall became which, so those of one side, size and direction are paired by the least
/// way between them, and only where there are as many of them as before: where there are not, some
/// were added or taken away, and no pair would be more than a guess.
fn rounds_moved(a: &[Round], b: &[Round]) -> Vec<Value> {
    let many = |all: &[Round], r: &Round| all.iter().filter(|x| apart(r, x).is_some()).count();
    let mut ways: Vec<(f64, usize, usize)> = Vec::new();
    for (i, p) in a
        .iter()
        .enumerate()
        .filter(|(_, p)| many(a, p) == many(b, p))
    {
        ways.extend((b.iter().enumerate()).filter_map(|(j, q)| Some((apart(p, q)?, i, j))));
    }
    ways.sort_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let (mut from, mut to) = (vec![false; a.len()], vec![false; b.len()]);
    let mut out = Vec::new();
    for (way, i, j) in ways {
        if from[i] || to[j] {
            continue;
        }
        (from[i], to[j]) = (true, true);
        if way > ONE_PLACE {
            out.push((i, j, way));
        }
    }
    out.sort_by_key(|&(i, ..)| i);
    let one = |(i, j, way): (usize, usize, f64)| {
        json!({
            "side": b[j].side,
            "diameterMm": b[j].diameter_mm,
            "direction": b[j].direction,
            "before": a[i].through,
            "after": b[j].through,
            "distanceMm": way,
        })
    };
    out.into_iter().map(one).collect()
}

/// What of the models differs, and of what comes of them: parameters worked out, parts, and how
/// many stand where. A part is the same where its solid is one shape and as many stand somewhere;
/// `sameShape` tells of the solid alone, and is null where one side has none. A part whose round
/// walls are elsewhere has them in `roundsMoved`, and `occurrences` has every placed part that is.
pub fn compare(a: (&Model, &Examined), b: (&Model, &Examined)) -> Value {
    let mut all = changes(a.0, b.0);
    let count = all.len();
    all.truncate(MAX_CHANGES);
    let mut values = Vec::new();
    let (x, y) = (a.1.values(), b.1.values());
    let empty = Map::new();
    let (x, y) = (
        x.as_object().unwrap_or(&empty),
        y.as_object().unwrap_or(&empty),
    );
    let mut ids: Vec<&String> = x.keys().chain(y.keys()).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let (p, q) = (x.get(id), y.get(id));
        if p != q {
            values.push(json!({
                "id": id,
                "before": p.map(|v| &v["value"]),
                "after": q.map(|v| &v["value"]),
                "unit": q.or(p).map(|v| &v["unit"]),
            }));
        }
    }
    let mut ids: Vec<&String> = a.0.parts.keys().chain(b.0.parts.keys()).collect();
    ids.sort();
    ids.dedup();
    let part = |e: &Examined, id: &str| {
        let p = e.part(id)?;
        let m = p.measures.as_ref();
        Some(json!({
            "status": if p.body.is_some() { "built" } else { "failed" },
            "quantity": p.quantity,
            "volumeMm3": m.map(|m| m.volume_mm3),
            "throughHoles": m.map(|m| m.through_holes),
            "bboxMin": m.map(|m| m.bbox_min),
            "bboxMax": m.map(|m| m.bbox_max),
        }))
    };
    let parts: Vec<Value> = ids
        .into_iter()
        .map(|id| {
            let (p, q) = (part(a.1, id), part(b.1, id));
            let solid = |e: &Examined| e.part(id).and_then(|p| p.body.clone());
            let shape = match (solid(a.1), solid(b.1)) {
                (Some(x), Some(y)) => Some(one_shape(&x, &y)),
                _ => None,
            };
            let same = match (shape, &p, &q) {
                (Some(shape), Some(p), Some(q)) => shape && p["quantity"] == q["quantity"],
                _ => p == q,
            };
            let mut one =
                json!({ "id": id, "same": same, "sameShape": shape, "before": p, "after": q });
            if shape == Some(false) {
                let walls = |e: &Examined| {
                    let m = e.part(id).and_then(|p| p.measures.as_ref());
                    m.map(|m| m.rounds.clone()).unwrap_or_default()
                };
                let moved = rounds_moved(&walls(a.1), &walls(b.1));
                if !moved.is_empty() {
                    one["roundsMoved"] = json!(moved);
                }
            }
            one
        })
        .collect();
    let whole = |e: &Examined| {
        let room = e.room();
        json!({
            "contentHash": e.content_hash,
            "status": e.status(),
            "occurrences": e.placed().len(),
            "size": room.map(|r| plain(r.max - r.min)),
        })
    };
    json!({
        "same": count == 0,
        "changes": all,
        "changesInAll": count,
        "values": values,
        "parts": parts,
        "occurrences": placed(a.1.placed(), b.1.placed()),
        "before": whole(a.1),
        "after": whole(b.1),
    })
}
