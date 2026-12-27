//! Where the tool of a mechanism ends, how big that end is, and what of the mechanism stands beside
//! the surface it works on: measured on the solids, in the axes the target is in. The way of a tool
//! is the way of one point. What it leaves is as wide as what is there about that point.

use serde_json::{Value, json};
use springrep::ctx::{self, Ctx};
use springrep::geom::{Curve, Surface};
use springrep::math::Vec3;
use springrep::topo::{Brep, FaceId};

use crate::build::{Canceled, moved};
use crate::expr::said;
use crate::openings::SAME;
use crate::review::Examined;
use crate::scope::{Net, figure};

/// A flat round face, or a flat one of another outline.
struct End {
    /// Out of the solid.
    way: Vec3,
    /// How wide it is and how far its middle is from the point, mm. None where it is not round.
    round: Option<(f64, f64)>,
}

/// The flat face of `b` that the point `p` lies on, where `on` is the face nearest `p`. None where
/// there is none, or `p` is on an edge between two.
fn flat_end(b: &Brep, p: Vec3, on: FaceId) -> Option<End> {
    let mut found = Vec::new();
    for f in b.face_ids() {
        let face = b.face(f);
        let Surface::Plane(s) = &face.surface else {
            continue;
        };
        if (p - s.frame.origin).dot(s.frame.z).abs() > SAME {
            continue;
        }
        let edges = face.loops.iter().flat_map(|l| &b.lp(*l).coedges);
        let curves: Vec<Option<&Curve>> = edges
            .map(|c| b.edge(b.coedge(*c).edge).curve.as_ref())
            .collect();
        let round = match curves.split_first() {
            Some((Some(Curve::Circle(k)), rest)) => rest
                .iter()
                .all(|c| {
                    matches!(c, Some(Curve::Circle(o)) if (o.radius - k.radius).abs() <= SAME
                        && (o.frame.origin - k.frame.origin).norm() <= SAME)
                })
                .then(|| (2.0 * k.radius, (k.frame.origin - p).norm())),
            _ => None,
        };
        if round.is_some_and(|(wide, off)| off > wide / 2.0 + SAME) {
            continue;
        }
        let way = if face.reversed { -s.frame.z } else { s.frame.z };
        found.push((f, End { way, round }));
    }
    // In the plane of a face that is not round the point may still be beside it.
    found.retain(|(f, end)| end.round.is_some() || *f == on);
    let sure: Vec<usize> = (0..found.len())
        .filter(|k| found[*k].1.round.is_some())
        .collect();
    match (sure.as_slice(), found.len()) {
        ([one], _) => Some(found.swap_remove(*one).1),
        ([], 1) => found.pop().map(|f| f.1),
        _ => None,
    }
}

/// How the tool of `e` ends and what stands beside where it works. None without a target.
pub fn setting(ctx: &Ctx, e: &Examined) -> Result<Option<Value>, Canceled> {
    let m = &e.model;
    let (Some(t), Some(motion)) = (&m.target, &m.motion) else {
        return Ok(None);
    };
    let Some(net) = Net::of(motion) else {
        return Ok(None);
    };
    let placed = |id: &str| e.placed().iter().find(|p| p.id == id);
    let point = e
        .study
        .as_ref()
        .and_then(|s| s.plan.watched.iter().find(|w| w.id == t.tool));
    let (Some(point), Some(frame)) = (point, placed(&t.frame)) else {
        return Ok(None);
    };
    let on = &e.placed()[point.body];
    let back = frame.to.inverse();
    let p = point.point;
    let mut end = json!({
        "probe": t.tool, "part": on.id, "frame": t.frame,
        "pointInPart": p.to_array().map(figure), "offSolidMm": null, "face": null,
    });
    let mut says = Vec::new();
    if let Some(body) = e.part(&on.part).and_then(|q| q.body.as_ref()) {
        let near = match ctx::measure::face_at(ctx, body, p) {
            Ok(near) => near,
            Err(springrep::Error::Canceled) => return Err(Canceled),
            Err(_) => None,
        };
        end["offSolidMm"] = json!(near.map(|n| figure(n.1)));
        let nearest = near.filter(|n| n.1 <= SAME).map(|n| n.0);
        if let Some(f) = nearest.and_then(|f| flat_end(body, p, f)) {
            let way = back.vector(on.to.vector(f.way));
            end["face"] = json!({
                "kind": "plane",
                "outwardInFrame": way.to_array().map(figure),
                "outline": if f.round.is_some() { "circle" } else { "other" },
                "diameterMm": f.round.map(|r| figure(r.0)),
                "middleOffMm": f.round.map(|r| figure(r.1)),
            });
            if let Some((wide, off)) = f.round {
                let whose = if off <= SAME {
                    "tâm của mặt đó".to_string()
                } else {
                    format!("điểm cách tâm của mặt đó {} mm", said(off))
                };
                says.push(format!(
                    "Đầu công tác tận cùng bằng một mặt tròn phẳng Ø{} mm. Đường đi được tính cho {whose}, nên vết thật rộng bằng mặt đó hoặc bằng cái gắn vào đấy.",
                    said(wide)
                ));
            }
        }
    }
    if end["face"].is_null() {
        says.push(format!(
            "Không nhận ra mặt đầu nào ở điểm “{}”, nên chưa biết vết của đầu công tác rộng bao nhiêu.",
            t.tool
        ));
    }

    let mut standing = Vec::new();
    let mut lowest = f64::INFINITY;
    for q in e.placed().iter().filter(|q| net.stands(&q.id)) {
        let Some(there) = e.there(q) else { continue };
        let body = moved(&there, &back);
        match ctx::measure::bbox(ctx, &body) {
            Ok(b) => {
                lowest = lowest.min(b.min.z);
                standing.push(json!({
                    "part": q.id, "min": b.min.to_array().map(figure), "max": b.max.to_array().map(figure),
                }));
            }
            Err(springrep::Error::Canceled) => return Err(Canceled),
            Err(_) => {}
        }
    }
    let under = lowest.is_finite().then(|| figure(lowest - t.drawing));
    if let Some(under) = under {
        let where_is = if under.abs() <= SAME {
            "ngang với mức vẽ".to_string()
        } else if under > 0.0 {
            format!("cao hơn mức vẽ {} mm", said(under))
        } else {
            format!("thấp hơn mức vẽ {} mm", said(-under))
        };
        says.push(format!(
            "Mặt làm việc là mặt phẳng Z = {} trong hệ trục của “{}”. Mặt dưới cùng của phần đứng yên {where_is}. Mặt làm việc chưa có trong mô hình, nên phép quét không soát nó.",
            said(t.drawing),
            t.frame
        ));
    }
    Ok(Some(json!({
        "toolEnd": end,
        "workSurface": { "z": t.drawing, "inModel": false, "standingBottomOverItMm": under },
        "standing": standing,
        "says": says,
    })))
}
