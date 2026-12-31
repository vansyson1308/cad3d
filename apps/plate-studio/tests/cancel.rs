//! A program takes a call back. What counts is which came first, its word or the writing, and that is
//! settled at one place: so each test here puts the word at a moment of its own, and none hopes that
//! a pause is long enough. Before the writing nothing is left of the call. After it everything is,
//! and nobody is told otherwise.

mod common;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::meddler::Meddler;
use common::{Dir, Got, Running, Waits};
use plate_studio::http::{ask, ask_if};
use plate_studio::kernel::Springrep;
use plate_studio::store::RealDisk;
use serde_json::{Value, json};

const TARGET: &str =
    include_str!("../../parametric/tests/fixtures/round10/two-strokes.target.json");
const LEVER: &str = include_str!("../../parametric/tests/fixtures/lever.json");
const LIGHT: &str =
    include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-50-50.json");
const SEGMENTS: &str =
    include_str!("../../morph-one/tests/contracts/segment-trace-v1/fixture-0-9-0.json");

const ME: &str = "mcp:thử";
const SOON: Duration = Duration::from_secs(60);

fn read(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

fn wanted(name: &str) -> Value {
    json!({ "target": read(TARGET), "name": name })
}

/// Who may ask the workbench, from any thread.
#[derive(Clone)]
struct Door {
    port: u16,
    key: String,
}

impl Door {
    fn of(s: &Running) -> Door {
        Door {
            port: s.port,
            key: s.key.clone(),
        }
    }

    /// Takes back what `who` calls `job`: what the workbench says of it.
    fn cancel(&self, who: &str, job: &str) -> Value {
        let key = format!("Bearer {}", self.key);
        let headers = [
            ("Authorization", key.as_str()),
            ("X-Client", who),
            ("X-Job", "the word"),
        ];
        let body = json!({ "job": job }).to_string();
        let said = ask(
            self.port,
            "POST",
            "/api/client/cancel",
            &headers,
            Some(body.as_bytes()),
            SOON,
        );
        let said = said.expect("it answers");
        assert_eq!(said.status, 200);
        serde_json::from_slice(&said.body).expect("JSON")
    }

    /// Sends the head of a request and no more. Once this is back, the workbench has read it and
    /// waits for the rest.
    fn begin(&self, who: &str, job: &str, path: &str, body: &Value) -> Begun {
        let body = body.to_string().into_bytes();
        let mut line = TcpStream::connect(("127.0.0.1", self.port)).expect("it listens");
        line.set_read_timeout(Some(SOON)).expect("set");
        let head = format!(
            "POST /api/client/{path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nAuthorization: Bearer {}\r\nX-Client: {who}\r\nX-Job: {job}\r\nExpect: 100-continue\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            self.port,
            self.key,
            body.len()
        );
        line.write_all(head.as_bytes()).expect("sent");
        let go = b"HTTP/1.1 100 Continue\r\n\r\n";
        let mut got = vec![0; go.len()];
        line.read_exact(&mut got).expect("it says to go on");
        assert_eq!(got, go);
        Begun { line, body }
    }
}

struct Begun {
    line: TcpStream,
    body: Vec<u8>,
}

impl Begun {
    /// Sends the rest, and waits for the answer.
    fn finish(mut self) -> (u16, Value) {
        self.line.write_all(&self.body).expect("sent");
        let mut all = Vec::new();
        self.line.read_to_end(&mut all).expect("an answer");
        let end = all.windows(4).position(|w| w == b"\r\n\r\n");
        let (head, body) = all.split_at(end.expect("a head") + 4);
        let head = String::from_utf8_lossy(head);
        let status = head[9..12].parse().expect("a status");
        (status, serde_json::from_slice(body).expect("JSON"))
    }
}

/// Every file under `dir`, by its place, and what is in it. The two that the workbench holds for as long
/// as it runs are empty by its own rule, and some systems let nobody else read a file that is held: of
/// those there is their name and how long they are.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, at: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(at).expect("a folder") {
            let p = e.expect("an entry").path();
            if p.is_dir() {
                walk(root, &p, into);
            } else {
                let name = p.strip_prefix(root).expect("in it").to_string_lossy();
                let held = *name == *"app.lock" || name.starts_with("app.run-");
                let there = match std::fs::read(&p) {
                    Err(_) if held => {
                        let long = p.metadata().expect("a file").len();
                        format!("held, {long} bytes").into_bytes()
                    }
                    all => all.expect("a file"),
                };
                into.insert(name.into_owned(), there);
            }
        }
    }
    let mut all = BTreeMap::new();
    walk(dir, dir, &mut all);
    all
}

fn drafts(s: &Running) -> usize {
    let all = s.get("/api/models").json();
    all["models"].as_array().expect("a list").len()
}

fn superseded((status, said): &(u16, Value)) {
    let code = said["error"]["code"].as_str();
    assert_eq!((*status, code), (409, Some("superseded")), "{said}");
}

/// The word comes before there is anything to do: the workbench knows of the call by its head alone.
#[test]
fn a_call_taken_back_before_its_work_is_known_is_never_begun() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let d = Door::of(&s);
    let before = files(&dir.0);
    let call = d.begin(ME, "7", "models/synthesize", &wanted("Sớm"));
    assert_eq!(d.cancel(ME, "7")["canceled"], true);
    // Said twice, it is as true as before.
    assert_eq!(d.cancel(ME, "7")["canceled"], true);
    superseded(&call.finish());
    assert_eq!(drafts(&s), 0);
    assert_eq!(files(&dir.0), before, "something was left");
    // Nothing is under way by that name any more, and what is called so next is another call.
    assert_eq!(d.cancel(ME, "7")["canceled"], false);
    let (status, made) = d
        .begin(ME, "7", "models/synthesize", &wanted("Sớm"))
        .finish();
    assert_eq!(status, 201, "{made}");
    assert_eq!(drafts(&s), 1);
}

/// The word comes with the new file whole on the disk, and only its name not given yet.
#[test]
fn a_call_taken_back_at_the_last_moment_before_the_writing_leaves_nothing() {
    let dir = Dir::new();
    let disk = Meddler::default();
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
    let d = Door::of(&s);
    let before = files(&dir.0);
    let (tell, heard) = channel();
    let there = d.clone();
    disk.next(move |_| tell.send(there.cancel(ME, "7")).expect("heard"));
    let got = d
        .begin(ME, "7", "models/synthesize", &wanted("Phút chót"))
        .finish();
    assert_eq!(heard.try_recv().expect("it was said")["canceled"], true);
    superseded(&got);
    assert_eq!(drafts(&s), 0);
    assert_eq!(files(&dir.0), before, "something was left");
}

/// The word comes when the new file has taken the place of the old one and the answer is not out: too
/// late, and it is told so. The change stays, and the caller has its answer.
#[test]
fn a_word_that_comes_after_the_writing_changes_nothing_and_is_told_so() {
    let dir = Dir::new();
    let disk = Meddler::default();
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
    let d = Door::of(&s);
    let (_, made) = d
        .begin(ME, "1", "models/synthesize", &wanted("Đã ghi"))
        .finish();
    assert_eq!(d.cancel(ME, "1")["canceled"], false);
    let id = made["id"].as_str().expect("an id").to_string();
    let edit = json!({ "version": made["version"], "note": "đổi ghi chú" });
    let (_, put) = d
        .begin(ME, "2", &format!("models/{id}/propose"), &edit)
        .finish();
    let p = &put["proposal"];
    let (tell, heard) = channel();
    let there = d.clone();
    disk.at_the_rename(move |beside, path| {
        std::fs::rename(beside, path)?;
        tell.send(there.cancel(ME, "3")).expect("heard");
        Ok(())
    });
    let word = json!({ "proposal": p["id"], "version": p["baseVersion"] });
    let (status, done) = d
        .begin(ME, "3", &format!("models/{id}/apply"), &word)
        .finish();
    let told = heard.try_recv().expect("it was said");
    assert_eq!(told["canceled"], false);
    assert_eq!(told["state"], "committed");
    assert_eq!((status, &done["applied"]["already"]), (200, &json!(false)));
    let now = s.get(&format!("/api/models/{id}")).json();
    assert_eq!(now["draft"]["note"], "đổi ghi chú");
    assert_eq!(now["version"], done["version"]);
}

/// The kernel is busy with somebody else's work while a call waits behind it. Taking that call back
/// lets go of it and of nothing else.
#[test]
fn a_call_taken_back_while_it_waits_for_the_kernel_lets_the_others_be() {
    let dir = Dir::new();
    let (kernel, started, go) = Waits::new();
    let s = Running::start(&dir, Arc::new(kernel), Box::new(RealDisk));
    let d = Door::of(&s);
    let plate = s.only_project()["id"].as_str().expect("an id").to_string();
    let path = format!("projects/{plate}/evaluate");
    let build = json!({ "build": true });
    std::thread::scope(|t| {
        let other = t.spawn(|| s.program("mcp:khác", "7", "POST", &path, &build));
        started.recv_timeout(SOON).expect("the kernel starts");
        let call = d.begin(ME, "7", "models/synthesize", &wanted("Chờ"));
        // Of the same name as the other's, and it is not the other's.
        let told = d.cancel(ME, "7");
        let mine = told["canceled"]
            .as_bool()
            .expect("a word")
            .then(|| call.finish());
        // Whatever came of it, the other goes on: nothing here may leave it waiting.
        go.send(()).expect("it waits");
        assert_eq!(other.join().expect("an answer").status, 200);
        superseded(&mine.unwrap_or_else(|| panic!("it was not found: {told}")));
        assert_eq!(drafts(&s), 0);
    });
}

/// A name nobody has goes by unnoticed: the call that has it later is not hit, and neither is one of
/// that name that another client makes.
#[test]
fn a_word_for_a_call_that_is_not_there_hits_no_other_now_or_later() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let d = Door::of(&s);
    let other = d.begin(
        "mcp:khác",
        "9",
        "models/synthesize",
        &wanted("Của người khác"),
    );
    for _ in 0..3 {
        let told = d.cancel(ME, "9");
        assert_eq!(told["canceled"], false, "{told}");
        assert_eq!(told["state"], "unknown", "{told}");
    }
    let mine = d.begin(ME, "9", "models/synthesize", &wanted("Của tôi"));
    for (call, whose) in [(other, "another's"), (mine, "a later one")] {
        let (status, said) = call.finish();
        assert_eq!(status, 201, "{whose}: {said}");
    }
    assert_eq!(drafts(&s), 2);
}

/// A client that goes away with its call half said leaves nothing that could take a later one back.
#[test]
fn a_call_that_was_never_finished_is_forgotten_with_its_line() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let d = Door::of(&s);
    let gone = d.begin(ME, "7", "models/synthesize", &wanted("Bỏ dở"));
    assert_eq!(d.cancel(ME, "7")["canceled"], true);
    drop(gone);
    // The line it was on is over as soon as the workbench reads its end.
    let until = std::time::Instant::now() + SOON;
    while d.cancel(ME, "7")["canceled"] == true {
        assert!(std::time::Instant::now() < until, "it is still there");
        std::thread::yield_now();
    }
    assert_eq!(drafts(&s), 0);
    let (status, said) = d
        .begin(ME, "7", "models/synthesize", &wanted("Làm lại"))
        .finish();
    assert_eq!(status, 201, "{said}");
}

/// The caller's side of it: it looks once more whether the request is wanted when the workbench knows
/// of it, and never sends one that is not. A line that ends before that has carried out nothing, and
/// is told apart from one that ends later.
#[test]
fn a_request_that_is_not_wanted_any_more_is_never_sent_whole() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let d = Door::of(&s);
    let before = files(&dir.0);
    let key = format!("Bearer {}", s.key);
    let post = |port: u16, key: &str, still: &dyn Fn() -> bool| {
        let headers = [("Authorization", key), ("X-Client", ME), ("X-Job", "7")];
        let body = wanted("Thôi").to_string();
        ask_if(
            port,
            "POST",
            "/api/client/models/synthesize",
            &headers,
            body.as_bytes(),
            SOON,
            still,
        )
    };
    let told = Mutex::new(Value::Null);
    let said = post(s.port, &key, &|| {
        *told.lock().expect("whole") = d.cancel(ME, "7");
        false
    });
    assert!(said.expect("no fault").is_none());
    // It was asked with the call known to the workbench.
    assert_eq!(told.lock().expect("whole")["state"], "stopped");
    // One without the key hears so before it says what it wants.
    let said = post(s.port, "Bearer nothing", &|| panic!("it is not to go on"));
    assert_eq!(said.expect("no fault").expect("an answer").status, 401);
    assert_eq!(drafts(&s), 0);
    assert_eq!(files(&dir.0), before);
    // A door that opens and says nothing.
    let mute = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a free port");
    let port = mute.local_addr().expect("an address").port();
    let shut = std::thread::spawn(move || drop(mute.accept()));
    let lost = post(port, &key, &|| true).err().expect("no answer");
    assert_eq!(lost.kind(), std::io::ErrorKind::ConnectionRefused);
    shut.join().expect("it ends");
    let said = post(s.port, &key, &|| true).expect("no fault");
    assert_eq!(said.expect("an answer").status, 201);
}

/// One workbench, and a disk at which every call can be taken back the moment it is about to write.
struct Bench {
    dir: Dir,
    s: Running,
    disk: Meddler,
    next: Mutex<u32>,
}

impl Bench {
    fn new() -> Bench {
        let dir = Dir::new();
        let disk = Meddler::default();
        let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
        Bench {
            dir,
            s,
            disk,
            next: Mutex::new(0),
        }
    }

    fn say(&self, method: &str, path: &str, body: &Value) -> (String, Got) {
        let mut n = self.next.lock().expect("whole");
        *n += 1;
        let job = format!("n{n}");
        let got = self.s.program(ME, &job, method, path, body);
        (job, got)
    }

    /// Asks for something to be written and takes it back as it is about to be: nothing is written.
    /// Then asks again and leaves it: that is written, and its answer comes back.
    fn both(&self, method: &str, path: &str, body: &Value) -> Value {
        let before = files(&self.dir.0);
        let d = Door::of(&self.s);
        let (tell, heard): (_, Receiver<Value>) = channel();
        let job = format!("n{}", *self.next.lock().expect("whole") + 1);
        self.disk
            .next(move |_| tell.send(d.cancel(ME, &job)).expect("heard"));
        let (_, got) = self.say(method, path, body);
        assert!(!self.disk.waits(), "{path}: it came to no writing");
        let told = heard.try_recv().expect("it was said");
        assert_eq!(told["canceled"], true, "{path}: {told}");
        superseded(&(got.status, got.json()));
        let after = files(&self.dir.0);
        let names = |f: &BTreeMap<String, Vec<u8>>| f.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&after), names(&before), "{path}: a file more or less");
        assert!(after == before, "{path}: a file is another");
        let (_, got) = self.say(method, path, body);
        let text = String::from_utf8_lossy(&got.body).into_owned();
        assert!(got.status < 300, "{path}: {} {text}", got.status);
        assert!(files(&self.dir.0) != before, "{path}: nothing was written");
        serde_json::from_slice(&got.body).unwrap_or_default()
    }
}

/// Every call of a program that writes, of every kind of project: one rule for all of them.
#[test]
fn whatever_a_program_has_written_can_be_taken_back_until_it_is() {
    let b = Bench::new();
    let id = |v: &Value| v["id"].as_str().expect("an id").to_string();
    let edits = [
        ("projects", "plate.width", 180.0, json!(["plate_size"])),
        ("docks", "shell.height", 30.0, json!([])),
        ("digits", "bar.gap", 4.0, json!([])),
    ];
    for (at, figure, to, unlock) in edits {
        let made = b.both("POST", at, &json!({ "name": "Một" }));
        let of = format!("{at}/{}", id(&made));
        let change = json!({ "version": 1, "set": { figure: to }, "unlock": unlock });
        let p = b.both("POST", &format!("{of}/propose"), &change)["proposal"].clone();
        let word = json!({ "proposal": p["id"], "version": p["baseVersion"] });
        let now = b.both("POST", &format!("{of}/apply"), &word);
        b.both(
            "POST",
            &format!("{of}/step"),
            &json!({ "version": now["version"] }),
        );
        if at == "projects" {
            continue;
        }
        let now = b.s.get(&format!("/api/{of}")).json();
        let freeze =
            json!({ "version": now["version"], "name": "Mốc", "contentHash": now["contentHash"] });
        b.both("POST", &format!("{of}/revisions"), &freeze);
        let mut export = json!({ "revision": "R1", "contentHash": now["contentHash"] });
        if at == "digits" {
            export["stand"] = json!({ "mask": 91 });
        }
        b.both("POST", &format!("{of}/export"), &export);
    }
    b.both("POST", "traces", &json!({ "text": LIGHT }));
    b.both("POST", "segment-traces", &json!({ "text": SEGMENTS }));

    let made = b.both(
        "POST",
        "models",
        &json!({ "name": "Cần", "model": read(LEVER) }),
    );
    let of = format!("models/{}", id(&made));
    let change = json!({ "version": made["version"], "note": "đổi" });
    let p = b.both("POST", &format!("{of}/propose"), &change)["proposal"].clone();
    let word = json!({ "proposal": p["id"], "version": p["baseVersion"] });
    let now = b.both("POST", &format!("{of}/apply"), &word);
    let name = json!({ "version": now["version"], "name": "Cần khác" });
    b.both("PUT", &format!("{of}/name"), &name);
    b.both("POST", "models/synthesize", &wanted("Đường"));
}
