//! What the tests share: the stand of three parts, and its figures worked out from the text of the
//! task alone.
#![allow(dead_code)]

pub mod clock;
pub mod json_schema;
pub mod round10;

use std::collections::BTreeMap;
use std::f64::consts::PI;

use parametric::edit::{Set, edited};
use parametric::model::Model;
use parametric::review::{Examined, examine};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

pub fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

pub fn model(v: &Value) -> Model {
    Model::read(v).unwrap_or_else(|p| panic!("{p:#?}"))
}

pub fn stand() -> Model {
    model(&json_of(include_str!("../fixtures/stand-r1.json")))
}

pub fn set(all: &[(&str, Value)]) -> Set {
    all.iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

/// The stand with other figures, by one change.
pub fn stand_of(n: u32, x: f64, d: f64, first: f64) -> Model {
    let to = set(&[
        ("parameters.N.value", json!(n)),
        ("parameters.x.value", json!(x)),
        ("parameters.D.value", json!(d)),
        ("parameters.first.value", json!(first)),
    ]);
    edited(&stand(), &to).unwrap_or_else(|p| panic!("{p:#?}"))
}

pub fn made(m: &Model) -> Examined {
    examine(&Ctx::new(), m).unwrap()
}

/// What each part of the stand must hold, mm³.
pub fn volumes(n: u32, d: f64) -> BTreeMap<&'static str, f64> {
    let holes = PI * ((d / 2.0).powi(2) + f64::from(n) * 4.2 * 4.2);
    BTreeMap::from([
        ("bracket", (14800.0 - 72.0 - holes) * 8.0),
        ("flange", (PI * 38.0 * 38.0 - holes) * 6.0),
        ("sleeve", PI * (16.0 - 4.0) * 14.0),
    ])
}

/// Where hole number `k`, from 1, of the stand is.
pub fn hole(n: u32, x: f64, first: f64, k: u32) -> [f64; 2] {
    let a = (first + 360.0 / f64::from(n) * f64::from(k - 1)).to_radians();
    [x + 29.0 * a.cos(), 3.0 + 29.0 * a.sin()]
}

pub fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}, off by {}", a - b);
}

pub fn codes(p: &[parametric::problem::Problem]) -> Vec<(&'static str, &str)> {
    p.iter().map(|p| (p.code, p.path.as_str())).collect()
}

/// `v` with `to` at the dotted place `path`; null takes it away.
pub fn put(v: &mut Value, path: &str, to: &Value) {
    let (over, last) = path.rsplit_once('.').unwrap_or(("", path));
    let at = if over.is_empty() {
        String::new()
    } else {
        format!("/{}", over.replace('.', "/"))
    };
    match v.pointer_mut(&at).expect("it is there") {
        Value::Object(o) if to.is_null() => {
            o.remove(last).expect("it was there");
        }
        Value::Object(o) => {
            o.insert(last.into(), to.clone());
        }
        Value::Array(a) => a[last.parse::<usize>().expect("a place")] = to.clone(),
        _ => panic!("{path}"),
    }
}
