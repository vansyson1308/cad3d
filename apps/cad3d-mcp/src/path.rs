//! The tools for the way of a tool: one asks for a mechanism that takes it along a target, the other
//! where a mechanism really takes it. The first only puts something forward, as any change is put
//! forward. The second writes nothing.

use parametric::problem::of_paths;
use plate_studio::path_api;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::link::{Caller, Trouble};
use crate::model;
use crate::motion::moving;
use crate::server::{Answer, Cad};
use crate::tools::{Kind, STATUS, Set, array, begun, shape};

/// How many candidates may be tried.
#[derive(Debug, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    /// At most 20000; 4000 unless given.
    #[serde(default)]
    #[schemars(range(min = 1, max = 20000))]
    candidates: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Synthesize {
    /// The way the tool is to go, whole, a JSON object of the schema hsa.path-target/v1: mm and
    /// degrees, one turn of 360 degrees seen counter-clockwise from +Z, a start and segments that
    /// each end at an angle and a point. cad_capabilities tells it under projectKinds, kind
    /// parametric, path.
    target: Map<String, Value>,
    /// The name of a new project, at most 80 characters. Either this or `project`.
    #[serde(default)]
    #[schemars(length(min = 1, max = 80))]
    name: Option<String>,
    /// The id or exact name of a parametric project whose whole model the new mechanism is to take
    /// the place of, as a proposal.
    #[serde(default)]
    project: Option<String>,
    /// With `project`: the version you last read. If the project has gone on since, the call is
    /// refused with `conflict`.
    #[serde(default)]
    version: Option<u64>,
    /// What the mechanism has to keep to, by name, e.g. {"camDiameterMm": 90, "rollerRadiusMm":
    /// [4, 6], "pressureAngleDeg": 30}. Send only what the user gave: what is left out the program
    /// takes for itself and says so in `chosen`.
    #[serde(default)]
    limits: Map<String, Value>,
    #[serde(default)]
    budget: Budget,
    /// Who gave the target and the limits, for those you can show it of, as {"target": {"by":
    /// "user", "evidence": "their message with the table"}, "limits.camDiameterMm": {…}}. It is kept
    /// and shown as what a program said.
    #[serde(default)]
    #[schemars(schema_with = "model::claims")]
    sources: Set,
    /// With `project`: held places the user has allowed this change to touch, as the refusal lists
    /// them in `locked`.
    #[serde(default)]
    #[schemars(length(max = 100))]
    unlock_paths: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Check {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The version you last read. If the project has gone on since, the call is refused with
    /// `conflict`.
    #[serde(default)]
    version: Option<u64>,
    /// The contentHash you mean to ask about. Another content is refused with `stale_content`.
    #[serde(default)]
    content_hash: Option<String>,
    /// A saved revision such as "R2". Without it or a proposal, the draft.
    #[serde(default)]
    revision: Option<String>,
    /// A proposal's id.
    #[serde(default)]
    proposal: Option<String>,
    /// Angles of the shaft in degrees, of any turn and in any order, to look at besides those the
    /// check looks at by itself: at most 361.
    #[serde(default)]
    #[schemars(length(max = 361))]
    angles: Vec<f64>,
    /// Give where the tool is at each of `angles`, where it was wanted, and how far that is off.
    #[serde(default)]
    tell: bool,
}

/// What a program can know of ways before it asks. It is the same with no workbench open.
pub fn kind() -> Value {
    let mut out = path_api::limits();
    out["grammar"] = json!({
        "target": "{schema: \"hsa.path-target/v1\", title?, frame: ID, tool: ID, units: {length: \"mm\", angle: \"deg\"}, turn: \"ccw_seen_from_plus_z\", law: \"poly345\", start: {angle, at: [x,y,z]}, segments: [{id, kind: draw|travel|lower|lift|dwell, to: angle, at: [x,y,z]}, …], levels: {drawing, clear}, tolerance?}. Each segment goes from the end of the one before to `at`, each coordinate by s(u) = 10u³ - 15u⁴ + 6u⁵ of the part u of its angles; two equal ends are a rest. The last ends 360 degrees after the start and where it began. frame and tool are ids of your choice: the part that stands still and the probe get them. clear has to be proved at every angle of travel, so keep it below the height it travels at.",
        "block": "A model keeps it in its `target` block, part of its contentHash: `frame` is the placed part whose axes the points are in, `tool` the probe that is to go there. The solver never reads it: it goes by the solids and joints alone.",
        "cam_roller": "{type, cam: side, roller: side, radius, kept: \"ideal_return\", maxPressureAngle?: 30, min?, max?}: a round roller rests on the outer wall of a plate cam, read from the cam's solid at the height of the side's origin. The value is how far its axis is from the shaft's. `kept` says that something always presses them together: no spring is modelled.",
        "point_on_plane": "{type, point: side, plane: side, kept: \"ideal_return\"}: the origin of point stays in the plane through the origin of plane, square to its axis: it hands one travel on and leaves the others free",
        "order": "cad_path_synthesize → cad_apply where it was a proposal → cad_path_check → cad_motion_scan of the whole turn → a person approves on the page → cad_save_revision → cad_motion_export",
    });
    out["problemCodes"] = of_paths()
        .iter()
        .map(|(k, v)| ((*k).to_string(), json!(v)))
        .collect::<Map<_, _>>()
        .into();
    out
}

fn bad(message: &str) -> Trouble {
    Trouble::Refused(400, json!({ "code": "badRequest", "message": message }))
}

/// What the workbench answered of a way. One that was opened by a program from before targets has no
/// such address, and is told apart from a project that is not there.
fn heard(c: &Caller, answer: Result<Value, Trouble>) -> Result<Value, Trouble> {
    let none = matches!(&answer, Err(Trouble::Refused(404, e)) if e["code"] == "notFound");
    if none && c.get("meta").is_ok_and(|m| m["path"].is_null()) {
        return Err(Trouble::Shut(
            "The workbench that is open is of an older version, which knows no targets".into(),
        ));
    }
    answer
}

/// What there is to say of a mechanism that was found, beside the project or the proposal.
fn found(out: &mut Value, s: &Value) {
    for k in [
        "status",
        "targetSha256",
        "search",
        "chosen",
        "cams",
        "assumptions",
    ] {
        out[k] = s[k].clone();
    }
}

#[tool_router(router = path_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Give the way a tool is to go and get back a mechanism that takes it along: one shaft with three plate cams on it, whose rollers push stacked slides that end in the one tool, as real solids with declared joints. Give a `name` for a new project, or a `project` with its `version` for a proposal in place of its whole model, which changes nothing until cad_apply. The target is held to its schema first and refused with every fault and its place. It tries sizes within `limits` in a fixed order and takes the smallest mechanism that keeps to all of them; `search` says how many were tried and `chosen` every figure with who set its limit. When nothing fits, `path_infeasible` means it is proved for this kind of mechanism, with the segment, the angle, the figure needed and the limit it breaks; `search_exhausted` means only that the tried ones do not fit. It never changes the target or a limit to get through. The way it takes is not proved by this: ask cad_path_check, and cad_motion_scan for collisions. It is ideal motion: no force, spring, wear, play or strength.",
        output_schema = shape(&[
            ("status", "string", "synthesized."),
            ("project", "string", "The project's id."),
            ("page", "string?", "The address of a new project in the browser, for the user to open."),
            ("version", "integer", "The version the project is at. A proposal does not change it."),
            ("proposal", "string|null", "The proposal's id, for cad_apply. Null of a new project."),
            ("already", "boolean", "The project was there before this call, from the same name and the same model."),
            ("contentHash", "string", "The code of the mechanism with its target."),
            ("targetSha256", "string", "The code of the target alone."),
            ("reviewStatus", "string", STATUS),
            ("search", "object", "tried, fitting, budget, space (how many there are to try), over (how many went over which limit)."),
            ("chosen", "array", "Each figure that was chosen: id, value, unit, its limit, limitBy caller or program, source where the caller said who gave it, why."),
            ("cams", "array", "Of each cam: part, the coordinate it moves, `phase` (the parameter that turns it on the shaft), strokeMm, pressureAngleDeg, convexRadiusMm and hollowRadiusMm with angle and segment, undercut, crossesItself, seam, offExactMm. These are of its drawing; cad_path_check measures the solid."),
            ("assumptions", "array", "What it takes for granted, such as a return that is always held."),
            ("problems", "array", "What the review found, blocking or not."),
            ("changes", "object?", "Of a proposal: label, opened locks, and what differs from the draft in short."),
            ("valueOrigins", "object?", "Who gave the target and each parameter."),
            ("next", "string", "What to do now."),
        ]),
        annotations(
            title = "Make a mechanism for a path",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_path_synthesize(
        &self,
        Parameters(p): Parameters<Synthesize>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let mut ask = json!({ "target": p.target, "limits": p.limits, "budget": p.budget });
            if !p.sources.is_empty() {
                ask["sources"] = json!(p.sources);
            }
            match (&p.name, &p.project, p.version) {
                (Some(name), None, None) => ask["name"] = json!(name),
                (None, Some(text), Some(version)) => {
                    ask["project"] = json!(moving(c, text)?.id);
                    ask["version"] = json!(version);
                    ask["unlock"] = json!(p.unlock_paths);
                }
                _ => return Err(bad("Give name for a new project, or project and version for a proposal to that project.")),
            }
            let made = heard(c, c.post("models/synthesize", &ask))?;
            let q = &made["proposal"];
            let mut out = if q.is_object() {
                let told = model::proposed(&made);
                json!({
                    "project": q["project"],
                    "version": q["baseVersion"],
                    "proposal": q["id"],
                    "already": false,
                    "contentHash": q["contentHash"],
                    "reviewStatus": q["status"],
                    "problems": told["evaluation"]["problems"],
                    "changes": {
                        "label": q["label"],
                        "opened": q["opened"],
                        "warnings": q["warnings"],
                        "values": told["changedFigures"],
                        "changesInAll": told["difference"]["changesInAll"],
                    },
                    "valueOrigins": told["valueOrigins"],
                    "next": "Nothing is stored in the draft yet. cad_path_check with `proposal` tells where the tool really goes. If it is what the user wants, cad_apply it; then cad_motion_scan the whole turn. Approving is theirs, on the workbench page.",
                })
            } else {
                let told = begun(c, Kind::Model, &made)?;
                json!({
                    "project": told["project"],
                    "page": told["page"],
                    "version": told["version"],
                    "proposal": null,
                    "already": told["already"],
                    "contentHash": told["contentHash"],
                    "reviewStatus": told["status"],
                    "problems": told["evaluation"]["problems"],
                    "valueOrigins": told["valueOrigins"],
                    "next": "The project is a draft. cad_path_check tells where the tool really goes; then cad_motion_scan the whole turn. Tell the user what was chosen for them and the assumptions. Approving is theirs, on the workbench page.",
                })
            };
            found(&mut out, &made["synthesis"]);
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Find out where a mechanism really takes its tool and hold that to its target. The way comes from the solids and the joints alone, each cam's wall read from its solid and each roller's radius from its own; only then is it compared, at the same angle and never with the nearest point of the line. It looks at every 0.1 degree of a turn, both sides of every end of a segment, odd angles and three turns, and bounds the way between them by proof, so one angle that is off cannot hide. `proof` is hsa.path-proof/v1: `status` of all of it, `layers` each PASS, FAIL, INCONCLUSIVE or BLOCKED with codes, `checks` with the figure, its limit and the worst angle, `cams` with the pressure angle and curvature that were measured. Without a whole scan of the solids, clearance is BLOCKED: run cad_motion_scan, then ask again. The layers of steps, time and lost steps are BLOCKED here: they need a trace of the drive. It may be asked of a draft, a proposal or a revision that nobody approved. Nothing is written.",
        output_schema = shape(&[
            ("project", "string", "The project's id."),
            ("version", "integer", "The version it is at now."),
            ("of", "string", "What was asked about: draft, a revision's id or a proposal's."),
            ("contentHash", "string", "The code of the model it was worked out from."),
            ("targetSha256", "string", "The code of the target it was held to."),
            ("outdated", "boolean", "A proposal the project has moved on from."),
            ("proof", "object", "hsa.path-proof/v1. Its geometry.files are empty and samples.file is null: nothing was written down. The one to refer to is in the package of cad_motion_export."),
            ("asked", "object?", "Of `angles`: how many, and the farthest off among them in mm."),
            ("atAngles", "array?", "With `tell`: angle, angleWithin the turn, poseHash, wanted, reached, off."),
            ("next", "string", "What to do now."),
        ]),
        annotations(
            title = "Check a mechanism against its path",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_path_check(
        &self,
        Parameters(p): Parameters<Check>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let at = moving(c, &p.project)?;
            let e = heard(
                c,
                c.post(
                    &at.path("path"),
                    &json!({
                        "version": p.version,
                        "contentHash": p.content_hash,
                        "revision": p.revision,
                        "proposal": p.proposal,
                        "angles": p.angles,
                        "tell": p.tell,
                    }),
                ),
            )?;
            let layers = &e["proof"]["layers"];
            let failed = ["freedom", "nominal", "contact", "clearance"]
                .into_iter()
                .find(|l| layers[*l]["status"] == "FAIL");
            let unscanned = array(&layers["clearance"]["codes"])
                .iter()
                .any(|k| k == "path_unchecked");
            let next = match e["proof"]["status"].as_str().unwrap_or_default() {
                "PASS" => "It keeps to its target over the whole turn, in ideal geometry. Tell the user the worst figures and where they are, and what was not checked. Approving is theirs, on the workbench page.",
                _ if failed.is_some() => "It fails: the layer with status FAIL names its codes, `worst` and the checks the angle and the segment. Tell the user where it leaves the target. Do not change the target or its tolerance to get past it.",
                _ if unscanned => "The way is judged, the solids are not: run cad_motion_scan of the whole turn, then ask again. Do not call it passed yet.",
                _ => "It is not proved: see the codes of each layer and `unproved`. Tell the user what is open; do not call it passed.",
            };
            let mut out = json!({
                "project": e["id"],
                "version": e["version"],
                "of": e["of"],
                "contentHash": e["contentHash"],
                "targetSha256": e["targetSha256"],
                "outdated": !e["madeFromVersion"].is_null(),
                "proof": e["proof"],
                "next": next,
            });
            for k in ["asked", "atAngles"] {
                if !e[k].is_null() {
                    out[k] = e[k].clone();
                }
            }
            Ok(out.into())
        })
        .await
    }
}
