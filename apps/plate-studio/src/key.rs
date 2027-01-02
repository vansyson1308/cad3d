//! The key other programs on this machine show before they may ask anything that the page does not.
//! It is made anew each time the workbench opens and kept in the data folder, so whoever can read
//! the user's own files can use it, and a page in a browser, which cannot, never has it.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::halves::{self, Run};

pub struct Key(String);

fn file(dir: &Path) -> PathBuf {
    dir.join("app.key")
}

/// A new file that no other user of the machine can read. On Windows it has the rights of its
/// folder, which by default is in the user's own profile.
fn private(path: &Path) -> io::Result<File> {
    let mut o = File::options();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

impl Key {
    /// A key nobody can guess: 256 bits from the system's own source.
    pub fn new() -> io::Result<Key> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Key(bytes.iter().map(|b| format!("{b:02x}")).collect()))
    }

    /// Whether `said` is this key. It takes as long however much of it is right.
    pub fn is(&self, said: &str) -> bool {
        let (a, b) = (self.0.as_bytes(), said.as_bytes());
        a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
    }

    /// Leaves it in `dir` for the user's other programs, in place of an older one.
    pub fn leave(&self, dir: &Path) -> io::Result<()> {
        self.put(&file(dir))
    }

    /// Writes it to the file `at`, whole and for this user alone.
    pub fn put(&self, at: &Path) -> io::Result<()> {
        self.down(at, |beside, at| fs::rename(beside, at))
    }

    /// The same where there is no such file. One that came meanwhile stays, and is told of as
    /// [`io::ErrorKind::AlreadyExists`].
    pub fn put_first(&self, at: &Path) -> io::Result<()> {
        self.down(at, halves::settle)
    }

    fn down(
        &self,
        at: &Path,
        settle: impl FnOnce(&Path, &Path) -> io::Result<()>,
    ) -> io::Result<()> {
        // What goes wrong here, the end of this run of its own tidies up after.
        let run = Run::begin(at.parent().unwrap_or(Path::new("")))?;
        let beside = run.beside(at);
        let mut f = private(&beside)?;
        f.write_all(self.0.as_bytes())?;
        f.sync_all()?;
        drop(f);
        settle(&beside, at)
    }

    /// The key in the file `at`, if one that [`Key::new`] made is there.
    pub fn at(at: &Path) -> Option<Key> {
        let text = fs::read_to_string(at).ok()?;
        let text = text.trim();
        let whole = text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit());
        whole.then(|| Key(text.into()))
    }

    /// Takes it away again, if it is still the one there.
    pub fn take_back(&self, dir: &Path) {
        if Key::left(dir).is_some_and(|k| self.is(&k)) {
            let _ = fs::remove_file(file(dir));
        }
    }

    /// The key left in `dir`, if there is one this user can read.
    pub fn left(dir: &Path) -> Option<String> {
        let text = fs::read_to_string(file(dir)).ok()?;
        Some(text.trim().to_string()).filter(|t| !t.is_empty())
    }

    /// The key itself, for a program in the same process.
    pub fn show(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_key_never_takes_the_place_of_one_that_came_meanwhile() {
        let name = format!("plate-studio-key-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir(&dir).expect("made");
        let at = dir.join("approval.key");
        let [theirs, ours] = [(); 2].map(|()| Key::new().expect("a key"));
        theirs.put_first(&at).expect("there is none yet");
        let done = ours.put_first(&at).map_err(|e| e.kind());
        let (there, all) = (Key::at(&at), fs::read_dir(&dir).expect("read").count());
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(done, Err(io::ErrorKind::AlreadyExists));
        assert!(there.is_some_and(|k| k.is(theirs.show())));
        assert_eq!(all, 1, "nothing is left beside it");
    }
}
