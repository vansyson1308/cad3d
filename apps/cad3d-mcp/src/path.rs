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

use crate::brief;
use crate::link::{Caller, Trouble};
use crate::model;
use crate::motion::moving;
use crate::server::{Answer, Cad};
use crate::tools::{
    Kind, LEFT_OUT, SCOPE, SCOPE_TOO, SETTING, STATUS, Set, TARGET_SOURCES, array, begun, shape,
};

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
    /// With `project` and `version`, and only once the user has said they want it so: the name of a
    /// new project to put the mechanism in, at most 80 characters. `project` is not touched, and the
    /// new one begins as a draft that nobody approved, without what was added to `project` by hand.
    #[serde(default)]
    #[schemars(length(min = 1, max = 80))]
    branch_name: Option<String>,
    /// What the mechanism has to keep to, by name, e.g. {"camDiameterMm": 90, "rollerRadiusMm":
    /// [4, 6], "pressureAngleDeg": 30}. Send only what the user gave: what is left out the program
    /// takes for itself and says so in `chosen`.
    #[serde(default)]
    limits: Map<String, Value>,
    #[serde(default)]
    budget: Budget,
    /// Who gave the target and the limits, for those you can show it of. Where not all of a target
    /// came from the user, say it place by place: {"target.segments.ab.xy": {"by": "user",
    /// "evidence": "point B of their drawing"}, "target.segments.*.to": {"by": "agent", "evidence":
    /// "30 degrees each"}, "limits.camDiameterMm": {…}}. "target" alone is a word on the whole and
    /// leaves every place in it unknown. cad_capabilities tells the places under projectKinds, kind
    /// parametric, path.sources. It is kept and shown as what a program said.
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
    /// Even angles counted as a drive counts its steps: angle k is from + k * num / den degrees, for
    /// k from 0 to count - 1, of any turn. `atGrid` tells x, y and z of the tool there, and nothing of
    /// what was wanted. E.g. {"num": 9, "den": 80, "count": 3200} is a turn of 3200 steps.
    #[serde(default)]
    grid: Option<Grid>,
    /// Leave `proof` out: `summary` has its status, its figures and each segment in short.
    #[serde(default)]
    brief: bool,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Grid {
    /// The first angle, degrees; 0 unless given.
    #[serde(default)]
    from: f64,
    #[schemars(range(min = 1))]
    num: u32,
    #[schemars(range(min = 1))]
    den: u32,
    #[schemars(range(min = 1, max = 6400))]
    count: u32,
}

/// What a program can know of ways before it asks. It is the same with no workbench open.
pub fn kind() -> Value {
    let mut out = path_api::limits();
    out["grammar"] = json!({
        "target": "{schema: \"hsa.path-target/v1\", title?, frame: ID, tool: ID, units: {length: \"mm\", angle: \"deg\"}, turn: \"ccw_seen_from_plus_z\", law: \"poly345\", start: {angle, at: [x,y,z]}, segments: [{id, kind: draw|travel|lower|lift|dwell, to: angle, at: [x,y,z]}, …], levels: {drawing, clear}, tolerance?}. Each segment goes from the end of the one before to `at`, each coordinate by s(u) = 10u³ - 15u⁴ + 6u⁵ of the part u of its angles; two equal ends are a rest. The last ends 360 degrees after the start and where it began. frame and tool are ids of your choice: the part that stands still and the probe get them. clear is the least height while it travels, as the user gave it, and has to be proved at every angle: travel some hundredths of a mm higher or more, and never lower clear to make room.",
        "block": "A model keeps it in its `target` block, part of its contentHash: `frame` is the placed part whose axes the points are in, `tool` the probe that is to go there. The solver never reads it.",
        "cam_roller": "{type, cam: side, roller: side, radius, kept: \"ideal_return\", maxPressureAngle?: 30, min?, max?}: a round roller rests on the outer wall of a plate cam, read from the cam's solid at the height of the side's origin. The value is how far its axis is from the shaft's.",
        "point_on_plane": "{type, point: side, plane: side, kept: \"ideal_return\"}: the origin of point stays in the plane through the origin of plane, square to its axis: it hands one travel on and leaves the others free",
        "order": "cad_path_synthesize → cad_apply where it was a proposal → cad_path_check → cad_motion_scan of the whole turn → a person approves on the page → cad_save_revision → cad_motion_export",
    });
    out["sources"] = json!({
                "places": "target.start.angle|xy|z, target.segments.ID.kind|xy|z|to, target.levels.drawing|clear, target.tolerance.NAME. `target` alone is a word on the whole and says nothing of any place in it.",
                "many": "* stands for one step, at the end for all under it. The narrower goes before the wider.",
                "apart": "Of a drawing the user gave, with angles, lifts and a way back of your own, only the points and strokes are theirs. Say so place by place, with the target.",
                "example": {
                    "target.start.xy": { "by": "user", "evidence": "point A of their drawing" },
                    "target.segments.ab.kind": { "by": "user", "evidence": "stroke AB of their drawing" },
                    "target.segments.ab.xy": { "by": "user", "evidence": "point B of their drawing" },
                    "target.segments.*.kind": { "by": "agent", "evidence": "put between the strokes" },
                    "target.segments.*.to": { "by": "agent", "evidence": "30 degrees each" },
                    "target.segments.*.z": { "by": "agent", "evidence": "0.5 mm above the clear level" },
                    "target.segments.back.xy": { "by": "derived", "from": ["target.start.xy"], "evidence": "back to where it began" },
                },
                "mixed": "{by: \"mixed\", parts: {size: {by: \"user\", …}, origin: {by: \"agent\", …}}}: a size of theirs at a place you chose. Never told as the user's as a whole.",
                "nobody": "What you leave out is by default, and what follows by form (a lift keeps the point, a stroke the drawing level) is derived: both are noted by themselves.",
    });
    out["conventions"] = conventions();
    out["problemCodes"] = of_paths()
        .iter()
        .map(|(k, v)| ((*k).to_string(), json!(v)))
        .collect::<Map<_, _>>()
        .into();
    out
}

/// What is easily taken for something else, for whoever tells a user of a way or drives it.
fn conventions() -> Value {
    json!({
        "toolEnd": format!("The way is that of the origin of the probe `target.tool`, which cad_path_synthesize puts in the middle of the flat round end, {} mm across, of a rod. What is drawn is as wide as that end or what is put on it; no pen or holder is modelled. `setting.toolEnd` of cad_path_check tells it of this model.", path_api::TOOL_END),
        "base": "The work surface is the plane Z = levels.drawing of `target.frame`: in no model, so no scan looks at it. The underside of a synthesized base is level with the lowest place of the tool: a sheet lies beside the base, not under it. See `setting`.",
        "turning": "Angles grow counter-clockwise seen from +Z. Turned the other way the tool runs the same line from end to beginning, a lift for a lowering.",
        "rollers": "Joined `fixed` to their pins, being round and in the middle. That they can turn, friction and bearings are not looked at.",
        "return": "`kept: ideal_return` takes for granted that something always presses roller to cam and tool to lift. No spring, groove or force is modelled.",
        "homing": "The search for the home switch begins at an unknown angle, so the tool may go through any part of its turn, also at the work or through it. No clearance is proved for that. Tell the user before anything is driven: work or tool off while it homes.",
        "figures": "foundMm is the worst at the angles looked at; provedMm and gapAtLeastMm hold between them too. gapAtLeastMm is a lower bound, never told as more than 1, and no measured gap. cad_motion_solve proves nothing between the asked angles.",
        "oneTarget": "One end of one shaft is judged. Other outputs may be declared by hand and are scanned with the rest: `scope.notJudged` and `scope.otherProbes` name them, `scope.support` each joint that nothing shows to be held.",
    })
}

/// What to do about a target that travels at the very level it has to keep, or less than this over it.
const LITTLE_MM: f64 = 0.01;
const NO_ROOM: &str = "The target travels at the very height of levels.clear, or less than 0.01 mm over it. That can be kept and still not be proved between the angles, so cad_path_check may well say INCONCLUSIVE. If the height of travel is your own choice, raise it by some hundredths of a millimetre or more and synthesize again; if it is the user's, ask them. Never lower levels.clear to get past it: that is the user's requirement.";

/// What to say first of a mechanism that goes past the one it would take the place of.
const PAST: &str = "The new mechanism goes past the old one in the figures of `outgrown`, and this call names no limit for them. A model does not keep these limits, so nobody can tell from it whether the old one was made to any. If the user ever gave one, call again with it; if you do not know, ask them.";

/// What to do about a layer that fails: each fails for reasons of its own, and only one of them is
/// that the tool leaves its target.
fn failed(layer: &str) -> &'static str {
    match layer {
        "freedom" => {
            "freedom: the joints do not give one pose at every angle, so there is no way to judge. `problems` name the joint and the angle: put the joints right."
        }
        "nominal" => {
            "nominal: the tool leaves its target. `summary.broken` and `problems` name the check, the segment and the angle. Synthesize again from the target, or put the cam right that is named. Do not change the target or its tolerance to get past it."
        }
        "contact" => {
            "contact: a roller, a rest or a fixed joint is not held as it was declared, or a pressure angle is over its limit, whatever the way comes to. `problems` name each joint and the angle. A larger base or a longer stretch lowers a pressure angle; the limit is the user's to change."
        }
        _ => {
            "clearance: solids run into each other, or a joint goes past its bound. cad_motion_scan of this version names each pair and the angle."
        }
    }
}

/// What to do now, by what the proof in `e` comes to.
fn advice(e: &Value) -> String {
    let layers = &e["proof"]["layers"];
    let has = |code: &str| {
        let codes = array(&layers["clearance"]["codes"]);
        codes.iter().any(|k| k == code)
    };
    let fails = |l: &&str| layers[*l]["status"] == "FAIL";
    let all: Vec<&str> = brief::OF_PARTS
        .into_iter()
        .filter(fails)
        .map(failed)
        .collect();
    let touch = match has("path_touching") {
        true => {
            " Solids also touch where no contact is declared (path_touching): cad_motion_scan names each pair and the angle. Tell the user that too."
        }
        false => "",
    };
    if !all.is_empty() {
        return format!("It fails, in {}{touch}", all.join(" Also in "));
    }
    let unproved = !array(&e["summary"]["unproved"]).is_empty();
    let said = match e["proof"]["status"].as_str().unwrap_or_default() {
        "PASS" => {
            "It keeps to its target over the whole turn, in ideal geometry. Tell the user the worst figures and where they are, and what was not checked. Approving is theirs, on the workbench page."
        }
        _ if unproved => {
            "Neither passed nor failed: no angle that was looked at breaks a limit, and the proof between them has no room for the checks in `summary.unproved`; `says` of each tells how much it takes. Do not call it passed or failed. Never lower levels.clear or widen a tolerance to get past it: they are the user's. Where the height of travel was your own choice, raise that in the target and synthesize again."
        }
        _ if has("path_unchecked") => {
            "The way is judged, the solids are not: run cad_motion_scan of the whole turn, then ask again. Do not call it passed yet."
        }
        _ => {
            "It is not proved: see the codes of each layer and `unproved`. Tell the user what is open; do not call it passed."
        }
    };
    format!("{said}{touch}")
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
        "travel",
        "scope",
        "setting",
    ] {
        out[k] = s[k].clone();
    }
}

#[tool_router(router = path_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Give the way a tool is to go and get back a mechanism that takes it along: one shaft with three plate cams on it, whose rollers push stacked slides that end in the one tool, as real solids with declared joints. Give a `name` for a new project, or a `project` with its `version` for a proposal in place of its whole model, which changes nothing until cad_apply. Where somebody added to that model or changed it by hand, or it was made to a limit you do not name again, the call is refused with `would_lose_work` and all that would be lost, since the new mechanism does not have it. The target is held to its schema first and refused with every fault and its place. It tries sizes within `limits` in a fixed order and takes the smallest mechanism that keeps to all of them; `search` says how many were tried and `chosen` every figure with who set its limit. When nothing fits, `path_infeasible` means it is proved for this kind of mechanism, with the segment, the angle, the figure needed and the limit it breaks; `search_exhausted` means only that the tried ones do not fit. It never changes the target or a limit to get through. The way it takes is not proved by this: ask cad_path_check, and cad_motion_scan for collisions. It is ideal motion: no force, spring, wear, play or strength.",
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
            ("travel", "object|null", "How high the target travels over its own levels.clear: leastMm, clearMm, roomMm. With less than 0.01 mm of room cad_path_check may not come to a pass."),
            ("problems", "array", "What the review found, blocking or not."),
            ("branchedFrom", "object?", "Of a project made with branchName: the project, version and contentHash it was made beside, and leftBehind with `lost` and `limits`, what the old one has and this one has not."),
            ("outgrown", "array?", "With `project`: the figures in which the new mechanism goes past the old one while this call names no limit for them: limit (roomMm, camDiameterMm or curvatureMm), was, now. The model does not keep these limits, so whether the old one was made to them cannot be told."),
            ("changes", "object?", "Of a proposal: label, opened locks, and what differs from the draft in short."),
            ("valueOrigins", "object?", "Who gave the target as a whole and each parameter."),
            TARGET_SOURCES,
            SCOPE_TOO,
            ("setting", "object|null?", "Where the tool ends and what stands beside the work, as cad_path_check tells it."),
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
                (Some(name), None, None) if p.branch_name.is_none() => ask["name"] = json!(name),
                (None, Some(text), Some(version)) => {
                    ask["project"] = json!(moving(c, text)?.id);
                    ask["version"] = json!(version);
                    ask["unlock"] = json!(p.unlock_paths);
                    ask["branch"] = json!(p.branch_name);
                }
                _ => return Err(bad("Give name for a new project, or project and version for a proposal to that project. branchName goes with project and version.")),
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
                    "targetSources": told["targetSources"],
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
                    "targetSources": told["targetSources"],
                    "next": "The project is a draft. cad_path_check tells where the tool really goes; then cad_motion_scan the whole turn. Tell the user what was chosen for them and the assumptions. Approving is theirs, on the workbench page.",
                })
            };
            found(&mut out, &made["synthesis"]);
            let grown = &made["synthesis"]["outgrown"];
            if !array(grown).is_empty() {
                out["outgrown"] = grown.clone();
                let next = out["next"].as_str().unwrap_or_default();
                out["next"] = json!(format!("{PAST} {next}"));
            }
            if made["branchedFrom"].is_object() {
                out["branchedFrom"] = made["branchedFrom"].clone();
            }
            if made["synthesis"]["travel"]["roomMm"].as_f64().is_some_and(|mm| mm < LITTLE_MM) {
                let next = out["next"].as_str().unwrap_or_default();
                out["next"] = json!(format!("{NO_ROOM} {next}"));
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Find out where a mechanism really takes its tool and hold that to its target. The way comes from the solids and the joints alone, each cam's wall read from its solid and each roller's radius from its own; only then is it compared, at the same angle and never with the nearest point of the line. It looks at every 0.1 degree of a turn, both sides of every end of a segment, odd angles and three turns, and bounds the way between them by proof, so one angle that is off cannot hide. `summary` has all the figures of that: of each check what was found and where, the limit, the room left and what is proved of every angle, and of each segment the farthest off and the least and the most z, so there is no need to ask for angles to find them. `brief` has the status of the layers and what was not checked in the place of the long `proof`: hsa.path-proof/v1 with `layers` each PASS, FAIL, INCONCLUSIVE or BLOCKED with codes, and `cams` with the pressure angle and curvature that were measured. Without a whole scan of the solids, clearance is BLOCKED: run cad_motion_scan, then ask again. The layers of steps, time and lost steps are BLOCKED here: they need a trace of the drive. It may be asked of a draft, a proposal or a revision that nobody approved. Nothing is written.",
        output_schema = shape(&[
            ("project", "string", "The project's id."),
            ("version", "integer", "The version it is at now."),
            ("of", "string", "What was asked about: draft, a revision's id or a proposal's."),
            ("contentHash", "string", "The code of the model it was worked out from."),
            ("targetSha256", "string", "The code of the target it was held to."),
            ("outdated", "boolean", "A proposal the project has moved on from."),
            ("summary", "object", "hsa.path-summary/v1. status is made of the layers in `statusOf`; broken, unproved and unchecked name the limits that do not hold: unchecked are limits that no angle could be held to, and not what is left out of all this, which notChecked tells. zClear is of travels alone: in a lift or a lowering the tool is lower than that, as zLeastMm of its segment tells. checks: stands is held, broken (an angle breaks the limit), unproved (none that was looked at does, and the proof between them lacks room), unchecked or none (no such segment); foundMm with its angle `at` and segment; provedMm holds at every angle and has no angle; bound says whether limit and proof are the most or the least it may be; roomMm below 0 is beyond the limit; says, where it does not hold, is for the user. segments: columns and one row for each, open naming its checks that do not hold."),
            ("layers", "object?", "With `brief`: the status of each layer of the proof, also of those that need a trace of the drive. `layerCodes` has the codes of each that has any, `whys` in words why one that the model alone settles is no plain pass, `problems` each code with its place and the worst angle, of `problemsInAll`, and `unproved` the stretches without a proof."),
            ("layerCodes", "object?", "See layers."),
            ("whys", "object?", "See layers."),
            ("problems", "array?", "See layers."),
            ("problemsInAll", "integer?", "See layers."),
            ("unproved", "object?", "See layers."),
            ("notChecked", "array?", "With `brief`: what nothing here looked at. Tell the user."),
            SCOPE,
            SETTING,
            LEFT_OUT,
            ("proof", "object?", "Not with `brief`. hsa.path-proof/v1. Its geometry.files are empty and samples.file is null: nothing was written down. The one to refer to is in the package of cad_motion_export."),
            ("asked", "object?", "Of `angles`: how many, and the farthest off among them in mm."),
            ("atAngles", "array?", "With `tell`: angle, angleWithin the turn, poseHash, wanted, reached, off."),
            ("atGrid", "object?", "With `grid`: from, num, den, count, columns, and in `rows` where the tool is by the solids and joints, one for each k."),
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
                        "grid": p.grid,
                    }),
                ),
            )?;
            let next = advice(&e);
            let mut out = json!({
                "project": e["id"],
                "version": e["version"],
                "of": e["of"],
                "contentHash": e["contentHash"],
                "targetSha256": e["targetSha256"],
                "outdated": !e["madeFromVersion"].is_null(),
                "summary": e["summary"],
                "scope": e["scope"],
                "setting": e["setting"],
                "proof": e["proof"],
                "next": next,
            });
            if p.brief {
                brief::way(&mut out);
            }
            for k in ["asked", "atAngles", "atGrid"] {
                if !e[k].is_null() {
                    out[k] = e[k].clone();
                }
            }
            Ok(out.into())
        })
        .await
    }
}
