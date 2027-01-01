//! `cad3d-mcp`: an MCP server over standard input and output. An agent designs with it in the same
//! projects its user has open in the browser. It opens no port to other machines, runs no
//! commands, and writes nowhere but in its data folder and the folder set for packages.

#![forbid(unsafe_code)]

mod brief;
mod digit;
mod dock;
mod link;
mod model;
mod motion;
mod path;
mod server;
mod tools;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use link::{Setup, note};
use plate_studio::place::default_dir;
use rmcp::{ServiceExt, transport::stdio};

const HELP: &str = "\
cad3d-mcp: an MCP server for designing with the springrep kernel, on this machine only.

  cad3d-mcp [options]
      Speaks MCP on standard input and output; an MCP client starts it.
      --data-dir FOLDER     where projects are kept; by default the one Plate Studio uses
      --exports-dir FOLDER  where packages are put; by default `exports` in the data folder
      --port N              the port of the workbench it opens where none is open; by default 7413
                            or the next that is free
      --time-limit SECONDS  how long one call may take, 1 to 3600; by default 120
      --read-only           look, propose and preview, but change and export nothing; joins an open
                            workbench and opens none
  cad3d-mcp --version
";

fn setup(args: &[String]) -> Result<Setup, String> {
    let (mut dir, mut exports) = (None, None);
    let (mut port, mut read_only, mut limit) = (None, false, 120);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || {
            let v = it.next().filter(|v| !v.is_empty());
            v.ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--data-dir" => dir = Some(PathBuf::from(value()?)),
            "--exports-dir" => exports = Some(PathBuf::from(value()?)),
            "--port" => {
                let v = value()?;
                port = Some(v.parse().map_err(|_| format!("{v} is no port"))?);
            }
            "--time-limit" => {
                let v = value()?;
                let n = v.parse().ok().filter(|n| (1..=3600).contains(n));
                limit = n.ok_or_else(|| format!("{v} is no time between 1 and 3600 seconds"))?;
            }
            "--read-only" => read_only = true,
            _ => return Err(format!("cannot make sense of: {a}")),
        }
    }
    // Whoever is told a path may have been started in another folder.
    let whole = |p: PathBuf| {
        let full = std::path::absolute(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        if !p.is_absolute() {
            note(&format!(
                "{} is taken from the folder this was started in, as {}. Give the whole path: started elsewhere it is another folder",
                p.display(),
                full.display()
            ));
        }
        Ok::<_, String>(full)
    };
    let usual = || {
        default_dir().map_err(|n| {
            format!("there is no folder to keep projects in: {n} is not set. Set it, or give --data-dir FOLDER")
        })
    };
    let dir = whole(dir.map_or_else(usual, Ok)?)?;
    Ok(Setup {
        exports: whole(exports.unwrap_or_else(|| dir.join("exports")))?,
        dir,
        port,
        read_only,
        limit: Duration::from_secs(limit),
    })
}

fn version() -> String {
    format!(
        "{} (springrep {} {})",
        env!("CARGO_PKG_VERSION"),
        springrep::VERSION,
        springrep::SOURCE
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Some("--version" | "-V") => {
            println!("cad3d-mcp {}", version());
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let setup = match setup(&args) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}\n\n{HELP}");
            return ExitCode::FAILURE;
        }
    };
    note(&format!(
        "version {}, projects in {}, packages in {}",
        version(),
        setup.dir.display(),
        setup.exports.display()
    ));
    let runtime = tokio::runtime::Runtime::new().expect("threads can be started");
    let ended = runtime.block_on(async {
        let service = server::Cad::new(link::Link::new(setup))
            .serve(stdio())
            .await;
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
