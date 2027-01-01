//! Files handed over: always new ones, always in the one folder the user named when setting the
//! server up. An agent names no path, so it can neither write elsewhere nor over anything.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::link::Trouble;

/// `name` if it is a plain file name, without a folder or anything a system reads specially.
fn plain(name: &str) -> Option<&str> {
    let ok = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    (name.len() <= 200
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(ok))
    .then_some(name)
}

/// A package in the exports folder.
pub struct Put {
    pub path: PathBuf,
    /// Whether it was written now, or was there before with the same bytes.
    pub new: bool,
}

impl Put {
    /// Takes back what was written now, if it is still that.
    pub fn undo(&self, bytes: &[u8]) {
        if self.new && fs::read(&self.path).is_ok_and(|had| had == bytes) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Writes `bytes` in `folder` as `name`, or as `name-2` and on where another file has that name.
/// A file that already holds the same bytes is handed over as it is.
pub fn put(folder: &Path, name: &str, bytes: &[u8]) -> Result<Put, Trouble> {
    let failed = |e: io::Error| Trouble::Exports(format!("{}: {e}", folder.display()));
    let name = plain(name).ok_or_else(|| Trouble::Exports("the file has no usable name".into()))?;
    fs::create_dir_all(folder).map_err(failed)?;
    let (stem, end) = name.split_at(name.rfind('.').unwrap_or(name.len()));
    for n in 1..10_000 {
        let path = match n {
            1 => folder.join(name),
            n => folder.join(format!("{stem}-{n}{end}")),
        };
        match File::create_new(&path) {
            Ok(mut f) => {
                let done = f.write_all(bytes).and_then(|()| f.sync_all());
                if let Err(e) = done {
                    // Half a file must not be taken for the whole one.
                    let _ = fs::remove_file(&path);
                    return Err(failed(e));
                }
                return Ok(Put { path, new: true });
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if fs::read(&path).is_ok_and(|had| had == bytes) {
                    return Ok(Put { path, new: false });
                }
            }
            Err(e) => return Err(failed(e)),
        }
    }
    Err(Trouble::Exports("it is full of files of this name".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_never_takes_the_place_of_another() {
        let dir = std::env::temp_dir().join(format!("cad3d-mcp-exports-{}", std::process::id()));
        let name = |p: Result<Put, Trouble>| {
            let p = p.expect("written").path;
            assert_eq!(p.parent(), Some(dir.as_path()));
            p.file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(name(put(&dir, "a_R1.zip", b"one")), "a_R1.zip");
        assert_eq!(name(put(&dir, "a_R1.zip", b"one")), "a_R1.zip");
        assert_eq!(name(put(&dir, "a_R1.zip", b"two")), "a_R1-2.zip");
        assert_eq!(name(put(&dir, "a_R1.zip", b"one")), "a_R1.zip");
        assert_eq!(fs::read(dir.join("a_R1.zip")).expect("there"), b"one");
        // What is taken back is what was written then, and nothing that was there before.
        let there = |n: &str| dir.join(n).exists();
        put(&dir, "a_R1.zip", b"one").expect("there").undo(b"one");
        assert!(there("a_R1.zip"));
        let new = put(&dir, "b.zip", b"one").expect("written");
        fs::write(&new.path, b"changed").expect("written");
        new.undo(b"one");
        assert!(there("b.zip"));
        put(&dir, "c.zip", b"one").expect("written").undo(b"one");
        assert!(!there("c.zip"));
        for bad in [
            "../a.zip", "a/b.zip", "a\\b.zip", "", ".hidden", "c:a.zip", "a b",
        ] {
            assert!(put(&dir, bad, b"x").is_err(), "{bad}");
        }
        fs::remove_dir_all(&dir).expect("removed");
    }
}
