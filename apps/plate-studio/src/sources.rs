//! Who gave the figures of a declared model, as far as there is something to show for it.
//!
//! Two things count. A change typed on the workbench's own page is seen by the server itself. What a
//! program says of a figure is written down as what it said, in its words, and nothing here or
//! anywhere makes more of it. Without either nobody knows, and that is what is told: never a guess
//! from the value, from who sent it or from what a client calls itself.
//!
//! This stands beside the model and is no part of its content. It goes with the value, which it holds
//! too: another value at the same place, whoever put it there, is one of which nothing is known yet.

use std::collections::BTreeMap;

use parametric::expr::Expr;
use parametric::model::{Model, Parameter};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::project::one_line;

/// What a parameter is called in a request and in an answer, before its id.
const GROUP: &str = "parameters.";
/// How long the words of a program may be, in characters.
pub const MAX_WORDS: usize = 200;

/// Whom a program names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    User,
    Agent,
}

/// What there is to show for who gave one figure. `of` is the very value, see [`value`], so that it
/// is never told of another. `version` is the project's that brought it, `at` when that was; of a
/// proposal nobody applied yet there is no `at`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Source {
    /// Typed on the workbench's page, in a session of its own: by the user, as far as a page can
    /// tell, see [`crate::approve`].
    Page {
        of: Value,
        version: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
    },
    /// A program said so.
    Told {
        by: By,
        words: String,
        of: Value,
        version: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
    },
}

/// The sources that are known, each by the id of its parameter. One that is not here is unknown.
pub type Sources = BTreeMap<String, Source>;

impl Source {
    fn told(&self) -> Value {
        let by = match self {
            Source::Page { .. } => By::User,
            Source::Told { by, .. } => *by,
        };
        let mut evidence = json!(self);
        if let Some(o) = evidence.as_object_mut() {
            o.remove("by");
            o.remove("of");
        }
        json!({ "by": by, "evidence": evidence })
    }

    /// The same for a record that is held to others: who and by what evidence, not when it was noted.
    fn recorded(&self) -> Value {
        let mut v = self.told();
        if let Some(o) = v["evidence"].as_object_mut() {
            o.retain(|k, _| k == "kind" || k == "words");
        }
        v
    }

    /// Whether it is of the value that `m` has at `id`.
    fn fits(&self, m: &Model, id: &str) -> bool {
        let (Source::Page { of, .. } | Source::Told { of, .. }) = self;
        value(m, id).as_ref() == Some(of)
    }
}

/// What makes the value of the parameter `id` this one and no other: what is written there, and in
/// which unit. Not its title, and not what it comes to.
fn value(m: &Model, id: &str) -> Option<Value> {
    let p = m.parameters.get(id)?;
    Some(json!({ "kind": p.kind.name(), "value": p.value.value() }))
}

/// Those of `sources` that are of the values of `m`. One that is another now, or is not there, has
/// none, also where a program that knows nothing of sources wrote it into the file.
pub fn kept(sources: &Sources, m: &Model) -> Sources {
    let all = sources.iter().filter(|(id, s)| s.fits(m, id));
    all.map(|(id, s)| (id.clone(), s.clone())).collect()
}

/// Notes in `sources` that every value of `m` that is not that of `before` was typed on the page.
pub fn typed(sources: &mut Sources, before: &Model, m: &Model, version: u64) {
    for id in m.parameters.keys() {
        let Some(of) = value(m, id).filter(|v| value(before, id).as_ref() != Some(v)) else {
            continue;
        };
        let at = None;
        sources.insert(id.clone(), Source::Page { of, version, at });
    }
}

/// Notes in `sources` what a program said of the values of `m`, and gives the parameters it was not
/// noted of: what the server saw typed is more than what a program says of the same value. Said
/// again in the same words it stays as it was noted first.
pub fn said(
    sources: &mut Sources,
    claims: Vec<(String, By, String)>,
    m: &Model,
    version: u64,
) -> Vec<String> {
    let mut left = Vec::new();
    for (id, by, words) in claims {
        let Some(of) = value(m, &id) else { continue };
        match sources.get(&id) {
            Some(Source::Page { .. }) => left.push(id),
            Some(Source::Told {
                by: b, words: w, ..
            }) if (*b, w) == (by, &words) => {}
            _ => {
                let new = Source::Told {
                    by,
                    words,
                    of,
                    version,
                    at: None,
                };
                sources.insert(id, new);
            }
        }
    }
    left
}

/// The sources of a proposal as the write at `now` stores them. What was typed on the page is that
/// only where the page applies it too: of anything else nobody knows.
pub fn settled(sources: &Sources, now: &str, by_page: bool) -> Sources {
    let one = |(id, s): (&String, &Source)| {
        let mut s = s.clone();
        match &mut s {
            Source::Page { at: None, .. } if !by_page => return None,
            Source::Page { at, .. } | Source::Told { at, .. } => {
                at.get_or_insert_with(|| now.into());
            }
        }
        Some((id.clone(), s))
    };
    sources.iter().filter_map(one).collect()
}

/// One thing that is wrong with what a program says of a source.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Wrong {
    pub code: &'static str,
    /// Where in the request.
    pub path: String,
    pub reason: String,
    pub remedy: &'static str,
}

impl Wrong {
    pub fn message(&self) -> String {
        format!("{}: {} {}", self.path, self.reason, self.remedy)
    }
}

/// Who gave which figure of `m` as a program `said` it, by path, each `{by, evidence}` with the
/// evidence in words; or all that is wrong with it. Every other sort of evidence is the server's own
/// to note.
pub fn claims(
    said: &BTreeMap<String, Value>,
    m: &Model,
) -> Result<Vec<(String, By, String)>, Vec<Wrong>> {
    let mut wrong = Vec::new();
    let mut out = Vec::new();
    for (path, v) in said {
        let mut no = |code, reason: String, remedy| {
            wrong.push(Wrong {
                code,
                path: format!("sources.{path}"),
                reason,
                remedy,
            });
        };
        let id = path.strip_prefix(GROUP);
        let Some(id) = id.filter(|id| m.parameters.contains_key(*id)) else {
            no(
                "no_such_parameter",
                format!("Không có tham số nào ở “{}”.", one_line(path)),
                "Chỉ khai nguồn cho tham số có trong mô hình, dạng parameters.ID.",
            );
            continue;
        };
        let by = v.get("by").map(By::deserialize);
        let Some(Ok(by)) = by else {
            no(
                "bad_source",
                "“by” phải là user hoặc agent.".into(),
                "Không rõ ai đưa ra thì bỏ hẳn dòng này: để trống nghĩa là chưa rõ.",
            );
            continue;
        };
        let strange = v.as_object().into_iter().flatten();
        let strange = strange
            .map(|(k, _)| k)
            .find(|k| *k != "by" && *k != "evidence");
        if let Some(k) = strange {
            no(
                "bad_source",
                format!("Không có trường “{}”.", one_line(k)),
                "Mỗi dòng chỉ có by và evidence.",
            );
            continue;
        }
        let words = match v.get("evidence") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => one_line(s),
            Some(_) => {
                no(
                    "bad_source",
                    "“evidence” phải là lời, không phải thứ khác.".into(),
                    "Viết bằng lời người dùng đã nói số này ở đâu. Chứng cứ gõ trên trang chỉ máy chủ tự ghi.",
                );
                continue;
            }
        };
        let long = words.chars().count();
        if long == 0 {
            no(
                "evidence_required",
                "Khai nguồn mà không có chứng cứ.".into(),
                "Ghi bằng lời vào evidence số này được đưa ra ở đâu, hoặc bỏ dòng này: để trống nghĩa là chưa rõ.",
            );
        } else if long > MAX_WORDS {
            no(
                "evidence_too_long",
                format!("Chứng cứ dài {long} ký tự, tối đa {MAX_WORDS}."),
                "Rút lại còn chỗ đã đưa ra số này.",
            );
        } else {
            out.push((id.to_string(), by, words));
        }
    }
    if wrong.is_empty() {
        Ok(out)
    } else {
        Err(wrong)
    }
}

/// Who gave the figures of `m` and what is taken for granted of it, as it goes with a yes and into a
/// package, see [`parametric::record`].
pub fn record(m: &Model, sources: &Sources) -> Value {
    parametric::record::record(m, |path| {
        let known = path.strip_prefix(GROUP).and_then(|id| sources.get(id));
        known.map_or(json!({ "by": "unknown" }), Source::recorded)
    })
}

/// Every parameter of `m` with how its value is written and who gave it, for an answer.
pub fn told(m: &Model, sources: &Sources) -> Value {
    let one = |(id, p): (&String, &Parameter)| {
        let source = sources
            .get(id)
            .map_or(json!({ "by": "unknown" }), Source::told);
        let v = match &p.value {
            Expr::Number(_) | Expr::Mm(_) | Expr::Deg(_) => {
                json!({ "how": "direct", "source": source })
            }
            e @ (Expr::Param(_) | Expr::Of(..)) => {
                let mut uses = Vec::new();
                e.parameters(&mut uses);
                uses.sort_unstable();
                uses.dedup();
                json!({ "how": "expression", "uses": uses, "source": source })
            }
        };
        (format!("{GROUP}{id}"), v)
    };
    Value::Object(m.parameters.iter().map(one).collect())
}
