//! Changing a model by places and values, all at once or not at all. A place that is there is
//! replaced, a member may be added to an object that is there, and `null` takes a member away. The
//! model that comes out is read as strictly as any other.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::model::Model;
use crate::problem::Problem;

/// What to change, by its place: `parameters.N.value`, `parts.bracket.features.holed`.
pub type Set = BTreeMap<String, Value>;

/// The most places of one change.
pub const MAX_EDITS: usize = 200;

fn missing(path: &str, reason: String, remedy: &str) -> Box<Problem> {
    Box::new(Problem::new("edit_path_missing", path, reason, remedy))
}

fn members(v: &Value) -> String {
    let all: Vec<&str> = v
        .as_object()
        .map(|o| o.keys().map(String::as_str).take(40).collect())
        .unwrap_or_default();
    if all.is_empty() {
        "Ở đó không có mục nào.".into()
    } else {
        format!("Ở đó có: {}.", all.join(", "))
    }
}

/// Puts `to` at `path` of `v`.
fn put(v: &mut Value, path: &str, to: &Value) -> Result<(), Box<Problem>> {
    let steps: Vec<&str> = path.split('.').collect();
    let (last, way) = steps.split_last().expect("a split gives one piece");
    let mut here = v;
    for (k, step) in way.iter().enumerate() {
        let there = match here {
            Value::Array(a) => match step.parse::<usize>().ok().filter(|n| *n < a.len()) {
                Some(n) => &mut a[n],
                None => return Err(no_item(path, a.len())),
            },
            other => {
                let known = members(other);
                match other.as_object_mut().and_then(|o| o.get_mut(*step)) {
                    Some(v) => v,
                    None => {
                        let m = format!("Không có “{}” trong mô hình.", steps[..=k].join("."));
                        let fix = format!(
                            "{known} Muốn thêm cả nhóm thì gửi đối tượng đầy đủ ở cấp trên."
                        );
                        return Err(missing(path, m, &fix));
                    }
                }
            }
        };
        here = there;
    }
    match here {
        Value::Array(a) => {
            let len = a.len();
            match last.parse::<usize>().ok().and_then(|n| a.get_mut(n)) {
                Some(_) if to.is_null() => Err(missing(
                    path,
                    "Không bỏ lẻ một phần tử của danh sách.".into(),
                    "Gửi lại cả danh sách.",
                )),
                Some(old) => {
                    *old = to.clone();
                    Ok(())
                }
                None => Err(no_item(path, len)),
            }
        }
        Value::Object(o) if to.is_null() => match o.remove(*last) {
            Some(_) => Ok(()),
            None => {
                let m = format!("Không có “{path}” để xóa.");
                Err(missing(path, m, &members(here)))
            }
        },
        Value::Object(o) => {
            o.insert((*last).into(), to.clone());
            Ok(())
        }
        _ => {
            let m = format!("“{}” là một giá trị, không có mục con.", way.join("."));
            Err(missing(path, m, "Đặt giá trị mới cho chính nó."))
        }
    }
}

fn no_item(path: &str, len: usize) -> Box<Problem> {
    let m = format!("Danh sách ở đây có {len} phần tử, đánh số từ 0.");
    missing(path, m, "Sửa số thứ tự, hoặc gửi lại cả danh sách.")
}

/// `m` with every place of `set` as it says, or all that is wrong with that.
pub fn edited(m: &Model, set: &Set) -> Result<Model, Vec<Problem>> {
    written(m, set).and_then(|v| Model::read(&v))
}

/// The same as it was written, before anything that was left out is filled in.
pub fn written(m: &Model, set: &Set) -> Result<Value, Vec<Problem>> {
    if set.len() > MAX_EDITS {
        let why = format!("Một đề xuất sửa {} chỗ, tối đa {MAX_EDITS}.", set.len());
        let fix = "Gộp thành đối tượng lớn hơn, ví dụ thay cả feature.";
        return Err(vec![Problem::new("limit_exceeded", "", why, fix)]);
    }
    let mut problems = Vec::new();
    for path in set.keys() {
        let within = |p: &&String| path.starts_with(&format!("{p}."));
        if let Some(over) = set.keys().find(within) {
            let why = format!("“{path}” nằm trong “{over}”, cả hai cùng bị sửa.");
            let fix = "Chỉ gửi một trong hai: giá trị của chỗ lớn hơn đã gồm chỗ nhỏ.";
            problems.push(Problem::new("edit_overlaps", path, why, fix));
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut v = m.value();
    for (path, to) in set {
        if let Err(p) = put(&mut v, path, to) {
            problems.push(*p);
        }
    }
    if problems.is_empty() {
        Ok(v)
    } else {
        Err(problems)
    }
}
