//! What changed between two plates, twice over: the inputs that were changed, and where each hole
//! went because of them.

use serde::{Deserialize, Serialize};

use crate::evaluate::{ARITHMETIC_SLACK, Baseline};
use crate::model::{Cluster, Hole, Plate, PlateSpec, holes, layout_key, length};
use crate::num;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamChange {
    pub path: String,
    pub label: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoleMove {
    pub id: String,
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub dx: f64,
    pub dy: f64,
    pub distance: f64,
    pub shown: String,
    pub d_from: f64,
    pub d_to: f64,
}

/// A cluster's moves in one line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoveGroup {
    pub cluster: Cluster,
    pub moved: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    /// The name of the revision compared with.
    pub base: String,
    pub params: Vec<ParamChange>,
    pub moves: Vec<HoleMove>,
    pub groups: Vec<MoveGroup>,
    /// The holes changed ids or nothing at all: both plates drill alike.
    pub same_layout: bool,
    /// The plate compared with, to draw behind this one.
    pub base_plate: Plate,
    pub base_holes: Vec<Hole>,
}

/// Every input by its path, its name for a reader, and its value as text.
fn inputs(s: &PlateSpec) -> Vec<(String, String, String)> {
    let mm = |v: f64| format!("{} mm", num::dim(v));
    let mut out = vec![
        ("plate.width", "Chiều rộng phôi", mm(s.plate.width)),
        ("plate.height", "Chiều cao phôi", mm(s.plate.height)),
        ("plate.thickness", "Chiều dày phôi", mm(s.plate.thickness)),
    ]
    .into_iter()
    .map(|(p, l, v)| (p.to_string(), l.to_string(), v))
    .collect::<Vec<_>>();
    for (n, c, p) in [("a", "A", &s.a), ("b", "B", &s.b)] {
        out.extend([
            (
                format!("{n}.pitchX"),
                format!("Bước X của {c}"),
                mm(p.pitch_x),
            ),
            (
                format!("{n}.pitchY"),
                format!("Bước Y của {c}"),
                mm(p.pitch_y),
            ),
            (
                format!("{n}.diameter"),
                format!("Đường kính lỗ {c}"),
                format!("Ø{} mm", num::dim(p.diameter)),
            ),
            (
                format!("{n}.centerX"),
                format!("Tâm X của {c}"),
                mm(p.center_x),
            ),
            (
                format!("{n}.centerY"),
                format!("Tâm Y của {c}"),
                mm(p.center_y),
            ),
            (
                format!("{n}.rotation"),
                format!("Hướng của {c}"),
                format!("{}°", p.rotation),
            ),
        ]);
    }
    let r = &s.rules;
    let source = if r.source.trim().is_empty() {
        "chưa ghi".to_string()
    } else {
        r.source.clone()
    };
    out.extend([
        (
            "rules.minHoleGap".into(),
            "Tối thiểu giữa hai lỗ".into(),
            mm(r.min_hole_gap),
        ),
        (
            "rules.minEdgeGap".into(),
            "Tối thiểu tới mép".into(),
            mm(r.min_edge_gap),
        ),
        ("rules.source".into(), "Nguồn quy tắc".into(), source),
        (
            "rules.sample".into(),
            "Ngưỡng minh họa".into(),
            if r.sample { "có" } else { "không" }.into(),
        ),
    ]);
    out
}

/// What the input at `path` is called, or the path itself where it names none.
pub fn label(path: &str) -> String {
    inputs(&crate::model::sample_spec())
        .into_iter()
        .find(|(p, _, _)| p == path)
        .map_or_else(|| path.to_string(), |(_, label, _)| label)
}

/// The inputs that differ between two plates.
pub fn changed_inputs(from: &PlateSpec, to: &PlateSpec) -> Vec<ParamChange> {
    inputs(from)
        .into_iter()
        .zip(inputs(to))
        .filter(|(a, b)| a.2 != b.2)
        .map(|((path, label, from), (_, _, to))| ParamChange {
            path,
            label,
            from,
            to,
        })
        .collect()
}

fn group(cluster: Cluster, moves: &[&HoleMove]) -> MoveGroup {
    let n = moves.len();
    let c = cluster.name();
    if n == 0 {
        return MoveGroup {
            cluster,
            moved: 0,
            text: format!("Lỗ {c} giữ nguyên vị trí"),
        };
    }
    let first = moves[0].distance;
    let far = moves.iter().map(|m| m.distance).fold(0.0, f64::max);
    let text = if moves.iter().all(|m| (m.distance - first).abs() < 1e-6) {
        format!("{} lỗ {c} dịch {} mm", num::count(n), num::length(first))
    } else {
        format!(
            "{} lỗ {c} đổi vị trí, xa nhất {} mm",
            num::count(n),
            num::length(far)
        )
    };
    MoveGroup {
        cluster,
        moved: n,
        text,
    }
}

/// `now` against `base`. A hole is followed by its id, so a turned device shows where each of its
/// own bolts went.
pub fn diff(base: &Baseline, now: &PlateSpec) -> Diff {
    let moves: Vec<HoleMove> = holes(&base.spec)
        .into_iter()
        .zip(holes(now))
        .filter_map(|(a, b)| {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let distance = length(dx, dy);
            let moved = distance > ARITHMETIC_SLACK;
            (moved || (a.d - b.d).abs() > ARITHMETIC_SLACK).then(|| HoleMove {
                id: b.id,
                from: [a.x, a.y],
                to: [b.x, b.y],
                dx,
                dy,
                distance: if moved { distance } else { 0.0 },
                shown: num::length(if moved { distance } else { 0.0 }),
                d_from: a.d,
                d_to: b.d,
            })
        })
        .collect();
    let groups = [Cluster::A, Cluster::B]
        .into_iter()
        .map(|c| {
            let own: Vec<&HoleMove> = moves
                .iter()
                .filter(|m| m.id.starts_with(c.name()) && m.distance > 0.0)
                .collect();
            group(c, &own)
        })
        .collect();
    Diff {
        base: base.label.clone(),
        params: changed_inputs(&base.spec, now),
        groups,
        moves,
        same_layout: layout_key(&base.spec) == layout_key(now),
        base_plate: base.spec.plate.clone(),
        base_holes: holes(&base.spec),
    }
}
