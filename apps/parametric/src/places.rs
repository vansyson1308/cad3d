//! The places of a target that may each have been given by another: the user gives a few strokes, a
//! program the angles, the lifts between them and the way back. A segment is told by its id, which
//! stays with it when others come before it or go.
//!
//! What a target of [`crate::target`] says of itself is told here too: a place that cannot be other
//! than it is, once the ones it follows from are given, needs nobody who chose it. Nothing of who
//! gave anything is known here.

use serde_json::{Value, json};

use crate::expr::number;
use crate::target::{Kind, LAW, Segment, TOLERANCES, TURN, Target, USUAL_LEVELS};

/// What the path of every one of them begins with.
pub const PREFIX: &str = "target.";

/// One place, with what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// Such as `target.segments.net_AB.xy`.
    pub path: String,
    /// What sort of figure it is.
    pub kind: &'static str,
    pub value: Value,
    /// The places it follows from, where the format leaves no choice once they are given.
    pub from: Vec<String>,
}

fn at_start(field: &str) -> String {
    format!("{PREFIX}start.{field}")
}

fn at_segment(id: &str, field: &str) -> String {
    format!("{PREFIX}segments.{id}.{field}")
}

fn at_level(name: &str) -> String {
    format!("{PREFIX}levels.{name}")
}

/// Every place of `t`, in the order of its way.
///
/// `from` is by these rules and no others. A lift, a lowering and a dwell stay in place: their xy is
/// that of the end before. A travel and a dwell keep their height: their z is that of the end before.
/// A stroke and a lowering end at the drawing level. The last segment ends where the turn began, a
/// whole turn later.
pub fn of(t: &Target) -> Vec<Place> {
    let one = |path: String, kind, value, from| Place {
        path,
        kind,
        value,
        from,
    };
    let given = Vec::new;
    let xy = |p: [f64; 3]| json!([number(p[0]), number(p[1])]);
    let first = t.segments[0].start;
    let mut out = vec![
        one(at_start("angle"), "angle", number(t.phase), given()),
        one(at_start("xy"), "xy", xy(first), given()),
        one(at_start("z"), "z", number(first[2]), given()),
    ];
    let before = |k: usize, field: &str| match k.checked_sub(1) {
        Some(k) => at_segment(&t.segments[k].id, field),
        None => at_start(field),
    };
    let last = t.segments.len() - 1;
    for (k, s) in t.segments.iter().enumerate() {
        let Segment { id, kind, .. } = s;
        let ends = |field: &str| (k == last).then(|| vec![at_start(field)]);
        let stays = matches!(kind, Kind::Lift | Kind::Lower | Kind::Dwell);
        let of_xy = ends("xy").or_else(|| stays.then(|| vec![before(k, "xy")]));
        let of_z = ends("z").or_else(|| match kind {
            Kind::Draw | Kind::Lower => Some(vec![at_level("drawing")]),
            Kind::Travel | Kind::Dwell => Some(vec![before(k, "z")]),
            Kind::Lift => None,
        });
        out.extend([
            one(
                at_segment(id, "kind"),
                "segmentKind",
                json!(kind.name()),
                given(),
            ),
            one(
                at_segment(id, "xy"),
                "xy",
                xy(s.at),
                of_xy.unwrap_or_default(),
            ),
            one(
                at_segment(id, "z"),
                "z",
                number(s.at[2]),
                of_z.unwrap_or_default(),
            ),
            one(
                at_segment(id, "to"),
                "angle",
                number(s.to),
                ends("angle").unwrap_or_default(),
            ),
        ]);
    }
    for (name, v) in [("drawing", t.drawing), ("clear", t.clear)] {
        out.push(one(at_level(name), "z", number(v), given()));
    }
    for ((name, _), v) in TOLERANCES.iter().zip(t.tolerance.all()) {
        let path = format!("{PREFIX}tolerance.{name}");
        out.push(one(path, "length", number(v), given()));
    }
    out.push(one(format!("{PREFIX}law"), "law", json!(LAW), given()));
    out.push(one(format!("{PREFIX}turn"), "turn", json!(TURN), given()));
    out
}

/// What stands at `path` where nobody chose it: the value CAD3D takes for one that is left out, or
/// the only one the format has.
pub fn usual(path: &str) -> Option<Value> {
    let rest = path.strip_prefix(PREFIX)?;
    let named = |all: &[(&str, f64)], name: &str| {
        let found = all.iter().find(|t| t.0 == name)?;
        Some(number(found.1))
    };
    match rest.split_once('.') {
        None if rest == "law" => Some(json!(LAW)),
        None if rest == "turn" => Some(json!(TURN)),
        Some(("levels", name)) => named(&USUAL_LEVELS, name),
        Some(("tolerance", name)) => named(&TOLERANCES, name),
        _ => None,
    }
}

/// How a target came in: what it left to be filled in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrived {
    /// The places that were not written, so that they have their usual value.
    pub left_out: Vec<String>,
    /// The ids of the segments that were sent without one and are called by where they stand.
    pub by_position: Vec<String>,
}

/// What `t`, read of `sent`, was sent without.
pub fn arrived(sent: &Value, t: &Target) -> Arrived {
    let there = |group: &str, name: &str| sent[group].get(name).is_some();
    let of = |group: &'static str, all: &[(&str, f64)]| -> Vec<String> {
        let gone = all.iter().filter(|(name, _)| !there(group, name));
        gone.map(|(name, _)| format!("{PREFIX}{group}.{name}"))
            .collect()
    };
    let mut left_out = of("levels", &USUAL_LEVELS);
    left_out.extend(of("tolerance", &TOLERANCES));
    let unnamed = |k: &usize| sent["segments"][*k].get("id").is_none();
    let all = 0..t.segments.len();
    Arrived {
        left_out,
        by_position: all
            .filter(unnamed)
            .map(|k| t.segments[k].id.clone())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_strokes() -> Value {
        let text = include_str!("../tests/fixtures/round10/two-strokes.target.json");
        serde_json::from_str(text).unwrap()
    }

    fn at<'a>(all: &'a [Place], path: &str) -> &'a Place {
        all.iter().find(|p| p.path == path).expect(path)
    }

    #[test]
    fn what_the_format_leaves_no_choice_of_follows_from_what_was_given() {
        let t = Target::alone(&two_strokes()).unwrap();
        let all = of(&t);
        assert_eq!(all.len(), 3 + 4 * 10 + 2 + 6 + 2);
        let from = |path: &str| at(&all, path).from.clone();
        assert_eq!(at(&all, "target.segments.net_AB.xy").value, json!([-2, 2]));
        assert_eq!(from("target.segments.net_AB.xy"), Vec::<String>::new());
        assert_eq!(from("target.segments.net_AB.z"), ["target.levels.drawing"]);
        assert_eq!(from("target.segments.ha_A.xy"), ["target.start.xy"]);
        assert_eq!(
            from("target.segments.nhac_C.xy"),
            ["target.segments.net_BC.xy"]
        );
        // How high it is lifted is chosen, and the travel after it goes at that height.
        assert_eq!(from("target.segments.nhac_C.z"), Vec::<String>::new());
        assert_eq!(
            from("target.segments.sang_D.z"),
            ["target.segments.nhac_C.z"]
        );
        assert_eq!(from("target.segments.sang_D.xy"), Vec::<String>::new());
        for (field, start) in [("to", "angle"), ("xy", "xy"), ("z", "z")] {
            let is = from(&format!("target.segments.dung_A.{field}"));
            assert_eq!(is, [format!("target.start.{start}")]);
        }
        // Each that follows is what it follows from, but for the turn between the two angles.
        for p in all.iter().filter(|p| !p.from.is_empty()) {
            assert_eq!(p.from.len(), 1);
            let of = at(&all, &p.from[0]);
            match p.kind {
                "angle" => assert_eq!(p.value, json!(360 + of.value.as_i64().unwrap())),
                _ => assert_eq!(p.value, of.value, "{}", p.path),
            }
        }
    }

    #[test]
    fn what_was_left_out_is_told_from_what_was_written() {
        let mut v = two_strokes();
        let t = Target::alone(&v).unwrap();
        assert_eq!(arrived(&v, &t), Arrived::default());
        v["levels"] = json!({ "clear": 2 });
        v.as_object_mut().unwrap().remove("tolerance");
        v["segments"][3].as_object_mut().unwrap().remove("id");
        let t = Target::alone(&v).unwrap();
        let is = arrived(&v, &t);
        assert_eq!(is.by_position, ["s4"]);
        assert_eq!(is.left_out.len(), 7);
        assert_eq!(is.left_out[0], "target.levels.drawing");
        let all = of(&t);
        for p in &is.left_out {
            assert_eq!(Some(&at(&all, p).value), usual(p).as_ref(), "{p}");
        }
        assert_eq!(usual("target.segments.levels.to"), None);
        assert_eq!(usual("target.start.z"), None);
    }
}
