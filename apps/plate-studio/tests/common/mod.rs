//! What the tests share: a folder that goes away, kernels that fail or lie, and a plain HTTP
//! client to talk to the server as a program other than its own page would.

#![allow(dead_code)]

pub mod meddler;
pub mod person;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use plate_studio::approval::Trail;
use plate_studio::feed::Feed;
use plate_studio::http::Door;
use plate_studio::kernel::{Kernel, Springrep};
use plate_studio::key::Key;
use plate_studio::model::PlateSpec;
use plate_studio::project::Project;
use plate_studio::server::{App, serve};
use plate_studio::store::{Act, Disk, RealDisk, Store};
use serde_json::Value;
use springrep::{ctx::Ctx, topo::Brep};

static ALONE: Mutex<()> = Mutex::new(());

/// Held by a test that starts a program, until that program has ended or said something, and by one
/// that opens a store, while it does. The tests of a file run at once in one process, and a program
/// just started has every file of that process open until it is under way: a folder that another
/// test closes at that moment stays locked, and whoever opens it next is told that it is in use.
/// That the start has returned is not enough, for the files can be closed a little after it.
pub fn alone() -> MutexGuard<'static, ()> {
    // It guards nothing that a test that failed could have left half done.
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the store in `dir`, which no program that another test starts has a hold of.
pub fn open(dir: &Dir, disk: Box<dyn Disk>) -> std::io::Result<Store> {
    let _alone = alone();
    Store::open(&dir.0, disk)
}

/// An empty folder of the test's own.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        let name = |n: u32| format!("plate-studio-test-{}-{n}", std::process::id());
        (0..1000)
            .map(|n| std::env::temp_dir().join(name(n)))
            .find(|d| std::fs::create_dir(d).is_ok())
            .map(Dir)
            .expect("a temporary folder")
    }

    /// The project files in it.
    pub fn projects(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = std::fs::read_dir(self.0.join("projects"))
            .expect("the folder is there")
            .map(|e| e.expect("an entry").path())
            .collect();
        all.sort();
        all
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A disk with no room left while its switch is on.
pub struct FullDisk(pub Arc<AtomicBool>);

impl Disk for FullDisk {
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if self.0.load(Ordering::SeqCst) {
            // Part of the file gets down before the room runs out.
            std::fs::write(path, &bytes[..bytes.len() / 2])?;
            return Err(std::io::ErrorKind::StorageFull.into());
        }
        RealDisk.write(path, bytes)
    }
}

/// A kernel whose solid is another plate's: the same volume, one hole elsewhere.
pub struct Lies(pub fn(&PlateSpec) -> PlateSpec);

impl Kernel for Lies {
    fn solid(&self, ctx: &Ctx, spec: &PlateSpec) -> springrep::Result<Brep> {
        Springrep.solid(ctx, &(self.0)(spec))
    }
    fn step(&self, ctx: &Ctx, solid: &Brep, name: &str) -> springrep::Result<String> {
        Springrep.step(ctx, solid, name)
    }
}

/// A kernel that writes STEP text as `change` leaves it.
pub struct Garbles(pub fn(String) -> String);

impl Kernel for Garbles {
    fn solid(&self, ctx: &Ctx, spec: &PlateSpec) -> springrep::Result<Brep> {
        Springrep.solid(ctx, spec)
    }
    fn step(&self, ctx: &Ctx, solid: &Brep, name: &str) -> springrep::Result<String> {
        Springrep.step(ctx, solid, name).map(self.0)
    }
}

/// A kernel that panics.
pub struct Panics;

impl Kernel for Panics {
    fn solid(&self, _: &Ctx, _: &PlateSpec) -> springrep::Result<Brep> {
        panic!("a fault in the kernel")
    }
    fn step(&self, _: &Ctx, _: &Brep, _: &str) -> springrep::Result<String> {
        panic!("a fault in the kernel")
    }
}

/// A kernel that says when it starts a solid, and goes on when told.
pub struct Waits {
    started: Mutex<Sender<()>>,
    go: Mutex<Receiver<()>>,
}

impl Waits {
    /// The kernel, where its starts are heard, and what lets each go on.
    pub fn new() -> (Waits, Receiver<()>, Sender<()>) {
        let (started, heard) = channel();
        let (tell, go) = channel();
        let k = Waits {
            started: Mutex::new(started),
            go: Mutex::new(go),
        };
        (k, heard, tell)
    }
}

impl Kernel for Waits {
    fn solid(&self, ctx: &Ctx, spec: &PlateSpec) -> springrep::Result<Brep> {
        let _ = self.started.lock().expect("not poisoned").send(());
        let _ = self.go.lock().expect("not poisoned").recv();
        Springrep.solid(ctx, spec)
    }
    fn step(&self, ctx: &Ctx, solid: &Brep, name: &str) -> springrep::Result<String> {
        Springrep.step(ctx, solid, name)
    }
}

pub struct Got {
    pub status: u16,
    pub head: String,
    pub body: Vec<u8>,
}

impl Got {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&self.body)))
    }

    pub fn code(&self) -> String {
        self.json()["error"]["code"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|l| {
            let (n, v) = l.split_once(':')?;
            n.eq_ignore_ascii_case(name).then(|| v.trim())
        })
    }
}

/// Puts the sample in a store that has nothing yet.
pub fn stock(store: &Store) {
    if store.list().expect("a list").is_empty() {
        let p = Project::sample();
        let trail = Trail::made_up(&p);
        let act = Act::new("a test", "Tạo dự án mẫu");
        store.create(p, trail, &act).expect("the sample is stored");
    }
}

/// The app served on a port of its own until dropped.
pub struct Running {
    door: Arc<Door>,
    feed: Arc<Feed>,
    thread: Option<JoinHandle<()>>,
    pub port: u16,
    /// What a program shows to be let in.
    pub key: String,
    /// Let go of once the door is shut, and not before.
    _app: Arc<App>,
}

impl Running {
    pub fn start(dir: &Dir, kernel: Arc<dyn Kernel>, disk: Box<dyn Disk>) -> Running {
        let store = open(dir, disk).expect("the store opens");
        let key = Key::new().expect("a key");
        let shown = key.show().to_string();
        stock(&store);
        let feed = Arc::clone(&store.feed);
        let app = Arc::new(App::new(store, kernel, None, key));
        let door = Arc::new(Door::open(0).expect("a free port"));
        let port = door.port();
        let (own, weak) = (Arc::clone(&door), Arc::downgrade(&app));
        Running {
            door,
            feed,
            thread: Some(std::thread::spawn(move || serve(&weak, &own))),
            _app: app,
            port,
            key: shown,
        }
    }

    pub fn plain(dir: &Dir) -> Running {
        Running::start(dir, Arc::new(Springrep), Box::new(RealDisk))
    }

    /// Sends `head` lines and `body` as they are.
    pub fn raw(&self, first: &str, head: &[&str], body: &[u8]) -> Got {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).expect("it listens");
        let mut text = format!(
            "{first} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        for h in head {
            text += h;
            text += "\r\n";
        }
        text += "\r\n";
        s.write_all(text.as_bytes()).expect("it reads");
        // A refusal may close the line before a long body is all sent.
        let _ = s.write_all(body);
        let mut all = Vec::new();
        let _ = s.read_to_end(&mut all);
        let end = all
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("an answer with a head");
        let head = String::from_utf8_lossy(&all[..end]).into_owned();
        let status = head[9..12].parse().expect("a status");
        let body = all[end + 4..].to_vec();
        Got { status, head, body }
    }

    pub fn send(&self, method: &str, path: &str, body: &Value) -> Got {
        let host = format!("Host: 127.0.0.1:{}", self.port);
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        self.raw(
            &format!("{method} {path}"),
            &[&host, "Content-Type: application/json"],
            text.as_bytes(),
        )
    }

    pub fn get(&self, path: &str) -> Got {
        self.send("GET", path, &Value::Null)
    }

    pub fn post(&self, path: &str, body: &Value) -> Got {
        self.send("POST", path, body)
    }

    /// Asks as the program `name` would, calling the request `job`.
    pub fn program(&self, name: &str, job: &str, method: &str, path: &str, body: &Value) -> Got {
        let host = format!("Host: 127.0.0.1:{}", self.port);
        let key = format!("Authorization: Bearer {}", self.key);
        let (name, job) = (format!("X-Client: {name}"), format!("X-Job: {job}"));
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        self.raw(
            &format!("{method} /api/client/{path}"),
            &[&host, "Content-Type: application/json", &key, &name, &job],
            text.as_bytes(),
        )
    }

    /// Has a person approve the draft of `id`, or its revision `of`: the project then.
    pub fn approve(&self, id: &str, of: Option<&str>) -> Value {
        person::approve(self.port, id, of)
    }

    /// The only project there is, whose R1 a person has approved.
    pub fn sample_approved(&self) -> Value {
        let p = self.only_project();
        self.approve(p["id"].as_str().expect("an id"), Some("R1"))
    }

    /// The only project there is, opened.
    pub fn only_project(&self) -> Value {
        let list = self.get("/api/projects").json();
        let all = list["projects"].as_array().expect("a list");
        assert_eq!(all.len(), 1);
        let id = all[0]["id"].as_str().expect("an id");
        self.get(&format!("/api/projects/{id}")).json()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.feed.shut();
        self.door.shut();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
