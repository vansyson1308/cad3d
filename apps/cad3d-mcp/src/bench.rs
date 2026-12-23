//! The tool that tells where the workbench is.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use crate::server::{Answer, Cad};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

#[tool_router(router = bench_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "Where the user can watch and edit this work in a browser, which folder it is kept in, the kernel's version, the ranges figures may take, and what no check here covers. Tell the user the address when they may want to look on.",
        annotations(
            title = "Workbench status",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn workbench_status(
        &self,
        Parameters(Nothing {}): Parameters<Nothing>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, |link| {
            let meta = link.get("/api/meta")?;
            let at = link.whereabouts()?;
            Ok(json!({
                "workbench": at.url,
                "servedByThisProcess": at.own,
                "dataFolder": link.dir().display().to_string(),
                "version": meta["app"],
                "kernel": meta["kernel"],
                "plateLimitsMm": meta["limits"],
                "notChecked": meta["notChecked"],
            })
            .into())
        })
        .await
    }
}
