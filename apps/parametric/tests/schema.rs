//! docs/parametric-model.v1.schema.json, which others write models by, held to what reads them here.
//! Both are asked of the same models, sound ones and ones broken in one place each, and have to agree.

mod common;

use parametric::expr::OPERATORS;
use parametric::model::{self, Model, is_id};
use parametric::motion;
use parametric::requirements;
use parametric::resolve::resolve;
use serde_json::{Map, Value, json};

fn schema() -> Value {
    let at = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/parametric-model.v1.schema.json"
    );
    serde_json::from_str(&std::fs::read_to_string(at).expect("the schema")).expect("JSON")
}

/// Whether `v` is as `s` describes. It knows the words this schema uses and no others, so that a
/// word nobody looks at cannot stand in it.
fn fits(root: &Value, s: &Value, v: &Value) -> bool {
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
            assert_eq!(of, "^[A-Za-z][A-Za-z0-9_-]{0,39}$");
            v.as_str().is_none_or(is_id)
        }
        "maxLength" => v.as_str().is_none_or(|t| t.chars().count() <= size(of)),
        "minimum" => v
            .as_f64()
            .is_none_or(|n| n >= of.as_f64().expect("a bound")),
        "maximum" => v
            .as_f64()
            .is_none_or(|n| n <= of.as_f64().expect("a bound")),
        "exclusiveMinimum" => v.as_f64().is_none_or(|n| n > of.as_f64().expect("a bound")),
        other => panic!("the schema says {other}, which nothing here looks at"),
    })
}

/// A model with every form there is in it, for the shape and not for the shape it makes.
fn all_forms() -> Value {
    json!({
        "schema": "hsa.parametric-model/v1",
        "parameters": {
            "a": { "title": "A", "kind": "length", "value": { "add": [{ "mm": 4 }, { "param": "b" }] }, "min": 0, "max": 100.5 },
            "b": { "kind": "length", "value": 6 },
            "w": { "kind": "angle", "value": { "neg": { "deg": 30 } } },
        },
        "parts": {
            "p": {
                "title": "Chi tiết",
                "density": 7.85,
                "profiles": {
                    "s": {
                        "title": "S",
                        "plane": { "origin": [0, 0, 1], "normal": [0, 0, 1], "x": [1, 0, 0] },
                        "loops": {
                            "o": { "path": { "start": [10, 0], "segments": [
                                { "arc": { "center": [0, 0], "turn": 180 } },
                                { "arc": { "through": [-9, -5], "to": [0, -12] } },
                                { "line": [10, 0] },
                            ] } },
                            "h": { "circle": { "center": [0, 0], "diameter": { "param": "a" } } },
                        },
                    },
                    "t": { "loops": { "o": { "polygon": [[20, 0], [30, 0], [30, { "sqrt": [16] }]] } } },
                },
                "features": {
                    "e": { "op": "extrude", "title": "E", "profile": "s", "from": -1, "to": 5 },
                    "r": { "op": "revolve", "profile": "t", "axis": { "origin": [0, 0], "direction": [0, 1] }, "angle": 180 },
                    "u": { "op": "union", "of": ["e", "r"] },
                    "c": { "op": "cut", "from": "u", "tools": ["q"] },
                    "q": { "op": "circular_pattern", "of": "r", "axis": { "origin": [0, 0, 0], "direction": [0, 0, 1] }, "count": 6, "step": 60, "start": { "param": "w" }, "skip": [2] },
                },
                "body": "c",
            },
        },
        "occurrences": {
            "one": { "title": "Một", "part": "p", "place": [
                { "rotate": { "axis": [0, 0, 1], "angle": 90, "through": [1, 2, 3] } },
                { "translate": [10, 0, 0] },
            ] },
            "many": { "part": "p", "pattern": { "axis": { "direction": [0, 0, 1] }, "count": 3, "step": 120, "start": 5, "skip": [1] } },
        },
        "requirements": {
            "schema": "hsa.requirements/v1",
            "holes": {
                "h": {
                    "title": "Lỗ", "part": "p", "feature": "q", "kind": "blind_hole", "required": false,
                    "count": 5, "diameter": { "param": "a" }, "at": [[25, 0, 0]], "axis": [0, 0, 1],
                    "tolerance": 0.001, "edge": 2,
                },
                "s": { "part": "p", "kind": "slot", "diameter": 6, "length": 16, "through": false, "at": [[0, 0, 0]] },
            },
            "walls": { "w": { "title": "Thành", "part": "p", "least": 2, "required": false } },
        },
    })
}

/// The same with every form a mechanism is written in. Nothing here could move so.
fn all_forms_of_motion() -> Value {
    json!({
        "schema": "hsa.motion/v1",
        "title": "Cơ cấu",
        "ground": ["one", "many.2"],
        "joints": {
            "f": { "type": "fixed", "title": "F", "base": { "on": "one" }, "moving": { "on": "many.2" } },
            "r": {
                "type": "revolute", "title": "R",
                "base": { "on": "one", "origin": [1, 2, 3], "axis": [0, 0, 1], "x": [0, 1, 0] },
                "moving": { "on": "many.3" },
                "min": { "neg": [{ "deg": 5 }] }, "max": { "param": "w" },
            },
            "t": { "type": "prismatic", "title": "T", "base": { "on": "one" }, "moving": { "on": "many.3" }, "min": -5, "max": 5 },
            "s": { "type": "pin_in_slot", "title": "S", "pin": { "on": "one" }, "slot": { "on": "many.3" }, "min": 1, "max": { "param": "b" } },
        },
        "driver": { "joint": "r", "from": 0, "to": { "deg": 90 }, "speed": 30 },
        "probes": {
            "a": { "title": "A", "on": "many.3", "point": [0, { "param": "b" }, 0], "in": "one" },
            "b": { "on": "one" },
        },
        "contacts": {
            "c": {
                "title": "C", "between": ["one", "many.3"], "depth": 0.01,
                "region": { "on": "one", "origin": [0, 0, 1], "axis": [0, 0, 1], "radius": 3, "from": -1, "to": { "mm": 4 } },
            },
            "d": { "between": ["many.2", "many.3"], "region": { "on": "many.2", "radius": 3, "from": 0, "to": 4 } },
        },
    })
}

fn with_motion(motion: Value) -> Value {
    let mut m = all_forms();
    m["motion"] = motion;
    m
}

/// `v` with one thing wrong or merely other, in every place of it, each with where that is.
fn broken(v: &Value, path: &str, out: &mut Vec<(String, Value)>) {
    let others = [
        Value::Null,
        json!(true),
        json!("chữ"),
        json!(-3),
        json!(2.5),
        json!([]),
        json!({}),
        json!([1, 2]),
        json!([1, 2, 3]),
        json!({ "param": "a" }),
        json!({ "add": [1] }),
        json!({ "mm": "4" }),
        json!({ "power": [1, 2] }),
    ];
    for o in others.iter().filter(|o| *o != v) {
        out.push((format!("{path} = {o}"), o.clone()));
    }
    let mut within = |k: String, one: &Value, put: &dyn Fn(Option<Value>) -> Value| {
        out.push((format!("{path}/{k} left out"), put(None)));
        let mut inner = Vec::new();
        broken(one, &format!("{path}/{k}"), &mut inner);
        out.extend(inner.into_iter().map(|(at, v)| (at, put(Some(v)))));
    };
    match v {
        Value::Object(o) => {
            for (k, one) in o {
                within(k.clone(), one, &|v| {
                    let mut o = o.clone();
                    match v {
                        Some(v) => drop(o.insert(k.clone(), v)),
                        None => drop(o.remove(k)),
                    }
                    Value::Object(o)
                });
            }
            let mut o: Map<String, Value> = o.clone();
            o.insert("không có".into(), json!(1));
            out.push((format!("{path}/không có"), Value::Object(o)));
        }
        Value::Array(a) => {
            for (k, one) in a.iter().enumerate() {
                within(k.to_string(), one, &|v| {
                    let mut a = a.clone();
                    match v {
                        Some(v) => a[k] = v,
                        None => drop(a.remove(k)),
                    }
                    Value::Array(a)
                });
            }
        }
        _ => {}
    }
}

#[test]
fn it_takes_and_refuses_the_same_models_as_the_program() {
    let s = schema();
    for (name, m) in [
        ("every form", all_forms()),
        (
            "the stand",
            common::json_of(include_str!("fixtures/stand-r1.json")),
        ),
        (
            "the lever",
            common::json_of(include_str!("fixtures/lever.json")),
        ),
        (
            "the two slides",
            common::json_of(include_str!("fixtures/two-slides.json")),
        ),
        ("every form of motion", with_motion(all_forms_of_motion())),
        ("no motion", with_motion(Value::Null)),
    ] {
        assert!(fits(&s, &s, &m), "{name}");
        let read = Model::read(&m).unwrap_or_else(|p| panic!("{name}: {p:?}"));
        assert!(
            fits(&s, &s, &read.value()),
            "{name}, as the program writes it"
        );
    }
    let mut all = Vec::new();
    broken(&all_forms(), "", &mut all);
    let mut motions = Vec::new();
    broken(&all_forms_of_motion(), "/motion", &mut motions);
    all.extend(motions.into_iter().map(|(at, v)| (at, with_motion(v))));
    let (mut taken, mut refused) = (0, 0);
    for (at, v) in &all {
        // Whether an id that is named is there, the schema cannot say. One that could not be an id at
        // all it refuses, and the program does when it looks for it.
        let read = Model::read(v);
        let by_schema = fits(&s, &s, v);
        let by_program = match &read {
            Ok(_) if by_schema => true,
            Ok(m) => resolve(m).is_ok(),
            Err(_) => false,
        };
        assert_eq!(by_schema, by_program, "{at}: {read:?}");
        if by_schema { taken += 1 } else { refused += 1 }
    }
    // Neither says the same to everything.
    assert!(taken > 400 && refused > 3000, "{taken} {refused}");
}

#[test]
fn it_has_the_operators_and_the_limits_of_the_program() {
    let s = schema();
    let at = |p: &str| s.pointer(p).unwrap_or_else(|| panic!("{p}")).clone();
    for (path, most) in [
        (
            "/properties/parameters/maxProperties",
            model::MAX_PARAMETERS,
        ),
        ("/properties/parts/maxProperties", model::MAX_PARTS),
        (
            "/properties/occurrences/maxProperties",
            model::MAX_OCCURRENCES,
        ),
        (
            "/$defs/part/properties/profiles/maxProperties",
            model::MAX_PROFILES,
        ),
        (
            "/$defs/part/properties/features/maxProperties",
            model::MAX_FEATURES,
        ),
        (
            "/$defs/profile/properties/loops/maxProperties",
            model::MAX_LOOPS,
        ),
        (
            "/$defs/loop/oneOf/1/properties/polygon/maxItems",
            model::MAX_SEGMENTS,
        ),
        (
            "/$defs/occurrence/properties/place/maxItems",
            model::MAX_MOVES,
        ),
        ("/$defs/features/maxItems", model::MAX_FEATURES),
        ("/$defs/motion/properties/ground/maxItems", model::MAX_NAMED),
        (
            "/$defs/motion/properties/joints/maxProperties",
            motion::MAX_JOINTS,
        ),
        (
            "/$defs/motion/properties/probes/maxProperties",
            motion::MAX_PROBES,
        ),
        (
            "/$defs/motion/properties/contacts/maxProperties",
            motion::MAX_CONTACTS,
        ),
        (
            "/$defs/requirements/properties/holes/maxProperties",
            requirements::MAX_HOLES,
        ),
        (
            "/$defs/requirements/properties/walls/maxProperties",
            requirements::MAX_WALLS,
        ),
        (
            "/$defs/holeRule/oneOf/0/properties/at/maxItems",
            requirements::MAX_AT,
        ),
        (
            "/$defs/holeRule/oneOf/1/properties/at/maxItems",
            requirements::MAX_AT,
        ),
    ] {
        assert_eq!(at(path), json!(most), "{path}");
    }
    assert_eq!(at("/$id"), model::SCHEMA);
    let of = at("/$defs/motion/properties/schema/const");
    assert_eq!(of, motion::SCHEMA);
    assert_eq!(
        at("/$defs/requirements/properties/schema/const"),
        requirements::SCHEMA
    );
    let forms = at("/$defs/expression/oneOf");
    let forms = forms.as_array().expect("a list");
    let named: Vec<&str> = forms
        .iter()
        .filter_map(|f| f["required"][0].as_str())
        .collect();
    let due: Vec<&str> = ["mm", "deg", "param"]
        .into_iter()
        .chain(OPERATORS.iter().map(|o| o.0))
        .collect();
    assert_eq!(named, due);
    for (name, _, least, most, says) in OPERATORS {
        let f = forms
            .iter()
            .find(|f| f["required"][0] == name)
            .expect("one");
        let f = &f["properties"][name];
        assert_eq!(f["description"], says, "{name}");
        let list = if least == 1 { &f["oneOf"][0] } else { f };
        assert_eq!(
            (&list["minItems"], &list["maxItems"]),
            (&json!(least), &json!(most)),
            "{name}"
        );
    }
}
