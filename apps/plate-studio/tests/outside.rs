//! Another program puts a file of its own in the place of a project at the worst moment: after the
//! workbench has read the project and before it puts the next version there. It pays no heed to the
//! lock, so it cannot be kept out. What it wrote is not to be lost without a word.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::meddler::{Meddler, put_in_place};
use common::person::Person;
use common::{Dir, Got, Running};
use plate_studio::approval::Trail;
use plate_studio::digits::DigitFile;
use plate_studio::docks::DockFile;
use plate_studio::kernel::Springrep;
use plate_studio::models::ModelFile;
use plate_studio::project::Project;
use plate_studio::store::{Act, Outside, Store, StoreError, walk};
use serde_json::{Value, json};

/// A kind of project, what a new one is asked for with, a change a program may make to it, and where
/// its file has its name.
struct Kind {
    at: &'static str,
    new: fn(&str) -> Value,
    set: (&'static str, f64),
    unlock: &'static [&'static str],
    name: &'static str,
}

fn named(name: &str) -> Value {
    json!({ "name": name })
}

/// The least there is of declared parts: one disc, as thick as a parameter says.
fn disc(name: &str) -> Value {
    json!({ "name": name, "model": {
        "schema": "hsa.parametric-model/v1",
        "parameters": { "thick": { "kind": "length", "value": 5 } },
        "parts": { "disc": {
            "profiles": { "rim": { "loops": { "edge": { "circle": { "diameter": 10 } } } } },
            "features": { "body": { "op": "extrude", "profile": "rim", "to": { "param": "thick" } } },
            "body": "body",
        } },
        "occurrences": { "one": { "part": "disc" } },
    } })
}

const KINDS: [Kind; 4] = [
    Kind {
        at: "projects",
        new: named,
        set: ("plate.width", 180.0),
        unlock: &["plate_size"],
        name: "/project/name",
    },
    Kind {
        at: "docks",
        new: named,
        set: ("shell.height", 30.0),
        unlock: &[],
        name: "/name",
    },
    Kind {
        at: "digits",
        new: named,
        set: ("bar.gap", 4.0),
        unlock: &[],
        name: "/name",
    },
    Kind {
        at: "models",
        new: disc,
        set: ("parameters.thick.value", 6.0),
        unlock: &[],
        name: "/name",
    },
];

const THEIRS: &str = "Của chương trình khác";

/// A project of one kind on a running workbench, with one step to take back.
struct On<'a> {
    s: &'a Running,
    k: &'a Kind,
    id: String,
    file: PathBuf,
}

impl<'a> On<'a> {
    fn new(s: &'a Running, dir: &Dir, k: &'a Kind) -> On<'a> {
        let made = s.program("mcp:thử", "1", "POST", k.at, &(k.new)("Một"));
        assert_eq!(made.status, 201, "{}", said(&made));
        let id = made.json()["id"].as_str().expect("an id").to_string();
        let file = dir.0.join(k.at).join(format!("{id}.json"));
        let on = On { s, k, id, file };
        let p = on.propose(1, k.set.1);
        assert_eq!(on.apply(&p).status, 200);
        on
    }

    fn post(&self, what: &str, body: Value) -> Got {
        let path = format!("{}/{}/{what}", self.k.at, self.id);
        self.s.program("mcp:thử", "1", "POST", &path, &body)
    }

    fn propose(&self, version: u64, to: f64) -> Value {
        let set =
            json!({ "version": version, "set": { self.k.set.0: to }, "unlock": self.k.unlock });
        let got = self.post("propose", set);
        assert_eq!(got.status, 200, "{}", said(&got));
        got.json()["proposal"].clone()
    }

    fn apply(&self, p: &Value) -> Got {
        let body = json!({ "proposal": p["id"], "version": p["baseVersion"] });
        self.post("apply", body)
    }

    fn undo(&self, version: u64) -> Got {
        self.post("step", json!({ "version": version, "forward": false }))
    }

    fn read(&self) -> Vec<u8> {
        fs::read(&self.file).expect("the file")
    }

    /// What lies in the folder of the project besides its own file.
    fn beside(&self) -> Vec<String> {
        beside(&self.file)
    }

    /// The project as another program has it: the same version, under a name of its own.
    fn theirs(&self) -> Vec<u8> {
        renamed(&self.read(), self.k.name)
    }

    /// The code of what the project holds now.
    fn hash(&self) -> Value {
        let now = self.post("evaluate", json!({})).json();
        let of = now
            .get("contentHash")
            .unwrap_or(&now["evaluation"]["contentHash"]);
        assert!(of.is_string(), "{now}");
        of.clone()
    }

    fn now(&self) -> Value {
        self.s
            .get(&format!("/api/{}/{}", self.k.at, self.id))
            .json()
    }
}

fn said(got: &Got) -> String {
    String::from_utf8_lossy(&got.body).into_owned()
}

/// The names of what lies beside `file`.
fn beside(file: &Path) -> Vec<String> {
    let all = fs::read_dir(file.parent().expect("a folder")).expect("the folder");
    let names = all.map(|e| e.expect("an entry").file_name());
    names
        .filter(|n| Some(n.as_os_str()) != file.file_name())
        .map(|n| n.into_string().expect("text"))
        .collect()
}

fn refusal(got: &Got) -> (u16, String, Value) {
    let e = &got.json()["error"];
    (got.status, got.code(), e["file"].clone())
}

fn changed(file: &str) -> (u16, String, Value) {
    (409, "changed_outside".into(), json!(file))
}

fn last(project: &Value) -> &Value {
    let log = project["log"].as_array().expect("a list");
    log.last().expect("a change")
}

fn renamed(file: &[u8], name: &str) -> Vec<u8> {
    let mut v: Value = serde_json::from_slice(file).expect("JSON");
    let theirs = json!(format!("{THEIRS} {}", v["version"]));
    *v.pointer_mut(name).expect("a name") = theirs;
    v.to_string().into_bytes()
}

fn started(dir: &Dir) -> (Running, Meddler) {
    let disk = Meddler::default();
    let s = Running::start(dir, Arc::new(Springrep), Box::new(disk.clone()));
    (s, disk)
}

#[test]
fn an_undo_never_takes_the_place_of_what_another_program_put_there_meanwhile() {
    let mut lost = Vec::new();
    for k in &KINDS {
        let dir = Dir::new();
        let (s, disk) = started(&dir);
        let on = On::new(&s, &dir, k);
        let others = on.beside();
        let theirs = on.theirs();
        let put = theirs.clone();
        disk.next(move |file| put_in_place(file, &put));
        let got = on.undo(2);
        assert!(!disk.waits(), "{}: nothing was written", k.at);
        if on.read() != theirs {
            lost.push(format!("{}: the undo said {}", k.at, got.status));
            continue;
        }
        assert_eq!(refusal(&got), changed("changed"), "{}", k.at);
        assert_eq!(on.beside(), others, "it left something behind");

        // It is read as any change from outside is, and whoever holds the version before is told.
        let now = on.now();
        assert_eq!(
            (&now["version"], &last(&now)["by"]),
            (&json!(3), &json!("outside"))
        );
        assert!(now.to_string().contains(THEIRS), "{}: {now}", k.at);
        assert_eq!(on.undo(2).code(), "conflict", "{}", k.at);
        // Asked for on what is there now, the step is taken, on the file of the other program.
        let done = on.undo(3);
        assert_eq!(done.status, 200, "{}: {}", k.at, said(&done));
        let now = on.now();
        assert_eq!(now["version"], 4);
        assert!(now.to_string().contains(THEIRS));
        assert_eq!(on.undo(4).code(), "refused", "there was one step to take");
    }
    assert!(
        lost.is_empty(),
        "the other program's file is gone: {lost:?}"
    );
}

#[test]
fn a_change_of_the_store_never_takes_the_place_of_what_came_meanwhile() {
    let dir = Dir::new();
    let disk = Meddler::default();
    let store = Store::open(&dir.0, Box::new(disk.clone())).expect("it opens");
    let act = Act::new("a test", "a change");
    let p = Project::sample();
    let plate = store.create(p.clone(), Trail::made_up(&p), &act);
    let dock = DockFile::new("Một", lightdock::spec::DockSpec::start());
    let digit = DigitFile::new("Một", morph_one::spec::DigitSpec::start());
    let dock = store.docks.create(dock, &act);
    let digit = store.digits.create(digit, &act);
    let model = serde_json::from_value(disc("Một")["model"].take()).expect("a model");
    let model = store.models.create(ModelFile::new("Một", model), &act);
    let ids = [
        plate.expect("stored").id,
        dock.expect("stored").id,
        digit.expect("stored").id,
        model.expect("stored").id,
    ];
    // Nothing to take back yet is no reason to write: a step first, of the figures as they are.
    let step = |at: &str, id: &str, version: u64, back: bool| -> Result<u64, StoreError> {
        match at {
            "projects" => store
                .change(id, version, &act, |s| {
                    if back {
                        return Ok(walk(s, false).map(|_| ())?);
                    }
                    let d = s.project.draft.clone();
                    let origins = s.trail.field_origins;
                    plate_studio::store::step_to(s, "một", d.spec, d.locks, origins);
                    Ok(())
                })
                .map(|s| s.version),
            "docks" => store
                .docks
                .change(id, version, &act, |f| {
                    if back {
                        return Ok(f.walk(false).map(|_| ())?);
                    }
                    let d = f.draft.clone();
                    f.step_to("một", d.spec, d.locks, d.parent);
                    Ok(())
                })
                .map(|f| f.version),
            "models" => store
                .models
                .change(id, version, &act, |f| {
                    if back {
                        return Ok(f.walk(false).map(|_| ())?);
                    }
                    f.step_to("một", f.model.clone(), f.parent.clone(), f.sources.clone());
                    Ok(())
                })
                .map(|f| f.version),
            _ => store
                .digits
                .change(id, version, &act, |f| {
                    if back {
                        return Ok(f.walk(false).map(|_| ())?);
                    }
                    f.step_to("một", f.spec.clone(), f.parent.clone());
                    Ok(())
                })
                .map(|f| f.version),
        }
    };
    let mut lost = Vec::new();
    for (k, id) in KINDS.iter().zip(&ids) {
        assert_eq!(step(k.at, id, 1, false).expect("stored"), 2);
        let file = dir.0.join(k.at).join(format!("{id}.json"));
        let theirs = renamed(&fs::read(&file).expect("the file"), k.name);
        let put = theirs.clone();
        disk.next(move |file| put_in_place(file, &put));
        let done = step(k.at, id, 2, true);
        if fs::read(&file).expect("the file") != theirs {
            lost.push(format!("{}: the undo gave {done:?}", k.at));
            continue;
        }
        assert!(matches!(done, Err(StoreError::Outside(Outside::Changed))));
        assert!(matches!(
            step(k.at, id, 2, true),
            Err(StoreError::Conflict { current: 3, .. })
        ));
        assert_eq!(step(k.at, id, 3, true).expect("read again"), 4);
    }
    assert!(
        lost.is_empty(),
        "the other program's file is gone: {lost:?}"
    );
}

/// What another program may do to a file, and what is told of it.
type Way = (&'static str, &'static str, fn(&Path, &[u8]));

const WAYS: [Way; 5] = [
    ("another in its place", "changed", put_in_place),
    ("written into", "changed", |file, bytes| {
        fs::write(file, bytes).expect("written");
    }),
    ("cut short", "changed", |file, bytes| {
        fs::write(file, &bytes[..bytes.len() / 2]).expect("written");
    }),
    ("taken away", "missing", |file, _| {
        fs::remove_file(file).expect("removed");
    }),
    ("a folder in its place", "unreadable", |file, _| {
        fs::remove_file(file).expect("removed");
        fs::create_dir(file).expect("made");
    }),
];

#[test]
fn whatever_was_done_to_the_file_stays_done() {
    // A digit is turned at each step, which takes its time and says no more of files.
    for k in &KINDS[..2] {
        for (way, told, deed) in WAYS {
            let dir = Dir::new();
            let (s, disk) = started(&dir);
            let on = On::new(&s, &dir, k);
            let (was, theirs) = (on.read(), on.theirs());
            let others = on.beside();
            let (put, after) = (theirs.clone(), dir.0.join("after"));
            // The same done where nobody else writes says how it is to look.
            fs::write(&after, &was).expect("written");
            deed(&after, &theirs);
            disk.next(move |file| deed(file, &put));
            let got = on.undo(2);
            assert_eq!(refusal(&got), changed(told), "{}: {way}", k.at);
            assert_eq!(on.file.is_dir(), after.is_dir(), "{}: {way}", k.at);
            assert_eq!(
                fs::read(&on.file).ok(),
                fs::read(&after).ok(),
                "{}: {way}",
                k.at
            );
            assert_eq!(on.beside(), others, "{}: {way}", k.at);

            // Nothing of the project is remembered in place of the file: it is as the file is, and
            // with the one it had put back, it goes on where it was.
            let now = s.get(&format!("/api/{}/{}", k.at, on.id)).status;
            assert_eq!(now == 200, way != "cut short" && told == "changed", "{way}");
            if told != "changed" {
                assert_ne!(on.undo(2).status, 200, "{}: {way}", k.at);
                assert_eq!(fs::read(&on.file).ok(), fs::read(&after).ok());
                let _ = fs::remove_dir(&on.file);
                fs::write(&on.file, &was).expect("written");
                assert_eq!(on.undo(2).status, 200, "{}: {way}", k.at);
            }
        }
    }
}

/// Every request that writes to a project goes the same way.
#[test]
fn no_kind_of_write_goes_over_a_file_that_came_meanwhile() {
    let dir = Dir::new();
    let (s, disk) = started(&dir);
    let mut tried = Vec::new();
    let mut meet = |on: &On, what: &str, version: u64, ask: &dyn Fn(u64) -> (u16, Value)| {
        let theirs = on.theirs();
        let put = theirs.clone();
        disk.next(move |file| put_in_place(file, &put));
        let (status, answer) = ask(version);
        assert!(!disk.waits(), "{} {what}: nothing was written", on.k.at);
        assert!(on.read() == theirs, "{} {what}: it was lost", on.k.at);
        let e = &answer["error"];
        assert_eq!(
            (status, &e["code"], &e["file"]),
            (409, &json!("changed_outside"), &json!("changed")),
            "{} {what}",
            on.k.at
        );
        tried.push(format!("{} {what}", on.k.at));
        // Read, it is one version more.
        let now = on.now()["version"].as_u64().expect("a version");
        assert_eq!(now, version + 1, "{} {what}", on.k.at);
        now
    };
    let told = |got: Got| (got.status, got.json());
    for k in &KINDS {
        let on = On::new(&s, &dir, k);
        let at = format!("/api/{}/{}", k.at, on.id);
        let mut v = 2;
        v = meet(&on, "step", v, &|v| told(on.undo(v)));
        // A proposal is made anew from what is there now.
        let p = on.propose(v, k.set.1 + 1.0);
        v = meet(&on, "apply", v, &|_| told(on.apply(&p)));
        let name = |v: u64| json!({ "version": v, "name": "Tên khác" });
        v = meet(&on, "name", v, &|v| {
            told(s.send("PUT", &format!("{at}/name"), &name(v)))
        });
        if k.at == "projects" {
            let open = on.now();
            let draft = &open["project"]["draft"];
            let history = json!({ "undo": [], "redo": [] });
            let mut other = draft.clone();
            other["note"] = json!("ghi chú");
            v = meet(&on, "draft", v, &|v| {
                let body = json!({ "version": v, "draft": other, "history": history });
                told(s.send("PUT", &format!("{at}/draft"), &body))
            });
            v = meet(&on, "source", v, &|v| {
                let body = json!({ "version": v, "manual": true });
                told(s.send("PUT", &format!("{at}/source"), &body))
            });
            let person = Person::at(s.port);
            meet(&on, "approval", v, &|_| {
                let said = person.press(&person.look(&on.id, None));
                (said.status, common::person::json_of(&said))
            });
            let yes = s.approve(&on.id, None);
            v = yes["version"].as_u64().expect("a version");
        }
        if k.at == "models" {
            v = meet(&on, "locks", v, &|v| {
                let body = json!({ "version": v, "locks": ["parameters.thick"] });
                told(s.send("PUT", &format!("{at}/locks"), &body))
            });
            let person = Person::at(s.port);
            meet(&on, "approval", v, &|_| {
                let said = person.press(&person.look(&on.id, None));
                (said.status, common::person::json_of(&said))
            });
            let yes = s.approve(&on.id, None);
            v = yes["version"].as_u64().expect("a version");
        }
        let hash = on.hash();
        meet(&on, "revisions", v, &|v| {
            let body = json!({ "version": v, "name": "Mốc", "contentHash": hash });
            told(on.post("revisions", body))
        });
    }
    assert_eq!(tried.len(), 4 * KINDS.len() + 3 + 2);
}

/// A package is made of a revision, which nothing changes. It is handed over, and the caller is told
/// that the project does not list it.
#[test]
fn a_package_is_handed_over_though_the_note_of_it_met_another_file() {
    let dir = Dir::new();
    let (s, disk) = started(&dir);
    for k in &KINDS {
        let on = On::new(&s, &dir, k);
        let mut v = 2;
        if ["projects", "models"].contains(&k.at) {
            v = s.approve(&on.id, None)["version"].as_u64().expect("one");
        }
        let hash = on.hash();
        let save = json!({ "version": v, "name": "Mốc", "contentHash": hash });
        let saved = on.post("revisions", save);
        assert_eq!(saved.status, 201, "{}", said(&saved));
        let theirs = on.theirs();
        let put = theirs.clone();
        disk.next(move |file| put_in_place(file, &put));
        let mut body = json!({ "revision": "R1", "contentHash": hash });
        if k.at == "digits" {
            body["stand"] = json!({ "mask": 63 });
        }
        let got = on.post("export", body.clone());
        assert_eq!(
            (got.status, got.header("X-Project-Version")),
            (200, Some("0")),
            "{}",
            k.at
        );
        assert!(
            !disk.waits() && on.read() == theirs,
            "{}: it was lost",
            k.at
        );
        // Asked for again, it is made and listed.
        let again = on.post("export", body);
        assert_eq!(again.status, 200);
        assert_ne!(again.header("X-Project-Version"), Some("0"), "{}", k.at);
    }
}

/// While a file that came from outside is put down as the next version, yet another comes. Two files
/// are never told of under one version.
#[test]
fn a_second_file_from_outside_is_not_taken_for_the_first() {
    let dir = Dir::new();
    let (s, disk) = started(&dir);
    for k in &KINDS {
        let on = On::new(&s, &dir, k);
        let (first, mut second) = (on.theirs(), on.theirs());
        second.push(b' ');
        put_in_place(&on.file, &first);
        let put = second.clone();
        disk.next(move |file| put_in_place(file, &put));
        let got = s.get(&format!("/api/{}/{}", k.at, on.id));
        assert_eq!(refusal(&got), changed("changed"), "{}", k.at);
        assert!(on.read() == second, "{}: it was lost", k.at);
        assert_eq!(on.now()["version"], 3, "{}", k.at);
        assert_eq!(on.undo(2).code(), "conflict", "{}", k.at);
    }
}

#[test]
fn a_new_project_never_takes_the_place_of_a_file_that_was_not_there_before() {
    for k in &KINDS {
        let dir = Dir::new();
        let (s, disk) = started(&dir);
        let folder = dir.0.join(k.at);
        let before = fs::read_dir(&folder).expect("a folder").count();
        disk.next(|file| fs::write(file, "của người khác").expect("written"));
        let new = |name: &str| s.program("mcp:thử", "1", "POST", k.at, &(k.new)(name));
        let got = new("Một");
        assert_eq!(refusal(&got), changed("changed"), "{}", k.at);
        let texts = fs::read_dir(&folder).expect("a folder").map(|e| {
            let read = fs::read(e.expect("an entry").path());
            String::from_utf8(read.expect("the file")).expect("text")
        });
        let texts: Vec<String> = texts.collect();
        assert_eq!(texts.len(), before + 1, "{}", k.at);
        assert!(texts.iter().any(|t| t == "của người khác"), "{}", k.at);
        assert_eq!(new("Một").status, 201, "{}", k.at);
    }
}

/// The last look has been, and the other program writes into the file before it is replaced.
#[test]
fn what_is_written_into_a_file_as_it_is_replaced_gets_its_place_back() {
    for k in &KINDS {
        let dir = Dir::new();
        let (s, disk) = started(&dir);
        let on = On::new(&s, &dir, k);
        let others = on.beside();
        let theirs = on.theirs();
        let put = theirs.clone();
        disk.at_the_rename(move |beside, path| {
            fs::write(path, &put)?;
            fs::rename(beside, path)
        });
        let got = on.undo(2);
        assert!(!disk.waits(), "{}: nothing was replaced", k.at);
        assert_eq!(refusal(&got), changed("changed"), "{}", k.at);
        assert!(on.read() == theirs, "{}: it was lost", k.at);
        assert_eq!(on.beside(), others, "{}", k.at);
        assert_eq!(on.now()["version"], 3, "{}", k.at);
        assert_eq!(on.undo(3).status, 200, "{}", k.at);
    }
}

/// The same, where that file cannot have its place back: it is in the way of a third one, or the
/// system does not let it. It is kept, and named.
#[test]
fn what_cannot_be_put_back_is_kept_beside_and_named() {
    let k = &KINDS[2];
    for third in [true, false] {
        let dir = Dir::new();
        let (s, disk) = started(&dir);
        let on = On::new(&s, &dir, k);
        let theirs = on.theirs();
        let put = theirs.clone();
        disk.at_the_rename(move |beside, path| {
            fs::write(path, &put)?;
            fs::rename(beside, path)?;
            if third {
                put_in_place(path, b"{}");
            }
            Ok(())
        });
        if !third {
            disk.at_the_rename(|_, _| Err(std::io::ErrorKind::PermissionDenied.into()));
        }
        let got = on.undo(2);
        assert!(!disk.waits());
        assert_eq!(refusal(&got), changed("aside"));
        let e = &got.json()["error"];
        let name = e["aside"].as_str().expect("a name").to_string();
        assert!(e["message"].as_str().expect("words").contains(&name));
        assert_eq!(on.beside(), [name.as_str()]);
        let aside = on.file.with_file_name(&name);
        assert!(fs::read(&aside).expect("kept") == theirs);
        // It is no project, and no run takes it for its own.
        let id = on.id.clone();
        drop(s);
        let s = Running::plain(&dir);
        let list = s.get("/api/digits").json();
        assert_eq!(list["digits"].as_array().map(Vec::len), Some(1), "{list}");
        assert!(fs::read(&aside).expect("kept") == theirs);
        let now = s.get(&format!("/api/digits/{id}"));
        // The step was taken, as whoever reads again sees; or the third is what there is.
        match third {
            true => assert_eq!(now.code(), "damaged"),
            false => assert_eq!(now.json()["version"], 3),
        }
    }
}

/// What nobody can promise: another file put in place after the last look and before the rename, one
/// call to the system later, goes unseen. This says where the limit is; if it ever fails, the limit
/// has moved, and what is written of it is to be put right.
#[test]
fn a_file_put_in_place_after_the_last_look_is_the_limit() {
    let dir = Dir::new();
    let (s, disk) = started(&dir);
    let on = On::new(&s, &dir, &KINDS[0]);
    let theirs = on.theirs();
    let put = theirs.clone();
    disk.at_the_rename(move |beside, path| {
        put_in_place(path, &put);
        fs::rename(beside, path)
    });
    assert_eq!(on.undo(2).status, 200);
    assert!(on.read() != theirs);
}

fn proposals(file: &Path) -> Vec<Value> {
    let v: Value = serde_json::from_slice(&fs::read(file).expect("the file")).expect("JSON");
    let all = v["proposals"].as_array().expect("a list");
    all.iter().map(|e| e["proposal"]["id"].clone()).collect()
}

/// Proposals are kept in one file for each kind of project, which another program can put back too.
#[test]
fn proposals_put_back_from_outside_are_taken_in_and_not_written_over() {
    for (k, name) in KINDS
        .iter()
        .zip(["plates.json", "docks.json", "digits.json", "models.json"])
    {
        let dir = Dir::new();
        let (s, disk) = started(&dir);
        let on = On::new(&s, &dir, k);
        let file = dir.0.join("proposals").join(name);
        let id = |p: &Value| p["id"].clone();
        let one = on.propose(2, k.set.1 + 1.0);
        let old = fs::read(&file).expect("the file");
        let two = on.propose(2, k.set.1 + 2.0);
        let with_two = fs::read(&file).expect("the file");
        let (project, own) = (on.id.clone(), on.file.clone());
        drop(s);

        // This run knows of the first alone, and then the file of another day comes back.
        fs::write(&file, &old).expect("written");
        let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk.clone()));
        let on = On {
            s: &s,
            k,
            id: project,
            file: own,
        };
        put_in_place(&file, &with_two);
        let three = on.propose(2, k.set.1 + 3.0);
        assert!(!three.to_string().contains("bộ nhớ"), "{three}");
        let all = proposals(&file);
        assert!(
            all.contains(&id(&one)) && all.contains(&id(&two)),
            "{all:?}"
        );
        assert_eq!(all.last(), Some(&id(&three)));

        // In the moment of the writing it stays as it came, and the agent is told so.
        let put = old.clone();
        disk.next(move |file| put_in_place(file, &put));
        let four = on.propose(2, k.set.1 + 4.0);
        assert!(four["warnings"].to_string().contains("bộ nhớ"), "{four}");
        assert!(fs::read(&file).expect("the file") == old);
        // The next is written with all that are held.
        let five = on.propose(2, k.set.1 + 5.0);
        assert!(!five.to_string().contains("bộ nhớ"), "{five}");
        assert_eq!(proposals(&file).len(), all.len() + 2);
        assert_eq!(on.apply(&two).status, 200, "{}", k.at);
        assert_eq!(beside(&file), Vec::<String>::new());
    }
}

/// A trace and a picture are kept under a code of what they hold. The same one brought by another
/// program meanwhile is what was asked for; anything else under that name is left and told of.
#[test]
fn a_file_named_by_its_content_is_fine_where_the_same_one_came_meanwhile() {
    const TRACE: &str =
        include_str!("../../lightdock/tests/contracts/light-trace-v1/golden-hold.json");
    /// 800 × 600 of PNG, as far as it is read.
    const PICTURE: &str = "iVBORw0KGgoAAAANSUhEUgAAAyAAAAJYCAIAAAAAAAAA";
    for same in [true, false] {
        let dir = Dir::new();
        let (s, disk) = started(&dir);
        let deed = move |bytes: Vec<u8>| {
            move |file: &Path| fs::write(file, if same { bytes } else { b"x".into() }).expect("in")
        };
        disk.next(deed(TRACE.as_bytes().to_vec()));
        let bring = || s.program("mcp:thử", "1", "POST", "traces", &json!({ "text": TRACE }));
        let got = bring();
        assert!(!disk.waits());
        match same {
            true => assert_eq!((got.status, &got.json()["already"]), (200, &json!(true))),
            false => assert_eq!(refusal(&got), changed("changed")),
        }
        // One that is not what its name says is put right when the true one is brought.
        assert!(bring().status < 300);

        let p = s.only_project();
        let path = format!("/api/projects/{}/source", p["id"].as_str().expect("an id"));
        let bytes = plate_studio::source::from_base64(PICTURE).expect("a picture");
        disk.next(deed(bytes));
        let link = || {
            let body = json!({ "version": p["version"], "image": PICTURE });
            s.send("PUT", &path, &body)
        };
        let got = link();
        assert!(!disk.waits());
        match same {
            true => assert_eq!(got.status, 200, "{}", said(&got)),
            false => {
                assert_eq!(refusal(&got), changed("changed"));
                assert_eq!(link().status, 200);
            }
        }
    }
}

/// Those who keep to the lock are never taken for another program, however many write at once.
///
/// The kinds go two by two, four who write to each. The queue of the kernel is short, and to one who
/// finds it full it says so: with all four kinds at once it was full on a slow machine, and that
/// answer is no word about the file.
#[test]
fn writers_of_this_program_are_never_refused_for_one_another() {
    const EACH: u32 = 4;
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let all: Vec<On> = KINDS.iter().map(|k| On::new(&s, &dir, k)).collect();
    let done = |two: &[On]| {
        assert!(two.len() * EACH as usize <= plate_studio::jobs::MAX_WAITING);
        std::thread::scope(|t| {
            let work = |on, n| {
                move || {
                    let on: &On = on;
                    let mut done = 0;
                    for m in 0..9 {
                        let now = on.now();
                        let v = now["version"].as_u64();
                        let v = v.unwrap_or_else(|| panic!("a version: {now}"));
                        let name = json!({ "version": v, "name": format!("Tên {n} {m}") });
                        let path = format!("/api/{}/{}/name", on.k.at, on.id);
                        let got = on.s.send("PUT", &path, &name);
                        match got.status {
                            200 => done += 1,
                            _ => assert_eq!(got.code(), "conflict", "{}", said(&got)),
                        }
                        // The proposals of a kind share one file. Each of a digit is turned, for long.
                        if on.k.at == "digits" {
                            continue;
                        }
                        let set = json!({ "version": v, "set": { on.k.set.0: on.k.set.1 + f64::from(n * 9 + m) / 100.0 }, "unlock": on.k.unlock });
                        let got = on.post("propose", set);
                        let words = said(&got);
                        assert!(!words.contains("bộ nhớ"), "{words}");
                        assert!(got.status == 200 || got.code() == "conflict", "{words}");
                    }
                    done
                }
            };
            let threads: Vec<_> = two
                .iter()
                .flat_map(|on| (0..EACH).map(move |n| (on, n)))
                .map(|(on, n)| t.spawn(work(on, n)))
                .collect();
            let done = threads.into_iter().map(|t| t.join().expect("it ends"));
            done.sum::<u64>()
        })
    };
    let done: u64 = all.chunks(2).map(done).sum();
    let made: u64 = all
        .iter()
        .map(|on| on.now()["version"].as_u64().expect("a version") - 2)
        .sum();
    assert_eq!(made, done, "each that was told it is stored is there");
    for on in &all {
        assert_eq!(on.beside().iter().filter(|n| n.contains("tmp")).count(), 0);
    }
}
