//! As much of JSON Schema as the files in docs use.

use parametric::model::is_id;
use serde_json::{Value, json};

/// Whether `v` is as `s` describes. It knows the words this schema uses and no others, so that a
/// word nobody looks at cannot stand in it.
pub fn fits(root: &Value, s: &Value, v: &Value) -> bool {
    let s = s.as_object().expect("a schema");
    let size = |n: &Value| n.as_u64().expect("a size") as usize;
    s.iter().all(|(word, of)| match word.as_str() {
        "$schema" | "$id" | "$defs" | "title" | "description" => true,
        "$ref" => {
            let at = of.as_str().expect("a reference").trim_start_matches('#');
            fits(root, root.pointer(at).expect("it is there"), v)
        }
        "type" => match of.as_str().expect("one type") {
            "object" => v.is_object(),
            "array" => v.is_array(),
            "string" => v.is_string(),
            "number" => v.is_number(),
            "integer" => v.is_i64() || v.is_u64(),
            "boolean" => v.is_boolean(),
            "null" => v.is_null(),
            other => panic!("type {other}"),
        },
        "const" => v == of,
        "enum" => of.as_array().expect("a list").contains(v),
        "oneOf" => {
            let all = of.as_array().expect("a list").iter();
            all.filter(|s| fits(root, s, v)).count() == 1
        }
        "required" => v.as_object().is_none_or(|o| {
            let mut names = of.as_array().expect("a list").iter();
            names.all(|n| o.contains_key(n.as_str().expect("a name")))
        }),
        "properties" => v.as_object().is_none_or(|o| {
            let of = of.as_object().expect("fields");
            o.iter()
                .all(|(k, v)| of.get(k).is_none_or(|s| fits(root, s, v)))
        }),
        "additionalProperties" => v.as_object().is_none_or(|o| {
            let known = s.get("properties").and_then(Value::as_object);
            let mut other = o
                .iter()
                .filter(|(k, _)| known.is_none_or(|p| !p.contains_key(*k)));
            match of {
                Value::Bool(may) => *may || other.next().is_none(),
                each => other.all(|(_, v)| fits(root, each, v)),
            }
        }),
        "propertyNames" => v
            .as_object()
            .is_none_or(|o| o.keys().all(|k| fits(root, of, &json!(k)))),
        "minProperties" => v.as_object().is_none_or(|o| o.len() >= size(of)),
        "maxProperties" => v.as_object().is_none_or(|o| o.len() <= size(of)),
        "items" => v
            .as_array()
            .is_none_or(|a| a.iter().all(|v| fits(root, of, v))),
        "minItems" => v.as_array().is_none_or(|a| a.len() >= size(of)),
        "maxItems" => v.as_array().is_none_or(|a| a.len() <= size(of)),
        "uniqueItems" => v
            .as_array()
            .is_none_or(|a| (0..a.len()).all(|k| !a[..k].contains(&a[k]))),
        "pattern" => {
            let sum = |t: &str| {
                let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
                t.len() == 64 && t.bytes().all(hex)
            };
            // A placed part, or one copy of a pattern of them.
            let placed = |t: &str| match t.split_once('.') {
                Some((id, n)) => {
                    let digits = n.bytes().all(|b| b.is_ascii_digit());
                    is_id(id) && (1..=5).contains(&n.len()) && digits
                }
                None => is_id(t),
            };
            let code = |t: &str| {
                let low = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
                is_id(t) && t.starts_with(|c: char| c.is_ascii_lowercase()) && t.bytes().all(low)
            };
            match of.as_str().expect("a pattern") {
                "^[A-Za-z][A-Za-z0-9_-]{0,39}$" => v.as_str().is_none_or(is_id),
                r"^[A-Za-z][A-Za-z0-9_-]{0,39}(\.[0-9]{1,5})?$" => v.as_str().is_none_or(placed),
                "^[0-9a-f]{64}$" => v.as_str().is_none_or(sum),
                r"^[a-z][a-z0-9_]{0,39}$" => v.as_str().is_none_or(code),
                other => panic!("pattern {other}"),
            }
        }
        "maxLength" => v.as_str().is_none_or(|t| t.chars().count() <= size(of)),
        "minimum" => v
            .as_f64()
            .is_none_or(|n| n >= of.as_f64().expect("a bound")),
        "maximum" => v
            .as_f64()
            .is_none_or(|n| n <= of.as_f64().expect("a bound")),
        "exclusiveMaximum" => v.as_f64().is_none_or(|n| n < of.as_f64().expect("a bound")),
        "exclusiveMinimum" => v.as_f64().is_none_or(|n| n > of.as_f64().expect("a bound")),
        other => panic!("the schema says {other}, which nothing here looks at"),
    })
}
