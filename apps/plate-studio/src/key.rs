//! The key other programs on this machine show before they may ask anything that the page does not.
//! It is made anew each time the workbench opens and kept in the data folder, so whoever can read
//! the user's own files can use it, and a page in a browser, which cannot, never has it.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
        let beside = dir.join(format!("app.key.tmp-{}", std::process::id()));
        let _ = fs::remove_file(&beside);
        let mut f = private(&beside)?;
        f.write_all(self.0.as_bytes())?;
        drop(f);
        fs::rename(&beside, file(dir))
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
