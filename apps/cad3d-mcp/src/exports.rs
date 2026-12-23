//! Files handed over: always new ones, always in the `exports` folder of the data folder. An agent
//! names no path, so it can neither write elsewhere nor over anything.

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

/// Writes `bytes` as `name`, or as `name-2` and on where another file has that name. A file that
/// already holds the same bytes is handed over as it is.
pub fn put(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, Trouble> {
    let failed = |e: io::Error| Trouble::Shut(format!("cannot write to the exports folder: {e}"));
    let name = plain(name).ok_or_else(|| Trouble::Shut("the file has no usable name".into()))?;
    let folder = dir.join("exports");
    fs::create_dir_all(&folder).map_err(failed)?;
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
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if fs::read(&path).is_ok_and(|had| had == bytes) {
                    return Ok(path);
                }
            }
            Err(e) => return Err(failed(e)),
        }
    }
    Err(Trouble::Shut(
        "the exports folder is full of files of this name".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_never_takes_the_place_of_another() {
        let dir = std::env::temp_dir().join(format!("cad3d-mcp-exports-{}", std::process::id()));
        let name = |p: Result<PathBuf, Trouble>| {
            let p = p.expect("written");
            assert_eq!(p.parent(), Some(dir.join("exports").as_path()));
            p.file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(name(put(&dir, "a_R1.zip", b"one")), "a_R1.zip");
        assert_eq!(name(put(&dir, "a_R1.zip", b"one")), "a_R1.zip");
        assert_eq!(name(put(&dir, "a_R1.zip", b"two")), "a_R1-2.zip");
        assert_eq!(name(put(&dir, "a_R1.zip", b"one")), "a_R1.zip");
        assert_eq!(
            fs::read(dir.join("exports/a_R1.zip")).expect("there"),
            b"one"
        );
        for bad in [
            "../a.zip", "a/b.zip", "a\\b.zip", "", ".hidden", "c:a.zip", "a b",
        ] {
            assert!(put(&dir, bad, b"x").is_err(), "{bad}");
        }
        fs::remove_dir_all(&dir).expect("removed");
    }
}
