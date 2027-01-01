//! The tools. Every one asks the workbench; what is done here is only to say it briefly and in
//! one shape, so that nothing about a plate is worked out twice.

use std::collections::BTreeMap;
use std::sync::Arc;

use plate_studio::model::sha256_hex;
use plate_studio::package::verify;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::JsonObject;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use springrep::ctx::Ctx;

use crate::exports;
use crate::link::{Caller, Trouble, start_command};
use crate::server::{Answer, Cad, Told, WRITERS};

/// Figures by name. The names are the paths of the draft, such as `b.pitchX`.
type Set = BTreeMap<String, Value>;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Open {
    /// The project's id, such as p-0123456789ab, or its exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    /// The project's name, at most 80 characters.
    #[schemars(length(min = 1, max = 80))]
    name: String,
    /// Figures to start with, by path, e.g. {"plate.width": 120, "a.pitchX": 80}. Those left out
    /// take the values of a plain starting plate. The paths: plate.width|height|thickness,
    /// a|b.pitchX|pitchY|diameter|centerX|centerY|rotation (0 or 90), rules.minHoleGap|minEdgeGap,
    /// rules.source (text: who gave the rules), rules.sample (true while the rules are only an
    /// illustration).
    #[serde(default)]
    #[schemars(length(max = 64))]
    set: Set,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Held {
    /// The shop's rules. Always held.
    Rules,
    /// All of pattern A.
    APattern,
    /// B's pitches, diameter and centre.
    BPattern,
    BRotation,
    /// The plate's thickness. Always held.
    Thickness,
    /// The plate's width and height.
    PlateSize,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Propose {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The version you last read.
    version: u64,
    /// The figures to change, by path, e.g. {"b.pitchX": 66}. Paths as in cad_create_plate.
    /// Everything else stays as it is.
    #[serde(default)]
    #[schemars(length(max = 64))]
    set: Set,
    /// Go back to this saved revision (e.g. "R1") before `set` is done. What is held stays as it
    /// is in the draft, so putting back something held needs `unlock` too.
    #[serde(default)]
    from_revision: Option<String>,
    /// Held parts that this change touches and the user has allowed it to touch, by asking for
    /// this change or by saying so when you asked. It is listed in the project's changes. The
    /// lock itself stays as it is.
    #[serde(default)]
    #[schemars(length(max = 6))]
    unlock: Vec<Held>,
    /// A note kept with the next revision, at most 600 characters.
    #[serde(default)]
    note: Option<String>,
    /// A few words for the list of changes, in the user's language: what this change is for.
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Apply {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The proposal's id, such as q-0123456789abcdef.
    proposal: String,
    /// The proposal's baseVersion.
    version: u64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The version you last read.
    version: u64,
    /// Go forward again instead of back.
    #[serde(default)]
    redo: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evaluate {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// A saved revision such as "R2". Without it or a proposal, the draft.
    #[serde(default)]
    revision: Option<String>,
    /// A proposal's id.
    #[serde(default)]
    proposal: Option<String>,
    /// Also build the solid, measure it, write it as STEP, read that back and measure it again.
    #[serde(default)]
    measure: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compare {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The older revision, such as "R1".
    from: String,
    /// The newer revision. Without it, the draft.
    #[serde(default)]
    to: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Search {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// Try B turned by a quarter turn. Without it, as the draft's lock says.
    #[serde(default)]
    may_turn_b: Option<bool>,
    /// Try a larger plate. Without it, as the draft's lock says.
    #[serde(default)]
    may_resize_plate: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveRevision {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The version you last read.
    version: u64,
    /// The revision's name, not used before in this project.
    #[schemars(length(min = 1, max = 80))]
    name: String,
    /// The draft's contentHash as you last read it, so that what is saved is what was reviewed.
    #[schemars(regex(pattern = "^[0-9a-f]{64}$"))]
    content_hash: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Export {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The saved revision to pack, such as "R2". A draft is never packed; `draft` says why not.
    revision: String,
    /// That revision's contentHash, so that what is packed is what was reviewed.
    #[schemars(regex(pattern = "^[0-9a-f]{64}$"))]
    content_hash: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preview {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// A saved revision such as "R2". Without it or a proposal, the draft.
    #[serde(default)]
    revision: Option<String>,
    /// A proposal's id: what the plate would be.
    #[serde(default)]
    proposal: Option<String>,
    /// One picture for each, at most six. Without any, top and iso.
    #[serde(default)]
    #[schemars(length(max = 6))]
    views: Vec<ViewName>,
    /// Cut the plate across an axis and look at the cut face.
    #[serde(default)]
    section: Option<Section>,
    /// Pixels across, 480 to 2000; 1000 without it.
    #[serde(default)]
    #[schemars(range(min = 480, max = 2000))]
    width: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViewName {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    Iso,
    IsoBack,
    IsoBelow,
}

const VIEWS: [&str; 9] = [
    "front",
    "back",
    "left",
    "right",
    "top",
    "bottom",
    "iso",
    "iso_back",
    "iso_below",
];

#[derive(Clone, Copy, Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// The axis the cutting plane is square to.
    pub axis: AxisName,
    /// Where the plane crosses that axis, mm.
    pub at: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AxisName {
    X,
    Y,
    Z,
}

/// The shape of an answer: its fields, each with its kind of JSON value and what it says. A field
/// of the kind `?` is left out where there is nothing to say.
fn shape(fields: &[(&str, &str, &str)]) -> Arc<JsonObject> {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for (name, kind, says) in fields {
        let given = kind.trim_end_matches('?');
        if given == *kind {
            required.push(json!(name));
        }
        let mut one = Map::new();
        let kinds: Vec<&str> = given.split('|').collect();
        let kinds = if let [k] = kinds[..] {
            json!(k)
        } else {
            json!(kinds)
        };
        one.insert("type".into(), kinds);
        one.insert("description".into(), json!(says));
        properties.insert((*name).into(), Value::Object(one));
    }
    let mut out = Map::new();
    out.insert("type".into(), json!("object"));
    out.insert("properties".into(), Value::Object(properties));
    out.insert("required".into(), Value::Array(required));
    Arc::new(out)
}

type Field = (&'static str, &'static str, &'static str);

/// What an answer with a whole project holds.
const PROJECT: [Field; 13] = [
    ("project", "string", "The project's id."),
    ("name", "string", "Its name."),
    (
        "version",
        "integer",
        "Counts its writes. Every change needs the latest.",
    ),
    ("savedAt", "string", "When it was last written, UTC."),
    (
        "draft",
        "object",
        "The figures being worked on (spec), what is held (locks) and the revision they go on from (parent).",
    ),
    ("contentHash", "string", "The code of the draft's figures."),
    ("status", "string", STATUS),
    ("evaluation", "object", "The review of the draft."),
    ("revisions", "array", "Saved revisions, which never change."),
    (
        "undo",
        "array",
        "The steps that can be taken back, the last one last.",
    ),
    ("redo", "array", "The steps that can be done again."),
    (
        "recentChanges",
        "array",
        "Who changed what, the latest last.",
    ),
    ("exports", "array", "The packages last made."),
];

const STATUS: &str =
    "meetsRules, breaksRules, noShape (the holes make no sound solid) or badFigures.";

fn and(more: &[Field]) -> Arc<JsonObject> {
    let all: Vec<Field> = more.iter().chain(&PROJECT).copied().collect();
    shape(&all)
}

/// The id of the project called `text`, or `text` itself where it is an id.
fn id_of(c: &Caller, text: &str) -> Result<String, Trouble> {
    let hex = |h: &str| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit());
    if text.strip_prefix("p-").is_some_and(hex) {
        return Ok(text.into());
    }
    let list = c.get("projects")?;
    let found = array(&list["projects"]).iter().find(|p| p["name"] == text);
    match found.and_then(|p| p["id"].as_str()) {
        Some(id) => Ok(id.into()),
        None => Err(Trouble::Refused(
            404,
            json!({ "code": "notFound", "message": format!("There is no project with the id or name “{text}”.") }),
        )),
    }
}

fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The fields of `v` called `names`, those it has.
fn only(v: &Value, names: &[&str]) -> Value {
    let kept: Map<String, Value> = names
        .iter()
        .filter_map(|n| Some((n.to_string(), v.get(n)?.clone())))
        .collect();
    Value::Object(kept)
}

/// The last `n` of a list, each as `each` says it.
fn last(v: &Value, n: usize, each: impl Fn(&Value) -> Value) -> Vec<Value> {
    let all = array(v);
    all[all.len().saturating_sub(n)..]
        .iter()
        .map(each)
        .collect()
}

/// How a review came out, in one word.
fn status(e: &Value) -> &'static str {
    let ok = |k: &str| e[k] == true;
    match (ok("inputOk"), ok("shapeOk"), ok("rulesOk")) {
        (false, _, _) => "badFigures",
        (_, false, _) => "noShape",
        (_, _, false) => "breaksRules",
        _ => "meetsRules",
    }
}

/// A review, without what only the drawing needs.
fn review(e: &Value) -> Value {
    let findings = last(&e["findings"], usize::MAX, |f| {
        only(
            f,
            &[
                "code",
                "severity",
                "title",
                "message",
                "holes",
                "edge",
                "value",
                "limit",
                "shortfall",
                "source",
                "affects",
            ],
        )
    });
    let least = |k: &str| only(&e[k], &["value", "limit", "holes", "edge"]);
    let mut out = json!({
        "status": status(e),
        "headline": e["headline"],
        "findings": findings,
        "tightestBetweenHoles": least("tightestHole"),
        "tightestToEdge": least("tightestEdge"),
        "expectedVolumeMm3": e["expectedVolume"],
        "holes": e["holes"],
    });
    if !e["plateHint"].is_null() {
        out["plateHint"] = e["plateHint"].clone();
    }
    if !e["diff"].is_null() {
        out["comparison"] = difference(&e["diff"]);
    }
    out
}

fn difference(d: &Value) -> Value {
    json!({
        "with": d["base"],
        "changedFigures": d["params"],
        "movedHoles": moved(&d["moves"]),
        "sameLayout": d["sameLayout"],
    })
}

fn moved(moves: &Value) -> Vec<Value> {
    last(moves, usize::MAX, |m| {
        only(
            m,
            &["id", "from", "to", "dx", "dy", "distance", "dFrom", "dTo"],
        )
    })
}

/// A project, without the figures of every step back.
fn project(p: &Value) -> Value {
    let inner = &p["project"];
    let revisions = last(&inner["revisions"], usize::MAX, |r| {
        let mut one = only(
            r,
            &[
                "id",
                "name",
                "createdAt",
                "parent",
                "baseline",
                "note",
                "contentHash",
            ],
        );
        let state = array(&p["revisionStates"]);
        if let Some(s) = state.iter().find(|s| s["id"] == r["id"]) {
            one["passes"] = s["passes"].clone();
        }
        one
    });
    let labels = |k: &str| last(&p["history"][k], 10, |s| s["label"].clone());
    json!({
        "project": p["id"],
        "name": inner["name"],
        "version": p["version"],
        "savedAt": p["savedAt"],
        "draft": inner["draft"],
        "contentHash": p["evaluation"]["contentHash"],
        "status": status(&p["evaluation"]),
        "evaluation": review(&p["evaluation"]),
        "revisions": revisions,
        "undo": labels("undo"),
        "redo": labels("redo"),
        "recentChanges": last(&p["log"], 10, |e| only(e, &["version", "at", "by", "what"])),
        "exports": last(&inner["exports"], 5, |x| only(x, &["revision", "exportedAt", "fileName", "packageSha256"])),
    })
}

/// The plain values of `v` by their paths.
fn leaves(v: &Value, at: &str, out: &mut Set) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                let dot = if at.is_empty() { "" } else { "." };
                leaves(v, &format!("{at}{dot}{k}"), out);
            }
        }
        _ => {
            out.insert(at.into(), v.clone());
        }
    }
}

/// What to set in `from` to have `to`.
fn between(from: &Value, to: &Value) -> Set {
    let (mut a, mut b) = (Set::new(), Set::new());
    leaves(from, "", &mut a);
    leaves(to, "", &mut b);
    b.retain(|k, v| a.get(k) != Some(v));
    b
}

/// What the kernel built and measured, without what only the page needs.
fn measured(b: &Value) -> Value {
    let (solid, back) = (&b["solid"], &b["readBack"]);
    let m = &solid["measured"];
    json!({
        "solids": m["solids"],
        "faces": m["faces"],
        "throughHoles": m["throughHoles"],
        "volumeMm3": m["volume"],
        "boxMinMm": m["bboxMin"],
        "boxMaxMm": m["bboxMax"],
        "holes": m["holes"],
        "largestDeviationMm": solid["deviation"],
        "stepReadBack": {
            "bytes": b["stepBytes"],
            "throughHoles": back["measured"]["throughHoles"],
            "volumeMm3": back["measured"]["volume"],
            "holes": back["measured"]["holes"],
            "largestDeviationMm": back["deviation"],
        },
        "timingsMs": b["timings"],
    })
}

#[tool_router(router = tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "What this server can do here: the address where the user can watch and edit in a browser, the folders in use, whether it may write, the kernel's version, the figures of a plate and their ranges, the views of cad_preview, and what no check here covers. Call it first, and tell the user the address.",
        output_schema = shape(&[
            ("server", "object", "Name and version."),
            ("readOnly", "boolean", "Whether the tools that write are missing."),
            ("workbench", "object", "Whether one is open, its url, whether this process serves it, and the command that opens one."),
            ("dataFolder", "string", "Where projects are kept."),
            ("exportsFolder", "string", "Where packages are put."),
            ("timeLimitSeconds", "integer", "How long one call may take."),
            ("tools", "array", "The tools there are."),
            ("projectKinds", "array", "What can be designed, and with which figures."),
            ("previewViews", "array", "The names cad_preview takes."),
            ("kernel", "object|null", "The kernel's version and the digest of its sources."),
            ("limitsMm", "object|null", "The ranges of the figures."),
            ("notChecked", "array", "What no check here says anything about."),
        ]),
        annotations(
            title = "What this server can do",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_capabilities(
        &self,
        Parameters(Nothing {}): Parameters<Nothing>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        let mut tools: Vec<String> = Vec::new();
        tools.extend(self.router.list_all().iter().map(|t| t.name.to_string()));
        self.ask(&ctx, move |c| {
            let s = c.link.setup();
            // Without a workbench the rest is still worth knowing.
            let (at, meta) = match c.link.whereabouts() {
                Ok(at) => (Some(at), c.get("meta")?),
                Err(Trouble::NotRunning(_)) => (None, Value::Null),
                Err(e) => return Err(e),
            };
            Ok(json!({
                "server": { "name": "cad3d-mcp", "version": env!("CARGO_PKG_VERSION") },
                "readOnly": s.read_only,
                "workbench": {
                    "open": at.is_some(),
                    "url": at.as_ref().map(|a| a.url.as_str()),
                    "servedByThisProcess": at.as_ref().is_some_and(|a| a.own),
                    "startCommand": start_command(&s.dir),
                },
                "dataFolder": s.dir.display().to_string(),
                "exportsFolder": s.exports.display().to_string(),
                "timeLimitSeconds": s.limit.as_secs(),
                "tools": tools.iter().map(|t| json!({ "name": t, "writes": WRITERS.contains(&t.as_str()) })).collect::<Vec<_>>(),
                "projectKinds": [{
                    "kind": "plate",
                    "what": "A rectangular plate centred on the origin, from z = 0 up, with two patterns, A and B, of four round through holes each.",
                    "figures": {
                        "plate": ["width", "height", "thickness"],
                        "a": ["pitchX", "pitchY", "diameter", "centerX", "centerY", "rotation"],
                        "b": ["pitchX", "pitchY", "diameter", "centerX", "centerY", "rotation"],
                        "rules": ["minHoleGap", "minEdgeGap", "source", "sample"],
                    },
                    "held": ["rules", "a_pattern", "b_pattern", "b_rotation", "thickness", "plate_size"],
                }],
                "previewViews": VIEWS,
                "kernel": meta["kernel"],
                "limitsMm": meta["limits"],
                "notChecked": array(&meta["notChecked"]),
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "List the projects on this machine, newest first, with their versions and whether each draft meets its rules.",
        output_schema = shape(&[("projects", "array", "Each with project (its id), name, version, savedAt, revisions (how many), passes, and problem where its file cannot be opened.")]),
        annotations(
            title = "List projects",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_list_projects(
        &self,
        Parameters(Nothing {}): Parameters<Nothing>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, |c| {
            let list = c.get("projects")?;
            let all = last(&list["projects"], usize::MAX, |p| {
                let mut one = only(p, &["name", "version", "savedAt", "revisions", "passes"]);
                one["project"] = p["id"].clone();
                one["kind"] = json!("plate");
                if !p["problem"].is_null() {
                    one["problem"] = p["problem"].clone();
                }
                one
            });
            Ok(json!({ "projects": all }).into())
        })
        .await
    }

    #[tool(
        description = "Open a project: its draft with every figure, the review of it, its saved revisions, the steps that can be undone and who changed it last. Gives the version that every change needs.",
        output_schema = and(&[]),
        annotations(
            title = "Open a project",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_open(
        &self,
        Parameters(p): Parameters<Open>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            Ok(project(&c.get(&format!("projects/{id}"))?).into())
        })
        .await
    }

    #[tool(
        description = "Start a project for an adapter plate: a rectangle centred on the origin with two patterns, A and B, of four round through holes each. It stores the project and answers with its first version. Called again with the same name and figures it gives the same project and makes no other.",
        output_schema = and(&[("already", "boolean", "It was there before this call.")]),
        annotations(
            title = "Create a plate project",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_create_plate(
        &self,
        Parameters(p): Parameters<Create>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let made = c.post("projects", &json!({ "name": p.name, "set": p.set }))?;
            let mut out = project(&made);
            out["already"] = json!(made["already"] == true);
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Review a draft, a saved revision or a proposal against the distances entered: what fails, between which holes or edges, by how much, and where the limit comes from. With `measure`, also build the solid, measure every hole on its own cylinders, write STEP, read it back and measure that. Stores nothing.",
        output_schema = shape(&[
            ("project", "string", "The project's id."),
            ("version", "integer", "The version it is at now."),
            ("of", "string", "What was reviewed: draft, a revision's id or a proposal's."),
            ("contentHash", "string", "The code of the figures reviewed."),
            ("status", "string", STATUS),
            ("outdated", "boolean", "A proposal the project has moved on from: it can no longer be applied."),
            ("figures", "object", "Every figure."),
            ("evaluation", "object", "The review."),
            ("measured", "object?", "What the kernel built, measured on the solid and again on its STEP text."),
        ]),
        annotations(
            title = "Evaluate a plate",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_evaluate(
        &self,
        Parameters(p): Parameters<Evaluate>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let e = c.post(
                &format!("projects/{id}/evaluate"),
                &json!({ "revision": p.revision, "proposal": p.proposal, "build": p.measure }),
            )?;
            let mut out = json!({
                "project": e["id"],
                "version": e["version"],
                "of": e["of"],
                "contentHash": e["evaluation"]["contentHash"],
                "status": e["status"],
                "outdated": !e["madeFromVersion"].is_null(),
                "figures": e["spec"],
                "evaluation": review(&e["evaluation"]),
            });
            if !e["built"].is_null() {
                out["measured"] = measured(&e["built"]);
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Work out a change to a project's draft without making it: change figures by name, or go back to a saved revision. Answers with a proposal: its id, the version and content it was made from, the figures that change, what happens to each hole, how it reviews and what to mind. Nothing is stored until cad_apply. Held parts need the user's word, see `unlock`.",
        output_schema = shape(&[
            ("proposal", "string", "Its id, for cad_preview, cad_evaluate and cad_apply."),
            ("project", "string", "The only project it can be applied to."),
            ("baseVersion", "integer", "The only version it can be applied to."),
            ("baseContentHash", "string", "The code of the draft it was made from."),
            ("contentHash", "string", "The code of the figures as they would be."),
            ("status", "string", STATUS),
            ("label", "string", "What the step will be called."),
            ("changedFigures", "array", "Each figure that changes, from and to."),
            ("holes", "array", "Each hole that moves or changes size: id, from, to, dx, dy, distance, dFrom, dTo."),
            ("unchangedHoles", "array", "The ids of the holes that stay as they are."),
            ("opened", "array", "Held parts it changes on the user's word."),
            ("warnings", "array", "What to mind, in words for the user."),
            ("evaluation", "object", "The review of what it would be."),
        ]),
        annotations(
            title = "Propose a change",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_propose(
        &self,
        Parameters(p): Parameters<Propose>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let made = c.post(
                &format!("projects/{id}/propose"),
                &json!({
                    "version": p.version,
                    "set": p.set,
                    "from": p.from_revision,
                    "unlock": p.unlock,
                    "note": p.note,
                    "label": p.label,
                }),
            )?;
            let q = &made["proposal"];
            Ok(json!({
                "proposal": q["id"],
                "project": q["project"],
                "baseVersion": q["baseVersion"],
                "baseContentHash": q["baseContentHash"],
                "contentHash": q["contentHash"],
                "status": q["status"],
                "label": q["label"],
                "changedFigures": q["changes"],
                "holes": moved(&q["holes"]),
                "unchangedHoles": q["unchangedHoles"],
                "opened": q["opened"],
                "warnings": q["warnings"],
                "evaluation": review(&made["evaluation"]),
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "See the plate: pictures of the solid the kernel builds now for a draft, a saved revision or a proposal, true to scale, with every hole named, faults marked in red with their distance, and a legend. The JSON names the content code and each picture's SHA-256; the PNG file carries the same content code. If the solid cannot be built there is an error and no picture. The pictures follow the text as images, so there is no structured content.",
        annotations(
            title = "Preview a plate",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_preview(
        &self,
        Parameters(p): Parameters<Preview>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let width = p.width.unwrap_or(1000);
            if !(480..=2000).contains(&width) {
                return Err(Trouble::Refused(
                    400,
                    json!({ "code": "badRequest", "message": "width is from 480 to 2000 pixels." }),
                ));
            }
            let views = match (p.views.is_empty(), p.section) {
                (false, _) => p.views,
                (true, None) => vec![ViewName::Top, ViewName::Iso],
                // The side that faces the cut.
                (true, Some(s)) => vec![match s.axis {
                    AxisName::X => ViewName::Right,
                    AxisName::Y => ViewName::Front,
                    AxisName::Z => ViewName::Top,
                }],
            };
            let shown = c.post(
                &format!("projects/{id}/preview"),
                &json!({
                    "revision": p.revision,
                    "proposal": p.proposal,
                    "views": views,
                    "cut": p.section,
                    "width": width,
                    "height": width * 4 / 5 + 100,
                }),
            )?;
            let mut out = only(
                &shown,
                &[
                    "version",
                    "of",
                    "status",
                    "contentHash",
                    "legend",
                    "pictures",
                ],
            );
            out["project"] = shown["id"].clone();
            out["outdated"] = json!(!shown["madeFromVersion"].is_null());
            Ok(Told::with_pictures(out))
        })
        .await
    }

    #[tool(
        description = "Make the change a proposal says, exactly that one, if the project is still at the version it was made from. Otherwise it is refused with `conflict` and nothing is written. It can be undone. Called again for the same proposal it says when that was applied and does nothing.",
        output_schema = and(&[("applied", "object", "The proposal, the version it made, and whether that was before this call.")]),
        annotations(
            title = "Apply a proposal",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_apply(
        &self,
        Parameters(p): Parameters<Apply>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let done = c.post(
                &format!("projects/{id}/apply"),
                &json!({ "proposal": p.proposal, "version": p.version }),
            )?;
            let mut out = project(&done);
            out["applied"] = done["applied"].clone();
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Take back the last step of a project's draft, or with redo go forward again. The step may be the user's: undo your own unless asked. The user's locks stay as they are. Saved revisions are never touched.",
        output_schema = and(&[]),
        annotations(
            title = "Undo or redo",
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn cad_undo(
        &self,
        Parameters(p): Parameters<Step>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let done = c.post(
                &format!("projects/{id}/step"),
                &json!({ "version": p.version, "forward": p.redo }),
            )?;
            Ok(project(&done).into())
        })
        .await
    }

    #[tool(
        description = "Compare two saved revisions, or a revision with the draft: which figures changed, where each hole moved, and how the review differs.",
        output_schema = shape(&[
            ("from", "object", "The older one: status, contentHash, least distances and what fails."),
            ("to", "object", "The newer one."),
            ("changes", "object", "The figures that changed and the holes that moved."),
        ]),
        annotations(
            title = "Compare revisions",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_compare(
        &self,
        Parameters(p): Parameters<Compare>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let path = format!("projects/{id}/evaluate");
            let old = c.post(&path, &json!({ "revision": p.from }))?;
            let new = c.post(&path, &json!({ "revision": p.to, "baseline": p.from }))?;
            let side = |e: &Value| {
                let r = review(&e["evaluation"]);
                let mut s = only(
                    &r,
                    &[
                        "status",
                        "tightestBetweenHoles",
                        "tightestToEdge",
                        "expectedVolumeMm3",
                    ],
                );
                s["of"] = e["of"].clone();
                s["contentHash"] = e["evaluation"]["contentHash"].clone();
                let failing = array(&r["findings"]).iter().filter(|f| {
                    ["input", "geometry", "rule"]
                        .iter()
                        .any(|k| f["severity"] == *k)
                });
                s["failing"] = failing
                    .map(|f| only(f, &["code", "severity", "message", "value", "limit"]))
                    .collect();
                s
            };
            Ok(json!({
                "from": side(&old),
                "to": side(&new),
                "changes": difference(&new["evaluation"]["diff"]),
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Search for plates that meet the rules, changing only what the user permits: turning B by a quarter turn, or a larger plate. A short finite list, each reviewed whole; the rules and hole patterns are never touched. Each option comes with the `set` and `unlock` to give cad_propose. Stores nothing. Turning B and resizing the plate are the user's decisions: ask before proposing one.",
        output_schema = shape(&[
            ("version", "integer", "The version the draft was read at."),
            ("searched", "boolean", "Whether there was anything to look for."),
            ("options", "array", "The plates found, the best first."),
            ("rejected", "array", "Those tried and turned down, with the reason."),
            ("explanation", "string", "What was tried, in words for the user."),
        ]),
        annotations(
            title = "Search permitted alternatives",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_search(
        &self,
        Parameters(p): Parameters<Search>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let stored = c.get(&format!("projects/{id}"))?;
            let own = &stored["project"]["draft"]["locks"];
            let mut locks = own.clone();
            for (name, may) in [("bRotation", p.may_turn_b), ("plateSize", p.may_resize_plate)] {
                if let Some(may) = may {
                    locks[name] = json!(!may);
                }
            }
            let e = c.post(&format!("projects/{id}/evaluate"), &json!({ "locks": locks }))?;
            let found = &e["evaluation"]["search"];
            if found.is_null() {
                return Ok(json!({
                    "version": e["version"],
                    "searched": false,
                    "options": [],
                    "rejected": [],
                    "explanation": "The draft already meets its rules, or its figures cannot be used yet. See cad_evaluate.",
                })
                .into());
            }
            let options = last(&found["options"], usize::MAX, |o| {
                let mut one = only(
                    o,
                    &["id", "label", "changes", "tightest", "surplus", "unchecked", "contentHash"],
                );
                let set = between(&e["spec"], &o["spec"]);
                let mut unlock = Vec::new();
                if own["bRotation"] == true && set.contains_key("b.rotation") {
                    unlock.push("b_rotation");
                }
                if own["plateSize"] == true && set.keys().any(|k| k.starts_with("plate.")) {
                    unlock.push("plate_size");
                }
                one["set"] = json!(set);
                one["unlock"] = json!(unlock);
                one
            });
            Ok(json!({
                "version": e["version"],
                "searched": true,
                "options": options,
                "rejected": found["rejected"],
                "explanation": found["explanation"],
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Freeze the draft as the project's next revision, which nothing can change afterwards. Needs the version and the contentHash you last read, so that only what was reviewed is saved. A draft that breaks rules can be saved and stays marked as failing. Called again with the same name and content it gives the same revision.",
        output_schema = and(&[
            ("revision", "string", "The revision's id, such as R2."),
            ("already", "boolean", "It was saved before this call."),
        ]),
        annotations(
            title = "Save an immutable revision",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_save_revision(
        &self,
        Parameters(p): Parameters<SaveRevision>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let done = c.post(
                &format!("projects/{id}/revisions"),
                &json!({ "version": p.version, "name": p.name, "contentHash": p.content_hash }),
            )?;
            let mut out = project(&done);
            out["revision"] = done["saved"]["revision"].clone();
            out["already"] = done["saved"]["already"].clone();
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Pack a saved revision that meets its rules as a ZIP for the shop to review: STEP, drawing, hole table, manifest with checksums, project file. The solid is built, checked, written and read back on the way, then the package on disk is opened and checked again. It goes into the exports folder the user set, never over another file. Answers with the artifact's id, checksum and file, not its contents. Called again it gives the same artifact. A review package, not a certificate: pass on what notChecked lists.",
        output_schema = shape(&[
            ("artifact", "object", "id, sha256, bytes and the file it is in."),
            ("verified", "boolean", "Always true: a package that fails its check is an error."),
            ("project", "string", "The project's id."),
            ("revision", "object", "The revision packed: id, name, contentHash and revisionHash."),
            ("review", "object", "The least distances against the rules, and what to mind."),
            ("step", "object", "What was read back from the STEP file: solids, holes, volume, box and the largest deviation."),
            ("kernel", "object", "What built it."),
            ("files", "array", "The files inside, each with its size and checksum."),
            ("notChecked", "array", "What it says nothing about."),
            ("recordedInProject", "boolean", "Whether the project lists this export."),
            ("version", "integer|null", "The project's version with the export in its list."),
        ]),
        annotations(
            title = "Export a verified review package",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_export_verified(
        &self,
        Parameters(p): Parameters<Export>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let id = id_of(c, &p.project)?;
            let zip = c.ask(
                "POST",
                &format!("projects/{id}/export"),
                Some(&json!({ "revision": p.revision, "contentHash": p.content_hash })),
            )?;
            let name = zip
                .header("Content-Disposition")
                .and_then(|d| d.split_once("filename=\"")?.1.strip_suffix('"'))
                .unwrap_or_default();
            let path = exports::put(&c.link.setup().exports, name, &zip.body)?;
            // What was written, not what was meant to be.
            let on_disk = std::fs::read(&path)
                .map_err(|e| Trouble::Altered(format!("it cannot be read back: {e}")))?;
            let opened =
                verify(&on_disk, &Ctx::new()).map_err(|why| Trouble::Altered(why.join(" ")))?;
            let m = opened.manifest;
            if m.revision.id != p.revision || m.revision.content_hash != p.content_hash {
                return Err(Trouble::Altered("it holds another revision".into()));
            }
            let version = zip
                .header("X-Project-Version")
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| *v > 0);
            let sha256 = sha256_hex(&on_disk);
            let mut review = json!(m.review);
            let not_checked = review.as_object_mut().and_then(|r| r.remove("notChecked"));
            Ok(json!({
                "artifact": {
                    "id": format!("a-{}", &sha256[..16]),
                    "sha256": sha256,
                    "bytes": on_disk.len(),
                    "file": path.display().to_string(),
                },
                "verified": true,
                "project": id,
                "revision": m.revision,
                "review": review,
                "step": m.step,
                "kernel": m.kernel,
                "files": m.files,
                "notChecked": not_checked,
                "recordedInProject": version.is_some(),
                "version": version,
            })
            .into())
        })
        .await
    }
}
