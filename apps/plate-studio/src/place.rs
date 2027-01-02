//! Where the workbench lives: the folder it keeps, the address it answers at, and who has it open.
//! One program at a time owns a folder. Another that wants to work on it finds the owner's address
//! in the folder and asks there, so that every change goes through one store.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use parametric::model::SCHEMA;
use serde_json::Value;

use crate::http::{Door, ask};
use crate::kernel::Springrep;
use crate::key::Key;
use crate::server::{API, App, PROGRAM, serve};
use crate::store::{RealDisk, Store, place};

/// The port it answers at unless that is taken.
pub const PORT: u16 = 7413;

/// How long another program that is opening or closing the folder is waited for.
const SETTLING: Duration = Duration::from_secs(10);

/// Where projects are kept unless the user says otherwise, or the variable that would say it and is
/// not set. Nothing stands in for it: the folder a client starts its programs in is somebody's work.
pub fn default_dir() -> Result<PathBuf, &'static str> {
    let var = |n: &'static str| {
        std::env::var_os(n)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .ok_or(n)
    };
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|_| var("HOME").map(|h| h.join(".local/share")))
    };
    Ok(base?.join("plate-studio"))
}

fn note(dir: &Path) -> PathBuf {
    dir.join("app.port")
}

/// The port the folder's owner said it answers at, last.
fn noted(dir: &Path) -> Option<u16> {
    let url = std::fs::read_to_string(note(dir)).ok()?;
    url.trim()
        .strip_prefix("http://127.0.0.1:")?
        .strip_suffix('/')?
        .parse()
        .ok()
}

pub fn url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/")
}

/// Why the workbench cannot be opened here.
#[derive(Debug)]
pub enum Shut {
    /// Another program has the folder open.
    Taken,
    Failed(String),
}

/// How a workbench is set up that this program opens.
#[derive(Clone, Debug, Default)]
pub struct Own {
    /// The port to answer at and no other. Without one, the last one used for the folder, the usual
    /// one or the next that is free.
    pub port: Option<u16>,
    /// Where the page's files are read from while they are being worked on.
    pub web: Option<PathBuf>,
    /// Where packages are kept. Without it, `exports` in the folder.
    pub exports: Option<PathBuf>,
}

/// The workbench, run by this program on threads of its own until dropped.
pub struct Host {
    door: Arc<Door>,
    app: Arc<App>,
    dir: PathBuf,
    thread: Option<JoinHandle<()>>,
    port: u16,
}

impl Host {
    /// Opens `dir` and answers for it until dropped.
    pub fn open(dir: &Path, own: Own) -> Result<Host, Shut> {
        let failed = |e: io::Error| match e.kind() {
            io::ErrorKind::WouldBlock => Shut::Taken,
            _ => Shut::Failed(format!("không mở được thư mục {}: {e}", dir.display())),
        };
        let store = Store::open(dir, Box::new(RealDisk)).map_err(failed)?;
        let key = Key::new().map_err(failed)?;
        let mut app = App::new(store, Arc::new(Springrep), own.web, key);
        app.exports = own.exports.unwrap_or(app.exports);
        let app = Arc::new(app);
        let tries: Vec<u16> = match own.port {
            Some(p) => vec![p],
            // A page still open goes on with whoever answers at the address it knows.
            None => noted(dir)
                .into_iter()
                .chain(PORT..PORT + 10)
                .chain([0])
                .collect(),
        };
        let mut why = String::new();
        let door = tries
            .into_iter()
            .find_map(|p| match Door::open(p) {
                Ok(d) => Some(d),
                Err(e) => {
                    why = format!("không mở được cổng {p}: {e}");
                    None
                }
            })
            .ok_or_else(|| Shut::Failed(why.clone()))?;
        let port = door.port();
        // The key first: whoever finds the address must find the key that goes with it.
        app.key.leave(dir).map_err(failed)?;
        std::fs::write(note(dir), url(port)).map_err(failed)?;
        let door = Arc::new(door);
        let (own_door, own_app) = (Arc::clone(&door), Arc::downgrade(&app));
        Ok(Host {
            door,
            app,
            dir: dir.to_path_buf(),
            thread: Some(std::thread::spawn(move || serve(&own_app, &own_door))),
            port,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The code of the folder, see [`place`].
    pub fn place(&self) -> &str {
        self.app.store.place()
    }

    /// Waits until the workbench ends, which it does not by itself.
    pub fn wait(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.app.key.take_back(&self.dir);
        // Those who wait for changes would hold it open.
        self.app.store.feed.shut();
        let woken = self.door.shut();
        if let Some(t) = self.thread.take()
            && woken
        {
            let _ = t.join();
        }
    }
}

/// Who answers for a folder.
pub enum Found {
    /// This program, as long as it keeps this.
    Here(Host),
    /// Another, at this port.
    There(u16),
}

/// Opens `dir` as [`Host::open`] does or, where another program has it open, finds that one. One
/// that is only just opening or closing it is waited for. [`Shut::Taken`] is then a program that
/// keeps the folder and does not answer.
pub fn find(dir: &Path, own: &Own) -> Result<Found, Shut> {
    let until = Instant::now() + SETTLING;
    loop {
        match Host::open(dir, own.clone()) {
            Ok(h) => return Ok(Found::Here(h)),
            Err(Shut::Taken) => {}
            Err(e) => return Err(e),
        }
        if let Some(p) = owner(dir).map_err(Shut::Failed)? {
            return Ok(Found::There(p));
        }
        if Instant::now() > until {
            return Err(Shut::Taken);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The program that answers for `dir`, if one does: its port. Whatever else listens at the noted
/// address is told apart by what it says of itself.
pub fn owner(dir: &Path) -> Result<Option<u16>, String> {
    let Some(port) = noted(dir) else {
        return Ok(None);
    };
    let Ok(said) = ask(port, "GET", "/api/meta", &[], None, Duration::from_secs(5)) else {
        return Ok(None);
    };
    let meta: Value = serde_json::from_slice(&said.body).unwrap_or_default();
    if meta["program"] != PROGRAM || meta["place"] != place(dir).as_str() {
        // From before it said these, or another program altogether.
        return match meta["schemaVersion"] {
            Value::Number(_) if meta["program"].is_null() => Err(older()),
            _ => Ok(None),
        };
    }
    // One that knows no declared models answers every request of before, and not those for them.
    if meta["api"] != API || meta["parametric"] != SCHEMA {
        return Err(older());
    }
    Ok(Some(port))
}

fn older() -> String {
    "thư mục dữ liệu đang được một bản Plate Studio khác phiên bản mở. Hãy đóng bản đó rồi thử lại"
        .into()
}

#[cfg(test)]
mod tests {
    use std::net::TcpStream;
    use std::sync::mpsc::channel;

    use super::*;

    /// With no port left on the machine nothing wakes the thread that waits for the next connection.
    #[test]
    fn a_workbench_whose_door_cannot_be_woken_closes_and_frees_the_folder() {
        let name = format!("plate-studio-deaf-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let own = Own {
            port: Some(0),
            ..Own::default()
        };
        let mut host = Host::open(&dir, own).expect("the folder is free");
        let port = host.port();
        host.door = Arc::new(host.door.deaf());
        let (tell, told) = channel();
        std::thread::spawn(move || {
            drop(host);
            tell.send(())
        });
        let closed = told.recv_timeout(Duration::from_secs(10));
        let free = Store::open(&dir, Box::new(RealDisk)).map(drop);
        // Lets that thread go as well.
        let _ = TcpStream::connect(("127.0.0.1", port));
        let _ = std::fs::remove_dir_all(&dir);
        closed.expect("it closes");
        free.expect("the folder is free");
    }
}
