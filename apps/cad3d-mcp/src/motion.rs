//! The tools that ask how a parametric project moves. They write nothing into it: a pose is worked
//! out for the angle named, from the joints the model declares, and is gone with the answer.

use plate_studio::motion_api::{MAX_ANGLES, MAX_TRIED};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::link::{Caller, Trouble};
use crate::server::{Answer, Cad};
use crate::tools::{At, Kind, STATUS, array, find, last, only, shape};

/// The most poses one answer gives with every transform.
const MAX_WHOLE: usize = 24;
/// The most poses one answer gives by their probes and joints alone.
const MAX_BRIEF: usize = 100;

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Range {
    /// The first angle, in degrees.
    from: f64,
    /// The last one. It is among the angles where the step meets it.
    to: f64,
    /// Degrees from one to the next, above 0.
    step: f64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Solve {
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
    /// Angles of the driver in degrees, in any order, each solved on its own: at most 361. With
    /// neither angles nor range the mechanism alone is told: whether its joints settle it.
    #[serde(default)]
    #[schemars(length(max = 361))]
    angles: Vec<f64>,
    /// Evenly spaced angles in place of `angles`, at most 3601: the summary is over all of them.
    #[serde(default)]
    range: Option<Range>,
    /// The first of the asked poses to give, from 0; `asked.next` of an answer says how to go on.
    #[serde(default)]
    offset: usize,
    /// How many poses to give: at most 100, or 24 with `transforms`. 24 unless given.
    #[serde(default)]
    #[schemars(range(max = 100))]
    limit: Option<usize>,
    /// Also give where every placed part stands: origin and rotation by rows, from its own file to
    /// the assembly.
    #[serde(default)]
    transforms: bool,
    /// Also try the solids against each other at each asked angle, at most 24. It says nothing of
    /// the way between the angles: cad_motion_scan does.
    #[serde(default)]
    geometry: bool,
}

/// How joints are written, briefly.
pub fn grammar() -> Value {
    json!({
        "motion": "A block of the model beside parameters, parts and occurrences: {schema: \"hsa.motion/v1\", title?, ground: [PLACED_ID, …], joints: {ID: joint}, driver: {joint: ID, from, to, speed?}, probes?: {ID: probe}, contacts?: {ID: contact}}. PLACED_ID is an occurrence, or ID.k for copy k of a pattern. The parts have to be placed in one pose of the mechanism: where they are is not put right for you.",
        "side": "{on: PLACED_ID, origin?: [x,y,z], axis?: [0,0,1], x?: [1,0,0]} in the axes of the part's own file, before it is placed. axis is the joint's axis and x the direction its value is counted from, square to axis.",
        "joint": {
            "fixed": "{type, base: {on}, moving: {on}}: the two stay as they are placed",
            "revolute": "{type, base: side, moving: side, min?, max?}: the origins meet, the axes agree, the value is the angle from x of base to x of moving about the axis, right-handed, in degrees",
            "prismatic": "{type, base: side, moving: side, min?, max?}: no turn, the value is how far the origin of moving is from the origin of base along the axis, in mm",
            "pin_in_slot": "{type, pin: side, slot: side, min?, max?}: the pin's axis stays on the slot's middle line, which runs along x of slot; the value is how far along it, in mm. It is a relation of lines: whether the solids fit is told by their shapes, not by this.",
        },
        "driver": "One revolute joint, turned from `from` to `to` degrees. speed, degrees per second, only gives each angle a time.",
        "probe": "{on: PLACED_ID, point?: [x,y,z], in?: PLACED_ID}: a point of a part to be told at each pose, in the assembly and, with in, in the axes of another part",
        "contact": "{between: [PLACED_ID, PLACED_ID], region: {on: PLACED_ID, origin?, axis?, radius, from, to}, depth?: 0.02}: a place where the two may touch or, no deeper than depth, share room. Anything of the pair outside it counts as a collision.",
        "change": "cad_propose with `set` as for the rest of the model, e.g. {\"motion.driver.to\": 180}. A whole `model` in place of one that has a motion block has to bring the block too, or null to take it away: otherwise it is refused with block_dropped.",
    })
}

/// One pose, without the places of the parts unless they were asked for.
fn pose(p: &Value, transforms: bool) -> Value {
    let mut out = p.clone();
    if !transforms && let Some(o) = out.as_object_mut() {
        o.remove("parts");
    }
    if let Some(near) = out["geometry"].get_mut("near") {
        *near = json!(last(near, usize::MAX, |p| only(
            p,
            &["a", "b", "contact", "gapMm", "sharedMm3"]
        )));
    }
    out
}

/// A project that moves, or a refusal in words for any other.
pub(crate) fn moving(c: &Caller, text: &str) -> Result<At, Trouble> {
    let at = find(c, text)?;
    if at.kind == Kind::Model {
        return Ok(at);
    }
    let message = "Only a parametric project declares joints and can be asked how it moves.";
    let told = json!({ "code": "badRequest", "message": message });
    Err(Trouble::Refused(400, told))
}

fn refused(message: String) -> Trouble {
    Trouble::Refused(422, json!({ "code": "limit_exceeded", "message": message }))
}

#[tool_router(router = motion_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Work out where the parts of a parametric project stand when its driving shaft is at given angles, from the joints its `motion` block declares and from nothing else. Any angle of the driver's range can be asked, in any order, and the same angle always gives the same pose. With no angles it tells whether the joints settle the mechanism: its freedoms without and with the driver, what stays free, which joints repeat each other, how far each joint travels over the whole range and where. An answer holds the driver's angle, the probes in mm, each joint's value and what is left of its equations, in mm and degrees; `transforms` adds the place of every part, `geometry` tries the solids at those angles. A joint past its limit, a part nothing holds or joints that contradict each other are problems with a code, never put right in silence. It is ideal motion: no force, play, tolerance or motor. Nothing is stored and no revision or approval changes. `states` keeps apart what was solved, what was tried on the solids, and what nobody measured.",
        output_schema = shape(&[
            ("schema", "string", "hsa.motion-result/v1."),
            ("project", "string", "The project's id."),
            ("version", "integer", "The version it is at now."),
            ("of", "string", "What was asked about: draft, a revision's id or a proposal's."),
            ("contentHash", "string", "The code of the model it was worked out from."),
            ("status", "string", STATUS),
            ("outdated", "boolean", "A proposal the project has moved on from."),
            ("states", "object", "kinematicSolved, geometryVerified (only the asked angles), pathCoverage (none: use cad_motion_scan), commandSource, physicallyMeasured (always false)."),
            ("mechanism", "object", "Its joints with what each may and does travel, the driver, its freedoms, the solver."),
            ("problems", "array", "What is wrong with the mechanism over its whole range."),
            ("asked", "object", "How many angles were asked, which are given, and `next`, the offset to go on from."),
            ("summary", "object", "Over all asked angles: solved and not, the largest and mean residual, where each probe went."),
            ("poses", "array", "One for each angle given: angle, seconds with a speed, probes, joints, residualMm, residualDeg, parts with transforms, geometry. `solved` false has its problem and no pose."),
            ("notChecked", "array", "What nothing here looks at."),
        ]),
        annotations(
            title = "Solve the motion of a mechanism",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_motion_solve(
        &self,
        Parameters(p): Parameters<Solve>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let most = if p.transforms { MAX_WHOLE } else { MAX_BRIEF };
            let limit = p.limit.unwrap_or(MAX_WHOLE);
            if limit > most {
                return Err(refused(format!(
                    "At most {most} poses in one answer{}. Go on with offset.",
                    if p.transforms { " with transforms" } else { "" }
                )));
            }
            if p.angles.len() > 361 {
                let m = format!("At most 361 angles by name. A range takes {MAX_ANGLES}.");
                return Err(refused(m));
            }
            if p.geometry && p.angles.len() > MAX_TRIED {
                let m = format!("Solids are tried at no more than {MAX_TRIED} angles in one call.");
                return Err(refused(m));
            }
            let at = moving(c, &p.project)?;
            let e = c.post(
                &at.path("motion/solve"),
                &json!({
                    "version": p.version,
                    "contentHash": p.content_hash,
                    "revision": p.revision,
                    "proposal": p.proposal,
                    "angles": p.angles,
                    "range": p.range,
                    "offset": p.offset,
                    "limit": limit,
                    "geometry": p.geometry,
                }),
            )?;
            let poses: Vec<Value> = array(&e["poses"])
                .iter()
                .map(|v| pose(v, p.transforms))
                .collect();
            Ok(json!({
                "schema": e["schema"],
                "project": e["id"],
                "version": e["version"],
                "of": e["of"],
                "contentHash": e["contentHash"],
                "status": e["status"],
                "outdated": !e["madeFromVersion"].is_null(),
                "states": e["states"],
                "mechanism": e["mechanism"],
                "problems": e["problems"],
                "asked": e["asked"],
                "summary": e["summary"],
                "poses": poses,
                "notChecked": e["notChecked"],
            })
            .into())
        })
        .await
    }
}
