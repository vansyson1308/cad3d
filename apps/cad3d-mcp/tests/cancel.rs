//! A client takes a call back while the workbench is another program's. The call and the word that
//! takes it back go to the workbench on lines of their own, so either may get there first. Here a
//! program stands between the two and lets each through when the test says so: which comes first is
//! chosen, and not hoped for.

mod common;

use std::collections::BTreeMap;
use std::io::{Read, Write, copy};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::meddler::Meddler;
use common::{Dir, Hand, json_of, page};
use plate_studio::feed::Feed;
use plate_studio::http::Door;
use plate_studio::kernel::Springrep;
use plate_studio::key::Key;
use plate_studio::place::url;
use plate_studio::server::{App, serve};
use plate_studio::store::Store;
use serde_json::{Value, json};

const TARGET: &str =
    include_str!("../../parametric/tests/fixtures/round10/two-strokes.target.json");
const SOON: Duration = Duration::from_secs(60);
const CALL: &str = "/api/client/models/synthesize";
const WORD: &str = "/api/client/cancel";

fn wanted(name: &str) -> Value {
    let target: Value = serde_json::from_str(TARGET).expect("JSON");
    json!({ "name": "cad_path_synthesize", "arguments": { "target": target, "name": name } })
}

fn cancelled(id: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": id } })
}

/// What passes: the head of a request has come, its answer has, or its line is over.
#[derive(Debug, PartialEq)]
enum Seen {
    Came(String),
    Answered(String),
    Over(String),
}

type Held = Arc<Mutex<BTreeMap<String, Receiver<()>>>>;

/// The program between: it listens at a port of its own.
struct Between {
    port: u16,
    seen: Receiver<Seen>,
    held: Held,
}

impl Between {
    fn new(workbench: u16) -> Between {
        let door = TcpListener::bind(("127.0.0.1", 0)).expect("a free port");
        let port = door.local_addr().expect("an address").port();
        let (tell, seen) = channel();
        let held = Held::default();
        let own = Arc::clone(&held);
        std::thread::spawn(move || {
            for line in door.incoming().map_while(Result::ok) {
                let (tell, held) = (tell.clone(), Arc::clone(&own));
                std::thread::spawn(move || pass(line, workbench, &tell, &held));
            }
        });
        Between { port, seen, held }
    }

    /// Keeps the next request for `path` back until what this gives is told, or dropped.
    fn hold(&self, path: &str) -> Sender<()> {
        let (go, wait) = channel();
        self.held.lock().expect("whole").insert(path.into(), wait);
        go
    }

    /// The same with the answer to it, by which time the workbench is done with the request.
    fn hold_answer(&self, path: &str) -> Sender<()> {
        self.hold(&answer_to(path))
    }

    fn until(&self, what: &Seen) {
        while self.seen.recv_timeout(SOON).expect("it passes") != *what {}
    }
}

fn answer_to(path: &str) -> String {
    format!("answer to {path}")
}

fn pass(mut from: TcpStream, workbench: u16, tell: &Sender<Seen>, held: &Held) {
    let mut head = Vec::new();
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let mut part = [0; 1024];
        match from.read(&mut part) {
            Ok(n) if n > 0 => head.extend_from_slice(&part[..n]),
            _ => return,
        }
    }
    let first = String::from_utf8_lossy(&head).into_owned();
    // It carries the workbench's own name, or it would be turned away as one from elsewhere.
    let port = |n: u16| format!("Host: 127.0.0.1:{n}\r\n");
    let mine = from.local_addr().expect("an address").port();
    let text = head.windows(4).position(|w| w == b"\r\n\r\n").expect("so") + 4;
    let renamed = first[..text].replace(&port(mine), &port(workbench));
    let path = first.split(' ').nth(1).unwrap_or_default().to_string();
    let _ = tell.send(Seen::Came(path.clone()));
    let wait = held.lock().expect("whole").remove(&path);
    if let Some(wait) = wait {
        let _ = wait.recv_timeout(SOON);
    }
    let mut to = TcpStream::connect(("127.0.0.1", workbench)).expect("it listens");
    let _ = to.write_all(renamed.as_bytes());
    let _ = to.write_all(&head[text..]);
    let (mut rest, mut into) = (
        from.try_clone().expect("cloned"),
        to.try_clone().expect("cloned"),
    );
    let there = std::thread::spawn(move || {
        let _ = copy(&mut rest, &mut into);
        let _ = into.shutdown(Shutdown::Write);
    });
    let mut part = [0; 4096];
    let mut answered = false;
    while let Ok(n @ 1..) = to.read(&mut part) {
        // The word to go on with the body is not the answer.
        if !answered && !part[..n].starts_with(b"HTTP/1.1 100") {
            answered = true;
            let _ = tell.send(Seen::Answered(path.clone()));
            let wait = held.lock().expect("whole").remove(&answer_to(&path));
            if let Some(wait) = wait {
                let _ = wait.recv_timeout(SOON);
            }
        }
        if from.write_all(&part[..n]).is_err() {
            break;
        }
    }
    let _ = from.shutdown(Shutdown::Both);
    let _ = there.join();
    let _ = tell.send(Seen::Over(path));
}

/// A workbench of another program on the folder, with a disk the test has a hand on.
struct Bench {
    door: Arc<Door>,
    feed: Arc<Feed>,
    thread: Option<std::thread::JoinHandle<()>>,
    disk: Meddler,
    /// Let go of once the door is shut, and not before.
    _app: Arc<App>,
}

impl Bench {
    /// Opens it, with the way to it through what stands between.
    fn open(dir: &Dir) -> (Bench, Between) {
        let disk = Meddler::default();
        let store = Store::open(&dir.data(), Box::new(disk.clone())).expect("it opens");
        let feed = Arc::clone(&store.feed);
        let key = Key::new().expect("a key");
        key.leave(&dir.data()).expect("written");
        let app = Arc::new(App::new(store, Arc::new(Springrep), None, key));
        let door = Arc::new(Door::open(0).expect("a free port"));
        let between = Between::new(door.port());
        std::fs::write(dir.data().join("app.port"), url(between.port)).expect("written");
        let (own, weak) = (Arc::clone(&door), Arc::downgrade(&app));
        let bench = Bench {
            door,
            feed,
            thread: Some(std::thread::spawn(move || serve(&weak, &own))),
            _app: app,
            disk,
        };
        (bench, between)
    }

    /// The names of the drafts there are, asked at the workbench's own door.
    fn drafts(&self) -> Vec<String> {
        let all = json_of(&page(self.door.port(), "GET", "/api/models", Value::Null));
        let all = all["models"].as_array().expect("a list").iter();
        let mut all: Vec<String> = all
            .map(|m| m["name"].as_str().expect("a name").to_string())
            .collect();
        all.sort();
        all
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.feed.shut();
        self.door.shut();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Files that are only on their way down: none may be left once nothing is under way.
fn unfinished(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).expect("a folder") {
        let p = e.expect("an entry").path();
        let name = p
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        if p.is_dir() {
            out.extend(unfinished(&p));
        } else if name.contains(".tmp-") && !name.ends_with(".run") {
            out.push(name);
        }
    }
    out
}

/// The word gets to the workbench, and is answered, while the call it is about is still on its way.
#[test]
fn a_word_that_overtakes_its_call_still_stops_it() {
    let dir = Dir::new();
    let (bench, between) = Bench::open(&dir);
    let (mut h, _) = Hand::start(&dir, &[]);
    let go = between.hold(CALL);
    let call = h.send("tools/call", wanted("Bị vượt"));
    between.until(&Seen::Came(CALL.into()));
    h.say(cancelled(&json!(call)));
    between.until(&Seen::Over(WORD.into()));
    go.send(()).expect("it is held");
    between.until(&Seen::Over(CALL.into()));
    assert_eq!(bench.drafts(), Vec::<String>::new());
    // It goes on answering, and says nothing of the call that was taken back.
    let list = h.ask(
        "tools/call",
        json!({ "name": "cad_list_projects", "arguments": {} }),
    );
    assert!(list["result"]["isError"] != true, "{list}");
    let (status, _) = h.end();
    assert!(status);
    assert_eq!(unfinished(&dir.data()), Vec::<String>::new());
}

/// Two clients number their calls alike. One takes each of its own back in the same breath, the other
/// none: the first has nothing, the other everything.
#[test]
fn a_word_in_the_same_breath_as_its_call_stops_that_one_and_no_other() {
    let dir = Dir::new();
    let (bench, _between) = Bench::open(&dir);
    let (mut a, _) = Hand::start(&dir, &[]);
    let (mut b, _) = Hand::start(&dir, &[]);
    let mut kept = Vec::new();
    for k in 0..5 {
        let name = format!("Giữ {k}");
        let id = b.send("tools/call", wanted(&name));
        let same = a.send("tools/call", wanted(&format!("Bỏ {k}")));
        assert_eq!(id, same);
        a.say(cancelled(&json!(same)));
        a.say(cancelled(&json!(same)));
        let made = b.hear(SOON).expect("an answer");
        assert_eq!(made["id"], json!(id));
        assert!(made["result"]["isError"] != true, "{made}");
        kept.push(name);
    }
    // Asked in its turn, it has nothing else to say.
    let list = a.ask(
        "tools/call",
        json!({ "name": "cad_list_projects", "arguments": {} }),
    );
    let list = list["result"]["structuredContent"]["projects"].clone();
    assert_eq!(list.as_array().map(Vec::len), Some(kept.len()));
    assert!(a.end().0 && b.end().0);
    assert_eq!(bench.drafts(), kept);
    assert_eq!(unfinished(&dir.data()), Vec::<String>::new());
}

/// A word for no call, and one that comes when its call is long answered.
#[test]
fn a_word_for_no_call_or_for_one_that_is_answered_does_nothing() {
    let dir = Dir::new();
    let (bench, _between) = Bench::open(&dir);
    let (mut h, _) = Hand::start(&dir, &[]);
    // The next call is to have the first of these for its number.
    for id in [json!(2), json!(999), json!("không có")] {
        h.say(cancelled(&id));
    }
    let made = h.ask("tools/call", wanted("Còn nguyên"));
    assert_eq!(made["id"], 2);
    assert!(made["result"]["isError"] != true, "{made}");
    h.say(cancelled(&json!(2)));
    let again = h.ask("tools/call", wanted("Còn nguyên"));
    assert_eq!(again["result"]["structuredContent"]["already"], true);
    assert!(h.end().0);
    assert_eq!(bench.drafts(), ["Còn nguyên"]);
}

/// The workbench has made the draft and forgotten the call, and its answer is still on its way when the
/// word comes. The draft stays. The client is sent no answer, as the protocol has it, but the log tells.
#[test]
fn a_word_that_comes_when_all_is_done_leaves_the_draft_and_is_noted() {
    let dir = Dir::new();
    let (bench, between) = Bench::open(&dir);
    let (mut h, _) = Hand::start(&dir, &[]);
    let go = between.hold_answer(CALL);
    let call = h.send("tools/call", wanted("Đã xong"));
    between.until(&Seen::Answered(CALL.into()));
    assert_eq!(bench.drafts(), ["Đã xong"]);
    h.say(cancelled(&json!(call)));
    between.until(&Seen::Over(WORD.into()));
    go.send(()).expect("it is held");
    // The next answer is that of the next call.
    let list = json!({ "name": "cad_list_projects", "arguments": {} });
    let next = h.ask("tools/call", list);
    assert_ne!(next["id"], json!(call));
    let (status, log) = h.end();
    assert!(status);
    let told = log.lines().filter(|l| l.contains("already done")).count();
    assert_eq!(told, 1, "{log}");
    assert_eq!(bench.drafts(), ["Đã xong"]);
}

/// The time of a call is up when what it was to do is done and only its answer is not out yet. That it
/// was stopped would not be so: the answer is what it did.
#[test]
fn a_call_whose_time_is_up_once_it_has_written_is_answered_with_what_it_wrote() {
    let dir = Dir::new();
    let (bench, between) = Bench::open(&dir);
    let (mut h, _) = Hand::start(&dir, &["--time-limit", "2"]);
    let of = |v: &Value| v["structuredContent"].clone();
    let made = of(&h.tool("cad_create_lightdock", json!({ "name": "Đèn" })));
    let change = json!({ "project": made["project"], "version": made["version"], "set": { "shell.height": 30 } });
    let p = of(&h.tool("cad_propose", change));
    let (go, wait) = channel::<()>();
    bench.disk.at_the_rename(move |beside, path| {
        std::fs::rename(beside, path)?;
        let _ = wait.recv_timeout(SOON);
        Ok(())
    });
    let word = json!({ "project": made["project"], "version": made["version"], "proposal": p["proposal"] });
    let id = h.send(
        "tools/call",
        json!({ "name": "cad_apply", "arguments": word }),
    );
    between.until(&Seen::Over(WORD.into()));
    go.send(()).expect("it waits");
    let said = h.hear(SOON).expect("an answer");
    assert_eq!(said["id"], json!(id));
    assert!(
        said["result"]["isError"] != true,
        "it was written, and it says: {said}"
    );
    let now = of(&h.tool("cad_open", json!({ "project": made["project"] })));
    assert_eq!(now["version"], 2);
    assert_eq!(of(&said["result"])["version"], 2);
    assert!(h.end().0);
}

/// A client that ends with a call under way does not take it back. Whatever came of it is whole, and
/// the same call made again comes to the one draft there is to be.
#[test]
fn a_client_that_goes_leaves_one_whole_draft_or_none() {
    let dir = Dir::new();
    let (bench, between) = Bench::open(&dir);
    let (mut h, _) = Hand::start(&dir, &[]);
    h.send("tools/call", wanted("Một mình"));
    between.until(&Seen::Came(CALL.into()));
    h.kill();
    between.until(&Seen::Over(CALL.into()));
    let (mut h, _) = Hand::start(&dir, &[]);
    let made = h.ask("tools/call", wanted("Một mình"));
    assert!(made["result"]["isError"] != true, "{made}");
    assert!(h.end().0);
    assert_eq!(bench.drafts(), ["Một mình"]);
    assert_eq!(unfinished(&dir.data()), Vec::<String>::new());
}
