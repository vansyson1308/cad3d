//! What a package of a motion holds besides, where its model has a target: what was wanted, where the
//! tool really goes, the one held against the other, and what another program needs to build the
//! mechanism up again without this one: every part as a STEP file in its own axes, the wall of every
//! cam as a drawing, and `assembly.json`, which tells where they stand and how they are joined.
//!
//! `assembly.json` holds nothing of the target but the ids of its frame and its tool, and no way of
//! anything: whoever solves it gets the way from the solids.

use lightdock::archive::{FileEntry, Packed, alike, pretty};
use lightdock::build::Failure;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::journey::same_table;
use crate::model::Model;
use crate::motion::JointOp;
use crate::moving::Study;
use crate::package::{Fault, Refused, fault};
use crate::proof::{Checked, Round, in_words_of};
use crate::record;
use crate::review::{Examined, plain, rows};
use crate::walk::FILE as SAMPLES;
use crate::{dxf, step};

pub const ASSEMBLY_SCHEMA: &str = "hsa.assembly/v1";
pub const TARGET: &str = "target.json";
pub const ERRORS: &str = "errors.csv";
pub const PROOF: &str = "path-proof.json";
pub const ASSEMBLY: &str = "assembly.json";

/// The codes a package can be refused with beside [`crate::journey::FAULTS`].
pub const FAULTS: [(&str, &str); 2] = [
    (
        "path_mismatch",
        "the target, the way of the tool, the proof or the assembly is not what the model comes to",
    ),
    (
        "drawing_mismatch",
        "a drawing is not the wall of the cam it is called after",
    ),
];

/// The file of the part `id`.
fn part_file(id: &str) -> String {
    format!("part_{id}.step")
}

/// The drawing of the wall that the joint `id` rolls on.
fn drawing_file(id: &str) -> String {
    format!("cam_{id}.dxf")
}

/// The parts of `m` that stand anywhere, and its joints of a cam and a roller.
fn solids(m: &Model) -> (Vec<&str>, Vec<&str>) {
    let stands = |id: &&String| m.occurrences.values().any(|o| o.part == **id);
    let parts = m.parts.keys().filter(stands).map(String::as_str);
    let joints = m.motion.iter().flat_map(|m| &m.joints);
    let cams = joints.filter(|(_, j)| matches!(j.op, JointOp::CamRoller { .. }));
    (parts.collect(), cams.map(|(id, _)| id.as_str()).collect())
}

/// What is in a package of `m` besides, whether or not there are solids in it: nothing where it has
/// no target.
pub fn names(m: &Model, with_solids: bool) -> Vec<String> {
    if m.target.is_none() {
        return Vec::new();
    }
    let data = [TARGET, SAMPLES, ERRORS, PROOF, ASSEMBLY];
    let mut out: Vec<String> = data.into_iter().map(String::from).collect();
    if with_solids {
        let (parts, cams) = solids(m);
        out.extend(parts.into_iter().map(part_file));
        out.extend(cams.into_iter().map(drawing_file));
    }
    out
}

/// The mechanism in numbers, for a program that has the STEP files and nothing else of it.
fn assembly(e: &Examined, s: &Study, with_solids: bool) -> Option<Value> {
    let t = e.model.target.as_ref()?;
    let facts = s.facts();
    // At angle 0, or where there is no such angle, as everything is placed.
    let zero = [0.0, s.plan.from]
        .into_iter()
        .find_map(|a| s.pose(a).ok())?;
    let file = |name: String| with_solids.then_some(name);
    let parts: Vec<Value> = (e.placed().iter().zip(&zero.bodies))
        .map(|(o, at)| {
            json!({
                "id": o.id,
                "part": o.part,
                "file": file(part_file(&o.part)),
                "origin": plain(at.t),
                "rotation": rows(at),
            })
        })
        .collect();
    // How far each of them goes is a part of the way, which is not told here.
    let mut joints = facts["joints"].clone();
    for j in joints.as_array_mut().into_iter().flatten() {
        if let Some(j) = j.as_object_mut() {
            j.remove("least");
            j.remove("most");
        }
    }
    let bodies = &s.plan.mechanism.bodies;
    let probes: Vec<Value> = (s.plan.watched.iter())
        .map(|w| {
            json!({
                "id": w.id,
                "on": bodies[w.body].id,
                "point": plain(w.point),
                "in": w.within.map(|b| &bodies[b].id),
            })
        })
        .collect();
    let cams: Vec<Value> = (s.plan.rolled.iter())
        .map(|r| {
            let j = &s.plan.mechanism.joints[r.joint];
            json!({
                "joint": j.id,
                "cam": bodies[j.a].id,
                "roller": bodies[j.b].id,
                "rollerRadius": r.radius,
                "drawing": file(drawing_file(&j.id)),
            })
        })
        .collect();
    Some(json!({
        "schema": ASSEMBLY_SCHEMA,
        "contentHash": e.content_hash,
        "lengthUnit": "mm",
        "angleUnit": "deg",
        "frame": t.frame,
        "tool": t.tool,
        "ground": facts["ground"],
        "driver": facts["driver"],
        "zero": { "angle": zero.angle, "poseHash": crate::moving::pose_hash(&e.content_hash, zero.angle) },
        "parts": parts,
        "joints": joints,
        "probes": probes,
        "cams": cams,
        "contacts": facts["regions"],
        "reads": {
            "file": "one solid, called as `part`, in the axes of the part. In a STEP file of a pose the solid that stands as `id` is called `id`",
            "parts": "at the angle zero.angle: a point p of the file is at rotation*p + origin, rotation given by rows. To put a pose back to it, move every part from its place there to this one",
            "anchors": "each side of a joint in the axes of the part it is `on`: origin, axis and x. At every pose: revolute, origins and axes on each other, the angle from x of base to x of moving; prismatic, no turn, the origin of moving on the axis of base; pin_in_slot, the axis of pin meets the line through the slot's origin along its x; point_on_plane, the origin of point in the plane through the origin of plane square to its axis; fixed, the two as at zero",
            "cam_roller": "the axis of the roller side is as far from the cam's solid as `radius`, on the plane through the origin of the cam side square to its axis. The outline is that of the solid there; the drawing is the same outline, its origin that of the cam side, its x along x of that side, seen against the axis",
            "driver": "the angle of the joint `joint`, degrees, counter-clockwise seen from the tip of its axis",
            "tool": "the probe called as `tool`: where it is, is `point` in the axes of `on`, told in those of `in`",
        },
        "physicallyMeasured": false,
    }))
}

/// Everything of it but the proof and the solids, which go by codes of what is written down.
pub fn data(e: &Examined, s: &Study, way: &Checked, with_solids: bool) -> Vec<Packed> {
    let Some(t) = &way.target else {
        return Vec::new();
    };
    let table = |t: Option<String>| t.unwrap_or_default().into_bytes();
    vec![
        (TARGET.into(), None, t.bytes()),
        (SAMPLES.into(), None, table(way.table.clone())),
        (ERRORS.into(), None, table(way.errors())),
        (
            ASSEMBLY.into(),
            None,
            pretty(&assembly(e, s, with_solids).unwrap_or_default()),
        ),
    ]
}

/// The parts and the walls, each in its own axes.
pub fn geometry(ctx: &Ctx, e: &Examined, s: &Study) -> Result<Vec<Packed>, Failure> {
    let mut out: Vec<Packed> = Vec::new();
    for p in e.parts.iter().filter(|p| p.quantity > 0) {
        let missing = || lightdock::step::wrong("Viết STEP", vec![format!("thiếu khối {}", p.id)]);
        let body = p.body.as_deref().ok_or_else(missing)?;
        let text = step::part(ctx, &p.id, body)?;
        out.push((part_file(&p.id), None, text.into_bytes()));
    }
    for (id, wall) in walls(s) {
        out.push((drawing_file(id), None, dxf::write(wall).into_bytes()));
    }
    Ok(out)
}

/// Each joint of a cam with the wall that was read of its solid.
fn walls(s: &Study) -> impl Iterator<Item = (&str, &kinematics::cam::Curve)> {
    // Those of the solver have their walls; the plan was made before there were solids.
    let plan = &s.plan.mechanism;
    let m = s.solver.as_ref().map_or(plan, |s| s.mechanism());
    (m.joints.iter()).filter_map(|j| Some((j.id.as_str(), &j.cam.as_ref()?.wall)))
}

/// The proof that goes with `files`, which names those it rests on by their codes. `scan` is the
/// report that lies beside it.
pub fn proof(
    way: &Checked,
    (project, revision): (&str, Option<&str>),
    scan: &Value,
    files: &[FileEntry],
) -> Option<Value> {
    let code = |name: &str| {
        let f = files.iter().find(|f| f.path == name)?;
        Some(f.sha256.clone())
    };
    let solid = |f: &&FileEntry| f.path.ends_with(".step") || f.path.ends_with(".dxf");
    let round = Round {
        project,
        revision,
        files: files
            .iter()
            .filter(solid)
            .map(|f| (f.path.clone(), f.sha256.clone()))
            .collect(),
        samples: code(SAMPLES),
        sources: code(record::FILE),
    };
    way.proof(scan, &round)
}

/// What of the files `get` hands out is other than the model comes to. `due` is [`data`] of it, and
/// `proof` what [`proof`] makes of the codes in the package.
pub fn amiss<'a>(
    ctx: &Ctx,
    (e, s): (&Examined, &Study),
    get: &dyn Fn(&str) -> &'a [u8],
    due: &[Packed],
    proof: &Value,
    with_solids: bool,
) -> Result<Vec<Fault>, Refused> {
    let mut wrong = Vec::new();
    for (name, _, ours) in due {
        let is = get(name);
        let same = match name.as_str() {
            TARGET => is == ours.as_slice(),
            SAMPLES | ERRORS => same_table(is, &String::from_utf8_lossy(ours)),
            ASSEMBLY => says(is, &serde_json::from_slice(ours).unwrap_or_default()),
            _ => continue,
        };
        if !same {
            let m = format!("{name} khác kết quả tính lại từ mô hình.");
            wrong.push(fault("path_mismatch", Some(name), m));
        }
    }
    let theirs = serde_json::from_slice(get(PROOF)).unwrap_or_default();
    if !alike(&theirs, &in_words_of(&theirs, proof.clone())) {
        let m = format!("{PROOF} khác bằng chứng tính lại từ mô hình và các tệp trong gói.");
        wrong.push(fault("path_mismatch", Some(PROOF), m));
    }
    if !with_solids {
        return Ok(wrong);
    }
    for p in e.parts.iter().filter(|p| p.quantity > 0) {
        let (name, Some(body)) = (part_file(&p.id), p.body.as_deref()) else {
            continue;
        };
        match step::verify_part(ctx, get(&name), &p.id, body) {
            Ok(_) => {}
            Err(Failure::Canceled) => return Err(Refused::Canceled),
            Err(e) => wrong.push(fault("step_mismatch", Some(&name), format!("{name}: {e}."))),
        }
    }
    for (id, wall) in walls(s) {
        let name = drawing_file(id);
        if let Err(why) = dxf::verify(get(&name), wall) {
            let m = format!("{name}: {why}.");
            wrong.push(fault("drawing_mismatch", Some(&name), m));
        }
    }
    Ok(wrong)
}

fn says(is: &[u8], due: &Value) -> bool {
    serde_json::from_slice(is).is_ok_and(|is| alike(&is, due))
}

/// The code of the proof among `files`, for what refers to it.
pub fn proof_code(files: &[FileEntry]) -> Option<&str> {
    let f = files.iter().find(|f| f.path == PROOF)?;
    Some(&f.sha256)
}
