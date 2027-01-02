//! What a killed program leaves half written: the next one to hold the folder takes it away where it
//! can prove whose it was and that its writer is gone, and leaves whatever it cannot prove.

mod common;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

use common::{Dir, Running};
use plate_studio::kernel::Springrep;
use plate_studio::store::{Disk, RealDisk, Store};
use serde_json::json;

/// A disk that, once told, writes half of the next file and ends the program there, with nothing
/// tidied up; or writes the whole of it, and ends the program before that takes its place.
struct Dies {
    dying: Arc<AtomicBool>,
    at_the_rename: bool,
}

impl Disk for Dies {
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if self.dying.load(Ordering::SeqCst) && !self.at_the_rename {
            fs::write(path, &bytes[..bytes.len() / 2])?;
            std::process::abort();
        }
        RealDisk.write(path, bytes)
    }

    fn replace(&self, beside: &Path, path: &Path) -> std::io::Result<()> {
        if self.dying.load(Ordering::SeqCst) && self.at_the_rename {
            std::process::abort();
        }
        RealDisk.replace(beside, path)
    }
}

/// The folders files are written in, with one request each that writes there.
const WRITES: [&str; 8] = [
    "projects",
    "docks",
    "digits",
    "models",
    "traces",
    "segment-traces",
    "images",
    "proposals",
];
/// The head of a picture, which is what is read of it, in base64: 800 × 600 of PNG.
const PICTURE: &str = "iVBORw0KGgoAAAANSUhEUgAAAyAAAAJYCAIAAAAAAAAA";

/// The other program: it is this very test, started again by [`killed`], and dies as it writes.
#[test]
fn a_run_that_dies_as_it_writes() {
    let (Some(dir), Ok(what)) = (std::env::var_os("DIES_IN"), std::env::var("DIES_WRITING")) else {
        return;
    };
    let dying = Arc::new(AtomicBool::new(false));
    let disk = Box::new(Dies {
        dying: Arc::clone(&dying),
        at_the_rename: what == "name",
    });
    let dir = Dir(PathBuf::from(dir));
    let s = Running::start(&dir, Arc::new(Springrep), disk);
    let p = s.only_project();
    let id = p["id"].as_str().expect("an id");
    let fixture = |name: &str| {
        let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../cad3d-mcp/fixtures/");
        json!({ "text": fs::read_to_string(format!("{at}{name}")).expect("a trace") })
    };
    dying.store(true, Ordering::SeqCst);
    match what.as_str() {
        "projects" => s.post("/api/projects", &json!({ "kind": "blank" })),
        "name" => s.send(
            "PUT",
            &format!("/api/projects/{id}/name"),
            &json!({ "version": p["version"], "name": "Tên khác" }),
        ),
        "docks" | "digits" => s.post(&format!("/api/{what}"), &json!({ "name": "Một" })),
        "models" => s.post(
            "/api/models",
            &json!({ "name": "Một", "model": {
                "schema": "hsa.parametric-model/v1",
                "parts": { "block": {
                    "profiles": { "p": { "loops": { "o": { "polygon": [[0, 0], [4, 0], [4, 3]] } } } },
                    "features": { "f": { "op": "extrude", "profile": "p", "to": 2 } },
                    "body": "f",
                } },
                "occurrences": { "one": { "part": "block" } },
            } }),
        ),
        "traces" => s.post("/api/traces", &fixture("lightdock/mach-lab/light-50.json")),
        "segment-traces" => s.post(
            "/api/segment-traces",
            &fixture("morph-one/segment-tu-nhap.json"),
        ),
        "images" => s.send(
            "PUT",
            &format!("/api/projects/{id}/source"),
            &json!({ "version": p["version"], "image": PICTURE }),
        ),
        _ => {
            let body = json!({ "version": p["version"], "set": { "plate.width": 180 }, "unlock": ["plate_size"] });
            s.program(
                "mcp:thử",
                "1",
                "POST",
                &format!("projects/{id}/propose"),
                &body,
            )
        }
    };
    unreachable!("it wrote {what} and lives");
}

/// Has another program write into the folder `what` of `dir`, and die half way: what it left there.
fn killed(dir: &Dir, what: &str) -> PathBuf {
    let mut half = left_by_killed(dir, what);
    assert_eq!(half.len(), 1, "{what}: {half:?}");
    let half = half.remove(0);
    assert_eq!(half.parent(), Some(dir.0.join(what).as_path()));
    half
}

fn left_by_killed(dir: &Dir, what: &str) -> Vec<PathBuf> {
    let before = all(&dir.0);
    let alone = common::alone();
    let end = Command::new(std::env::current_exe().expect("this test"))
        .args(["a_run_that_dies_as_it_writes", "--exact"])
        .env("DIES_IN", &dir.0)
        .env("DIES_WRITING", what)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    drop(alone);
    assert!(!end.expect("it ran").success(), "{what}: it ended well");
    let new = all(&dir.0).into_keys();
    new.filter(|p| !before.contains_key(p) && is_half(p))
        .collect()
}

fn is_half(p: &Path) -> bool {
    let name = p.file_name().expect("a name").to_string_lossy();
    name.contains(".tmp")
}

/// Whether a run keeps `p` for itself. Some of those are locked while it lives, and on Windows nobody
/// reads a locked file.
fn of_a_run(p: &Path) -> bool {
    p.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with("app."))
}

/// What `dir` holds: each file by its path with its contents, and each folder, each link and what a
/// run keeps for itself without.
fn all(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut out = BTreeMap::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for at in entries.map(|e| e.expect("an entry").path()) {
        let kind = fs::symlink_metadata(&at).expect("it is there").file_type();
        let read = kind.is_file() && !of_a_run(&at);
        out.insert(at.clone(), read.then(|| fs::read(&at).expect("read")));
        if kind.is_dir() {
            out.extend(all(&at));
        }
    }
    out
}

/// The same without what a run keeps of itself.
fn work(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut out = all(dir);
    out.retain(|p, _| !of_a_run(p));
    out
}

fn open(dir: &Dir) -> Store {
    common::open(dir, Box::new(RealDisk)).expect("the folder is free")
}

/// The marks runs keep in the folder while they may write.
fn runs(dir: &Dir) -> Vec<PathBuf> {
    let mark = |p: &PathBuf| p.to_string_lossy().contains("app.run-");
    all(&dir.0).into_keys().filter(mark).collect()
}

#[test]
fn what_a_killed_run_left_half_written_goes_as_the_folder_is_opened_again() {
    let dir = Dir::new();
    drop(Running::plain(&dir));
    for (k, what) in WRITES.into_iter().enumerate() {
        let half = killed(&dir, what);
        // Neither an old date nor one to come says anything.
        let day = Duration::from_secs(86_400);
        let now = SystemTime::now();
        let at = if k % 2 == 0 {
            now + day
        } else {
            now - 400 * day
        };
        let f = fs::File::options().write(true).open(&half);
        f.and_then(|f| f.set_modified(at)).expect("dated");
        let mut whole = work(&dir.0);
        whole.remove(&half);
        let store = open(&dir);
        assert!(!half.exists(), "{what}: {} is still there", half.display());
        assert_eq!(runs(&dir).len(), 1, "{what}: only this run is marked");
        assert_eq!(work(&dir.0), whole, "{what}");
        assert_eq!(store.list().expect("a list").len(), 1, "{what}");
        drop(store);
        assert_eq!(runs(&dir), Vec::<PathBuf>::new(), "{what}");
    }
}

/// At the rename a project has a second name for a moment, beside the version that is to come. Taking
/// both away leaves it as it was.
#[test]
fn a_run_killed_at_the_rename_leaves_the_project_whole() {
    let dir = Dir::new();
    drop(Running::plain(&dir));
    let was = work(&dir.0);
    let left = left_by_killed(&dir, "name");
    assert_eq!(left.len(), 2, "{left:?}");
    drop(open(&dir));
    assert_eq!(work(&dir.0), was);
}

#[test]
fn two_runs_killed_one_after_the_other_are_both_tidied_up_after() {
    let dir = Dir::new();
    drop(Running::plain(&dir));
    let first = killed(&dir, "projects");
    let kept = fs::read(&first).expect("read");
    let mark = runs(&dir);
    // The next one tidies up; put back, it is as if that one had not got so far.
    let second = killed(&dir, "docks");
    assert!(!first.exists());
    fs::write(&first, kept).expect("written");
    for m in &mark {
        fs::write(m, "").expect("written");
    }
    drop(open(&dir));
    assert!(!first.exists() && !second.exists());
    assert_eq!(runs(&dir), Vec::<PathBuf>::new());
}

#[test]
fn whatever_is_not_proven_to_be_left_behind_stays() {
    let dir = Dir::new();
    drop(Running::plain(&dir));
    let half = killed(&dir, "projects");
    let name = half.file_name().expect("a name").to_string_lossy();
    let tail = name.split_once(".tmp-").expect("a half").1;
    let run = tail.split('-').next().expect("a run").to_string();
    fs::create_dir_all(dir.0.join("exports")).expect("made");
    fs::create_dir_all(dir.0.join("proposals")).expect("made");
    let here = |folder: &str, name: &str| dir.0.join(folder).join(name);
    let p = "p-0123456789ab";
    let mut stay = vec![
        // Written by an earlier version, which told its runs apart by the number of the process.
        here("projects", &format!("{p}.tmp-4242-0")),
        here("projects", &format!("{p}.tmp-4242")),
        here("proposals", "plates.tmp"),
        here("", "app.key.tmp-4242"),
        // Of a run nobody knows anything of.
        here("projects", &format!("{p}.tmp-{}-0", "0".repeat(run.len()))),
        // The user's own, however much they look like it.
        here("projects", &format!("{p}.tmp-{run}-1.json")),
        here("projects", &format!("{p}.tmp-{run}-1 (2)")),
        here("projects", &format!("{p}.tmp-{run}-x")),
        here("projects", &format!("{p}.tmp-{run}-01")),
        here("projects", &format!("{p}.tmp-{run}-")),
        here("projects", &format!("{p}.tmp-{run}")),
        here("projects", &format!("{}.tmp-{run}-1", "p-0123456789AB")),
        here("projects", &format!("p-0123.tmp-{run}-1")),
        here("projects", &format!("ghi-chu.tmp-{run}-1")),
        here("projects", &format!("d-0123456789ab.tmp-{run}-1")),
        // Where this program writes none.
        here("exports", &format!("{p}.tmp-{run}-1")),
        here("", &format!("{p}.tmp-{run}-1")),
    ];
    for f in &stay {
        fs::write(f, "của người dùng").expect("written");
    }
    let folder = here("projects", &format!("p-0123456789ac.tmp-{run}-1"));
    fs::create_dir(&folder).expect("made");
    fs::write(folder.join("x"), "của người dùng").expect("written");
    stay.extend([folder.join("x"), folder]);
    #[cfg(unix)]
    {
        let link = here("projects", &format!("p-0123456789ad.tmp-{run}-1"));
        std::os::unix::fs::symlink(&dir.projects()[0], &link).expect("linked");
        stay.push(link);
    }
    // A mark that is not as a run leaves it proves nothing of what bears its name.
    let odd = "f".repeat(run.len());
    let of_odd = here("projects", &format!("{p}.tmp-{odd}-1"));
    for f in [here("", &format!("app.run-{odd}")), of_odd] {
        fs::write(&f, "của người dùng").expect("written");
        stay.push(f);
    }
    let mut whole = work(&dir.0);
    whole.remove(&half);
    drop(open(&dir));
    assert!(!half.exists(), "the one that is proven goes");
    for f in &stay {
        assert!(fs::symlink_metadata(f).is_ok(), "{} is gone", f.display());
    }
    assert_eq!(work(&dir.0), whole);
    // Nor does writing sweep away what lies beside its place.
    let s = Running::plain(&dir);
    let id = s.only_project()["id"].as_str().expect("an id").to_string();
    let body = json!({ "version": 1, "set": { "plate.width": 180 }, "unlock": ["plate_size"] });
    let got = s.program(
        "mcp:thử",
        "1",
        "POST",
        &format!("projects/{id}/propose"),
        &body,
    );
    assert_eq!(got.status, 200);
    drop(s);
    let plates = here("proposals", "plates.tmp");
    assert_eq!(
        fs::read_to_string(plates).ok().as_deref(),
        Some("của người dùng")
    );
}

#[test]
fn a_program_that_does_not_get_the_folder_takes_nothing_away() {
    let dir = Dir::new();
    drop(Running::plain(&dir));
    let half = killed(&dir, "projects");
    let left: Vec<(PathBuf, Vec<u8>)> = runs(&dir)
        .into_iter()
        .chain([half.clone()])
        .map(|p| (p.clone(), fs::read(p).expect("read")))
        .collect();
    let owner = open(&dir);
    assert!(!half.exists());
    for (p, bytes) in &left {
        fs::write(p, bytes).expect("written");
    }
    assert!(common::open(&dir, Box::new(RealDisk)).is_err());
    assert!(left.iter().all(|(p, _)| p.exists()));
    drop(owner);
}

/// A disk that says when a file lies half written, and goes on when told.
#[cfg(unix)]
struct Holds {
    told: std::sync::Mutex<(Sender<PathBuf>, Receiver<()>)>,
    on: Arc<AtomicBool>,
}

#[cfg(unix)]
impl Disk for Holds {
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if self.on.load(Ordering::SeqCst) {
            let told = self.told.lock().expect("whole");
            RealDisk.write(path, bytes)?;
            told.0.send(path.to_path_buf()).expect("heard");
            told.1.recv().expect("told");
            return Ok(());
        }
        RealDisk.write(path, bytes)
    }
}

/// Whoever deletes `app.lock` under an open program lets a second one in. What the first is writing
/// is not taken for left behind, though the second holds the folder's lock.
#[cfg(unix)]
#[test]
fn a_run_that_lives_is_not_taken_for_a_dead_one() {
    let dir = Dir::new();
    let (tell, heard) = channel();
    let (go, wait) = channel();
    let on = Arc::new(AtomicBool::new(false));
    let disk = Holds {
        told: std::sync::Mutex::new((tell, wait)),
        on: Arc::clone(&on),
    };
    let s = Running::start(&dir, Arc::new(Springrep), Box::new(disk));
    on.store(true, Ordering::SeqCst);
    std::thread::scope(|t| {
        let made = t.spawn(|| s.post("/api/projects", &json!({ "kind": "blank" })));
        let half = heard.recv().expect("it writes");
        fs::remove_file(dir.0.join("app.lock")).expect("removed");
        let second = open(&dir);
        assert!(half.exists(), "it was taken from under its writer");
        on.store(false, Ordering::SeqCst);
        go.send(()).expect("it waits");
        assert_eq!(made.join().expect("an answer").status, 201);
        assert_eq!(second.list().expect("a list").len(), 2);
    });
}

/// The folder is as it was once everything is closed: no mark, no half file.
#[test]
fn a_run_that_ends_leaves_nothing_of_its_own() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    assert_eq!(runs(&dir).len(), 1);
    assert_eq!(
        s.post("/api/projects", &json!({ "kind": "blank" })).status,
        201
    );
    drop(s);
    let names = |p: &PathBuf| p.file_name().map(OsString::from);
    let left: Vec<_> = all(&dir.0).into_keys().filter(|p| is_half(p)).collect();
    assert_eq!(left, Vec::<PathBuf>::new());
    assert_eq!(runs(&dir).iter().map(names).collect::<Vec<_>>(), []);
}
