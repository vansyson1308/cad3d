//! What is said of a MORPH ONE digit and of a segment trace, and the tools only they have.

use morph_one::package::verify;
use morph_one::trace;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::dock;
use crate::link::Trouble;
use crate::server::{Answer, Cad, Told};
use crate::tools::{Kind, Set, ViewName, and, array, find, last, only, shape};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    /// The project's name, at most 80 characters.
    #[schemars(length(min = 1, max = 80))]
    name: String,
    /// Figures to start with, by path, e.g. {"bar.gap": 4}, in mm. Those left out take the values
    /// of a plain starting digit. cad_capabilities lists every path with its range: groups bar,
    /// tray and rules.
    #[serde(default)]
    #[schemars(length(max = 64))]
    set: Set,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// The trace file's text, character for character: its checksum is taken of these bytes. A
    /// JSON object of the closed schema hsa.segment-trace version 1, at most 64 KiB, as a string.
    #[schemars(length(min = 2, max = 65536))]
    json: String,
    /// The file's SHA-256 as its exporter reported it, to make sure nothing was lost on the way.
    /// Give it whenever it is known: a line break lost at the end of the file is then put back.
    #[serde(default)]
    #[schemars(regex(pattern = "^[0-9a-f]{64}$"))]
    sha256: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Frame {
    /// The digit project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The segment trace's id, such as s-0123456789abcdef.
    trace: String,
    /// Which sample, from 1.
    #[schemars(range(min = 1, max = 24))]
    sample: usize,
    /// Stop the bars that change from the sample before on their way: how far they have turned,
    /// from 0 to 180 degrees. Without it they have arrived.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 180.0))]
    turn: Option<f64>,
    /// A saved revision such as "R2". Without it or a proposal, the draft.
    #[serde(default)]
    revision: Option<String>,
    /// A proposal's id.
    #[serde(default)]
    proposal: Option<String>,
    /// One picture for each, at most six. Without any, top, where the digit is read.
    #[serde(default)]
    #[schemars(length(max = 6))]
    views: Vec<ViewName>,
    /// The state alone, without a picture.
    #[serde(default)]
    state_only: bool,
    /// Pixels across, 480 to 1428; 640 without it. The picture is 7 high for every 5 across.
    #[serde(default)]
    #[schemars(range(min = 480, max = 1428))]
    width: Option<u32>,
}

/// How the bars of a digit stand in the files: as a sample of a segment trace has them, or at rest
/// as a mask has them.
#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    /// The segment trace's id. Give sample with it.
    #[serde(default)]
    trace: Option<String>,
    /// Which sample, from 1.
    #[serde(default)]
    #[schemars(range(min = 1, max = 24))]
    sample: Option<usize>,
    /// How far the bars that change from the sample before have turned, from 0 to 180 degrees.
    /// Without it they have arrived.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 180.0))]
    turn: Option<f64>,
    /// Instead of a sample: the bars whose light side is out, bit 0 being a.
    #[serde(default)]
    #[schemars(range(max = 127))]
    mask: Option<u8>,
}

/// What a digit is, for the list of what can be designed.
pub fn kind(limits: &Value) -> Value {
    json!({
        "kind": "digit",
        "what": "MORPH ONE, one digit: seven bars a to g, light on one side and dark on the other, each turning over about its own axis in a tray. It shows seven-segment logic and movement on command; it is no electromechanical model and nothing to be made. A saved revision is exported as STEP files for reference, its bars standing as chosen.",
        "figures": limits["figures"],
        "elements": limits["elements"],
        "axes": limits["axes"],
        "held": ["rules"],
        "start": limits["start"],
        "notChecked": limits["notChecked"],
    })
}

/// The contract of the segment traces that can be brought in. It is the same with no workbench
/// open.
pub fn contract(limits: &Value) -> Value {
    let mut out = json!({
        "schema": trace::SCHEMA,
        "version": trace::VERSION,
        "tools": ["cad_import_segment_trace", "cad_digit_frame"],
        "maxBytes": trace::MAX_BYTES,
        "maxSamples": trace::MAX_SAMPLES,
        "sampleNumbers": "from 1",
        "order": trace::ORDER,
        "pins": trace::PINS,
        "bits": "bit 0 of a mask is a, at the top; then b, c, d, e, f clockwise; bit 6 is g, in the middle",
    });
    if !limits.is_null() {
        out["sources"] = limits["segmentTrace"]["sources"].clone();
    }
    out
}

/// Where the workbench at `url` shows digits.
pub fn page(url: &str) -> String {
    format!("{url}digit.html")
}

/// The widest picture of a digit: it is 7 high for every 5 across, and no picture is higher than
/// 2000 pixels.
const WIDEST: u32 = 1428;

/// How large a picture of a digit is: higher than it is wide, as the digit is.
pub(crate) fn size(width: Option<u32>) -> Result<(u32, u32), Trouble> {
    let width = width.unwrap_or(640);
    if (480..=WIDEST).contains(&width) {
        return Ok((width, width * 7 / 5));
    }
    let message = format!(
        "width is from 480 to {WIDEST} pixels for a digit, which is drawn 7 high for every 5 across."
    );
    let told = json!({ "code": "badRequest", "message": message });
    Err(Trouble::Refused(400, told))
}

/// A trace in one line of a list.
pub fn trace_line(t: &Value) -> Value {
    let mut one = only(t, &["label", "source", "unlikeDigits"]);
    one["trace"] = t["id"].clone();
    one["samples"] = json!(array(&t["masks"]).len());
    one
}

/// A project, in the fields every kind has.
pub fn project(p: &Value) -> Value {
    let mut out = dock::project(p);
    out["kind"] = json!("digit");
    let known = [
        "revision",
        "stand",
        "exportedAt",
        "fileName",
        "packageSha256",
    ];
    out["exports"] = json!(last(&p["exports"], 5, |x| only(x, &known)));
    out["evaluation"] = examined(&p["evaluation"]);
    out
}

/// What was found of a digit: of each pair of bars the way of turning them that went worst, with
/// how often all ways brought them together.
fn examined(e: &Value) -> Value {
    let mut out = e.clone();
    if let Some(motion) = out["motion"].as_object_mut() {
        let worst = motion.remove("worst").unwrap_or_default();
        motion.insert("pairs".into(), worst);
    }
    out
}

pub fn evaluated(e: &Value) -> Value {
    let mut out = dock::evaluated(e);
    out["evaluation"] = examined(&e["evaluation"]);
    out
}

/// What a package holds once it is opened and checked again.
pub fn packed(on_disk: &[u8], revision: &str, content_hash: &str) -> Result<Value, Trouble> {
    let opened = verify(on_disk, &Ctx::new()).map_err(|why| Trouble::Altered(why.join(" ")))?;
    let m = opened.manifest;
    if m.revision != revision || m.content_hash != content_hash {
        return Err(Trouble::Altered("it holds another revision".into()));
    }
    let told = |(holds, r): &(String, morph_one::step::ReadBack)| json!({ "holds": holds, "solids": r.solids, "largestDeviationMm": r.largest_deviation_mm });
    let files: Vec<Value> = opened.read_back.iter().map(told).collect();
    Ok(json!({
        "verified": true,
        "label": m.label,
        "revision": { "id": m.revision, "name": m.revision_name, "contentHash": m.content_hash },
        "stand": m.stand,
        "elements": m.elements,
        "checks": m.checks,
        "review": { "statement": m.statement, "cautions": m.cautions },
        "step": { "files": files },
        "kernel": { "name": "springrep", "version": m.kernel_version, "source": m.kernel_source },
        "files": m.files,
        "notChecked": m.not_checked,
    }))
}

pub fn proposed(made: &Value) -> Value {
    let mut out = dock::proposed(made);
    out["evaluation"] = examined(&made["evaluation"]);
    out
}

#[tool_router(router = digit_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Start a MORPH ONE digit: seven separate bars a to g and a tray, all real solids. Each bar is light on one side and dark on the other and turns over about its own axis. Making it already turns every pair of neighbouring bars together, in steps, and says what runs into what. It is for watching seven-segment logic and movement: no motors, no strength, nothing to be made; what is exported is a model for reference. It stores the project and answers with its first version. Called again with the same name and figures it gives the same project and makes no other.",
        output_schema = and(&[("already", "boolean", "It was there before this call.")]),
        annotations(
            title = "Create a MORPH ONE digit",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_create_digit(
        &self,
        Parameters(p): Parameters<Create>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let made = c.post("digits", &json!({ "name": p.name, "set": p.set }))?;
            let mut out = project(&made);
            out["already"] = json!(made["already"] == true);
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Keep a segment trace: the file hsa.segment-trace version 1 that says, sample by sample, which digit was sent to simulated firmware and which of the seven segments it then lit, as a mask. The file is held to the closed schema and kept byte for byte under its checksum; anything else is refused and nothing is put right, but for a line break lost at its end when sha256 tells of it. It belongs to no project and changes none. Called again with the same file it gives the same trace.",
        output_schema = shape(&[
            ("trace", "string", "Its id, for cad_digit_frame."),
            ("already", "boolean", "It was here before this call."),
            ("sha256", "string", "The SHA-256 of the file's bytes, to hold against the exporter's report."),
            ("label", "string", "What to call it: “Dữ liệu thử” for a fixture, which no firmware made."),
            ("source", "string", "fixture or labwired-wasm."),
            ("content", "object", "The trace itself: digits, masks, pins and the hashes of engine, ELF and board."),
            ("unlikeDigits", "array", "Samples whose mask is not the usual shape of the digit sent. The mask is shown all the same."),
            ("notes", "array", "What to pass on to the user."),
        ]),
        annotations(
            title = "Import a segment trace",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_import_segment_trace(
        &self,
        Parameters(p): Parameters<Import>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let sent = json!({ "text": p.json, "sha256": p.sha256 });
            let t = c.post("segment-traces", &sent)?;
            Ok(json!({
                "trace": t["id"],
                "already": t["already"],
                "sha256": t["sha256"],
                "label": t["label"],
                "source": t["source"],
                "content": content(&t),
                "unlikeDigits": t["unlikeDigits"],
                "notes": t["notes"],
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Play one sample of a segment trace on a digit: which bars show their light side, as `segments` from a to g, and a picture of the solids turned so with the trace's label on it. The mask is the one in the file, never worked out from the digit; where the two part ways, `notes` says so and the mask is what is shown. With `turn` the bars that change from the sample before are stopped on their way, and `met` lists what they run into at that very angle: an empty list is nothing, null means it was not looked at, and `notes` says why. It also gives `page`, the address that shows this sample in the workbench. Changes no project. The JSON comes as text, followed by the pictures.",
        annotations(
            title = "Show a sample of a segment trace",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_digit_frame(
        &self,
        Parameters(p): Parameters<Frame>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let at = find(c, &p.project)?;
            if at.kind != Kind::Digit {
                let message = format!("{} is no digit. Only a digit has bars to turn.", at.id);
                let told = json!({ "code": "digitsOnly", "message": message });
                return Err(Trouble::Refused(400, told));
            }
            let (width, height) = size(p.width)?;
            let views = match (p.state_only, p.views.is_empty()) {
                (true, _) => vec![],
                (false, true) => vec![ViewName::Top],
                (false, false) => p.views,
            };
            let of_draft = p.revision.is_none() && p.proposal.is_none();
            let f = c.post(
                &at.path("frame"),
                &json!({
                    "trace": p.trace,
                    "sample": p.sample,
                    "turn": p.turn,
                    "revision": p.revision,
                    "proposal": p.proposal,
                    "views": views,
                    "width": width,
                    "height": height,
                }),
            )?;
            let mut out = only(
                &f,
                &[
                    "version",
                    "of",
                    "contentHash",
                    "label",
                    "sample",
                    "mask",
                    "segments",
                    "frame",
                    "turn",
                    "angles",
                    "met",
                    "legend",
                    "pictures",
                ],
            );
            out["project"] = f["id"].clone();
            out["trace"] = trace_line(&f["trace"]);
            let mut notes = array(&f["notes"]).to_vec();
            notes.extend_from_slice(array(&f["trace"]["notes"]));
            out["notes"] = json!(notes);
            // Only the stored draft can be opened there.
            if of_draft {
                let mut page = page(&c.link.whereabouts()?.url);
                let trace = f["trace"]["id"].as_str().unwrap_or_default();
                page += &format!("#project={}&trace={trace}&sample={}", at.id, f["sample"]);
                if let Some(turn) = p.turn {
                    page += &format!("&turn={turn}");
                }
                out["page"] = json!(page);
            }
            Ok(Told::with_pictures(out))
        })
        .await
    }
}

/// The trace as the file has it.
fn content(t: &Value) -> Value {
    only(
        t,
        &[
            "schema",
            "version",
            "source",
            "board",
            "timebase",
            "order",
            "pins",
            "activeHigh",
            "engineSha256",
            "elfSha256",
            "boardSha256",
            "digits",
            "masks",
        ],
    )
}
