//! What two models differ in: what each says, and what comes of it.

use lightdock::step;
use serde_json::{Map, Value, json};
use springrep::topo::Brep;

use crate::expr::OPERATORS;
use crate::model::Model;
use crate::problem::object;
use crate::review::{Examined, plain};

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

/// What of the models differs, and of what comes of them: parameters worked out, parts, and how
/// many stand where. A part is the same where its solid is one shape and as many stand somewhere;
/// `sameShape` tells of the solid alone, and is null where one side has none.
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
            json!({ "id": id, "same": same, "sameShape": shape, "before": p, "after": q })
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
        "before": whole(a.1),
        "after": whole(b.1),
    })
}
