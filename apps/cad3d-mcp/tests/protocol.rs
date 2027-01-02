//! The protocol itself, spoken by a client written here: opening, listing, calling, canceling,
//! running out of time, closing and starting again.

mod common;

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use common::{Dir, Hand};
use plate_studio::approval::Trail;
use plate_studio::feed::Feed;
use plate_studio::http::Door;
use plate_studio::kernel::{Kernel, Springrep};
use plate_studio::key::Key;
use plate_studio::model::PlateSpec;
use plate_studio::place::url;
use plate_studio::project::Project;
use plate_studio::server::{App, serve};
use plate_studio::store::{Act, RealDisk, Store};
use serde_json::{Value, json};
use springrep::{ctx::Ctx, topo::Brep};

const SOON: Duration = Duration::from_secs(60);

fn told(result: &Value) -> Value {
    let text = result["content"][0]["text"].as_str().expect("text");
    serde_json::from_str(text).expect("JSON")
}

#[test]
fn it_opens_lists_answers_closes_and_starts_again_on_the_same_work() {
    let dir = Dir::new();
    let (mut h, about) = Hand::start(&dir, &[]);
    assert_eq!(about["protocolVersion"], "2025-06-18");
    assert_eq!(about["serverInfo"]["name"], "cad3d-mcp");
    assert!(about["capabilities"]["tools"].is_object());
    let list = h.ask("tools/list", json!({}))["result"]["tools"].clone();
    let list = list.as_array().expect("tools");
    assert_eq!(list.len(), 25);
    for t in list {
        assert!(t["inputSchema"]["type"] == "object" && t["description"].is_string());
    }
    let made = h.tool("cad_create_plate", json!({ "name": "Còn lại" }));
    assert_eq!(made["structuredContent"], told(&made));
    let id = made["structuredContent"]["project"].clone();
    // What is no request at all is answered as such, and the next one is heard.
    let bad = h.ask("tools/nothing", json!({}));
    assert!(bad["error"]["code"].is_i64(), "{bad}");
    let bad = h.tool("cad_open", json!({ "project": "không có" }));
    assert_eq!(
        (&bad["isError"], &told(&bad)["error"]["code"]),
        (&json!(true), &json!("notFound"))
    );

    // When its client goes, so does it, and it leaves the folder free.
    let key = Key::left(&dir.data()).expect("a key");
    let (well, err) = h.end();
    assert!(well, "{err}");
    assert!(!err.contains(&key), "the key is in the log");
    let (mut h, _) = Hand::start(&dir, &[]);
    let open = h.tool("cad_open", json!({ "project": id }));
    assert_eq!(open["structuredContent"]["name"], "Còn lại");
    assert_ne!(
        Key::left(&dir.data()),
        Some(key),
        "the key of the last run still lets in"
    );
    assert!(h.end().0);
}

#[test]
fn options_that_make_no_sense_end_it_with_words_on_standard_error() {
    for options in [
        &["--data-dir"][..],
        &["--port", "x"],
        &["--time-limit", "0"],
        &["--time-limit", "99999"],
        &["--write", "/"],
    ] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_cad3d-mcp"))
            .args(options)
            .stdin(std::process::Stdio::null())
            .output()
            .expect("it runs");
        assert!(
            !out.status.success() && out.stdout.is_empty(),
            "{options:?}"
        );
        assert!(!out.stderr.is_empty(), "{options:?}");
    }
}

/// A kernel that says when it starts a solid, and works until it is told to go on or to stop.
struct Slow {
    started: Mutex<Sender<()>>,
    stopped: Mutex<Sender<()>>,
    go: Mutex<Receiver<()>>,
}

impl Kernel for Slow {
    fn solid(&self, ctx: &Ctx, spec: &PlateSpec) -> springrep::Result<Brep> {
        let _ = self.started.lock().expect("whole").send(());
        let go = self.go.lock().expect("whole");
        while go.recv_timeout(Duration::from_millis(5)).is_err() {
            if ctx.is_canceled() {
                let _ = self.stopped.lock().expect("whole").send(());
                break;
            }
        }
        Springrep.solid(ctx, spec)
    }
    fn step(&self, ctx: &Ctx, solid: &Brep, name: &str) -> springrep::Result<String> {
        Springrep.step(ctx, solid, name)
    }
}

/// A workbench whose kernel is slow, open on the folder as another program would have it.
struct SlowBench {
    door: Arc<Door>,
    feed: Arc<Feed>,
    thread: Option<JoinHandle<()>>,
    started: Receiver<()>,
    stopped: Receiver<()>,
    go: Sender<()>,
    /// Let go of once the door is shut, and not before.
    _app: Arc<App>,
}

impl SlowBench {
    fn open(dir: &Dir) -> SlowBench {
        let (tell, started) = channel();
        let (end, stopped) = channel();
        let (go, wait) = channel();
        let kernel = Slow {
            started: Mutex::new(tell),
            stopped: Mutex::new(end),
            go: Mutex::new(wait),
        };
        let store = Store::open(&dir.data(), Box::new(RealDisk)).expect("it opens");
        let feed = Arc::clone(&store.feed);
        let sample = Project::sample();
        let trail = Trail::made_up(&sample);
        let act = Act::new("a test", "the sample");
        store.create(sample, trail, &act).expect("it is stored");
        let key = Key::new().expect("a key");
        key.leave(&dir.data()).expect("written");
        let app = Arc::new(App::new(store, Arc::new(kernel), None, key));
        let door = Arc::new(Door::open(0).expect("a free port"));
        std::fs::write(dir.data().join("app.port"), url(door.port())).expect("written");
        let (own, weak) = (Arc::clone(&door), Arc::downgrade(&app));
        SlowBench {
            door,
            feed,
            thread: Some(std::thread::spawn(move || serve(&weak, &own))),
            _app: app,
            started,
            stopped,
            go,
        }
    }
}

impl Drop for SlowBench {
    fn drop(&mut self) {
        self.feed.shut();
        self.door.shut();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[test]
fn a_call_that_takes_too_long_is_ended_and_so_is_its_work() {
    let dir = Dir::new();
    let bench = SlowBench::open(&dir);
    let (mut h, _) = Hand::start(&dir, &["--time-limit", "3"]);
    let list = h.tool("cad_list_projects", json!({}));
    let id = list["structuredContent"]["projects"][0]["project"].clone();
    let look = json!({ "project": id });
    let late = h.tool("cad_preview", look.clone());
    assert_eq!(told(&late)["error"]["code"], "timeout");
    assert_eq!(
        late["content"].as_array().map(Vec::len),
        Some(1),
        "a picture"
    );
    bench.started.recv_timeout(SOON).expect("it began");
    bench
        .stopped
        .recv_timeout(SOON)
        .expect("the kernel was stopped");
    // The kernel is free again for the next.
    bench.go.send(()).expect("it waits");
    let good = h.tool("cad_preview", look);
    assert_eq!(good["content"].as_array().map(Vec::len), Some(3), "{good}");
    assert!(h.end().0);
}

#[test]
fn a_call_its_client_takes_back_is_ended_and_so_is_its_work() {
    let dir = Dir::new();
    let bench = SlowBench::open(&dir);
    let (mut h, _) = Hand::start(&dir, &[]);
    let list = h.tool("cad_list_projects", json!({}));
    let id = list["structuredContent"]["projects"][0]["project"].clone();
    let args = json!({ "project": id, "measure": true });
    let call = h.send(
        "tools/call",
        json!({ "name": "cad_evaluate", "arguments": args }),
    );
    bench.started.recv_timeout(SOON).expect("it began");
    h.say(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": call, "reason": "no longer wanted" } }));
    bench
        .stopped
        .recv_timeout(SOON)
        .expect("the kernel was stopped");
    // It goes on answering, and the call that was taken back is not answered with a result.
    let open = h.send(
        "tools/call",
        json!({ "name": "cad_open", "arguments": { "project": id } }),
    );
    loop {
        let m = h.hear(SOON).expect("an answer");
        if m["id"] == json!(open) {
            assert_eq!(m["result"]["structuredContent"]["version"], 1);
            break;
        }
        assert!(m["id"] == json!(call) && m.get("result").is_none(), "{m}");
    }
    assert!(h.end().0);
}

/// Taken back at any moment on its way, from before the solids are made to when the file is already
/// there and being looked at, an export that is not answered leaves no file behind.
#[test]
fn an_export_its_client_takes_back_leaves_no_file() {
    let dir = Dir::new();
    let folder = dir.0.join("out");
    let options = ["--exports-dir", folder.to_str().expect("a path")];
    let (mut h, _) = Hand::start(&dir, &options);
    let made =
        h.tool("cad_create_lightdock", json!({ "name": "Rút lại" }))["structuredContent"].clone();
    let freeze = json!({ "project": made["project"], "version": made["version"], "name": "R", "contentHash": made["contentHash"] });
    let r = h.tool("cad_save_revision", freeze)["structuredContent"].clone();
    let args = json!({ "project": r["project"], "revision": r["revision"], "contentHash": r["contentHash"] });
    let files = || std::fs::read_dir(&folder).map_or(0, |d| d.count());
    let whole = Instant::now();
    let done = h.tool("cad_export_verified", args.clone())["structuredContent"].clone();
    let whole = whole.elapsed();
    let file = done["artifact"]["file"].as_str().expect("a file");
    assert_eq!(files(), 1);
    std::fs::remove_file(file).expect("removed");

    let mut taken_back = 0;
    for k in 0..10 {
        let call = h.send(
            "tools/call",
            json!({ "name": "cad_export_verified", "arguments": args }),
        );
        let sent = Instant::now();
        // Some at a set time, and some as soon as the file is seen, which is then looked at.
        while (k < 5 && sent.elapsed() < whole * k / 8) || (k >= 5 && files() == 0) {
            assert!(sent.elapsed() < SOON, "no file came");
            std::thread::sleep(Duration::from_millis(1));
        }
        h.say(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": call } }));
        let next = h.send(
            "tools/call",
            json!({ "name": "cad_list_projects", "arguments": {} }),
        );
        let mut answered = false;
        loop {
            let m = h.hear(SOON).expect("an answer");
            if m["id"] == json!(call) {
                answered = m["result"]["structuredContent"]["verified"] == true;
            } else if m["id"] == json!(next) {
                break;
            }
        }
        if answered {
            // Whole before it was taken back: the file it was answered for is there.
            std::fs::remove_file(file).expect("it is there");
            continue;
        }
        taken_back += 1;
        let gone = Instant::now();
        while files() > 0 {
            assert!(gone.elapsed() < SOON, "round {k} left its file");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(taken_back > 3, "{taken_back} of 10 were taken back in time");
    // Ended, it has nothing under way.
    assert!(h.end().0);
    assert_eq!(files(), 0);
}
