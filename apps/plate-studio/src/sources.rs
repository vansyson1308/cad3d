//! Who gave the figures of a declared model, as far as there is something to show for it.
//!
//! Two things count. A change typed on the workbench's own page is seen by the server itself. What a
//! program says of a figure is written down as what it said, in its words, and nothing here or
//! anywhere makes more of it. Without either nobody knows, and that is what is told: never a guess
//! from the value, from who sent it or from what a client calls itself.
//!
//! This stands beside the model and is no part of its content. It goes with the value, which it holds
//! too: another value at the same place, whoever put it there, is one of which nothing is known yet.
//!
//! Of a target there is a word on the whole, as there was at first, and one on each of its places,
//! see [`parametric::places`]. Where any place is told of, the whole record is of the later form and
//! the others are unknown; where none is, as in a project of before, nothing is made up about them.

use std::collections::BTreeMap;

use parametric::expr::Expr;
use parametric::model::{Model, Parameter};
use parametric::places::{self, Arrived, PREFIX};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::claims::{Claim, Claims, Says, Wrong};

/// What a parameter is called in a request and in an answer, before its id.
const GROUP: &str = "parameters.";
/// What the way a tool is to go is called there, and what it is kept as: no parameter has such an id.
/// A place of it is kept in the same way, as its path with a dot before it.
pub const TARGET: &str = parametric::record::TARGET;
pub const KEPT_TARGET: &str = ".target";
/// The places of a target that nobody ever chooses, since the format has one value of each.
const FIXED: [&str; 2] = [".target.law", ".target.turn"];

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
    /// Nobody chose it: it was left out and has its usual value, or the format has only this one.
    Usual {
        of: Value,
        version: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
    },
    /// A program said that it follows from others, each with the value it had then. Where one of
    /// them is another now, nothing is known of it any more.
    Follows {
        from: BTreeMap<String, Value>,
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
    /// Who, by what evidence, and with `whole` when that was noted.
    fn as_told(&self, whole: bool) -> Value {
        let (by, kind) = match self {
            Source::Page { .. } => (json!(By::User), "page"),
            Source::Told { by, .. } => (json!(by), "told"),
            Source::Usual { .. } => (json!("default"), "usual"),
            Source::Follows { .. } => (json!("derived"), "told"),
        };
        let mut evidence = json!({ "kind": kind });
        if let Source::Told { words, .. } | Source::Follows { words, .. } = self {
            evidence["words"] = json!(words);
        }
        let (version, at) = self.noted();
        if whole {
            evidence["version"] = json!(version);
            if let Some(at) = at {
                evidence["at"] = json!(at);
            }
        }
        let mut v = json!({ "by": by, "evidence": evidence });
        if let Source::Follows { from, .. } = self {
            v["from"] = from.keys().map(|id| place(id)).collect();
        }
        v
    }

    fn noted(&self) -> (u64, Option<&String>) {
        let (Source::Page { version, at, .. }
        | Source::Told { version, at, .. }
        | Source::Usual { version, at, .. }
        | Source::Follows { version, at, .. }) = self;
        (*version, at.as_ref())
    }

    /// What is kept of the figures it follows from, by what each is kept as.
    fn follows(&self) -> impl Iterator<Item = (&String, &Value)> {
        let from = match self {
            Source::Follows { from, .. } => Some(from),
            _ => None,
        };
        from.into_iter().flatten()
    }

    /// Whether it is of the value there is at `id` among `all`.
    fn fits(&self, all: &Figures, id: &str) -> bool {
        let (Source::Page { of, .. }
        | Source::Told { of, .. }
        | Source::Usual { of, .. }
        | Source::Follows { of, .. }) = self;
        all.get(id) == Some(of) && self.follows().all(|(id, v)| all.get(id) == Some(v))
    }

    /// Whether only a program that knows of the places of a target can have noted it.
    fn is_later(&self, id: &str) -> bool {
        is_place(id) || matches!(self, Source::Usual { .. } | Source::Follows { .. })
    }
}

/// Whether what is kept as `id` is a place of a target.
fn is_place(id: &str) -> bool {
    id.strip_prefix('.').is_some_and(|p| p.starts_with(PREFIX))
}

/// The place in a request or an answer of what is kept as `id`.
pub fn place(id: &str) -> String {
    match id.strip_prefix('.') {
        Some(path) => path.into(),
        None => format!("{GROUP}{id}"),
    }
}

/// What the place `path` is kept as, whether or not a model has it.
pub fn kept_as(path: &str) -> Option<String> {
    if path == TARGET || path.starts_with(PREFIX) {
        return Some(format!(".{path}"));
    }
    path.strip_prefix(GROUP).map(String::from)
}

/// What makes each figure of a model this one and no other, by what it is kept as.
type Figures = BTreeMap<String, Value>;

/// Those of `m`: what is written there, and in which unit. Not its title, and not what it comes to.
/// Of a target it is its code, and besides each of its places.
fn figures(m: &Model) -> Figures {
    let one = |(id, p): (&String, &Parameter)| {
        let v = json!({ "kind": p.kind.name(), "value": p.value.value() });
        (id.clone(), v)
    };
    let mut all: Figures = m.parameters.iter().map(one).collect();
    if let Some(t) = &m.target {
        let whole = json!({ "kind": TARGET, "value": t.sha256() });
        all.insert(KEPT_TARGET.into(), whole);
        for p in places::of(t) {
            let v = json!({ "kind": p.kind, "value": p.value });
            all.insert(format!(".{}", p.path), v);
        }
    }
    all
}

/// Those of `sources` that are of the values of `m`. One that is another now, or is not there, has
/// none, also where a program that knows nothing of sources wrote it into the file.
pub fn kept(sources: &Sources, m: &Model) -> Sources {
    if sources.is_empty() {
        return Sources::new();
    }
    let there = figures(m);
    let all = sources.iter().filter(|(id, s)| s.fits(&there, id));
    all.map(|(id, s)| (id.clone(), s.clone())).collect()
}

/// Whether `sources` tell of the places of a target, and not of the whole alone.
fn tells_of_places(sources: &Sources) -> bool {
    sources.iter().any(|(id, s)| s.is_later(id))
}

/// Whether a program of round 10 cannot read `sources`.
pub fn is_later(sources: &Sources) -> bool {
    tells_of_places(sources)
}

/// What is known of the figures of `m`, which came as `arrived` in the place of `before`, going by
/// what was `known` of those. A segment that came without an id is called by where it stands, and
/// nothing shows that it is the one that stood there before.
pub fn carried(
    known: &Sources,
    before: Option<&Model>,
    m: &Model,
    arrived: &Arrived,
    version: u64,
) -> Sources {
    let mut out = kept(known, m);
    let code = |m: &Model| m.target.as_ref().map(parametric::target::Target::sha256);
    if m.target.is_none() || before.and_then(code) == code(m) {
        return out;
    }
    let named = |s: &String| format!(".{PREFIX}segments.{s}.");
    let anew: Vec<String> = arrived.by_position.iter().map(named).collect();
    let is_anew = |id: &String| anew.iter().any(|a| id.starts_with(a));
    out.retain(|id, s| !is_anew(id) && !s.follows().any(|f| is_anew(f.0)));
    // A segment that moved to the end follows from the start now, by the rules, and may have been
    // what the start was said to follow from.
    if circle(m, &out).is_some() {
        out.retain(|_, s| s.follows().next().is_none());
    }
    let left_out = arrived.left_out.iter().map(|p| format!(".{p}"));
    let nobody: Vec<String> = left_out.chain(FIXED.map(String::from)).collect();
    usual(&mut out, nobody, m, version);
    out
}

/// The same where `m` begins a project of its own at `version` beside the one `before` is of: what is
/// known goes along with the figures, noted when it was.
pub fn branched(
    known: &Sources,
    before: &Model,
    m: &Model,
    arrived: &Arrived,
    version: u64,
) -> Sources {
    let mut out = carried(known, Some(before), m, arrived, version);
    for s in out.values_mut() {
        let (Source::Page { version: v, .. }
        | Source::Told { version: v, .. }
        | Source::Usual { version: v, .. }
        | Source::Follows { version: v, .. }) = s;
        *v = version;
    }
    out
}

/// Notes in `sources` that nobody chose what `m` has at each of `ids`, where nothing is known of it.
fn usual(sources: &mut Sources, ids: Vec<String>, m: &Model, version: u64) {
    let there = figures(m);
    for id in ids {
        if let Some(of) = there.get(&id).cloned() {
            let at = None;
            let new = Source::Usual { of, version, at };
            sources.entry(id).or_insert(new);
        }
    }
}

/// Notes in `sources` that every value of `m` that is not that of `before` was typed on the page, but
/// for what was left out there.
pub fn typed(sources: &mut Sources, before: &Model, m: &Model, version: u64) {
    typed_where(sources, (before, m), version, |_| true);
}

/// Notes in `sources` that the target of `m` was typed on the page, where it is not that of
/// `before`: the mechanism found for it was not, and its other values are told of otherwise.
pub fn typed_target(sources: &mut Sources, before: &Model, m: &Model, version: u64) {
    typed_where(sources, (before, m), version, |id| id.starts_with('.'));
}

fn typed_where(
    sources: &mut Sources,
    (before, m): (&Model, &Model),
    version: u64,
    of: impl Fn(&str) -> bool,
) {
    let (before, now) = (figures(before), figures(m));
    let new = |(id, v): &(&String, &Value)| before.get(*id) != Some(v) && of(id);
    for (id, v) in now.iter().filter(new) {
        let left_out = matches!(sources.get(id), Some(Source::Usual { .. }));
        if id != KEPT_TARGET && !left_out {
            let (of, at) = (v.clone(), None);
            sources.insert(id.clone(), Source::Page { of, version, at });
        }
    }
    // The whole was typed there only where nothing of it came from elsewhere.
    let Some(t) = m.target.as_ref().filter(|_| of(KEPT_TARGET)) else {
        return;
    };
    let of = now[KEPT_TARGET].clone();
    let ours = |p: &places::Place| match sources.get(&format!(".{}", p.path)) {
        Some(Source::Page { .. } | Source::Usual { .. }) => true,
        None => !p.from.is_empty(),
        _ => false,
    };
    if before.get(KEPT_TARGET) != Some(&of) && places::of(t).iter().all(ours) {
        let at = None;
        sources.insert(KEPT_TARGET.into(), Source::Page { of, version, at });
    }
}

/// Notes in `sources` what a program said of the values of `m`, and gives the figures it was not
/// noted of: what the server saw typed is more than what a program says of the same value. Said
/// again in the same words it stays as it was noted first.
pub fn said(
    sources: &mut Sources,
    claims: Claims,
    m: &Model,
    version: u64,
) -> Result<Vec<String>, Vec<Wrong>> {
    let mut left = Vec::new();
    let there = figures(m);
    for Claim { id, says, words } in claims {
        let Some(of) = there.get(&id).cloned() else {
            continue;
        };
        let at = None;
        let new = match says {
            Says::By(by) => Source::Told {
                by,
                words,
                of,
                version,
                at,
            },
            Says::Usual => Source::Usual { of, version, at },
            Says::From(from) => {
                let one = |p: &String| {
                    let id = kept_as(p)?;
                    let v = there.get(&id)?.clone();
                    Some((id, v))
                };
                Source::Follows {
                    from: from.iter().filter_map(one).collect(),
                    words,
                    of,
                    version,
                    at,
                }
            }
        };
        match sources.get(&id) {
            Some(Source::Page { .. }) => left.push(id),
            Some(old) if old.as_told(false) == new.as_told(false) => {}
            _ => drop(sources.insert(id, new)),
        }
    }
    if tells_of_places(sources) {
        usual(sources, FIXED.map(String::from).into(), m, version);
    }
    match circle(m, sources) {
        None => Ok(left),
        Some(path) => Err(vec![Wrong::new(
            "source_circle",
            &path,
            "Chỗ này rốt cuộc được suy ra từ chính nó.",
            "Khai user hoặc agent cho chỗ thật sự được chọn, rồi suy các chỗ khác từ đó.",
        )]),
    }
}

/// A place that by `sources` and the rules follows from itself.
fn circle(m: &Model, sources: &Sources) -> Option<String> {
    let told = sources.values().any(|s| s.follows().next().is_some());
    let record = told.then(|| record(m, sources))?;
    parametric::record::circle(record["figures"].as_object()?)
}

/// The sources of a proposal as the write at `now` stores them. What was typed on the page is that
/// only where the page applies it too: of anything else nobody knows.
pub fn settled(sources: &Sources, now: &str, by_page: bool) -> Sources {
    let one = |(id, s): (&String, &Source)| {
        let mut s = s.clone();
        match &mut s {
            Source::Page { at: None, .. } if !by_page => return None,
            Source::Page { at, .. }
            | Source::Told { at, .. }
            | Source::Usual { at, .. }
            | Source::Follows { at, .. } => {
                at.get_or_insert_with(|| now.into());
            }
        }
        Some((id.clone(), s))
    };
    sources.iter().filter_map(one).collect()
}

fn unknown() -> Value {
    json!({ "by": "unknown" })
}

/// Who gave the figures of `m` and what is taken for granted of it, as it goes with a yes and into a
/// package, see [`parametric::record`].
pub fn record(m: &Model, sources: &Sources) -> Value {
    let noted = |path: &str| {
        let known = kept_as(path).and_then(|id| sources.get(&id));
        known.map(|s| s.as_told(false))
    };
    match tells_of_places(sources) {
        true => parametric::record::of_places(m, noted),
        false => parametric::record::record(m, |path| noted(path).unwrap_or_else(unknown)),
    }
}

/// Every parameter of `m`, and its target, with how its value is written and who gave it, for an
/// answer. Each place of the target is there too, where they are told of.
pub fn told(m: &Model, sources: &Sources) -> Value {
    let known = |id: &str| sources.get(id).map(|s| s.as_told(true));
    let one = |(id, p): (&String, &Parameter)| {
        let source = known(id).unwrap_or_else(unknown);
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
        (place(id), v)
    };
    let mut out: Map<String, Value> = m.parameters.iter().map(one).collect();
    if let Some(t) = &m.target {
        let source = known(KEPT_TARGET).unwrap_or_else(unknown);
        out.insert(TARGET.into(), json!({ "how": "direct", "source": source }));
        let all = tells_of_places(sources).then(|| places::of(t));
        for p in all.into_iter().flatten() {
            let source = known(&format!(".{}", p.path)).unwrap_or_else(|| match p.from[..] {
                [] => unknown(),
                _ => json!({ "by": "derived", "from": p.from, "evidence": { "kind": "rule" } }),
            });
            out.insert(p.path, json!({ "how": "direct", "source": source }));
        }
    }
    Value::Object(out)
}
