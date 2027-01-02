//! The tools. Every one asks the workbench; what is done here is only to say it briefly and in
//! one shape, so that nothing about a design is worked out twice.

use std::collections::BTreeMap;
use std::sync::Arc;

use plate_studio::approval::contract;
use plate_studio::exports;
use plate_studio::http::Said;
use plate_studio::model::sha256_hex;
use plate_studio::package::verify;
use plate_studio::server::starting_spec;
use plate_studio::store::place;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::JsonObject;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use springrep::ctx::Ctx;

use crate::brief;
use crate::digit;
use crate::dock;
use crate::link::{Caller, Trouble, app, start_command, whole_page};
use crate::model;
use crate::server::{Answer, Cad, Told, WRITERS};

/// Figures by name. The names are the paths of the draft, such as `b.pitchX`.
pub(crate) type Set = BTreeMap<String, Value>;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

/// What cad_capabilities can tell of by itself.
#[derive(Clone, Copy, Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    Plate,
    Lightdock,
    Digit,
    Parametric,
    Path,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct About {
    /// Tell of this alone, beside the server and the workbench: one kind of project, or path, a
    /// mechanism for the way of a tool. Everything is told unless it is given, which is five times
    /// as long.
    #[serde(default)]
    topic: Option<Topic>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Open {
    /// The project's id, such as p-0123456789ab, or its exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// Of a parametric project, leave out the model, what was measured and where each value came from:
    /// the version, the codes, the approval, the revisions, the steps back and what is wrong or open.
    /// For reading again what a person may have changed. `leftOut` tells what is missing.
    #[serde(default)]
    brief: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    /// The project's name, at most 80 characters.
    #[schemars(length(min = 1, max = 80))]
    name: String,
    /// Figures to start with, by path, e.g. {"plate.width": 120, "a.pitchX": 80}. Of a plate:
    /// plate.width (along X), plate.height (along Y), plate.thickness (along Z); for each pattern
    /// a and b: pitchX and pitchY (the full distance between hole centres along X and Y, not half of
    /// it), diameter (not the radius), centerX and centerY (the pattern's centre measured from the
    /// plate's centre, X to the right, Y up, 0 where the two centres coincide) and rotation (0, 90,
    /// 180 or 270 degrees counter-clockwise about the pattern's own centre); rules.minHoleGap and
    /// rules.minEdgeGap (the least material between two rims, and between a rim and an edge),
    /// rules.source (text: who gave the rules) and rules.sample (true while the rules are only an
    /// illustration). All millimetres. Those left out take the values of a plain starting plate and
    /// are listed in `startingValues`: never take one of them for a figure of the user's.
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
    /// Of a LightDock: the board, the plug, the LED and the sensor, their sizes and places.
    Components,
    /// Of a LightDock: the shell's width and depth.
    Footprint,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Propose {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The version you last read.
    version: u64,
    /// The figures to change, by path, e.g. {"b.pitchX": 66}, each the new value and not the
    /// difference. Paths as in cad_create_plate, or for a LightDock as in cad_create_lightdock and a
    /// digit as in cad_create_digit, at most 64. Of a parametric project any place of its model, at
    /// most 200, e.g. {"parameters.N.value": 7, "occurrences.spare": {"part": "pin"}}: null takes
    /// the thing there away, and all of it is done or none. Everything else stays as it is.
    #[serde(default)]
    #[schemars(length(max = 200))]
    set: Set,
    /// Of a parametric project, instead of `set`: the whole model in place of the present one.
    #[serde(default)]
    model: Option<Map<String, Value>>,
    /// Go back to this saved revision (e.g. "R1") before `set` is done. What is held stays as it
    /// is in the draft, so putting back something held needs `unlock` too.
    #[serde(default)]
    from_revision: Option<String>,
    /// Held parts that this change touches and the user has allowed it to touch, by asking for
    /// this change or by saying so when you asked, e.g. ["thickness"] with {"plate.thickness": 10}.
    /// It is listed in the project's changes. The lock itself stays as it is.
    #[serde(default)]
    #[schemars(length(max = 8))]
    unlock: Vec<Held>,
    /// The same of a parametric project, whose held parts are places of its model, e.g.
    /// ["parameters.D"], as the refusal lists them in `locked`.
    #[serde(default)]
    #[schemars(length(max = 100))]
    unlock_paths: Vec<String>,
    /// Of a parametric project: who gave a parameter the value it has after this change, for those
    /// you can show it of, e.g. {"parameters.D": {"by": "user", "evidence": "their message: make
    /// the bore 22"}}, or a place of a target, e.g. "target.segments.ab.to", with * for many. `by`
    /// is user only where the user gave that very value, agent where you chose it. The workbench cannot check it: it keeps it and shows it as what a program said. Leave out
    /// what you do not know; it is told as unknown, which bars nothing.
    #[serde(default)]
    #[schemars(schema_with = "model::claims")]
    sources: Set,
    /// A note kept with the next revision, at most 600 characters.
    #[serde(default)]
    note: Option<String>,
    /// A few words for the list of changes, in the user's language: what this change is for.
    #[serde(default)]
    label: Option<String>,
    /// Of a parametric project, say only what changed and what is wrong or open with it, without what
    /// was measured of each part. `leftOut` tells what is missing and what gives it.
    #[serde(default)]
    brief: bool,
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
    /// Of a parametric project, say only what changed and what is wrong or open with it, without what
    /// was measured of each part. `leftOut` tells what is missing and what gives it.
    #[serde(default)]
    brief: bool,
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
    /// Of a parametric project, say only what changed and what is wrong or open with it, without what
    /// was measured of each part. `leftOut` tells what is missing and what gives it.
    #[serde(default)]
    brief: bool,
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
    /// Also build the solid, measure it, write it as STEP, read that back and measure it again. Of a
    /// parametric project, whose solids are always built and measured: also give the model itself,
    /// each feature, every round wall with its axis, and the turn and box of each placed part.
    #[serde(default)]
    measure: bool,
    /// Of a parametric project: pairs of placed parts to measure whatever lies between them, e.g.
    /// [["sleeve.1", "flange"]]: apart and by how much, touching, or how much room they share. At
    /// most 24. Those whose boxes come within 1 mm of each other are told without asking. Solids closer than 1e-7 mm
    /// count as touching.
    #[serde(default)]
    #[schemars(length(max = 24))]
    pairs: Vec<[String; 2]>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compare {
    /// The project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The older revision, such as "R1".
    from: String,
    /// The newer revision. Without it or a proposal, the draft.
    #[serde(default)]
    to: Option<String>,
    /// A proposal's id in the place of `to`: what the design would be, before it is applied.
    #[serde(default)]
    proposal: Option<String>,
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
    /// Of a digit, and needed there: how the bars stand in the files. {"trace": id, "sample": n,
    /// "turn": degrees} as cad_digit_frame shows them, or {"mask": 127} for a digit at rest.
    #[serde(default)]
    stand: Option<digit::Stand>,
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
    /// A proposal's id: what the design would be.
    #[serde(default)]
    proposal: Option<String>,
    /// One picture for each, at most six. Without any, top and iso.
    #[serde(default)]
    #[schemars(length(max = 6))]
    views: Vec<ViewName>,
    /// Cut the design across an axis and look at the cut face.
    #[serde(default)]
    section: Option<Section>,
    /// Of a LightDock, parts to draw see-through, such as ["lid"]. Of a parametric project, parts or
    /// placed parts, such as ["flange", "sleeve.2"]; placed parts that share room are always drawn
    /// so, for the room to be seen.
    #[serde(default)]
    #[schemars(length(max = 64))]
    see_through: Vec<String>,
    /// Of a parametric project: draw only these parts or placed parts, and leave the others out.
    #[serde(default)]
    #[schemars(length(max = 64))]
    show: Vec<String>,
    /// Of a parametric project that moves: the driver's angle, in degrees, of the pose to look at.
    /// Without it, the parts as they are placed.
    #[serde(default)]
    angle: Option<f64>,
    /// Pixels across, 480 to 2000; 1000 without it. Of a digit, 480 to 1428, and 640 without it.
    #[serde(default)]
    #[schemars(range(min = 480, max = 2000))]
    width: Option<u32>,
    /// Of a digit, also draw the room each bar's whole turn is held in.
    #[serde(default)]
    swept: bool,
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

pub(crate) const VIEWS: [&str; 9] = [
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

/// The width of a picture as asked for.
pub(crate) fn across(width: Option<u32>) -> Result<u32, Trouble> {
    let width = width.unwrap_or(1000);
    if (480..=2000).contains(&width) {
        return Ok(width);
    }
    Err(Trouble::Refused(
        400,
        json!({ "code": "badRequest", "message": "width is from 480 to 2000 pixels." }),
    ))
}

/// The shape of an answer: its fields, each with its kind of JSON value and what it says. A field
/// of the kind `?` is left out where there is nothing to say.
pub(crate) fn shape(fields: &[(&str, &str, &str)]) -> Arc<JsonObject> {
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

pub(crate) type Field = (&'static str, &'static str, &'static str);

/// What an answer with a whole project holds.
/// Those of them that only a plate has.
const APPROVAL: [Field; 10] = [
    (
        "figures",
        "object?",
        "Of a plate: its thirteen figures in millimetres, by path. Of a parametric project: its parameters as worked out, by name.",
    ),
    (
        "fieldOrigins",
        "object?",
        "Of a plate: where each figure comes from. provided (given when the project was made), defaulted (left out then, so the program's own starting value stands there), edited (changed since) or unknown (from before this was kept). provided does not say it was read rightly.",
    ),
    (
        "source",
        "object?",
        "Of a plate: what its figures are checked against. kind none, drawing (with the sha256 of the picture) or manual.",
    ),
    (
        "approval",
        "object?",
        "Of a plate and of a parametric project: whether a person has approved the draft as it is. state pending, approved or stale, with the reason; toConfirm (of a plate, figures nobody gave); and page, the address where the user approves. No tool approves. Each revision has its own, legacy where none is on record.",
    ),
    ORIGINS,
    TARGET_SOURCES,
    SCOPE_TOO,
    SCOPE_SHORT,
    (
        "targetSourcesInShort",
        "object?",
        "With `brief`: how many places of the target the user gave, and those of which nobody knows who did.",
    ),
    LEFT_OUT,
];

pub(crate) const ORIGINS: Field = (
    "valueOrigins",
    "object?",
    "Of a parametric project: each parameter by path, with how its value is written (how: direct, one plain figure, or expression, with the parameters it uses) and who gave it (source.by: user, agent or unknown). Evidence of kind page: typed on the workbench's page, which the workbench saw. Evidence of kind told: only what a program said, in its words; nothing has checked it, so do not tell the user it is certain. It is no part of the content.",
);

pub(crate) const TARGET_SOURCES: Field = (
    "targetSources",
    "array?",
    "Of a target: who gave each place of it, those of one source together: by user, agent, derived, default or unknown, evidence, from, places without the `target.` before them. None where only something of the whole target is known, which valueOrigins has as target; beside the places it is a word on the whole alone, and unknown there takes nothing from them.",
);

const PROJECT: [Field; 15] = [
    (
        "project",
        "string",
        "The project's id. It stays the same whatever the project is called: keep this, not the name.",
    ),
    (
        "page",
        "string?",
        "The address of this very project in the browser, for the user to open. None where the workbench has just closed: cad_open gives it again.",
    ),
    ("kind", "string", "plate, lightdock, digit or parametric."),
    ("name", "string", "Its name."),
    (
        "version",
        "integer",
        "Counts the writes of this project, by anyone. Every change needs the latest.",
    ),
    ("savedAt", "string", "When it was last written, UTC."),
    (
        "draft",
        "object",
        "The figures being worked on (spec), what is held (locks) and the revision they go on from (parent). Of a parametric project the model in place of spec, from cad_open alone: other answers say only how long it is.",
    ),
    (
        "contentHash",
        "string",
        "The code of the draft's figures: the same figures, the same code.",
    ),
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

/// Of what a word on a motion is one, and of what it is none.
pub(crate) const SCOPE: Field = (
    "scope",
    "object|null?",
    "hsa.scope/v1: `judged` the one end held to the target; `notJudged` the other parts that move and `otherProbes` the other points on parts it goes by, held to none; `support` each joint, UNVERIFIED: nothing here shows that a rail or a bearing holds it, whatever apartMm says; `assumptions`; `machine` always NOT_JUDGED. A PASS is of the judged end alone. `says` is for the user: tell it with every result.",
);
/// The same where it only goes along with something else.
pub(crate) const SCOPE_TOO: Field = (
    "scope",
    "object|null?",
    "Of a model with joints: hsa.scope/v1, as cad_path_check tells it.",
);
/// The same in an answer that was asked to be short.
pub(crate) const SCOPE_SHORT: Field = (
    "scopeShort",
    "object?",
    "With `brief`, in the place of scope: judged, the ids of notJudged, otherProbes and unverifiedJoints, the codes of assumptions, machine, and says for the user.",
);
/// Where the tool ends and where it works.
pub(crate) const SETTING: Field = (
    "setting",
    "object|null?",
    "Measured on the solids: `toolEnd` the point that is judged, whether it is on a flat round face, how wide that is and how far off its middle; `workSurface` the height of the drawing level and how far the underside of what stands still is over it; `standing` the box of each part that stands still, in the axes of target.frame. `says` is for the user.",
);
/// What a short answer has not got.
pub(crate) const LEFT_OUT: Field = (
    "leftOut",
    "array?",
    "With `brief`: what was left out, and the call that gives it.",
);

pub(crate) const STATUS: &str = "meetsRules, breaksRules, noShape (the figures make no sound solid) or badFigures. Of a parametric project: ready, unmet (everything is made and something `requirements` or `motion` asks for is not so or not shown), interference (placed parts share room), failed (a feature could not be made) or invalid; ready may still leave a problem of severity caution, which bars nothing.";

/// Puts the package `zip` among the exports, reads it back from there and answers with what `told`
/// makes of the bytes on the disk, the artifact and the project's version with it in its list. Where
/// that comes to nothing or the client no longer waits, the file is taken away again.
pub(crate) fn shelved(
    c: &Caller,
    zip: &Said,
    told: impl FnOnce(&[u8], Value, Option<u64>) -> Result<Value, Trouble>,
) -> Result<Told, Trouble> {
    let name = zip
        .header("Content-Disposition")
        .and_then(|d| d.split_once("filename=\"")?.1.strip_suffix('"'))
        .unwrap_or_default();
    let _one = c.link.putting();
    if c.fate.given_up() {
        return Err(Trouble::GivenUp);
    }
    let put = exports::put(&c.link.setup().exports, name, &zip.body).map_err(Trouble::Exports)?;
    let path = &put.path;
    // What was written, not what was meant to be.
    let on_disk = std::fs::read(path)
        .map_err(|e| Trouble::Altered(format!("it cannot be read back: {e}")))?;
    let version = zip
        .header("X-Project-Version")
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v > 0);
    let sha256 = sha256_hex(&on_disk);
    let artifact = json!({
        "id": format!("a-{}", &sha256[..16]),
        "sha256": sha256,
        "bytes": on_disk.len(),
        "file": path.display().to_string(),
    });
    let out = told(&on_disk, artifact, version)?;
    if c.fate.keep() {
        return Ok(out.into());
    }
    put.undo(&zip.body);
    Err(Trouble::GivenUp)
}

pub(crate) fn and(more: &[Field]) -> Arc<JsonObject> {
    let of_plates = &APPROVAL;
    let all: Vec<Field> = more
        .iter()
        .chain(&PROJECT)
        .chain(of_plates)
        .copied()
        .collect();
    shape(&all)
}

/// What a project is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Plate,
    Dock,
    Digit,
    Model,
}

/// Every kind, with what its ids begin with and where the workbench lists them.
const KINDS: [(Kind, &str, &str); 4] = [
    (Kind::Plate, "p-", "projects"),
    (Kind::Dock, "d-", "docks"),
    (Kind::Digit, "m-", "digits"),
    (Kind::Model, "a-", "models"),
];

/// A project, and which kind it is.
pub(crate) struct At {
    pub id: String,
    pub kind: Kind,
}

impl At {
    /// Where the workbench has it, with `what` it is asked for.
    pub fn path(&self, what: &str) -> String {
        let (_, _, list) = KINDS[self.kind as usize];
        format!(
            "{list}/{}{}{what}",
            self.id,
            if what.is_empty() { "" } else { "/" }
        )
    }

    /// The whole project `p` as an agent is told it, with the address of its page.
    fn told(&self, c: &Caller, p: &Value) -> Result<Value, Trouble> {
        let mut out = match self.kind {
            Kind::Plate => project(p),
            Kind::Dock => dock::project(p),
            Kind::Digit => digit::project(p),
            Kind::Model => model::project(p),
        };
        c.link.tell(&self.id, &out["version"], &out["contentHash"]);
        // What was asked for is done by now, whether or not the workbench is still there.
        let at = c.link.whereabouts().ok();
        out["page"] = json!(at.as_ref().map(|w| self.page(&w.url)));
        if let (Kind::Plate | Kind::Model, Some(w)) = (self.kind, &at) {
            whole_page(&mut out["approval"], &w.url);
            for r in out["revisions"].as_array_mut().into_iter().flatten() {
                whole_page(&mut r["approval"], &w.url);
            }
        }
        Ok(out)
    }

    /// Refuses a step from `version` where the project holds another content under it than the agent
    /// was told of. Every other change names the content it was made from.
    fn as_told(&self, c: &Caller, version: u64) -> Result<(), Trouble> {
        let p = c.get(&self.path(""))?;
        let content = match self.kind {
            Kind::Plate => &p["evaluation"]["contentHash"],
            Kind::Dock | Kind::Digit | Kind::Model => &p["contentHash"],
        };
        if p["version"] != version || !c.link.told_other(&self.id, &p["version"], content) {
            return Ok(());
        }
        Err(Trouble::Refused(
            409,
            json!({
                "code": "conflict",
                "message": format!("The figures of {} are not those that were read at version {version}: its file was changed while no workbench had the folder open.", self.id),
                "current": version,
            }),
        ))
    }

    /// The page of the workbench at `url` with this project open.
    fn page(&self, url: &str) -> String {
        let id = &self.id;
        match self.kind {
            Kind::Plate => format!("{url}#{id}"),
            Kind::Dock => format!("{}#project={id}", dock::page(url)),
            Kind::Digit => format!("{}#project={id}", digit::page(url)),
            Kind::Model => format!("{}#project={id}", model::page(url)),
        }
    }
}

/// A project of `kind` just made, or found as it was made before.
pub(crate) fn begun(c: &Caller, kind: Kind, made: &Value) -> Result<Value, Trouble> {
    let id = made["id"].as_str().unwrap_or_default().into();
    let mut out = At { id, kind }.told(c, made)?;
    out["already"] = json!(made["already"] == true);
    Ok(out)
}

/// The project whose id or name is `text`.
pub(crate) fn find(c: &Caller, text: &str) -> Result<At, Trouble> {
    let hex = |h: &str| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit());
    for (kind, prefix, _) in KINDS {
        if text.strip_prefix(prefix).is_some_and(hex) {
            let id = text.into();
            return Ok(At { id, kind });
        }
    }
    let refused = |status, code: &str, message: String| {
        Err(Trouble::Refused(
            status,
            json!({ "code": code, "message": message }),
        ))
    };
    let mut found = Vec::new();
    for (kind, _, list) in KINDS {
        let all = c.get(list)?;
        let named = array(&all[list]).iter().find(|p| p["name"] == text);
        if let Some(id) = named.and_then(|p| p["id"].as_str()) {
            let id = id.into();
            found.push(At { id, kind });
        }
    }
    if found.len() > 1 {
        let ids: Vec<&str> = found.iter().map(|at| at.id.as_str()).collect();
        let message = format!(
            "{} projects are called “{text}”: {}.",
            ids.len(),
            ids.join(", ")
        );
        return refused(409, "ambiguous", message);
    }
    match found.pop() {
        Some(at) => Ok(at),
        None => refused(
            404,
            "notFound",
            format!("There is no project with the id or name “{text}”."),
        ),
    }
}

/// What only plates have is not asked of another project.
fn plate(at: &At, tool: &str) -> Result<(), Trouble> {
    let other = match at.kind {
        Kind::Plate => return Ok(()),
        Kind::Dock => "LightDock",
        Kind::Digit => "MORPH ONE digit",
        Kind::Model => "parametric",
    };
    Err(Trouble::Refused(
        400,
        json!({ "code": "platesOnly", "message": format!("{tool} works on plates, and {} is a {other} project.", at.id) }),
    ))
}

pub(crate) fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The fields of `v` called `names`, those it has.
pub(crate) fn only(v: &Value, names: &[&str]) -> Value {
    let kept: Map<String, Value> = names
        .iter()
        .filter_map(|n| Some((n.to_string(), v.get(n)?.clone())))
        .collect();
    Value::Object(kept)
}

/// The last `n` of a list, each as `each` says it.
pub(crate) fn last(v: &Value, n: usize, each: impl Fn(&Value) -> Value) -> Vec<Value> {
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
            for k in ["passes", "figures", "fieldOrigins", "approval"] {
                one[k] = s[k].clone();
            }
        }
        one
    });
    let labels = |k: &str| last(&p["history"][k], 10, |s| s["label"].clone());
    json!({
        "project": p["id"],
        "kind": "plate",
        "name": inner["name"],
        "version": p["version"],
        "savedAt": p["savedAt"],
        "draft": inner["draft"],
        "figures": p["figures"],
        "fieldOrigins": p["fieldOrigins"],
        "source": p["source"],
        "approval": p["approval"],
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

/// Leaves in what cad_capabilities tells only what is of `topic`.
fn alone(out: &mut Value, topic: Topic) {
    let (kind, whole) = match topic {
        Topic::Plate => ("plate", true),
        Topic::Lightdock => ("lightdock", true),
        Topic::Digit => ("digit", true),
        Topic::Parametric => ("parametric", true),
        Topic::Path => ("parametric", false),
    };
    let all = out["projectKinds"].as_array_mut().expect("it is a list");
    all.retain(|k| k["kind"] == kind);
    if !whole {
        for k in all {
            *k = only(k, &["kind", "what", "path"]);
        }
    }
    let all = out.as_object_mut().expect("it is one");
    all.retain(|k, _| {
        let others = [
            "tools",
            "contract",
            "lightTrace",
            "segmentTrace",
            "previewViews",
            "limitsMm",
            "notChecked",
        ];
        !others.contains(&k.as_str())
    });
}

#[tool_router(router = tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "What this server can do here: the address where the user can watch and edit in a browser, the run of the workbench that serves it, the folder the projects are in, whether it may write, the kernel's version, the kinds of project with their figures, ranges and axes, the light and segment traces it reads, the views of cad_preview, and what no check here covers. Call it first, with `topic` where you know what is wanted, and tell the user the address. Two programs work on the same projects if both are open and show the same workbench.run. The same workspace.id is only a hint: it is made from the folder's path, and two folders can have one path.",
        output_schema = shape(&[
            ("server", "object", "Name and version."),
            ("readOnly", "boolean", "Whether the tools that write are missing."),
            ("workbench", "object", "Whether one is open, its url, its run, whether this process serves it, the command that opens one, and where the Plate Studio program is (app): beside this one, or null where it is missing. run names the workbench that is open now, the same for all who work through it and for its page, and another each time one opens. It is no secret, lets nobody in and is null where none is open. An older version leaves it out: then nothing is known, which is not a yes."),
            ("workspace", "object", "Which folder of projects this is: the folder, and an id made from its path, which is no secret. Another id is another path. The same id is no proof of the same projects: compare workbench.run for that."),
            ("dataFolder", "string", "Where projects are kept."),
            ("exportsFolder", "string", "Where packages are put."),
            ("timeLimitSeconds", "integer", "How long one call may take."),
            ("tools", "array?", "The tools there are."),
            ("contract", "object?", "What this program keeps of where a plate's figures come from and of a person's approval of them, and which project files the workbench takes in: schema, version and what is there."),
            ("projectKinds", "array", "What can be designed, and with which figures. With `topic` only the kind that was asked for, and the keys that this list marks as optional are left out."),
            ("lightTrace", "object?", "The trace files cad_import_light_trace takes and cad_light_frame plays back: schema, version and limits."),
            ("segmentTrace", "object?", "The trace files cad_import_segment_trace takes and cad_digit_frame plays back: schema, version and limits."),
            ("previewViews", "array?", "The names cad_preview takes."),
            ("kernel", "object|null", "The kernel's version and the digest of its sources."),
            ("limitsMm", "object|null?", "The ranges of the figures."),
            ("notChecked", "array?", "What no check here says anything about."),
        ]),
        annotations(
            title = "What this server can do",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_capabilities(
        &self,
        Parameters(p): Parameters<About>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        let mut tools: Vec<String> = Vec::new();
        tools.extend(self.router.list_all().iter().map(|t| t.name.to_string()));
        self.ask(&ctx, move |c| {
            let s = c.link.setup();
            // Without a workbench the rest is still worth knowing.
            let at = match c.link.whereabouts() {
                Ok(at) => Some(at),
                Err(Trouble::NotRunning) => None,
                Err(e) => return Err(e),
            };
            let ask = |what: &str| at.as_ref().map_or(Ok(Value::Null), |_| c.get(what));
            let (dock, digit) = (ask("docks/limits")?, ask("digits/limits")?);
            // Whoever had the folder may have been gone without a word, and another be asked.
            let mut at = at.map(|_| c.link.whereabouts()).transpose()?;
            // The run is told together with the address of the same workbench, or not at all.
            let (mut meta, mut sure) = (Value::Null, false);
            for _ in 0..3 {
                let Some(was) = at.take() else { break };
                meta = c.get("meta")?;
                let now = c.link.whereabouts()?;
                sure = now == was;
                at = Some(now);
                if sure {
                    break;
                }
            }
            let mut out = json!({
                "server": { "name": "cad3d-mcp", "version": env!("CARGO_PKG_VERSION") },
                "readOnly": s.read_only,
                "workbench": {
                    "open": at.is_some(),
                    "url": at.as_ref().map(|a| a.url.as_str()),
                    "run": if sure { meta["run"].clone() } else { Value::Null },
                    "lightdockUrl": at.as_ref().map(|a| dock::page(&a.url)),
                    "digitUrl": at.as_ref().map(|a| digit::page(&a.url)),
                    "modelUrl": at.as_ref().map(|a| model::page(&a.url)),
                    "servedByThisProcess": at.as_ref().is_some_and(|a| a.own),
                    "startCommand": start_command(&s.dir),
                    "app": app().map(|p| p.display().to_string()),
                },
                "workspace": { "id": place(&s.dir), "folder": s.dir.display().to_string() },
                "dataFolder": s.dir.display().to_string(),
                "exportsFolder": s.exports.display().to_string(),
                "timeLimitSeconds": s.limit.as_secs(),
                "tools": tools.iter().map(|t| json!({ "name": t, "writes": WRITERS.contains(&t.as_str()) })).collect::<Vec<_>>(),
                "contract": contract(),
                "projectKinds": [{
                    "kind": "plate",
                    "what": "A rectangular plate centred on the origin, from z = 0 up, with two patterns, A and B, of four round through holes each.",
                    "figures": {
                        "plate": ["width", "height", "thickness"],
                        "a": ["pitchX", "pitchY", "diameter", "centerX", "centerY", "rotation"],
                        "b": ["pitchX", "pitchY", "diameter", "centerX", "centerY", "rotation"],
                        "rules": ["minHoleGap", "minEdgeGap", "source", "sample"],
                    },
                    "conventions": {
                        "unit": "mm; angles in degrees",
                        "origin": "the centre of the plate, on its lower face",
                        "axes": "+X to the right (plate.width), +Y up on the drawing (plate.height), +Z through the thickness from 0 to plate.thickness",
                        "pitch": "pitchX and pitchY are the full distances between hole centres: a pattern reaches half of each to either side of its centre",
                        "center": "centerX and centerY are where the pattern's centre lies from the plate's centre, with their signs",
                        "diameter": "the diameter, not the radius",
                        "rotation": "0, 90, 180 or 270, counter-clockwise seen from +Z, about the pattern's own centre",
                        "holes": "A.NE, A.NW, A.SW, A.SE and B.NE to B.SE. The letters name the corner before turning, so an id stays with the same hole",
                        "versions": "version counts the writes of one project; contentHash is the code of the figures; a revision such as R1 never changes",
                    },
                    "held": ["rules", "a_pattern", "b_pattern", "b_rotation", "thickness", "plate_size"],
                }, dock::kind(&dock), digit::kind(&digit), model::kind()],
                "lightTrace": dock::contract(&dock),
                "segmentTrace": digit::contract(&digit),
                "previewViews": VIEWS,
                "kernel": meta["kernel"],
                "limitsMm": meta["limits"],
                "notChecked": array(&meta["notChecked"]),
            });
            if let Some(topic) = p.topic {
                alone(&mut out, topic);
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "List the projects on this machine, plates, LightDocks, MORPH ONE digits and parametric projects, newest first, with their versions.",
        output_schema = shape(&[("projects", "array", "Each with project (its id), page (its address in the browser), kind (plate, lightdock, digit or parametric), name, version, savedAt, revisions (how many), passes (plates: whether the draft meets its rules), approval (plates and parametric projects: whether a person approved it: pending, approved or stale), and problem where its file cannot be opened.")]),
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
            let line = |kind: Kind, url: &str, p: &Value| {
                let mut one = only(
                    p,
                    &[
                        "name",
                        "version",
                        "savedAt",
                        "revisions",
                        "passes",
                        "approval",
                    ],
                );
                let id = p["id"].as_str().unwrap_or_default().to_string();
                one["project"] = json!(id);
                one["page"] = json!(At { id, kind }.page(url));
                one["kind"] = p.get("kind").cloned().unwrap_or(json!("plate"));
                if !p["problem"].is_null() {
                    one["problem"] = p["problem"].clone();
                }
                one
            };
            let mut found = Vec::new();
            for (kind, _, list) in KINDS {
                found.push((kind, c.get(list)?[list].take()));
            }
            // Afterwards: by then the workbench has answered at this address.
            let url = c.link.whereabouts()?.url;
            let mut all = Vec::new();
            for (kind, list) in &found {
                all.extend(last(list, usize::MAX, |p| line(*kind, &url, p)));
            }
            all.sort_by(|a, b| b["savedAt"].as_str().cmp(&a["savedAt"].as_str()));
            Ok(json!({ "projects": all }).into())
        })
        .await
    }

    #[tool(
        description = "Open a project: its draft with every figure, the review of it, its saved revisions, the steps that can be undone and who changed it last. Gives the version that every change needs.",
        output_schema = and(&[("traces", "array?", "For a LightDock the light traces kept here, for cad_light_frame; for a digit the segment traces, for cad_digit_frame.")]),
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
            let at = find(c, &p.project)?;
            let brief = p.brief;
            let p = c.get(&at.path(""))?;
            let mut out = at.told(c, &p)?;
            let kept = |list: &str, line: fn(&Value) -> Value| {
                let all = c.get(list)?;
                Ok::<_, Trouble>(json!(last(&all["traces"], 50, line)))
            };
            match at.kind {
                Kind::Plate => {}
                Kind::Dock => out["traces"] = kept("traces", dock::trace_line)?,
                Kind::Digit => out["traces"] = kept("segment-traces", digit::trace_line)?,
                Kind::Model if brief => brief::project(&mut out),
                Kind::Model => out["draft"]["model"] = p["draft"]["model"].clone(),
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Start a project for an adapter plate: a rectangle centred on the origin with two patterns, A and B, of four round through holes each, one at every corner of a pitchX by pitchY rectangle. Millimetres, X to the right, Y up, Z through the thickness. Give the figures as the drawing or the user states them: full pitches, diameters, and each pattern's centre measured from the plate's centre. A distance the drawing gives from an edge has to be worked out from there. Give every figure the drawing states, also one that is 0 or happens to be the usual value: what is left out is kept as `defaulted`, not as given. It stores the project as a draft, no revision and no file, and answers with its first version. `startingValues` lists what you did not give. Called again with the same name and figures it gives the same project and makes no other.",
        output_schema = and(&[
            ("already", "boolean", "It was there before this call."),
            ("startingValues", "object", "The figures you left out, by path, with the values of a plain starting plate they took. None was read from anywhere: name each to the user, who confirms or corrects it before the first revision. fieldOrigins keeps the same for later."),
        ]),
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
            let mut out = begun(c, Kind::Plate, &made)?;
            let mut left = Set::new();
            leaves(&made["project"]["draft"]["spec"], "", &mut left);
            // Of a project that was there before, others may have been set since.
            let mut plain = Set::new();
            leaves(&json!(starting_spec()), "", &mut plain);
            left.retain(|path, v| !p.set.contains_key(path) && plain.get(path) == Some(v));
            out["startingValues"] = json!(left);
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Review a draft, a saved revision or a proposal against the distances entered: what fails, between which holes, edges or parts, by how much, and where the limit comes from. For a LightDock the solids are always built: which parts share room and how much, the gaps, and whether the lid, the plug and the board can be drawn out straight. For a digit every pair of neighbouring bars is turned in steps from light to dark: what runs into what and at which angle, the least gap, and what stopping at steps leaves unproved. With `measure`, also build the solid, measure every hole on its own cylinders, write STEP, read it back and measure that. A parametric project is always built: each part's volume, box and through holes, where every placed part stands, and which of them touch, stand apart or share room; `pairs` measures any two. Stores nothing.",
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
            ("measuredPairs", "array?", "Of a parametric project: how each pair asked for meets: contact apart, touching or overlapping, gapMm or sharedMm3, and where."),
            ("model", "object?", "Of a parametric project, with measure: the model that was reviewed."),
            ORIGINS,
            TARGET_SOURCES,
        ]),
        annotations(
            title = "Evaluate a design",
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
            let at = find(c, &p.project)?;
            let mut ask = json!({ "revision": p.revision, "proposal": p.proposal });
            if at.kind == Kind::Model {
                ask["measure"] = json!(p.pairs);
            } else {
                ask["build"] = json!(p.measure);
                if !p.pairs.is_empty() {
                    let message = "pairs is for the placed parts of a parametric project.";
                    let told = json!({ "code": "badRequest", "message": message });
                    return Err(Trouble::Refused(400, told));
                }
            }
            let e = c.post(&at.path("evaluate"), &ask)?;
            match at.kind {
                Kind::Plate => {}
                Kind::Dock => return Ok(dock::evaluated(&e).into()),
                Kind::Digit => return Ok(digit::evaluated(&e).into()),
                Kind::Model => return Ok(model::evaluated(&e, p.measure).into()),
            }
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
        description = "Work out a change to a project's draft without making it: change figures by name, or go back to a saved revision. Answers with a proposal: its id, the version and content it was made from, the figures that change, what happens to each hole or part, how it reviews and what to mind. The project stays as it is and nothing is exported: show the user what would change, and call cad_apply once they agree. The proposal waits for that, over a restart too. Held parts need the user's word, see `unlock`: of a plate its thickness and its rules always are.",
        output_schema = shape(&[
            ("stored", "boolean", "Always false: the project is as it was until cad_apply."),
            ("proposal", "string", "Its id, for cad_preview, cad_evaluate and cad_apply."),
            ("project", "string", "The only project it can be applied to."),
            ("baseVersion", "integer", "The only version it can be applied to."),
            ("baseContentHash", "string", "The code of the draft it was made from."),
            ("contentHash", "string", "The code of the figures as they would be."),
            ("status", "string", STATUS),
            ("label", "string", "What the step will be called."),
            ("changedFigures", "array", "Each figure that changes, from and to."),
            ("holes", "array?", "Of a plate: each hole that moves or changes size: id, from, to, dx, dy, distance, dFrom, dTo."),
            ("unchangedHoles", "array?", "Of a plate: the ids of the holes that stay as they are."),
            ("elements", "array?", "Of a LightDock or a digit: each part that goes elsewhere: id, from, to, distance."),
            ("difference", "object?", "Of a parametric project: every place of the model that changes, the parameters worked out before and after, each part that comes out otherwise (`parts`) with its volume, box and holes before and after, and those that do not (`unchangedParts`). `sameShape` false: its solid is another, though every figure may read as before, as where a hole only moved. `sameShape` true: the same solid, another number of them. `roundsMoved` of a part has each hole or other round wall whose axis is elsewhere, with the point it goes through before and after and `distanceMm`. `occurrences` has each placed part that was added, removed, moved or turned, with where it stands before and after, `movedMm` and `turnedDeg`: that alone tells of a part that only stands elsewhere, for no volume, box or count does. Of either the first 40, and roundsMovedInAll or occurrencesInAll where there are more."),
            ORIGINS,
            TARGET_SOURCES,
            ("opened", "array", "Held parts it changes on the user's word."),
            ("warnings", "array", "What to mind, in words for the user."),
            ("evaluation", "object", "The review of what it would be."),
            ("targetSourcesInShort", "object?", "With `brief`, in the place of targetSources."),
            LEFT_OUT,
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
            let at = find(c, &p.project)?;
            let mut ask = json!({
                "version": p.version,
                "set": p.set,
                "from": p.from_revision,
                "unlock": p.unlock,
                "note": p.note,
                "label": p.label,
            });
            let other = match at.kind {
                Kind::Model => {
                    ask["unlock"] = json!(p.unlock_paths);
                    if let Some(m) = p.model {
                        ask["model"] = Value::Object(m);
                    }
                    if !p.sources.is_empty() {
                        ask["sources"] = json!(p.sources);
                    }
                    (!p.unlock.is_empty()).then_some(
                        "unlock is for the other kinds: name the places of a model in unlockPaths.",
                    )
                }
                _ if p.model.is_some() => Some("model is for a parametric project."),
                _ if !p.unlock_paths.is_empty() => {
                    Some("unlockPaths is for a parametric project: name the held parts in unlock.")
                }
                _ if !p.sources.is_empty() => Some(
                    "sources is for a parametric project. A plate keeps where its figures come from by itself, in fieldOrigins.",
                ),
                _ => None,
            };
            if let Some(message) = other {
                let told = json!({ "code": "badRequest", "message": message });
                return Err(Trouble::Refused(400, told));
            }
            let made = c.post(&at.path("propose"), &ask)?;
            let q = &made["proposal"];
            match at.kind {
                Kind::Plate => {}
                Kind::Dock => return Ok(dock::proposed(&made).into()),
                Kind::Digit => return Ok(digit::proposed(&made).into()),
                Kind::Model => {
                    let mut out = model::proposed(&made);
                    if p.brief {
                        brief::changed(&mut out);
                    }
                    return Ok(out.into());
                }
            }
            Ok(json!({
                "stored": false,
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
        description = "See the design: pictures of the solids the kernel builds now for a draft, a saved revision or a proposal, true to scale, with every hole or part named, faults marked in red with their distance, and a legend. The room two parts of a LightDock share is drawn as the solid the kernel cut out. The JSON names the content code and each picture's SHA-256; the PNG file carries the same content code. If the solid cannot be built there is an error and no picture. The pictures follow the text as images, so there is no structured content.",
        annotations(
            title = "Preview a design",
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
            let at = find(c, &p.project)?;
            let width = across(p.width)?;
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
            let mut ask = json!({
                "revision": p.revision,
                "proposal": p.proposal,
                "views": views,
                "cut": p.section,
                "width": width,
                "height": width * 4 / 5 + 100,
            });
            let amiss = |message: &str| {
                let told = json!({ "code": "badRequest", "message": message });
                Err(Trouble::Refused(400, told))
            };
            if !matches!(at.kind, Kind::Dock | Kind::Model) && !p.see_through.is_empty() {
                return amiss("seeThrough is for the parts of a LightDock or a parametric project.");
            }
            if at.kind != Kind::Model && !p.show.is_empty() {
                return amiss("show is for the parts of a parametric project.");
            }
            if at.kind != Kind::Digit && p.swept {
                return amiss("swept is for the bars of a digit.");
            }
            if at.kind != Kind::Model && p.angle.is_some() {
                return amiss("angle is for a parametric project that moves.");
            }
            match at.kind {
                Kind::Plate => {}
                Kind::Dock => ask["ghost"] = json!(p.see_through),
                Kind::Model => {
                    ask = json!({
                        "revision": p.revision,
                        "proposal": p.proposal,
                        "angle": p.angle,
                        "look": { "views": views, "cut": p.section, "ghost": p.see_through, "only": p.show },
                        "width": width,
                        "height": width * 4 / 5 + 100,
                    });
                }
                Kind::Digit => {
                    if p.section.is_some() {
                        return amiss(
                            "A digit is not cut across: turn its bars with cad_digit_frame.",
                        );
                    }
                    let (width, height) = digit::size(p.width)?;
                    ask = json!({
                        "revision": p.revision,
                        "proposal": p.proposal,
                        "views": views,
                        "swept": p.swept,
                        "width": width,
                        "height": height,
                    });
                }
            }
            let shown = c.post(&at.path("preview"), &ask)?;
            let mut out = only(
                &shown,
                &[
                    "version",
                    "of",
                    "status",
                    "contentHash",
                    "angle",
                    "poseHash",
                    "legend",
                    "pictures",
                    // Of a parametric project: parts that could not be made are not drawn.
                    "notDrawn",
                    "problems",
                ],
            );
            out["project"] = shown["id"].clone();
            out["outdated"] = json!(!shown["madeFromVersion"].is_null());
            Ok(Told::with_pictures(out))
        })
        .await
    }

    #[tool(
        description = "Make the change a proposal says in the project's draft, exactly that one, if the project is still at the version it was made from. The user sees it in the browser at once; it saves no revision and exports nothing. Otherwise it is refused with `conflict` and nothing is written. It can be undone. Called again for the same proposal it says when that was applied and does nothing.",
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
            let at = find(c, &p.project)?;
            let done = c.post(
                &at.path("apply"),
                &json!({ "proposal": p.proposal, "version": p.version }),
            )?;
            let mut out = at.told(c, &done)?;
            out["applied"] = done["applied"].clone();
            if p.brief && at.kind == Kind::Model {
                brief::changed(&mut out);
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Take back the last step of a project's draft, or with redo go forward again. The step may be the user's: undo your own unless asked. The user's locks stay as they are, and of a digit or a parametric project a step that changes a held part is left to the user. Saved revisions are never touched.",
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
            let at = find(c, &p.project)?;
            at.as_told(c, p.version)?;
            let done = c.post(
                &at.path("step"),
                &json!({ "version": p.version, "forward": p.redo }),
            )?;
            let mut out = at.told(c, &done)?;
            if p.brief && at.kind == Kind::Model {
                brief::changed(&mut out);
            }
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Compare two saved revisions, a revision with the draft, or a revision with a proposal that is not applied yet: which figures changed, where each hole or part moved, and how the review differs. Figures are compared as they read, to a millionth of a millimetre; the two contentHash are the same only where every figure is, to the bit. Stores nothing.",
        output_schema = shape(&[
            ("outdated", "boolean", "It was compared with a proposal the project has moved on from: that can no longer be applied."),
            ("from", "object", "The older one: status, contentHash, least distances and what fails."),
            ("to", "object", "The newer one."),
            ("changes", "object", "The figures that changed and the holes or parts that moved. Of a plate: changedFigures, movedHoles, unchangedHoles (the ids of those whose centre and diameter are the same), and sameLayout: whether plate and holes are the same, whichever id a hole has. Of a parametric project what cad_propose tells in `difference`, `occurrences` with every placed part that stands elsewhere among it."),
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
            let at = find(c, &p.project)?;
            let (from, to, proposal) = (&p.from, p.to.as_deref(), p.proposal.as_deref());
            match at.kind {
                Kind::Plate => {}
                Kind::Dock | Kind::Digit => return dock::compared(c, &at, from, to, proposal),
                Kind::Model => return model::compared(c, &at, from, to, proposal),
            }
            let path = at.path("evaluate");
            // What did not move is said as plainly as what did.
            let still = |e: &Value| {
                let moved = |id: &Value| array(&e["diff"]["moves"]).iter().any(|m| m["id"] == *id);
                let ids = array(&e["holes"]).iter().map(|h| h["id"].clone());
                ids.filter(|id| !moved(id)).collect::<Vec<Value>>()
            };
            let old = c.post(&path, &json!({ "revision": p.from }))?;
            let newer = json!({ "revision": p.to, "proposal": p.proposal, "baseline": p.from });
            let new = c.post(&path, &newer)?;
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
            let mut changes = difference(&new["evaluation"]["diff"]);
            changes["unchangedHoles"] = json!(still(&new["evaluation"]));
            let outdated = !new["madeFromVersion"].is_null();
            Ok(json!({ "outdated": outdated, "from": side(&old), "to": side(&new), "changes": changes }).into())
        })
        .await
    }

    #[tool(
        description = "For plates only: search for plates that meet the rules, changing only what the user permits: turning B by a quarter turn, or a larger plate. A short finite list, each reviewed whole; the rules and hole patterns are never touched. Each option comes with the `set` and `unlock` to give cad_propose. Stores nothing. Turning B and resizing the plate are the user's decisions: ask before proposing one.",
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
            let at = find(c, &p.project)?;
            plate(&at, "cad_search")?;
            let stored = c.get(&at.path(""))?;
            let own = &stored["project"]["draft"]["locks"];
            let mut locks = own.clone();
            for (name, may) in [("bRotation", p.may_turn_b), ("plateSize", p.may_resize_plate)] {
                if let Some(may) = may {
                    locks[name] = json!(!may);
                }
            }
            let e = c.post(&at.path("evaluate"), &json!({ "locks": locks }))?;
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
        description = "Freeze the draft of a project as the project's next revision, which nothing can change afterwards. Needs the version and the contentHash you last read, so that only what was reviewed is saved. A draft that breaks rules can be saved and stays marked as failing; a parametric one with a part that failed or parts that share room cannot. The draft of a plate or of a parametric project is saved only once a person has approved it as it is, on the page at approval.page; else the answer is approval_required or stale_approval and nothing is written. The revision keeps that approval, and no later one can use it. Called again with the same name and content it gives the same revision.",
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
            let at = find(c, &p.project)?;
            let done = c.post(
                &at.path("revisions"),
                &json!({ "version": p.version, "name": p.name, "contentHash": p.content_hash }),
            )?;
            let mut out = at.told(c, &done)?;
            out["revision"] = done["saved"]["revision"].clone();
            out["already"] = done["saved"]["already"].clone();
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Pack a saved revision that meets its rules, and for a plate or a parametric project was approved by a person, as a ZIP to review: for a plate STEP, a DXF drawing of the cuts (1:1 in mm, one closed outline and eight circles, nominal edges with no allowance for the width of the cut), the review sheet, hole table, manifest with checksums and project file; for a LightDock a STEP file of each part that is made and one of the assembly, what each part is and where it goes, the review, manifest and project file; for a digit a STEP file of the bar, of the tray and of the whole with its bars as `stand` says, and a manifest with each bar's angle, state and pin. For a parametric project a STEP file of each part once and one of the assembly, in which every copy of a part refers to that one part with its own place, the list of parts, the model, the review and a manifest with each part's place. A digit's files are a model for reference: no drive is designed and nothing is said of printing it. A stand where parts share room is refused. The solid is built, checked, written and read back on the way, then the package on disk is opened and checked again. It goes into the exports folder the user set, never over another file. Answers with the artifact's id, checksum and file, not its contents. Called again it gives the same artifact. A review package, not a certificate: pass on what notChecked lists.",
        output_schema = shape(&[
            ("artifact", "object", "id, sha256, bytes and the file it is in."),
            ("verified", "boolean", "Always true: a package that fails its check is an error."),
            ("project", "string", "The project's id."),
            ("revision", "object", "The revision packed: id, name, contentHash and revisionHash."),
            ("stand", "object?", "Of a digit: the mask, the one before it, how far the bars that change have turned, and the sample it is from."),
            ("elements", "array?", "Of a digit: each part, where it stands, its angle, its pin and whether it is on."),
            ("checks", "array?", "Of a digit: what was checked in which way, and what each way covers. One stand, steps of 5° and the whole turn are three things."),
            ("label", "string?", "Of a digit: what to call the package."),
            ("bom", "array?", "Of a parametric project: each part once, how many of it there are, and their names."),
            ("review", "object", "The least distances against the rules, and what to mind."),
            ("approval", "object?", "Of a plate: the record of the person's approval that goes with the package: when, against which source, where each figure comes from and which were confirmed by value. Of a parametric project: when, and of which content. It is no approval for making the part."),
            ("step", "object", "What was read back from the STEP files: solids, and the largest deviation; for a plate its holes, volume and box too."),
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
            let at = find(c, &p.project)?;
            let mut ask = json!({ "revision": p.revision, "contentHash": p.content_hash });
            match (&p.stand, at.kind) {
                (stand, Kind::Digit) => ask["stand"] = json!(stand),
                (None, _) => {}
                (Some(_), _) => {
                    let message = "stand is for the bars of a digit.";
                    let told = json!({ "code": "badRequest", "message": message });
                    return Err(Trouble::Refused(400, told));
                }
            }
            let zip = c.ask("POST", &at.path("export"), Some(&ask))?;
            shelved(c, &zip, |on_disk, artifact, version| {
                if at.kind != Kind::Plate {
                    let packed = match at.kind {
                        Kind::Digit => digit::packed,
                        Kind::Model => model::packed,
                        _ => dock::packed,
                    };
                    let mut out = packed(on_disk, &p.revision, &p.content_hash)?;
                    out["artifact"] = artifact;
                    out["project"] = json!(at.id);
                    out["recordedInProject"] = json!(version.is_some());
                    out["version"] = json!(version);
                    return Ok(out);
                }
                let opened =
                    verify(on_disk, &Ctx::new()).map_err(|why| Trouble::Altered(why.join(" ")))?;
                let m = opened.manifest;
                if m.revision.id != p.revision || m.revision.content_hash != p.content_hash {
                    return Err(Trouble::Altered("it holds another revision".into()));
                }
                let mut review = json!(m.review);
                let not_checked = review.as_object_mut().and_then(|r| r.remove("notChecked"));
                Ok(json!({
                    "artifact": artifact,
                    "verified": true,
                    "project": at.id,
                    "revision": m.revision,
                    "review": review,
                    "approval": m.approval,
                    "step": m.step,
                    "kernel": m.kernel,
                    "files": m.files,
                    "notChecked": not_checked,
                    "recordedInProject": version.is_some(),
                    "version": version,
                }))
            })
        })
        .await
    }
}
