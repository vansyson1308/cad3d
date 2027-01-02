//! What is said of a LightDock and of a light trace, and the tools only they have.

use lightdock::package::verify;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::link::{Caller, Trouble};
use crate::server::{Answer, Cad, Told};
use crate::tools::{At, Kind, Set, ViewName, across, and, array, begun, find, last, only, shape};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    /// The project's name, at most 80 characters.
    #[schemars(length(min = 1, max = 80))]
    name: String,
    /// Figures to start with, by path, e.g. {"shell.height": 28}, in mm. Those left out take the
    /// values of a plain starting dock. cad_capabilities lists every path with its range: groups
    /// shell, lid, mount, opening, board, plug, led, sensor and rules.
    #[serde(default)]
    #[schemars(length(max = 64))]
    set: Set,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// The trace file's text, character for character: its checksum is taken of these bytes. A
    /// JSON object of the closed schema hsa.light-trace version 1, at most 64 KiB, as a string.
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
    /// The LightDock project's id or exact name.
    #[schemars(length(min = 1, max = 200))]
    project: String,
    /// The trace's id, such as t-0123456789abcdef.
    trace: String,
    /// Which sample, from 1.
    #[schemars(range(min = 1, max = 24))]
    sample: usize,
    /// Another trace of the very same readings, such as one of the firmware before a fix: says
    /// what its LED did at this sample and at which samples the two differ.
    #[serde(default)]
    compare_with: Option<String>,
    /// A saved revision such as "R2". Without it or a proposal, the draft.
    #[serde(default)]
    revision: Option<String>,
    /// A proposal's id.
    #[serde(default)]
    proposal: Option<String>,
    /// One picture for each, at most six. Without any, iso.
    #[serde(default)]
    #[schemars(length(max = 6))]
    views: Vec<ViewName>,
    /// The state alone, without a picture.
    #[serde(default)]
    state_only: bool,
    /// Parts to draw see-through, such as ["lid"].
    #[serde(default)]
    #[schemars(length(max = 6))]
    see_through: Vec<String>,
    /// Pixels across, 480 to 2000; 1000 without it.
    #[serde(default)]
    #[schemars(range(min = 480, max = 2000))]
    width: Option<u32>,
}

/// What a LightDock is, for the list of what can be designed.
pub fn kind(limits: &Value) -> Value {
    json!({
        "kind": "lightdock",
        "what": "A small lamp enclosure: a base with a cavity, posts and an opening for a plug, a lid that lifts off with a window for an LED and a hole for a light sensor, and envelopes for the board, the plug, the LED and the sensor.",
        "figures": limits["figures"],
        "elements": limits["elements"],
        "signals": limits["signals"],
        "axes": limits["axes"],
        "held": ["rules", "components", "footprint"],
        "start": limits["start"],
        "notChecked": limits["notChecked"],
    })
}

/// The contract of the traces that can be brought in. It is the same with no workbench open.
pub fn contract(limits: &Value) -> Value {
    let mut out = json!({
        "schema": lightdock::trace::SCHEMA,
        "version": lightdock::trace::VERSION,
        "tools": ["cad_import_light_trace", "cad_light_frame"],
        "maxBytes": lightdock::trace::MAX_BYTES,
        "maxSamples": lightdock::trace::MAX_SAMPLES,
        "sampleNumbers": "from 1",
        "comparing": "only traces with the same samples",
    });
    if !limits.is_null() {
        out["sources"] = limits["lightTrace"]["sources"].clone();
    }
    out
}

/// Where the workbench at `url` shows docks.
pub fn page(url: &str) -> String {
    format!("{url}dock.html")
}

/// A trace in one line of a list.
pub fn trace_line(t: &Value) -> Value {
    let mut one = only(
        t,
        &["label", "source", "changes", "onBelow", "offAtOrAbove"],
    );
    one["trace"] = t["id"].clone();
    one["samples"] = json!(array(&t["samples"]).len());
    one
}

/// A project, in the fields every kind has.
pub fn project(p: &Value) -> Value {
    json!({
        "project": p["id"],
        "kind": "lightdock",
        "name": p["name"],
        "version": p["version"],
        "savedAt": p["savedAt"],
        "draft": p["draft"],
        "contentHash": p["contentHash"],
        "status": p["evaluation"]["status"],
        "evaluation": p["evaluation"],
        "revisions": p["revisions"],
        "undo": last(&p["undo"], 10, Value::clone),
        "redo": last(&p["redo"], 10, Value::clone),
        "recentChanges": last(&p["log"], 10, |e| only(e, &["version", "at", "by", "what"])),
        "exports": last(&p["exports"], 5, |x| only(x, &["revision", "exportedAt", "fileName", "packageSha256"])),
    })
}

pub fn evaluated(e: &Value) -> Value {
    let mut out = json!({
        "project": e["id"],
        "version": e["version"],
        "of": e["of"],
        "contentHash": e["contentHash"],
        "status": e["status"],
        "outdated": !e["madeFromVersion"].is_null(),
        "figures": e["spec"],
        "evaluation": e["evaluation"],
    });
    if !e["stepReadBack"].is_null() {
        out["measured"] = json!({
            "elements": last(&e["evaluation"]["elements"], usize::MAX, |x| only(x, &["id", "measures"])),
            "stepReadBack": e["stepReadBack"],
        });
    }
    out
}

pub fn proposed(made: &Value) -> Value {
    let q = &made["proposal"];
    json!({
        "stored": false,
        "proposal": q["id"],
        "project": q["project"],
        "baseVersion": q["baseVersion"],
        "baseContentHash": q["baseContentHash"],
        "contentHash": q["contentHash"],
        "status": q["status"],
        "label": q["label"],
        "changedFigures": q["changes"],
        "elements": q["elements"],
        "opened": q["opened"],
        "warnings": q["warnings"],
        "evaluation": made["evaluation"],
    })
}

pub fn compared(
    c: &Caller,
    at: &At,
    from: &str,
    to: Option<&str>,
    proposal: Option<&str>,
) -> Result<Told, Trouble> {
    let mut sides = json!({ "from": from, "to": to });
    // A workbench opened by an earlier program knows no such field.
    if let Some(q) = proposal {
        sides["proposal"] = json!(q);
    }
    let changes = c.post(&at.path("compare"), &sides)?;
    let mut outdated = false;
    let mut side = |of: Value| -> Result<Value, Trouble> {
        let e = c.post(&at.path("evaluate"), &of)?;
        outdated |= !e["madeFromVersion"].is_null();
        let mut s = only(&e, &["of", "status", "contentHash"]);
        let failing = array(&e["evaluation"]["findings"]).iter();
        s["failing"] = failing
            .filter(|f| f["severity"] != "caution")
            .map(|f| {
                only(
                    f,
                    &[
                        "code", "severity", "message", "elements", "feature", "value", "limit",
                    ],
                )
            })
            .collect();
        Ok(s)
    };
    let old = side(json!({ "revision": from }))?;
    let new = side(json!({ "revision": to, "proposal": proposal }))?;
    Ok(json!({
        "outdated": outdated,
        "from": old,
        "to": new,
        "changes": only(&changes, &["changes", "elements"]),
    })
    .into())
}

/// What a package holds once it is opened and checked again.
pub fn packed(on_disk: &[u8], revision: &str, content_hash: &str) -> Result<Value, Trouble> {
    let opened = verify(on_disk, &Ctx::new()).map_err(|why| Trouble::Altered(why.join(" ")))?;
    let m = opened.manifest;
    if m.revision != revision || m.content_hash != content_hash {
        return Err(Trouble::Altered("it holds another revision".into()));
    }
    let files: Vec<Value> = opened
        .read_back
        .iter()
        .map(|(holds, r)| json!({ "holds": holds, "solids": r.solids, "largestDeviationMm": r.largest_deviation_mm }))
        .collect();
    Ok(json!({
        "verified": true,
        "revision": { "id": m.revision, "name": m.revision_name, "contentHash": m.content_hash },
        "review": { "statement": m.statement, "cautions": m.cautions },
        "step": { "files": files, "largestDeviationMm": m.largest_deviation_mm },
        "kernel": { "name": "springrep", "version": m.kernel_version, "source": m.kernel_source },
        "files": m.files,
        "notChecked": m.not_checked,
    }))
}

#[tool_router(router = lightdock_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Start a LightDock project: a small lamp enclosure built of real solids, with a base, a lid that lifts off, room for a board, a window for the LED driven by PB5, a hole for the light sensor and an opening for a plug. The board, plug, LED and sensor are illustrative envelopes until the user marks them as measured. It stores the project and answers with its first version. Called again with the same name and figures it gives the same project and makes no other.",
        output_schema = and(&[("already", "boolean", "It was there before this call.")]),
        annotations(
            title = "Create a LightDock project",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_create_lightdock(
        &self,
        Parameters(p): Parameters<Create>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let made = c.post("docks", &json!({ "name": p.name, "set": p.set }))?;
            Ok(begun(c, Kind::Dock, &made)?.into())
        })
        .await
    }

    #[tool(
        description = "Keep a light trace: the file hsa.light-trace version 1 that says, sample by sample, what simulated firmware did with the LED on PB5. The file is held to the closed schema and kept byte for byte under its checksum; anything else is refused and nothing is put right, but for a line break lost at its end when sha256 tells of it. It belongs to no project and changes none. Called again with the same file it gives the same trace.",
        output_schema = shape(&[
            ("trace", "string", "Its id, for cad_light_frame."),
            ("already", "boolean", "It was here before this call."),
            ("sha256", "string", "The SHA-256 of the file's bytes, to hold against the exporter's report."),
            ("label", "string", "What to call it: “Dữ liệu thử” for a fixture, which no firmware made."),
            ("source", "string", "fixture or labwired-wasm."),
            ("content", "object", "The trace itself: thresholds, samples, outputs and the hashes of engine, ELF and board."),
            ("changes", "integer", "How often the LED goes on or off, counted from the initial 0."),
            ("unlikeThresholds", "array", "Samples whose output the two thresholds do not explain. The output is played back all the same."),
            ("notes", "array", "What to pass on to the user."),
        ]),
        annotations(
            title = "Import a light trace",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_import_light_trace(
        &self,
        Parameters(p): Parameters<Import>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let t = c.post("traces", &json!({ "text": p.json, "sha256": p.sha256 }))?;
            Ok(json!({
                "trace": t["id"],
                "already": t["already"],
                "sha256": t["sha256"],
                "label": t["label"],
                "source": t["source"],
                "content": content(&t),
                "changes": t["changes"],
                "unlikeThresholds": t["unlikeThresholds"],
                "notes": t["notes"],
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Play one sample of a light trace on a LightDock: whether the LED on PB5 is on, what the sensor read, and a picture of the solids with the LED lit or dark and the trace's label on it. The output is the one in the file, never worked out here. It also gives `page`, the address that shows this very sample in the workbench. With compareWith, also the other trace's state and the samples where the two differ. Changes no project, no revision and no STEP file. The JSON comes as text, followed by the pictures.",
        annotations(
            title = "Show a sample of a light trace",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn cad_light_frame(
        &self,
        Parameters(p): Parameters<Frame>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |c| {
            let at = find(c, &p.project)?;
            if at.kind != Kind::Dock {
                return Err(Trouble::Refused(
                    400,
                    json!({ "code": "docksOnly", "message": format!("{} is no LightDock. Only a LightDock has an LED.", at.id) }),
                ));
            }
            let width = across(p.width)?;
            let views = match (p.state_only, p.views.is_empty()) {
                (true, _) => vec![],
                (false, true) => vec![ViewName::Iso],
                (false, false) => p.views,
            };
            let of_draft = p.revision.is_none() && p.proposal.is_none();
            let f = c.post(
                &at.path("frame"),
                &json!({
                    "trace": p.trace,
                    "sample": p.sample,
                    "compareWith": p.compare_with,
                    "revision": p.revision,
                    "proposal": p.proposal,
                    "views": views,
                    "ghost": p.see_through,
                    "width": width,
                    "height": width * 4 / 5 + 100,
                }),
            )?;
            let mut out = only(
                &f,
                &[
                    "version",
                    "of",
                    "contentHash",
                    "label",
                    "frame",
                    "led",
                    "sensor",
                    "legend",
                    "pictures",
                ],
            );
            out["project"] = f["id"].clone();
            out["trace"] = trace_line(&f["trace"]);
            out["notes"] = f["trace"]["notes"].clone();
            let other = &f["comparedWith"];
            if !other.is_null() {
                out["comparedWith"] = json!({
                    "trace": trace_line(&other["trace"]),
                    "frame": other["frame"],
                    "changes": other["changes"],
                    "differ": other["differ"],
                });
            }
            // Only the stored draft can be opened there.
            if of_draft {
                let mut page = page(&c.link.whereabouts()?.url);
                page += &format!("#project={}&trace={}", at.id, f["trace"]["id"].as_str().unwrap_or_default());
                if let Some(id) = other["trace"]["id"].as_str() {
                    page += &format!("&before={id}");
                }
                page += &format!("&sample={}", f["frame"]["sample"]);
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
            "signal",
            "input",
            "timebase",
            "engineSha256",
            "elfSha256",
            "boardSha256",
            "onBelow",
            "offAtOrAbove",
            "initial",
            "samples",
            "outputs",
        ],
    )
}
