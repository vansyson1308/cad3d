//! `cad3d-mcp`: an MCP server over standard input and output. An agent designs with it in the same
//! projects its user has open in the browser. It opens no port to other machines, runs no
//! commands, and writes nowhere but in its own data folder.

#![forbid(unsafe_code)]

mod bench;
mod exports;
mod link;
mod plate;
mod server;

use std::path::PathBuf;
use std::process::ExitCode;

use plate_studio::place::default_dir;
use rmcp::{ServiceExt, transport::stdio};

const HELP: &str = "\
cad3d-mcp: an MCP server for designing with the springrep kernel, on this machine only.

  cad3d-mcp [--data-dir FOLDER]
      Speaks MCP on standard input and output; an MCP client starts it. FOLDER is where projects
      are kept, by default the one Plate Studio uses.
  cad3d-mcp --version
";

fn folder(args: &[String]) -> Result<PathBuf, String> {
    match args {
        [] => Ok(default_dir()),
        [flag, dir] if flag == "--data-dir" && !dir.is_empty() => Ok(PathBuf::from(dir)),
        _ => Err(format!("cannot make sense of: {}", args.join(" "))),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Some("--version" | "-V") => {
            println!(
                "cad3d-mcp {} (springrep {} {})",
                env!("CARGO_PKG_VERSION"),
                springrep::VERSION,
                springrep::SOURCE
            );
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let dir = match folder(&args) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}\n\n{HELP}");
            return ExitCode::FAILURE;
        }
    };
    let runtime = tokio::runtime::Runtime::new().expect("threads can be started");
    let ended = runtime.block_on(async {
        let service = server::Cad::new(link::Link::new(dir)).serve(stdio()).await;
        let service = service.map_err(|e| e.to_string())?;
        service.waiting().await.map_err(|e| e.to_string())
    });
    // Reading standard input cannot be broken off; it must not hold the program open.
    runtime.shutdown_background();
    match ended {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            // Standard output belongs to the protocol.
            eprintln!("cad3d-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}
