//! Proposals that outlive the program they were made in, for each kind of project: what is read
//! back is what was put down, it is applied by nobody but the caller, and once.

mod common;

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::{Dir, FullDisk, Got, Running};
use plate_studio::http::ask;
use plate_studio::kernel::Springrep;
use plate_studio::model::sha256_hex;
use serde_json::{Value, json};

/// A kind of project, and two changes that a program may make to a new one.
struct Kind {
    at: &'static str,
    file: &'static str,
    /// What the changes need the user's word for.
    unlock: &'static [&'static str],
    one: (&'static str, f64),
    two: (&'static str, f64),
}

const KINDS: [Kind; 3] = [
    Kind {
        at: "projects",
        file: "plates.json",
        unlock: &["plate_size"],
        one: ("plate.width", 180.0),
        two: ("plate.width", 190.0),
    },
    Kind {
        at: "docks",
        file: "docks.json",
        unlock: &[],
        one: ("shell.height", 30.0),
        two: ("shell.height", 31.0),
    },
    Kind {
        at: "digits",
        file: "digits.json",
        unlock: &[],
        one: ("bar.gap", 4.0),
        two: ("bar.gap", 5.0),
    },
];

/// One project of a kind on a running workbench.
struct On<'a> {
    s: &'a Running,
    k: &'a Kind,
    id: String,
}

impl<'a> On<'a> {
    fn new(s: &'a Running, k: &'a Kind) -> On<'a> {
        let made = s.program("mcp:thử", "1", "POST", k.at, &json!({ "name": "Một" }));
        assert_eq!(made.status, 201, "{}", said(&made));
        let id = made.json()["id"].as_str().expect("an id").to_string();
        On { s, k, id }
    }

    fn post(&self, what: &str, body: Value) -> Got {
        let path = format!("{}/{}/{what}", self.k.at, self.id);
        self.s.program("mcp:thử", "1", "POST", &path, &body)
    }

    fn propose(&self, version: u64, (figure, to): (&str, f64)) -> Value {
        let got = self.post(
            "propose",
            json!({ "version": version, "set": { figure: to }, "unlock": self.k.unlock }),
        );
        assert_eq!(got.status, 200, "{}", said(&got));
        got.json()["proposal"].clone()
    }

    fn apply(&self, p: &Value) -> Got {
        self.post(
            "apply",
            json!({ "proposal": p["id"], "version": p["baseVersion"] }),
        )
    }

    /// What it says when it looks at `p`.
    fn look(&self, p: &Value) -> Got {
        self.post("evaluate", json!({ "proposal": p["id"] }))
    }

    /// The project's own file.
    fn file(&self, dir: &Dir) -> PathBuf {
        dir.0.join(self.k.at).join(format!("{}.json", self.id))
    }
}

fn said(got: &Got) -> String {
    String::from_utf8_lossy(&got.body).into_owned()
}

fn kept(dir: &Dir, k: &Kind) -> PathBuf {
    dir.0.join("proposals").join(k.file)
}

fn read(path: &std::path::Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The names in the folder of the proposals.
fn names(dir: &Dir) -> Vec<String> {
    let all = std::fs::read_dir(dir.0.join("proposals")).expect("the folder");
    let mut all: Vec<String> = all
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .into_string()
                .expect("text")
        })
        .collect();
    all.sort();
    all
}

#[test]
fn a_proposal_is_there_after_a_restart_and_is_applied_once_when_it_is_asked_for() {
    for k in &KINDS {
        let dir = Dir::new();
        let s = Running::plain(&dir);
        let a = On::new(&s, k);
        let (p, q) = (a.propose(1, k.one), a.propose(1, k.two));
        let was = read(&a.file(&dir));
        let id = a.id.clone();
        drop(s);

        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        assert_eq!(
            read(&a.file(&dir)),
            was,
            "{}: it was applied by itself",
            k.at
        );
        let seen = a.look(&p);
        assert_eq!(seen.status, 200, "{}: {}", k.at, said(&seen));
        assert_eq!(seen.json()["evaluation"]["contentHash"], p["contentHash"]);
        assert_eq!(seen.json()["madeFromVersion"], Value::Null);
        // Asked for again it is the same one.
        assert_eq!(a.propose(1, k.one)["id"], p["id"]);
        let done = a.apply(&p);
        assert_eq!(done.status, 200, "{}: {}", k.at, said(&done));
        let done = done.json();
        assert_eq!(done["evaluation"]["contentHash"], p["contentHash"]);
        assert_eq!(
            (&done["version"], &done["applied"]["already"]),
            (&json!(2), &json!(false))
        );
        let now = read(&a.file(&dir));
        let twice = a.apply(&p).json();
        assert_eq!(
            (&twice["version"], &twice["applied"]["already"]),
            (&json!(2), &json!(true))
        );

        // The other was made from what the project no longer is.
        let late = a.apply(&q);
        assert_eq!((late.status, late.code().as_str()), (409, "conflict"));
        assert_eq!(late.json()["error"]["last"]["key"], p["id"]);
        let id = a.id.clone();
        drop(s);
        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        assert_eq!(a.apply(&q).code(), "conflict", "{}", k.at);
        assert_eq!(a.look(&q).json()["madeFromVersion"], 1);
        assert_eq!(a.apply(&p).json()["applied"]["already"], true);
        assert_eq!(read(&a.file(&dir)), now, "{}", k.at);
    }
}

/// The program itself, killed where it stands: it gets no chance to tidy up. On Unix this is
/// SIGKILL. A check that fails kills it too.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_program_killed_as_soon_as_it_has_answered_has_the_proposal_when_it_starts_again() {
    let dir = Dir::new();
    let start = || {
        let _alone = common::alone();
        let child = Command::new(env!("CARGO_BIN_EXE_plate-studio"))
            .args(["--no-open", "--port", "0", "--data-dir"])
            .arg(&dir.0)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("it starts");
        let mut program = Program(child);
        let mut said = String::new();
        // It stays open: the program has more to say.
        let out = program.0.stdout.as_mut().expect("piped");
        BufReader::new(out).read_line(&mut said).expect("text");
        let port = said.trim().trim_end_matches('/').rsplit(':').next();
        let port: u16 = port.and_then(|p| p.parse().ok()).expect("a port");
        (program, port)
    };
    let say = |port: u16, path: &str, body: Value| {
        let key = std::fs::read_to_string(dir.0.join("app.key")).expect("the key");
        let head = [
            ("Authorization", format!("Bearer {key}")),
            ("X-Client", "mcp:x".into()),
        ];
        let head: Vec<(&str, &str)> = head.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let path = format!("/api/client/{path}");
        let got = ask(
            port,
            "POST",
            &path,
            &head,
            Some(body.to_string().as_bytes()),
            Duration::from_secs(60),
        )
        .expect("an answer");
        let v: Value = serde_json::from_slice(&got.body).expect("JSON");
        (got.status, v)
    };
    let (program, port) = start();
    let made: Vec<(String, Value)> = KINDS
        .iter()
        .map(|k| {
            let (status, f) = say(port, k.at, json!({ "name": "Một" }));
            assert_eq!(status, 201, "{f}");
            let path = format!("{}/{}", k.at, f["id"].as_str().expect("an id"));
            let set = json!({ "version": 1, "set": { k.one.0: k.one.1 }, "unlock": k.unlock });
            let (status, p) = say(port, &format!("{path}/propose"), set);
            assert_eq!(status, 200, "{p}");
            (path, p["proposal"].clone())
        })
        .collect();
    drop(program);

    let (_program, port) = start();
    for (path, p) in &made {
        let body = json!({ "proposal": p["id"], "version": 1 });
        for already in [false, true] {
            let (status, v) = say(port, &format!("{path}/apply"), body.clone());
            assert_eq!(status, 200, "{path}: {v}");
            assert_eq!(v["applied"]["already"], already, "{path}");
            assert_eq!(v["version"], 2, "{path}");
            assert_eq!(v["evaluation"]["contentHash"], p["contentHash"], "{path}");
        }
    }
}

/// A copy of the project put back while nothing runs can have the version a proposal was made from
/// and other figures. Its number alone does not tell.
#[test]
fn a_proposal_is_not_applied_to_other_figures_under_the_same_version() {
    for k in &KINDS {
        let dir = Dir::new();
        let s = Running::plain(&dir);
        let a = On::new(&s, k);
        let id = a.id.clone();
        let file = a.file(&dir);
        let first = read(&file);
        let p = a.propose(1, k.one);
        assert_eq!(a.apply(&p).status, 200);
        let one = read(&file);
        drop(s);

        // The same version again, reached another way.
        std::fs::write(&file, &first).expect("written");
        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        let q = a.propose(1, k.two);
        assert_eq!(a.apply(&q).json()["version"], 2);
        let two = read(&file);
        let (figure, to) = k.two;
        let r = a.propose(2, (figure, to + 1.0));
        let id = a.id.clone();
        drop(s);

        std::fs::write(&file, &one).expect("written");
        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        assert_eq!(a.look(&r).json()["madeFromVersion"], 2, "{}", k.at);
        let got = a.apply(&r);
        assert_eq!((got.status, got.code().as_str()), (409, "conflict"));
        assert_eq!(got.json()["error"]["last"]["key"], p["id"]);
        assert_eq!(read(&file), one, "{}: it was changed", k.at);
        let id = a.id.clone();
        drop(s);

        // With its own figures back it goes on.
        std::fs::write(&file, &two).expect("written");
        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        let done = a.apply(&r).json();
        assert_eq!(done["evaluation"]["contentHash"], r["contentHash"]);
        assert_eq!(done["version"], 3);
    }
}

/// A way to alter an entry, and what to call it.
type Way<'a> = (&'a str, Box<dyn Fn(&mut Value) + 'a>);

/// The code an entry of the file carries of the proposal beside it.
fn check(entry: &Value) -> String {
    sha256_hex(entry["proposal"].to_string().as_bytes())
}

#[test]
fn an_entry_that_was_altered_is_dropped_and_the_others_stay() {
    for k in &KINDS {
        let dir = Dir::new();
        let s = Running::plain(&dir);
        let a = On::new(&s, k);
        let (p, q) = (a.propose(1, k.one), a.propose(1, k.two));
        let id = a.id.clone();
        drop(s);
        let good: Value = serde_json::from_slice(&read(&kept(&dir, k))).expect("JSON");
        let entries = good["proposals"].as_array().expect("a list");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["proposal"]["id"], p["id"]);
        assert_eq!(entries[0]["check"], check(&entries[0]).as_str());

        let (group, name) = k.one.0.split_once('.').expect("a path");
        let other = "q-0123456789abcdef";
        let mut ways: Vec<Way> = vec![
            (
                "a figure",
                Box::new(|e| e["proposal"]["spec"][group][name] = json!(k.two.1)),
            ),
            (
                "a figure and the code of the entry",
                Box::new(|e| {
                    e["proposal"]["spec"][group][name] = json!(k.two.1);
                    e["check"] = json!(check(e));
                }),
            ),
            (
                "the version",
                Box::new(|e| e["proposal"]["baseVersion"] = json!(2)),
            ),
            (
                "the draft",
                Box::new(|e| e["proposal"]["base"] = json!("0".repeat(64))),
            ),
            (
                "the word",
                Box::new(|e| e["proposal"]["opened"] = json!(["rules"])),
            ),
            (
                "an id",
                Box::new(|e| {
                    e["proposal"]["id"] = json!(other);
                    e["check"] = json!(check(e));
                }),
            ),
            (
                "a field",
                Box::new(|e| e["proposal"]["approved"] = json!(true)),
            ),
            ("the entry", Box::new(|e| *e = json!(7))),
        ];
        if k.at != "digits" {
            ways.push((
                "the figures before",
                Box::new(|e| e["proposal"]["baseSpec"][group][name] = json!(k.two.1)),
            ));
        }
        // Were one of them believed, the proposal would be there.
        let altered = ways.iter().map(|(_, alter)| {
            let mut e = entries[0].clone();
            alter(&mut e);
            e
        });
        let mut v = good.clone();
        v["proposals"] = altered.chain([entries[1].clone()]).collect();
        std::fs::write(kept(&dir, k), v.to_string()).expect("written");
        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        let got = a.apply(&p);
        let all: Vec<&str> = ways.iter().map(|w| w.0).collect();
        assert_eq!(
            (got.status, got.code().as_str()),
            (404, "proposalGone"),
            "{}: one of {all:?}",
            k.at
        );
        assert_eq!(a.look(&json!({ "id": other })).status, 404, "{}", k.at);
        assert_eq!(a.look(&q).status, 200, "{}", k.at);
    }
}

#[test]
fn a_file_that_cannot_be_read_stops_nothing_and_is_not_lost() {
    let k = &KINDS[0];
    let bad: [&[u8]; 3] = [
        b"{\"format\": \"plate-stu",
        b"\xff\xfe\x00",
        b"{\"format\":\"plate-studio-proposals\",\"schemaVersion\":2,\"kept\":{}}",
    ];
    for text in bad {
        let dir = Dir::new();
        std::fs::create_dir(dir.0.join("proposals")).expect("a folder");
        std::fs::write(kept(&dir, k), text).expect("written");
        let s = Running::plain(&dir);
        let a = On::new(&s, k);
        assert_eq!(read(&kept(&dir, k)), text, "opening it wrote over it");
        let p = a.propose(1, k.one);
        let id = a.id.clone();
        drop(s);
        let all = names(&dir);
        assert_eq!(all.len(), 2, "{all:?}");
        let aside = all.iter().find(|n| *n != k.file).expect("another");
        assert_eq!(read(&dir.0.join("proposals").join(aside)), text);
        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        assert_eq!(a.apply(&p).json()["applied"]["already"], false);
    }
    // Something in the way of the folder itself: proposals live as long as the program.
    let dir = Dir::new();
    std::fs::write(dir.0.join("proposals"), "x").expect("written");
    let s = Running::plain(&dir);
    let a = On::new(&s, k);
    let p = a.propose(1, k.one);
    assert!(p["warnings"].to_string().contains("bộ nhớ"), "{p}");
    assert_eq!(a.apply(&p).status, 200);
}

#[test]
fn a_full_disk_keeps_no_proposal_and_stops_none() {
    for k in &KINDS {
        let dir = Dir::new();
        let full = Arc::new(AtomicBool::new(false));
        let disk = Box::new(FullDisk(Arc::clone(&full)));
        let s = Running::start(&dir, Arc::new(Springrep), disk);
        let a = On::new(&s, k);
        let says = |p: &Value| p["warnings"].to_string().contains("Ổ đĩa đã đầy");
        let p = a.propose(1, k.one);
        assert!(!says(&p), "{p}");
        let had = read(&kept(&dir, k));

        full.store(true, Ordering::SeqCst);
        let q = a.propose(1, k.two);
        assert!(says(&q), "{q}");
        assert_eq!(a.look(&q).status, 200, "{}", k.at);
        assert_eq!(read(&kept(&dir, k)), had);
        assert_eq!(names(&dir), [k.file], "it left something behind");
        let id = a.id.clone();
        drop(s);
        let s = Running::plain(&dir);
        let a = On { s: &s, k, id };
        assert_eq!(a.apply(&q).code(), "proposalGone");
        assert_eq!(a.look(&p).status, 200);

        // With room again both are put down.
        let q = a.propose(1, k.two);
        assert!(!says(&q), "{q}");
        assert_eq!(a.apply(&q).status, 200);
    }
}

#[test]
fn no_more_are_kept_than_are_held_at_once_and_the_oldest_go_first() {
    let k = &KINDS[0];
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let a = On::new(&s, k);
    let all: Vec<Value> = (0..203)
        .map(|n| a.propose(1, ("plate.width", 180.0 + f64::from(n) / 10.0)))
        .collect();
    // Put forward again it is the newest, and there once.
    assert_eq!(a.propose(1, ("plate.width", 180.3))["id"], all[3]["id"]);
    let id = a.id.clone();
    drop(s);
    let text: Value = serde_json::from_slice(&read(&kept(&dir, k))).expect("JSON");
    assert_eq!(text["proposals"].as_array().expect("a list").len(), 200);
    let s = Running::plain(&dir);
    let a = On { s: &s, k, id };
    let there = |n: usize| a.look(&all[n]).status == 200;
    assert_eq!(
        [0, 1, 2, 3, 4, 202].map(there),
        [false, false, false, true, true, true]
    );
}
