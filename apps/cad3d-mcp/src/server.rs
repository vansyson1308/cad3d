//! The MCP server: what it says of itself, and how its tools answer.

use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, tool_handler};
use serde_json::{Value, json};

use crate::link::{Link, Trouble};

/// What every client is told before it calls anything.
const INSTRUCTIONS: &str = "\
Design real solid geometry on this machine together with the user, who may be watching and editing \
the same work in a browser workbench (workbench_status gives its address).

Every project has a version. Read it, then pass that version with each change. If someone else \
changed it in the meantime, the change is refused with code `conflict` and nothing is written: read \
again and decide afresh. Never work around a conflict. Saved revisions never change. Every edit can \
be undone.

All lengths are millimetres, angles degrees, +z up. Pictures, volumes, distances and STEP files come \
from the solid the kernel builds at that moment, never from a sketch of it.

After a change, look at your work: read the findings, render previews, and correct what is wrong \
before telling the user it is done. A passing check means only that the nominal geometry is sound \
and meets the distances entered. It says nothing of strength, tolerances, material, standards or \
whether a shop can make it. Never present it as certification.";

#[derive(Clone)]
pub struct Cad {
    link: Arc<Link>,
    router: ToolRouter<Cad>,
}

pub type Answer = Result<CallToolResult, ErrorData>;

impl Cad {
    pub fn new(link: Link) -> Cad {
        Cad {
            link: Arc::new(link),
            router: Cad::bench_tools() + Cad::plate_tools(),
        }
    }

    /// Does `work` against the workbench away from the threads that carry messages, and answers
    /// with what it gives. A client that cancels stops waiting; what was sent runs to its end.
    pub async fn ask(
        &self,
        ctx: &RequestContext<RoleServer>,
        work: impl FnOnce(&Link) -> Result<Told, Trouble> + Send + 'static,
    ) -> Answer {
        let link = Arc::clone(&self.link);
        let done = tokio::task::spawn_blocking(move || work(&link));
        let done = tokio::select! {
            d = done => d,
            () = ctx.ct.cancelled() => {
                return Err(ErrorData::internal_error("canceled by the client", None));
            }
        };
        let done = done.map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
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
            Err(t) => CallToolResult::error(vec![ContentBlock::text(t.told().to_string())]),
        })
    }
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

/// Who a change is by, as the list of changes shows it.
pub fn by(ctx: &RequestContext<RoleServer>) -> Value {
    let name = ctx.client_info().map(|i| i.name);
    json!(format!("mcp:{}", name.as_deref().unwrap_or("agent")))
}

#[tool_handler(router = self.router)]
impl ServerHandler for Cad {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                Implementation::new("cad3d-mcp", env!("CARGO_PKG_VERSION")).with_title("CAD3D"),
            )
            .with_instructions(INSTRUCTIONS)
    }
}
