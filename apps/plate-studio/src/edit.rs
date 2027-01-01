//! Changes asked for by name, such as `b.pitchX` to 66, by a program other than the page. The page
//! sends the whole draft it holds; a program that sends only what it means to change cannot put
//! back by accident a figure it read earlier.

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::num;

/// What to change: each a path such as `plate.width` or `locks.bRotation` and its new value.
pub type Set = BTreeMap<String, Value>;

/// Every path of `v`, `v` being an object of objects and plain values.
fn paths(v: &Value, at: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                let path = if at.is_empty() {
                    k.clone()
                } else {
                    format!("{at}.{k}")
                };
                paths(v, &path, out);
            }
        }
        _ => out.push(at.into()),
    }
}

/// `spec` and `locks` with `set` done to them, or every path of it that cannot be. A lock's path
/// begins with `locks.`.
pub fn edited<S, L>(spec: &S, locks: &L, set: &Set) -> Result<(S, L), String>
where
    S: Serialize + DeserializeOwned,
    L: Serialize + DeserializeOwned,
{
    let mut whole = serde_json::to_value(spec).expect("a project's figures are JSON");
    whole["locks"] = serde_json::to_value(locks).expect("locks are JSON");
    let mut known = Vec::new();
    paths(&whole, "", &mut known);
    let unknown: Vec<&str> = set
        .keys()
        .filter(|k| !known.contains(k))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "Không có số liệu tên {}. Các tên dùng được: {}.",
            unknown.join(", "),
            known.join(", ")
        ));
    }
    for (path, value) in set {
        let place = whole
            .pointer_mut(&format!("/{}", path.replace('.', "/")))
            .expect("a known path");
        let alike = matches!(
            (&*place, value),
            (Value::Number(_), Value::Number(_))
                | (Value::Bool(_), Value::Bool(_))
                | (Value::String(_), Value::String(_))
        );
        if !alike {
            return Err(format!("Giá trị {value} không dùng được cho {path}."));
        }
        *place = value.clone();
    }
    let locks = whole["locks"].take();
    whole
        .as_object_mut()
        .expect("a project's figures are an object")
        .remove("locks");
    let read = |e: serde_json::Error| format!("Giá trị không dùng được: {e}.");
    Ok((
        serde_json::from_value(whole).map_err(read)?,
        serde_json::from_value(locks).map_err(read)?,
    ))
}

/// `set` in words, for the list of changes, each path by what `label` calls it.
pub fn told(set: &Set, label: impl Fn(&str) -> String) -> String {
    let all: Vec<String> = set
        .iter()
        .map(|(k, v)| match v {
            Value::String(s) => format!("{} = “{s}”", label(k)),
            v => match v.as_f64() {
                Some(n) => format!("{} = {}", label(k), num::dim(n)),
                None => format!("{} = {v}", label(k)),
            },
        })
        .collect();
    all.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Locks, sample_spec};
    use serde_json::json;

    fn set(v: Value) -> Set {
        serde_json::from_value(v).expect("a set")
    }

    #[test]
    fn only_what_is_named_changes() {
        let (spec, locks) = (sample_spec(), Locks::default());
        let (s, l) = edited(
            &spec,
            &locks,
            &set(json!({ "b.pitchX": 66, "b.rotation": 90, "locks.bRotation": false })),
        )
        .expect("known paths");
        let mut want = spec.clone();
        want.b.pitch_x = 66.0;
        want.b.rotation = 90;
        assert_eq!(s, want);
        assert_eq!(
            l,
            Locks {
                b_rotation: false,
                ..locks.clone()
            }
        );
        assert_eq!(
            edited(&spec, &locks, &Set::new()).expect("nothing"),
            (spec, locks)
        );
    }

    #[test]
    fn a_path_or_a_value_that_does_not_fit_is_refused_and_named() {
        let (spec, locks) = (sample_spec(), Locks::default());
        for (bad, named) in [
            (json!({ "b.pitch": 66 }), "b.pitch"),
            (json!({ "plate": 66 }), "plate"),
            (json!({ "b.pitchX": "66" }), "b.pitchX"),
            (json!({ "b.rotation": 0.5 }), "0.5"),
            (json!({ "b.pitchX": null }), "b.pitchX"),
            (json!({ "/b/pitchX": 1 }), "/b/pitchX"),
        ] {
            let e = edited(&spec, &locks, &set(bad)).expect_err("refused");
            assert!(e.contains(named), "{e}");
        }
    }
}
