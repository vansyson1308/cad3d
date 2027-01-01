//! Files on their way down. Each is written whole beside the file whose place it takes, under a name
//! that says which run of the program wrote it. A run that is killed leaves its last one behind, and
//! the next to hold the folder takes that away, but only what it can prove: that this program made
//! it, and that its writer is gone. Whatever it cannot prove stays where it is.
//!
//! The proof is a lock. Each run keeps an empty file, its mark, locked for as long as anything of it
//! may write, and the system lets go of a lock when its holder ends, however it ends. So whoever
//! gets the lock of a mark knows that run to be over. The number of a process says nothing, since it
//! is given out again, and neither does the date of a file. That one holds the folder is not enough
//! either: where `app.lock` was deleted under a program, two hold it.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::key::Key;

/// How many digits tell one run from another.
const LONG: usize = 16;

/// Whether `s` is `n` digits as this program writes them.
fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `s` is an id that begins with `first`.
fn id(s: &str, first: &str, n: usize) -> bool {
    s.strip_prefix(first).is_some_and(|h| hex(h, n))
}

/// Gives the whole file `beside` the name `path`, which nothing had when that was looked for last.
/// Where something has it by now, [`io::ErrorKind::AlreadyExists`] says so and both stay as they are.
/// Unlike a rename, a second name is never given over a file that is there.
pub(crate) fn settle(beside: &Path, path: &Path) -> io::Result<()> {
    match fs::hard_link(beside, path) {
        Ok(()) => {
            // What stays of it, the end of its run takes away.
            let _ = fs::remove_file(beside);
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(e),
        // A disk that gives a file one name only: here a file that comes between is not seen.
        Err(_) if path.try_exists()? => Err(io::ErrorKind::AlreadyExists.into()),
        Err(_) => fs::rename(beside, path),
    }
}

/// The folders files are put down in, and what the files there are called before their ending.
type Names = fn(&str) -> bool;
const PLACES: [(&str, Names); 10] = [
    ("", |s| ["app", "approval"].contains(&s)),
    ("projects", |s| id(s, "p-", 12)),
    ("docks", |s| id(s, "d-", 12)),
    ("digits", |s| id(s, "m-", 12)),
    ("models", |s| id(s, "a-", 12)),
    ("backup/models", |s| {
        let aside = s
            .split_once(".v")
            .and_then(|(i, v)| Some((i, v.split_once('-')?)));
        aside.is_some_and(|(i, (v, code))| {
            id(i, "a-", 12) && v.parse::<u64>().is_ok() && hex(code, 12)
        })
    }),
    ("traces", |s| id(s, "t-", 16)),
    ("segment-traces", |s| id(s, "s-", 16)),
    ("images", |s| hex(s, 64)),
    ("proposals", |s| {
        ["plates", "docks", "digits", "models"].contains(&s)
    }),
];

/// Whether [`Run::beside`] of the run `run` gives `name` to a file of a place with these `names`.
fn made_by(run: &str, names: Names, name: &str) -> bool {
    let Some((stem, tail)) = name.split_once(".tmp-") else {
        return false;
    };
    let number = tail.strip_prefix(run).and_then(|t| t.strip_prefix('-'));
    // As it is written: no sign, and no zero ahead of others.
    let plain = |n: &str| n.parse::<u64>().is_ok_and(|v| v.to_string() == n);
    names(stem) && number.is_some_and(plain)
}

/// The mark of the run `run` in `dir`.
fn mark(dir: &Path, run: &str) -> PathBuf {
    dir.join(format!("app.run-{run}"))
}

/// Takes away what the run `run`, which is over, left half written in `dir`: whether nothing of it
/// is left there. A file that will not go, as where another program has it open on Windows, stays.
fn tidied(dir: &Path, run: &str, remove: impl Fn(&Path) -> io::Result<()>) -> bool {
    let mut clean = true;
    for (place, names) in PLACES {
        let at = dir.join(place);
        // A folder that is a link leads out of this one.
        let real = match fs::symlink_metadata(&at) {
            Ok(m) => m.is_dir() || place.is_empty(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => false,
        };
        let Some(entries) = real.then(|| fs::read_dir(&at).ok()).flatten() else {
            clean = false;
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                clean = false;
                continue;
            };
            let name = entry.file_name();
            if !name.to_str().is_some_and(|n| made_by(run, names, n)) {
                continue;
            }
            // Of the file itself, not of what a link points at: this program makes no links.
            match entry.metadata() {
                Ok(m) if m.is_file() => clean &= remove(&entry.path()).is_ok(),
                Ok(_) => {}
                Err(_) => clean = false,
            }
        }
    }
    clean
}

/// Tidies up after the runs that are over in `dir`. Only for whoever holds the folder.
pub(crate) fn tidy(dir: &Path) {
    tidy_with(dir, |p| fs::remove_file(p));
}

fn tidy_with(dir: &Path, remove: impl Fn(&Path) -> io::Result<()>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let run = name.to_str().and_then(|n| n.strip_prefix("app.run-"));
        let Some(run) = run.filter(|r| hex(r, LONG)) else {
            continue;
        };
        // As a run leaves it, or it is not one's.
        if !entry.metadata().is_ok_and(|m| m.is_file() && m.len() == 0) {
            continue;
        }
        let Ok(held) = File::options().write(true).open(entry.path()) else {
            continue;
        };
        // Refused, that run lives, or the disk keeps no locks and nothing is known.
        if held.try_lock().is_err() {
            continue;
        }
        // Where something would not go, the mark stays for the next to try again.
        if tidied(dir, run, &remove) {
            let _ = remove(&entry.path());
        }
    }
}

/// This run of the program, for as long as anything of it writes to the folder.
pub struct Run {
    dir: PathBuf,
    id: String,
    made: AtomicU64,
    /// Its mark, locked. Without one nobody can tell later what it left, and all of that stays.
    mark: Option<File>,
}

impl Run {
    /// Begins one in `dir`, which the caller holds.
    pub(crate) fn begin(dir: &Path) -> io::Result<Run> {
        let id = Key::new()?.show()[..LONG].to_string();
        let at = mark(dir, &id);
        let held = File::create_new(&at).ok();
        let held = held.filter(|f| {
            let locked = f.try_lock().is_ok();
            if !locked {
                let _ = fs::remove_file(&at);
            }
            locked
        });
        Ok(Run {
            dir: dir.to_path_buf(),
            id,
            made: AtomicU64::new(0),
            mark: held,
        })
    }

    /// A name of its own for the file that is to take the place of the one at `path`.
    pub(crate) fn beside(&self, path: &Path) -> PathBuf {
        let n = self.made.fetch_add(1, Ordering::Relaxed);
        path.with_extension(format!("tmp-{}-{n}", self.id))
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let remove = |p: &Path| fs::remove_file(p);
        if self.mark.is_some() && tidied(&self.dir, &self.id, remove) {
            let _ = remove(&mark(&self.dir, &self.id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of the test's own.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let name = format!("plate-studio-halves-{}-{name}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            fs::create_dir(&dir).expect("made");
            Dir(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_that_is_there_keeps_its_name() {
        let dir = Dir::new("settled");
        let [beside, path] = ["a", "b"].map(|n| dir.0.join(n));
        for (text, there) in [("one", "one"), ("two", "one")] {
            fs::write(&beside, text).expect("written");
            let done = settle(&beside, &path).map_err(|e| e.kind());
            let new = text == there;
            assert_eq!(done.is_ok(), new);
            assert_eq!(
                done.err(),
                (!new).then_some(io::ErrorKind::AlreadyExists),
                "{text}"
            );
            assert_eq!(fs::read_to_string(&path).expect("there"), there);
            assert_eq!(beside.exists(), !new, "{text}");
        }
    }

    #[test]
    fn a_name_is_known_again_only_where_it_was_given() {
        let dir = Dir::new("names");
        let run = Run::begin(&dir.0).expect("it begins");
        let files = [
            ("", "app.key"),
            ("", "approval.key"),
            ("projects", "p-0123456789ab.json"),
            ("docks", "d-0123456789ab.json"),
            ("digits", "m-0123456789ab.json"),
            ("models", "a-0123456789ab.json"),
            ("backup/models", "a-0123456789ab.v12-0123456789ab.json"),
            ("traces", "t-0123456789abcdef.json"),
            ("segment-traces", "s-0123456789abcdef.json"),
            ("images", &"0123456789abcdef".repeat(4)),
            ("proposals", "plates.json"),
            ("proposals", "docks.json"),
            ("proposals", "digits.json"),
            ("proposals", "models.json"),
        ];
        for (k, (place, file)) in files.into_iter().enumerate() {
            let at = run.beside(&dir.0.join(place).join(file));
            let name = at.file_name().and_then(|n| n.to_str()).expect("a name");
            assert!(name.ends_with(&format!(".tmp-{}-{k}", run.id)), "{name}");
            for (other, names) in PLACES {
                assert_eq!(made_by(&run.id, names, name), other == place, "{name}");
                assert!(!made_by(&"0".repeat(LONG), names, name), "{name}");
            }
        }
    }

    /// As on Windows, where a file that another program reads cannot be taken away.
    #[test]
    fn a_file_that_will_not_go_is_left_for_the_next_time() {
        let dir = Dir::new("busy");
        fs::create_dir(dir.0.join("projects")).expect("made");
        let run = "0123456789abcdef";
        let half = |k: u32| dir.0.join(format!("projects/p-0123456789ab.tmp-{run}-{k}"));
        for f in [mark(&dir.0, run), half(1), half(2)] {
            fs::write(f, "").expect("written");
        }
        tidy_with(&dir.0, |p| match p == half(1) {
            true => Err(io::ErrorKind::PermissionDenied.into()),
            false => fs::remove_file(p),
        });
        assert!(half(1).exists() && !half(2).exists());
        assert!(mark(&dir.0, run).exists());
        tidy(&dir.0);
        assert!(!half(1).exists() && !mark(&dir.0, run).exists());
    }

    #[test]
    fn what_a_run_that_lives_writes_is_left_alone() {
        let dir = Dir::new("alive");
        fs::create_dir(dir.0.join("projects")).expect("made");
        let run = Run::begin(&dir.0).expect("it begins");
        let half = run.beside(&dir.0.join("projects/p-0123456789ab.json"));
        fs::write(&half, "").expect("written");
        tidy(&dir.0);
        assert!(half.exists() && mark(&dir.0, &run.id).exists());
        drop(run);
        assert!(!half.exists());
        assert_eq!(fs::read_dir(&dir.0).expect("there").count(), 1);
    }
}
