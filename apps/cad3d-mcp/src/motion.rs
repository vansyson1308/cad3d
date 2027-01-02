//! The tools that ask how a parametric project moves. They write nothing into it: a pose is worked
//! out for the angle named, from the joints the model declares, and is gone with the answer.

use parametric::{journey, scope};
use plate_studio::motion_api::{MAX_ANGLES, MAX_TRIED};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::brief;
use crate::link::{Caller, Trouble};
use crate::model;
use crate::server::{Answer, Cad};
use crate::tools::{
    At, Kind, LEFT_OUT, SCOPE, SCOPE_SHORT, STATUS, array, find, last, only, shape, shelved,
};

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
    /// Angles of the driver in degrees, in any order, each solved on its own: at most 361. Of an
    /// endless shaft any angle, of any turn. With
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
    /// Leave out the joints of the mechanism and of each pose that is solved within its limits.
    /// What is unsolved, past a limit or in the way is told all the same.
    #[serde(default)]
    brief: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scan {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The id of a scan this tool started, to hear how it goes. Without it, one is started, or the
    /// one of the same content and stretch is found again.
    #[serde(default)]
    scan: Option<String>,
    /// With `scan`: stop it. What it had shown so far is gone.
    #[serde(default)]
    cancel: bool,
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
    /// The first angle of the stretch, in degrees. The driver's first unless given.
    #[serde(default)]
    from: Option<f64>,
    /// The last one. The driver's last unless given.
    #[serde(default)]
    to: Option<f64>,
    /// How long to wait for the end, 0 to 25 seconds, 20 unless given. The scan goes on after.
    #[serde(default)]
    #[schemars(range(min = 0, max = 25))]
    wait_seconds: Option<f64>,
    /// The first pair to give, from 0. They come by status: overlap, inconclusive, touching,
    /// contact, clear. Within one status they do not come by gap: ask for all to find the least.
    #[serde(default)]
    offset: usize,
    /// How many pairs to give: 20 unless given, at most 100.
    #[serde(default)]
    #[schemars(range(max = 100))]
    limit: Option<usize>,
    /// Give only the pairs that are neither clear nor in a declared contact, with `leastProvedGap`
    /// of the others; status, conclusion, worst angle and what is not proved stay.
    #[serde(default)]
    brief: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Course {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The approved revision to write down, such as "R1". Left out only with `diagnostic`, for the
    /// draft.
    #[serde(default)]
    revision: Option<String>,
    /// Its contentHash, so that nothing else is written down in its place.
    content_hash: String,
    /// The angles of the path, evenly spaced, in degrees: at most 3601. The driver's whole way in
    /// steps of 1 degree unless given.
    #[serde(default)]
    range: Option<Range>,
    /// Up to 12 angles in degrees of which to write a STEP file each. Every file holds one pose.
    /// Of a model with a target, unless given: 0 and the angle where the tool is worst. Of any other
    /// model: none.
    #[serde(default)]
    #[schemars(length(max = 12))]
    steps: Option<Vec<f64>>,
    /// Write down what there is of a content that is not approved or has faults, to find what is
    /// wrong with it. The file says so in its name and has no STEP file in it.
    #[serde(default)]
    diagnostic: bool,
}

/// How joints are written, briefly.
pub fn grammar() -> Value {
    json!({
        "motion": "A block of the model: {schema: \"hsa.motion/v1\", title?, ground: [PLACED_ID, …], joints: {ID: joint}, driver: {joint: ID, from, to, speed?}, probes?: {ID: probe}, contacts?: {ID: contact}}. PLACED_ID is an occurrence, or ID.k for copy k of a pattern. The parts have to be placed in one pose of the mechanism: nothing moves them there for you.",
        "side": "{on: PLACED_ID, origin?: [x,y,z], axis?: [0,0,1], x?: [1,0,0]} in the axes of the part's own file, before it is placed. axis is the joint's axis and x the direction its value is counted from, square to axis.",
        "joint": {
            "fixed": "{type, base: {on}, moving: {on}}: the two stay as they are placed",
            "revolute": "{type, base: side, moving: side, min?, max?}: the origins meet, the axes agree, the value is the angle from x of base to x of moving about the axis, right-handed, in degrees",
            "prismatic": "{type, base: side, moving: side, min?, max?}: no turn: the axes and the x agree and the two origins lie on one line along the axis; the value is how far the origin of moving is from the origin of base along it, in mm",
            "pin_in_slot": "{type, pin: side, slot: side, min?, max?}: the pin's axis stays on the slot's middle line, which runs along x of slot; the value is how far along it, in mm. It is a relation of lines: whether the solids fit is told by their shapes, not by this.",
            "cam_roller, point_on_plane": "see path.grammar",
        },
        "driver": "One revolute joint, turned from `from` to `to` degrees. speed, degrees per second, only gives each angle a time. endless: true, with to = from + 360, for a shaft that goes round and round: any angle may then be asked.",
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
    Err(bad(
        "Only a parametric project declares joints and can be asked how it moves.",
    ))
}

/// What the workbench answered of a motion. One that was opened by a program from before joints has
/// no such address, and is told apart from a project or a scan that is not there.
fn heard<T>(c: &Caller, answer: Result<T, Trouble>) -> Result<T, Trouble> {
    let none = matches!(&answer, Err(Trouble::Refused(404, e)) if e["code"] == "notFound");
    if none && c.get("meta").is_ok_and(|m| m["motion"].is_null()) {
        return Err(Trouble::Shut(
            "The workbench that is open is of an older version, which knows no joints".into(),
        ));
    }
    answer
}

fn bad(message: &str) -> Trouble {
    Trouble::Refused(400, json!({ "code": "badRequest", "message": message }))
}

/// `text` where it can be a scan's id: it becomes a part of an address.
fn scan_id(text: &str) -> Result<&str, Trouble> {
    let known = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
    if (1..=64).contains(&text.len()) && text.bytes().all(known) {
        return Ok(text);
    }
    Err(bad("scan is an id that cad_motion_scan gave."))
}

fn refused(message: String) -> Trouble {
    Trouble::Refused(422, json!({ "code": "limit_exceeded", "message": message }))
}

#[tool_router(router = motion_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Work out where the parts of a parametric project stand when its driving shaft is at given angles, from the joints its `motion` block declares and from nothing else. Any angle of the driver's range can be asked, in any order, and the same angle always gives the same pose. With no angles it tells whether the joints settle the mechanism: its freedoms without and with the driver, what stays free, which joints repeat each other, how far each joint travels over the whole range and where. An answer holds the driver's angle, the pose's own code poseHash, the probes in mm, each joint's value and what is left of its equations, in mm and degrees; `transforms` adds the place of every part, `geometry` tries the solids at those angles. `summary` is over the asked angles alone and no more: ask a range over the whole way for how far a probe goes. A joint past its limit, a part nothing holds or joints that contradict each other are problems with a code, never put right in silence. It is ideal motion: no force, play, tolerance or motor. Nothing is stored and no revision or approval changes. `states` keeps apart what was solved, what was tried on the solids, and what nobody measured.",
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
            ("summary", "object", "Over all asked angles: solved and not, the largest and mean residual, where each probe went at them, not between them."),
            ("poses", "array", "One for each angle given: angle, angleWithin where that is of another turn of an endless shaft, poseHash, seconds with a speed, probes, joints, residualMm, residualDeg, parts with transforms, geometry. `solved` false has its problem and no pose."),
            ("notChecked", "array", "What nothing here looks at."),
            LEFT_OUT,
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
            let e = heard(
                c,
                c.post(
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
                ),
            )?;
            let poses: Vec<Value> = array(&e["poses"])
                .iter()
                .map(|v| pose(v, p.transforms))
                .collect();
            let mut out = json!({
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
            });
            if p.brief {
                brief::solved(&mut out);
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Find out whether parts of a parametric project run into each other anywhere on the driver's way, not only at angles that were looked at. Pieces of the way are proved clear with bounds on how far any point can go; where that does not settle it the exact solids are asked and the piece is halved. So two parts that meet only for a moment between two harmless ends are found. For each pair it tells: clear (proved apart over the whole stretch), contact (only inside a declared contact, no deeper than allowed), touching (they meet where no contact was declared), overlap (they share room: `first` is [from, to] of the piece in which it begins, `last` of the one in which it ends, `witness` an angle at which it was seen, and how much is shared there), or inconclusive with how many intervals and degrees are not proved. `coverage` is continuous only when every pair is settled by proof over the driver's whole range; never call a motion free of collisions from anything less. `proved` says the same of the stretch that was asked for alone. It can take seconds to minutes: the first call starts it and waits a little, then ask again with `scan` until `state` is done, or stop it with `cancel`. The result is of the contentHash it names; `isDraft` false means the draft has changed since. Nothing in the project changes. A person can approve a project that moves only after a whole scan without an overlap.",
        output_schema = shape(&[
            ("schema", "string", "hsa.motion-result/v1."),
            ("project", "string", "The project's id."),
            ("version", "integer", "The version it is at now."),
            ("contentHash", "string", "The code of the model that is scanned."),
            ("isDraft", "boolean", "Whether the draft is still that model."),
            ("revisions", "array", "The saved revisions that are that model."),
            ("scan", "object", "id, state (waiting, running, done, canceled, failed), progress 0 to 1, from, to, seconds."),
            ("result", "object?", "Once it is done, hsa.motion-scan/v1: coverage, proved, verdict, counts, unproved, pairs by status, the worst first and not by gap, with their intervals and witnesses, gapAtLeastMm being what is proved and never told as more than 1, joints within their limits or not with `values` as bounds that they never leave, often a little wider than what they reach, problems, notChecked."),
            ("conclusion", "object?", "What may be called passed, over the driver's whole way: status PASS, FAIL, INCONCLUSIVE or BLOCKED, and `layers` with the status and codes of each: freedom (one pose at every angle) and clearance (nothing runs into anything, every joint within its bounds). A person's approval does not change it. Call a motion passed only where status is PASS."),
            SCOPE,
            SCOPE_SHORT,
            LEFT_OUT,
            ("next", "string", "What to do now."),
        ]),
        annotations(
            title = "Scan a motion for collisions",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_motion_scan(
        &self,
        Parameters(p): Parameters<Scan>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let at = moving(c, &p.project)?;
            let limit = p.limit.unwrap_or(20);
            if limit > MAX_BRIEF {
                let m = format!("At most {MAX_BRIEF} pairs in one answer. Go on with offset.");
                return Err(refused(m));
            }
            // A short answer is made from all the pairs there are.
            let (offset, most) = match p.brief {
                true => (0, MAX_BRIEF),
                false => (p.offset, limit),
            };
            let wait = json!({
                "seconds": p.wait_seconds.unwrap_or(20.0),
                "offset": offset,
                "limit": most,
            });
            let told = match (&p.scan, p.cancel) {
                (Some(id), stop) => {
                    let id = scan_id(id)?;
                    match stop {
                        true => c.post(&at.path(&format!("motion/scan/{id}/cancel")), &json!({}))?,
                        false => heard(c, c.post(&at.path(&format!("motion/scan/{id}")), &wait))?,
                    }
                }
                (None, true) => return Err(bad("cancel needs the id of a scan in `scan`.")),
                (None, false) => heard(c, c.post(
                    &at.path("motion/scan"),
                    &json!({
                        "version": p.version,
                        "contentHash": p.content_hash,
                        "revision": p.revision,
                        "proposal": p.proposal,
                        "from": p.from,
                        "to": p.to,
                        "wait": wait,
                    }),
                ))?,
            };
            let next = match told["scan"]["state"].as_str().unwrap_or_default() {
                "waiting" | "running" => "Not through yet. Ask again with `scan` set to its id; there is no result until then.",
                "done" => match told["conclusion"]["status"].as_str().unwrap_or_default() {
                    "FAIL" if told["result"]["verdict"] != "overlap" => "It fails: see `conclusion.layers` and `result.joints`. Look at the angle there, then propose a change.",
                    "FAIL" => "Parts share room. Look at the pose at each `witness` with cad_motion_solve and cad_preview, then propose a change. It cannot be approved like this.",
                    "PASS" if !told["result"]["way"].is_null() => "Now ask cad_path_check again: its clearance counts this scan. Then tell the user what was found, with coverage and notChecked. Approving is theirs, on the workbench page.",
                    "PASS" => "Tell the user what was found, with coverage and notChecked. Approving is theirs, on the workbench page.",
                    _ => "It is not proved over the whole way: see `conclusion.layers` for what is missing. Tell the user which pairs, joints or stretch, and how many degrees; do not call it passed or free of collisions, whether or not it is approved.",
                },
                _ => "There is no result. Start another scan if it is still wanted.",
            };
            let mut out = json!({
                "schema": told["schema"],
                "project": told["id"],
                "version": told["version"],
                "contentHash": told["contentHash"],
                "isDraft": told["isDraft"],
                "revisions": told["revisions"],
                "scan": told["scan"],
                "result": told["result"],
                "conclusion": told["conclusion"],
                "scope": told["scope"],
                "next": next,
            });
            if p.brief {
                let mut pairs = array(&told["result"]["pairs"]).to_vec();
                let mut next = told["result"]["pairsGiven"]["next"].as_u64();
                while let (Some(from), Some(id)) = (next, told["scan"]["id"].as_str()) {
                    let ask = json!({ "seconds": 0, "offset": from, "limit": MAX_BRIEF });
                    let more = c.post(&at.path(&format!("motion/scan/{}", scan_id(id)?)), &ask)?;
                    pairs.extend_from_slice(array(&more["result"]["pairs"]));
                    next = more["result"]["pairsGiven"]["next"].as_u64();
                }
                brief::scanned(&mut out, &pairs, p.offset, limit);
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Write the motion of an approved revision down as files, into the export folder: the path of every probe and joint at evenly spaced angles as JSON and CSV, what is left of the joints' equations at each, the scan of the driver's whole way, and, for up to 12 angles in `steps`, a STEP file of that one pose. A STEP file never holds the motion. It waits for the scan where there is none yet; if that takes longer it is refused with `scan_running`: ask cad_motion_scan, then call again. With `diagnostic` it writes down any content, approved or not, for finding what is wrong: that file is named and labelled as not passed and holds no STEP. The package names the contentHash, the poseHash of every pose, each file's SHA-256, who gave the figures (sources.json) and what was not checked. Of a model with a target it also holds target.json, samples.csv (where the tool really goes), errors.csv, path-proof.json, assembly.json, every part as part_ID.step in its own axes and the wall of every cam as cam_JOINT.dxf; read them from the ZIP by name, no answer holds them. Approved is not proved: its `conclusion` says which, and one whose way is open is named and labelled so; `plate-studio verify` works everything in it out again, the scan too. The project itself does not change.",
        output_schema = shape(&[
            ("artifact", "object", "The file: id, sha256, bytes and where it is."),
            ("verified", "boolean", "Read back from the disk and every pose solved again; the scan was held to the approval's code and not run again."),
            ("project", "string", "The project's id."),
            ("revision", "string|null", "The revision, or null of a diagnostic one."),
            ("contentHash", "string", "The code of the model."),
            ("label", "string", "What to call the package."),
            ("statement", "string", "What it is and is not."),
            ("states", "object", "kinematicSolved, geometryVerified, pathCoverage, pathVerdict, commandSource, physicallyMeasured (always false)."),
            ("conclusion", "object|null", "What may be called passed, over the driver's whole way: status PASS, FAIL, INCONCLUSIVE or BLOCKED, and `layers` with the status and codes of each: freedom (one pose at every angle) and clearance (nothing runs into anything, every joint within its bounds). A person's approval does not change it. Call a motion passed only where status is PASS."),
            SCOPE,
            ("angles", "integer", "How many angles the path has."),
            ("poses", "array", "The STEP files: angle, poseHash, file, and where each part stands."),
            ("approval", "object|null", "The record of the person's approval, with the scan they saw; null of a diagnostic one."),
            ("files", "array", "The files inside, each with its size and checksum."),
            ("path", "object?", "Only of a model with a target: targetSha256, samplesSha256 and proofSha256, each of the bytes of the file, and status, that of path-proof.json."),
            ("notChecked", "array", "What it says nothing about."),
        ]),
        annotations(
            title = "Export a motion",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_motion_export(
        &self,
        Parameters(p): Parameters<Course>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let at = moving(c, &p.project)?;
            let zip = heard(
                c,
                c.ask(
                    "POST",
                    &at.path("motion/export"),
                    Some(&json!({
                        "revision": p.revision,
                        "contentHash": p.content_hash,
                        "range": p.range,
                        "steps": p.steps,
                        "diagnostic": p.diagnostic,
                    })),
                ),
            )?;
            shelved(c, &zip, |on_disk, artifact, _| {
                let opened = journey::verify_but_for_the_scan(on_disk, &Ctx::new())
                    .map_err(|why| Trouble::Altered(model::amiss(why)))?;
                let path = opened.path();
                let scope = scope::scope(&Ctx::new(), &opened.examined).ok().flatten();
                let m = opened.manifest;
                let revision = p.revision.filter(|_| !p.diagnostic);
                if m.revision != revision || m.content_hash != p.content_hash {
                    return Err(Trouble::Altered("it holds another motion".into()));
                }
                let whole = json!(m);
                let mut out = json!({
                    "artifact": artifact,
                    "verified": true,
                    "project": at.id,
                    "revision": whole["revision"],
                    "contentHash": whole["contentHash"],
                    "label": whole["label"],
                    "statement": whole["statement"],
                    "states": whole["states"],
                    "conclusion": whole["conclusion"],
                    "scope": scope,
                    "angles": m.course.angles.len(),
                    "poses": whole["poses"],
                    "approval": whole["approval"],
                    "files": whole["files"],
                    "notChecked": whole["notChecked"],
                });
                // Another model has no such place at all, as before there were targets.
                if let Some(path) = path {
                    out["path"] = path;
                }
                Ok(out)
            })
        })
        .await
    }
}
