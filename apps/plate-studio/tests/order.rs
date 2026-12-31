//! Which comes first, the word that takes a call back or the writing of it: each test here has the one
//! it names come first, and holds the other back until it has happened. The moments are told by the
//! clock of this process, one that never goes back, and only to show the order. No number of
//! milliseconds decides anything.
//!
//! It asks only for what the build before the fix has as well, so that this same file can be laid into
//! that one's `tests`: there the first two tests fail and the others pass.

mod common;

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::meddler::Meddler;
use common::{Dir, Running};
use plate_studio::http::ask;
use plate_studio::kernel::Springrep;
use serde_json::{Value, json};

const TARGET: &str =
    include_str!("../../parametric/tests/fixtures/round10/two-strokes.target.json");
const ME: &str = "mcp:thử";
const SOON: Duration = Duration::from_secs(60);
/// How often each order is had. It is forced, so once would do; the more, the more spread is seen.
const ROUNDS: u32 = 10;

fn wanted(name: &str) -> Value {
    json!({ "target": serde_json::from_str::<Value>(TARGET).expect("JSON"), "name": name })
}

/// When what happened, by one clock.
#[derive(Clone)]
struct Times(Arc<Mutex<Vec<(&'static str, Instant)>>>);

impl Times {
    fn new() -> Times {
        Times(Arc::default())
    }

    fn mark(&self, what: &'static str) {
        self.0.lock().expect("whole").push((what, Instant::now()));
    }

    /// Fails unless `names` happened in this order, and prints when, in microseconds from the first.
    /// That the workbench had the word lies between its being sent and its being answered; that the
    /// call was settled lies between the file's being whole and its being in place.
    fn in_order(&self, test: &str, round: u32, names: &[&str]) {
        let all = self.0.lock().expect("whole");
        let at = |n: &str| all.iter().find(|(w, _)| *w == n).map(|(_, t)| *t);
        let got: Vec<Instant> = names
            .iter()
            .map(|n| at(n).unwrap_or_else(|| panic!("{n} never happened")))
            .collect();
        assert!(got.is_sorted(), "{names:?}: another order");
        let us = |t: &Instant| (*t - got[0]).as_micros();
        let told: Vec<_> = names.iter().zip(&got).map(|(n, t)| (n, us(t))).collect();
        println!(
            "ORDER {}",
            json!({ "test": test, "round": round, "us": told })
        );
    }
}

/// Says that the call `job` is to be taken back: what the workbench answers.
fn word(port: u16, key: &str, job: &str, times: &Times) -> Value {
    let key = format!("Bearer {key}");
    let headers = [
        ("Authorization", key.as_str()),
        ("X-Client", ME),
        ("X-Job", "the word"),
    ];
    let body = json!({ "job": job }).to_string();
    times.mark("word sent");
    let said = ask(
        port,
        "POST",
        "/api/client/cancel",
        &headers,
        Some(body.as_bytes()),
        SOON,
    );
    times.mark("word answered");
    serde_json::from_slice(&said.expect("it answers").body).expect("JSON")
}

fn listed(s: &Running) -> Vec<Value> {
    let all = s.get("/api/models").json();
    all["models"].as_array().expect("a list").clone()
}

/// The drafts that lie in the store under names of their own, and every file still on its way down.
fn lying(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let there = std::fs::read_dir(dir.join("models"));
    let all = there.into_iter().flatten().map(|e| e.expect("one").path());
    let (own, half) = all.partition(|p: &PathBuf| p.extension().is_some_and(|x| x == "json"));
    (own, half)
}

/// The new file lies whole beside its place, and the word comes there and then: it is first. Nothing is
/// left of the call, neither a draft nor a half of one, and the next call is as good as ever.
#[test]
fn the_word_comes_first_and_no_draft_is_made() {
    let dir = Dir::new();
    let disk = Meddler::default();
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
    for n in 0..ROUNDS {
        let times = Times::new();
        let (tell, heard) = channel();
        let (port, key, t) = (s.port, s.key.clone(), times.clone());
        disk.next(move |_| {
            t.mark("file whole");
            tell.send(word(port, &key, "7", &t)).expect("heard");
        });
        times.mark("call sent");
        let body = wanted(&format!("Hủy trước {n}"));
        let got = s.program(ME, "7", "POST", "models/synthesize", &body);
        times.mark("call answered");
        let told = heard.try_recv().expect("it was said");
        let left = (listed(&s).len(), lying(&dir.0));
        assert_eq!(
            (&told["canceled"], &left),
            (&json!(true), &(0, (vec![], vec![]))),
            "round {n}: {told}, and the call had {}",
            got.status
        );
        assert_eq!((got.status, got.code().as_str()), (409, "superseded"));
        let order = [
            "call sent",
            "file whole",
            "word sent",
            "word answered",
            "call answered",
        ];
        times.in_order("a new draft, the word first", n, &order);
    }
    let again = s.program(ME, "7", "POST", "models/synthesize", &wanted("Sau đó"));
    assert_eq!(again.status, 201);
    assert_eq!(listed(&s).len(), 1);
}

/// The same for a change to a draft that is there: it stays as it was, to the byte.
#[test]
fn the_word_comes_first_and_a_draft_stays_as_it_was() {
    let dir = Dir::new();
    let disk = Meddler::default();
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
    let made = s
        .program(ME, "1", "POST", "models/synthesize", &wanted("Giữ nguyên"))
        .json();
    let id = made["id"].as_str().expect("an id").to_string();
    let edit = json!({ "version": made["version"], "note": "đổi ghi chú" });
    let put = s.program(ME, "2", "POST", &format!("models/{id}/propose"), &edit);
    let p = put.json()["proposal"].clone();
    let yes = json!({ "proposal": p["id"], "version": p["baseVersion"] });
    let place = dir.0.join("models").join(format!("{id}.json"));
    let before = std::fs::read(&place).expect("it is there");
    for n in 0..ROUNDS {
        let times = Times::new();
        let (tell, heard) = channel();
        let (port, key, t) = (s.port, s.key.clone(), times.clone());
        disk.next(move |_| {
            t.mark("file whole");
            tell.send(word(port, &key, "3", &t)).expect("heard");
        });
        times.mark("call sent");
        let got = s.program(ME, "3", "POST", &format!("models/{id}/apply"), &yes);
        times.mark("call answered");
        let told = heard.try_recv().expect("it was said");
        let now = std::fs::read(&place).expect("it is there");
        assert_eq!(
            (&told["canceled"], now == before, lying(&dir.0).1.len()),
            (&json!(true), true, 0),
            "round {n}: {told}, and the call had {}",
            got.status
        );
        let order = [
            "call sent",
            "file whole",
            "word sent",
            "word answered",
            "call answered",
        ];
        times.in_order("a change, the word first", n, &order);
    }
}

/// The word goes out once the draft has its name: too late. There is one draft and it is whole, and the
/// caller has its answer.
#[test]
fn the_writing_comes_first_and_there_is_one_draft() {
    let dir = Dir::new();
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(Meddler::default()));
    for n in 0..ROUNDS {
        let times = Times::new();
        let had = lying(&dir.0).0.len();
        let name = format!("Ghi trước {n}");
        let (got, told) = std::thread::scope(|t| {
            let call = t.spawn(|| {
                times.mark("call sent");
                let got = s.program(ME, "7", "POST", "models/synthesize", &wanted(&name));
                times.mark("call answered");
                got
            });
            let until = Instant::now() + SOON;
            while lying(&dir.0).0.len() == had {
                assert!(Instant::now() < until, "no file has come");
                std::thread::yield_now();
            }
            times.mark("file in place");
            let told = word(s.port, &s.key, "7", &times);
            (call.join().expect("an answer"), told)
        });
        // The call may be over by the time the word is there: then nothing is known of it any more.
        assert_eq!(told["canceled"], false, "{told}");
        assert_eq!(got.status, 201);
        let made = got.json();
        let all = listed(&s);
        let mine: Vec<_> = all.iter().filter(|m| m["name"] == *name).collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0]["id"], made["id"]);
        let open = format!("/api/models/{}", made["id"].as_str().expect("an id"));
        assert_eq!(s.get(&open).json()["contentHash"], made["contentHash"]);
        assert!(lying(&dir.0).1.is_empty(), "a half is left");
        let order = ["call sent", "file in place", "word sent", "word answered"];
        times.in_order("a new draft, the writing first", n, &order);
    }
}

/// The word goes out in the rename itself, right after the new file has taken the old one's place and
/// before anybody is answered. The change stays and is told.
#[test]
fn the_writing_comes_first_and_the_change_stays() {
    let dir = Dir::new();
    let disk = Meddler::default();
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
    let made = s
        .program(ME, "1", "POST", "models/synthesize", &wanted("Đổi"))
        .json();
    let id = made["id"].as_str().expect("an id").to_string();
    let mut version = made["version"].clone();
    for n in 0..ROUNDS {
        let note = format!("lần {n}");
        let edit = json!({ "version": version, "note": note });
        let put = s.program(ME, "2", "POST", &format!("models/{id}/propose"), &edit);
        let p = put.json()["proposal"].clone();
        let yes = json!({ "proposal": p["id"], "version": p["baseVersion"] });
        let times = Times::new();
        let (tell, heard) = channel();
        let (port, key, t) = (s.port, s.key.clone(), times.clone());
        disk.at_the_rename(move |beside, path| {
            t.mark("settled, before the rename");
            std::fs::rename(beside, path)?;
            t.mark("file in place");
            tell.send(word(port, &key, "3", &t)).expect("heard");
            Ok(())
        });
        times.mark("call sent");
        let got = s.program(ME, "3", "POST", &format!("models/{id}/apply"), &yes);
        times.mark("call answered");
        let told = heard.try_recv().expect("it was said");
        assert_eq!(told["canceled"], false, "{told}");
        assert_eq!(got.status, 200);
        let now = s.get(&format!("/api/models/{id}")).json();
        assert_eq!(now["draft"]["note"], *note);
        assert_eq!(now["version"], got.json()["version"]);
        version = now["version"].clone();
        let (own, half) = lying(&dir.0);
        assert_eq!((own.len(), half.len()), (1, 0));
        let order = [
            "call sent",
            "settled, before the rename",
            "file in place",
            "word sent",
            "word answered",
            "call answered",
        ];
        times.in_order("a change, the writing first", n, &order);
    }
}
