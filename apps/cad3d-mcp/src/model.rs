//! What is said of a declared model, and the tool that starts one. The grammar told here is that of
//! `parametric`, which reads the model and is the only judge of it.

use parametric::package::{Refused, verify};
use plate_studio::model_api::limits;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use springrep::ctx::Ctx;

use crate::link::{Caller, Trouble};
use crate::motion;
use crate::server::{Answer, Cad, Told};
use crate::tools::{At, Kind, and, array, begun, last, only};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    /// The project's name, at most 80 characters.
    #[schemars(length(min = 1, max = 80))]
    name: String,
    /// The whole model, a JSON object of the schema hsa.parametric-model/v1, for example
    /// {"schema": "hsa.parametric-model/v1",
    /// "parameters": {"d": {"kind": "length", "value": 12}},
    /// "parts": {"pin": {"profiles": {"disc": {"loops": {"rim": {"circle": {"diameter":
    /// {"param": "d"}}}}}}, "features": {"rod": {"op": "extrude", "profile": "disc", "to": 30}},
    /// "body": "rod"}}, "occurrences": {"pin": {"part": "pin"}}}.
    /// cad_capabilities gives the whole grammar under projectKinds, kind parametric.
    model: Map<String, Value>,
}

/// How a model is written, briefly: each form once, with what it means.
fn grammar() -> Value {
    json!({
        "model": "{schema, parameters?: {ID: parameter}, parts: {ID: part}, occurrences: {ID: occurrence}, motion?: joints, see `motion`}. An ID is a letter, then letters, digits, _ or -, at most 40. It names its thing for good: order means nothing.",
        "parameter": "{title?, kind: length|angle|count|number, value: EXPR, min?, max?}",
        "EXPR": "a bare number in the unit the place asks for (mm, or degrees), or one of {mm: n}, {deg: n}, {param: ID}, or {operator: [EXPR, …]} with an operator of `operators`. Inside an operator a bare number is a plain number, so 1 mm more is {add: [{param: ID}, {mm: 1}]} and twice as much is {mul: [2, {param: ID}]}. Units are checked: a length times a length is no length. Nothing else is worked out and no code is run.",
        "part": "{title?, density?: g/cm3, profiles: {ID: profile}, features: {ID: feature}, body: FEATURE_ID}. Without a density no mass is told.",
        "profile": "{title?, plane?: {origin?: [x,y,z], normal?: [x,y,z], x?: [x,y,z]}, loops: {ID: loop}}. Without a plane it lies in XY: u is x, v is y. With one, u runs along `x` ([1,0,0] unless given, and square to `normal`) and v along normal × x: normal [0,-1,0] with x [1,0,0] has v up. One loop is the outline, the others are holes in it.",
        "loop": "{circle: {center?: [u,v], diameter}}, {polygon: [[u,v], …]}, or {path: {start: [u,v], segments: [{line: [u,v]} | {arc: {center: [u,v], turn: degrees}} | {arc: {through: [u,v], to: [u,v]}}, …]}}, which has to come back to its start itself",
        "feature": {
            "extrude": "{op, profile, from?: 0, to}, along the plane's normal",
            "revolve": "{op, profile, axis: {origin?: [u,v], direction: [u,v]}, angle?: 360}, the axis in the profile's plane",
            "cut": "{op, from: FEATURE_ID, tools: [FEATURE_ID, …]}",
            "union": "{op, of: [FEATURE_ID, …]}",
            "circular_pattern": "{op, of: FEATURE_ID, axis: {origin?: [x,y,z], direction?: [0,0,1]}, count, step, start?: 0, skip?: [k, …]}: copy k from 1 is turned by start + (k-1)·step about the axis",
        },
        "occurrence": "{title?, part: PART_ID, place?: [step, …], pattern?: {axis, count, step, start?, skip?}}. The steps are done in order, each in the axes of the assembly: {rotate: {axis: [x,y,z], angle, through?: [x,y,z]}} or {translate: [x,y,z]}. The pattern turns what was placed; its copies are called ID.1, ID.2 and on. Copies share one part.",
        "change": "cad_propose with `set`: {path: value}, a number in a path being a place in a list from 0 on, as in occurrences.pin.place.0.translate; e.g. {\"parameters.N.value\": 7, \"parts.flange.features.holed.tools\": [\"bore\"]}; null takes the thing at the path away; a new ID adds one. All of it is done, or none.",
    })
}

/// What a model is, for the list of what can be designed. It is the same with no workbench open.
pub fn kind() -> Value {
    let l = limits();
    let mut out = json!({
        "kind": "parametric",
        "what": "Parts designed freely and put together: parameters with units, closed profiles of lines, arcs and circles, extruded or revolved, cut, joined and patterned, then placed any number of times as an assembly. With joints declared between the parts, a mechanism of one driven shaft is solved for any angle. No force, contact force, gear or cam is modelled.",
        "grammar": grammar(),
        "motionGrammar": motion::grammar(),
    });
    for k in [
        "schema",
        "units",
        "axes",
        "parameterKinds",
        "operators",
        "limits",
        "notOffered",
        "motion",
        "problemCodes",
        "packageFaults",
        "notChecked",
    ] {
        out[k] = l[k].clone();
    }
    out
}

/// Where the workbench at `url` shows models.
pub fn page(url: &str) -> String {
    format!("{url}model.html")
}

/// Whether a turn by these rows is none.
fn still(rotation: &Value) -> bool {
    *rotation == json!([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
}

/// What was found of a model, without what repeats itself: a turn only where there is one, and the
/// walls of every hole only with `whole`.
fn found(e: &Value, whole: bool) -> Value {
    if whole {
        return e.clone();
    }
    let parts = last(&e["parts"], usize::MAX, |p| {
        let mut one = only(p, &["id", "title", "status", "quantity"]);
        one["measures"] = only(
            &p["measures"],
            &[
                "volumeMm3",
                "areaMm2",
                "massGrams",
                "bboxMin",
                "bboxMax",
                "throughHoles",
                "closedVoids",
            ],
        );
        one
    });
    let placed = last(&e["occurrences"], usize::MAX, |o| {
        let mut one = only(o, &["id", "part", "origin"]);
        if !still(&o["rotation"]) {
            one["rotation"] = o["rotation"].clone();
        }
        one
    });
    let mut out = only(
        e,
        &["blocking", "problems", "assembly", "pairs", "milliseconds"],
    );
    // What each joint travels is for cad_motion_solve to tell.
    if e["motion"].is_object() {
        out["motion"] = only(
            &e["motion"],
            &["kinematicSolved", "freedom", "driver", "placedAngle"],
        );
    }
    out["parts"] = json!(parts);
    out["occurrences"] = json!(placed);
    if let Some(p) = out["pairs"].as_object_mut() {
        let near = p.remove("near").unwrap_or_default();
        // Those that share room are among the problems too, with where.
        let told = last(&near, usize::MAX, |p| {
            only(p, &["a", "b", "contact", "gapMm", "sharedMm3"])
        });
        p.insert("near".into(), json!(told));
    }
    out
}

/// The parameters as worked out, by name.
fn figures(e: &Value) -> Value {
    let all = e["values"].as_object().into_iter().flatten();
    Value::Object(all.map(|(k, v)| (k.clone(), v["value"].clone())).collect())
}

/// A project in the fields every kind has. The model itself comes only where it was asked for.
pub fn project(p: &Value) -> Value {
    let labels = |k: &str| last(&p[k], 10, Value::clone);
    let e = &p["evaluation"];
    let written = p["draft"]["model"].to_string().len();
    json!({
        "project": p["id"],
        "kind": "parametric",
        "name": p["name"],
        "version": p["version"],
        "savedAt": p["savedAt"],
        "draft": { "parent": p["draft"]["parent"], "note": p["draft"]["note"], "modelBytes": written, "locks": p["locks"] },
        "figures": figures(e),
        "contentHash": p["contentHash"],
        "approval": p["approval"],
        "status": e["status"],
        "evaluation": found(e, false),
        "revisions": last(&p["revisions"], usize::MAX, |r| only(r, &["id", "name", "createdAt", "parent", "note", "contentHash", "status", "approval"])),
        "undo": labels("undo"),
        "redo": labels("redo"),
        "recentChanges": last(&p["log"], 10, |e| only(e, &["version", "at", "by", "what"])),
        "exports": last(&p["exports"], 5, |x| only(x, &["revision", "exportedAt", "fileName", "packageSha256"])),
    })
}

/// A review of a model, with `whole` everything that was measured and the model itself.
pub fn evaluated(e: &Value, whole: bool) -> Value {
    let mut out = json!({
        "project": e["id"],
        "version": e["version"],
        "of": e["of"],
        "contentHash": e["contentHash"],
        "status": e["status"],
        "outdated": !e["madeFromVersion"].is_null(),
        "figures": figures(&e["evaluation"]),
        "evaluation": found(&e["evaluation"], whole),
    });
    if whole {
        out["model"] = e["model"].clone();
    }
    if !e["measured"].is_null() {
        out["measuredPairs"] = e["measured"].clone();
    }
    out
}

/// What differs, without the parts that are the same.
fn difference(d: &Value) -> Value {
    let mut out = only(
        d,
        &[
            "same",
            "changes",
            "changesInAll",
            "values",
            "before",
            "after",
        ],
    );
    let (same, other): (Vec<&Value>, Vec<&Value>) =
        array(&d["parts"]).iter().partition(|p| p["same"] == true);
    out["parts"] = json!(other);
    out["unchangedParts"] = same.iter().map(|p| p["id"].clone()).collect();
    out
}

pub fn proposed(made: &Value) -> Value {
    let q = &made["proposal"];
    let d = difference(&q["difference"]);
    json!({
        "stored": false,
        "proposal": q["id"],
        "project": q["project"],
        "baseVersion": q["baseVersion"],
        "baseContentHash": q["baseContentHash"],
        "contentHash": q["contentHash"],
        "status": q["status"],
        "label": q["label"],
        "changedFigures": d["values"],
        "difference": d,
        "opened": q["opened"],
        "warnings": q["warnings"],
        "evaluation": found(&made["evaluation"], false),
    })
}

pub fn compared(
    c: &Caller,
    at: &At,
    from: &str,
    to: Option<&str>,
    proposal: Option<&str>,
) -> Result<Told, Trouble> {
    let sides = json!({ "from": from, "to": to, "proposal": proposal });
    let v = c.post(&at.path("compare"), &sides)?;
    let d = difference(&v["difference"]);
    let mut outdated = false;
    if let Some(q) = proposal {
        let e = c.post(&at.path("evaluate"), &json!({ "proposal": q }))?;
        outdated = !e["madeFromVersion"].is_null();
    }
    let side = |s: &str, of: &str| {
        let mut one = d[of].clone();
        one["of"] = v[s]["of"].clone();
        one
    };
    let mut changes = d.clone();
    if let Some(o) = changes.as_object_mut() {
        o.remove("before");
        o.remove("after");
    }
    Ok(json!({
        "outdated": outdated,
        "from": side("from", "before"),
        "to": side("to", "after"),
        "changes": changes,
    })
    .into())
}

/// What a package holds once it is opened and everything in it made and measured again.
pub fn packed(on_disk: &[u8], revision: &str, content_hash: &str) -> Result<Value, Trouble> {
    let opened = verify(on_disk, &Ctx::new()).map_err(|why| {
        let said = match why {
            Refused::Canceled => "the check was stopped".into(),
            Refused::Faults(all) => {
                let all: Vec<String> = all.into_iter().map(|f| f.message).collect();
                all.join(" ")
            }
        };
        Trouble::Altered(said)
    })?;
    let m = opened.manifest;
    if m.revision != revision || m.content_hash != content_hash {
        return Err(Trouble::Altered("it holds another revision".into()));
    }
    let e = opened.examined;
    let told = |(holds, r): &(String, lightdock::step::ReadBack)| json!({ "holds": holds, "solids": r.solids, "largestDeviationMm": r.largest_deviation_mm });
    let files: Vec<Value> = opened.read_back.iter().map(told).collect();
    let whole = json!(m);
    Ok(json!({
        "verified": true,
        "revision": { "id": m.revision, "name": m.revision_name, "contentHash": m.content_hash },
        "review": { "statement": whole["statement"], "status": e.status(), "problems": e.problems },
        "approval": whole["approval"],
        "step": { "files": files },
        "bom": e.bom(),
        "kernel": { "name": "springrep", "version": whole["kernelVersion"], "source": whole["kernelSource"] },
        "files": whole["files"],
        "notChecked": whole["notChecked"],
    }))
}

#[tool_router(router = model_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Start a project of parts designed freely: give the whole model at once, not one call for each point or feature. It has named parameters with units, parts made of closed profiles that are extruded, revolved, cut, joined and patterned, and occurrences that place the parts, each any number of times, as a still assembly. cad_capabilities has the grammar, the operators and every limit. The kernel makes each part and measures it, and says which placed parts touch, stand apart or share room. A model that does not add up (a missing or circular reference, an open profile, a wrong unit) is refused with the problems found, each with its path, its feature and what to do about it, and nothing is stored or put right in silence. Once those are put right others may come to light: figures and shapes are looked at only where every field can be read. It stores the project as a draft, no revision and no file. Called again with the same name and model it gives the same project and makes no other.",
        output_schema = and(&[("already", "boolean", "It was there before this call.")]),
        annotations(
            title = "Create a project of declared parts",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_create_model(
        &self,
        Parameters(p): Parameters<Create>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let made = c.post("models", &json!({ "name": p.name, "model": p.model }))?;
            Ok(begun(c, Kind::Model, &made)?.into())
        })
        .await
    }
}
