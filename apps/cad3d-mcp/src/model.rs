//! What is said of a declared model, and the tool that starts one. The grammar told here is that of
//! `parametric`, which reads the model and is the only judge of it.

use parametric::package::{Refused, verify};
use parametric::places;
use parametric::problem::of_paths;
use plate_studio::claims::{self, COMPONENTS, MAX_FROM, MAX_WORDS};
use plate_studio::model_api::limits;
use plate_studio::sources::By;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use schemars::{Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use springrep::ctx::Ctx;

use crate::link::{Caller, Trouble};
use crate::server::{Answer, Cad, Told};
use crate::tools::{At, Kind, Set, and, array, begun, last, only};
use crate::{motion, path};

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
    /// Who gave a parameter its value, for those you can show it of, e.g. {"parameters.d":
    /// {"by": "user", "evidence": "their first message: a 12 mm pin"}}. `by` is user only where the
    /// user gave that very value, agent where you chose it. The workbench cannot check it: it keeps
    /// it and shows it as what a program said. Leave out what you do not know; it is told as
    /// unknown, which bars nothing.
    #[serde(default)]
    #[schemars(schema_with = "claims")]
    sources: Set,
}

/// What a program may say of who gave a value. What is wrong with it the workbench says, by a code.
pub(crate) fn claims(_: &mut SchemaGenerator) -> Schema {
    let component = json!({
        "type": "object",
        "properties": {
            "by": { "type": "string", "enum": ["user", "agent"] },
            "evidence": { "type": "string", "minLength": 1, "maxLength": MAX_WORDS },
        },
        "required": ["by", "evidence"],
        "additionalProperties": false,
    });
    json_schema!({
        "type": "object",
        "additionalProperties": {
            "type": "object",
            "properties": {
                "by": { "type": "string", "enum": ["user", "agent", "derived", "mixed"] },
                "from": {
                    "type": "array",
                    "description": "With by derived, which only a place of a target can be: the paths it follows from.",
                    "items": { "type": "string" },
                    "minItems": 1,
                    "maxItems": MAX_FROM,
                },
                "evidence": {
                    "type": "string",
                    "description": "Where it was given, in words. Not with by mixed.",
                    "minLength": 1,
                    "maxLength": MAX_WORDS,
                },
                "parts": {
                    "type": "object",
                    "description": "With by mixed, for numbers that more than one gave, e.g. a size the user gave about an origin you chose: who gave each component. At least two, of different givers; together at most as long as evidence.",
                    "properties": COMPONENTS.iter().map(|(id, _)| ((*id).to_string(), component.clone())).collect::<Map<_, _>>(),
                    "additionalProperties": false,
                },
            },
            "required": ["by"],
            "additionalProperties": false,
        },
    })
}

/// How a model is written, briefly: each form once, with what it means.
fn grammar() -> Value {
    json!({
        "model": "{schema, parameters?: {ID: parameter}, parts: {ID: part}, occurrences: {ID: occurrence}, motion?, requirements?, target?}. An ID is a letter, then letters, digits, _ or -, at most 40. It names its thing for good: order means nothing.",
        "parameter": "{title?, kind: length|angle|count|number, value: EXPR, min?, max?}",
        "EXPR": "a bare number in the unit the place asks for (mm, or degrees), or one of {mm: n}, {deg: n}, {param: ID}, or {operator: [EXPR, …]} with an operator of `operators`. Inside an operator a bare number is a plain number, so 1 mm more is {add: [{param: ID}, {mm: 1}]} and twice as much is {mul: [2, {param: ID}]}. Units are checked: a length times a length is no length. No code is run.",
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
        "change": "cad_propose with `set`: {path: value}, e.g. {\"parameters.N.value\": 7, \"occurrences.pin.place.0.translate\": [0,0,5]}: a number in a path is a place in a list, from 0 on; null takes the thing at the path away; a new ID adds one. All of it is done, or none.",
    })
}

/// What a model is, for the list of what can be designed. It is the same with no workbench open.
pub fn kind() -> Value {
    let l = limits();
    let mut out = json!({
        "kind": "parametric",
        "what": "Parts designed freely and put together: parameters with units, closed profiles of lines, arcs and circles, extruded or revolved, cut, joined and patterned, then placed any number of times as an assembly. With joints declared between the parts, a mechanism of one driven shaft, with cams, is solved for any angle: see `path` for a way of a tool to be given such a mechanism. No force or gear is modelled.",
        "grammar": grammar(),
        "motionGrammar": motion::grammar(),
        "requirementsGrammar": {
            "requirements": "A block of the model for what the shapes are for: {schema: \"hsa.requirements/v1\", holes?: {ID: hole}, walls?: {ID: wall}}. Declare it wherever the user needs a number of holes, a diameter, a place or a wall: without it a model is `ready` though two holes run into one another, and only `undetermined` says so. What is not so, or cannot be shown, is unmet and bars approval and export.",
            "hole": "{title?, part: PART_ID, kind: through_hole|blind_hole|slot, feature?: FEATURE_ID that cuts them, count?, diameter?, length?: of a slot from end to end, through?: false for a slot with a floor, at?: [[x,y,z], …] a point on each axis, axis?: [x,y,z], edge?: least material to any other surface in mm, tolerance?, required?: true}. It needs one of feature, count and at. Points and axes are in the axes of the part's own file.",
            "wall": "{title?, part: PART_ID, least: mm, required?: true}: no two faces that face each other closer than that",
            "answers": "`requirements` of an evaluation: by ID, state met, failed or unproven, expected, found and why. It says nothing of strength, fit or how it is made.",
        },
        "sources": {
            "says": "Who gave a value: valueOrigins tells of each parameter how it is written, and source.by user, agent or unknown; of a target see `path.sources`. Evidence of kind page was typed on the page, seen by the workbench itself; of kind told it is what a program said, unchecked. Without evidence, or changed without any, it is unknown, which bars nothing. It is no part of the contentHash, but ends a yes to the draft.",
            "by": ["user", "agent", "derived", "mixed"],
            "mixed": "{by: \"mixed\", parts: {size: {by: \"user\", …}, origin: {by: \"agent\", …}}}: a size of theirs about an origin you chose. Parts: size, shape, origin, direction, level. Kept as the agent's, parts and all.",
            "evidenceCharacters": MAX_WORDS,
        },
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
        "requirements",
        "problemCodes",
        "packageFaults",
        "notChecked",
    ] {
        out[k] = l[k].clone();
    }
    // Those of cams and paths are told in the block of paths.
    if let Some(all) = out["problemCodes"].as_object_mut() {
        for (code, _) in of_paths() {
            all.remove(*code);
        }
    }
    out["path"] = path::kind();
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
    for k in ["requirements", "undetermined"] {
        if e[k].as_array().is_some_and(|a| !a.is_empty()) || e[k].is_object() {
            out[k] = e[k].clone();
        }
    }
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

/// Puts who gave each component beside a source of which more than one gave the numbers.
fn with_components(source: &mut Value) {
    let words = source["evidence"]["words"].as_str().unwrap_or_default();
    let Some(all) = claims::components(words) else {
        return;
    };
    let one = |(id, by, words): (&str, By, &str)| {
        (id.to_string(), json!({ "by": by, "evidence": words }))
    };
    let parts: Map<String, Value> = all.into_iter().map(one).collect();
    source["parts"] = parts.into();
}

/// `out` with who gave the values of `v`, which a workbench of an older build does not tell. Of a
/// target there are as many as it has places, so those that one source gave are told together, and
/// every one of them: a place in no row would be read as one of which nothing is known.
fn with_origins(mut out: Value, v: &Value) -> Value {
    let Some(all) = v["valueOrigins"].as_object() else {
        return out;
    };
    let mut rest = Map::new();
    let mut rows: Vec<(Value, Vec<&str>)> = Vec::new();
    for (path, o) in all {
        let Some(place) = path.strip_prefix(places::PREFIX) else {
            let mut one = o.clone();
            with_components(&mut one["source"]);
            rest.insert(path.clone(), one);
            continue;
        };
        let source = &o["source"];
        let mut one = json!({ "by": source["by"] });
        if source["evidence"].is_object() {
            one["evidence"] = only(&source["evidence"], &["kind", "words"]);
        }
        with_components(&mut one);
        // What follows by the form of a target is told in one row: from what, is in that form.
        if source["evidence"]["kind"] == "told" && source["from"].is_array() {
            one["from"] = source["from"].clone();
        }
        match rows.iter_mut().find(|r| r.0 == one) {
            Some(row) => row.1.push(place),
            None => rows.push((one, vec![place])),
        }
    }
    out["valueOrigins"] = rest.into();
    if rows.is_empty() {
        return out;
    }
    let order = ["unknown", "user", "agent", "derived", "default"];
    rows.sort_by_key(|(row, _)| order.iter().position(|by| row["by"] == *by));
    let row = |(mut row, places): (Value, Vec<&str>)| {
        row["places"] = json!(places);
        row
    };
    out["targetSources"] = rows.into_iter().map(row).collect();
    out
}

/// A project in the fields every kind has. The model itself comes only where it was asked for.
pub fn project(p: &Value) -> Value {
    let labels = |k: &str| last(&p[k], 10, Value::clone);
    let e = &p["evaluation"];
    let written = p["draft"]["model"].to_string().len();
    let out = json!({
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
    });
    let mut out = with_origins(out, p);
    // Of one that moves: what a word on its motion is a word on.
    if p["scope"].is_object() {
        out["scope"] = p["scope"].clone();
    }
    out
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
    with_origins(out, e)
}

/// A placed part that is elsewhere, with a turn only where there is one.
fn elsewhere(o: &Value) -> Value {
    let mut one = o.clone();
    for side in ["before", "after"] {
        if let Some(at) = one[side].as_object_mut()
            && at.get("rotation").is_some_and(still)
        {
            at.remove("rotation");
        }
    }
    one
}

/// The most of what moved that one list gives. The page has them all.
const MOVED: usize = 40;

/// Puts the first of `all` in `out` as `key`, each as `each` says it, and where that is not all of
/// them how many there are.
fn first(out: &mut Value, key: &str, all: &Value, each: impl Fn(&Value) -> Value) {
    let all = array(all);
    out[key] = all.iter().take(MOVED).map(each).collect();
    if all.len() > MOVED {
        out[format!("{key}InAll")] = json!(all.len());
    }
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
    let short = |p: &&Value| {
        let mut one = (*p).clone();
        if p["roundsMoved"].is_array() {
            first(&mut one, "roundsMoved", &p["roundsMoved"], Value::clone);
        }
        one
    };
    out["parts"] = other.iter().map(short).collect();
    out["unchangedParts"] = same.iter().map(|p| p["id"].clone()).collect();
    if d["occurrences"].is_array() {
        first(&mut out, "occurrences", &d["occurrences"], elsewhere);
    }
    out
}

pub fn proposed(made: &Value) -> Value {
    let q = &made["proposal"];
    let d = difference(&q["difference"]);
    let out = json!({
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
    });
    with_origins(out, q)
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

/// Why a package was not what it says, in one line.
pub(crate) fn amiss(why: Refused) -> String {
    match why {
        Refused::Canceled => "the check was stopped".into(),
        Refused::Faults(all) => {
            let all: Vec<String> = all.into_iter().map(|f| f.message).collect();
            all.join(" ")
        }
    }
}

/// What a package holds once it is opened and everything in it made and measured again.
pub fn packed(on_disk: &[u8], revision: &str, content_hash: &str) -> Result<Value, Trouble> {
    let opened = verify(on_disk, &Ctx::new()).map_err(|why| Trouble::Altered(amiss(why)))?;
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
        description = "Start a project of parts designed freely: give the whole model at once, not one call for each point or feature. It has named parameters with units, parts made of closed profiles that are extruded, revolved, cut, joined and patterned, and occurrences that place the parts, each any number of times, as a still assembly. cad_capabilities has the grammar, the operators and every limit. The kernel makes each part and measures it, and says which placed parts touch, stand apart or share room. A model that does not add up (a missing or circular reference, an open profile, a wrong unit) is refused with the problems found, each with its path, its feature and what to do about it, and nothing is stored or put right in silence. Once those are put right others may come to light: figures and shapes are looked at only where every field can be read. It stores the project as a draft, no revision and no file. Called again with the same name and model it gives the same project and makes no other; `sources` are not taken then, cad_propose takes them.",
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
            let mut ask = json!({ "name": p.name, "model": p.model });
            if !p.sources.is_empty() {
                ask["sources"] = json!(p.sources);
            }
            let made = c.post("models", &ask)?;
            Ok(begun(c, Kind::Model, &made)?.into())
        })
        .await
    }
}
