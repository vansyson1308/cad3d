//! What the program asks of the desktop it runs on: to show an address in the browser, and to show
//! a folder in the file manager. Neither takes anything a page or an agent said.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long a program that shows something is watched for an early end.
const WATCHED: Duration = Duration::from_millis(1500);

/// A program of Windows by its whole path: by its name alone, one of that name laid beside this
/// program would be started before it.
fn windows(program: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
    root.join(program)
}

/// Starts `program` on `what` with nothing of this program's own to read or write: behind an MCP
/// client, standard output belongs to the protocol.
fn show(program: impl AsRef<OsStr>, args: &[&str], what: &Path) -> io::Result<Child> {
    start(Command::new(program).args(args).arg(what))
}

fn start(command: &mut Command) -> io::Result<Child> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

/// Shows `url` in the browser. The address is told in words too, so nothing is lost without one.
pub fn browser(url: &str) {
    let url = Path::new(url);
    let _ = if cfg!(windows) {
        let shower = windows(r"System32\rundll32.exe");
        show(shower, &["url.dll,FileProtocolHandler"], url)
    } else if cfg!(target_os = "macos") {
        show("open", &[], url)
    } else {
        show("xdg-open", &[], url)
    };
}

/// Shows the folder `dir` in the file manager.
pub fn folder(dir: &Path) -> io::Result<()> {
    let dir = std::path::absolute(dir)?;
    let program = if cfg!(windows) {
        windows("explorer.exe")
    } else if cfg!(target_os = "macos") {
        "open".into()
    } else {
        "xdg-open".into()
    };
    #[cfg(not(windows))]
    let mut child = show(&program, &[], &dir)?;
    // Explorer takes a comma for the end of a path that stands without quotes, and no path has one.
    #[cfg(windows)]
    let mut child = {
        use std::os::windows::process::CommandExt;
        let mut quoted = std::ffi::OsString::from("\"");
        quoted.push(&dir);
        quoted.push("\"");
        start(Command::new(&program).raw_arg(quoted))?
    };
    let from = Instant::now();
    while from.elapsed() < WATCHED {
        if let Some(end) = child.try_wait()? {
            // Explorer ends with 1 when all went well.
            return if end.success() || cfg!(windows) {
                Ok(())
            } else {
                Err(io::Error::other(format!("{}: {end}", program.display())))
            };
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // It stays open as long as the user likes, and is seen off when it ends.
    std::thread::spawn(move || child.wait());
    Ok(())
}
