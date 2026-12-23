//! The alternatives the user allows: a short, finite list, each reviewed whole. Nothing here moves
//! a hole to make a figure pass, and nothing claims to be the best plate there is.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::diff::{ParamChange, changed_inputs};
use crate::evaluate::{Tightest, domain, plate_for_edges, review};
use crate::model::{Hole, Locks, PlateSpec, content_hash, layout_key};
use crate::num;

/// An alternative that meets every rule and touches nothing locked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub label: String,
    pub spec: PlateSpec,
    pub content_hash: String,
    pub holes: Vec<Hole>,
    pub changes: Vec<ParamChange>,
    pub tightest: Option<Tightest>,
    /// The least material over its limit, in mm.
    pub surplus: f64,
    /// What the app has not looked at and this change puts in question.
    pub unchecked: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rejected {
    pub label: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Search {
    /// Every alternative tried, the rejected among them.
    pub tried: usize,
    pub options: Vec<Candidate>,
    pub rejected: Vec<Rejected>,
    pub explanation: String,
}

/// A part of a plate that the program leaves alone unless the user says otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hold {
    /// The shop's rules. Always held.
    Rules,
    APattern,
    /// B's pitches, diameter and centre.
    BPattern,
    BRotation,
    /// The plate's thickness. Always held.
    Thickness,
    /// The plate's width and height.
    PlateSize,
}

impl Hold {
    pub fn words(self) -> &'static str {
        match self {
            Hold::Rules => "quy tắc xưởng",
            Hold::APattern => "bộ lỗ A",
            Hold::BPattern => "bước, tâm và đường kính lỗ B",
            Hold::BRotation => "hướng của B",
            Hold::Thickness => "chiều dày phôi",
            Hold::PlateSize => "kích thước phôi",
        }
    }
}

/// Everything held that `candidate` changes in `base`.
pub fn held(base: &PlateSpec, candidate: &PlateSpec, locks: &Locks) -> Vec<Hold> {
    let mut b = candidate.b.clone();
    b.rotation = base.b.rotation;
    let (was, is) = (&base.plate, &candidate.plate);
    [
        (Hold::Rules, base.rules != candidate.rules),
        (Hold::APattern, locks.a_pattern && base.a != candidate.a),
        (Hold::BPattern, locks.b_pattern && base.b != b),
        (
            Hold::BRotation,
            locks.b_rotation && base.b.rotation != candidate.b.rotation,
        ),
        (Hold::Thickness, was.thickness != is.thickness),
        (
            Hold::PlateSize,
            locks.plate_size && (was.width, was.height) != (is.width, is.height),
        ),
    ]
    .into_iter()
    .filter_map(|(hold, broken)| broken.then_some(hold))
    .collect()
}

fn turn_label(by: u16) -> &'static str {
    match by {
        90 => "Xoay B 90° ngược chiều kim đồng hồ",
        _ => "Xoay B 90° thuận chiều kim đồng hồ",
    }
}

/// The alternatives the locks leave open, unreviewed.
fn proposals(base: &PlateSpec, locks: &Locks) -> Vec<(String, String, PlateSpec)> {
    let mut turns = vec![(String::new(), String::new(), base.clone())];
    if !locks.b_rotation {
        for by in [90u16, 270] {
            let mut s = base.clone();
            s.b.rotation = (s.b.rotation + by) % 360;
            turns.push((format!("b-turn-{by}"), turn_label(by).to_string(), s));
        }
    }
    let mut out = Vec::new();
    for (id, label, spec) in turns {
        if !id.is_empty() {
            out.push((id.clone(), label.clone(), spec.clone()));
        }
        if locks.plate_size {
            continue;
        }
        let (width, height) = plate_for_edges(&spec);
        if (width, height) == (spec.plate.width, spec.plate.height) {
            continue;
        }
        let grown = format!("phôi {} × {} mm", num::dim(width), num::dim(height));
        let mut s = spec;
        s.plate.width = width;
        s.plate.height = height;
        out.push(if id.is_empty() {
            ("plate".into(), format!("Mở {grown}"), s)
        } else {
            (format!("{id}+plate"), format!("{label}, mở {grown}"), s)
        });
    }
    out
}

fn list(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_string(),
        [head @ .., last] => format!("{} và {last}", head.join(", ")),
    }
}

/// Reviews every alternative the locks leave open to `base`, and ranks those that pass by how few
/// inputs they change, then by how much material they leave over the rules.
pub fn search(base: &PlateSpec, locks: &Locks) -> Search {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut options = Vec::new();
    let mut rejected = Vec::new();
    let proposals = proposals(base, locks);
    let tried = proposals.len();
    for (id, label, spec) in proposals {
        let mut refuse = |reason: String| {
            rejected.push(Rejected {
                label: label.clone(),
                reason,
            });
        };
        // Every alternative passes through here, whatever made it.
        if let Some(what) = held(base, &spec, locks).first() {
            refuse(format!("đổi {}, đang khóa", what.words()));
            continue;
        }
        if let Some(first) = seen.get(&layout_key(&spec)) {
            refuse(format!("cho cùng mặt bằng lỗ với “{first}”"));
            continue;
        }
        seen.insert(layout_key(&spec), label.clone());
        let e = review(&spec);
        if !e.passes() {
            let n = e.blocking().count();
            refuse(match e.tightest() {
                Some(t) if e.input_ok => {
                    format!("còn {n} chỗ chưa đạt, sát nhất {} mm", t.shown)
                }
                _ if spec.plate.width.max(spec.plate.height) > domain::PLATE.1 => {
                    "phôi vượt miền kích thước ứng dụng hỗ trợ".to_string()
                }
                _ => "kích thước ngoài miền hỗ trợ".to_string(),
            });
            continue;
        }
        let mut unchecked = Vec::new();
        if spec.b.rotation != base.b.rotation {
            unchecked.push(
                "Hướng cổng nối, đường dây, chiều lắp và khoảng thao tác của thiết bị B".into(),
            );
        }
        if spec.plate != base.plate {
            unchecked.push("Chỗ trống quanh tấm trong cụm máy và khối lượng tấm".into());
        }
        unchecked.push("Đầu bulông, ren, dung sai, tải và vật liệu".into());
        options.push(Candidate {
            id,
            label,
            content_hash: content_hash(&spec),
            changes: changed_inputs(base, &spec),
            surplus: e.least_surplus(),
            tightest: e.tightest().cloned(),
            holes: e.holes,
            spec,
            unchecked,
        });
    }
    options.sort_by(|a: &Candidate, b| {
        (a.changes.len().cmp(&b.changes.len()))
            .then(b.surplus.total_cmp(&a.surplus))
            .then(a.id.cmp(&b.id))
    });
    let mut held = Vec::new();
    for (locked, what) in [
        (locks.a_pattern, "bộ lỗ A"),
        (locks.b_pattern, "bước lỗ B"),
        (locks.b_rotation, "hướng B"),
        (locks.plate_size, "kích thước phôi"),
    ] {
        if locked {
            held.push(what);
        }
    }
    let held = list(&held);
    let explanation = if tried == 0 && locks.b_rotation && locks.plate_size {
        format!(
            "Không có phương án trong phạm vi đã thử: {held} đều đang khóa. Ứng dụng không tự dịch lỗ và không tự nới ngưỡng."
        )
    } else if tried == 0 {
        format!(
            "Không có phương án trong phạm vi đã thử: mở phôi không giúp gì cho lỗi hiện tại, còn {held} đang khóa."
        )
    } else if options.is_empty() {
        format!(
            "Đã thử {tried} phương án trong phạm vi được phép, không phương án nào đạt mọi quy tắc. Đang khóa: {held}."
        )
    } else {
        format!(
            "Đã thử {tried} phương án trong phạm vi được phép, {} phương án đạt. Có thể còn cách khác ngoài phạm vi này.",
            options.len()
        )
    };
    Search {
        tried,
        options,
        rejected,
        explanation,
    }
}
