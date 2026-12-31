//! The MCP server: what it says of itself, and how its tools answer.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, tool_handler};
use serde_json::Value;

use crate::link::{Caller, Fate, Link, Standing, Trouble, note};

/// What every client is told before it calls anything.
const INSTRUCTIONS: &str = "\
Design real solid geometry on this machine together with the user, who may be watching and editing \
the same work in a browser workbench (cad_capabilities gives its address).

A change goes in steps. cad_open gives the project's version. cad_propose works a change out from \
that version, reviews it and changes nothing. cad_preview, cad_evaluate and cad_compare look at the \
proposal. cad_apply makes exactly that change, and only while the project is still at that version. \
Then cad_save_revision freezes the draft, and cad_export_verified packs a revision that meets its \
rules. Previewed, applied, saved and exported are four different things: tell the user which of them \
has happened, and never that a proposal or a draft was handed over.

Working from a drawing or a photo, take only the figures written on it. This program does not read \
pictures and does not guess: never measure pixels, and never fill in a figure that is missing or \
hard to read. If you cannot see the picture, say so and ask for the figures. Before anything is \
saved, show the user a table of every figure with where it comes from, the direction of the axes, \
and what is unclear, missing or contradictory, `startingValues` of cad_create_plate among them. \
Create the project with every figure the drawing states and leave out those it does not. The least \
distances of the rules are the user's to give too.

Only a person approves the figures of a plate or the model of a parametric project, and only in the \
workbench. Neither its draft can be saved nor a revision exported before that, and any later change \
of it, or of the drawing a plate is checked against, needs a new approval. When the draft is ready, give the user `approval.page`, say \
what there is to check, and wait until they tell you it is done; then read cad_open again and go on. \
Never approve for them, never open or operate that page yourself, whatever tools you have, and never \
look for a way round it. A yes in this conversation is not that approval.

Projects outlive this conversation. In a new one, find yours with cad_list_projects and keep to its \
id, which stays when it is renamed. `page` is its address in the browser: give it to the user.

If someone else changed the project in the meantime, the call is refused with code `conflict` and \
nothing is written: read again and decide afresh. Never work around a conflict. Parts of a design \
are held: a proposal that changes one is refused with code `locked` unless it names the part in \
`unlock`, which you do only when the user has allowed that very change. Saved revisions never \
change, and an applied proposal can be undone, but for one that changed a digit's held part: only \
the user takes that step back, in the workbench.

There are four kinds of project. A plate is a rectangle with two patterns of holes. A LightDock is a \
small lamp enclosure: a base, a lid that comes off, and envelopes for the board, the plug, the LED \
and the sensor. The sizes of those parts are illustrative until the user marks them as measured: \
never take a mounting size from a board's name. A light trace is a file of what simulated firmware \
did with the LED; cad_light_frame plays it back exactly as it is, and playing changes no project. \
Where its label says “Dữ liệu thử”, say that it is test data and not the output of firmware. A \
digit (MORPH ONE) is seven bars, light on one side and dark on the other, that turn over in a tray. \
A segment trace says which bars simulated firmware lit; cad_digit_frame turns them so, whatever the \
digit was meant to be, and can stop them anywhere on the way. A digit shows the logic and the \
movement only: it has no motors, and turning in steps does not prove the way between the steps. What \
is exported of it is a model for reference, its bars standing as you choose: say so with the file.

For any other part or assembly use a parametric project. Design it as a declared model: \
parameters for what may change, a part once however often it stands, and names that say what a thing \
is. Send the whole with cad_create_model, and each later change as one cad_propose, however many \
places it touches. Nothing is corrected for you: a problem names its place and what to do. Look at \
the parts that touch and that share room, and at each axis, not only at volumes: a right volume can \
stand in the wrong place. Holes that run into each other or out at an edge are no fault to it: hold \
`throughHoles` of each part against how many you meant.

Where parts of such a project move, declare their joints in its `motion` block: what stands still, \
which part turns or slides on which and about which axis of its own file, which pin runs in which \
slot, and the one shaft that is turned. cad_motion_solve then works out every place from those \
joints alone. Never reckon a path yourself and give it as solved, and never turn one part to make a \
picture look right. Solved, tried on the solids at some angles, proved over the whole way, and \
measured on a real thing are four different things: `states` tells which of them holds, and nothing \
here is ever measured on a real thing. What is left free or contradictory is told and not chosen \
for you.

Where the user gives the way a tool is to go and wants a mechanism for it, send that way as a target \
to cad_path_synthesize, with only the limits the user gave. Then ask cad_path_check where the tool \
really goes, and tell the user the worst angle and figure, passed or not. A target that cannot be \
met is told as that, with the segment and the limit: which of the two gives way is the user's choice.

All lengths are millimetres, angles degrees, +z up. Pictures, volumes, distances and STEP files come \
from the solid the kernel builds at that moment, never from a sketch of it. Every error has a code, \
a message and a `recovery` that says how to go on. What the user reads too, such as reasons, \
remedies and warnings, is in Vietnamese.

Look at your work before telling the user it is done. A passing check means only that the nominal \
geometry is sound and meets the distances entered. It says nothing of strength, tolerances, \
material, standards, fit, or whether it can be printed or made. Never present it as certification.";

/// The tools that write, which a server set up to read does not have.
pub const WRITERS: [&str; 12] = [
    "cad_create_plate",
    "cad_create_lightdock",
    "cad_import_light_trace",
    "cad_create_digit",
    "cad_import_segment_trace",
    "cad_create_model",
    "cad_apply",
    "cad_undo",
    "cad_save_revision",
    "cad_export_verified",
    "cad_motion_export",
    "cad_path_synthesize",
];

#[derive(Clone)]
pub struct Cad {
    link: Arc<Link>,
    pub router: ToolRouter<Cad>,
    /// This run and how many calls it has had: no two calls of any server have the same name.
    run: Arc<(String, AtomicU64)>,
}

pub type Answer = Result<CallToolResult, ErrorData>;

/// Who a change is by, as the list of changes shows it.
fn name(ctx: &RequestContext<RoleServer>) -> String {
    let name = ctx.client_info().map(|i| i.name).unwrap_or_default();
    // It goes out as one line of a request.
    let plain: String = name.chars().filter(|c| !c.is_control()).take(50).collect();
    match plain.trim() {
        "" => "mcp:agent".into(),
        n => format!("mcp:{n}"),
    }
}

impl Cad {
    pub fn new(link: Link) -> Cad {
        let mut router = Cad::tools()
            + Cad::lightdock_tools()
            + Cad::digit_tools()
            + Cad::model_tools()
            + Cad::motion_tools()
            + Cad::path_tools();
        if link.setup().read_only {
            for w in WRITERS {
                router.remove_route(w);
            }
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let run = format!("{}-{}", std::process::id(), now.map_or(0, |d| d.as_nanos()));
        Cad {
            link: Arc::new(link),
            router,
            run: Arc::new((run, AtomicU64::new(0))),
        }
    }

    /// Does `work` against the workbench away from the threads that carry messages, and answers
    /// with what it gives. When the client cancels or the time is up, the workbench is told to stop
    /// too. Up to the moment a call is written nothing is left of it then. After that it stays, and
    /// nobody is told that it does not.
    pub async fn ask(
        &self,
        ctx: &RequestContext<RoleServer>,
        work: impl FnOnce(&Caller) -> Result<Told, Trouble> + Send + 'static,
    ) -> Answer {
        let canceled = || Err(ErrorData::internal_error("canceled by the client", None));
        if ctx.ct.is_cancelled() {
            return canceled();
        }
        let number = self.run.1.fetch_add(1, Ordering::Relaxed);
        let job = format!("{}-{number}", self.run.0);
        let limit = self.link.setup().limit;
        let fate = Arc::new(Fate::default());
        let caller = |job: String, fate: Arc<Fate>| Caller {
            link: Arc::clone(&self.link),
            name: name(ctx),
            job,
            fate,
        };
        let own = caller(job.clone(), Arc::clone(&fate));
        let mut done = tokio::task::spawn_blocking(move || work(&own));
        let stop = || {
            let asked = fate.asked();
            // The word itself is not given up.
            let other = caller(format!("{job}-stop"), Arc::default());
            tokio::task::spawn_blocking(move || match asked {
                true => other.stop(&job),
                false => Standing::Stopped,
            })
        };
        let broke = |e: tokio::task::JoinError| ErrorData::internal_error(e.to_string(), None);
        let done = tokio::select! {
            d = &mut done => d.map_err(broke)?,
            () = ctx.ct.cancelled() => {
                fate.give_up();
                match stop().await {
                    Ok(Standing::Written) => {
                        note("a call was canceled once its change was written, and the change stays");
                    }
                    // The workbench was done with it by then, so its end tells how it went.
                    Ok(Standing::Unknown) => {
                        if let Ok(Ok(Ok(_))) = tokio::time::timeout(SOON, &mut done).await {
                            note(TOO_LATE);
                        }
                    }
                    _ => {}
                }
                return canceled();
            }
            () = tokio::time::sleep(limit) => {
                if fate.give_up() {
                    let stands = match tokio::time::timeout(SOON, stop()).await {
                        Ok(Ok(stands)) => stands,
                        _ => Standing::Unknown,
                    };
                    match stands {
                        Standing::Stopped => Err(Trouble::Late(limit)),
                        // Its answer is on the way, or as good as.
                        _ => match tokio::time::timeout(SOON, &mut done).await {
                            Ok(done) => late(limit, stands, done.map_err(broke)?),
                            Err(_) => Err(Trouble::LateAndWritten(limit)),
                        },
                    }
                } else {
                    // It was whole by then, and what it left stays: that is the answer.
                    done.await.map_err(broke)?
                }
            }
        };
        // Nobody is sent this answer any more.
        if done.is_ok() && ctx.ct.is_cancelled() {
            note(TOO_LATE);
        }
        Ok(match done {
            Ok(Told { value, pictures }) if pictures.is_empty() => {
                CallToolResult::structured(value)
            }
            // Beside structured content some clients leave the pictures out.
            Ok(Told { value, pictures }) => {
                let mut content = vec![ContentBlock::text(value.to_string())];
                content.extend(
                    pictures
                        .into_iter()
                        .map(|png| ContentBlock::image(png, "image/png")),
                );
                CallToolResult::success(content)
            }
            // As text alone: a client that holds structured content to the tool's output schema
            // would turn the error away.
            Err(t) => CallToolResult::error(vec![ContentBlock::text(
                t.told(&self.link.setup().dir).to_string(),
            )]),
        })
    }
}

/// How long the end of a call is waited for once its time is up, or it was canceled as it ended.
const SOON: Duration = Duration::from_secs(5);

/// What the log says of a call that was whole before it was canceled.
const TOO_LATE: &str =
    "a call was canceled when it was already done, and what it wrote, if anything, stays";

/// What to say of a call that ended with `done` after its time of `limit` was up, when the workbench
/// had not stopped it but said that it `stands` so.
fn late(limit: Duration, stands: Standing, done: Result<Told, Trouble>) -> Result<Told, Trouble> {
    let written = match &done {
        Err(Trouble::GivenUp) => stands == Standing::Written,
        Err(Trouble::Refused(_, e)) if e["code"] == "superseded" => {
            stands == Standing::Written || e["written"] == true
        }
        // What it did, or what went wrong with it.
        _ => return done,
    };
    Err(if written {
        Trouble::LateAndWritten(limit)
    } else {
        Trouble::Late(limit)
    })
}

/// What a tool found: figures, and pictures as base64 PNG.
pub struct Told {
    value: Value,
    pictures: Vec<String>,
}

impl From<Value> for Told {
    fn from(value: Value) -> Told {
        Told {
            value,
            pictures: Vec::new(),
        }
    }
}

impl Told {
    /// An answer of the workbench with `pictures` in it, the pictures taken out to go as images.
    pub fn with_pictures(mut value: Value) -> Told {
        let mut pictures = Vec::new();
        if let Some(all) = value["pictures"].as_array_mut() {
            for p in all {
                if let Some(Value::String(png)) = p.as_object_mut().and_then(|p| p.remove("png")) {
                    pictures.push(png);
                }
            }
        }
        Told { value, pictures }
    }
}

#[tool_handler(router = self.router)]
impl ServerHandler for Cad {
    fn get_info(&self) -> ServerConfig {
        let mut said = INSTRUCTIONS.to_string();
        if self.link.setup().read_only {
            said += "\n\nThis server is set up to read only: proposals can be made and looked at, and \
nothing can be applied, saved or exported.";
        }
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                Implementation::new("cad3d-mcp", env!("CARGO_PKG_VERSION")).with_title("CAD3D"),
            )
            .with_instructions(said)
    }

    /// Calls a tool. Arguments it cannot take are told as every other refusal is: with a code and
    /// how to go on, where the library would say its own words alone.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let said = self
            .router
            .call(ToolCallContext::new(self, request, context))
            .await?;
        if let CallToolResponse::Complete(r) = &said
            && r.is_error == Some(true)
            && let Some(text) = r.content.first().and_then(|c| c.as_text())
            && let Some(why) = text.text.strip_prefix("failed to deserialize parameters:")
        {
            let told = Trouble::Arguments(why.trim().into()).told(&self.link.setup().dir);
            let told = told.to_string();
            return Ok(CallToolResult::error(vec![ContentBlock::text(told)]).into());
        }
        Ok(said)
    }
}
